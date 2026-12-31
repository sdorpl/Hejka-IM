// Okno listy kontaktów (wzór: okno główne programu-wzoru). Dane z sieci – tylko jako tekst.
// Widok rysuje Lit; zwykłe `h()` zostaje w liście kontaktów (sekcje, porcje i drobne części wierszy ze szablonów
// skórek): przy tysiącach wierszy szablon Lit na każdą kropkę i licznik kosztuje więcej niż gotowy element.
"use strict";

const { invoke, listen, $, h, STATES, stateName, notice, ask, confirm, popup, withEmoticons, fragment, node } = Hejka;
const { html, render: draw, nothing } = Lit;
const STRANGERS = "Spoza listy";
/** Nazwa grupy do pokazania: grupy wbudowane rdzenia w języku programu (w danych i komendach zostają po polsku). */
const groupLabel = (name) => (name === STRANGERS ? tr("Spoza listy") : name === "Kontakty" ? tr("Kontakty") : name);
const MOBILE = document.documentElement.classList.contains("mobile");

// Pasek przewijania nakładkowy (nie zajmuje miejsca – WebKitGTK) – lista dostaje własny (main.css).
if (!MOBILE) {
  const probe = h("div"); // styl przez CSSOM – CSP (style-src 'self') nie wpuszcza atrybutu style
  Object.assign(probe.style, { position: "absolute", top: "-999px", width: "50px", height: "50px", overflowY: "scroll" });
  document.body.append(probe);
  if (probe.offsetWidth === probe.clientWidth) document.documentElement.classList.add("overlay-scrollbars");
  probe.remove();
}

const view = {
  settings: null,
  accounts: [],
  overview: { accounts: [], own: "unavailable", status: "", groups: [], auth_requests: [] },
  groups: [],
  filter: "",
  selected: null, // {account, jid}
  multi: [], // kilka zaznaczonych kontaktów (Ctrl+klik): [{account, jid}]
};

const err = (e) => notice(e);
// Komunikaty okna głównego (ostrzeżenia, wyniki poleceń) – wpisy widoku „Powiadomienia” zamiast
// pasków; rodzaj wyłączony w ustawieniach albo błąd – pasek jak dawniej.
// Nowy interfejs telefonu (etap 12d M3.3): dodatkowo krótki pasek na dole ekranu (4 s, także nad otwartym
// widokiem, np. błąd wysyłki pliku w rozmowie) – wpis w „Powiadomieniach” zostaje jako historia.
let snack = null;
function snackbar(text) {
  if (!document.documentElement.classList.contains("touch-modern")) return;
  snack?.bar.remove();
  clearTimeout(snack?.timer);
  const bar = node(html`<div class="undo-bar snackbar" role="status"><span class="undo-text">${text}</span><button type="button"
    class="undo-button" @click=${() => bar.remove()}>OK</button></div>`);
  document.body.append(bar);
  snack = { bar, timer: setTimeout(() => bar.remove(), 4000) };
}
Hejka.setNoticeSink((text) => {
  snackbar(text);
  invoke("notice_add", { text })
    .then((added) => { if (!added) Hejka.noticeBar(text); })
    .catch(() => Hejka.noticeBar(text));
});

// ------------------------------------------------------------------ odświeżanie

/** Ustawienia, konta i czekające komunikaty z rdzenia. */
async function loadState() {
  try {
    const [settings, accounts, notices] = await Promise.all([
      invoke("settings_get"), invoke("accounts_list"), invoke("notices_take"),
    ]);
    view.settings = settings;
    view.accounts = accounts;
    // Nowy widok rozmowy (etap 12c): rozmowa na telefonie ma własny nagłówek z „‹” – bez paska widoku.
    document.documentElement.toggleAttribute("data-hk-conv", !settings.chat || settings.chat.header !== false);
    notices.forEach(notice);
  } catch (e) {
    err(e);
  }
  await Promise.all([Hejka.emoticons(), Hejka.skinReady]);
}

let rosterEmoticons = 0; // wersja emotikonów, z którą powstały wiersze listy
async function refreshAll() {
  await loadState();
  resetRosterNodes(); // dodatki (skórka, emotikony) mogły się zmienić – wiersze od nowa
  rosterEmoticons = Hejka.emoticonsVersion();
  await Promise.all([refreshOverview(), refreshRoster()]);
}

/** Zmiana ustawień: wiersze listy od nowa tylko po zmianie emotikonów – opisy są w podpisie wiersza, awatary
 *  i JID przełącza arkusz, a szablony skórki mają własne zdarzenie (`onTemplates`). */
async function refreshSettings() {
  await loadState();
  const version = Hejka.emoticonsVersion();
  if (version !== rosterEmoticons) resetRosterNodes();
  rosterEmoticons = version;
  await Promise.all([refreshOverview(), refreshRoster()]);
}

/** Zmiana kont albo ich stanu (także każda zmiana stanu połączenia): bez budowania wierszy listy od nowa –
 *  zmienione i tak odpadają po podpisie. Ustawienia też od nowa: zmiana opisu dopisuje go do zapamiętanych
 *  (`remember_status`) i ogłasza to tylko tym zdarzeniem. */
async function refreshAccounts() {
  await loadState();
  await Promise.all([refreshOverview(), refreshRoster()]);
}

async function refreshOverview() {
  try {
    view.overview = await invoke("overview");
  } catch (e) {
    err(e);
  }
  renderHeader();
  renderAuthRequests();
}

// Jedno odświeżenie naraz: wołający w trakcie dostają tę samą obietnicę (szukajka czeka na wynik z bieżącym
// tekstem, zanim zaznaczy pierwszy kontakt – wcześniej zaznaczała z poprzedniego wyniku).
let rosterPending = null;
function refreshRoster() {
  rosterPending ||= (async () => {
    await new Promise((r) => requestAnimationFrame(r));
    rosterPending = null;
    rosterLast = performance.now();
    try {
      view.groups = await invoke("roster_view", { filter: view.filter || null });
    } catch (e) {
      err(e);
    }
    renderRoster();
  })();
  return rosterPending;
}

// Zmiany z rdzenia (obecności, lista) – najwyżej jedno odświeżenie na ROSTER_INTERVAL ms. Przy dużej liście
// strumień obecności (dziesiątki na sekundę) odświeżany co klatkę zajmował cały rdzeń procesu okna.
// Pierwsza zmiana po ciszy – od razu; kolejne w odstępie zbierane w jedno odświeżenie na jego końcu.
// Działania użytkownika (szukajka, sortowanie, oznaczenia) wołają refreshRoster wprost – bez czekania.
const ROSTER_INTERVAL = 250;
let rosterLast = -Infinity;
let rosterTimer = 0;
function rosterChanged() {
  if (rosterTimer) return;
  const wait = Math.max(0, rosterLast + ROSTER_INTERVAL - performance.now());
  rosterTimer = setTimeout(() => {
    rosterTimer = 0;
    refreshRoster();
  }, wait);
}

// ------------------------------------------------------------------ nagłówek i pasek stanu

/** Kolejność stanów od najbardziej dostępnego (stan łączny kilku kont). */
const STATE_RANK = ["chatty", "available", "away", "extended_away", "busy"];

/** Stan łączny kont `list`: najbardziej dostępny stan połączonych; inaczej „Rozłączony”/„Łączę”. */
function combinedState(list = view.overview.accounts) {
  const conns = list.map((a) => a.conn.state);
  if (conns.includes("online")) {
    if (list === view.overview.accounts) return view.overview.combined;
    const own = list.filter((a) => a.conn.state === "online").map((a) => a.own);
    return STATE_RANK.find((s) => own.includes(s)) || "available";
  }
  if (conns.includes("connecting") || conns.includes("retrying")) return "connecting";
  return "unavailable";
}

/** Konta Jabber (karta „Ja”); konta sieci z wtyczek (np. GG) mają tylko ikonę na pasku stanu. */
const jabberAccounts = (list) => list.filter((a) => !a.protocol);

/** „1 połączenie”, „2 połączenia”, „5 połączeń”. */
const connections = (n) => trn(n, "{n} połączenie", "{n} połączenia", "{n} połączeń");

// Karta konta „Ja” ze szablonu skórki `account`: przycisk stanu, nazwa, stan, opis i „Zasoby” to elementy
// programu (miejsca) – przenoszone do szablonu, odwołania trzymane tutaj (skórka może któregoś nie użyć).
const ME = {
  "state-button": $("#me-state"), name: $("#me-name"), "state-name": $("#me-state-name"),
  status: $("#me-status"), resources: $("#me-resources"), unread: $("#me-unread"),
};
function renderAccountCard() {
  $("#me").replaceChildren(fragment("account", { slots: ME, cls: "me-body" }));
}

/** Zasoby własnych kont pod opisem na karcie „Ja” (tylko gdy któreś konto jest połączone). */
function renderResources() {
  // Zasoby to pojęcie XMPP – konta sieci z wtyczek (np. GG) ich nie mają.
  const online = view.overview.accounts.filter((a) => a.conn.state === "online" && !a.protocol);
  const n = online.reduce((sum, a) => sum + a.resources.length, 0);
  const el = ME.resources;
  el.hidden = !online.length;
  el.textContent = n ? tr("Zasoby: {connections}", { connections: connections(n) }) : tr("Brak zasobów.");
  el.classList.toggle("some", n > 0);
}

/** Suma nieprzeczytanych wiadomości na karcie „Ja” (etap 11; brak – gdy zero). */
function renderUnreadSum(messages) {
  const el = ME.unread;
  el.hidden = !messages;
  el.textContent = messages ? unreadText(messages) : "";
}

/** Menu zasobów: konta z innymi połączeniami, wybór otwiera rozmowę z „konto/zasób”. */
function resourcesMenu(x, y) {
  const items = [];
  for (const a of view.overview.accounts) {
    if (a.conn.state !== "online" || !a.resources.length) continue;
    if (items.length) items.push(null);
    items.push({ label: a.jid, disabled: true });
    for (const r of a.resources) {
      items.push({ label: `${r.resource} – ${stateName(r.availability)}${r.status ? ` (${r.status.slice(0, 40)})` : ""}`,
        action: () => invoke("chat_open", { account: a.id, jid: `${a.jid}/${r.resource}` }).catch(err) });
    }
  }
  if (items.length) popup(items, x, y);
}

function connText(c) {
  switch (c.state) {
    case "online": return tr("Połączony jako {jid}", { jid: c.jid });
    case "connecting": return tr("Łączenie…");
    case "retrying": return tr("Ponowna próba za {seconds} s ({reason})", { seconds: c.seconds, reason: c.reason });
    case "auth_failed": return tr("Odrzucono logowanie: {reason}", { reason: c.reason });
    default: return tr("Rozłączony");
  }
}

function renderHeader() {
  const all = combinedState();
  // Karta „Ja” – tylko konta Jabber (wzór: sieć GG nie ma karty, tylko ikonę i menu na pasku
  // stanu). Same konta sieci z wtyczek – bez karty.
  const jabber = jabberAccounts(view.accounts);
  const state = jabber.length ? combinedState(jabberAccounts(view.overview.accounts)) : all;
  $("#me").hidden = !jabber.length && view.accounts.length > 0;
  ME["state-button"].querySelector(".status-dot").dataset.status = state;
  $("#compact-btn .status-dot").dataset.status = all;
  Hejka.setFrameIcon(all); // ikona okna w pasku tytułu własnej ramki
  $("#compact-btn").title = tr("Menu – {state}", { state: all === "connecting" ? tr("Łączenie…") : stateName(all) });
  renderCompactLabel();
  ME["state-name"].textContent = state === "connecting" ? tr("Łączenie…") : stateName(state);
  const first = jabber[0];
  const more = jabber.length - 1;
  ME.name.textContent = first ? (more > 0 ? `${first.jid} (+${more})` : first.jid) : tr("Ja");
  ME.name.title = jabber.map((a) => a.jid).join("\n");
  // Awatar pierwszego konta w przycisku stanu karty „Ja” (bez awatara – znak zastępczy skórki).
  const btn = ME["state-button"];
  if (btn.dataset.avatarJid !== (first ? first.jid : "")) {
    btn.classList.add("avatar-img");
    Hejka.fillAvatar(btn, first ? first.jid : "");
  }
  ME.status.textContent = view.overview.status || tr("Wpisz opis…");
  ME.status.classList.toggle("placeholder", !view.overview.status);
  $("#empty").hidden = view.accounts.length > 0;
  renderResources();

  const bar = $("#statusbar");
  draw(view.overview.accounts.map((a) => {
    const s = a.conn.state === "online" ? a.own
      : a.conn.state === "connecting" || a.conn.state === "retrying" ? "connecting" : "unavailable";
    const p = Hejka.protocolOf(a.jid);
    const who = p ? `${p.name} ${Hejka.accountLogin(a.jid)}` : a.jid;
    const title = `${who}: ${connText(a.conn)}${a.conn.state === "online" ? ` – ${stateName(a.own)}` : ""}`
      + (a.status ? `\n${a.status}` : "");
    // Konto sieci z wtyczki: ikona sieci (np. słoneczko GG) w kolorze stanu i od razu wybór stanu.
    return html`<button type="button" class=${`account-state${p ? " net" : ""}`} title=${title}
      @click=${(ev) => { ev.stopPropagation(); (p ? netMenu : accountMenu)(a, ev.clientX, ev.clientY); }}>${Hejka.stateDot(s, a.jid)}</button>`;
  }), bar);
  // Nowy interfejs z dolnym paskiem: stan kont Jabber pokazują karta „Ja” i arkusz menu, a konta sieci
  // z wtyczek (np. GG) zostają na pasku stanu – sam pasek znika tylko, gdy takich kont nie ma.
  bar.classList.toggle("has-net", view.overview.accounts.some((a) => Hejka.protocolOf(a.jid)));
  const toggle = document.querySelector('[data-action="toggle-offline"]');
  if (view.settings) toggle.classList.toggle("checked", view.settings.show_offline);
  const look = document.querySelector('[data-action="system-look"]');
  if (view.settings) look.classList.toggle("checked", view.settings.appearance.system);
}

function accountMenu(a, x, y) {
  const online = a.conn.state === "online" || a.conn.state === "connecting" || a.conn.state === "retrying";
  popup([
    { label: a.jid, disabled: true },
    null,
    { label: tr("Połącz"), icon: "refresh", disabled: online, action: () => invoke("account_connect", { id: a.id, online: true }).catch(err) },
    { label: tr("Rozłącz"), icon: "disconnect", disabled: !online, action: () => invoke("account_connect", { id: a.id, online: false }).catch(err) },
    null,
    // Stan tylko tego konta; menu stanów karty „Ja” ustawia wszystkie konta naraz.
    { label: tr("Stan tego konta"), sub: STATES.map((s) => s && {
      label: s[1],
      checked: a.conn.state === "online" && a.own === s[0],
      action: () => setAccountPresence(a, s[0], a.status),
    }) },
    { label: tr("Zmień opis tego konta…"), icon: "edit", action: () => changeStatus(a) },
    { label: tr("Zmień awatar…"), action: () => invoke("open_avatar_editor", { account: a.id }).catch(err) },
    null,
    { label: tr("Ustawienia konta…"), icon: "settings-accounts", action: () => invoke("open_settings", { page: "accounts" }).catch(err) },
  ], x, y);
}

/** Stany konta sieci z wtyczki: ze stanem „Niewidoczny” (wzór: menu stanów GG) – przed „Rozłączony”;
 * sieć z listą `protocol.states` – tylko jej stany (GG nie ma „Nieobecny”), kreski między grupami zostają. */
function netStates(p) {
  const all = p && p.invisible ? [...STATES.slice(0, -1), ["invisible", tr("Niewidoczny")], ...STATES.slice(-1)] : STATES;
  if (!p || !p.states || !p.states.length) return all;
  const kept = all.filter((s) => !s || s[0] === "unavailable" || p.states.includes(s[0]));
  return kept.filter((s, i) => s || (i > 0 && kept[i - 1] && i < kept.length - 1));
}

/** Ustawienia wtyczki sieci w menu jej ikony (`protocol.menu`; wzór: „Tylko dla znajomych” GG). */
function netToggles(p) {
  return ((p && p.menu) || []).map((t) => ({ label: t.label, checked: t.on, action: async () => {
    try {
      await invoke("plugin_settings_set", { id: p.id, values: { [t.id]: !t.on } });
      await Hejka.loadProtocols();
    } catch (e) {
      err(e);
    }
  } }));
}

/** Menu ikony sieci z wtyczki na pasku stanu (wzór: ikona sieci GG – od razu stany tej sieci). */
function netMenu(a, x, y) {
  const p = Hejka.protocolOf(a.jid);
  const online = a.conn.state === "online" || a.conn.state === "connecting" || a.conn.state === "retrying";
  const states = netStates(p).map((s) => s && {
    label: s[1],
    checked: s[0] === "unavailable" ? !online : a.conn.state === "online" && a.own === s[0],
    action: () => setAccountPresence(a, s[0], a.status),
  });
  const links = (p && p.links) || [];
  const toggles = netToggles(p);
  const commands = netCommands(p);
  popup([
    { label: `${p ? p.name : ""} ${Hejka.accountLogin(a.jid)}`.trim(), disabled: true },
    null,
    ...states,
    null,
    ...(toggles.length ? [...toggles, null] : []),
    { label: tr("Zmień opis…"), icon: "edit", action: () => changeStatus(a) },
    ...(Hejka.hasFeature(p, "avatar") ? [{ label: tr("Zmień awatar…"),
      action: () => invoke("open_avatar_editor", { account: a.id }).catch(err) }] : []),
    // Wzór: „Konferencja GG” – okno z zaznaczaniem kontaktów do zaproszenia (`TfrmCreateChat`).
    ...(Hejka.hasFeature(p, "rooms") ? [{ label: tr("Konferencja {name}…", { name: p.name }), icon: "rooms",
      disabled: a.conn.state !== "online", action: () => conferencePicker(a, p) }] : []),
    ...(links.includes("account") ? [{ label: tr("Moje konto na stronie sieci…"),
      action: () => invoke("protocol_link_open", { id: p.id, kind: "account" }).catch(err) }] : []),
    ...(commands.length ? [null, ...commands, null] : []),
    ...(p ? [{ label: tr("Ustawienia sieci {name}…", { name: p.name }), icon: "settings",
      action: () => invoke("open_plugin_settings", { id: p.id }).catch(err) }] : []),
    { label: tr("Ustawienia konta…"), icon: "settings-accounts", action: () => invoke("open_settings", { page: "accounts" }).catch(err) },
  ], x, y);
}

