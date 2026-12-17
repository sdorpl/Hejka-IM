// Formularze z serwera (XEP-0004 i starsze pola rejestracji/wyszukiwania) – wspólne dla
// konfiguracji pokoju, wyszukiwania i transportów. Etykiety i wartości z sieci – tylko
// textContent i value.
"use strict";

const HejkaForms = (() => {
  const { h, invoke, ask } = Hejka;
  const truthy = (v) => v === "1" || v === "true";

  function fieldNode(f) {
    const label = f.label || f.var;
    let input;
    let read;
    switch (f.kind) {
      case "fixed":
        return h("p", { class: "fixed" }, f.values.join("\n"));
      case "hidden":
        return { node: null, read: () => f.values, field: f };
      case "boolean":
        input = h("input", { type: "checkbox", checked: truthy(f.values[0]) });
        read = () => [input.checked ? "1" : "0"];
        return { node: h("label", { class: "check" }, input, " ", h("span", { class: f.required ? "required" : null }, label),
          f.desc ? h("span", { class: "desc" }, ` – ${f.desc}`) : null), read, field: f };
      case "list-single":
      case "list-multi": {
        const multi = f.kind === "list-multi";
        input = h("select", { multiple: multi, size: multi ? Math.min(6, Math.max(2, f.options.length)) : null },
          f.options.map((o) => h("option", { value: o.value, selected: f.values.includes(o.value) }, o.label || o.value)));
        read = () => [...input.selectedOptions].map((o) => o.value);
        break;
      }
      case "text-multi":
      case "jid-multi":
        input = h("textarea", { rows: 3, maxlength: 65536 });
        input.value = f.values.join("\n");
        read = () => input.value.split("\n").map((s) => s.trim()).filter(Boolean);
        break;
      default:
        input = h("input", { type: f.kind === "text-private" ? "password" : "text", maxlength: 4096, autocomplete: "off" });
        input.value = f.values[0] || "";
        read = () => (input.value ? [input.value] : []);
    }
    // Obrazek do przepisania (CAPTCHA, XEP-0158) – rodzaj i base64 sprawdzone w programie.
    const media = f.media ? h("img", { class: "captcha", alt: "Obrazek do przepisania",
      src: `data:${f.media.mime};base64,${f.media.data}` }) : null;
    return { node: h("label", { class: "field" }, h("span", { class: f.required ? "required" : null }, label), media, input,
      f.desc ? h("span", { class: "desc" }, f.desc) : null), read, field: f, input };
  }

  /**
   * Wstawia formularz do `box`; zwraca { read() → [[pole, [wartości]]], clear() }.
   * `empty` – napis, gdy formularz nie ma pól.
   */
  function render(box, form, empty) {
    const inputs = [];
    const nodes = [];
    if (form.instructions) nodes.push(h("p", { class: "instructions" }, form.instructions));
    for (const f of form.fields) {
      const r = fieldNode(f);
      if (r instanceof Node) { nodes.push(r); continue; }
      inputs.push(r);
      if (r.node) nodes.push(r.node);
    }
    if (!form.fields.length && empty) nodes.push(h("p", { class: "wait" }, empty));
    box.replaceChildren(...nodes);
    return {
      read: () => inputs.filter((i) => i.field.var).map((i) => [i.field.var, i.read()]),
      clear: () => inputs.forEach((i) => {
        if (!i.input) return;
        if (i.input.type === "checkbox") i.input.checked = false;
        else if (i.input.tagName === "SELECT") i.input.selectedIndex = -1;
        else i.input.value = "";
      }),
      first: () => (inputs.find((i) => i.input) || {}).input,
    };
  }

  const TLS_OPTIONS = [["start_tls", "STARTTLS (zalecane)"], ["direct", "TLS od początku (port 5223)"],
    ["none", "Bez szyfrowania (tylko serwer na tym komputerze)"]];
  const SIGNUP = { in_app: "w programie", in_app_captcha: "w programie, z obrazkiem do przepisania",
    web: "na stronie WWW serwera" };

  /** Port z pola (puste – null); zły – wyjątek z komunikatem. */
  function portOf(text) {
    if (!text.trim()) return null;
    const port = Number(text);
    if (!Number.isInteger(port) || port < 1 || port > 65535) throw "Port musi być liczbą od 1 do 65535";
    return port;
  }

  function field(label, input, hint) {
    return h("label", { class: "field" }, h("span", {}, label), input, hint ? h("span", { class: "desc" }, hint) : null);
  }

  /** Pole hasła z przyciskiem „pokaż”. */
  function passwordField(name, label) {
    const input = h("input", { type: "password", name, maxlength: 1024, autocomplete: "new-password" });
    const eye = h("button", { type: "button", class: "eye", title: "Pokaż hasło", "aria-pressed": "false", onclick: () => {
      const show = input.type === "password";
      input.type = show ? "text" : "password";
      eye.setAttribute("aria-pressed", String(show));
      eye.title = show ? "Ukryj hasło" : "Pokaż hasło";
    } }, "👁");
    return { input, node: h("label", { class: "field" }, h("span", {}, label), h("span", { class: "pass" }, input, eye)) };
  }

  /** Ustawienia połączenia (zwinięte): szyfrowanie, adres serwera, port – i dla Jabbera zasób i priorytet. */
  function connectionBox(jabber) {
    const tls = h("select", { name: "tls" }, TLS_OPTIONS.map(([v, l]) => h("option", { value: v }, l)));
    const host = h("input", { type: "text", name: "host", maxlength: 253, placeholder: "puste – z DNS", autocomplete: "off" });
    const port = h("input", { type: "text", name: "port", maxlength: 5, inputmode: "numeric",
      placeholder: jabber ? "puste – 5222" : "puste – domyślny sieci", autocomplete: "off" });
    const resource = h("input", { type: "text", name: "resource", maxlength: 1023, value: "Hejka", autocomplete: "off" });
    const priority = h("input", { type: "text", name: "priority", maxlength: 4, value: "0", inputmode: "numeric", autocomplete: "off" });
    const node = h("details", { class: "advanced" }, h("summary", {}, "Ustawienia połączenia"),
      jabber ? field("Szyfrowanie", tls) : null, field("Adres serwera (gdy inny niż nazwa)", host), field("Port", port),
      jabber ? field("Zasób", resource) : null, jabber ? field("Priorytet (−128…127)", priority) : null);
    return { node, tls, host, port, resource, priority };
  }

  /**
   * Kreator na telefonie (nowy interfejs, K8): okno `dlg` na cały ekran z paskiem („‹” – `onBack`, tytuł `title`
   * przeniesiony do paska) i paskiem postępu. Zwraca `progress(część 0…1)` albo null poza nowym interfejsem.
   */
  function wizardChrome(dlg, form, title, onBack) {
    if (!Hejka.touch.modern()) return null;
    dlg.classList.add("m-wizard");
    title.classList.add("m-bar-title");
    const fill = h("span", { class: "m-progress-fill" });
    form.prepend(h("header", { class: "m-bar" },
      h("button", { type: "button", class: "m-bar-back", "aria-label": "Wstecz", title: "Wstecz", onclick: onBack }, "‹"),
      title), h("div", { class: "m-progress", role: "progressbar", "aria-label": "Postęp" }, fill));
    return (part) => {
      const p = Math.max(0, Math.min(1, part));
      fill.style.width = `${Math.round(p * 100)}%`;
      fill.parentElement.setAttribute("aria-valuenow", String(Math.round(p * 100)));
    };
  }

  /**
   * Kreator „Dodaj konto” (wzór: kreator kont – „Chcę założyć nowe konto Jabber” / „Chcę dodać już
   * istniejące konto”, rozwinięty): wybór → logowanie istniejącym kontem albo założenie nowego na
   * serwerze z listy (rejestracja w programie, XEP-0077) – oraz sieci z wtyczek protokołowych.
   * `nets` – włączone sieci z `protocol_list`. Zwraca id dodanego konta albo null.
   */
  function accountWizard(nets = []) {
    return new Promise((resolve) => {
      const title = h("h1", {});
      const lead = h("p", { class: "text" });
      const body = h("div", { class: "wizard-body" });
      const err = h("p", { class: "error", role: "alert" });
      const back = h("button", { type: "button", class: "button m-wiz-nav" }, "Wstecz");
      const next = h("button", { type: "submit", class: "button default" }, "Dalej");
      const cancel = h("button", { type: "button", class: "button m-wiz-nav", onclick: () => finish(null) }, "Anuluj");
      const form = h("form", { method: "dialog", novalidate: true },
        title, lead, body, err, h("div", { class: "buttons" }, back, next, cancel));
      const dlg = h("dialog", { class: "ask wizard" }, form);
      const history = [];
      // Nowy interfejs telefonu (etap 12d R1, kreator krokowy K8): okno na cały ekran, pasek z „‹” (krok wstecz,
      // na pierwszym – Anuluj) i tytułem kroku, pasek postępu, „Dalej” u dołu na całą szerokość; Wstecz systemu
      // jak „‹”. Kroki i ich logika te same.
      const progress = wizardChrome(dlg, form, title, () => stepBack());
      const stepBack = () => {
        if (history.length > 1) back.click();
        else finish(null);
      };
      let submit = null;
      let busy = false;
      let done = false;
      let servers = null;

      function finish(v) {
        if (done) return;
        done = true;
        dlg.close();
        dlg.remove();
        resolve(v);
      }
      function step(name, t, text, nodes, onSubmit, okLabel = "Dalej") {
        if (history[history.length - 1] !== name) history.push(name);
        title.textContent = t;
        lead.textContent = text || "";
        lead.hidden = !text;
        body.replaceChildren(...nodes.filter(Boolean));
        err.textContent = "";
        submit = onSubmit;
        next.hidden = !onSubmit;
        next.textContent = okLabel;
        back.hidden = history.length < 2;
        if (progress) progress(history.length / (history.includes("servers") ? 3 : 2));
        const first = body.querySelector("input:not([type=checkbox]):not([type=radio]), select, .choice");
        // Telefon: bez samoczynnej klawiatury na każdym kroku – pole dostaje fokus po dotknięciu.
        if (first && !(progress && first.matches("input, select"))) first.focus();
      }
      const steps = {};
      back.addEventListener("click", () => {
        history.pop();
        const prev = history.pop();
        if (prev) steps[prev]();
      });

      // 1. Wybór rodzaju konta – karty.
      steps.choose = () => {
        const card = (icon, t, d, go) => h("button", { type: "button", class: "choice", onclick: go },
          h("span", { class: "choice-icon", "aria-hidden": "true" }, icon),
          h("span", { class: "choice-text" }, h("b", {}, t), h("span", {}, d)));
        step("choose", "Dodaj konto", "Co chcesz zrobić?", [
          h("div", { class: "choices" },
            card("🔑", "Mam już konto Jabber (XMPP)", "Zaloguj się adresem nazwa@serwer i hasłem.", () => steps.login()),
            card("✨", "Załóż nowe konto Jabber", "Wybierz serwer z listy – konto powstanie od razu w programie.", () => steps.servers()),
            ...nets.map((p) => card("🌐", `Konto ${p.name}`, `Sieć z dodatku ${p.name}.`, () => steps.net(p)))),
        ], null);
      };

      // 2a. Istniejące konto Jabber; `jid` – podpowiedź (np. po rejestracji na stronie WWW).
      steps.login = (jid = "", text = "") => {
        const id = h("input", { type: "text", name: "jid", maxlength: 3071, placeholder: "nazwa@serwer.pl",
          autocomplete: "username", list: "wizard-domains", value: jid });
        // Podpowiedzi domen z listy serwerów po wpisaniu „nazwa@”.
        const domains = h("datalist", { id: "wizard-domains" });
        id.addEventListener("input", async () => {
          const at = id.value.indexOf("@");
          if (at < 1) { domains.replaceChildren(); return; }
          const list = await serverList();
          const user = id.value.slice(0, at);
          domains.replaceChildren(...list.map((s) => h("option", { value: `${user}@${s.domain}` })));
        });
        const pass = passwordField("password", "Hasło");
        const auto = h("input", { type: "checkbox", checked: true });
        const conn = connectionBox(true);
        step("login", "Konto Jabber (XMPP)", text || "Podaj adres konta i hasło.", [
          field("Identyfikator (JID)", id), domains, pass.node,
          h("label", { class: "check" }, auto, " Łącz przy starcie"), conn.node,
        ], async () => {
          const priority = Number(conn.priority.value || 0);
          if (!Number.isInteger(priority) || priority < -128 || priority > 127) throw "Priorytet musi być liczbą od −128 do 127";
          const account = { jid: id.value.trim(), resource: conn.resource.value, priority,
            host: conn.host.value.trim() || null, port: portOf(conn.port.value), tls: conn.tls.value, auto_connect: auto.checked };
          const created = await invoke("account_add", { account, password: pass.input.value });
          if (account.auto_connect) invoke("account_connect", { id: created, online: true }).catch(Hejka.notice);
          finish(created);
        }, "Dodaj konto");
      };

      // 2b. Nowe konto Jabber – wybór serwera.
      steps.servers = async () => {
        const list = await serverList();
        const filter = h("input", { type: "search", placeholder: "Szukaj serwera…", autocomplete: "off", class: "server-filter" });
        const other = h("input", { type: "text", maxlength: 253, placeholder: "np. serwer.pl", autocomplete: "off" });
        const otherRadio = h("input", { type: "radio", name: "server", value: "" });
        const conn = connectionBox(true);
        const row = (s, i) => h("label", { class: "server", dataset: { search: `${s.domain} ${s.about}`.toLowerCase() } },
          h("input", { type: "radio", name: "server", value: s.domain, checked: i === 0 }),
          h("span", { class: "server-text" },
            h("b", {}, s.domain), h("span", { class: "country" }, s.country.toUpperCase()),
            h("span", { class: "about" }, s.about),
            h("span", { class: `signup ${s.signup}` }, `Konto: ${SIGNUP[s.signup]}`)));
        const pl = list.filter((s) => s.polish);
        const rest = list.filter((s) => !s.polish);
        const box = h("div", { class: "server-list", role: "radiogroup" },
          h("div", { class: "server-group" }, "Polskie serwery"), pl.map((s) => row(s, list.indexOf(s))),
          h("div", { class: "server-group" }, "Popularne serwery"), rest.map((s) => row(s, list.indexOf(s))),
          h("div", { class: "server-group" }, "Inny serwer"),
          h("label", { class: "server other" }, otherRadio, other));
        other.addEventListener("focus", () => { otherRadio.checked = true; });
        // Szukajka zawęża listę; wpisana nazwa spoza listy staje się „Innym serwerem”.
        filter.addEventListener("input", () => {
          const q = filter.value.trim().toLowerCase();
          const rows = [...box.querySelectorAll(".server:not(.other)")];
          for (const el of rows) el.hidden = !!q && !el.dataset.search.includes(q);
          const visible = rows.filter((el) => !el.hidden);
          const picked = box.querySelector("input[name=server]:checked");
          if (!visible.length) {
            otherRadio.checked = true;
            other.value = q;
          } else if (!picked || picked.closest(".server").hidden) {
            visible[0].querySelector("input").checked = true;
          }
        });
        step("servers", "Nowe konto Jabber", "Wybierz serwer – adres konta będzie wyglądał jak nazwa@serwer. Serwery z listy sprawdzono 13 grudnia 2026.",
          [filter, box, conn.node], async () => {
            const picked = box.querySelector("input[name=server]:checked");
            const domain = (picked && picked.value) || other.value.trim().toLowerCase();
            if (!domain) throw "Wybierz serwer z listy albo wpisz jego nazwę";
            const known = list.find((s) => s.domain === domain);
            if (known && known.signup === "web") {
              await invoke("open_url", { url: known.web });
              return steps.login(`@${domain}`, `Załóż konto na otwartej stronie ${domain}, a potem wpisz tu jego adres i hasło.`);
            }
            const port = portOf(conn.port.value);
            lead.textContent = `Łączenie z ${domain}…`;
            const reg = await invoke("account_register_open", { server: domain, tls: conn.tls.value,
              host: conn.host.value.trim() || null, port });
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
      steps.net = (p) => {
        const id = h("input", { type: "text", name: "jid", maxlength: p.login.max, autocomplete: "username" });
        const pass = passwordField("password", "Hasło");
        const auto = h("input", { type: "checkbox", checked: true });
        const conn = connectionBox(false);
        const links = Hejka.protocolLinkFields(p, ["register", "password"]).map((l) => h("button", { type: "button",
          class: "link-button", onclick: async () => {
            if (l.kind !== "register") return l.onclick();
            dlg.close();
            const created = await l.onclick();
            if (created !== null && created !== undefined) return finish(created);
            dlg.showModal();
          } }, l.label));
        step(`net:${p.id}`, `Konto ${p.name}`, null, [
          field(p.login.label, id), pass.node, h("label", { class: "check" }, auto, " Łącz przy starcie"), conn.node,
          links.length ? h("div", { class: "wizard-links" }, links) : null,
        ], async () => {
          const account = { jid: id.value.trim(), protocol: p.id, host: conn.host.value.trim() || null,
            port: portOf(conn.port.value), auto_connect: auto.checked };
          const created = await invoke("account_add", { account, password: pass.input.value });
          if (account.auto_connect) invoke("account_connect", { id: created, online: true }).catch(Hejka.notice);
          finish(created);
        }, "Dodaj konto");
        steps[`net:${p.id}`] = () => steps.net(p);
      };

      async function serverList() {
        if (!servers) servers = await invoke("account_register_servers").catch(() => []);
        return servers;
      }

      form.addEventListener("submit", async (ev) => {
        ev.preventDefault();
        if (!submit || busy) return;
        busy = true;
        next.disabled = true;
        try {
          await submit();
        } catch (e) {
          err.textContent = String(e);
        } finally {
          busy = false;
          next.disabled = false;
        }
      });
      dlg.addEventListener("cancel", (ev) => {
        ev.preventDefault();
        if (progress) stepBack();
        else finish(null);
      });
      document.body.append(dlg);
      dlg.showModal();
      steps.choose();
    });
  }

  /** Okno formularza rejestracji; zwraca id dodanego konta albo null. */
  function formDialog(first, server) {
    return new Promise((resolve) => {
      let form = first;
      let reader = null;
      const box = h("div", { class: "form register-form" });
      const err = h("p", { class: "error", role: "alert" });
      const web = h("p", { class: "text" });
      const connect = h("input", { type: "checkbox", checked: true });
      const fresh = h("button", { type: "button", class: "button", onclick: async () => {
        try { show(await invoke("account_register_refresh")); } catch (e) { err.textContent = String(e); }
      } }, "Nowy obrazek");
      function show(f) {
        form = f;
        reader = render(box, f.form, "Serwer nie podał pól formularza.");
        fresh.hidden = !f.captcha;
        // Rejestracja tylko na stronie WWW (wzór: „Alternatywnie ten serwer pozwala na utworzenie konta przy pomocy formularza WWW”).
        web.replaceChildren(...(f.web ? ["Alternatywnie ten serwer pozwala na utworzenie konta przy pomocy formularza WWW. ",
          h("button", { type: "button", class: "link-button", onclick: () => invoke("open_url", { url: f.web }).catch((e) => { err.textContent = String(e); }) },
            "Otwórz stronę rejestracji"), " Po utworzeniu konta możesz je dodać do programu."] : []));
        const input = reader.first();
        if (input && !progress) input.focus();
      }
      const el = h("form", { method: "dialog", novalidate: true },
        h("h1", {}, `Nowe konto na ${server}`), box, web,
        h("label", { class: "check" }, connect, " Połącz po założeniu konta"), err,
        h("div", { class: "buttons" },
          h("button", { type: "submit", class: "button" }, "Zarejestruj"), fresh,
          h("button", { type: "button", class: "button m-wiz-nav", onclick: () => finish(null) }, "Anuluj")));
      const dlg = h("dialog", { class: "ask register-dialog" }, el);
      // Telefon (nowy interfejs): trzeci krok kreatora – na cały ekran, „‹” = Anuluj (powrót do wyboru serwera).
      const progress = wizardChrome(dlg, el, el.querySelector("h1"), () => finish(null));
      if (progress) progress(1);
      let done = false;
      function finish(v) {
        if (done) return;
        done = true;
        dlg.close();
        dlg.remove();
        resolve(v);
      }
      el.addEventListener("submit", async (ev) => {
        ev.preventDefault();
        if (!form.form.fields.length) return;
        err.textContent = "Trwa rejestracja…";
        try {
          const r = await invoke("account_register_submit", { answer: reader.read(), connect: connect.checked });
          if (r.account !== null && r.account !== undefined) {
            Hejka.notice(`Konto ${r.jid} zostało założone i dodane do programu.`);
            return finish(r.account);
          }
          err.textContent = r.failure.reason;
          if (r.failure.form) show(r.failure.form);
        } catch (e) {
          err.textContent = String(e);
        }
      });
      dlg.addEventListener("cancel", (ev) => { ev.preventDefault(); finish(null); });
      document.body.append(dlg);
      dlg.showModal();
      show(form);
    });
  }

  return { render, accountWizard };
})();
