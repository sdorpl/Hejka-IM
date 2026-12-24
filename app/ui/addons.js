// Okno „Dodatki”: zainstalowane skórki, zestawy emotikon i dźwięków oraz wtyczki (menedżer wtyczek:
// włączanie, uprawnienia, ustawienia, stan); instalacja z pliku i usuwanie. Opisy, nazwy poleceń
// i pól pochodzą z paczek – wstawia je Lit jako tekst, bez HTML wtyczki.
"use strict";

const { invoke, listen, $, confirm } = Hejka;
const { html, render: draw, nothing, repeat, keyed, live, noChange, classMap } = Lit;
// Układ telefonu: pasek komunikatów okna (#notices) zostaje poza poziomami widoku (strona dodatku
// przenosi `#details` na poziom), więc błąd działania nie byłby widoczny – zamiast niego snackbar.
const notice = (e) => (phone ? Hejka.m.snackbar(String(e)) : Hejka.notice(e));
const appWindow = window.__TAURI__.window.getCurrentWindow();
const KINDS = ["skin", "emoticons", "sounds", "plugin"];
// Adres „#rodzaj” albo „#plugin:identyfikator” (strona wtyczki – akcja „open” wtyczki, API 3).
const [hashKind, hashPick] = location.hash.slice(1).split(":");
const view = { kind: KINDS.includes(hashKind) ? hashKind : "skin", list: [], picked: hashPick || null,
  safe: null };

const STATES = { starting: tr("uruchamia się"), running: tr("działa"), error: tr("błąd"), failed: tr("błąd przy starcie – zatrzymana"),
  hung: tr("zawieszona – wyłączona"), flood: tr("zalew wiadomości – wyłączona"), stopped: tr("zatrzymana") };
const PLACES = { program: tr("menu Program"), contact: tr("menu kontaktu"), chat: tr("okno rozmów"),
  contacts: tr("menu zaznaczonych kontaktów"), text: tr("menu tekstu w oknie rozmowy"), settings: tr("strona wtyczki") };

async function load() {
  try {
    if (view.kind === "plugin") {
      const r = await invoke("plugin_list");
      view.safe = r.safe;
      view.list = r.plugins.map((p) => ({ ...p.info, plugin: p }));
    } else {
      view.list = await invoke("addon_list", { kind: view.kind });
    }
  } catch (e) {
    notice(e);
  }
  if (!view.list.some((a) => a.id === view.picked)) view.picked = view.list.length ? view.list[0].id : null;
  render();
}

function stateText(p) {
  if (view.safe) return tr("tryb awaryjny");
  if (!p.enabled) return tr("wyłączona");
  return STATES[p.state] || tr("włączona");
}

function render() {
  document.body.classList.toggle("plugin-kind", view.kind === "plugin");
  document.querySelectorAll("#kinds button").forEach((b) => b.classList.toggle("active", b.dataset.kind === view.kind));
  draw(view.list.length || view.kind !== "plugin"
    ? repeat(view.list, (a) => a.id, (a) => html`<li
      class=${classMap({ picked: a.id === view.picked, broken: !!(a.error || a.plugin?.state === "error") })}
      @click=${() => { view.picked = a.id; render(); }}><span>${a.name}</span><span class="ver">${
      a.builtin ? tr("wbudowany") : a.plugin ? stateText(a.plugin) : a.version}</span></li>`)
    : html`<li class="empty">${tr("Brak wtyczek. Wtyczkę instaluje się z paczki .hjk.")}</li>`, $("#list"));
  const a = view.list.find((x) => x.id === view.picked);
  $("#remove").disabled = !a || a.builtin;
  if (phone) phone.render();
  // Klucz: inny dodatek to nowe pola i zwinięte szczegóły, odświeżenie tego samego ich nie rusza.
  draw(a ? keyed(`${view.kind}:${a.id}`, a.plugin ? pluginPage(a, a.plugin) : addonPage(a)) : nothing, $("#details"));
  view.shown = a?.id;
}