/** Polecenia wtyczki sieci z menu Program (np. „Losuj rozmówcę GG…”) – także w menu ikony sieci. */
function netCommands(p) {
  return p && typeof HejkaPlugins === "object" ? HejkaPlugins.networkItems(p.id) : [];
}

function stateMenu(x, y) {
  const items = STATES.map((s) => s && {
    label: s[1],
    checked: view.overview.own === s[0],
    action: () => setPresence(s[0], view.overview.status),
  });
  items.push(null, { label: tr("Zmień opis…"), action: changeStatus });
  popup(items, x, y);
}

async function setPresence(availability, status) {
  if (!view.accounts.length) return notice(tr("Najpierw dodaj konto Jabber."));
  try {
    await invoke("presence_set", { availability, status });
  } catch (e) {
    err(e);
  }
  refreshOverview();
}

async function setAccountPresence(a, availability, status) {
  try {
    await invoke("account_presence_set", { id: a.id, availability, status });
  } catch (e) {
    err(e);
  }
  refreshOverview();
}

/** Zmiana opisu wszystkich kont albo – z `a` – jednego konta. */
async function changeStatus(a) {
  const st = view.settings.statuses;
  if (Hejka.m.active()) return changeStatusSheet(a, st);
  const v = await ask({
    title: a ? tr("Zmień opis – {jid}", { jid: Hejka.accountName(a.jid) }) : tr("Zmień opis"),
    fields: [
      { name: "recent", label: tr("Zapamiętane opisy"), type: "select", value: "",
        options: [["", st.recent.length ? tr("— wybierz —") : tr("— brak —")], ...st.recent.map((r) => [r, r.length > 60 ? `${r.slice(0, 60)}…` : r]),
          ...(st.recent.length ? [["__clear__", tr("(wyczyść listę)")]] : [])],
        onchange: (value, form) => { if (value && value !== "__clear__") form.elements.status.value = value; } },
      { name: "status", label: tr("Opis stanu"), type: "textarea", value: a ? a.status : view.overview.status, max: 1024 },
      { name: "remember", label: tr("Automatycznie archiwizuj nowe opisy"), type: "checkbox", value: st.remember },
    ],
  });
  if (v === null) return;
  applyStatusChange(a, st, v);
}

/** Nowy interfejs telefonu (etap 12d R0, arkusz pytania K5): pole opisu na górze, zapamiętane opisy jako lista
 *  do dotknięcia (zamiast listy rozwijanej), „Wyczyść zapamiętane” jako odnośnik. */
async function changeStatusSheet(a, st) {
  let clear = false;
  const v = await Hejka.m.ask({
    title: a ? tr("Zmień opis – {jid}", { jid: Hejka.accountName(a.jid) }) : tr("Zmień opis"),
    ok: tr("Zapisz"),
    fields: [
      { name: "status", label: tr("Opis stanu"), type: "textarea", value: a ? a.status : view.overview.status, max: 1024 },
      { type: "choices", label: tr("Zapamiętane opisy"), options: st.recent.map((r) => [r, r.length > 60 ? `${r.slice(0, 60)}…` : r]),
        onpick: (value, form) => { form.elements.status.value = value; form.elements.status.focus(); } },
      ...(st.recent.length ? [{ type: "link", label: tr("Wyczyść zapamiętane opisy"), onclick: (ev) => {
        clear = true;
        const box = ev.currentTarget.form.querySelector(".ask-choices");
        if (box) box.remove();
        ev.currentTarget.remove();
      } }] : []),
      { name: "remember", label: tr("Automatycznie archiwizuj nowe opisy"), type: "checkbox", value: st.remember },
    ],
  });
  if (v === null) return;
  applyStatusChange(a, st, { ...v, recent: clear ? "__clear__" : "" });
}

async function applyStatusChange(a, st, v) {
  const statuses = { ...st, remember: v.remember, recent: v.recent === "__clear__" ? [] : st.recent };
  if (statuses.remember !== st.remember || v.recent === "__clear__") {
    try {
      view.settings = await invoke("settings_update", { patch: { statuses } });
    } catch (e) {
      err(e);
    }
  }
  const cur = a ? a.own : view.overview.own;
  const own = cur === "unavailable" ? "available" : cur;
  if (a) setAccountPresence(a, own, v.status); else setPresence(own, v.status);
}

// ------------------------------------------------------------------ prośby o autoryzację

function accountJid(id) {
  const a = view.accounts.find((x) => x.id === id);
  return a ? a.jid : "";
}

function renderAuthRequests() {
  const box = $("#auth-requests");
  // Komputer: prośby w osobnym okienku w rogu ekranu (prompts.rs, prompts.js) – także te czekające od startu.
  if (!document.documentElement.classList.contains("mobile")) {
    if (view.overview.auth_requests.length) invoke("prompt_show", { label: "auth-request" }).catch(() => {});
    return;
  }
  draw(view.overview.auth_requests.map((r) => html`<div class="auth-request">
    <p>${r.nick ? html`<b>${r.nick}</b> (${r.jid})` : html`<b>${r.jid}</b>`} ${tr("prosi o autoryzację")}${
      view.accounts.length > 1 ? ` ${tr("(konto {account})", { account: accountJid(r.account) })}` : nothing}</p>
    <div class="row"><button type="button" class="button" @click=${() => answerAuth(r, true)}>${tr("Autoryzuj")}</button><button
      type="button" class="button" @click=${() => answerAuth(r, false)}>${tr("Odrzuć")}</button></div></div>`), box);
}

async function answerAuth(r, grant) {
  try {
    await invoke("auth_answer", { account: r.account, jid: r.jid, grant, addBack: grant });
  } catch (e) {
    err(e);
  }
  refreshOverview();
}

// ------------------------------------------------------------------ lista kontaktów

// Wiersze kontaktów z poprzedniego rysowania: klucz konto+adres+grupa → { sig, el }. Zmiana stanu jednego
// kontaktu (strumień obecności przy dużej liście) nie buduje od nowa setek wierszy – niezmienione wracają
// na miejsce, więc przewijanie nie klatkuje. Zmiana skórki albo ustawień czyści pamięć (resetRosterNodes).
const contactNodes = new Map();
// Sekcje grup: nazwa → { section, head, sig, ref, empty }. Sekcje zostają w drzewie między rysowaniami,
// a ich dzieci są uzgadniane w miejscu (syncChildren) – zmiana jednego kontaktu to kilka operacji na drzewie,
// nie podmiana całej listy (WebKit przeliczał wtedy styl i układ wszystkich wierszy).
const groupNodes = new Map();

// Wirtualizacja listy (pomiar 2026-12-10: 3675 kontaktów w DOM – powrót do widoku, pełna przebudowa i napływ
// obecności po 0,3–1 s). Kontakty grupy idą porcjami po CHUNK_ROWS wierszy (`div.roster-chunk` w sekcji
// grupy); w drzewie są tylko porcje w pobliżu widocznej części listy, reszta to puste bloki o zmierzonej
// (albo szacowanej) wysokości – przewijanie i pasek przewijania bez zmian. Struktura sekcji, nagłówki grup,
// szablony skórek i gesty – jak dotąd (wiersz to nadal `.contact` w `.group`). Tylko telefon: na komputerze
// wszystkie porcje są zawsze narysowane, a `div.roster-chunk` nie bierze udziału w układzie (`display:
// contents`, main.css) – lista wygląda i przewija się jak przed wirtualizacją.
const VIRTUAL = MOBILE;
const CHUNK_ROWS = 40;
// Porcje: klucz grupa+numer → { el, rows, live, height, heightSig }; w kolejności listy – chunkOrder.
const chunkNodes = new Map();
let chunkOrder = [];
// Porcja każdego kontaktu (klucz wiersza → porcja) – zaznaczenie i nawigacja klawiaturą do wiersza poza ekranem.
const chunkOfKey = new Map();
let rowAvg = MOBILE ? 48 : 22; // średnia wysokość wiersza z pomiarów – szacunek dla porcji jeszcze nie rysowanych
let rosterShowDesc = true;

function resetRosterNodes() {
  contactNodes.clear();
  groupNodes.clear();
  chunkNodes.clear();
  chunkOfKey.clear();
  chunkOrder = [];
}

/**
 * Ustawia dzieci `parent` na `want` (te same elementy, w tej kolejności) najmniejszą liczbą przesunięć
 * w typowych przypadkach: nowy albo zmieniony wiersz, wiersz przesunięty w górę albo w dół.
 */
function syncChildren(parent, want) {
  const keep = new Set(want);
  for (const n of [...parent.children]) if (!keep.has(n)) n.remove();
  let cur = parent.firstElementChild;
  for (const w of want) {
    if (cur === w) {
      cur = cur.nextElementSibling;
      continue;
    }
    // Bieżący element przesunął się niżej (np. kontakt przeszedł do mniej dostępnego stanu): wyjęty teraz,
    // wróci na swoje miejsce dalej – zamiast przesuwać w górę wszystkie elementy między.
    if (cur && cur.nextElementSibling === w) {
      const moved = cur;
      cur = w.nextElementSibling;
      moved.remove();
      continue;
    }
    parent.insertBefore(w, cur);
  }
}

/** Nagłówek grupy; obsługa zdarzeń czyta grupę z `ref.g` – aktualnej przy każdym rysowaniu. */
function groupHead(ref) {
  const g = ref.g;
  // Nagłówek ze szablonu skórki (wzór: Contacts/Group.htm).
  const head = fragment("group", {
    values: { name: groupLabel(g.name), online: g.online, total: g.total, count: `(${g.online}/${g.total})`,
      switch: g.collapsed ? "+" : "-", unread: g.unread ? String(g.unread) : "" },
    cls: `group-head${g.online_only ? " online-only" : ""}${g.unread ? " unread" : ""}`,
    on: {
      click: () => toggleGroup(ref.g),
      contextmenu: (ev) => { ev.preventDefault(); groupMenu(ref.g, ev.clientX, ev.clientY); },
    },
    actions: {
      "toggle-group": () => toggleGroup(ref.g),
      "toggle-offline": () => toggleGroupOffline(ref.g),
      menu: (ev) => groupMenu(ref.g, ev.clientX, ev.clientY),
    },
  });
  head.tabIndex = -1;
  return Hejka.moreButton(head, head, tr("Polecenia grupy"));
}

/** Wiersze porcji w drzewie – z pamięci, gdy podpis się nie zmienił (kontaktów ze szablonów skórki). */
function fillChunk(ch) {
  const taken = new Set();
  const items = ch.rows.map((r) => {
    const old = contactNodes.get(r.key);
    // Ten sam kontakt dwa razy w jednej grupie (nie powinno się zdarzyć) – drugi wiersz osobny.
    const el = old && old.sig === r.sig && !taken.has(old.el) ? old.el : contactNode(r.c, r.g, rosterShowDesc);
    taken.add(el);
    contactNodes.set(r.key, { sig: r.sig, el });
    return el;
  });
  syncChildren(ch.el, items);
  ch.el.style.height = "";
  ch.live = true;
}

/** Porcja poza ekranem: pusty blok o wysokości ostatniego pomiaru (albo szacunku z liczby wierszy). */
function emptyChunk(ch, measured) {
  if (measured > 0) {
    ch.height = measured;
    ch.heightSig = ch.sig;
    rowAvg = rowAvg * 0.8 + (measured / ch.rows.length) * 0.2;
  }
  ch.el.replaceChildren();
  ch.live = false;
  const hgt = ch.heightSig === ch.sig ? ch.height : ch.rows.length * rowAvg;
  ch.el.style.height = `${Math.round(hgt)}px`;
}

/**
 * Rysuje porcje w pobliżu widocznej części listy (zapas – ekran w każdą stronę), opróżnia dalekie (dalej niż
 * trzy ekrany). Porcja rysowana nad widokiem (przewijanie w górę) zmienia wysokość – przewinięcie poprawione
 * o różnicę, żeby treść na ekranie nie skakała. Lista ukryta (inny widok) – nic do zrobienia.
 */
function updateRosterWindow() {
  if (!VIRTUAL) return;
  const list = $("#list");
  const lr = list.getBoundingClientRect();
  if (!lr.height) return;
  const near = lr.height;
  const far = lr.height * 3;
  for (const ch of chunkOrder) {
    const r = ch.el.getBoundingClientRect();
    if (!ch.live && r.bottom > lr.top - near && r.top < lr.bottom + near) {
      const above = r.bottom <= lr.top;
      fillChunk(ch);
      if (above) list.scrollTop += ch.el.offsetHeight - r.height;
      const h2 = ch.el.offsetHeight;
      if (h2 > 0) {
        ch.height = h2;
        ch.heightSig = ch.sig;
        rowAvg = rowAvg * 0.8 + (h2 / ch.rows.length) * 0.2;
      }
    } else if (ch.live && (r.bottom < lr.top - far || r.top > lr.bottom + far)) {
      emptyChunk(ch, r.height);
    }
  }
}

let windowFrame = 0;
function rosterWindowSoon() {
  if (windowFrame) return;
  windowFrame = requestAnimationFrame(() => {
    windowFrame = 0;
    updateRosterWindow();
  });
}
$("#list").addEventListener("scroll", rosterWindowSoon, { passive: true });
// Lista znów widoczna (powrót z innego widoku) albo zmiana rozmiaru: od razu, przed narysowaniem klatki –
// inaczej przez klatkę widać pustą listę.
new ResizeObserver(updateRosterWindow).observe($("#list"));

function renderRoster() {
  const box = $("#groups");
  HejkaPinned.show(!view.filter);
  rosterShowDesc = !view.settings || view.settings.show_descriptions;
  const sections = [];
  const present = new Set();
  const usedGroups = new Map();
  const usedChunks = new Map();
  chunkOrder = [];
  chunkOfKey.clear();
  for (const g of view.groups) {
    let gn = groupNodes.get(g.name);
    if (!gn || usedGroups.has(g.name)) gn = { section: h("section", { class: "group" }), ref: { g } };
    gn.ref.g = g;
    const headSig = JSON.stringify([g.name, g.online, g.total, g.collapsed, g.online_only, g.unread]);
    if (gn.sig !== headSig) {
      gn.head = groupHead(gn.ref);
      gn.sig = headSig;
    }
    const parts = [gn.head];
    if (!g.collapsed) {
      // Kontakty ze szablonów skórki (wzór: Contacts/Item.htm, Selected.htm) – porcjami.
      const rows = g.contacts.map((c) => {
        const key = JSON.stringify([c.account, c.jid, g.name]);
        present.add(key);
        // Podpis – wszystko, z czego powstaje wiersz (dane kontaktu, zaznaczenie, opisy).
        return { key, c, g, sig: JSON.stringify([c, isSelected(c), rosterShowDesc, isMulti(c), badgesOf(c)]) };
      });
      for (let i = 0; i * CHUNK_ROWS < rows.length; i++) {
        const ck = `${g.name}\n${i}`;
        let ch = chunkNodes.get(ck);
        if (!ch || usedChunks.has(ck)) ch = { el: h("div", { class: "roster-chunk" }), live: false };
        ch.rows = rows.slice(i * CHUNK_ROWS, (i + 1) * CHUNK_ROWS);
        ch.sig = ch.rows.map((r) => r.key).join("\n");
        if (ch.live || !VIRTUAL) fillChunk(ch);
        else emptyChunk(ch, 0);
        for (const r of ch.rows) if (!chunkOfKey.has(r.key)) chunkOfKey.set(r.key, ch);
        usedChunks.set(ck, ch);
        chunkOrder.push(ch);
        parts.push(ch.el);
      }
      if (!rows.length) parts.push(gn.empty ||= h("p", { class: "group-empty" }, tr("Brak kontaktów")));
    }
    syncChildren(gn.section, parts);
    usedGroups.set(g.name, gn);
    sections.push(gn.section);
  }
  syncChildren(box, sections);
  // Szukajka pokazuje część listy – wiersze i sekcje spoza wyniku zostają w pamięci, żeby zamknięcie szukajki
  // nie budowało ich od nowa. Nieaktualny wiersz i tak odpada po podpisie.
  if (!view.filter) for (const k of contactNodes.keys()) if (!present.has(k)) contactNodes.delete(k);
  if (view.filter) groupNodes.forEach((v, k) => { if (!usedGroups.has(k)) usedGroups.set(k, v); });
  groupNodes.clear();
  usedGroups.forEach((v, k) => groupNodes.set(k, v));
  chunkNodes.clear();
  usedChunks.forEach((v, k) => chunkNodes.set(k, v));
  updateRosterWindow();
}

/** Wiersz kontaktu w drzewie (porcja poza ekranem jest wtedy rysowana) – pierwsza grupa z kontaktem. */
function contactRow(c) {
  for (const g of view.groups) {
    if (g.collapsed) continue;
    const key = JSON.stringify([c.account, c.jid, g.name]);
    const ch = chunkOfKey.get(key);
    if (!ch) continue;
    if (!ch.live) fillChunk(ch);
    const n = contactNodes.get(key);
    return n && n.el.isConnected ? n.el : null;
  }
  return null;
}

const isSelected = (c) => view.selected && view.selected.account === c.account && view.selected.jid === c.jid;

// Kilka zaznaczonych kontaktów (API 3 wtyczek, wzór: menu zaznaczonych kontaktów `MultiPopup`): Ctrl+klik
// dokłada albo zdejmuje kontakt, zwykły klik wraca do jednego. Menu zaznaczonych ma polecenia wtyczek
// miejsca „contacts” (do 100 kontaktów).
const MAX_MULTI = 500; // jak `batch::MAX_BATCH` w rdzeniu
const sameContact = (a, b) => a.account === b.account && a.jid === b.jid;
// Telefon: przytrzymanie kontaktu włącza tryb zaznaczania (pasek z liczbą, menu i ✕) – dotknięcie dokłada
// albo zdejmuje kontakt, przytrzymanie otwiera menu zaznaczonych; Wstecz albo ✕ kończy tryb.
let selectMode = false;
const isMulti = (c) => (view.multi.length > 1 || selectMode) && view.multi.some((m) => sameContact(m, c));
function markMulti() {
  document.querySelectorAll(".contact.multi").forEach((e) => e.classList.remove("multi"));
  const bar = $("#select-bar");
  if (bar) {
    bar.hidden = !selectMode;
    $("#select-count").textContent = tr("Zaznaczone: {count}", { count: view.multi.length });
  }
  if (view.multi.length < 2 && !selectMode) return;
  for (const m of view.multi) {
    const el = contactRow(m);
    if (el) el.classList.add("multi");
  }
}
function clearMulti() {
  if (!view.multi.length && !selectMode) return;
  selectMode = false;
  view.multi = [];
  markMulti();
}
function toggleMulti(c) {
  if (!view.multi.length && view.selected) view.multi = [{ ...view.selected }];
  const i = view.multi.findIndex((m) => sameContact(m, c));
  if (i >= 0) view.multi.splice(i, 1);
  else if (view.multi.length < MAX_MULTI) view.multi.push({ account: c.account, jid: c.jid });
  else notice(tr("Najwięcej {max} zaznaczonych kontaktów", { max: MAX_MULTI }));
  if (selectMode && !view.multi.length) return clearMulti();
  const keep = view.multi.slice();
  select(c);
  view.multi = keep;
  markMulti();
}
/** Konferencja sieci z wtyczki (API 3, `rooms`) z kontaktami jednego konta tej sieci. */
function conferenceItem(list) {
  const p = list.length && Hejka.protocolOf(list[0].jid);
  if (!Hejka.hasFeature(p, "rooms") || list.some((c) => c.account !== list[0].account || Hejka.protocolOf(c.jid) !== p)) {
    return undefined;
  }
  return { label: tr("Konferencja {name}…", { name: p.name }), icon: "rooms", action: () =>
    invoke("protocol_room_create", { account: list[0].account, jids: list.map((c) => c.jid) })
      .then(() => notice(tr("Zakładanie konferencji {name}…", { name: p.name }))).catch(err) };
}
/** Najwięcej kontaktów w oknie wyboru uczestników konferencji (dostępni pierwsi). */
const MAX_PICK = 60;

