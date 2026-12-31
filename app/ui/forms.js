// Formularze z serwera (XEP-0004 i starsze pola rejestracji/wyszukiwania) – wspólne dla
// konfiguracji pokoju, wyszukiwania i transportów. Etykiety i wartości z sieci – tylko
// textContent i value.
"use strict";

const HejkaForms = (() => {
  const { invoke } = Hejka;
  const { html, nothing, keyed } = Lit;
  const truthy = (v) => v === "1" || v === "true";

  /** Wartości pola formularza `f` z jego elementu `el` (rodzaj pola – XEP-0004). */
  function valuesOf(f, el) {
    switch (f.kind) {
      case "hidden": return f.values;
      case "boolean": return [el.checked ? "1" : "0"];
      case "list-single":
      case "list-multi": return [...el.selectedOptions].map((o) => o.value);
      case "text-multi":
      case "jid-multi": return el.value.split("\n").map((s) => s.trim()).filter(Boolean);
      default: return el.value ? [el.value] : [];
    }
  }

  function control(f, i) {
    switch (f.kind) {
      case "list-single":
      case "list-multi": {
        const multi = f.kind === "list-multi";
        return html`<select data-form-field=${i} ?multiple=${multi}
          size=${multi ? Math.min(6, Math.max(2, f.options.length)) : nothing}>${f.options.map((o) => html`<option
            value=${o.value} ?selected=${f.values.includes(o.value)}>${o.label || o.value}</option>`)}</select>`;
      }
      case "text-multi":
      case "jid-multi":
        return html`<textarea data-form-field=${i} rows="3" maxlength="65536" .value=${f.values.join("\n")}></textarea>`;
      default:
        return html`<input data-form-field=${i} type=${f.kind === "text-private" ? "password" : "text"} maxlength="4096"
          autocomplete="off" .value=${f.values[0] || ""}>`;
    }
  }

  function fieldView(f, i) {
    if (f.kind === "fixed") return html`<p class="fixed">${f.values.join("\n")}</p>`;
    if (f.kind === "hidden") return nothing;
    const label = html`<span class=${f.required ? "required" : nothing}>${f.label || f.var}</span>`;
    if (f.kind === "boolean") {
      return html`<label class="check"><input data-form-field=${i} type="checkbox" .checked=${truthy(f.values[0])}> ${label}${f.desc
        ? html`<span class="desc"> – ${f.desc}</span>` : nothing}</label>`;
    }
    // Obrazek do przepisania (CAPTCHA, XEP-0158) – rodzaj i base64 sprawdzone w programie.
    return html`<label class="field">${label}${f.media ? html`<img class="captcha" alt=${tr("Obrazek do przepisania")}
      src=${`data:${f.media.mime};base64,${f.media.data}`}>` : nothing}${control(f, i)}${f.desc
      ? html`<span class="desc">${f.desc}</span>` : nothing}</label>`;
  }

  /** Numer wstawionego formularza – nowy zawsze budowany od zera (wpisane wartości starego przepadają). */
  let formNo = 0;
  /**
   * Wstawia formularz do `box`; zwraca { read() → [[pole, [wartości]]], clear() }.
   * `empty` – napis, gdy formularz nie ma pól.
   */
  function render(box, form, empty) {
    Lit.render(keyed(++formNo, html`${form.instructions ? html`<p class="instructions">${form.instructions}</p>` : nothing}
      ${form.fields.map(fieldView)}${!form.fields.length && empty ? html`<p class="wait">${empty}</p>` : nothing}`), box);
    const inputs = form.fields.map((field, i) => ({ field, el: box.querySelector(`[data-form-field="${i}"]`) }))
      .filter((x) => x.el || x.field.kind === "hidden");
    return {
      read: () => inputs.filter((x) => x.field.var).map((x) => [x.field.var, valuesOf(x.field, x.el)]),
      clear: () => {
        for (const { el, field } of inputs) {
          if (!el || field.kind === "boolean") continue;
          if (el.tagName === "SELECT") el.selectedIndex = -1;
          else el.value = "";
        }
      },
      first: () => (inputs.find((x) => x.el && x.field.kind !== "boolean") || {}).el,
    };
  }

  /** Komunikat w miejscu formularza (pusty – samo miejsce). Kontener jest Lit – nie czyścić go `replaceChildren`. */
  function message(box, text) {
    Lit.render(text ? html`<p class="wait">${text}</p>` : nothing, box);
  }

  const TLS_OPTIONS = [["start_tls", tr("Wybierane samo (zalecane)")], ["direct", tr("TLS od początku (port 5223)")],
    ["none", tr("Bez szyfrowania (tylko serwer na tym komputerze)")]];
  const SIGNUP = { in_app: tr("w programie"), in_app_captcha: tr("w programie, z obrazkiem do przepisania"),
    web: tr("na stronie WWW serwera") };

  /** Port z pola (puste – null); zły – wyjątek z komunikatem. */
  function portOf(text) {
    if (!text.trim()) return null;
    const port = Number(text);
    if (!Number.isInteger(port) || port < 1 || port > 65535) throw tr("Port musi być liczbą od 1 do 65535");
    return port;
  }

  const field = (label, input) => html`<label class="field"><span>${label}</span>${input}</label>`;

  /** Pole hasła z przyciskiem „pokaż”. */
  function passwordView(label = tr("Hasło")) {
    const toggle = (ev) => {
      const eye = ev.currentTarget;
      const input = eye.previousElementSibling;
      const show = input.type === "password";
      input.type = show ? "text" : "password";
      eye.setAttribute("aria-pressed", String(show));
      eye.title = show ? tr("Ukryj hasło") : tr("Pokaż hasło");
    };
    return field(label, html`<span class="pass"><input type="password" name="password" maxlength="1024"
      autocomplete="new-password"><button type="button" class="eye" title=${tr("Pokaż hasło")} aria-pressed="false" @click=${toggle}>👁</button></span>`);
  }

  /** Ustawienia połączenia (zwinięte): szyfrowanie, adres serwera, port – i dla Jabbera zasób i priorytet. */
  const connectionView = (jabber) => html`<details class="advanced"><summary>${tr("Ustawienia połączenia")}</summary>
    ${jabber ? field(tr("Szyfrowanie"), html`<select name="tls">${TLS_OPTIONS.map(([v, l]) => html`<option value=${v}>${l}</option>`)}</select>`) : nothing}
    ${field(tr("Adres serwera (gdy inny niż nazwa)"), html`<input type="text" name="host" maxlength="253" placeholder=${tr("puste – z DNS")} autocomplete="off">`)}
    ${field(tr("Port"), html`<input type="text" name="port" maxlength="5" inputmode="numeric" autocomplete="off"
      placeholder=${jabber ? tr("puste – 5222") : tr("puste – domyślny sieci")}>`)}
    ${jabber ? field(tr("Zasób"), html`<input type="text" name="resource" maxlength="1023" value="Hejka" autocomplete="off">`) : nothing}
    ${jabber ? field(tr("Priorytet (−128…127)"), html`<input type="text" name="priority" maxlength="4" value="0" inputmode="numeric" autocomplete="off">`) : nothing}
  </details>`;

  const autoView = html`<label class="check"><input type="checkbox" name="auto" checked> ${tr("Łącz przy starcie")}</label>`;

  /**
   * Kreator na telefonie (nowy interfejs, K8): okno na cały ekran z paskiem („‹” – `onBack`, tytuł) i paskiem
   * postępu (`part` 0…1); poza nim – sam tytuł.
   */
  function titleView(phone, title, onBack, part) {
    if (!phone) return html`<h1>${title}</h1>`;
    const p = Math.round(Math.max(0, Math.min(1, part)) * 100);
    // Szerokość przez właściwość – CSP nie dopuszcza atrybutu style.
    return html`<header class="m-bar"><button type="button" class="m-bar-back" aria-label=${tr("Wstecz")} title=${tr("Wstecz")} @click=${onBack}>‹</button><h1
      class="m-bar-title">${title}</h1></header>
      <div class="m-progress" role="progressbar" aria-label=${tr("Postęp")} aria-valuenow=${p}><span class="m-progress-fill"
        ${Lit.ref((el) => { if (el) el.style.width = `${p}%`; })}></span></div>`;
  }

  /** Okno dialogowe `cls` rysowane przez `view()`; { dlg, draw, close }. */
  function dialogOf(cls, view, onCancel) {
    const dlg = document.createElement("dialog");
    dlg.className = cls;
    dlg.addEventListener("cancel", (ev) => { ev.preventDefault(); onCancel(); });
    document.body.append(dlg);
    return { dlg, draw: () => Lit.render(view(), dlg), close: () => { dlg.close(); dlg.remove(); } };
  }

  /**
   * Kreator „Dodaj konto” (wzór: kreator kont – „Chcę założyć nowe konto Jabber” / „Chcę dodać już
   * istniejące konto”, rozwinięty): wybór → logowanie istniejącym kontem albo założenie nowego na
   * serwerze z listy (rejestracja w programie, XEP-0077) – oraz sieci z wtyczek protokołowych.
   * `nets` – włączone sieci z `protocol_list`. Zwraca id dodanego konta albo null.
   */
  function accountWizard(nets = []) {
    return new Promise((resolve) => {
      // Nowy interfejs telefonu (etap 12d R1, kreator krokowy K8): okno na cały ekran, pasek z „‹” (krok wstecz,
      // na pierwszym – Anuluj) i tytułem kroku, pasek postępu, „Dalej” u dołu na całą szerokość; Wstecz systemu
      // jak „‹”. Kroki i ich logika te same.
      const phone = Hejka.touch.modern();
      const history = [];
      /** Bieżący krok; `no` – kolejny numer (krok otwarty ponownie zaczyna z pustymi polami). */
      const st = { no: 0, title: "", lead: "", body: nothing, submit: null, ok: tr("Dalej"), error: "", busy: false };
      let done = false;
      let servers = null;

      const { dlg, draw, close } = dialogOf(`ask wizard${phone ? " m-wizard" : ""}`, () => html`<form method="dialog" novalidate @submit=${onSubmit}>
        ${titleView(phone, st.title, goBack, history.length / (history.includes("servers") ? 3 : 2))}
        <p class="text" ?hidden=${!st.lead}>${st.lead}</p>
        <div class="wizard-body">${keyed(st.no, st.body)}</div>
        <p class="error" role="alert">${st.error}</p>
        <div class="buttons">
          <button type="button" class="button m-wiz-nav" ?hidden=${history.length < 2} @click=${stepBack}>${tr("Wstecz")}</button>
          <button type="submit" class="button default" ?hidden=${!st.submit} ?disabled=${st.busy}>${st.ok}</button>
          <button type="button" class="button m-wiz-nav" @click=${() => finish(null)}>${tr("Anuluj")}</button>
        </div>
      </form>`, () => (phone ? goBack() : finish(null)));
      /** Pole bieżącego kroku według nazwy. */
      const input = (name) => dlg.querySelector(`.wizard-body [name="${name}"]`);
      const valueOf = (name) => { const el = input(name); return el ? el.value : ""; };

      function finish(v) {
        if (done) return;
        done = true;
        close();
        resolve(v);
      }
      function stepBack() {
        history.pop();
        const prev = history.pop();
        if (prev) steps[prev]();
      }
      function goBack() {
        if (history.length > 1) stepBack();
        else finish(null);
      }
      function step(name, title, lead, body, submit, ok = tr("Dalej")) {
        if (history[history.length - 1] !== name) history.push(name);
        Object.assign(st, { no: st.no + 1, title, lead: lead || "", body, submit, ok, error: "" });
        draw();
        const first = dlg.querySelector(".wizard-body :is(input:not([type=checkbox]):not([type=radio]), select, .choice)");
        // Telefon: bez samoczynnej klawiatury na każdym kroku – pole dostaje fokus po dotknięciu.
        if (first && !(phone && first.matches("input, select"))) first.focus();
      }
      async function onSubmit(ev) {
        ev.preventDefault();
        if (!st.submit || st.busy) return;
        st.busy = true;
        draw();
        try {
          await st.submit();
        } catch (e) {
          st.error = String(e);
        } finally {
          st.busy = false;
          if (!done) draw();
        }
      }
      const steps = {};

      // 1. Wybór rodzaju konta – karty.
      steps.choose = () => {
        const card = (icon, t, d, go) => html`<button type="button" class="choice" @click=${go}><span class="choice-icon"
          aria-hidden="true">${icon}</span><span class="choice-text"><b>${t}</b><span>${d}</span></span></button>`;
        step("choose", tr("Dodaj konto"), tr("Co chcesz zrobić?"), html`<div class="choices">
          ${card("🔑", tr("Mam już konto Jabber (XMPP)"), tr("Zaloguj się adresem nazwa@serwer i hasłem."), () => steps.login())}
          ${card("✨", tr("Załóż nowe konto Jabber"), tr("Wybierz serwer z listy – konto powstanie od razu w programie."), () => steps.servers())}
          ${nets.map((p) => card("🌐", tr("Konto {name}", { name: p.name }), tr("Sieć z dodatku {name}.", { name: p.name }), () => steps.net(p)))}
        </div>`, null);
      };

      /** Dodaje konto z pól kroku i kończy kreator. */
      async function addAccount(account) {
        const created = await invoke("account_add", { account, password: valueOf("password") });
        if (account.auto_connect) invoke("account_connect", { id: created, online: true }).catch(Hejka.notice);
        finish(created);
      }

      // 2a. Istniejące konto Jabber; `jid` – podpowiedź (np. po rejestracji na stronie WWW).
      steps.login = (jid = "", text = "") => {
        // Podpowiedzi domen z listy serwerów po wpisaniu „nazwa@”.
        const domains = Lit.createRef();
        const suggest = async (ev) => {
          const el = ev.currentTarget;
          const user = el.value.slice(0, Math.max(0, el.value.indexOf("@")));
          const list = user ? await serverList() : [];
          if (domains.value) Lit.render(list.map((s) => html`<option value=${`${user}@${s.domain}`}></option>`), domains.value);
        };
        step("login", tr("Konto Jabber (XMPP)"), text || tr("Podaj adres konta i hasło."), html`
          ${field(tr("Identyfikator (JID)"), html`<input type="text" name="jid" maxlength="3071" placeholder=${tr("nazwa@serwer.pl")}
            autocomplete="username" list="wizard-domains" .value=${jid} @input=${suggest}>`)}
          <datalist id="wizard-domains" ${Lit.ref(domains)}></datalist>
          ${passwordView()}${autoView}${connectionView(true)}`, async () => {
          const priority = Number(valueOf("priority") || 0);
          if (!Number.isInteger(priority) || priority < -128 || priority > 127) throw tr("Priorytet musi być liczbą od −128 do 127");
          await addAccount({ jid: valueOf("jid").trim(), resource: valueOf("resource"), priority,
            host: valueOf("host").trim() || null, port: portOf(valueOf("port")), tls: valueOf("tls"), auto_connect: input("auto").checked });
        }, tr("Dodaj konto"));
      };

      // 2b. Nowe konto Jabber – wybór serwera.
      steps.servers = async () => {
        const list = await serverList();
        const radios = () => [...dlg.querySelectorAll(".server:not(.other)")];
        const other = () => dlg.querySelector(".server.other");
        const row = (s) => html`<label class="server" data-search=${`${s.domain} ${s.about}`.toLowerCase()}><input type="radio"
          name="server" value=${s.domain} ?checked=${s === list[0]}><span class="server-text"><b>${s.domain}</b><span
          class="country">${s.country.toUpperCase()}</span><span class="about">${s.about}</span><span
          class=${`signup ${s.signup}`}>${tr("Konto: {signup}", { signup: SIGNUP[s.signup] })}</span></span></label>`;
        // Szukajka zawęża listę; wpisana nazwa spoza listy staje się „Innym serwerem”.
        const search = (ev) => {
          const q = ev.currentTarget.value.trim().toLowerCase();
          const rows = radios();
          for (const el of rows) el.hidden = !!q && !el.dataset.search.includes(q);
          const visible = rows.filter((el) => !el.hidden);
          const picked = dlg.querySelector("input[name=server]:checked");
          if (!visible.length) {
            other().querySelector("[type=radio]").checked = true;
            input("other").value = q;
          } else if (!picked || picked.closest(".server").hidden) {
            visible[0].querySelector("input").checked = true;
          }
        };
        step("servers", tr("Nowe konto Jabber"), tr("Wybierz serwer – adres konta będzie wyglądał jak nazwa@serwer. Serwery z listy sprawdzono 13 grudnia 2026."),
          html`<input type="search" placeholder=${tr("Szukaj serwera…")} autocomplete="off" class="server-filter" @input=${search}>
          <div class="server-list" role="radiogroup">
            <div class="server-group">${tr("Polskie serwery")}</div>${list.filter((s) => s.polish).map(row)}
            <div class="server-group">${tr("Popularne serwery")}</div>${list.filter((s) => !s.polish).map(row)}
            <div class="server-group">${tr("Inny serwer")}</div>
            <label class="server other"><input type="radio" name="server" value=""><input type="text" name="other" maxlength="253"
              placeholder=${tr("np. serwer.pl")} autocomplete="off" @focus=${() => { other().querySelector("[type=radio]").checked = true; }}></label>
          </div>${connectionView(true)}`, async () => {
            const picked = dlg.querySelector("input[name=server]:checked");
            const domain = (picked && picked.value) || valueOf("other").trim().toLowerCase();
            if (!domain) throw tr("Wybierz serwer z listy albo wpisz jego nazwę");
            const known = list.find((s) => s.domain === domain);
            if (known && known.signup === "web") {
              await invoke("open_url", { url: known.web });
              return steps.login(`@${domain}`, tr("Załóż konto na otwartej stronie {domain}, a potem wpisz tu jego adres i hasło.", { domain }));
            }
            const port = portOf(valueOf("port"));
            st.lead = tr("Łączenie z {domain}…", { domain });
            draw();
            const reg = await invoke("account_register_open", { server: domain, tls: valueOf("tls"),
              host: valueOf("host").trim() || null, port });
            dlg.close();
            let id = null;
            try {
              id = await formDialog(reg, domain);
            } finally {
              invoke("account_register_close").catch(() => {});
            }
            if (id !== null) return finish(id);
            dlg.showModal();
            steps.servers();
          });
      };

      // 2c. Sieć z wtyczki protokołowej (np. GG): login sieci, bez zasobu i szyfrowania.
      steps.net = async (p) => {
        // Własne okno wtyczki (`account.windows`: `add`) – kreator czeka schowany pod nim.
        if (Hejka.ownAccountWindow(p, "add")) {
          dlg.close();
          const own = await Hejka.accountWindow(p, "add");
          if (done) return;
          if (own.status === "saved") return finish(own.account);
          dlg.showModal();
          if (own.status !== "default") return;
        }
        netForm(p);
      };
      const netForm = (p) => {
        const open = async (l) => {
          if (l.kind !== "register") return l.onclick();
          dlg.close();
          const created = await l.onclick();
          if (created !== null && created !== undefined) return finish(created);
          dlg.showModal();
        };
        const links = Hejka.protocolLinkFields(p, ["register", "password"]);
        step(`net:${p.id}`, tr("Konto {name}", { name: p.name }), null, html`
          ${field(p.login.label, html`<input type="text" name="jid" maxlength=${p.login.max} autocomplete="username">`)}
          ${p.password === "none" ? nothing : passwordView(Hejka.passwordLabel(p))}${autoView}${connectionView(false)}
          ${links.length ? html`<div class="wizard-links">${links.map((l) => html`<button type="button" class="link-button"
            @click=${() => open(l)}>${l.label}</button>`)}</div>` : nothing}`,
        () => addAccount({ jid: valueOf("jid").trim(), protocol: p.id, host: valueOf("host").trim() || null,
          port: portOf(valueOf("port")), auto_connect: input("auto").checked }), tr("Dodaj konto"));
        steps[`net:${p.id}`] = () => netForm(p);
      };

      async function serverList() {
        if (!servers) servers = await invoke("account_register_servers").catch(() => []);
        return servers;
      }

      draw();
      dlg.showModal();
      steps.choose();
    });
  }

  /** Okno formularza rejestracji; zwraca id dodanego konta albo null. */
  function formDialog(first, server) {
    return new Promise((resolve) => {
      let form = first;
      let reader = null;
      let error = "";
      // Telefon (nowy interfejs): trzeci krok kreatora – na cały ekran, „‹” = Anuluj (powrót do wyboru serwera).
      const phone = Hejka.touch.modern();
      const { dlg, draw, close } = dialogOf(`ask register-dialog${phone ? " m-wizard" : ""}`, () => html`<form method="dialog" novalidate @submit=${submit}>
        ${titleView(phone, tr("Nowe konto na {server}", { server }), () => finish(null), 1)}
        <div class="form register-form"></div>
        ${form.web ? html`<p class="text">${tr("Alternatywnie ten serwer pozwala na utworzenie konta przy pomocy formularza WWW.")} <button
          type="button" class="link-button" @click=${() => invoke("open_url", { url: form.web }).catch(fail)}>${tr("Otwórz stronę rejestracji")}</button>
          ${tr("Po utworzeniu konta możesz je dodać do programu.")}</p>` : html`<p class="text"></p>`}
        <label class="check"><input type="checkbox" name="connect" checked> ${tr("Połącz po założeniu konta")}</label>
        <p class="error" role="alert">${error}</p>
        <div class="buttons">
          <button type="submit" class="button">${tr("Zarejestruj")}</button>
          <button type="button" class="button" ?hidden=${!form.captcha} @click=${refresh}>${tr("Nowy obrazek")}</button>
          <button type="button" class="button m-wiz-nav" @click=${() => finish(null)}>${tr("Anuluj")}</button>
        </div>
      </form>`, () => finish(null));
      let done = false;
      const fail = (e) => {
        error = String(e);
        if (!done) draw();
      };
      function finish(v) {
        if (done) return;
        done = true;
        close();
        resolve(v);
      }
      // Rejestracja tylko na stronie WWW (wzór: „Alternatywnie ten serwer pozwala na utworzenie konta przy pomocy formularza WWW”).
      function show(f) {
        form = f;
        draw();
        reader = render(dlg.querySelector(".register-form"), f.form, tr("Serwer nie podał pól formularza."));
        const input = reader.first();
        if (input && !phone) input.focus();
      }
      async function refresh() {
        try { show(await invoke("account_register_refresh")); } catch (e) { fail(e); }
      }
      async function submit(ev) {
        ev.preventDefault();
        if (!form.form.fields.length) return;
        fail(tr("Trwa rejestracja…"));
        try {
          const r = await invoke("account_register_submit", { answer: reader.read(), connect: dlg.querySelector("[name=connect]").checked });
          if (r.account !== null && r.account !== undefined) {
            Hejka.notice(tr("Konto {jid} zostało założone i dodane do programu.", { jid: r.jid }));
            return finish(r.account);
          }
          fail(r.failure.reason);
          if (r.failure.form) show(r.failure.form);
        } catch (e) {
          fail(e);
        }
      }
      draw();
      dlg.showModal();
      show(form);
    });
  }

  return { render, message, accountWizard };
})();