const addonPage = (a) => html`<div class="title">${a.name}</div>
  ${a.error ? html`<div class="error">${a.error}</div>` : nothing}
  ${facts([[tr("Wersja"), a.version], [tr("Autor"), a.author], [tr("Licencja"), a.license], [tr("Identyfikator"), a.id]])}
  ${a.description ? html`<p class="desc">${a.description}</p>` : nothing}
  ${view.kind === "skin" && !phone ? html`<button type="button" class="button action"
    title=${tr("Lista wszystkich ikon programu i zainstalowanych dodatków, które skórka może podmienić")}
    @click=${() => invoke("skin_icons_template").catch(notice)}>${tr("Zapisz szablon ikon…")}</button>` : nothing}`;

/** Opis dodatku jako pary „nazwa – wartość” (jak w instalatorze); puste wartości pominięte. */
const facts = (rows) => html`<dl class="facts">${rows.filter(([, v]) => v)
  .map(([k, v]) => html`<dt>${k}</dt><dd>${v}</dd>`)}</dl>`;

/** Pole ustawień: przełącznik, liczba albo tekst; zmiana zapisuje się od razu (tekst – po chwili). */
let saveTimer = 0;
function settingField(a, p, f) {
  const save = () => { clearTimeout(saveTimer); saveSettings(a, p); };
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
    @input=${() => { clearTimeout(saveTimer); saveTimer = setTimeout(save, 700); }} @change=${save}></label>`;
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
    ${a.ui ? contractCard(a) : nothing}`;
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
  if (same || id !== view.picked) return;
  journal.id = id;
  journal.list = list;
  render();
  const now = $("#plugin-log .log");
  if (now && atEnd) now.scrollTop = now.scrollHeight;
}

function followLog(id, el) {
  clearInterval(journal.timer);
  if (!el.open) return;
  const tick = () => {
    // Inna strona (klucz w `render` tworzy nową kartę) albo zamknięta – koniec czytania.
    if (!el.isConnected || !el.open) { clearInterval(journal.timer); return; }
    if (!document.hidden && el.offsetParent) readLog(id).catch(() => clearInterval(journal.timer));
  };
  journal.timer = setInterval(tick, 2000);
  readLog(id).catch(notice);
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
  load();
}

async function setNews(a, source, enabled) {
  try {
    await invoke("plugin_news_set", { id: a.id, source, enabled });
  } catch (e) {
    notice(e);
  }
  load();
}

async function grant(a) {
  const granted = [...document.querySelectorAll("[data-perm]")].filter((c) => c.checked).map((c) => c.dataset.perm);
  try {
    await invoke("plugin_grant", { id: a.id, granted });
  } catch (e) {
    notice(e);
  }
  load();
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
    load();
  }
}