/** Okno „Konferencja <sieć>”: kontakty konta sieci z wtyczki do zaznaczenia i zaproszenia. */
async function conferencePicker(a, p) {
  const seen = new Set();
  const list = view.groups.flatMap((g) => g.contacts)
    .filter((c) => c.account === a.id && !seen.has(c.jid) && seen.add(c.jid));
  if (!list.length) return notice(tr("Lista kontaktów {name} jest pusta.", { name: p.name }));
  list.sort((x, y) => Number(x.availability === "unavailable") - Number(y.availability === "unavailable")
    || x.name.localeCompare(y.name, I18n.language));
  const shown = list.slice(0, MAX_PICK);
  const v = await ask({ title: tr("Konferencja {name}", { name: p.name }),
    text: list.length > shown.length
      ? tr("Zaznacz kontakty, które chcesz zaprosić do rozmowy konferencyjnej: (pierwsze {shown} z {total})", { shown: shown.length, total: list.length })
      : tr("Zaznacz kontakty, które chcesz zaprosić do rozmowy konferencyjnej:"),
    fields: shown.map((c, i) => ({ name: `c${i}`, type: "checkbox", label: c.name || c.jid })), ok: tr("Zaproś") });
  if (!v) return;
  const jids = shown.filter((_, i) => v[`c${i}`]).map((c) => c.jid);
  if (!jids.length) return notice(tr("Nie zaznaczono żadnego kontaktu."));
  invoke("protocol_room_create", { account: a.id, jids })
    .then(() => notice(tr("Zakładanie konferencji {name}…", { name: p.name }))).catch(err);
}
/** Telefon: przytrzymanie – początek trybu zaznaczania z tym kontaktem. */
function startSelect(c) {
  selectMode = true;
  view.multi = [{ account: c.account, jid: c.jid }];
  select(c);
  markMulti();
}
/** Menu trybu zaznaczania: jeden kontakt – zwykłe menu kontaktu, kilka – menu zaznaczonych. */
function selectionMenu(x, y) {
  if (view.multi.length > 1) return multiMenu(x, y);
  for (const g of view.groups) {
    const c = view.multi[0] && g.contacts.find((v) => sameContact(v, view.multi[0]));
    if (c) return contactMenu(c, g, x, y);
  }
}
/**
 * Menu kilku zaznaczonych kontaktów (etap 12a – zbiorowe zarządzanie): wiadomość do wszystkich, grupy,
 * autoryzacja, blokowanie, eksport i usunięcie – jedno polecenie rdzenia (`contacts_batch`) z podsumowaniem.
 */
function multiMenu(x, y) {
  const list = view.multi.slice();
  const n = list.length;
  const items = typeof HejkaPlugins === "object" ? HejkaPlugins.contactsItems(list) : [];
  const conf = conferenceItem(list);
  if (conf) items.unshift(conf);
  const contacts = list.map((m) => view.groups.flatMap((g) => g.contacts).find((c) => sameContact(c, m))).filter(Boolean);
  const batch = (op, question) => async () => {
    if (question && !(await confirm(tr("Zaznaczone kontakty"), question))) return;
    try {
      notice(await invoke("contacts_batch", { targets: list, op }));
      clearMulti();
    } catch (e) {
      err(e);
    }
  };
  const inGroups = [...new Set(contacts.flatMap((c) => serverGroups(c)))].sort((a, b) => a.localeCompare(b, I18n.language));
  const toGroup = (op) => [
    { label: tr("Nowa grupa…"), action: async () => {
      const v = await ask({ title: tr("Dodaj grupę"), fields: [{ name: "name", label: tr("Nazwa grupy"), max: 256 }],
        validate: (v) => (v.name.trim() ? null : tr("Podaj nazwę grupy")) });
      if (v) batch({ op, group: v.name.trim() })();
    } },
    null,
    ...groupChoices([STRANGERS]).map((name) => ({ label: groupLabel(name), action: batch({ op, group: name }) })),
  ];
  popup([
    { label: tr("Zaznaczone kontakty: {n}", { n }), disabled: true },
    null,
    { label: tr("Wiadomość do zaznaczonych…"), icon: "message", bold: true, action: () => messageSelected(list) },
    ...items,
    null,
    { label: tr("Przenieś do"), sub: toGroup("move") },
    { label: tr("Skopiuj do"), sub: toGroup("copy") },
    { label: tr("Usuń z grupy"), disabled: !inGroups.length,
      sub: inGroups.map((g) => ({ label: g, action: batch({ op: "ungroup", group: g }) })) },
    { label: tr("Autoryzacja"), sub: [
      { label: tr("Nadaj autoryzację"), action: batch({ op: "grant_auth" }) },
      { label: tr("Cofnij autoryzację…"), action: batch({ op: "revoke_auth" },
        tr("Czy cofnąć autoryzację {n} kontaktom? Nie będą widzieć twojego stanu.", { n })) },
      { label: tr("Poproś ponownie o autoryzację"), action: batch({ op: "request_auth" }) },
    ] },
    { label: tr("Zablokuj…"), icon: "block", action: batch({ op: "block" }, tr("Czy zablokować {n} kontaktów?", { n })) },
    { label: tr("Odblokuj"), action: batch({ op: "unblock" }) },
    { label: tr("Eksportuj zaznaczone…"), icon: "import-export", action: () => exportSelected(list) },
    null,
    { label: tr("Usuń z listy ({n})…", { n }), icon: "delete", danger: true,
      action: batch({ op: "remove" }, tr("Czy na pewno usunąć {n} kontaktów z listy?", { n })) },
    null,
    { label: tr("Usuń zaznaczenie"), action: clearMulti },
  ], x, y, { head: { name: tr("Zaznaczone kontakty: {n}", { n }) } });
}

/** Wiadomość do zaznaczonych (wzór: „Wyślij do grupy”). */
async function messageSelected(list) {
  const v = await ask({
    title: tr("Wiadomość do zaznaczonych ({count})", { count: list.length }),
    fields: [
      { name: "body", label: tr("Treść"), type: "textarea", max: 65536 },
      { name: "archive", label: tr("Zapisz wiadomość w archiwum wiadomości"), type: "checkbox", value: true },
    ],
    ok: tr("Wyślij"),
    validate: (v) => (v.body.trim() ? null : tr("Wpisz treść wiadomości")),
  });
  if (v === null) return;
  try {
    notice(await invoke("contacts_message", { targets: list, body: v.body, archive: v.archive }));
  } catch (e) {
    err(e);
  }
}

/** Eksport zaznaczonych (kontakty jednego konta – plik eksportu opisuje jedno konto). */
async function exportSelected(list) {
  const accounts = [...new Set(list.map((c) => c.account))];
  if (accounts.length > 1) return notice(tr("Eksport obejmuje kontakty jednego konta – zaznacz kontakty jednego konta."));
  const v = await ask({ title: tr("Eksport zaznaczonych"), fields: [{ name: "format", label: tr("Format:"), type: "select",
    value: "json", options: [["json", tr("Kontakty Hejka IM (JSON)")], ["csv", "CSV"]] }], ok: tr("Zapisz…") });
  if (!v) return;
  invoke("impexp_export", { account: accounts[0], csv: v.format === "csv", jids: list.map((c) => c.jid) }).catch(err);
}

/** Shift+klik: zakres od zaznaczonego kontaktu do klikniętego. */
function selectRange(c) {
  const all = visibleContacts();
  const from = view.selected ? all.findIndex((x) => sameContact(x, view.selected)) : -1;
  const to = all.findIndex((x) => sameContact(x, c));
  if (from < 0 || to < 0) return toggleMulti(c);
  const [a, b] = from < to ? [from, to] : [to, from];
  const range = all.slice(a, b + 1).slice(0, MAX_MULTI);
  view.multi = range.filter((x, i) => range.findIndex((y) => sameContact(x, y)) === i)
    .map((x) => ({ account: x.account, jid: x.jid }));
  markMulti();
}
/** Ctrl+A: wszystkie kontakty grupy zaznaczonego kontaktu (bez zaznaczonego – pierwszej grupy). */
function selectGroupAll() {
  const g = view.groups.find((x) => view.selected && x.contacts.some((c) => sameContact(c, view.selected)))
    || view.groups.find((x) => x.contacts.length);
  if (!g) return;
  if (!view.selected) select(g.contacts[0]);
  view.multi = g.contacts.slice(0, MAX_MULTI).map((x) => ({ account: x.account, jid: x.jid }));
  markMulti();
}

// Znaczki wtyczek przy kontaktach (API 3, `contact-badge`): krótki tekst albo ikona z paczki wtyczki.
let contactBadges = [];
const badgesOf = (c) => contactBadges.filter((b) => b.account === c.account && b.jid === c.jid);
async function loadContactBadges() {
  try {
    contactBadges = await invoke("plugin_contact_badges");
  } catch (_) {
    contactBadges = [];
  }
  renderRoster();
}
listen("plugins-contact-badges", loadContactBadges);
listen("plugins-ui-changed", loadContactBadges);
listen("plugins-changed", loadContactBadges);
document.addEventListener("hejka-addon-icons", loadContactBadges);

/** Utwór w dymku kontaktu: tytuł, źródło, czas trwania (wzór: „Tytuł”, „Czas trwania”). */
function tuneTip(t) {
  if (!t) return null;
  const len = t.length ? `${Math.floor(t.length / 60)}:${String(t.length % 60).padStart(2, "0")}` : "";
  return node(html`<div class="tip-tune"><div>${tr("Słucha: {title}", { title: t.title })}</div>${t.source ? html`<div class="dim">${tr("Źródło: {source}", { source: t.source })}</div>` : nothing}${
    len ? html`<div class="dim">${tr("Czas trwania: {len}", { len })}</div>` : nothing}</div>`);
}

function contactNode(c, g, showDesc) {
  const sel = isSelected(c);
  const vcard = () => invoke("open_vcard", { account: c.account, jid: c.jid }).catch(err);
  const el = fragment(sel ? ["contact-selected", "contact"] : "contact", {
    values: { name: c.name, jid: c.jid, state: c.availability, "state-name": stateName(c.availability),
      "status-text": c.status || "", unread: c.unread ? String(c.unread) : "" },
    slots: {
      // Nieprzeczytane (etap 11): znak wiadomości zamiast ikony stanu i licznik.
      "state-icon": c.unread ? unreadMark(c.unread) : Hejka.stateDot(c.availability, c.jid),
      unread: c.unread ? h("span", { class: "unread-count", title: unreadText(c.unread) }, String(c.unread)) : null,
      marks: [
        c.pending_out ? h("span", { class: "pending", title: tr("Czeka na autoryzację") }, " ?") : null,
        c.notify_online ? h("span", { class: "mark", title: tr("Daj mi znać, gdy będzie dostępny") }, " ⏰") : null,
        ...badgesOf(c).map((b) => h("span", { class: "contact-badge", title: tr("Wtyczka „{plugin}”", { plugin: b.plugin }) },
          b.icon ? h("img", { src: Hejka.iconUrl(b.icon), alt: "" }) : b.text)),
      ],
      // Słuchany utwór (XEP-0118, wzór: „słucha …”) – w miejscu opisu, gdy opisu brak.
      status: !showDesc ? null
        : c.status ? h("span", { class: "contact-status" }, withEmoticons(c.status, "descriptions"))
        : c.tune ? h("span", { class: "contact-status contact-tune" }, tr("słucha {title}", { title: c.tune.title })) : null,
      // JID pod nazwą (opcja „Wyświetlaj identyfikator JID” – zawsze albo przy zaznaczonym; arkusz), gdy różny od nazwy.
      jid: c.name !== c.jid ? h("span", { class: "contact-jid" }, c.jid) : null,
      // Awatar (XEP-0153/0084) – widoczność według opcji „Pokazuj awatary” (arkusz, data-hk-opt-avatars).
      avatar: Hejka.avatarNode(c.jid, "avatar contact-avatar"),
    },
    cls: `contact${sel ? " selected" : ""}${isMulti(c) ? " multi" : ""}${c.vip ? " vip" : ""}${c.unread ? " unread" : ""}`,
    data: { account: c.account, jid: c.jid },
    on: {
      // Telefon: dotknięcie otwiera rozmowę (podwójnego kliknięcia nie ma), przytrzymanie – menu.
      click: (ev) => (MOBILE ? (selectMode ? toggleMulti(c) : openChat(c, ev.clientX, ev.clientY))
        : ev.shiftKey ? selectRange(c) : ev.ctrlKey || ev.metaKey ? toggleMulti(c) : (clearMulti(), select(c))),
      dblclick: (ev) => openChat(c, ev.clientX, ev.clientY),
      contextmenu: (ev) => {
        ev.preventDefault();
        hideTip();
        if (MOBILE && !selectMode) return startSelect(c);
        if (MOBILE && !isMulti(c)) return toggleMulti(c);
        if (MOBILE) return selectionMenu(ev.clientX, ev.clientY);
        if (isMulti(c)) return multiMenu(ev.clientX, ev.clientY);
        clearMulti();
        select(c);
        contactMenu(c, g, ev.clientX, ev.clientY);
      },
      mouseenter: (ev) => { if (!MOBILE) armTip(c, ev.currentTarget); },
      mouseleave: hideTip,
    },
    actions: {
      open: () => openChat(c),
      menu: (ev) => { hideTip(); select(c); contactMenu(c, g, ev.clientX, ev.clientY); },
      vcard,
      avatar: vcard,
    },
  });
  el.tabIndex = -1;
  return el;
}

/** „1 nieprzeczytana wiadomość”, „3 nieprzeczytane wiadomości”, „5 nieprzeczytanych wiadomości”. */
const unreadText = (n) => trn(n, "{n} nieprzeczytana wiadomość", "{n} nieprzeczytane wiadomości", "{n} nieprzeczytanych wiadomości");

/** Znak nieprzeczytanej wiadomości w miejscu ikony stanu (ikona skórki „unread”, bez niej – koperta). */
function unreadMark(n) {
  return h("span", { class: "status-dot unread-mark", dataset: { status: "unread" }, title: unreadText(n),
    "aria-label": unreadText(n) });
}

/** Tytuł okna listy z liczbą nieprzeczytanych („Hejka IM (3)”). */
let unreadTitle = null;
async function refreshUnread() {
  let sum;
  try {
    sum = await invoke("unread_summary");
  } catch {
    return;
  }
  const title = sum.messages ? tr("Hejka IM ({count})", { count: sum.messages }) : "Hejka IM";
  if (title !== unreadTitle) {
    unreadTitle = title;
    window.__TAURI__.window.getCurrentWindow().setTitle(title).catch(() => { document.title = title; });
  }
  renderUnreadSum(sum.messages);
  document.dispatchEvent(new CustomEvent("hejka-unread", { detail: sum }));
}

let selectedTimer = 0;
function select(c) {
  const changed = !isSelected(c);
  view.selected = { account: c.account, jid: c.jid };
  // Wtyczki (API 2, contacts.read): „contact-selected”, po chwili – nie przy każdym kroku strzałką.
  if (changed) {
    clearTimeout(selectedTimer);
    selectedTimer = setTimeout(() => invoke("plugin_contact_selected", { account: c.account, jid: c.jid })
      .catch(() => {}), 300);
  }
  // Skórka z osobnym szablonem zaznaczonego kontaktu (wzór: Contacts/Selected.htm) – lista od nowa.
  if (Hejka.hasTemplate("contact-selected")) renderRoster();
  document.querySelectorAll(".contact.selected").forEach((e) => e.classList.remove("selected"));
  const el = contactRow(c);
  if (el) { el.classList.add("selected"); el.scrollIntoView({ block: "nearest" }); }
}

function visibleContacts() {
  return view.groups.flatMap((g) => (g.collapsed ? [] : g.contacts));
}

/** Dostępne zasoby kontaktu i stan zakładki (`contact_chat_targets`); sieć z wtyczki – bez zasobów. */
async function chatTargets(c) {
  if (Hejka.protocolOf(c.jid)) return { open: false, resources: [] };
  try {
    return await invoke("contact_chat_targets", { account: c.account, jid: c.jid });
  } catch {
    return { open: false, resources: [] };
  }
}

/** Pozycje wyboru zasobu: najwyższy priorytet pierwszy i pogrubiony (domyślny); wybór – rozmowa z „kontakt/zasób”. */
function resourceItems(c, resources) {
  return resources.slice(0, 20).map((r, i) => ({
    label: r.resource, state: r.availability, bold: i === 0,
    action: () => invoke("chat_open", { account: c.account, jid: `${c.jid}/${r.resource}` }).catch(err),
  }));
}

/** Pozycja „Rozmowa głosowa/wideo”: przy kilku dostępnych zasobach – podmenu z wyborem urządzenia. */
function callItem(c, resources, video) {
  const call = (jid) => invoke("call_start", { account: c.account, jid, video }).catch(err);
  const item = { label: video ? tr("Rozmowa wideo") : tr("Rozmowa głosowa"), icon: video ? "call-video" : "call", action: () => call(c.jid) };
  if (resources.length < 2) return item;
  return { ...item, sub: [
    { label: tr("Wszystkie urządzenia"), bold: true, action: () => call(c.jid) },
    null,
    ...resources.slice(0, 20).map((r) => ({ label: r.resource, state: r.availability, action: () => call(`${c.jid}/${r.resource}`) })),
  ] };
}

