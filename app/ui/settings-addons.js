// Ustawienia → „Dodatki”: zainstalowane wtyczki, skórki, zestawy emotikon i dźwięków – lista z zakładkami i szukaniem,
// a po wybraniu strona dodatku (menedżer wtyczek: włączanie, uprawnienia, ustawienia, stan, dziennik). Działania
// zapisują się od razu, bez OK/Zastosuj. Opisy, nazwy poleceń i pól pochodzą z paczek – wstawia je Lit jako tekst.
// Skrypt ładuje się przed settings.js; okno Ustawień podaje listy (`update`) i zapis wyboru (`init`).
"use strict";

const AddonsPage = (() => {
  const { invoke, listen, $, confirm } = Hejka;
  const { html, render: draw, nothing, repeat, keyed, live, noChange, classMap } = Lit;
  const KINDS = ["plugin", "skin", "emoticons", "sounds"];
  const KIND_NAMES = { plugin: tr("Wtyczki"), skin: tr("Skórki"), emoticons: tr("Emotikony"), sounds: tr("Dźwięki") };
  const KIND_ICONS = { plugin: "addons", skin: "skin", emoticons: "emoticons", sounds: "sound" };
  // `picked` – strona dodatku {kind, id}, `want` – dodatek do otwarcia, gdy lista się wczyta (przejście z zewnątrz).
  const view = { kind: "plugin", query: "", lists: { plugin: [], skin: [], emoticons: [], sounds: [] }, loaded: false,
    picked: null, shown: null, want: null, safe: null };
  // Z okna Ustawień: `inUse(kind, a)` – czy wybrany, `use(kind, a)` – wybór z zapisem od razu.
  let host = { inUse: () => false, use: async () => {} };
  let phone = null;
  // Telefon: pasek komunikatów okna (#notices) jest pod poziomami widoku – zamiast niego snackbar.
  const notice = (e) => (phone ? Hejka.m.snackbar(String(e)) : Hejka.notice(e));

  const STATES = { starting: tr("uruchamia się"), running: tr("działa"), error: tr("błąd"), failed: tr("błąd przy starcie – zatrzymana"),
    hung: tr("zawieszona – wyłączona"), flood: tr("zalew wiadomości – wyłączona"), stopped: tr("zatrzymana") };
  const PLACES = { program: tr("menu Program"), contact: tr("menu kontaktu"), chat: tr("okno rozmów"),
    contacts: tr("menu zaznaczonych kontaktów"), text: tr("menu tekstu w oknie rozmowy"), settings: tr("strona wtyczki") };

  /** Stany, z którymi wtyczka idzie na początek listy. */
  const BROKEN = new Set(["error", "failed", "hung", "flood"]);
  const isBroken = (a) => !!(a.error || (a.plugin && (a.plugin.disabled_reason || (a.plugin.enabled && BROKEN.has(a.plugin.state)))));

  function stateText(p) {
    if (view.safe) return tr("tryb awaryjny");
    if (!p.enabled) return tr("wyłączona");
    return STATES[p.state] || tr("włączona");
  }

  const plugins = (r) => r.plugins.map((p) => ({ ...p.info, plugin: p }));

  /** Listy z okna Ustawień: `skin`, `emoticons`, `sounds` (`addon_list`) i `plugins` (`plugin_list`). */
  function update({ skin, emoticons, sounds, plugins: r }) {
    view.lists = { skin, emoticons, sounds, plugin: plugins(r) };
    view.safe = r.safe;
    view.loaded = true;
    render();
  }

  /** Same wtyczki (zmiana stanu, uprawnień, ustawień) – bez wczytywania paczek od nowa. */
  async function refresh() {
    try {
      const r = await invoke("plugin_list");
      view.safe = r.safe;
      view.lists.plugin = plugins(r);
    } catch (e) {
      notice(e);
    }
    render();
  }

  const find = (p) => p && view.lists[p.kind].find((a) => a.id === p.id);

  function render() {
    if (view.loaded && view.want) {
      const want = view.want;
      view.want = null;
      if (find(want)) open(want.kind, want.id);
    }
    // Strona dodatku, którego już nie ma (usunięty) – z powrotem do listy.
    if (view.loaded && view.picked && !find(view.picked)) close();
    drawList();
    drawPage();
  }

  // ---------------------------------------------------------------- lista

  const norm = (s) => String(s || "").toLocaleLowerCase(I18n.language);
  function matching(kind) {
    const words = norm(view.query).split(/\s+/).filter(Boolean);
    const list = view.lists[kind].filter((a) => {
      const text = norm([a.name, a.author, a.description, a.id].filter(Boolean).join(" "));
      return words.every((w) => text.includes(w));
    });
    return [...list.filter(isBroken), ...list.filter((a) => !isBroken(a))];
  }

  function subText(kind, a) {
    if (a.error) return a.error;
    const state = a.plugin ? a.plugin.disabled_reason || stateText(a.plugin) : host.inUse(kind, a) ? tr("w użyciu") : "";
    return [state, a.builtin ? tr("wbudowany") : "", a.version, a.author].filter(Boolean).join(" · ");
  }

  const install = () => Hejka.pickPackage();
  const EMPTY = { plugin: tr("Brak wtyczek. Wtyczkę instaluje się z paczki .hjk."), skin: tr("Brak skórek."),
    emoticons: tr("Brak zestawów emotikon."), sounds: tr("Brak zestawów dźwięków.") };
  const emptyText = () => (!view.loaded ? tr("Wczytywanie…") : view.query.trim() ? tr("Nic nie pasuje do szukanego tekstu.") : EMPTY[view.kind]);

  const row = (a) => html`<li class=${classMap({ broken: isBroken(a) })}>
    <button type="button" class="addon-open" @click=${() => open(view.kind, a.id)}><span class="addon-name">${a.name}</span>
      <span class="addon-meta">${subText(view.kind, a)}</span></button>
    ${a.plugin ? html`<input type="checkbox" class="switch" role="switch" aria-label=${tr("Włączona: {name}", { name: a.name })}
      title=${tr("Włączona")} .checked=${live(!!a.plugin.enabled)} ?disabled=${!!a.error}
      @change=${(ev) => setEnabled(a, ev.currentTarget.checked)}>` : nothing}
    <span class="addon-chevron" aria-hidden="true">›</span></li>`;

  /** Strzałki i Home/End przenoszą wybór między zakładkami (jedna zakładka w kolejności Tab). */
  function tabKeys(ev) {
    const i = KINDS.indexOf(view.kind);
    const to = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: KINDS.length - 1 }[ev.key];
    if (to === undefined) return;
    ev.preventDefault();
    setKind(KINDS[(to + KINDS.length) % KINDS.length]);
    $("#addon-tabs [aria-selected=true]").focus();
  }

  function drawList() {
    const found = Object.fromEntries(KINDS.map((k) => [k, matching(k)]));
    const list = found[view.kind];
    if (phone) phone.list.update(list);
    draw(html`<div class="addon-tools">
        <input type="search" id="addon-search" maxlength="100" autocomplete="off" placeholder=${tr("Szukaj dodatku")} aria-label=${tr("Szukaj dodatku")}
          .value=${live(view.query)} @input=${(ev) => { view.query = ev.currentTarget.value; drawList(); }}>
        <button type="button" class="button" @click=${install}>${tr("Zainstaluj z pliku…")}</button>
      </div>
      <div id="addon-tabs" role="tablist" aria-label=${tr("Rodzaj dodatków")} @keydown=${tabKeys}>${KINDS.map((k) => html`<button type="button" role="tab"
        aria-selected=${String(k === view.kind)} tabindex=${k === view.kind ? "0" : "-1"} @click=${() => setKind(k)}>${KIND_NAMES[k]}
        <span class="count">${found[k].length}</span></button>`)}</div>
      ${phone ? phone.list.el : html`<ul id="addon-all" class="pick-list">${list.length
    ? repeat(list, (a) => a.id, row) : html`<li class="empty">${emptyText()}</li>`}</ul>`}
      <p class="help">${tr("Włączanie, wybór i usuwanie działają od razu, bez „OK”. Instaluj tylko paczki .hjk ze znanych źródeł.")}</p>`, $("#addons-home"));
  }

  function setKind(kind) {
    if (!KINDS.includes(kind)) return;
    view.kind = kind;
    drawList();
  }

  /** Wejście na stronę z innego miejsca – cała lista, bez poprzedniego szukania. */
  function clearSearch() {
    if (!view.query) return;
    view.query = "";
    drawList();
  }

  // ---------------------------------------------------------------- strona dodatku

  /** Strona dodatku; `false` – nie ma takiego. Przed wczytaniem list – zapamiętany do otwarcia. */
  function open(kind, id) {
    if (!KINDS.includes(kind)) return false;
    if (!view.loaded) { view.kind = kind; view.want = { kind, id }; return true; }
    const a = find({ kind, id });
    if (!a) return false;
    flush();
    view.kind = kind;
    view.picked = { kind, id };
    drawList();
    drawPage();
    if (phone) phone.open(a);
    else {
      $("#addons-home").hidden = true;
      $("#addon-page").hidden = false;
      $("#pages").scrollTop = 0;
      $("#addon-page .addon-back").focus({ preventScroll: true });
    }
    return true;
  }

  /** Ze strony dodatku do listy; `false` – lista już widoczna. */
  function close() {
    if (!view.picked) return false;
    flush();
    const { kind, id } = view.picked;
    view.picked = null;
    if (phone) { phone.close(); return true; }
    $("#addon-page").hidden = true;
    $("#addons-home").hidden = false;
    drawPage();
    const i = matching(kind).findIndex((a) => a.id === id);
    $("#addon-all").children[i]?.querySelector(".addon-open")?.focus();
    return true;
  }

  function drawPage() {
    const a = find(view.picked);
    // Klucz: inny dodatek to nowe pola i zwinięte szczegóły, odświeżenie tego samego ich nie rusza.
    draw(a ? keyed(`${view.picked.kind}:${a.id}`, html`${phone ? nothing : html`<button type="button" class="link addon-back"
      @click=${close}>‹ ${tr("Dodatki")}</button>`}${a.plugin ? pluginPage(a, a.plugin) : addonPage(view.picked.kind, a)}`) : nothing, $("#addon-page"));
    view.shown = a?.id;
  }

  const addonPage = (kind, a) => html`<div class="title">${a.name}</div>
    ${a.error ? html`<div class="error">${a.error}</div>` : nothing}
    ${card(KIND_NAMES[kind], html`${facts([[tr("Wersja"), a.version], [tr("Autor"), a.author], [tr("Licencja"), a.license],
    [tr("Identyfikator"), a.id]])}${a.description ? html`<p class="desc">${a.description}</p>` : nothing}
      <div class="buttons">${host.inUse(kind, a) ? html`<span class="meta">${tr("W użyciu")}</span>`
    : html`<button type="button" class="button" ?disabled=${!!a.error} @click=${() => use(kind, a)}>${tr("Użyj")}</button>`}
      ${kind === "skin" && !phone ? html`<button type="button" class="button"
        title=${tr("Lista wszystkich ikon programu i zainstalowanych dodatków, które skórka może podmienić")}
        @click=${() => invoke("skin_icons_template").catch(notice)}>${tr("Zapisz szablon ikon…")}</button>` : nothing}</div>`)}
    ${footer(a)}`;

  const footer = (a) => (a.builtin ? nothing : html`<div class="buttons addon-end"><button type="button" class="button"
    @click=${() => remove(view.picked.kind, a)}>${tr("Usuń dodatek…")}</button></div>`);

  async function use(kind, a) {
    try {
      await host.use(kind, a);
    } catch (e) {
      notice(e);
    }
    render();
  }

  async function remove(kind, a) {
    if (!await confirm(tr("Usuń dodatek"), tr("Czy na pewno usunąć „{name}”?", { name: a.name }), tr("Usuń"), tr("Anuluj"))) return;
    try {
      await invoke("addon_remove", { kind, id: a.id });
      if (phone) Hejka.m.snackbar(tr("Usunięto: {name}", { name: a.name }));
    } catch (e) {
      notice(e);
    }
  }

  /** Opis dodatku jako pary „nazwa – wartość” (jak w instalatorze); puste wartości pominięte. */
  const facts = (rows) => html`<dl class="facts">${rows.filter(([, v]) => v)
    .map(([k, v]) => html`<dt>${k}</dt><dd>${v}</dd>`)}</dl>`;

  /** Pole ustawień: przełącznik, liczba albo tekst; zmiana zapisuje się od razu (tekst – po chwili). */
  let saveTimer = 0;
  let saveNow = null;
  /** Zaległy zapis pola (pisanie bez wyjścia z niego) – zanim strona dodatku zniknie. */
  const flush = () => { if (saveNow) saveNow(); };
  function settingField(a, p, f) {
    const save = () => { clearTimeout(saveTimer); saveNow = null; saveSettings(a, p); };
    const text = html`<span class="label">${f.label}${f.help ? html`<small class="help">${f.help}</small>` : nothing}</span>`;
    if (f.type === "bool") {
      return html`<label class="row toggle">${text}<input type="checkbox" class="switch" data-field=${f.id}
        .checked=${live(!!p.values[f.id])} @change=${save}></label>`;
    }
    const number = f.type === "number";
    // Odświeżenie strony (np. zmiana stanu konta) nie nadpisuje pola, w którym ktoś pisze.
    const typing = document.activeElement?.dataset?.field === f.id && view.shown === a.id;
    return html`<label class="row field">${text}<input type=${number ? "number" : "text"} data-field=${f.id}
      min=${number ? f.min ?? nothing : nothing} max=${number ? f.max ?? nothing : nothing}
      maxlength=${number ? nothing : f.max ?? nothing} .value=${typing ? noChange : String(p.values[f.id] ?? "")}
      @input=${() => { clearTimeout(saveTimer); saveNow = save; saveTimer = setTimeout(save, 700); }} @change=${save}></label>`;
  }

  /** Elementy z nagłówkami grup (`group`) – bez grupy na początku, potem grupy w kolejności z opisu. */
  function grouped(items, row) {
    const groups = new Map();
    for (const it of items) {
      const g = it.group || "";
      if (!groups.has(g)) groups.set(g, []);
      groups.get(g).push(it);
    }
    return [...groups].map(([g, list]) => html`${g ? html`<div class="group">${g}</div>` : nothing}${list.map(row)}`);
  }

  const card = (title, body) => html`<section class="card"><h2>${title}</h2>${body}</section>`;
  const meta = (text) => html`<div class="meta">${text}</div>`;

  /** Strona wtyczki: nagłówek z włączeniem, stan (także kont sieci – `info`), ustawienia z grupami
   * i działaniami (polecenia `settings`), szczegóły z uprawnieniami (rysowane przez program). */
  function pluginPage(a, p) {
    const problems = [a.error, p.disabled_reason, p.state === "error" ? p.message : ""].filter(Boolean);
    const actions = p.commands.filter((c) => c.place === "settings");
    // Od 0.9.20: polecenia menu z własnym widokiem (`opens`) – przycisk „Otwórz…” przy działaniach.
    const windows = p.commands.filter((c) => c.place === "program" && c.opens);
    const elsewhere = p.commands.filter((c) => c.place !== "settings");
    const running = p.enabled && !view.safe && (p.state === "running" || p.wasm);
    const status = p.status || [];
    const action = (c, label) => html`<button type="button" class="button action" ?disabled=${!running}
      @click=${() => runCommand(a, c)}>${label}</button>`;
    const list = (title, all, sep = ", ") => (all?.length ? meta(`${title}: ${all.join(sep)}`) : nothing);
    return html`<header class="plugin-head">
        <div class="title">${a.name}${a.version ? html`<span class="ver"> ${a.version}</span>` : nothing}</div>
        <label class="row toggle"><span class="label">${tr("Włączona")}</span><input type="checkbox" class="switch" id="plugin-enabled"
          .checked=${live(!!p.enabled)} ?disabled=${!!a.error} @change=${(ev) => setEnabled(a, ev.currentTarget.checked)}></label>
      </header>
      ${view.safe ? html`<div class="error">${view.safe.reason === "argument"
        ? tr("Tryb awaryjny (--bez-wtyczek): wtyczki nie są uruchamiane.")
        : tr("Tryb awaryjny: wybierz rozwiązanie w oknie „Wykryto problem”.")}</div>` : nothing}
      ${problems.map((t) => html`<div class="error">${t}</div>`)}
      ${card(tr("Stan"), html`${facts([[tr("Wtyczka"), stateText(p)]])}
        ${p.state !== "error" && p.message ? meta(tr("Ostatni komunikat: {message}", { message: p.message })) : nothing}
        ${status.map((s) => html`<div class="account"><div class="group">${s.account}</div>${facts(s.rows)}</div>`)}
        ${a.protocol && !status.length ? meta(p.enabled ? tr("Stan konta pojawi się po połączeniu z siecią {name}.", { name: a.protocol })
      : tr("Konto sieci {name} dodasz w Ustawieniach → Konta.", { name: a.protocol })) : nothing}`)}
      ${p.fields.length ? card(tr("Ustawienia"), html`<div id="plugin-settings" class="rows">${
        grouped(p.fields, (f) => settingField(a, p, f))}</div>`) : nothing}
      ${actions.length || windows.length ? card(tr("Działania"), html`${windows.map((c) => action(c, tr("Otwórz: {label}", { label: c.label })))}
        ${grouped(actions, (c) => action(c, c.label))}
        ${running ? nothing : meta(tr("Działania są dostępne, gdy wtyczka działa."))}`) : nothing}
      ${(p.news || []).length ? card(tr("Źródła powiadomień"), html`<div class="rows">${p.news.map((n) => html`<label
        class="row toggle"><span class="label">${n.name}</span><input type="checkbox" class="switch" data-news=${n.id}
        .checked=${live(!!n.enabled)} @change=${(ev) => setNews(a, n.id, ev.currentTarget.checked)}></label>`)}</div>`) : nothing}
      ${a.location ? card(tr("Położenie"), html`${meta(a.location)}${p.location
      ? html`<div class="rows"><div class="row"><span class="label">${consentText(p.location)}</span><button type="button" class="button"
        @click=${() => invoke("plugin_location_forget", { id: a.id }).catch(notice)}>${tr("Cofnij zgodę")}</button></div></div>`
      : meta(tr("Program pyta o zgodę przy każdej prośbie."))}`) : nothing}
      <details class="card more"><summary>${tr("Szczegóły i uprawnienia")}</summary>
        ${facts([[tr("Autor"), a.author], [tr("Licencja"), a.license], [tr("Identyfikator"), a.id],
      [tr("Rodzaj"), p.wasm ? tr("wtyczka sieci (WASM)") : tr("skrypt JS")], ["API", p.api ? String(p.api) : ""]])}
        ${a.description ? html`<p class="desc">${a.description}</p>` : nothing}
        <div class="group">${tr("Uprawnienia")}</div>
        ${p.permissions.length ? html`<ul class="perms">${p.permissions.map((perm) => html`<li><label class="check"><input
          type="checkbox" data-perm=${perm.id} .checked=${live(!!perm.granted)} @change=${() => grant(a)}>${perm.label}</label></li>`)}</ul>`
      : meta(tr("Wtyczka nie prosi o żadne uprawnienia."))}
        ${list(tr("Serwery"), a.network)}
        ${list(tr("Pobieranie i wysyłanie (https)"), a.http)}
        ${list(tr("Odnośniki w rozmowach"), a.links, "; ")}
        ${list(tr("Rozszerzenia XMPP"), a.xmpp)}
        ${list(tr("Polecenia w oknach"), elsewhere.map((c) => `${c.label} (${PLACES[c.place]})`))}
      </details>
      ${logCard(a)}
      ${debugCard(a, p)}
      ${a.ui ? contractCard(a) : nothing}
      ${footer(a)}`;
  }

  /** Stała zgoda na położenie: urządzenie mierzone przy każdej prośbie albo miejsce wpisane ręcznie. */
  function consentText({ lat, lon, measured }) {
    const at = { lat: lat.toFixed(2), lon: lon.toFixed(2) };
    return measured ? tr("Bez pytania: położenie urządzenia (ostatnio {lat}, {lon})", at) : tr("Bez pytania: zawsze {lat}, {lon}", at);
  }

  // Dziennik wtyczki: wpisy z rdzenia od startu programu. Czytany tylko przy rozwiniętej karcie, co 2 s.
  const journal = { id: null, list: [], timer: 0 };
  const logLine = (e) => `${Hejka.time(e.time)} ${e.text}${e.count > 1 ? ` (×${e.count})` : ""}`;
  function logCard(a) {
    const list = journal.id === a.id ? journal.list : [];
    const copy = () => navigator.clipboard.writeText(list.map(logLine).join("\n"))
      .catch(() => notice(tr("Nie udało się skopiować do schowka")));
    const clear = () => invoke("plugin_log_clear", { id: a.id }).then(() => readLog(a.id), notice);
    return html`<details class="card more" id="plugin-log" @toggle=${(ev) => followLog(a.id, ev.currentTarget)}>
      <summary>${tr("Dziennik")}</summary>
      ${list.length ? html`<ol class="log" tabindex="0" aria-label=${tr("Dziennik wtyczki")}>${
        repeat(list, (e) => e.id, (e) => html`<li>${logLine(e)}</li>`)}</ol>
        <div class="meta">${tr("Przed wysłaniem komuś sprawdź, czy wpisy nie zawierają adresów ani treści.")}</div>
        <div class="buttons"><button type="button" class="button" @click=${copy}>${tr("Kopiuj")}</button>
          <button type="button" class="button" @click=${clear}>${tr("Wyczyść")}</button></div>`
      : meta(tr("Brak wpisów od uruchomienia programu."))}
    </details>`;
  }

  async function readLog(id) {
    const box = $("#plugin-log .log");
    const atEnd = !box || box.scrollHeight - box.scrollTop - box.clientHeight < 30;
    const list = await invoke("plugin_log", { id });
    const same = journal.id === id && list.length === journal.list.length
      && list.every((e, i) => e.id === journal.list[i].id && e.count === journal.list[i].count);
    if (same || id !== view.picked?.id) return;
    journal.id = id;
    journal.list = list;
    drawPage();
    const now = $("#plugin-log .log");
    if (now && atEnd) now.scrollTop = now.scrollHeight;
  }

  function followLog(id, el) {
    clearInterval(journal.timer);
    if (!el.open) return;
    const tick = () => {
      // Inna strona (klucz w `drawPage` tworzy nową kartę) albo zamknięta – koniec czytania.
      if (!el.isConnected || !el.open) { clearInterval(journal.timer); return; }
      if (!document.hidden && el.offsetParent) readLog(id).catch(() => clearInterval(journal.timer));
    };
    journal.timer = setInterval(tick, 2000);
    readLog(id).catch(notice);
  }

  // Debugowanie dla twórcy wtyczki: zdarzenia, akcje, konsola i stany z rdzenia (`plugin_trace`), domyślnie wyłączone.
  // Czytane tylko przy rozwiniętej karcie, co sekundę i tylko nowe wpisy.
  const TRACE_KEEP = 500;
  const TRACE_KINDS = { event: ["→", tr("zdarzenie do wtyczki")], action: ["←", tr("akcja wtyczki")],
    console: [">", tr("konsola")], state: ["•", tr("stan wtyczki")] };
  const debug = { id: null, on: false, list: [], filter: "", errors: false, timer: 0, reading: false };
  const traceTime = (ms) => {
    const d = new Date(ms);
    const two = (n) => String(n).padStart(2, "0");
    return `${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}.${String(d.getMilliseconds()).padStart(3, "0")}`;
  };
  const traceTook = (us) => (us === null ? "" : us < 1000 ? `${us} µs` : `${(us / 1000).toFixed(us < 10000 ? 1 : 0)} ms`);
  const isTraceError = (e) => !!e.error || (e.kind === "console" && e.name === "error");
  const traceHead = (e) => [traceTime(e.time), TRACE_KINDS[e.kind][0], e.name, traceTook(e.took_us)].filter(Boolean).join(" ");

  /** Dane wpisu czytelnie: konsola – wiersze tekstu, reszta – JSON z wcięciami (ucięty zostaje, jak jest). */
  function traceBody(e) {
    try {
      const v = JSON.parse(e.data);
      return e.kind === "console" && Array.isArray(v) ? v.join("\n") : JSON.stringify(v, null, 2);
    } catch {
      return e.data;
    }
  }

  function traceShown() {
    const q = debug.filter.trim().toLowerCase();
    return debug.list.filter((e) => (!debug.errors || isTraceError(e))
      && (!q || `${e.name} ${e.error || ""} ${e.data}`.toLowerCase().includes(q)));
  }

  function debugCard(a, p) {
    const mine = debug.id === a.id;
    const list = mine ? traceShown() : [];
    const all = mine ? debug.list.length : 0;
    const turn = async (ev) => {
      const box = ev.currentTarget;
      try {
        await invoke("plugin_trace_set", { id: a.id, on: box.checked });
        await readTrace(a.id);
      } catch (e) {
        box.checked = !box.checked;
        notice(e);
      }
    };
    const restart = () => invoke("plugin_restart", { id: a.id }).catch(notice);
    const clear = () => invoke("plugin_trace_clear", { id: a.id }).then(() => { debug.list = []; drawPage(); }).catch(notice);
    const copy = () => navigator.clipboard.writeText(list.map((e) => [traceHead(e), e.error, e.body].filter(Boolean).join("\n")).join("\n\n"))
      .catch(() => notice(tr("Nie udało się skopiować do schowka")));
    return html`<details class="card more" id="plugin-debug" @toggle=${(ev) => { if (ev.target === ev.currentTarget) followTrace(a.id, ev.currentTarget); }}>
      <summary>${tr("Debugowanie")}</summary>
      <div class="rows"><label class="row toggle"><span class="label">${tr("Zapisuj zdarzenia i akcje")}<small class="help">${
        tr("Dla twórców wtyczek. Wpisy są tylko w pamięci, do zamknięcia programu.")}</small></span><input type="checkbox" class="switch"
        id="plugin-trace-on" .checked=${live(mine && debug.on)} @change=${turn}></label></div>
      <div class="buttons"><button type="button" class="button" id="plugin-restart" ?disabled=${!p.enabled || !!view.safe}
        @click=${restart}>${a.protocol ? tr("Połącz konta od nowa") : tr("Uruchom od nowa")}</button></div>
      ${all ? html`<div class="trace-tools"><input type="search" id="plugin-trace-filter" placeholder=${tr("Filtruj wpisy")}
          aria-label=${tr("Filtruj wpisy")} .value=${live(debug.filter)} @input=${(ev) => { debug.filter = ev.currentTarget.value; drawPage(); }}>
          <label class="check"><input type="checkbox" id="plugin-trace-errors" .checked=${live(debug.errors)}
            @change=${(ev) => { debug.errors = ev.currentTarget.checked; drawPage(); }}>${tr("Tylko błędy")}</label></div>
        ${list.length ? html`<ol class="log trace" tabindex="0" aria-label=${tr("Zdarzenia i akcje wtyczki")}>${repeat(list, (e) => e.id, (e) => html`<li
          class=${isTraceError(e) ? "bad" : ""}><details><summary title=${TRACE_KINDS[e.kind][1]}>${traceHead(e)}${
          e.error || e.kind === "console" ? html`<span class="why"> ${e.error || e.body.split("\n", 1)[0].slice(0, 200)}</span>` : nothing}</summary><pre>${e.body}</pre></details></li>`)}</ol>`
        : meta(tr("Żaden wpis nie pasuje do filtra."))}
        <div class="meta">${tr("Hasła, tokeny i treść połączeń są ukryte, ale wpisy mogą zawierać adresy i treść rozmów. Sprawdź je przed wysłaniem komuś.")}</div>
        <div class="buttons"><button type="button" class="button" ?disabled=${!list.length} @click=${copy}>${tr("Kopiuj")}</button>
          <button type="button" class="button" @click=${clear}>${tr("Wyczyść")}</button></div>`
      : meta(mine && debug.on ? tr("Czekam na zdarzenia i akcje wtyczki.") : tr("Brak wpisów."))}
    </details>`;
  }

  async function readTrace(id) {
    if (debug.reading) return;
    debug.reading = true;
    try {
      const known = debug.id === id ? debug.list : [];
      const { on, entries } = await invoke("plugin_trace_read", { id, after: known.at(-1)?.id ?? 0 });
      if (id !== view.picked?.id) return;
      if (debug.id === id && on === debug.on && !entries.length) return;
      if (debug.id !== id) Object.assign(debug, { filter: "", errors: false });
      for (const e of entries) e.body = traceBody(e);
      const box = $("#plugin-debug .trace");
      const atEnd = !box || box.scrollHeight - box.scrollTop - box.clientHeight < 30;
      Object.assign(debug, { id, on, list: [...known, ...entries].slice(-TRACE_KEEP) });
      drawPage();
      const now = $("#plugin-debug .trace");
      if (now && atEnd) now.scrollTop = now.scrollHeight;
    } finally {
      debug.reading = false;
    }
  }

  function followTrace(id, el) {
    clearInterval(debug.timer);
    if (!el.open) return;
    const tick = () => {
      if (!el.isConnected || !el.open) { clearInterval(debug.timer); return; }
      if (!document.hidden && el.offsetParent) readTrace(id).catch(() => clearInterval(debug.timer));
    };
    debug.timer = setInterval(tick, 1000);
    readTrace(id).catch(notice);
  }

  const VAR_TYPES = { color: tr("kolor"), length: tr("długość"), number: tr("liczba"), font: tr("czcionka"), image: tr("obrazek") };
  /** „Dla twórców skórek” (od 0.9.20): kontrakt okien wtyczki – co skórka może zmienić sekcją `plugins`. */
  function contractCard(a) {
    const c = a.ui;
    const rows = (title, map, name, extra) => {
      const all = Object.entries(map || {});
      return all.length ? html`<div class="group">${title}</div><dl class="facts contract-list">${all.map(([k, v]) => html`<dt><code>${name(k)}</code></dt>
        <dd>${typeof v === "string" ? v : v.description}${extra ? extra(v) : nothing}</dd>`)}</dl>` : nothing;
    };
    const names = (o) => Object.keys(o || {});
    const variable = (v) => html`<div class="meta">${VAR_TYPES[v.type] || v.type}, ${tr("domyślnie")} <code>${v.default}</code>${v.runtime
      ? ` – ${tr("wartość podaje też wtyczka")}` : ""}</div>`;
    const hook = (v) => html`<div class="meta">${[
      [tr("znaczniki"), names(v.markers).map((m) => `{{${m}}}`)], [tr("miejsca"), names(v.slots)], [tr("akcje"), names(v.actions)], [tr("wymagane"), v.required || []],
    ].filter(([, l]) => l.length).map(([t, l]) => `${t}: ${l.join(", ")}`).join("; ")}</div>`;
    return html`<div class="contract"><details class="card more"><summary>${tr("Dla twórców skórek")}</summary>
      <div class="meta">${tr("Wersja kontraktu okien: {version}. Skórka zmienia te okna sekcją „plugins” opisu dodatku.", { version: c.version })}</div>
      ${rows(tr("Zmienne"), c.variables, (k) => `--px-${a.id}-${k}`, variable)}
      ${rows(tr("Części"), c.parts, (k) => `${a.id}.${k}`)}
      ${rows(tr("Stany"), c.states, (k) => k)}
      ${rows(tr("Hooki (szablony)"), c.hooks, (k) => k, hook)}
      <button type="button" class="button action" @click=${() => invoke("plugin_contract_save", { id: a.id }).catch(notice)}>${tr("Zapisz kontrakt…")}</button>
    </details></div>`;
  }

  async function runCommand(a, c) {
    try {
      await invoke("plugin_command", { id: a.id, command: c.id, account: null, jid: null, contacts: null, text: null });
    } catch (e) {
      notice(e);
    }
  }

  async function setEnabled(a, enabled) {
    try {
      await invoke("plugin_set_enabled", { id: a.id, enabled });
    } catch (e) {
      notice(e);
    }
    refresh();
  }

  async function setNews(a, source, enabled) {
    try {
      await invoke("plugin_news_set", { id: a.id, source, enabled });
    } catch (e) {
      notice(e);
    }
    refresh();
  }

  async function grant(a) {
    const granted = [...document.querySelectorAll("[data-perm]")].filter((c) => c.checked).map((c) => c.dataset.perm);
    try {
      await invoke("plugin_grant", { id: a.id, granted });
    } catch (e) {
      notice(e);
    }
    refresh();
  }

  async function saveSettings(a, p) {
    const values = {};
    for (const f of p.fields) {
      const el = document.querySelector(`[data-field="${CSS.escape(f.id)}"]`);
      if (!el) continue;
      values[f.id] = f.type === "bool" ? el.checked : f.type === "number" ? Number(el.value) : el.value;
    }
    try {
      await invoke("plugin_settings_set", { id: a.id, values });
      Object.assign(p.values, values);
    } catch (e) {
      notice(e);
      refresh();
    }
  }

  // ---------------------------------------------------------------- telefon (mobile.js)

  /** Układ telefonu: wiersze K2 na stronie „Dodatki”, strona dodatku jako poziom widoku `mv` nad nią. */
  function mobile(mv) {
    close();
    const M = Hejka.m;
    const menuOf = (kind, a) => [
      { label: tr("Szczegóły"), icon: "about", bold: true, action: () => open(kind, a.id) },
      ...(a.builtin ? [] : [null, { label: tr("Usuń"), icon: "delete", danger: true, action: () => remove(kind, a) }]),
    ];
    const list = M.list({
      label: tr("Dodatki"),
      row: (a) => ({ title: a.name, sub: subText(view.kind, a), icon: KIND_ICONS[view.kind], cls: isBroken(a) ? "m-row-error" : "",
        open: () => open(view.kind, a.id), menu: () => menuOf(view.kind, a),
        head: { name: a.name, sub: [KIND_NAMES[view.kind], a.version].filter(Boolean).join(" ") },
        toggle: a.plugin ? { checked: a.plugin.enabled, disabled: !!a.error, change: (on) => setEnabled(a, on) } : null }),
      empty: { get text() { return emptyText(); } },
    });
    const el = $("#addon-page");
    const home = el.parentNode;
    let level = null;
    phone = {
      list,
      open(a) {
        if (level && mv.top() === level) mv.pop();
        const kind = view.picked.kind;
        el.hidden = false;
        const lv = mv.push({ title: a.name, body: [el], menu: a.builtin ? null : () => menuOf(kind, a).slice(2),
          onLeave: () => { if (mv.top() !== lv) { flush(); level = null; view.picked = null; } },
          onGone: () => { if (lv.el.contains(el)) { el.hidden = true; home.append(el); drawPage(); } } });
        level = lv;
      },
      close() { if (level && mv.top() === level) mv.pop(); },
    };
    render();
  }

  listen("plugins-state", () => { if (view.loaded) refresh(); });

  return { init: (h) => { host = h; }, update, render, setKind, clearSearch, open, close, mobile };
})();