// Układ telefonu (nowy interfejs, etap 12d R2 – mobile.js): poziomy Rodzaje → lista dodatków rodzaju (K2:
// wtyczka z przełącznikiem „Włączona”, „⋮” – Szczegóły/Usuń) → strona dodatku (ta sama co na komputerze –
// `#details` przeniesiony na poziom); „Zainstaluj z pliku…” jako akcja główna (K3). Wstecz cofa poziom.
const KIND_NAMES = { skin: tr("Skórki"), emoticons: tr("Emotikony"), sounds: tr("Dźwięki"), plugin: tr("Wtyczki") };
const KIND_ICONS = { skin: "skin", emoticons: "emoticons", sounds: "sound", plugin: "addons" };
let phone = null;
function mobileLayout() {
  const M = Hejka.m;
  const mv = M.view();
  const install = () => M.primary({ label: tr("Zainstaluj z pliku…"), icon: "open", run: () => Hejka.pickPackage() });
  // Skórki, emotikony i dźwięki wybiera się w Ustawieniach – tu tylko przejście, bez drugiej takiej samej listy.
  const looks = M.list({ label: tr("Wygląd i dźwięki"), row: (x) => x });
  looks.update([{ title: tr("Skórki, emotikony i dźwięki"), sub: tr("Wybór i usuwanie – w Ustawieniach"), icon: "settings-look",
    open: () => invoke("open_settings", { page: null }).catch(notice) }]);
  const subOf = (a) => (a.error ? a.error : a.builtin ? tr("wbudowany") : a.plugin ? `${a.version ? `${a.version} · ` : ""}${stateText(a.plugin)}`
    : [a.version, a.author].filter(Boolean).join(" · "));
  const menuOf = (a) => [
    { label: tr("Szczegóły"), icon: "about", bold: true, action: () => openAddon(a) },
    ...(a.builtin ? [] : [null, { label: tr("Usuń"), icon: "delete", danger: true, action: () => removeAddon(a) }]),
  ];
  const addons = M.list({
    label: tr("Dodatki"),
    row: (a) => ({
      title: a.name, sub: subOf(a), icon: KIND_ICONS[view.kind], cls: a.error || a.plugin?.state === "error" ? "m-row-error" : "",
      open: () => openAddon(a), menu: () => menuOf(a),
      head: { name: a.name, sub: [KIND_NAMES[view.kind], a.version].filter(Boolean).join(" ") },
      toggle: a.plugin ? { checked: a.plugin.enabled, disabled: !!a.error, change: (on) => setEnabled(a, on) } : null,
    }),
    empty: { text: tr("Brak wtyczek. Wtyczkę instaluje się z paczki .hjk.") },
  });
  const details = $("#details");
  const home = details.parentNode;
  /** Dno okna: „Dodatki” (wtyczki) albo zainstalowane dodatki jednego rodzaju – z jego strony w Ustawieniach. */
  const openKind = (k) => {
    view.kind = k;
    view.picked = null;
    looks.el.hidden = k !== "plugin";
    addons.update([]);
    root.setTitle(k === "plugin" ? tr("Dodatki") : KIND_NAMES[k]);
    load();
  };
  function openAddon(a) {
    view.picked = a.id;
    render();
    mv.push({ title: a.name, body: [details], menu: () => menuOf(a).slice(1).filter(Boolean),
      onLeave: () => home.append(details) });
  }
  async function removeAddon(a) {
    if (!await confirm(tr("Usuń dodatek"), tr("Czy na pewno usunąć „{name}”?", { name: a.name }), tr("Usuń"), tr("Anuluj"))) return;
    try {
      await invoke("addon_remove", { kind: view.kind, id: a.id });
      M.snackbar(tr("Usunięto: {name}", { name: a.name }));
    } catch (e) {
      M.snackbar(String(e));
    }
  }
  phone = {
    render() {
      addons.update(view.list);
      const want = phone.pending && view.list.find((x) => x.id === phone.pending);
      if (want) { phone.pending = null; if (mv.depth() === 1) openAddon(want); return; }
      // Strona dodatku, którego już nie ma (usunięty) – z powrotem do listy.
      if (mv.depth() > 1 && !view.list.some((x) => x.id === view.picked)) mv.pop();
    },
    /** Lista rodzaju (i strona dodatku `id`) – adres „#rodzaj:id” albo akcja „open” wtyczki. */
    go(kind, id) {
      mv.reset();
      openKind(kind);
      if (id) phone.pending = id;
    },
    pending: null,
  };
  const root = mv.push({ title: tr("Dodatki"), body: [addons.el, looks.el, install()] });
  phone.go(KINDS.includes(hashKind) ? hashKind : "plugin", hashPick || null);
}

function setKind(kind) {
  if (!KINDS.includes(kind)) return;
  if (phone) return phone.go(kind);
  view.kind = kind;
  view.picked = null;
  load();
}

$("#kinds").addEventListener("click", (ev) => {
  const b = ev.target.closest("[data-kind]");
  if (b) setKind(b.dataset.kind);
});
$("#install").addEventListener("click", () => Hejka.pickPackage());
$("#remove").addEventListener("click", async () => {
  const a = view.list.find((x) => x.id === view.picked);
  if (!a || a.builtin) return;
  if (!await confirm(tr("Usuń dodatek"), tr("Czy na pewno usunąć „{name}”?", { name: a.name }))) return;
  try {
    await invoke("addon_remove", { kind: view.kind, id: a.id });
  } catch (e) {
    notice(e);
  }
});
$("#close").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape" && !document.querySelector("dialog[open]")) appWindow.close();
});
Hejka.m.whenActive(mobileLayout);
listen("addons-changed", load);
listen("plugins-changed", load);
listen("plugins-state", () => { if (view.kind === "plugin") load(); });
listen("addons-tab", setKind);
listen("addons-pick", (id) => {
  if (phone) return phone.go("plugin", id);
  view.kind = "plugin";
  view.picked = id;
  load();
});
load();