/**
 * Dwuklik (telefon: dotknięcie) kontaktu: zakładka z kontaktem otwarta – przejście do niej; jeden dostępny zasób
 * albo żaden – rozmowa z kontaktem; kilka – menu zasobów przy kursorze (`x`, `y`; bez nich – rozmowa z kontaktem).
 */
/** „Napisz”: rozmowa z fokusem pola pisania – na telefonie w nowym interfejsie klawiatura otwiera się tylko
 *  po tym zamiarze (znacznik czyta chat.js, `autoFocus`; etap 12d M3.1), nie po samym dotknięciu wiersza. */
function writeChat(c) {
  views.markWrite();
  openChat(c);
}

async function openChat(c, x, y) {
  if (x !== undefined) {
    const t = await chatTargets(c);
    if (!t.open && t.resources.length > 1) {
      popup(resourceItems(c, t.resources), x, y, { head: { jid: c.jid, name: c.name, state: c.availability,
        sub: tr("Wybierz zasób rozmowy"), desc: "" } });
      return;
    }
  }
  invoke("chat_open", { account: c.account, jid: c.jid }).catch(err);
}

async function toggleGroup(g) {
  try {
    await invoke("group_collapse", { name: g.name, collapsed: !g.collapsed });
  } catch (e) {
    err(e);
  }
}

/** Kropka w nagłówku grupy: w grupie tylko dostępne kontakty albo wszystkie (wzór: CC_EXECVIS). */
async function toggleGroupOffline(g) {
  try {
    await invoke("group_online_only", { name: g.name, onlineOnly: !g.online_only });
  } catch (e) {
    err(e);
  }
}

function groupChoices(exclude) {
  return view.overview.groups.filter((x) => !exclude.includes(x));
}

async function contactMenu(c, g, x, y) {
  // Kilka dostępnych zasobów: „Wiadomość” z podmenu zasobów (wzór: wybór zasobu w menu kontaktu).
  const targets = await chatTargets(c);
  const many = targets.resources.length > 1;
  const own = c.groups.filter((n) => n !== STRANGERS);
  const stranger = c.groups.includes(STRANGERS);
  const target = (label, move) => [
    { label: tr("Dodaj grupę…"), action: () => newGroupFor(c, g, move) },
    null,
    ...groupChoices(own).map((name) => ({ label: groupLabel(name), action: () => moveContact(c, g, name, move) })),
  ];
  // Sieć z wtyczki: tylko to, co sieć ma (`protocol.features`); zapytania XMPP – szare.
  const p = Hejka.protocolOf(c.jid);
  const noVcard = Boolean(p && p.api >= 3 && !Hejka.hasFeature(p, "vcard"));
  const noBlock = Boolean(p && (p.api < 2 || (p.api >= 3 && !Hejka.hasFeature(p, "blocking"))));
  const login = p ? c.jid.split("@")[0] : c.jid;
  popup([
    { label: tr("Wiadomość"), icon: "message", bold: true, quick: !many, quickLabel: tr("Napisz"), action: () => writeChat(c),
      sub: many ? [{ label: tr("Do kontaktu"), action: () => openChat(c) }, null, ...resourceItems(c, targets.resources)] : undefined },
    c.unread ? { label: tr("Oznacz jako przeczytane"), action: () => invoke("unread_mark_read", { account: c.account, jid: c.jid }).catch(err) } : undefined,
    // Rozmowa głosowa i wideo (wzór: „Rozmowa głosowa” w menu kontaktu) – kontakty Jabber i sieci
    // wtyczki z funkcją `calls`.
    // Kilka dostępnych zasobów: podmenu „Wszystkie urządzenia” (dzwonią wszystkie) albo jedno urządzenie.
    !p || Hejka.hasFeature(p, "calls") ? callItem(c, targets.resources, false) : undefined,
    !p || Hejka.hasFeature(p, "calls") ? callItem(c, targets.resources, true) : undefined,
    null,
    { label: tr("Archiwum"), icon: "history", quick: true, action: () => invoke("open_archive", { account: c.account, jid: c.jid }).catch(err) },
    { label: tr("Wizytówka"), icon: "vcard", quick: true, disabled: noVcard, action: () => invoke("open_vcard", { account: c.account, jid: c.jid }).catch(err) },
    stranger ? { label: tr("Dodaj do listy kontaktów…"), icon: "contact-add", action: () => addContact(c.account, c.jid) } : undefined,
    // Sieć z zaproszeniami (`invite`, np. GG): zaproszenie kontaktu z listy – potwierdza wtyczka.
    !stranger && Hejka.hasFeature(p, "invite") ? { label: tr("Zaproś do znajomych"), icon: "contact-add",
      action: () => invoke("chat_add_contact", { account: c.account, jid: c.jid, name: c.name }).catch(err) } : undefined,
    conferenceItem([c]),
    HejkaPinned.item(c),
    ...HejkaFlags.items(c),
    { label: tr("Zmień nazwę…"), icon: "edit", disabled: stranger, action: () => renameContact(c) },
    { label: tr("Przenieś do"), disabled: stranger, sub: target(tr("Przenieś do"), true) },
    { label: tr("Skopiuj do"), disabled: stranger, sub: target(tr("Skopiuj do"), false) },
    { label: tr("Kopiuj"), icon: "copy", sub: [
      { label: p ? p.login.label : tr("Identyfikator"), action: () => copy(p && p.copy_login ? login : c.jid) },
      { label: tr("Opis stanu"), disabled: !c.status, action: () => copy(c.status) },
      { label: tr("Pseudonim"), action: () => copy(c.name) },
    ] },
    { label: tr("Więcej"), disabled: stranger, sub: [
      { label: tr("Poproś ponownie o autoryzację"), action: () => invoke("contact_request_auth", { account: c.account, jid: c.jid }).then(() => notice(tr("Wysłano prośbę o autoryzację do {jid}", { jid: c.jid }))).catch(err) },
      { label: tr("Wyślij autoryzację"), action: () => invoke("auth_answer", { account: c.account, jid: c.jid, grant: true, addBack: false }).catch(err) },
      { label: tr("Cofnij autoryzację"), action: () => invoke("auth_answer", { account: c.account, jid: c.jid, grant: false, addBack: false }).catch(err) },
      null,
      { label: tr("Wersja programu"), action: () => invoke("contact_query", { account: c.account, jid: c.jid, query: "version" }).catch(err), disabled: Boolean(p) },
      { label: tr("Ostatnia aktywność"), action: () => invoke("contact_query", { account: c.account, jid: c.jid, query: "last_activity" }).catch(err), disabled: Boolean(p) },
      { label: tr("Czas u kontaktu"), action: () => invoke("contact_query", { account: c.account, jid: c.jid, query: "time" }).catch(err), disabled: Boolean(p) },
      { label: tr("Komendy Ad-Hoc"), disabled: Boolean(p), action: () => invoke("contact_adhoc", { account: c.account, jid: c.jid }).catch(err) },
      null,
      { label: tr("VIP"), checked: c.vip, action: () => toggleMark("vip", c) },
      { label: tr("Zawsze widoczny"), checked: c.always_visible, action: () => toggleMark("always_visible", c) },
      { label: tr("Daj mi znać, gdy będzie dostępny"), checked: c.notify_online, disabled: c.availability !== "unavailable" && !c.notify_online,
        action: () => toggleMark("notify_online", c) },
    ] },
    null,
    isBlocked(c)
      ? { label: tr("Odblokuj"), icon: "block", action: () => invoke("blocked_set", { account: c.account, jids: [c.jid], block: false }).catch(err) }
      : { label: tr("Zablokuj"), icon: "block", disabled: noBlock, action: () => blockContact(c) },
    { label: tr("Usuń"), icon: "delete", danger: true, action: () => removeContact(c, g) },
    ...(typeof HejkaPlugins === "object" ? HejkaPlugins.contactItems({ account: c.account, jid: c.jid }) : []),
  ].filter((i) => i !== undefined), x, y, {
    // Telefon (arkusz akcji): nagłówek kontaktu – stan, opis i adres.
    head: { jid: c.jid, name: c.name, state: c.availability,
      sub: [stateName(c.availability), c.name !== c.jid ? c.jid : ""].filter(Boolean).join(" · "), desc: c.status || "" },
  });
  if (MOBILE) tipIntoHead(c);
}

/** Oznaczenie kontaktu (VIP, zawsze widoczny, „Daj mi znać”) – w ustawieniach. */
async function toggleMark(kind, c) {
  const marks = { ...view.settings.marks };
  const key = c.jid.toLowerCase();
  const list = marks[kind].filter((j) => j !== key);
  if (list.length === marks[kind].length) list.push(key);
  marks[kind] = list;
  try {
    view.settings = await invoke("settings_update", { patch: { marks } });
  } catch (e) {
    err(e);
  }
  refreshRoster();
}

// ------------------------------------------------------------------ podpowiedź kontaktu (wzór frmTooltip)

let tipTimer = null;
const TIP_SUB = { none: tr("Brak"), to: tr("Do"), from: tr("Od"), both: tr("Obustronna") };
/** Zasoby kontaktu i dopiski wtyczek z `contact_tip` – w podpowiedzi i (telefon) w nagłówku menu kontaktu. */
function tipResources(info) {
  const res = Array.isArray(info.resources) ? info.resources.slice(0, 20) : [];
  return [...(res.length ? [html`<div class="dim">${tr("Zasoby:")}</div>`,
    ...res.map(([r, a, st]) => html`<div class="tip-res">${r} – ${stateName(a)}${st ? `: ${st}` : ""}</div>`)] : []),
  // Dopiski wtyczek (API 2) – tylko tekst, z nazwą wtyczki w podpowiedzi.
  ...(info.plugins || []).map((p) => html`<div class="tip-plugin" title=${p.plugin}>${p.text}</div>`)].map(node);
}
/** Telefon: podpowiedzi (najechania) nie ma – zasoby i autoryzacja dochodzą do nagłówka otwartego menu kontaktu. */
function tipIntoHead(c) {
  const head = document.querySelector(".action-sheet .object-head .sheet-title, .popup.root .object-head .sheet-title");
  if (!head) return;
  invoke("contact_tip", { account: c.account, jid: c.jid }).then((info) => {
    if (!info || !head.isConnected) return;
    head.append(node(html`<div class="sheet-tip">${tr("Autoryzacja: {subscription}", { subscription: TIP_SUB[info.subscription] || info.subscription })}</div>`),
      ...tipResources(info).map((el) => (el.classList.add("sheet-tip"), el)));
    // Zwykłe menu urosło o dopisane wiersze – dalej w całości na ekranie.
    const menu = head.closest(".popup.root");
    const r = menu && menu.getBoundingClientRect();
    if (r && r.bottom > innerHeight) menu.style.top = `${Math.max(0, innerHeight - r.height - 2)}px`;
  }).catch(() => {});
}
function armTip(c, el) {
  hideTip();
  tipTimer = setTimeout(() => showTip(c, el), 700);
}
function hideTip() {
  clearTimeout(tipTimer);
  const t = $("#tip");
  if (t) t.remove();
}
async function showTip(c, el) {
  let info;
  try {
    info = await invoke("contact_tip", { account: c.account, jid: c.jid });
  } catch {
    return;
  }
  if (!info || !el.isConnected) return;
  // Ze szablonu skórki `tooltip` (wzór: frmTooltip); zasoby i opis tworzy program.
  const tip = fragment("tooltip", {
    values: { name: info.name, jid: info.jid, state: c.availability, "state-name": stateName(c.availability),
      "status-text": c.status || "", subscription: TIP_SUB[info.subscription] || info.subscription },
    slots: {
      status: [c.status ? node(html`<div class="tip-status">${c.status}</div>`) : null, tuneTip(c.tune)],
      resources: tipResources(info),
    },
    cls: "tooltip",
  });
  tip.id = "tip";
  tip.setAttribute("role", "tooltip");
  document.body.append(tip);
  const r = el.getBoundingClientRect();
  const w = tip.getBoundingClientRect();
  tip.style.left = `${Math.max(2, Math.min(r.left + 24, innerWidth - w.width - 2))}px`;
  tip.style.top = `${r.bottom + w.height + 2 > innerHeight ? Math.max(2, r.top - w.height - 2) : r.bottom + 2}px`;
}
document.getElementById("list").addEventListener("scroll", hideTip, { passive: true });

function isBlocked(c) {
  const list = (view.overview.blocked || {})[c.account] || [];
  return list.includes(c.jid);
}

async function blockContact(c) {
  if (!await confirm(tr("Zablokuj"), tr("Czy na pewno zablokować {name}? Nie będziesz otrzymywać od niego wiadomości ani stanów.", { name: c.name }))) return;
  invoke("blocked_set", { account: c.account, jids: [c.jid], block: true }).catch(err);
}

function copy(text) {
  navigator.clipboard.writeText(text).catch(() => notice(tr("Nie udało się skopiować do schowka")));
}

/** Grupy kontaktu bez grupy domyślnej (serwer nie zna „Kontakty”). */
function serverGroups(c) {
  return c.groups.filter((n) => n !== "Kontakty" && n !== STRANGERS);
}

async function moveContact(c, from, to, move) {
  let groups = serverGroups(c);
  if (move) groups = groups.filter((n) => n !== from.name);
  if (!groups.includes(to)) groups.push(to);
  try {
    await invoke("contact_update", { account: c.account, jid: c.jid, name: c.name === c.jid ? null : c.name, groups });
  } catch (e) {
    err(e);
  }
}

async function newGroupFor(c, from, move) {
  const v = await ask({ title: tr("Dodaj grupę"), fields: [{ name: "name", label: tr("Nazwa grupy"), max: 256 }],
    validate: (v) => (v.name.trim() ? null : tr("Podaj nazwę grupy")) });
  if (v) moveContact(c, from, v.name.trim(), move);
}

async function renameContact(c) {
  const v = await ask({ title: tr("Zmiana nazwy"), fields: [{ name: "name", label: tr("Nowa nazwa"), value: c.name, max: 256 }] });
  if (v === null) return;
  const name = v.name.trim();
  try {
    await invoke("contact_update", { account: c.account, jid: c.jid, name: name || null, groups: serverGroups(c) });
  } catch (e) {
    err(e);
  }
}

async function removeContact(c, g) {
  const groups = serverGroups(c);
  if (groups.length > 1 && groups.includes(g.name)) {
    if (!await confirm(tr("Usuń"), tr("Czy usunąć kontakt {name} z grupy {group}?", { name: c.name, group: groupLabel(g.name) }))) return;
    try {
      await invoke("contact_update", { account: c.account, jid: c.jid, name: c.name === c.jid ? null : c.name,
        groups: groups.filter((n) => n !== g.name) });
    } catch (e) {
      err(e);
    }
    return;
  }
  if (!await confirm(tr("Usuń"), tr("Czy na pewno usunąć kontakt {name} ({jid}) z listy?", { name: c.name, jid: c.jid }))) return;
  try {
    await invoke("contact_remove", { account: c.account, jid: c.jid });
    view.selected = null;
  } catch (e) {
    err(e);
  }
}

function groupMenu(g, x, y) {
  const special = g.name === STRANGERS;
  popup([
    { label: tr("Wyślij wiadomość grupie…"), icon: "message", bold: true, disabled: !g.total, action: () => groupMessage([g.name]) },
    null,
    { label: tr("Zmień nazwę grupy…"), icon: "edit", disabled: special || g.name === "Kontakty", action: () => renameGroup(g) },
    { label: tr("Sortowanie…"), action: openSort },
    { label: tr("Ukryj kontakty rozłączone"), checked: g.online_only, action: () => toggleGroupOffline(g) },
    null,
    { label: tr("Dodaj grupę…"), action: addGroup },
    null,
    { label: tr("Usuń"), icon: "delete", danger: true, disabled: g.name === "Kontakty", action: () => removeGroup(g) },
  ], x, y, { head: { name: groupLabel(g.name), sub: tr("Dostępni: {online} z {total}", { online: g.online, total: g.total }) } });
}

async function renameGroup(g) {
  let merge = null;
  await ask({ title: tr("Zmiana nazwy"), fields: [{ name: "name", label: tr("Nowa nazwa"), value: g.name, max: 256 }],
    validate: async (v) => {
      const name = v.name.trim();
      // Nazwa innej istniejącej grupy – scalenie (pytanie po zamknięciu okna).
      if (name !== g.name && view.overview.groups.includes(name)) {
        merge = name;
        return null;
      }
      try {
        await invoke("group_rename", { old: g.name, new: v.name, merge: false });
        return null;
      } catch (e) {
        return e;
      }
    } });
  if (merge && await confirm(tr("Scal grupy"), tr("Grupa {target} już istnieje. Czy przenieść do niej kontakty z grupy {name} i scalić grupy?", { target: groupLabel(merge), name: groupLabel(g.name) }))) {
    invoke("group_rename", { old: g.name, new: merge, merge: true }).catch(err);
  }
}

async function removeGroup(g) {
  const v = await ask({ title: tr("Usuń grupę"), text: tr("Czy na pewno usunąć grupę {name}?", { name: groupLabel(g.name) }),
    fields: g.total ? [{ name: "with", type: "checkbox", label: tr("Usuń razem z kontaktami") }] : [],
    ok: tr("Tak"), cancel: tr("Nie") });
  if (v === null) return;
  try {
    await invoke("group_remove", { name: g.name, withContacts: !!v.with });
  } catch (e) {
    err(e);
  }
}

async function addGroup() {
  await ask({ title: tr("Dodaj grupę"), fields: [{ name: "name", label: tr("Nazwa grupy"), max: 256 }],
    validate: async (v) => {
      try {
        await invoke("group_add", { name: v.name });
        return null;
      } catch (e) {
        return e;
      }
    } });
}

async function groupMessage(groups) {
  const count = view.groups.filter((g) => groups.includes(g.name)).reduce((n, g) => n + g.total, 0);
  const v = await ask({
    title: tr("Wiadomość do grupy"),
    text: tr("Wysyłasz wiadomość do grupy: {groups}. Ilość kontaktów w grupie: {count}", { groups: groups.map(groupLabel).join(", "), count }),
    fields: [
      { name: "body", label: tr("Treść"), type: "textarea", max: 65536 },
      { name: "archive", label: tr("Zapisz wiadomość w archiwum wiadomości"), type: "checkbox", value: true },
    ],
    ok: tr("Wyślij"),
    validate: (v) => (v.body.trim() ? null : tr("Wpisz treść wiadomości")),
  });
  if (v === null) return;
  try {
    notice(await invoke("group_message", { groups, body: v.body, archive: v.archive }));
  } catch (e) {
    err(e);
  }
}

function onlineAccounts() {
  return view.overview.accounts.filter((a) => a.conn.state === "online");
}

/** Dodawanie kontaktu; `preset` – nazwa i grupa z adresu xmpp:?roster. */
async function addContact(account, jid, preset = {}) {
  const accounts = onlineAccounts();
  if (!accounts.length) return notice(tr("Brak połączenia z serwerem"));
  const inviteNets = [...new Set(accounts.map((a) => Hejka.protocolOf(a.jid))
    .filter((p) => Hejka.hasFeature(p, "invite")).map((p) => p.name))];
  // Nowy interfejs telefonu (etap 12d R1): formularz na cały ekran (K4); rozmówcy spoza listy z ostatnich
  // rozmów jako gotowe adresy do dotknięcia.
  const modern = Hejka.m.active();
  const strangers = modern && !jid ? await recentStrangers(accounts) : [];
  const v = await (modern ? Hejka.m.form : ask)({
    title: tr("Dodaj kontakt"),
    fields: [
      strangers.length ? { type: "choices", label: tr("Ostatnio pisali (spoza listy)"),
        options: strangers.map((r, i) => [String(i), r.name && r.name !== r.jid ? `${r.name} (${r.jid})` : r.jid]),
        onpick: (i, form) => {
          const r = strangers[Number(i)];
          form.elements.jid.value = r.jid;
          if (form.elements.account) form.elements.account.value = String(r.account);
        } } : null,
      accounts.length > 1 ? { name: "account", label: tr("Konto"), type: "select", value: account,
        options: accounts.map((a) => [a.id, Hejka.accountName(a.jid)]) } : null,
      { name: "jid", label: tr("Identyfikator"), value: jid || "", placeholder: tr("nazwa@serwer.pl"), max: 3071 },
      { name: "name", label: tr("Nazwa (opcjonalnie)"), max: 256, value: preset.name || "" },
      { name: "group", label: tr("Grupa"), type: "select", value: preset.group || "Kontakty",
        options: [["Kontakty", tr("Kontakty")], ...groupChoices(["Kontakty"]).map((g) => [g, groupLabel(g)]),
          ...(preset.group && preset.group !== "Kontakty" && !groupChoices(["Kontakty"]).includes(preset.group)
            ? [[preset.group, preset.group]] : [])] },
      // Sieć z zaproszeniami (`invite`, np. GG) – zaproszenie razem z dodaniem (jak klient GG).
      inviteNets.length ? { name: "invite", type: "checkbox", value: false,
        label: tr("Wyślij zaproszenie ({networks})", { networks: inviteNets.join(", ") }) } : null,
    ].filter(Boolean),
    ok: tr("Dodaj"),
    validate: async (v) => {
      try {
        await invoke("contact_add", { account: Number(v.account || accounts[0].id), jid: v.jid,
          name: v.name.trim() || null, group: v.group, invite: Boolean(v.invite) });
        return null;
      } catch (e) {
        return e;
      }
    },
  });
  if (v) notice(tr("Dodano {jid} – wysłano prośbę o autoryzację.", { jid: v.jid }));
}

/** Rozmówcy spoza listy kontaktów z ostatnich rozmów kont `accounts` (do „Dodaj kontakt” na telefonie). */
async function recentStrangers(accounts) {
  const known = new Set(view.groups.flatMap((g) => g.contacts).map((c) => `${c.account}|${c.jid}`));
  const rows = await invoke("recent_list").catch(() => []);
  return rows.filter((r) => r.kind === "chat" && accounts.some((a) => a.id === r.account)
    && !known.has(`${r.account}|${r.jid}`)).slice(0, 8);
}

async function messageTo() {
  const accounts = onlineAccounts();
  if (!accounts.length) return notice(tr("Brak połączenia z serwerem"));
  // Nowy interfejs telefonu (etap 12d R1): wybór kontaktu (K6) – ostatnie rozmowy, kontakty, wpisany adres.
  if (Hejka.m.active()) {
    const c = await Hejka.m.pickContact({ title: tr("Nowa rozmowa"), accounts, focus: true });
    if (!c) return;
    views.markWrite();
    return invoke("chat_open", { account: c.account, jid: c.jid }).catch(err);
  }
  await ask({
    title: tr("Wyślij wiadomość do…"),
    fields: [
      accounts.length > 1 ? { name: "account", label: tr("Konto"), type: "select", options: accounts.map((a) => [a.id, Hejka.accountName(a.jid)]) } : null,
      { name: "jid", label: tr("Identyfikator"), placeholder: tr("nazwa@serwer.pl"), max: 3071 },
    ].filter(Boolean),
    ok: tr("Rozmowa"),
    validate: async (v) => {
      try {
        views.markWrite();
        await invoke("chat_open", { account: Number(v.account || accounts[0].id), jid: v.jid });
        return null;
      } catch (e) {
        return e;
      }
    },
  });
}

// ------------------------------------------------------------------ sortowanie

const sortDraft = { sort: [], order: [], pick: { keys: 0, groups: -1 } };
const SORT_NAMES = { status: tr("Stan kontaktu"), name: tr("Nazwa kontaktu") };

function openSort() {
  if (Hejka.m.active()) return sortLayer();
  sortDraft.sort = [...view.settings.sort];
  for (const k of Object.keys(SORT_NAMES)) if (!sortDraft.sort.includes(k)) sortDraft.sort.push(k);
  sortDraft.order = [...view.settings.group_order];
  sortDraft.pick = { keys: 0, groups: sortDraft.order.length ? 0 : -1 };
  renderSort();
  $("#sort-dialog").showModal();
}

function renderSort() {
  const pick = (which, i) => { sortDraft.pick[which] = i; renderSort(); };
  const list = (ul, items, label, which) => draw(items.map((it, i) => html`<li
    class=${i === sortDraft.pick[which] ? "picked" : nothing} @click=${() => pick(which, i)}>${label(it)}</li>`), ul);
  list($("#sort-keys"), sortDraft.sort, (k) => SORT_NAMES[k] || k, "keys");
  list($("#sort-groups"), sortDraft.order, groupLabel, "groups");
}

function moveIn(arr, which, delta) {
  const i = sortDraft.pick[which];
  const j = i + delta;
  if (i < 0 || j < 0 || j >= arr.length) return;
  [arr[i], arr[j]] = [arr[j], arr[i]];
  sortDraft.pick[which] = j;
}

document.addEventListener("click", async (ev) => {
  const b = ev.target.closest("[data-sort]");
  if (!b) return;
  switch (b.dataset.sort) {
    case "key-up": moveIn(sortDraft.sort, "keys", -1); break;
    case "key-down": moveIn(sortDraft.sort, "keys", 1); break;
    case "group-up": moveIn(sortDraft.order, "groups", -1); break;
    case "group-down": moveIn(sortDraft.order, "groups", 1); break;
    case "group-remove":
      if (sortDraft.pick.groups >= 0) {
        sortDraft.order.splice(sortDraft.pick.groups, 1);
        sortDraft.pick.groups = Math.min(sortDraft.pick.groups, sortDraft.order.length - 1);
      }
      break;
    case "group-add": {
      const left = view.overview.groups.filter((g) => !sortDraft.order.includes(g));
      if (!left.length) { notice(tr("Nie posiadasz żadnych grup.")); break; }
      const v = await ask({ title: tr("Dodaj"), fields: [{ name: "g", label: tr("Grupa"), type: "select",
        options: left.map((g) => [g, groupLabel(g)]) }] });
      if (v) { sortDraft.order.push(v.g); sortDraft.pick.groups = sortDraft.order.length - 1; }
      break;
    }
  }
  renderSort();
});

$("#sort-form").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  try {
    view.settings = await invoke("settings_update", { patch: { sort: sortDraft.sort, group_order: sortDraft.order } });
    $("#sort-dialog").close();
    refreshRoster();
  } catch (e) {
    err(e);
  }
});

// Nowy interfejs telefonu (etap 12d R2): Sortowanie na cały ekran – dwie listy przestawiane (K7: uchwyt „≡”,
// „Wyżej/Niżej” w „⋮”), grupy z „Usuń z kolejności” w „⋮” i „Dodaj grupę” jako akcja główna; każda zmiana
// zapisuje się od razu (jak ustawienia na telefonie), bez OK/Anuluj.
function sortLayer() {
  const M = Hejka.m;
  const keys = [...view.settings.sort];
  for (const k of Object.keys(SORT_NAMES)) if (!keys.includes(k)) keys.push(k);
  let order = [...view.settings.group_order];
  async function save(patch) {
    try {
      view.settings = await invoke("settings_update", { patch });
      refreshRoster();
    } catch (e) {
      M.snackbar(String(e));
    }
  }
  const keyList = M.reorder({
    label: tr("Kolejność sortowania"),
    row: (k) => ({ title: SORT_NAMES[k] || k }),
    change: (next) => save({ sort: next }),
  });
  const groupList = M.reorder({
    label: tr("Kolejność grup"),
    row: (g) => ({ title: groupLabel(g), menu: () => [null, { label: tr("Usuń z kolejności"), icon: "delete", danger: true,
      action: () => { order = order.filter((x) => x !== g); groupList.update(order); save({ group_order: order }); } }] }),
    change: (next) => { order = next; save({ group_order: next }); },
    empty: { text: tr("Grupy w kolejności alfabetycznej. Dodaj grupę, żeby ustawić ją wyżej.") },
  });
  keyList.update(keys);
  groupList.update(order);
  async function addGroup() {
    const left = view.overview.groups.filter((g) => !order.includes(g));
    if (!left.length) return M.snackbar(view.overview.groups.length ? tr("Wszystkie grupy są już na liście.") : tr("Nie posiadasz żadnych grup."));
    const v = await M.ask({ title: tr("Dodaj grupę"), ok: tr("Dodaj"),
      fields: [{ name: "g", label: tr("Grupa"), type: "select", options: left.map((g) => [g, groupLabel(g)]) }] });
    if (!v || !left.includes(v.g)) return;
    order = [...order, v.g];
    groupList.update(order);
    save({ group_order: order });
  }
  const head = (text) => node(html`<h2 class="m-section">${text}</h2>`);
  M.layer({ title: tr("Sortowanie"), cls: "m-sort", parts: [head(tr("Sortuj kontakty według")), keyList.el, head(tr("Kolejność grup")), groupList.el,
    M.primary({ label: tr("Dodaj grupę…"), icon: "group-add", run: addGroup })] });
}

// ------------------------------------------------------------------ szukajka

function openSeek(initial = "") {
  $("#seek").hidden = false;
  const input = $("#seek-input");
  input.value = initial;
  input.focus();
  applyFilter();
}

function closeSeek() {
  $("#seek").hidden = true;
  $("#seek-input").value = ""; // Esc czyści pole – następne otwarcie zaczyna od pustego
  view.filter = "";
  refreshRoster();
  $("#list").focus();
}

// Puste pole nie zamyka szukajki (Menu → Szukaj, lupa na telefonie otwierają ją pustą) – pokazuje całą listę;
// zamykają ją Esc, Wstecz, ✕ i Backspace na pustym polu.
async function applyFilter() {
  view.filter = $("#seek-input").value.trim();
  await refreshRoster();
  if (!view.filter) return;
  const first = visibleContacts()[0];
  if (first) select(first);
}

function step(delta) {
  const list = visibleContacts();
  if (!list.length) return;
  const i = view.selected
    ? list.findIndex((c) => c.account === view.selected.account && c.jid === view.selected.jid) : -1;
  select(list[Math.max(0, Math.min(list.length - 1, i + delta))]);
}

function selectedContact() {
  if (!view.selected) return null;
  return visibleContacts().find((c) => c.account === view.selected.account && c.jid === view.selected.jid);
}

$("#seek-input").addEventListener("input", applyFilter);
$("#seek-close").addEventListener("click", closeSeek);
$("#seek-input").addEventListener("keydown", (ev) => {
  const input = ev.target;
  if (ev.key === "ArrowDown" || ev.key === "ArrowUp") { ev.preventDefault(); step(ev.key === "ArrowDown" ? 1 : -1); }
  else if (ev.key === "Enter") { const c = selectedContact(); if (c) { openChat(c); closeSeek(); } }
  else if (ev.key === "Escape") closeSeek();
  else if (ev.key === "Backspace" && !input.value) { ev.preventDefault(); closeSeek(); }
  else if (ev.key === "F2") { const c = selectedContact(); if (c) renameContact(c); }
  else if (ev.key === "Delete" && input.selectionStart === input.value.length) {
    const c = selectedContact();
    const g = c && view.groups.find((x) => x.contacts.includes(c));
    if (c) { ev.preventDefault(); removeContact(c, g); }
  }
});

$("#list").addEventListener("keydown", (ev) => {
  if (ev.target.closest("dialog")) return;
  if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "a") { ev.preventDefault(); selectGroupAll(); return; }
  if (ev.key === "Escape" && view.multi.length) { clearMulti(); return; }
  if (ev.key === "ArrowDown" || ev.key === "ArrowUp") { ev.preventDefault(); step(ev.key === "ArrowDown" ? 1 : -1); }
  else if (ev.key === "Enter") { const c = selectedContact(); if (c) openChat(c); }
  else if (ev.key === "F2") { const c = selectedContact(); if (c) renameContact(c); }
  else if (ev.key === "Delete") {
    const c = selectedContact();
    const g = c && view.groups.find((x) => x.contacts.includes(c));
    if (c) removeContact(c, g);
  } else if (ev.key.length === 1 && !ev.ctrlKey && !ev.altKey && !ev.metaKey && ev.key.trim()) {
    ev.preventDefault();
    openSeek(ev.key);
  }
});

document.addEventListener("keydown", (ev) => {
  if (ev.ctrlKey && ev.key.toLowerCase() === "f") { ev.preventDefault(); openSeek($("#seek-input").value); }
});

// ------------------------------------------------------------------ menu programu

function closeMenus() {
  document.querySelectorAll(".menu.open").forEach((m) => {
    m.classList.remove("open");
    m.querySelector(".menu-items").hidden = true;
  });
  closeCompact();
}

// ------------------------------------------------------------------ menu kompaktowe
// Styl Kompaktowy (wzór: menu kompaktowe kompozycji AQQ 3.0; AQQ-RS app/ui/app.js showCompactMenu, MIT):
// pasek menu jest schowany, a przycisk z ikoną stanu otwiera menu łączące „Program”, „Kontakty”
// i „Pomoc” – z zakładkami u góry albo (skin.compact_menu = „submenus”) z „Program” i podmenu reszty.
// Jedno źródło pozycji: listy z paska menu są na czas otwarcia przenoszone do menu kompaktowego
// i wracają na miejsce przy zamknięciu (te same przyciski, akcje i stan zaznaczenia).
const compact = { open: false, moved: [], extra: [], sheet: null, mark: null, box: null };

function compactMenus() {
  return [...document.querySelectorAll("#menubar > .menu")].map((menu) => ({
    menu, title: menu.querySelector(".menu-title").textContent, items: menu.querySelector(".menu-items"),
  }));
}

function closeCompact() {
  if (!compact.open) return;
  compact.open = false;
  // Nowy interfejs telefonu: menu było w arkuszu – arkusz znika, menu wraca na swoje miejsce.
  // Arkusz zamknięty przez program (wybór, Escape) albo sam (tło, uchwyt, Wstecz – wtedy jego warstwy już nie
  // ma w DOM, a z nią menu): w obu razach menu wraca na znacznik, inaczej następne otwarcie go nie znajdzie.
  if (compact.sheet) {
    const sh = compact.sheet;
    compact.sheet = null;
    sh.close();
  }
  if (compact.mark) {
    compact.mark.replaceWith(compact.box);
    compact.mark = null;
    compact.box = null;
  }
  for (const m of compact.moved) {
    m.items.classList.remove("sub");
    m.items.hidden = true;
    m.menu.append(m.items);
  }
  for (const el of compact.extra) el.remove();
  compact.moved = [];
  compact.extra = [];
  $("#compact-menu").hidden = true;
  $("#compact-btn").classList.remove("open");
  $("#compact-btn").setAttribute("aria-expanded", "false");
}

function openCompact() {
  closeMenus();
  const box = $("#compact-menu");
  const tabs = box.querySelector(".compact-tabs");
  const host = box.querySelector(".compact-host");
  const menus = compactMenus();
  if (!menus.length) return;
  compact.open = true;
  const take = (m, into) => {
    if (!compact.moved.includes(m)) compact.moved.push(m);
    m.items.hidden = false;
    into.append(m.items);
  };
  host.replaceChildren(); // przenoszone listy paska menu (gotowe elementy), nie Lit
  // Nowy interfejs telefonu w wyglądzie systemowym – zawsze sekcje rozwijane w miejscu (decyzja użytkownika
  // 2026-12-10); skórki wybierają układ same (`skin.compact_menu`).
  const root = document.documentElement;
  const sections = root.dataset.hkCompactMenu === "submenus"
    || (Hejka.touch.modern() && root.dataset.hkAppearance === "system");
  if (sections) {
    tabs.hidden = true;
    draw(nothing, tabs);
    const [first, ...rest] = menus;
    take(first, host);
    const hr = node(html`<hr>`);
    host.append(hr);
    compact.extra.push(hr);
    for (const m of rest) {
      const open = (ev) => {
        ev.stopPropagation();
        wrap.classList.toggle("open");
        placeSubMenu(wrap);
      };
      const wrap = node(html`<div class="sub-menu"><button type="button" role="menuitem" class="has-sub" @click=${open}>${m.title}</button></div>`);
      wrap.addEventListener("mouseenter", () => placeSubMenu(wrap));
      host.append(wrap);
      compact.extra.push(wrap);
      m.items.classList.add("sub");
      take(m, wrap);
    }
  } else {
    tabs.hidden = false;
    const show = (i) => {
      for (const m of compact.moved) { m.items.hidden = true; m.menu.append(m.items); }
      compact.moved = [];
      take(menus[i], host);
      tabs.querySelectorAll("button").forEach((b, j) => {
        b.classList.toggle("active", j === i);
        b.setAttribute("aria-selected", String(j === i));
      });
    };
    draw(menus.map((m, i) => html`<button type="button" role="tab"
      @click=${(ev) => { ev.stopPropagation(); show(i); }}>${m.title}</button>`), tabs);
    show(0);
  }
  renderFavoriteRooms();
  const btn = $("#compact-btn");
  btn.classList.add("open");
  btn.setAttribute("aria-expanded", "true");
  box.hidden = false;
  if (Hejka.touch.modern()) {
    compactSheet(box);
    return;
  }
  const r = btn.getBoundingClientRect();
  box.style.left = `${Math.max(0, Math.min(r.left, innerWidth - box.offsetWidth))}px`;
  box.style.top = `${r.bottom + 1}px`;
}

// ------------------------------------------------------------------ nowy interfejs telefonu (etap 13 B)
// Tylko przy `html.touch-modern` (telefon z włączoną opcją): menu kompaktowe jako arkusz od dołu – nagłówek
// „Ja”, rząd stanów, szybkie polecenia, a pod nimi te same listy paska menu (zakładki albo sekcje) –
// oraz dolny pasek widoków (albo przycisk menu z nazwą konta u góry) i lupa. Na komputerze tych części nie
// ma w DOM.

/** Stan, który zmienia rząd stanów arkusza: wszystkie konta (null) albo jedno konto (Jabber albo sieci z wtyczki). */
let sheetAccount = null;

/** Konto, którego dotyczy arkusz: wybrane, a przy jednym koncie sieci z wtyczki – to konto (jego stany). */
function sheetTarget() {
  const all = view.overview.accounts;
  if (sheetAccount) return all.find((x) => x.id === sheetAccount) || null;
  return all.length === 1 && all[0].protocol ? all[0] : null;
}

/** Nazwa konta w arkuszu: Jabber – adres, sieć z wtyczki – „GG 12345”. */
function sheetAccountName(a) {
  const p = Hejka.protocolOf(a.jid);
  return p ? `${p.name} ${Hejka.accountLogin(a.jid)}` : a.jid;
}

function sheetHead() {
  const jabber = jabberAccounts(view.overview.accounts);
  const a = sheetTarget();
  const first = a || jabber[0];
  const state = a ? (a.conn.state === "online" ? a.own : "unavailable")
    : jabber.length ? combinedState(jabber) : combinedState();
  const avatar = Hejka.avatarNode(first ? first.jid : "", "avatar sheet-avatar");
  const net = a && Hejka.protocolOf(a.jid);
  const edit = (ev) => {
    ev.stopPropagation();
    closeMenus();
    changeStatus(a || undefined);
  };
  return Hejka.touch.still(node(html`<div class="sheet-head me-sheet-head">
    <span class="sheet-avatar-box">${avatar}${Hejka.stateDot(state, first ? first.jid : "")}</span>
    <div class="sheet-title"><div class="sheet-name">${net ? sheetAccountName(a) : first ? first.jid.split("@")[0] : tr("Ja")}</div>
      <div class="sheet-sub">${[state === "connecting" ? tr("Łączenie…") : stateName(state), first ? first.jid : ""].filter(Boolean).join(" · ")}</div>
      <div class="sheet-desc">${(a ? a.status : view.overview.status) || ""}</div></div>
    <button type="button" class="sheet-edit" data-icon="edit" title=${tr("Zmień opis…")} aria-label=${tr("Zmień opis…")} @click=${edit}></button></div>`));
}

/** Rząd stanów (jedno dotknięcie zmienia stan) i – przy kilku kontach – wybór konta, którego dotyczy;
 * konto sieci z wtyczki ma stany swojej sieci (z „Niewidoczny”, gdy sieć go ma) i jej ikony. */
function sheetStates(rebuild) {
  const accounts = view.overview.accounts;
  const a = sheetTarget();
  const p = a && Hejka.protocolOf(a.jid);
  const own = a ? (a.conn.state === "online" ? a.own : "unavailable") : view.overview.own;
  const set = (ev, s) => {
    ev.stopPropagation();
    closeMenus();
    if (a) setAccountPresence(a, s, a.status); else setPresence(s, view.overview.status);
  };
  const row = html`<div class="sheet-states" role="group" aria-label=${tr("Stan")}>${
    (p ? netStates(p) : STATES).filter(Boolean).map(([s, label]) => html`<button type="button" class=${own === s ? "active" : nothing}
      title=${label} aria-label=${label} aria-pressed=${String(own === s)}
      @click=${(ev) => set(ev, s)}>${Hejka.stateDot(s, a ? a.jid : "", { "aria-hidden": "true" })}</button>`)}</div>`;
  if (accounts.length < 2) return row;
  const chip = (id, label) => html`<button type="button" class=${sheetAccount === id ? "active" : nothing}
    aria-pressed=${String(sheetAccount === id)}
    @click=${(ev) => { ev.stopPropagation(); sheetAccount = id; rebuild(); }}>${label}</button>`;
  return html`<div class="sheet-accounts" role="group" aria-label=${tr("Konto")}>${chip(null, tr("Wszystkie konta"))}${
    accounts.map((x) => chip(x.id, sheetAccountName(x)))}</div>${row}`;
}

/** Polecenia sieci konta, którego dotyczy arkusz (jak w menu ikony sieci): „Zmień awatar…” (funkcja `avatar`)
 * i polecenia wtyczki sieci; grupy – rozwinięte. Bez nich – nic. */
function sheetNet() {
  const a = sheetTarget();
  const p = a && Hejka.protocolOf(a.jid);
  if (!p) return nothing;
  const items = [
    ...(Hejka.hasFeature(p, "avatar") ? [{ label: tr("Zmień awatar…"),
      action: () => invoke("open_avatar_editor", { account: a.id }).catch(err) }] : []),
    ...netCommands(p).flatMap((it) => it.sub || [it]),
    { label: tr("Ustawienia {name}…", { name: p.name }), action: () => invoke("open_plugin_settings", { id: p.id }).catch(err) },
  ];
  const run = (ev, it) => {
    ev.stopPropagation();
    closeMenus();
    it.action();
  };
  return html`<div class="sheet-net" role="group" aria-label=${tr("Polecenia sieci {name}", { name: p.name })}>${items.map((it) => html`<button type="button"
    @click=${(ev) => run(ev, it)}>${it.img ? html`<img class="menu-img" src=${Hejka.iconUrl(it.img)} alt="">` : nothing}${it.label}</button>`)}</div>`;
}

/** Szybkie polecenia arkusza menu – te same akcje (`data-action`) co w pasku menu. */
function sheetQuick() {
  const q = (action, icon, label) => html`<button type="button" data-action=${action}><span class="quick-icon" data-icon=${icon}
    aria-hidden="true"></span><span class="quick-label">${label}</span></button>`;
  return html`<div class="sheet-quick">${q("message-to", "message", tr("Nowa rozmowa"))}${q("add-contact", "contact-add", tr("Dodaj kontakt"))}${
    q("seek", "search", tr("Szukaj na liście"))}${q("room-join", "rooms", tr("Dołącz do pokoju"))}</div>`;
}

function compactSheet(box) {
  compact.mark = document.createComment("hk-compact-menu");
  compact.box = box;
  box.before(compact.mark);
  box.style.left = "";
  box.style.top = "";
  const top = node(html`<div class="sheet-top"></div>`);
  const fill = () => draw(html`${sheetHead()}${sheetStates(fill)}${sheetNet()}${sheetQuick()}`, top);
  fill();
  // Arkusz zamknięty sam (tło, uchwyt, Wstecz, inny arkusz) – menu wraca na miejsce jak przy closeMenus.
  const sh = Hejka.sheet({ cls: "menu-sheet", label: tr("Menu"), parts: [top, box],
    onClose: () => { if (compact.sheet === sh) closeCompact(); } });
  compact.sheet = sh;
}

/**
 * Pierwszy arkusz po starcie klatkował (do 200 ms na klatkę): karta graficzna rysuje gradienty, maski ikon i cień
 * pierwszy raz. Kopia arkusza menu, prawie przezroczysta i bez dotyku, wsuwa się raz zawczasu, gdy program stoi
 * (z animacją – bez niej warstwy rysują się inaczej i pierwsze otwarcie nadal klatkowało).
 */
function warmSheet() {
  if (!Hejka.touch.modern() || Hejka.touch.reduced() || document.hidden || !$("#views").hidden || page
    || document.querySelector(".sheet-layer, .menu.open, dialog[open]")) return;
  const menu = $("#compact-menu").cloneNode(true);
  menu.hidden = false;
  const layer = node(html`<div class="sheet-layer" aria-hidden="true"><div class="sheet-scrim"></div>
    <div class="touch-sheet menu-sheet"><div class="sheet-handle"></div>
      <div class="sheet-body">${sheetHead()}${sheetStates(() => {})}${sheetQuick()}${menu}</div></div></div>`);
  layer.inert = true;
  Object.assign(layer.style, { opacity: "0.01", pointerEvents: "none" });
  document.body.append(layer);
  setTimeout(() => layer.remove(), 500);
}
setTimeout(() => (window.requestIdleCallback || setTimeout)(warmSheet), 4000);

/** Dolny pasek widoków (wariant B) albo przycisk menu z nazwą konta u góry (wariant A), lupa. */
function touchLayout() {
  const modern = Hejka.touch.modern();
  const bottom = modern && document.documentElement.dataset.hkTouchBar === "bottom";
  let nav = $("#touch-nav");
  if (bottom && !nav) {
    const go = (ev, tab) => { ev.stopPropagation(); closeMenus(); $(`#tabs [data-tab=${tab}]`)?.click(); };
    const item = (tab, icon, label) => html`<button type="button" class="touch-nav-item" data-tab=${tab} aria-label=${label}
      @click=${(ev) => go(ev, tab)}><span class="touch-nav-pill"><img src=${`icons/${icon}.svg`} alt="" data-hk-icon=${icon}>${
      tab === "events" ? html`<span class="view-badge" hidden></span>` : nothing}</span><span class="touch-nav-label">${label}</span></button>`;
    const menu = (ev) => { ev.stopPropagation(); if (compact.open) closeMenus(); else openCompact(); };
    nav = node(html`<nav id="touch-nav" aria-label=${tr("Widok")}><button type="button" class="touch-nav-item touch-nav-menu" aria-label=${tr("Menu")}
      aria-haspopup="true" @click=${menu}><span class="touch-nav-pill"><span class="status-dot" data-status="unavailable"></span></span><span
      class="touch-nav-label">${tr("Menu")}</span></button>${item("contacts", "view-contacts", tr("Kontakty"))}${
      item("rooms", "view-rooms", tr("Czaty"))}${item("events", "view-notifications", tr("Powiadomienia"))}</nav>`);
    document.body.append(nav);
    Hejka.touch.flick(nav, { page: beginPage, follow: currentPane });
    Hejka.refreshIcons();
  } else if (!bottom && nav) {
    nav.remove();
  }
  // Lupa (szukajka listy): na górnym pasku „Ja” (wariant B) albo na pasku widoków (wariant A).
  let lupa = $("#touch-search");
  if (modern) {
    lupa ||= node(html`<button type="button" id="touch-search" data-action="seek" data-icon="search" title=${tr("Znajdź na liście")}
      aria-label=${tr("Znajdź na liście")}></button>`);
    const into = bottom ? $("#me") : $("#tabs");
    if (lupa.parentNode !== into) into.append(lupa);
  } else if (lupa) {
    lupa.remove();
  }
  syncTouchNav();
  renderCompactLabel();
}

// ------------------------------------------------------------------ gesty (etap 13 D, nowy interfejs telefonu)

/** Kontakt wiersza listy (z danych elementu). */
function contactOfRow(el) {
  const account = Number(el.dataset.account);
  for (const g of view.groups) {
    const c = g.contacts.find((x) => x.account === account && x.jid === el.dataset.jid);
    if (c) return c;
  }
  return null;
}

/** Widoki w kolejności przycisków (Kontakty, Czaty, Powiadomienia) – tylko widoczne. */
const VIEW_PANES = { contacts: "#list", rooms: "#rooms-view", events: "#events-view" };
function currentPane() {
  const tab = $("#tabs [data-tab].active");
  return tab ? $(VIEW_PANES[tab.dataset.tab]) : null;
}
/** Części okna, które zmieniają się przy przełączeniu widoku (nagłówek „Ja”, listy). */
const PAGE_PARTS = "#me, #auth-requests, #list, #seek, #statusbar, #rooms-view, #events-view";
let page = null; // przełączanie w toku (ruch albo dojazd)
/**
 * Sąsiedni widok na czas gestu (`Hejka.touch.flick`): przełącza od razu, a części odchodzące zostają na ekranie
 * w swoich miejscach (`position: fixed`), więc oba widoki idą za palcem. Rezygnacja – powrót do poprzedniego.
 */
function beginPage(dir) {
  const tabs = [...document.querySelectorAll("#tabs [data-tab]")].filter((b) => !b.hidden);
  const i = tabs.findIndex((b) => b.classList.contains("active"));
  const next = tabs[i + dir];
  if (i < 0 || !next) return null;
  if (page) page.finish();
  closeMenus();
  const measure = () => new Map([...document.querySelectorAll(PAGE_PARTS)].map((el) => [el, el.getBoundingClientRect()])
    .filter(([, r]) => r.width && r.height));
  const before = measure();
  const display = new Map([...before.keys()].map((el) => [el, getComputedStyle(el).display]));
  next.click();
  const after = measure();
  const leaving = [...before.keys()].filter((el) => !after.has(el));
  const entering = [...after.keys()].filter((el) => !before.has(el));
  const styled = ["display", "position", "left", "top", "width", "height", "margin", "box-sizing", "transform"];
  const old = new Map(leaving.concat(entering).map((el) => [el, el.style.cssText]));
  for (const el of leaving) {
    const r = before.get(el);
    const v = [display.get(el), "fixed", `${r.left}px`, `${r.top}px`, `${r.width}px`, `${r.height}px`, "0", "border-box", "none"];
    styled.forEach((name, k) => el.style.setProperty(name, v[k], name === "transform" ? "" : "important"));
  }
  for (const el of old.keys()) el.classList.add("flicking");
  const width = innerWidth;
  let at = 0;
  const x = (el, dx) => `translateX(${dx + (after.has(el) ? dir * width : 0)}px)`;
  const move = (dx) => {
    at = dx;
    for (const el of old.keys()) el.style.transform = x(el, dx);
  };
  move(0);
  let runs = [];
  let ended = false;
  let go = false;
  const me = {
    width,
    move,
    end(ok, v) {
      go = ok;
      const to = ok ? -dir * width : 0;
      const ms = Math.max(120, Math.min(260, Math.abs(to - at) / Math.max(v, 0.8)));
      const from = at;
      let left = old.size;
      const done = () => { if (--left <= 0) me.finish(); };
      move(to);
      runs = [...old.keys()].map((el) => Hejka.touch.glide(el, x(el, from), x(el, to), { ms, done }));
    },
    finish() {
      if (ended) return;
      ended = true;
      if (page === me) page = null;
      for (const [el, style] of old) {
        el.classList.remove("flicking");
        el.style.cssText = style; // nie setAttribute – blokuje je CSP okien
      }
      runs.forEach((r) => r.finish());
      if (!go) tabs[i].click();
    },
  };
  page = me;
  return me;
}
// Nowe dotknięcie w trakcie dojazdu: widok od razu na miejscu, dotknięcie trafia w to, co widać.
document.addEventListener("pointerdown", () => { if (page) page.finish(); }, true);

/**
 * Wiersz kontaktu: w prawo – Napisz (rozmowa z fokusem w polu pisania), w lewo – Wizytówka (decyzja 4);
 * przesunięcie poza wierszami (puste miejsce listy, nagłówki grup, dolny pasek) – sąsiedni widok.
 * Odpowiedniki w menu: „Wiadomość”, „Wizytówka”, przyciski widoków.
 */
function touchGestures() {
  Hejka.touch.swipe($("#list"), {
    item: ".contact:not(.pinned-row)",
    enabled: () => !selectMode, // w trybie zaznaczania wiersz się nie przesuwa (dotknięcie zaznacza)
    right: { label: tr("Napisz"), icon: "message", run: (el) => { const c = contactOfRow(el); if (c) writeChat(c); } },
    left: { label: tr("Wizytówka"), icon: "vcard", run: (el) => {
      const c = contactOfRow(el);
      if (c) invoke("open_vcard", { account: c.account, jid: c.jid }).catch(err);
    } },
  });
  // Całe okno poza wierszami z własnymi przesunięciami (kontakty, Powiadomienia), arkuszami, widokami
  // i polami – przełączanie widoków; bieżący i sąsiedni idą za palcem.
  Hejka.touch.flick(document.body, {
    page: beginPage,
    skip: ".contact:not(.pinned-row), .event-row, .sheet-layer, #views, dialog, .popup, .undo-bar, #touch-nav",
    follow: currentPane,
  });
}
touchGestures();

/** Dolny pasek idzie za paskiem widoków (wybrany, ukryty, licznik) – jedno źródło stanu. */
function syncTouchNav() {
  const nav = $("#touch-nav");
  if (!nav) return;
  for (const b of nav.querySelectorAll("[data-tab]")) {
    const tab = $(`#tabs [data-tab=${b.dataset.tab}]`);
    if (!tab) continue;
    b.hidden = tab.hidden;
    b.classList.toggle("active", tab.classList.contains("active"));
    b.setAttribute("aria-current", tab.classList.contains("active") ? "page" : "false");
    const from = tab.querySelector(".view-badge");
    const to = b.querySelector(".view-badge");
    if (from && to) {
      to.hidden = from.hidden;
      to.textContent = from.textContent;
    }
  }
  const dot = $("#compact-btn .status-dot");
  if (dot) nav.querySelector(".touch-nav-menu .status-dot").dataset.status = dot.dataset.status;
}
new MutationObserver(syncTouchNav).observe($("#tabs"), { subtree: true, attributes: true, childList: true,
  characterData: true, attributeFilter: ["class", "hidden", "data-status"] });

/** Przycisk menu u góry (wariant A): nazwa konta i stan obok ikony stanu; poza nowym interfejsem – „Menu”. */
function renderCompactLabel() {
  const label = $("#compact-btn .compact-label");
  if (!label) return;
  if (!Hejka.touch.modern()) {
    draw(tr("Menu"), label);
    return;
  }
  const jabber = jabberAccounts(view.overview.accounts);
  const all = combinedState();
  draw(html`<span class="compact-name">${jabber[0] ? jabber[0].jid.split("@")[0] : tr("Menu")}</span><span
    class="compact-state">${all === "connecting" ? tr("Łączenie…") : stateName(all)}</span>`, label);
}

$("#compact-btn").addEventListener("click", (ev) => {
  ev.stopPropagation();
  if (compact.open) closeMenus(); else openCompact();
});
// Pusty obszar menu kompaktowego (zakładki, kreski) nie zamyka menu; pozycje – tak (obsługa akcji).
$("#compact-menu").addEventListener("click", (ev) => {
  if (!ev.target.closest("[data-action], [role=menuitem]:not(.has-sub)")) ev.stopPropagation();
});
// Komputer: Alt albo F10 otwiera menu kompaktowe (jak pasek menu w stylu Normalnym).
document.addEventListener("keydown", (ev) => {
  if (document.documentElement.dataset.hkMainStyle !== "compact") return;
  if (ev.key === "F10" || (ev.key === "Alt" && !ev.ctrlKey && !ev.shiftKey && !ev.metaKey)) {
    ev.preventDefault();
    if (compact.open) closeMenus(); else openCompact();
  }
});
// Zmiana skórki albo stylu w czasie, gdy menu jest otwarte – menu wraca na miejsce.
Hejka.onTemplates(() => closeMenus());

document.querySelectorAll(".menu-title").forEach((title) => {
  title.addEventListener("click", (ev) => {
    ev.stopPropagation();
    const menu = title.parentElement;
    const wasOpen = menu.classList.contains("open");
    closeMenus();
    if (!wasOpen) {
      menu.classList.add("open");
      menu.querySelector(".menu-items").hidden = false;
      renderFavoriteRooms();
    }
  });
});
document.addEventListener("click", closeMenus);
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape") closeMenus(); });
// Pozycja z podmenu nie zamyka menu (podmenu otwiera najechanie albo kliknięcie).
document.querySelectorAll(".sub-menu > .has-sub").forEach((b) => b.addEventListener("click", (ev) => {
  ev.stopPropagation();
  b.parentElement.classList.toggle("open");
  placeSubMenu(b.parentElement);
}));
// Podmenu paska menu w granicach okna (wąskie okno listy): w lewo, a gdy i tam brak miejsca – przy
// prawej krawędzi okna pod pozycją nadrzędną. Nie na niej: pozycja podmenu pod wskaźnikiem albo
// palcem wykonałaby się tym samym kliknięciem, które otwiera podmenu.
function placeSubMenu(wrap) {
  // Telefon: podmenu w miejscu (main.css, „.mobile .menu-items.sub”).
  if (document.documentElement.classList.contains("mobile")) return;
  requestAnimationFrame(() => {
    const sub = wrap.querySelector(":scope > .menu-items.sub");
    if (!sub) return;
    sub.style.left = "";
    sub.style.top = "";
    const w = wrap.getBoundingClientRect();
    const r = sub.getBoundingClientRect();
    if (!r.width) return;
    let top = 0;
    if (w.right + r.width > innerWidth) {
      if (w.left - r.width >= 0) {
        sub.style.left = `${-r.width}px`;
      } else {
        sub.style.left = `${Math.max(-w.left, innerWidth - r.width - w.left - 2)}px`;
        top = w.height;
      }
    }
    // Wyżej, gdy u dołu okna brakuje miejsca (wąskie i niskie okno listy, menu kompaktowe).
    const over = w.top + top + r.height - (innerHeight - 2);
    if (over > 0) top = Math.max(-w.top, top - over);
    if (top) sub.style.top = `${top}px`;
  });
}
document.querySelectorAll(".sub-menu").forEach((s) => s.addEventListener("mouseenter", () => placeSubMenu(s)));
// Grupy poleceń wtyczek (plugins.js, `renderProgramMenu`) powstają po starcie i przy każdej zmianie wtyczek –
// obsługa przez delegację; bez niej grupa w arkuszu menu telefonu nie rozwijała się po dotknięciu.
const pluginCommandsBox = document.getElementById("plugin-commands");
pluginCommandsBox?.addEventListener("click", (ev) => {
  const b = ev.target instanceof Element ? ev.target.closest(".sub-menu > .has-sub") : null;
  if (!b || !pluginCommandsBox.contains(b)) return;
  ev.stopPropagation();
  b.parentElement.classList.toggle("open");
  placeSubMenu(b.parentElement);
});
pluginCommandsBox?.addEventListener("mouseover", (ev) => {
  const s = ev.target instanceof Element ? ev.target.closest(".sub-menu") : null;
  if (s && !(ev.relatedTarget instanceof Node && s.contains(ev.relatedTarget))) placeSubMenu(s);
});

/** Ulubione pokoje w podmenu Pokoje rozmów (wejście – okno dołączania z adresem). */
async function renderFavoriteRooms() {
  const box = $("#favorite-rooms");
  if (!box) return;
  try {
    view.settings = await invoke("settings_get");
  } catch {
    return;
  }
  const enter = (ev, r) => {
    ev.stopPropagation();
    closeMenus();
    invoke("open_room_join", { target: { account: null, room: r.room, password: "" } }).catch(err);
  };
  draw(view.settings.favorite_rooms.map((r) => html`<button type="button" role="menuitem" title=${r.room}
    @click=${(ev) => enter(ev, r)}>${r.name || r.room}</button>`), box);
  box.hidden = !view.settings.favorite_rooms.length;
}

const actions = {
  "add-account": async () => {
    // Kreator kont (forms.js): istniejące konto, nowe konto Jabber na serwerze z listy, sieci z wtyczek.
    const nets = await invoke("protocol_list").then((l) => l.filter((p) => p.enabled)).catch(() => []);
    if (await HejkaForms.accountWizard(nets) !== null) await refreshAll();
  },
  "close-dialog": (el) => el.closest("dialog").close(),
  "toggle-offline": async () => {
    try {
      view.settings = await invoke("settings_update", { patch: { show_offline: !view.settings.show_offline } });
    } catch (e) {
      err(e);
    }
    renderHeader();
    refreshRoster();
  },
  "state-menu": (el) => { const r = el.getBoundingClientRect(); stateMenu(r.left, r.bottom); },
  "change-status": () => changeStatus(),
  resources: (el) => { const r = el.getBoundingClientRect(); resourcesMenu(r.left, r.bottom); },
  // Suma nieprzeczytanych – widok „Powiadomienia” (bez widoku – pierwsza rozmowa z nieprzeczytanymi).
  unread: () => {
    const tab = $("#tabs [data-tab=events]");
    if (tab && !tab.hidden) tab.click();
    else {
      invoke("recent_list").then((rows) => {
        const r = rows.find((x) => x.unread > 0);
        if (r) return invoke("recent_open", { account: r.account, jid: r.jid, room: r.kind === "room" });
      }).catch(err);
    }
  },
  "disconnect-all": () => setPresence("unavailable", view.overview.status),
  quit: quitApp,
  "add-contact": () => addContact(null, ""),
  "message-to": messageTo,
  sort: openSort,
  "my-vcard": () => {
    const a = onlineAccounts()[0] || view.overview.accounts[0];
    if (!a) return notice(tr("Najpierw dodaj konto Jabber."));
    invoke("open_vcard", { account: a.id, jid: null }).catch(err);
  },
  blocked: () => invoke("open_blocked").catch(err),
  "room-join": () => invoke("open_room_join", { target: null }).catch(err),
  "room-create": () => invoke("open_room_create").catch(err),
  console: () => invoke("open_console").catch(err),
  disco: () => invoke("open_service", { window: "disco", target: null }).catch(err),
  transports: () => invoke("open_service", { window: "register", target: null }).catch(err),
  adhoc: () => invoke("open_service", { window: "adhoc", target: null }).catch(err),
  search: () => invoke("open_service", { window: "search", target: null }).catch(err),
  favorites: () => invoke("open_service", { window: "favorites", target: null }).catch(err),
  "room-list": () => window.HejkaRooms.show(),
  transfers: () => invoke("open_transfers").catch(err),
  "profile-avatars": () => invoke("open_profile_avatars").catch(err),
  addons: () => invoke("open_addons", { kind: null }).catch(err),
  "install-addon": () => Hejka.pickPackage(),
  archive: () => invoke("open_archive", { account: null, jid: null }).catch(err),
  "mark-all-read": () => invoke("unread_mark_all_read", { account: null }).catch(err),
  // Wzór: panel zasobnika „Ostatnio zamknięte zakładki”; tu (i w menu kompaktowym na Androidzie) – menu.
  "closed-tabs": async (el, rect) => {
    let list = [];
    try {
      list = await invoke("closed_tabs_list");
    } catch (e) {
      return err(e);
    }
    if (!list.length) return notice(tr("Nie ma ostatnio zamkniętych zakładek."));
    // Wybór klawiaturą z menu (pozycja już ukryta) – przy liście kontaktów.
    const r = rect && rect.width ? rect : $("#list").getBoundingClientRect();
    popup(list.map((t) => ({ label: t.room ? tr("{name} (pokój)", { name: t.name }) : t.name,
      action: () => invoke("recent_open", { account: t.account, jid: t.jid, room: t.room }).catch(err) })),
    r.left, r.bottom);
  },
  impexp: () => invoke("open_impexp").catch(err),
  seek: () => openSeek($("#seek-input").value),
  "add-group": addGroup,
  "collapse-all": async () => {
    const collapse = view.groups.some((g) => !g.collapsed);
    try {
      view.settings = await invoke("settings_update", {
        patch: { collapsed_groups: collapse ? view.groups.map((g) => g.name) : [] } });
    } catch (e) {
      err(e);
    }
    refreshRoster();
  },
  refresh: refreshAll,
  "system-look": async () => {
    if (!view.settings) return;
    const a = view.settings.appearance;
    try {
      view.settings = await invoke("settings_update", { patch: { appearance: { ...a, system: !a.system } } });
    } catch (e) {
      err(e);
    }
  },
  settings: () => invoke("open_settings", { page: null }).catch(err),
  about: async () => {
    try {
      renderAbout(await invoke("app_info"));
      Hejka.refreshIcons();
      $("#about-dialog").showModal();
    } catch (e) {
      err(e);
    }
  },
};

const SITE = "https://hejka-im.github.io/";
const REPO = "https://github.com/sdorpl/Hejka-IM";

/** Treść okna „O programie”. Błąd otwarcia przeglądarki pokazuje samo okno – pasek stanu jest pod nim. */
function renderAbout(info, error = "") {
  const link = (url, text) => html`<a href=${url} @click=${(ev) => {
    ev.preventDefault();
    invoke("open_url", { url }).then(() => renderAbout(info), (e) => renderAbout(info, String(e)));
  }}>${text}</a>`;
  const row = (icon, name, url) => html`<li><img data-hk-icon=${icon} src=${`icons/${icon}.svg`} alt="">
    <span><b>${name}</b>${link(url, url.replace(/^https:\/\/|\/$/g, ""))}</span></li>`;
  draw(html`
    <header class="about-head"><img src="logo.png" alt="">
      <div><h1>${info.name}</h1><p>${tr("Wersja {version}", { version: info.version })}</p></div></header>
    <p class="text">${tr("Komunikator Jabber/XMPP z klasyczną listą kontaktów, skórkami i dodatkami. Inne sieci, np. Gadu-Gadu i Discord, dodają wtyczki.")}</p>
    <ul class="about-links">
      ${row("link", tr("Witryna"), SITE)}
      ${row("command", tr("Kod źródłowy na GitHubie"), REPO)}
      ${row("notice-info", tr("Nowości w tej wersji"), `${REPO}/releases/tag/v${info.version}`)}
      ${row("message", tr("Zgłoś błąd albo pomysł"), `${REPO}/issues`)}
    </ul>
    <p class="error" role="alert" ?hidden=${!error}>${error}</p>
    <p class="about-legal">${tr("Wolne oprogramowanie na licencji GPL-3.0. Szyfrowanie OMEMO korzysta z libsignal, więc cały program podlega też warunkom AGPL-3.0.")}
      ${link(`${REPO}/blob/v${info.version}/LICENSE`, tr("Treść licencji"))}</p>
    <p class="about-legal">${tr("Ikony: Flat Color Icons (Icons8) i Phosphor, obie na licencji MIT.")}</p>`, $("#about-body"));
}

// Położenie pozycji z chwili wciśnięcia: kliknięcie najpierw zamyka menu (`closeMenus` wyżej), a ukryta
// pozycja menu (też kompaktowego) nie ma już położenia – lista z polecenia trafiłaby w róg okna.
let pressed = null;
document.addEventListener("pointerdown", (ev) => {
  const el = ev.target.closest("[data-action]");
  pressed = el ? { el, rect: el.getBoundingClientRect() } : null;
}, true);

document.addEventListener("click", (ev) => {
  const el = ev.target.closest("[data-action]");
  if (!el || el.disabled) return;
  ev.stopPropagation();
  const rect = pressed && pressed.el === el ? pressed.rect : el.getBoundingClientRect();
  pressed = null;
  closeMenus();
  Hejka.closePopups();
  const fn = actions[el.dataset.action];
  if (fn) fn(el, rect);
});

// ------------------------------------------------------------------ zdarzenia rdzenia

listen("roster-changed", rosterChanged);
// Stała zgoda na położenie dla wtyczki (`location.rs`): pomiar bez okna; nieudany – program poda ostatnie znane.
listen("location-measure", (n) => {
  const done = (lat, lon) => invoke("location_measured", { n, lat, lon }).catch(() => {});
  Hejka.position({ timeout: 15000 }).then(({ lat, lon }) => done(lat, lon), () => done(null, null));
});
listen("recent-changed", () => { rosterChanged(); refreshUnread(); });
refreshUnread();
listen("accounts-changed", refreshAccounts);
listen("auth-request", refreshOverview);
listen("blocklist-changed", refreshOverview);
listen("notice", notice);
// Adres xmpp:?roster / ?subscribe – okno dodawania kontaktu z wypełnionymi polami.
listen("uri-add-contact", ({ jid, name, group }) => addContact(null, jid, { name, group }));
// Wtyczka (API 3, akcja „open” – „add-contact”): okno dodawania z wypełnionym adresem.
listen("plugin-add-contact", ({ account, jid }) => addContact(account, jid));
// Menu zasobnika → „Zmień opis…”.
listen("change-status", () => changeStatus());
listen("room-invitation", async ({ account, room, from, reason, password }) => {
  const who = from || tr("Ktoś");
  // Konferencja sieci z wtyczki (API 3): bez okna dołączania – sieć nie zna pseudonimów ani haseł.
  const net = Hejka.roomProtocolOf(room);
  if (net) {
    const text = [tr("{who} zaprasza cię do konferencji {name}.", { who, name: net.name }), reason ? tr("„{text}”", { text: reason }) : "",
      tr("Czy chcesz dołączyć?")].filter(Boolean).join("\n\n");
    const accept = await confirm(tr("Konferencja {name}", { name: net.name }), text);
    invoke("protocol_room_answer", { account, room, accept }).catch(err);
    return;
  }
  const text = [tr("{who} zaprasza cię do pokoju {room}.", { who, room }), reason ? tr("„{text}”", { text: reason }) : "",
    tr("Czy chcesz dołączyć?")].filter(Boolean).join("\n\n");
  if (await confirm(tr("Zaproszenie do pokoju rozmów"), text)) {
    invoke("open_room_join", { target: { account, room, password: password || "" } }).catch(err);
  }
});
// Pliki od kontaktów (XMPP – Jingle/SI, sieci z wtyczek – API 3 `files`; wzór: okno zgody na transfer
// `frmTransferAuth`). Tylko telefon – na komputerze pyta okienko w rogu ekranu (prompts.rs, prompts.js);
// tak samo zaproszenia do pokoi (wyżej). Wszystkie czekające propozycje w jednym pytaniu: jeden plik – Przyjmij/Odrzuć; kilka (od
// jednego kontaktu albo od wielu) – lista z zaznaczeniem, „Przyjmij wszystkie” (po odznaczeniu – „Przyjmij
// zaznaczone”, reszta odrzucona) i „Odrzuć wszystkie” (`plugin_file_answer_many`). Nowa propozycja albo
// odpowiedź w innym oknie (rozmowa, Transfery plików) odświeża pytanie; niezaznaczone pozycje zostają odznaczone.
const offers = { timer: null, open: null, answering: new Set(), unchecked: new Set() };
function offerSize(size) {
  const kb = size < 1024 ? `${size} B` : size < 1048576 ? `${(size / 1024).toFixed(1)} KB` : `${(size / 1048576).toFixed(1)} MB`;
  return I18n.decimal(kb);
}
function scheduleOffers() {
  clearTimeout(offers.timer);
  offers.timer = setTimeout(showOffers, 250); // kilka plików naraz – jedno pytanie
}
async function answerOffers(ids, accept) {
  if (!ids.length) return;
  ids.forEach((id) => offers.answering.add(id));
  try {
    await invoke("plugin_file_answer_many", { ids, accept });
  } catch (e) {
    err(e);
  } finally {
    ids.forEach((id) => offers.answering.delete(id));
  }
}
async function showOffers() {
  const list = (await invoke("transfers_list").catch(() => []))
    .filter((t) => t.incoming && t.offer && !offers.answering.has(t.id));
  const ids = list.map((t) => t.id);
  if (offers.open) {
    const same = ids.length === offers.open.ids.length && ids.every((id) => offers.open.ids.includes(id));
    if (!same) offers.open.refresh();
    return;
  }
  if (!ids.length) return;
  const state = { ids, refresh: null, again: false };
  offers.open = state;
  let answer;
  if (list.length === 1) {
    const [t] = list;
    answer = ask({ title: tr("Przyjęcie pliku"), ok: tr("Przyjmij"), cancel: tr("Odrzuć"),
      text: [tr("{jid} chce wysłać ci plik:", { jid: Hejka.transferPeer(t) }), `${t.name} (${offerSize(t.size)})`, tr("Czy chcesz go przyjąć?")],
      init: (_form, finish) => { state.refresh = () => { state.again = true; finish(null); }; } })
      .then((v) => ({ accept: v ? ids : [], reject: v ? [] : ids }));
  } else {
    const senders = new Set(list.map(Hejka.transferPeer));
    const total = list.reduce((n, t) => n + (t.size || 0), 0);
    const text = senders.size === 1
      ? tr("{jid} chce wysłać ci pliki ({count}, razem {total}):", { jid: Hejka.transferPeer(list[0]), count: list.length, total: offerSize(total) })
      : tr("Kontakty chcą wysłać ci pliki ({count}, razem {total}):", { count: list.length, total: offerSize(total) });
    answer = ask({
      title: tr("Przyjęcie plików"), ok: tr("Przyjmij wszystkie"), cancel: tr("Odrzuć wszystkie"),
      text: [text, tr("Odznaczone pliki zostaną odrzucone.")],
      fields: list.map((t) => ({ type: "checkbox", name: `f${t.id}`, value: !offers.unchecked.has(t.id),
        label: `${t.name} (${offerSize(t.size)})${senders.size > 1 ? ` – ${Hejka.transferPeer(t)}` : ""}` })),
      init: (form, finish) => {
        state.refresh = () => {
          for (const input of form.querySelectorAll(".offer-list input")) {
            const id = Number(input.name.slice(1));
            if (input.checked) offers.unchecked.delete(id); else offers.unchecked.add(id);
          }
          state.again = true;
          finish(null);
        };
        const boxes = [...form.querySelectorAll("label.check")];
        const listBox = node(html`<div class="offer-list"></div>`);
        boxes[0].before(listBox);
        listBox.append(...boxes);
        const ok = form.querySelector("button[type=submit]");
        const relabel = () => {
          const checked = form.querySelectorAll(".offer-list input:checked").length;
          ok.textContent = checked === list.length ? tr("Przyjmij wszystkie") : tr("Przyjmij zaznaczone ({count})", { count: checked });
          ok.disabled = checked === 0;
        };
        form.addEventListener("change", relabel);
        relabel();
      },
    }).then((v) => {
      if (!v) return { accept: [], reject: ids };
      return { accept: ids.filter((id) => v[`f${id}`]), reject: ids.filter((id) => !v[`f${id}`]) };
    });
  }
  const { accept, reject } = await answer;
  offers.open = null;
  if (state.again) {
    // Odświeżenie (nowy plik albo odpowiedź w innym oknie) – bez odpowiedzi; zapamiętane odznaczenia.
    scheduleOffers();
    return;
  }
  offers.unchecked.clear();
  await Promise.all([answerOffers(accept, true), answerOffers(reject, false)]);
}
listen("plugin-file-offer", scheduleOffers);
listen("transfers-changed", () => { if (offers.open) scheduleOffers(); });
// Przychodząca rozmowa audio/video na telefonie (wzór: „Odbierz” / „Odrzuć”): ekran na całe okno główne
// (ringing.js) z dzwonkiem powtarzanym co 3 s, aż rozmówca się rozłączy, minie czas albo użytkownik odpowie.
// Na komputerze to samo pokazuje osobne okienko (`ringing.html`, tworzy je rdzeń) – tu nic nie przychodzi.
let ringing = null;
function stopRinging() {
  if (!ringing) return;
  clearInterval(ringing.timer);
  ringing.el.remove();
  ringing = null;
}
function showRinging(c) {
  if (ringing && ringing.id === c.id) return;
  stopRinging();
  const el = node(html`<div class="ring-overlay">${HejkaRinging.screen(c, (accept) => {
    invoke(accept ? "call_accept" : "call_hangup", { id: c.id }).catch(err).finally(stopRinging);
  })}</div>`);
  document.body.append(el);
  ringing = { id: c.id, el, timer: setInterval(() => invoke("call_current").then((n) => {
    if (!HejkaRinging.isRinging(n) || n.id !== c.id) stopRinging();
    else window.dispatchEvent(new CustomEvent("hejka-ring"));
  }).catch(stopRinging), 3000) };
}
// Pełne dane (np. nazwa pokoju zaproszenia do rozmowy grupowej) – z rdzenia.
listen("call-incoming", () => invoke("call_current").then((c) => { if (HejkaRinging.isRinging(c)) showRinging(c); }).catch(() => {}));
listen("call-changed", () => {
  if (!ringing) return;
  invoke("call_current").then((c) => { if (!HejkaRinging.isRinging(c) || c.id !== ringing.id) stopRinging(); })
    .catch(stopRinging);
});
// Strona wczytana od nowa w czasie dzwonienia (Android: odtworzona aktywność, start z powiadomienia).
if (document.documentElement.classList.contains("mobile")) {
  invoke("call_current").then((c) => { if (HejkaRinging.isRinging(c)) showRinging(c); }).catch(() => {});
}
listen("settings-changed", () => { refreshSettings(); loadSounds(); });
listen("addons-changed", () => { refreshAll(); loadSounds(); });
listen("skin-changed", () => loadSounds()); // dźwięki skórki

// ------------------------------------------------------------------ dźwięki
// Pliki zestawu (adresy data: sprawdzone w rdzeniu) albo krótkie tony syntezowane.

const TONES = {
  message_first: [523, 659, 784],
  message_in: [660, 880],
  message_out: [880, 660],
  room_in: [587, 740],
  room_out: [740, 587],
  attention: [988, 784, 988, 784],
  contact_online: [784, 1047],
  auth_request: [440, 440, 660],
  notification: [698, 880],
  transfer: [523, 523],
  transfer_end: [523, 784, 1047],
  call_in: [659, 784, 659, 784, 659, 784],
  call_end: [784, 523],
};
const sounds = { view: null, ctx: null, sleep: 0 };

async function loadSounds() {
  sounds.view = await invoke("sounds_view").catch(() => null);
}

/** Tony wbudowane. Kontekst dźwięku śpi poza tonami: działający pracuje bez przerwy także w ciszy
 *  (WebKitGTK – ok. 1000 wybudzeń na sekundę do zamknięcia programu). */
function tone(notes, volume) {
  sounds.ctx = sounds.ctx || new AudioContext();
  const ctx = sounds.ctx;
  clearTimeout(sounds.sleep);
  // Zawsze, nie tylko w stanie „suspended” – zaczęte usypianie jeszcze go nie pokazuje.
  ctx.resume().catch(() => {});
  let t = ctx.currentTime + 0.01;
  for (const f of notes) {
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = "sine";
    osc.frequency.value = f;
    gain.gain.setValueAtTime(0, t);
    gain.gain.linearRampToValueAtTime(0.25 * volume, t + 0.01);
    gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.11);
    osc.connect(gain).connect(ctx.destination);
    osc.start(t);
    osc.stop(t + 0.12);
    t += 0.1;
  }
  // Zapas na bufor urządzenia i wznowienie, żeby nie uciąć końcówki.
  sounds.sleep = setTimeout(() => ctx.suspend().catch(() => {}), notes.length * 100 + 1500);
}

// Dzwonek powtarzany w czasie pytania o odbiór rozmowy (rdzeń sprawdza ustawienia dźwięków).
window.addEventListener("hejka-ring", () => invoke("call_ring").catch(() => {}));
listen("play-sound", (id) => playSound(id));
function playSound(id) {
  const v = sounds.view;
  if (!v) return;
  const volume = Math.max(0, Math.min(100, v.volume)) / 100;
  try {
    if (v.files[id]) {
      const a = new Audio(v.files[id]);
      a.volume = volume;
      a.play().catch(() => {});
    } else if (TONES[id]) {
      tone(TONES[id], volume);
    }
  } catch {
    // Brak dźwięku nie przerywa pracy programu.
  }
}
loadSounds();

// ------------------------------------------------------------------ widoki (Android)
// Okna programu na telefonie: ramki na stosie nad listą kontaktów – stos, ramki i wiadomości ramek w views.js
// (`HejkaViews.host`). Tutaj tylko miejsca w oknie głównym i to, co okno robi przy otwarciu widoku.
const WARM_CHAT = /Android/i.test(navigator.userAgent);
const views = HejkaViews.host({
  layer: $("#views"), frames: $("#view-frames"), title: $("#view-title"), warmChat: WARM_CHAT,
  onOpen: () => closeMenus(),
  onSnack: (text) => snackbar(text),
});
// Strona okna głównego wczytana od nowa (Android odtworzył aktywność, proces żył dalej): ramek nie ma, więc
// rdzeń zeruje swój stos widoków – inaczej uważałby np. rozmowę za otwartą i jej nie otwierał.
if (MOBILE) invoke("views_reset").catch(() => {});

$("#select-cancel").addEventListener("click", clearMulti);
// Tryb zaznaczania kończy wybrane polecenie (menu albo arkusz zaznaczonych) i przejście do innego widoku.
document.addEventListener("click", (ev) => {
  if (!selectMode || !(ev.target instanceof Element)) return;
  if (ev.target.closest("#tabs [data-tab]")
    || ev.target.closest(":is(.touch-sheet, .popup.root) :is([role=menuitem]:not(.has-sub), .sheet-quick button, .sheet-chips button)")) {
    setTimeout(clearMulti, 0);
  }
}, true);
$("#select-menu").addEventListener("click", (ev) => {
  ev.stopPropagation(); // kliknięcie na dokumencie zamyka menu i arkusze
  const r = ev.currentTarget.getBoundingClientRect();
  selectionMenu(r.right, r.bottom);
});
$("#view-back").addEventListener("click", () => window.__hejkaBack());
// Program w tle: wiadomość do widoku rozmowy na wierzchu też daje powiadomienie systemu (telefon),
// a serwery dostają stan „nieaktywny” (CSI) – także przy oknie zwiniętym albo w zasobniku.
document.addEventListener("visibilitychange", () => {
  invoke("app_visible", { visible: !document.hidden }).catch(() => {});
});

// Systemowe Wstecz (Android): rdzeń przekazuje aktywności, czy okno ma co zamknąć (to samo, co sprawdza
// `__hejkaBack`); gdy nie – Wstecz od razu schodzi do pulpitu z działającym połączeniem (MainActivity.kt).
if (WARM_CHAT) {
  let last = null;
  let queued = false;
  const canBack = () => !ringing && (views.count() > 0 || selectMode || compact.open
    || !!document.querySelector(".touch-sheet, .popup.root, dialog[open], .menu.open, .m-layer")
    || !!(window.HejkaRooms && window.HejkaRooms.shown()) || !!(window.HejkaEvents && window.HejkaEvents.shown())
    || !$("#seek").hidden);
  const check = () => {
    queued = false;
    const can = canBack();
    if (can === last) return;
    last = can;
    invoke("back_state", { enabled: can }).catch(() => {});
  };
  const later = () => { if (!queued) { queued = true; requestAnimationFrame(check); } };
  new MutationObserver(later).observe(document.body, { childList: true, subtree: true, attributes: true,
    attributeFilter: ["hidden", "open", "class"] });
  // W tle nikt nie naciśnie Wstecz; po powrocie sprawdzane od razu.
  setInterval(() => { if (!document.hidden) check(); }, 1000);
  document.addEventListener("visibilitychange", () => { if (!document.hidden) check(); });
}

/** Systemowe Wstecz (MainActivity.kt): `false` – nic do zamknięcia, program schodzi do pulpitu (nie kończy się). */
window.__hejkaBack = () => {
  // Przychodząca rozmowa: Wstecz nie odpowiada na nią – program schodzi do pulpitu, dzwoni dalej
  // (powiadomienie z „Odbierz” i „Odrzuć”).
  if (ringing) return false;
  // Warstwa na cały ekran nad widokami (wybór kontaktu, formularz – mobile.js) – najpierw ona (i jej arkusz).
  if (document.querySelector("body > .m-layer") && Hejka.back()) return true;
  if (views.back()) return true;
  // Najpierw warstwy nad listą: menu, arkusz (w nowym interfejsie – najpierw rozwinięta sekcja), menu
  // podręczne, okno pytania (Hejka.back); dopiero potem zaznaczenie kontaktów.
  if (compact.open || document.querySelector(".menu.open")) { closeMenus(); return true; }
  if (Hejka.back()) return true;
  if (selectMode) { clearMulti(); return true; }
  // Widok „Czaty”: najpierw folder wyżej (np. z kanałów serwera Discorda do serwerów), potem kontakty.
  if (window.HejkaRooms && window.HejkaRooms.shown()) { if (!window.HejkaRooms.up()) window.HejkaRooms.hide(); return true; }
  if (window.HejkaEvents && window.HejkaEvents.shown()) { window.HejkaEvents.hide(); return true; }
  if (!$("#seek").hidden) { closeSeek(); return true; }
  return false;
};

/**
 * Gest Wstecz w toku (MainActivity.kt, Android 14+): `p` – postęp 0–1, `null` – przerwany. Podgląd tylko tam, gdzie
 * `__hejkaBack` zamknąłby cały widok – te same wyjątki co wyżej.
 */
window.__hejkaBackPeek = (p) => {
  if (p !== null && (ringing || document.querySelector("body > .m-layer"))) return;
  views.peek(p);
};

// Szkielet okna ze skórki (wzór: Contacts/Body.htm) – miejsca to elementy programu.
Hejka.defineSkeleton("list-body", {
  menu: $("#menubar"), views: $("#tabs"), account: $("#me"), notices: $("#notices"),
  auth: $("#auth-requests"), list: $("#list"), seek: $("#seek"), rooms: $("#rooms-view"),
  events: $("#events-view"), statusbar: $("#statusbar"),
}, { events: "rooms" });
/** Zakończenie programu; przy trwających transferach – pytanie (wzór: ExitWithTransfers). */
async function quitApp() {
  const n = await invoke("transfers_active").catch(() => 0);
  if (n > 0 && !(await confirm(tr("Transfery plików"),
    tr("Masz aktywne transfery plików. Czy mimo tego chcesz wyłączyć program i je przerwać?")))) return;
  invoke("app_quit").catch(err);
}
listen("quit-request", quitApp);

Hejka.onTemplates(() => {
  renderAccountCard();
  resetRosterNodes();
  renderRoster();
  touchLayout();
});
touchLayout();

// Telefon: dotknięte powiadomienie systemu – widok „Powiadomienia” pod rozmową (Wstecz wraca do niego).
listen("notification-tapped", () => {
  const tab = $("#tabs [data-tab=events]");
  if (tab && !tab.hidden && window.HejkaEvents) window.HejkaEvents.show();
});

// „Udostępnij do Hejki” (Android, etap 12b H): tekst albo pliki z innej aplikacji – wybór rozmowy (dostępni
// i ostatnio pisący na górze); tekst trafia do pola pisania, pliki – do wysyłki jak z wyboru pliku.
let shareAsking = false;
async function askShare() {
  if (shareAsking) return;
  const p = await invoke("share_pending").catch(() => null);
  if (!p) return;
  shareAsking = true;
  try {
    const seen = new Set();
    const all = view.groups.flatMap((g) => g.contacts)
      .filter((c) => !seen.has(`${c.account}|${c.jid}`) && seen.add(`${c.account}|${c.jid}`));
    all.sort((a, b) => (b.unread || 0) - (a.unread || 0)
      || Number(a.availability === "unavailable") - Number(b.availability === "unavailable")
      || a.name.localeCompare(b.name, I18n.language));
    if (!all.length) {
      notice(tr("Udostępnianie: lista kontaktów jest pusta – połącz konto."));
      invoke("share_cancel").catch(() => {});
      return;
    }
    const what = [p.text ? tr("„{text}”", { text: p.text.length > 80 ? `${p.text.slice(0, 80)}…` : p.text }) : "",
      p.files ? tr("plików: {count}", { count: p.files }) : ""].filter(Boolean).join(", ");
    // Nowy interfejs telefonu (etap 12d R1): wybór kontaktu (K6) z ostatnimi rozmowami i wpisanym adresem.
    if (Hejka.m.active()) {
      const picked = await Hejka.m.pickContact({ title: tr("Udostępnij do…"), note: tr("Do kogo wysłać {what}?", { what }),
        accounts: view.overview.accounts.map((a) => ({ id: a.id, jid: a.jid })), account: (onlineAccounts()[0] || {}).id });
      if (!picked) { invoke("share_cancel").catch(() => {}); return; }
      await invoke("share_deliver", { account: picked.account, jid: picked.jid });
      return;
    }
    const list = all.slice(0, 300);
    const v = await ask({ title: tr("Udostępnij do Hejki"), text: tr("Do kogo wysłać {what}?", { what }), ok: tr("Dalej"),
      fields: [{ name: "to", label: tr("Rozmowa z:"), type: "select", value: "0",
        options: list.map((c, i) => [String(i), c.name === c.jid ? c.jid : `${c.name} (${c.jid})`]) }] });
    const c = v && list[Number(v.to)];
    if (!c) { invoke("share_cancel").catch(() => {}); return; }
    await invoke("share_deliver", { account: c.account, jid: c.jid });
  } catch (e) {
    err(e);
  } finally {
    shareAsking = false;
  }
}
listen("share-received", askShare);

/** Widok po uruchomieniu (etap 11): „auto” – Kontakty (jak wzór; na telefonie od 2026-12-21, wcześniej Powiadomienia). */
async function startView() {
  await refreshAll();
  const s = view.settings || {};
  const chat = s.chat || {};
  const want = chat.start_view === "auto" || !chat.start_view ? "contacts" : chat.start_view;
  const tab = $("#tabs [data-tab=events]");
  if (want === "events" && chat.notifications_view !== false && tab && !tab.hidden && window.HejkaEvents) {
    window.HejkaEvents.show();
  }
}
startView().then(askShare);

// ------------------------------------------------------------------ paski systemu (Android, etap 12d M3.9)
// Nowy interfejs telefonu: pasy pod paskiem stanu i nawigacji w kolorze tego, co jest u góry i u dołu ekranu
// (nagłówek rozmowy, pasek widoku, dolny pasek – także w ramce widoku i skórce), ikony systemu jasne albo
// ciemne według tła (`system_bars`). Sprawdzane co 0,7 s, wysyłane tylko po zmianie; bez nowego interfejsu –
// wygląd motywu.
(() => {
  if (!/Android/i.test(navigator.userAgent)) return;
  const hex = (n) => n.toString(16).padStart(2, "0");
  /** Pierwszy nieprzezroczysty kolor tła (albo pierwszy kolor gradientu) od elementu w górę – `#rrggbb`. */
  function colorAt(doc, x, y, depth = 0) {
    let el = doc.elementFromPoint(x, y);
    if (el && el.tagName === "IFRAME" && depth < 2) {
      const r = el.getBoundingClientRect();
      try { return colorAt(el.contentDocument, x - r.left, y - r.top, depth + 1); } catch { /* inne źródło */ }
    }
    for (; el; el = el.parentElement) {
      const st = getComputedStyle(el);
      for (const src of [st.backgroundColor, st.backgroundImage]) {
        const m = /rgba?\(\s*(\d+),\s*(\d+),\s*(\d+)(?:,\s*([\d.]+))?\)/.exec(src || "");
        if (m && (m[4] === undefined || Number(m[4]) > 0.5)) return `#${hex(+m[1])}${hex(+m[2])}${hex(+m[3])}`;
      }
    }
    return "";
  }
  let last = null;
  setInterval(() => {
    if (document.hidden) return;
    const modern = document.documentElement.classList.contains("touch-modern");
    let next = "|";
    if (modern) {
      const top = colorAt(document, innerWidth / 2, 1) || "";
      const bottom = colorAt(document, innerWidth / 2, innerHeight - 2) || top;
      if (top) next = `${top}|${bottom}`;
    }
    if (next === last || (last === null && next === "|")) return;
    last = next;
    const [top, bottom] = next.split("|");
    invoke("system_bars", { top, bottom }).catch(() => {});
  }, 700);
})();
