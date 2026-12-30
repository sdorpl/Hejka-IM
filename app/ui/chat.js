// Okno rozmów z zakładkami. Treść wiadomości i nazwy – tylko jako tekst.
// Okno rysuje Lit; dymki wiadomości (szablony skórek `message-*`) i ich części – załączniki, galerie, reakcje,
// odtwarzacz – zostają gotowymi elementami (`h()`): żyją dłużej niż jedno rysowanie i jest ich najwięcej.
"use strict";

const { invoke, listen, $, h, CHAT_STATES, notice, popup, ask, confirm, time, smartDate, withEmoticons, emoticonNode,
  fragment, hasTemplate, node } = Hejka;
const { html, render: draw, nothing } = Lit;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const view = {
  chats: [], // ChatView z rdzenia
  active: null, // klucz "konto|jid"
  settings: null,
  typingSent: null, // stan pisania wysłany w aktywnej rozmowie
  typingTimer: 0,
  ownJids: {}, // konto → własny JID (awatar w wiadomościach wychodzących)
  compose: null, // odpowiedź albo poprawka: { mode: "reply" | "edit", line: id }
};

const key = (c) => `${c.account}|${c.jid}`;
const current = () => view.chats.find((c) => key(c) === view.active);

async function load() {
  try {
    const [chats, settings, accounts] = await Promise.all([invoke("chat_list"), invoke("settings_get"),
      invoke("accounts_list"), Hejka.skinReady]);
    view.chats = chats;
    view.settings = settings;
    applyChatFont();
    view.ownJids = Object.fromEntries(accounts.map((a) => [a.id, a.jid]));
    Hejka.protocolsReady.then(loadTrees);
    // Obrazki sieci z wtyczek (`images`) zależą od listy sieci – wiersze wyrysowane przed nią od nowa.
    Hejka.protocolsReady.then(() => { if (current()) refreshMessages(); });
  } catch (e) {
    notice(e);
  }
  if (!current() && view.chats.length) {
    const k = key(view.chats[view.chats.length - 1]);
    // Okno na wierzchu – zakładka oglądana (przeczytana); otwarte w tle – tylko wybrana.
    if (document.hasFocus()) return activate(k);
    view.active = k;
  }
  // Ta sama rozmowa (np. nowa karta w tle) – bez przewijania; inna – od kreski „nowe”.
  if (view.active && view.active === shown) {
    renderTabs();
    refreshMessages();
    renderRoom();
    renderStranger();
    renderStatus();
  } else render();
}
/** Rozmowa ostatnio pokazana przez `render` (przerysowanie tej samej – bez przewijania). */
var shown = null;

/** Nazwy pokojów z serwera (disco#info) – nagłówek i karty (`roomHeadName`, `tabName`; etap 12d M3.8). */
const roomTitles = new Map();

function render() {
  shown = view.active;
  renderTabs();
  renderMessages();
  renderRoom();
  renderStranger();
  renderStatus();
}

const tabStatus = (c) => (c.room ? (c.room.joined ? "available" : "unavailable") : c.availability);

/** Nazwa na karcie: pokój XMPP z nazwą z serwera (nagłówek, `roomTitles`) – ta nazwa, inaczej nazwa rozmowy. */
function tabName(c) {
  return (c.room && !c.net && roomTitles.get(c.jid.toLowerCase())) || c.name;
}

/** Napis na karcie: nazwa i liczba nieprzeczytanych. */
const tabLabel = (c) => (c.unread ? `${tabName(c)} (${c.unread})` : tabName(c));

/** Kropka stanu w szablonie Lit – ten sam element co `Hejka.stateDot`. */
const dotView = (status, jid) => Lit.html`<span class="status-dot" data-status=${status}
  data-net=${Lit.ifDefined(Hejka.netOf(jid) || undefined)}></span>`;

const tabView = (c) => Lit.html`<div role="tab" title=${c.jid}
  class=${`tab${key(c) === view.active ? " active" : ""}${c.unread || c.fresh ? " unread" : ""}`}
  @click=${() => activate(key(c))} @auxclick=${(ev) => { if (ev.button === 1) closeTab(c); }}
  >${dotView(tabStatus(c), c.jid)}<span class="tab-name">${tabLabel(c)}</span>${tabBadges(c)}<button type="button"
  class="tab-close" title=${tr("Zamknij")} @click=${(ev) => { ev.stopPropagation(); closeTab(c); }}>×</button></div>`;

/** Aktywna karta i napisy przy ostatnim rysowaniu paska – bez zmian pasek się nie przewija. */
var stripShown = ""; // var – renderTabs może zadziałać przed tym wierszem

function renderTabs() {
  // Jedna rozmowa: nowy interfejs telefonu chowa pasek zakładek (chat.css; etap 12d M3.5).
  document.body.classList.toggle("single-chat", view.chats.length < 2);
  // Lit zmienia tylko karty, które się różnią.
  Lit.render(Lit.repeat(view.chats, key, tabView), $("#tab-strip"));
  // Przy wielu kartach (zwężonych do najmniejszej szerokości) aktywna ma być widoczna.
  const strip = [view.active, ...view.chats.map(tabLabel)].join("\n");
  if (strip !== stripShown) {
    stripShown = strip;
    $("#tab-strip .tab.active")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
  renderContext();
}

// Pasek kart bez widocznego suwaka – kółko myszy przewija go w poziomie.
$("#tab-strip").addEventListener("wheel", (ev) => {
  const strip = ev.currentTarget;
  if (strip.scrollWidth <= strip.clientWidth || ev.deltaX) return;
  ev.preventDefault();
  strip.scrollLeft += ev.deltaY;
}, { passive: false });

// Wiadomości ze szablonów skórki (wzór: Message/in.htm, out.htm, groupin.htm, groupout.htm, chat.htm,
// chatgroup.htm, info.htm kompozycji AQQ-RS). Kolejna wiadomość tej samej osoby do 5 minut – szablon „-next”,
// gdy skórka go ma (reguła z AQQ-RS app/src/lib.rs, MIT).
const NEXT_WITHIN = 300;

/** Klasa koloru pseudonimu nick-1 … nick-24 – na podstawie AQQ-RS (crates/aqq-theme/src/messages.rs
 * `nick_color_index`, FNV-1a po bajtach UTF-8), MIT. */
function nickColor(nick) {
  let hash = 2166136261;
  for (const b of new TextEncoder().encode(nick)) {
    hash ^= b;
    hash = Math.imul(hash, 16777619) >>> 0;
  }
  return `nick-${(hash % 24) + 1}`;
}

const sender = (c, line) => (c.room ? line.resource || "?" : line.incoming ? "in" : "out");

function isNext(c, line, prev) {
  return Boolean(prev && !prev.system && !line.system && sender(c, prev) === sender(c, line)
    && prev.incoming === line.incoming && Math.abs(line.time - prev.time) < NEXT_WITHIN);
}

/** Znaczek nietypowej wiadomości sieci wtyczki (od 0.9.21): SMS z bramki, komunikat sieci. */
const kindNode = (line) => (line.kind ? h("span", { class: "msg-kind" }, line.kind === "sms" ? "SMS" : tr("Sieć")) : null);

/** Napis w miejscu treści: wycofana przez nadawcę albo usunięta przez moderatora pokoju (`moderated` – powód). */
const goneText = (line) => (typeof line.moderated !== "string" ? tr("Wiadomość wycofana")
  : line.moderated ? tr("Wiadomość usunięta przez moderatora: {reason}", { reason: line.moderated })
  : tr("Wiadomość usunięta przez moderatora"));

function lineNode(c, line, prev, link, group) {
  const values = { time: time(line.time), date: smartDate(line.time) };
  if (line.system) {
    return fragment("message-info", { values, slots: { text: line.body },
      cls: `msg system${line.kind ? ` notice-${line.kind}` : ""}` });
  }
  const dir = line.incoming ? "in" : "out";
  // W pokoju nadawcą jest pseudonim (także własny); w konferencji sieci z wtyczki – nazwa z listy kontaktów.
  const who = c.room ? roomName(c, line.resource) || "?" : line.incoming ? c.name : tr("Ja");
  const room = Boolean(c.room);
  const names = room ? ["room-message", `message-${dir}`] : [`message-${dir}`];
  const nextName = room ? "room-message-next" : `message-${dir}-next`;
  const next = isNext(c, line, prev) && hasTemplate(nextName);
  const occupant = room && line.incoming ? c.room.occupants[line.resource] : null;
  const state = room ? occupant && occupant.availability : line.incoming ? c.availability : null;
  Object.assign(values, {
    name: who, jid: room ? `${c.jid}/${line.resource || ""}` : line.incoming ? c.jid : "",
    direction: dir, "nick-color": room ? nickColor(who) : "",
  });
  const action = !line.retracted && meAction(line.body);
  if (action !== null && action !== false) {
    return fragment("message-info", {
      values, data: { line: String(line.id) },
      on: { contextmenu: room && !roomLineMenu(c) ? null : (ev) => lineMenu(c, line, ev) },
      slots: { text: [h("span", { class: "msg-action-who" }, `* ${who} `), ...bodyNodes(c, action, link)] },
      cls: `msg action ${dir}${line.history ? " history" : ""}`,
    });
  }
  const text = line.retracted
    ? [h("span", { class: "msg-retracted" }, goneText(line))]
    : group ? [galleryNode(group), reactionsNode(c, line)]
    : line.poll ? [kindNode(line), quoteNode(c, line), pollNode(c, line), failedNode(line), reactionsNode(c, line)]
    : [kindNode(line), quoteNode(c, line), ...(SECRET_URL.test((line.body || "").trim()) && LONE_URL.test(line.body.trim()) ? [] : line.styles ? styledNodes(c, ...quoteless(line), line) : bodyNodes(c, line.reply && line.reply.text ? withoutQuote(line.body) : line.body, link, line)),
      attachmentNode(c, line), failedNode(line), reactionsNode(c, line)];
  const el = fragment(next ? [nextName, ...names] : names, {
    values,
    data: { line: String(line.id) },
    on: { contextmenu: room && !roomLineMenu(c) ? null : (ev) => lineMenu(c, line, ev) },
    slots: {
      text,
      "state-icon": state ? Hejka.stateDot(state, room ? occupantJid(c, line.resource) : line.incoming ? c.jid : view.ownJids[c.account] || "") : null,
      // Awatar nadawcy (tylko skórki z miejscem „avatar” w szablonie); w pokoju Jabbera – bez awatara,
      // w konferencji sieci z wtyczki – uczestnika (od 0.9.6, obrazek od sieci).
      avatar: Hejka.avatarNode(room ? (line.incoming ? occupantJid(c, line.resource) : (c.net ? view.ownJids[c.account] || "" : ""))
        : line.incoming ? c.jid : view.ownJids[c.account] || "", "avatar msg-avatar"),
    },
    cls: `msg ${dir}${line.kind ? ` kind-${line.kind}` : ""}${line.history ? " history" : ""}${next ? " next" : ""}${line.delivered ? " delivered" : ""}`
      + `${line.displayed ? " displayed" : ""}${line.edited ? " edited" : ""}${line.retracted ? " retracted" : ""}`
      + `${line.encrypted ? " encrypted" : ""}${line.untrusted ? " untrusted" : ""}${typeof line.failed === "string" ? " failed" : ""}`
      + `${!line.retracted && !line.reply && HejkaStickers.only(line.body) ? " sticker-only" : ""}`
      + `${room && line.incoming && !line.retracted && mentions(line.body, c.room.nick) ? " mentioned" : ""}`,
  });
  return el;
}

// ------------------------------------------------------------------ współczesne wiadomości (ponad wzór)
// Odpowiedzi, poprawki, wycofanie, reakcje – rozmowy z kontaktem, pokoje Jabbera ze stałymi identyfikatorami
// i konferencje sieci z wtyczki z tymi funkcjami; każde włączane w Ustawieniach.

/** Polecenia włączonych wtyczek (`plugin_ui`) – wczytuje je `loadPluginTools` niżej. */
let pluginCommands = [];
/** Rozszerzenie rozmów włączone w ustawieniach; z rozmową `c` sieci wtyczki – także gdy sieć ma
 * funkcję o tej nazwie (`protocol.features`: `replies`, `corrections`, `retraction`, `reactions`). */
const chatOpt = (name, c) => {
  if (!(view.settings && view.settings.chat[name])) return false;
  // Pokój: konferencja sieci z wtyczki – funkcja sieci, pokój Jabbera – gdy nadaje identyfikatory wiadomości.
  if (c && c.room) return c.net ? Hejka.hasFeature(Hejka.roomProtocolOf(c.jid), name) : c.room.changes;
  const p = c && Hejka.protocolOf(c.jid);
  return !p || Hejka.hasFeature(p, name);
};

/** Treść bez wiersza cytatu od wtyczki (`↪ kto: początek`) – gdy cytat rysuje program. */
const withoutQuote = (body) => body.replace(/^↪ [^\n]*(?:\n|$)/, "");

/** Wiadomość, do której należy wiersz: plik wiadomości z treścią albo kilkoma obrazkami jest osobnym wierszem bez
 *  identyfikatora, tuż pod jej wierszem (`media_line` w rdzeniu) – reakcje, odpowiedź i polecenia dotyczą jej. */
function messageOf(c, line) {
  if (line.has_id || line.system || !(line.silent || line.history) || !isMediaMark(line.body)) return line;
  for (let i = c.lines.findIndex((l) => l.id === line.id) - 1; i >= 0; i -= 1) {
    const l = c.lines[i];
    if (l.system || l.time !== line.time || l.incoming !== line.incoming || (l.resource || "") !== (line.resource || "")) break;
    if (l.has_id) return l;
    if (!isMediaMark(l.body)) break;
  }
  return line;
}

/** Reakcje pod wiadomością: rozmówcy i własne (własne – zaznaczone; kliknięcie wycofuje). „☺+” stoi w każdym dymku,
 *  na który można zareagować; bez reakcji – na końcu treści (klasa `add-only`), żeby nie dokładać wiersza. */
function reactionsNode(c, line) {
  // Plik wiadomości: sam „☺+”; reakcje stoją przy jej treści.
  const whole = messageOf(c, line);
  const all = [...(line.their_reactions || []), ...(line.my_reactions || [])];
  const can = reactable(c, whole);
  if (!all.length && !can) return null;
  const counts = new Map();
  for (const r of all) counts.set(r, (counts.get(r) || 0) + 1);
  const mine = new Set(line.my_reactions || []);
  return h("div", { class: `msg-reactions${all.length ? "" : " add-only"}` }, [...counts].map(([r, n]) => h("button", {
    type: "button", class: mine.has(r) ? "mine" : "", disabled: !can,
    title: mine.has(r) ? tr("Wycofaj reakcję") : tr("Dodaj reakcję"),
    onclick: () => react(c, line, r),
  }, reactionLabel(c, r), n > 1 ? ` ${n}` : null)),
  // Szybkie dodanie innej reakcji (wzór: Discord) – okno wyboru. Znak „☺+” jest z arkusza: nie trafia do
  // kopiowanego tekstu ani do wyszukiwania w rozmowie.
  can ? h("button", { type: "button", class: "react-add", title: tr("Dodaj reakcję"), "aria-label": tr("Dodaj reakcję"),
    onclick: () => pickReaction(c, whole) }) : null);
}

/** Reakcja do pokazania: emoji sieci wtyczki – obrazek, reszta – tekst. */
function reactionLabel(c, r) {
  const e = netDomain(c) && HejkaEmoji.parse(r);
  return e ? HejkaEmoji.node(c.account, e) : r;
}
/** Najczęstsze reakcje dostępne w rozmowie (emoji sieci – tylko z zestawów jej konta). */
const frequentReactions = (c, n) => HejkaReactions.frequent(n, (e) => !!netDomain(c) && HejkaEmoji.has(c.account, e.id));

/** Można reagować: wiersz bieżący albo z historii sieci z identyfikatorem wiadomości (od 0.9.15). */
const reactable = (c, line) => chatOpt("reactions", c) && !line.retracted && !line.system
  && (!line.history || !!line.has_id);

/** Okno wyboru reakcji dla wiersza. */
function pickReaction(c, line) {
  HejkaReactions.picker((r) => react(c, line, r), line.my_reactions || [],
    netDomain(c) ? { account: c.account, sets: () => HejkaEmoji.setsOf(c.account, spaceOf[c.account]) } : null);
}

function react(c, line, reaction) {
  // Dodanie (nie wycofanie) liczy się do „Często używane”.
  if (!(line.my_reactions || []).includes(reaction)) HejkaReactions.record(reaction);
  invoke("chat_react", { account: c.account, jid: c.jid, line: line.id, reaction }).catch(notice);
}

/** Menu wiersza w pokoju – tylko konferencja sieci z wtyczki, która zmienia wiadomości. */
const roomLineMenu = (c) => ["replies", "corrections", "retraction", "reactions"].some((f) => chatOpt(f, c))
  || HejkaFlags.shares(c, "hide") || pluginCommands.some((x) => x.place === "message" && x.domain && x.domain === netDomain(c));

/** Ostatni własny wiersz bieżącej sesji (do poprawki). */
function lastOwn(c) {
  for (let i = c.lines.length - 1; i >= 0; i -= 1) {
    const l = c.lines[i];
    if (!l.incoming && !l.system && !l.history) return l.retracted ? null : l;
  }
  return null;
}

const ownLive = (line) => !line.incoming && !line.system && !line.history && !line.retracted;
/** Poprawić można tylko ostatnią własną wiadomość (XEP-0308; tak samo sprawdza `chat_correct`). */
const canCorrect = (c, line) => chatOpt("corrections", c) && ownLive(line) && !HejkaStickers.has(line.body) && lastOwn(c) === line;
const canRetract = (c, line) => chatOpt("retraction", c) && ownLive(line);

/** Wycofanie własnej wiadomości; `sure` – bez pytania. */
async function retractLine(c, line, sure = false) {
  if (sure || await confirm(tr("Wycofaj wiadomość"), tr("Wycofać tę wiadomość? Rozmówca z programem, który to obsługuje, przestanie ją widzieć."))) {
    invoke("chat_retract", { account: c.account, jid: c.jid, line: line.id }).catch(notice);
  }
}

/** Moderator pokoju Jabbera może usunąć cudzą wiadomość (XEP-0425); bieżącą własną – wycofuje. */
const canModerate = (c, line) => Boolean(c.room && !c.net && c.room.moderation && chatOpt("retraction", c)
  && (myOccupant(c) || {}).role === "moderator" && line.has_id && !line.system && !line.retracted) && !canRetract(c, line);

async function moderateLine(c, line) {
  const v = await ask({ title: tr("Usuń wiadomość"), ok: tr("Usuń"),
    text: tr("Usunąć tę wiadomość z pokoju? Zniknie u osób, których program to obsługuje; pozostałe mogą ją nadal widzieć."),
    fields: [{ name: "reason", label: tr("Powód (opcjonalnie):"), value: "", max: 300 }] });
  if (v) invoke("room_moderate", { account: c.account, room: c.jid, line: line.id, reason: v.reason }).catch(notice);
}

function lineMenu(c, line, ev) {
  if (line.system) return;
  ev.preventDefault();
  const whole = messageOf(c, line);
  // Szybkie reakcje (wzór: Discord): rząd najczęściej używanych emoji nad pozycjami menu (komputer i telefon),
  // na końcu „☺+” – okno wyboru z wyszukiwaniem (także `:nazwa:` własnego emoji serwera sieci wtyczki).
  const reactions = [...frequentReactions(c, 5).map((r) => ({
    label: reactionLabel(c, r), checked: (whole.my_reactions || []).includes(r), action: () => react(c, whole, r),
  })), { label: "☺+", title: tr("Inna reakcja"), action: () => pickReaction(c, whole) }];
  const other = { label: tr("Inna reakcja…"), action: () => pickReaction(c, whole) };
  const items = [
    canReply(c, whole) ? { label: tr("Odpowiedz"), icon: "message", quick: true,
      action: () => startCompose(c, whole, "reply") } : undefined,
    canCorrect(c, line)
      ? { label: tr("Popraw"), icon: "edit", action: () => startCompose(c, line, "edit") } : undefined,
    canRetract(c, whole) ? { label: tr("Wycofaj…"), danger: true, action: () => retractLine(c, whole) } : undefined,
    HejkaFlags.hideItem(c, whole),
    canModerate(c, whole) ? { label: tr("Usuń wiadomość…"), danger: true, action: () => moderateLine(c, whole) } : undefined,
    // Telefon (nowy interfejs): ten sam wybór otwiera „☺+” w rzędzie nad pozycjami arkusza.
    reactable(c, whole) && !modernUi() ? other : undefined,
  ].filter(Boolean);
  if (!line.retracted) {
    if (items.length) items.push(null);
    items.push({ label: tr("Kopiuj treść"), icon: "copy", quick: true, quickLabel: tr("Kopiuj"),
      action: () => navigator.clipboard.writeText(Hejka.emojiText(bodyWithLinks(line))).catch(() => {}) });
  }
  if (!line.retracted) {
    const stickers = HejkaStickers.split(line.body).filter((p) => typeof p !== "string");
    // Kilka naklejek w jednej wiadomości: pozycja dotyczy pierwszej.
    if (stickers.length) {
      const item = HejkaStickers.favoriteItem(c.account, stickers[0].id, notice);
      if (item) items.push(item);
    }
  }
  // API 3: polecenia wtyczek dla zaznaczonego tekstu wiadomości (bez zaznaczenia – cała treść).
  if (!line.retracted) {
    const sel = String(window.getSelection() || "").trim();
    items.push(...pluginTextItems(sel || Hejka.emojiText(line.body)), ...pluginMessageItems(c, whole));
  }
  items.push(null, c.room ? null : loadPreviousItem(c), { label: tr("Znajdź w rozmowie…"), icon: "search", action: () => openFind() });
  popup(items.filter((x, i) => x !== null || items[i - 1] !== null), ev.clientX, ev.clientY, {
    head: { name: c.room ? roomName(c, line.resource) || "?" : line.incoming ? c.name || c.jid : tr("Ja"), sub: `${smartDate(line.time)} ${time(line.time)}`.trim(),
      desc: line.retracted ? "" : Hejka.emojiText(hiddenBody(line)) || "" },
    chips: reactable(c, whole) ? reactions : null,
  });
}

/** „Wczytaj ostatnią rozmowę” (wzór: menu podglądu rozmowy): poprzednia rozmowa z archiwum nad wierszami. */
function loadPreviousItem(c) {
  return { label: tr("Wczytaj ostatnią rozmowę"), icon: "history", action: () => loadPrevious(c) };
}

async function loadPrevious(c) {
  let n;
  try {
    n = await invoke("chat_load_previous", { account: c.account, jid: c.jid });
  } catch (e) {
    return notice(e);
  }
  if (!n) return notice(tr("W archiwum nie ma wcześniejszej rozmowy."));
  await load();
  const now = current();
  if (!now || key(now) !== key(c)) return; // w międzyczasie mogła być wybrana inna karta
  drawRows(now, 0);
  $("#messages").scrollTop = 0;
}

// Starsze wiadomości (ponad wzór): przewinięcie na samą górę rozmowy albo pokoju dokłada stronę nad wierszami –
// z archiwum programu, a w sieci z dodatku z historią na serwerze (API 3 `history`, od 0.9.6) najpierw z serwera,
// potem z archiwum. Stan na rozmowę (klucz karty): "loading", "end" (nie ma starszych), "full" (najwięcej wierszy
// w karcie), "error" + opis; brak – można wczytywać.
const older = new Map();
/** Rozmowy, w których serwer sieci nie ma już starszych wiadomości – dalej archiwum. */
const netDone = new Set();
const hasOlder = (c) => Boolean(c && (c.room && !c.net ? c.room.history : Hejka.hasFeature(c.room ? Hejka.roomProtocolOf(c.jid) : Hejka.protocolOf(c.jid), "history")));
function forgetOlder(c) {
  older.delete(key(c));
  netDone.delete(key(c));
  filled.delete(key(c));
}

/** Pasek nad najstarszym wierszem: wczytywanie, początek rozmowy, błąd z ponowieniem. */
function olderNode(c) {
  const st = older.get(key(c));
  if (!st) return null;
  const text = {
    loading: tr("Wczytywanie starszych wiadomości…"),
    end: hasOlder(c) ? tr("Początek rozmowy") : tr("W archiwum nie ma starszych wiadomości"),
    full: tr("Więcej wierszy ta karta nie pokaże."),
    error: tr("Nie wczytano starszych wiadomości: {error}", { error: st.text || "" }),
  }[st.state];
  const button = (label, onclick) => h("button", { type: "button", class: "button", onclick }, label);
  return h("div", { class: `older-messages ${st.state}`, role: "status" }, h("span", {}, text),
    st.state === "error" ? button(tr("Ponów"), () => loadOlder(c, true)) : null,
    st.state === "full" ? button(tr("Otwórz archiwum"), () => invoke("open_archive", { account: c.account, jid: c.jid }).catch(notice)) : null);
}
function showOlder() {
  const box = $("#messages");
  const before = box.scrollHeight;
  box.querySelector(".older-messages")?.remove();
  const c = current();
  const node = c && !firstRow(c) && olderNode(c);
  if (node) box.prepend(node);
  // Pasek nie przesuwa czytanych wierszy (przy samej górze – widać go).
  if (box.scrollTop > 0) box.scrollTop += box.scrollHeight - before;
  if (reading) reading = readingRow(); // już wyrównane – `settle` nie może zrobić tego drugi raz
}

/** `quiet` – bez rysowania wierszy (przejście do cytatu wczytuje kilka stron i rysuje raz); wynik – liczba dołożonych. */
async function loadOlder(c, again, quiet) {
  const k = key(c);
  if ((older.has(k) && !again) || older.get(k)?.state === "loading") return 0;
  if (again) netDone.delete(k);
  older.set(k, { state: "loading" });
  showOlder();
  let next = null;
  let added = 0;
  try {
    let r = null;
    if (hasOlder(c) && !netDone.has(k)) {
      r = await invoke("chat_history_older", { account: c.account, jid: c.jid });
      added += r.added;
      if (!r.more && !r.full) netDone.add(k);
    }
    if (!r || netDone.has(k)) {
      r = await invoke("chat_archive_older", { account: c.account, jid: c.jid });
      added += r.added;
    }
    if (r.full) next = { state: "full" };
    else if (!r.more) next = { state: "end" };
  } catch (e) {
    next = { state: "error", text: String(e) };
  }
  if (added && !quiet) await mergeOlder(k);
  if (next) older.set(k, next);
  else older.delete(k);
  if (quiet || key(current() || {}) !== k) return added;
  showOlder();
  // Tylko nowe wiersze nad pokazanymi – czytane zostają na swoim miejscu na ekranie.
  const now = current();
  if (added && !drawRows(now, firstRow(now) - ROWS)) renderMessages();
  return added;
}

/** Ten sam obiekt z nową treścią. Program pomija puste pola, więc brak pola w `fresh` też jest zmianą. */
function become(old, fresh) {
  for (const f of Object.keys(old)) if (!(f in fresh)) delete old[f];
  return Object.assign(old, fresh);
}

/** Dołożone strony z programu do karty `k`. Karta i jej dotychczasowe wiersze to nadal te same obiekty – używają ich
 *  narysowane wiadomości (menu, odpowiedź). */
async function mergeOlder(k) {
  const list = await invoke("chat_list").catch(() => null);
  if (!list) return;
  const card = view.chats.find((x) => key(x) === k);
  if (card && card.lines.length) firstRows.set(k, card.lines[firstRow(card)].id);
  view.chats = list.map((x) => {
    if (!card || key(x) !== k) return x;
    const known = new Map(card.lines.map((l) => [l.id, l]));
    const lines = x.lines.map((l) => (known.has(l.id) ? become(known.get(l.id), l) : l));
    return become(card, { ...x, lines });
  });
}

/** Najnowsza strona z serwera sieci – raz na otwarcie karty (i po ponownym wejściu do pokoju). Karta pokazuje już
 *  wiersze z archiwum programu; strona dokłada brakujące i zmienione. Pusta karta (pierwszy raz) – z paskiem
 *  „Wczytywanie…”. Zwykła rozmowa z wierszami jest na bieżąco – zaległe wiadomości przysyła sieć po połączeniu. */
const filled = new Set();
function fillLatest() {
  const c = current();
  if (!c) return;
  const k = key(c);
  if (c.room && !c.room.joined) { filled.delete(k); return; }
  const empty = !c.lines.some((l) => !l.system);
  if (filled.has(k) || !hasOlder(c) || older.has(k) || (!c.room && !empty)) return;
  filled.add(k);
  if (empty) {
    older.set(k, { state: "loading" });
    showOlder();
  }
  // Chwila zwłoki – szybkie przechodzenie między kartami nie pyta serwera o każdą.
  setTimeout(async () => {
    if (key(current() || {}) !== k) {
      filled.delete(k);
      if (empty) older.delete(k);
      return;
    }
    let state = null;
    let added = 0;
    try {
      const r = await invoke("chat_history_latest", { account: c.account, jid: c.jid });
      added = r.added;
      if (!r.more) netDone.add(k);
    } catch (e) {
      // Wiersze z archiwum zostają – o starszych stronach powie przewinięcie w górę.
      if (empty) state = { state: "error", text: String(e) };
    }
    if (empty) {
      if (state) older.set(k, state);
      else if (!added) older.set(k, { state: "end" });
      else older.delete(k);
    }
    await mergeLines(k);
  }, 150);
}

/** Wiersze wstawione albo zmienione w programie między pokazanymi: czytane miejsce (albo dół) zostaje. */
async function mergeLines(k) {
  await mergeOlder(k);
  if (key(current() || {}) !== k) return;
  if (stickToEnd) firstRows.delete(k);
  refreshMessages();
  showOlder();
}
{
  const box = $("#messages");
  // Najpierw wiersze karty jeszcze nienarysowane (z zapasem, zanim widać górę), potem starsze strony.
  const top = () => {
    const c = current();
    if (!c) return;
    const from = firstRow(c);
    if (from) { if (box.scrollTop < ROWS_AHEAD) drawRows(c, from - ROWS); } else if (box.scrollTop < 40) loadOlder(c);
  };
  // `scroll` (suwak, klawiatura) – tylko ruch w górę przy tym samym układzie: zmiana rozmiaru okna, przerysowanie
  // i inna karta też dają to zdarzenie, a nie są prośbą użytkownika. Kółko i przeciągnięcie palcem – także gdy
  // wiersze mieszczą się bez przewijania.
  let last = [0, 0, 0];
  box.addEventListener("scroll", () => {
    const now = [box.scrollTop, box.scrollHeight, box.clientHeight];
    if (now[0] < last[0] && now[1] === last[1] && now[2] === last[2]) top();
    last = now;
  }, { passive: true });
  box.addEventListener("wheel", (ev) => { if (ev.deltaY < 0) top(); }, { passive: true });
  let y = null;
  box.addEventListener("touchstart", (ev) => { y = ev.touches.length === 1 ? ev.touches[0].clientY : null; }, { passive: true });
  box.addEventListener("touchmove", (ev) => { if (y !== null && ev.touches[0].clientY - y > 40) { y = null; top(); } }, { passive: true });
}

// Menu pustego miejsca podglądu rozmowy (wiersze mają własne).
$("#messages").addEventListener("contextmenu", (ev) => {
  const c = current();
  if (!c || ev.target.closest("[data-line]")) return;
  ev.preventDefault();
  popup([{ label: tr("Wczytaj starsze wiadomości"), icon: "history",
    action: () => { const from = firstRow(c); if (from) drawRows(c, from - ROWS); else loadOlder(c, true); } },
    c.room ? null : loadPreviousItem(c), { label: tr("Znajdź w rozmowie…"), icon: "search", action: () => openFind() }].filter(Boolean), ev.clientX, ev.clientY);
});

// ---------------------------------------------------------------- gesty (etap 13 D, nowy interfejs telefonu)

/** Wiadomość wiersza (z `data-line`) w bieżącej rozmowie. */
function lineOf(el) {
  const c = current();
  const l = c && c.lines.find((x) => String(x.id) === el.dataset.line);
  return c && l ? { c, l } : null;
}
// Wiersz z historii – gdy ma identyfikator (jak reakcje): w kanale sieci prawie wszystko to historia.
const canReply = (c, l) => chatOpt("replies", c) && !l.system && (!l.history || !!l.has_id) && !l.retracted;

// Wiadomość w prawo – odpowiedź z cytatem (odpowiednik: „Odpowiedz” w arkuszu wiadomości).
Hejka.touch.swipe($("#messages"), {
  item: "[data-line]",
  through: true,
  enabled: (el) => { const x = lineOf(el); return Boolean(x && canReply(x.c, messageOf(x.c, x.l))); },
  right: { label: tr("Odpowiedz"), icon: "message", run: (el) => {
    const x = lineOf(el);
    const l = x && messageOf(x.c, x.l);
    if (l && canReply(x.c, l)) startCompose(x.c, l, "reply");
  } },
});

/**
 * Wielkość wiadomości (szczypanie, 80–160 %; zapis w ustawieniach – `touch.chat_font`, rdzeń przycina
 * zakres). Tylko nowy interfejs telefonu; poza nim – zawsze 100 %.
 */
const CHAT_FONT = { min: 80, max: 160 };
const clampFont = (p) => Math.round(Math.min(CHAT_FONT.max, Math.max(CHAT_FONT.min, Number(p) || 100)) / 5) * 5;
function setChatZoom(percent) {
  $("#messages").style.zoom = Hejka.touch.modern() && percent !== 100 ? String(percent / 100) : "";
}
function applyChatFont() {
  const t = view.settings && view.settings.touch;
  setChatZoom(clampFont(t && t.chat_font));
}
let pinchBase = 100;
Hejka.touch.pinch($("#messages"), {
  start: () => { pinchBase = clampFont(view.settings && view.settings.touch && view.settings.touch.chat_font); },
  change: (scale) => setChatZoom(clampFont(pinchBase * scale)),
  end: async (scale) => {
    const want = clampFont(pinchBase * scale);
    try {
      const got = await invoke("chat_font_set", { percent: want });
      if (view.settings && view.settings.touch) view.settings.touch.chat_font = got;
      setChatZoom(clampFont(got));
    } catch (e) {
      notice(e);
      applyChatFont();
    }
  },
});
listen("chat-font-changed", (p) => {
  if (view.settings && view.settings.touch) view.settings.touch.chat_font = clampFont(p);
  applyChatFont();
});
// Włączenie albo wyłączenie nowego interfejsu (klasa `touch-modern`) – od razu.
new MutationObserver(applyChatFont).observe(document.documentElement, { attributes: true, attributeFilter: ["class"] });

/** Fokus pola pisania przy otwarciu rozmowy albo zmianie zakładki. Telefon w nowym interfejsie (etap 12d M3.1):
 *  klawiatura nie wyskakuje sama – pole dostaje fokus tylko po „Napisz” (polecenie, gest w prawo, „Nowa
 *  rozmowa” – okno główne zostawia znacznik `__hejkaWriteAt`, ważny 5 s, zużywany raz) albo dotknięciu pola. */
function autoFocus() {
  // Tylko rozmowa w ramce widoku (Android); osobne okno (komputer, test telefonu na komputerze) – jak dotąd.
  if (!HejkaView.inFrame || !document.documentElement.classList.contains("touch-modern")) {
    $("#input").focus();
    return;
  }
  // Znacznik kasowany dopiero po udanym fokusie: wczytana zawczasu, jeszcze ukryta ramka (fokus ukrytego pola
  // przepada) zostawia go dla `hejkaViewShown`; przy wsuwaniu widoku – ponowienia do 1,5 s.
  const fresh = () => HejkaView.writeFresh();
  let tries = 0;
  const attempt = () => {
    if (!fresh()) return;
    const input = $("#input");
    input.focus();
    if (document.activeElement === input) {
      HejkaView.writeUsed();
    } else if (++tries < 15) setTimeout(attempt, 100);
  };
  attempt();
}

/** Odpowiedź albo poprawka: pasek nad polem wpisywania. */
function startCompose(c, line, mode) {
  view.compose = { mode, line: line.id };
  const plain = Hejka.emojiText(hiddenBody(line));
  const excerpt = plain.length > 80 ? `${plain.slice(0, 80)}…` : plain;
  $("#compose-text").textContent = mode === "edit" ? tr("Poprawiasz wiadomość") : tr("Odpowiedź na: {excerpt}", { excerpt });
  $("#compose-note").hidden = false;
  if (mode === "edit") $("#input").value = Hejka.emojiText(line.styles ? stylesToMarkup(line.body, line.styles) : line.body);
  $("#input").focus();
}

function cancelCompose() {
  if (view.compose && view.compose.mode === "edit") $("#input").value = "";
  view.compose = null;
  $("#compose-note").hidden = true;
}
$("#compose-cancel").addEventListener("click", () => { cancelCompose(); $("#input").focus(); });

/** Wiersze od nowa bez przewijania okna: przy dole zostaje przy dole, przewinięty – w miejscu. Tylko
 *  przełączenie rozmowy (`renderMessages`) ustawia widok od kreski „nowe”; przerysowanie (doręczenie,
 *  emotikony, odnośniki wtyczek, szablony) nie może wracać do kreski – w ruchliwym pokoju bez fokusu
 *  widok przestawałby iść za nowymi wiadomościami. */
function refreshMessages() {
  const box = $("#messages");
  const atEnd = stickToEnd;
  const top = box.scrollTop;
  const was = atEnd ? null : readingRow();
  const c = current();
  if (c && atEnd) firstRows.delete(key(c)); // na dole znów tylko ostatnie wiersze
  renderMessages();
  stickToEnd = atEnd;
  if (atEnd) scrollToEnd();
  else if (!keepReading(was)) box.scrollTop = top;
}

/** Wiersz może należeć do pary plik–odnośnik (`mediaPairs`) albo galerii (`imageGroups`). */
const groupable = (c, line) => Boolean(mediaOf(line) || linkOf(line) || lineImages(c, line));

/** Pobrany plik (`{media-wait:…}` → `{media:…}`), który z sąsiadami nie tworzy galerii ani pary z odnośnikiem –
 *  strona historii dokłada je po jednym, więc nie rysujemy za każdym razem całej rozmowy. */
const arrivedAlone = (c, old, line, i) => MEDIA_WAIT.test(old.body || "")
  && !groupsWith(c, c.lines[i - 1], line) && !groupsWith(c, line, c.lines[i + 1])
  && (c.room || !c.lines.slice(Math.max(0, i - 2), i + 3).some(linkOf));

/** Element wiersza `i` do podmiany albo `null`, gdy zmiana może sięgać poza ten wiersz: schowany albo pokazany
 *  razem z innym (para, galeria), zmiana na „/me” i z powrotem (inny szablon), zmiana tego, co decyduje
 *  o szablonie „-next” następnego. */
function ownRow(c, old, line, i) {
  if (line.system || old.system) return null;
  if (!arrivedAlone(c, old, line, i) && (groupable(c, old) || groupable(c, line))) return null;
  if (old.incoming !== line.incoming || old.time !== line.time || old.resource !== line.resource) return null;
  if ((meAction(old.body) === null) !== (meAction(line.body) === null)) return null;
  return $(`#messages [data-line="${line.id}"]`);
}

/** Poprzedni pokazany wiersz (bez schowanych w parze albo galerii – nie mają elementu). */
function shownBefore(c, i) {
  for (let j = i - 1; j >= firstRow(c); j -= 1) {
    const l = c.lines[j];
    if (l.system || $(`#messages [data-line="${l.id}"]`)) return l;
  }
  return null;
}

/** Zmieniony wiersz (poprawiony, wycofany, reakcje) – bez przewijania okna. Wiersz z rdzenia jest pełny: puste
 *  pola są w nim pominięte, więc zastępuje stary (złączenie zostawiałoby np. wycofaną reakcję). */
function replaceLine(c, line) {
  const i = c.lines.findIndex((l) => l.id === line.id);
  if (i < 0) return;
  const old = c.lines[i];
  c.lines[i] = line;
  if (key(c) !== view.active) return;
  // Wiersz jeszcze nienarysowany – same dane (para i galeria mogą sięgać narysowanych).
  if (i < firstRow(c) && !groupable(c, old) && !groupable(c, line)) return;
  const el = ownRow(c, old, line, i);
  if (!el) return refreshMessages();
  const box = $("#messages");
  const top = box.scrollTop;
  el.replaceWith(lineNode(c, line, shownBefore(c, i)));
  if (stickToEnd) scrollToEnd();
  else box.scrollTop = top;
}

/** Znacznik (`delivered`, `displayed`) wierszy `ids` – sama klasa, bez rysowania. Wiersz bez elementu (schowany
 *  w parze albo galerii) – znacznik zostaje w danych; działanie („/me”) znacznika nie ma, jak w `lineNode`. */
function markLines(account, jid, ids, mark) {
  const c = view.chats.find((x) => x.account === account && x.jid === jid);
  if (!c) return;
  const want = new Set(ids);
  const active = key(c) === view.active;
  let drawn = false;
  for (const l of c.lines) {
    if (!want.has(l.id)) continue;
    l[mark] = true;
    const el = active && $(`#messages [data-line="${l.id}"]`);
    if (!el || el.classList.contains("action")) continue;
    el.classList.add(mark);
    drawn = true;
  }
  if (drawn && stickToEnd) scrollToEnd(); // znacznik mógł dołożyć wiersz tekstu
}

// ------------------------------------------------------------------ pliki: odnośnik jako załącznik

/** Wiadomość będąca samym odnośnikiem http(s) (wysyłka plików XEP-0363/0066 – adres w treści). */
const LONE_URL = /^(?:https?|aesgcm):\/\/[^\s<>"]{1,2040}$/i;
/** Odnośnik do zaszyfrowanego pliku (OMEMO, XEP-0454) – z kluczem w adresie, więc w dymku sama karta pliku. */
const SECRET_URL = /^aesgcm:\/\/\S+$/i;
const IMAGE_EXT = /\.(png|jpe?g|gif|webp)$/i;
const AUDIO_EXT = /\.(m4a|mp3|ogg|oga|opus|wav|aac|webm|weba)$/i;
/** Ostatni człon ścieżki z rozszerzeniem pliku (1–8 znaków, nie sama kropka). */
const FILE_EXT = /\/[^/]*[^/.]\.([a-z0-9]{1,8})$/i;
/** Rozszerzenia stron WWW – odnośnik do strony, nie plik do pobrania. */
const PAGE_EXT = /^(html?|xhtml|php\d?|aspx?|jspx?|cgi|pl|shtml|cfm)$/i;

/** Odnośnik wygląda na plik (ścieżka kończy się nazwą z rozszerzeniem spoza stron WWW) – tylko
 * wtedy karta „Pobierz” pod wiadomością; zwykłe strony (`/`, `/watch`, `.html`) zostają odnośnikiem. */
function fileLikePath(path) {
  const m = FILE_EXT.exec(path || "");
  return !!m && !PAGE_EXT.test(m[1]);
}

function urlFileName(url) {
  try {
    const path = new URL(url).pathname;
    const last = decodeURIComponent(path.slice(path.lastIndexOf("/") + 1));
    return last || url;
  } catch {
    return url;
  }
}

// Obrazki w wiadomościach sieci z wtyczki (API 3, `images`): znacznik `{image:<SHA-1>.<rozszerzenie>}`
// w treści – nazwę nadaje rdzeń, obrazek leży w pamięci programu (komenda `chat_image`).
const imagesNet = (c) => Hejka.hasFeature(c.room ? Hejka.roomProtocolOf(c.jid) : Hejka.protocolOf(c.jid), "images");

// Odebrane pliki sieci z wtyczki (obrazek albo nagranie): znacznik `{media:<SHA-1>.<rozszerzenie>}` –
// kopia w pamięci programu (komenda `chat_media`), w oknie obrazek albo odtwarzacz.
const MEDIA_MARK = /^\{media:([0-9a-f]{40}\.(png|jpg|gif|webp|m4a|mp3|ogg|wav|aac|webm|mp4|mov|mkv))\}$/;

// Plik z odnośnika konferencji albo strony historii, którego program jeszcze nie pobrał (od 0.9.24): znacznik
// `{media-wait:<skrót adresu>.<image|audio|video>}`. Program pobiera go dopiero, gdy zastępnik widać w oknie
// (`chat_media_load`); potem podmienia znacznik w tym samym wierszu (`chat-line-changed`).
const MEDIA_WAIT = /^\{media-wait:[0-9a-f]{40}\.(image|audio|video)\}$/;

const isMediaMark = (body) => MEDIA_MARK.test(body || "") || MEDIA_WAIT.test(body || "");

/** Zastępniki, które właśnie widać: element → prośba o plik. */
const waiting = new WeakMap();
const waitSeen = new IntersectionObserver((entries) => {
  for (const e of entries) {
    if (!e.isIntersecting) continue;
    waitSeen.unobserve(e.target);
    waiting.get(e.target)?.();
  }
});

function mediaWaitNode(c, mark, kind) {
  const [label, missing] = { audio: [tr("Nagranie w drodze…"), tr("[nagranie niedostępne]")],
    video: [tr("Film w drodze…"), tr("[film niedostępny]")], image: ["", tr("[obrazek niedostępny]")] }[kind];
  const node = label ? h("div", { class: "attachment dim" }, label) : waitNode(1);
  waiting.set(node, () => invoke("chat_media_load", { account: c.account, jid: c.jid, mark })
    .catch(() => node.replaceWith(h("span", { class: "dim" }, missing))));
  waitSeen.observe(node);
  return node;
}

function mediaNode(name, ext, link) {
  const kind = mediaKind(ext);
  if (kind === "audio") return h("div", { class: "attachment attachment-voice" }, voicePlayer(name, link));
  const save = link ? () => downloadFrom(link.c, link.url) : () => saveStored(name, true);
  if (kind === "video") return HejkaMedia.stored(name, save);
  return h("div", { class: "attachment" }, chatImage(imageItem("media", name, null, save)));
}

// ------------------------------------------------------------------ obrazki: powiększenie, pobieranie, galeria
// Ponad wzór: kliknięcie obrazka w rozmowie otwiera go na całe okno (kliknięcie obrazka – rozmiar
// rzeczywisty i z powrotem, tło, ✕, Esc albo Wstecz – zamyka); ⤓ jak przy wiadomości głosowej.
// Kilka obrazków wysłanych razem (osobne wiadomości tej samej osoby, jedna po drugiej) – jeden dymek
// z pokazem slajdów (‹ ›, licznik, miniatury), ⤓ pobiera bieżący obrazek; powiększenie też przewija.

const downloadFrom = (c, url) => invoke("file_download", { account: c.account, jid: c.jid, url }).catch(notice);

/** Obrazek z pamięci programu (`{image:}` / `{media:}`) do folderu odebranych. */
function saveStored(name, media) {
  invoke("chat_file_save", { name, media })
    .then((file) => notice(tr("Zapisano {file} w folderze odebranych.", { file })))
    .catch(notice);
}

/** Przycisk ⤓ (pełny napis w podpowiedzi). */
function saveIcon(save, cls) {
  return h("button", { type: "button", class: `button ${cls}`, title: tr("Pobierz do folderu odebranych"), "aria-label": tr("Pobierz"),
    onclick: (ev) => {
      ev.stopPropagation();
      save();
    } }, "⤓");
}

// Pamięć obrazków okna: przerysowanie rozmowy i powrót do karty nie pobierają ich od nowa. Klucz to rodzaj i nazwa
// (nazwa pliku programu to skrót treści), najdawniej używane wypadają po przekroczeniu limitu.
const IMAGES_MAX = 200;
const IMAGES_BYTES = 32 * 1024 * 1024;
const images = new Map();
let imagesBytes = 0;
function forgetImage(k) {
  imagesBytes -= images.get(k)?.size || 0;
  images.delete(k);
}
/** Adres `data:` obrazka `k`: z pamięci albo z `load()`; nieudane pobranie nie zostaje w pamięci. */
function keptImage(k, load) {
  const old = images.get(k);
  if (old) {
    images.delete(k);
    images.set(k, old);
    return old.src;
  }
  const it = { size: 0, src: null };
  images.set(k, it);
  it.src = load().then((src) => {
    if (images.get(k) !== it) return src;
    it.size = src.length;
    imagesBytes += it.size;
    for (const o of images.keys()) {
      if (images.size <= IMAGES_MAX && imagesBytes <= IMAGES_BYTES) break;
      forgetImage(o);
    }
    return src;
  }, (e) => {
    if (images.get(k) === it) forgetImage(k);
    throw e;
  });
  return it.src;
}

/** Obrazek dymku albo galerii: `kind` – `media` / `image` (pamięć programu) albo `url` (odnośnik, z kontem),
 *  `save` – pobieranie; `thumb()` – mała miniatura do paska galerii (liczona w programie, zapas – pełny obrazek). */
function imageItem(kind, name, account, save, alt = tr("Obrazek")) {
  const k = `${kind}|${kind === "url" ? account : ""}|${name}`;
  const load = { media: () => invoke("chat_media", { name }), image: () => invoke("chat_image", { name }),
    url: () => invoke("image_preview", { account, url: name }) }[kind];
  const src = () => keptImage(k, load);
  return { alt, save, src, thumb: () => keptImage(`mini|${k}`, thumbOf(kind, name, account)).catch(src) };
}

/** Miniatura z programu: `kind` – `media` / `image` / `url` (z kontem). */
const thumbOf = (kind, name, account) => () => invoke("image_thumb", { kind, name, account });

/** Obrazek dostał adres: animacja ładowania (`loading` na `el`) gaśnie, gdy obrazek jest gotowy do pokazania. */
function loaded(img, src, el = img, still = () => true) {
  img.src = src;
  const done = () => { if (still()) el.classList.remove("loading"); };
  if (img.decode) img.decode().then(done, done);
  else done();
}

/** Obrazek w dymku: ⤓ na obrazku, gdy `icon` (i zawsze w powiększeniu); `missing` – napis, gdy obrazka
 *  nie ma (pusty – nic). */
function chatImage(item, { icon = true, missing = tr("[obrazek niedostępny]") } = {}) {
  const img = h("img", { class: "attachment-image chat-image", alt: item.alt, title: tr("Powiększ") });
  img.addEventListener("click", (ev) => {
    ev.stopPropagation();
    openImage([item], 0);
  });
  const frame = h("span", { class: "attachment-image-frame loading" }, img, item.save && icon ? saveIcon(item.save, "image-get") : null);
  const box = h("div", { class: "attachment-image-box" }, frame);
  item.src()
    .then((src) => loaded(img, src, frame))
    .catch(() => {
      if (missing) box.replaceWith(h("span", { class: "dim" }, missing));
      else box.remove();
    });
  return box;
}

/** Obrazek na miejscu `img` z elementu galerii; brak – napis zamiast. */
function showItem(img, item, failed, holder = img) {
  img.removeAttribute("src");
  img.alt = item.alt;
  img.classList.remove("missing");
  holder.classList.add("loading");
  const still = () => img.dataset.want === String(item.n);
  item.src()
    .then((src) => {
      if (still()) loaded(img, src, holder, still);
    })
    .catch(() => {
      if (!still()) return;
      holder.classList.remove("loading");
      img.classList.add("missing");
      if (failed) failed();
    });
  img.dataset.want = String(item.n);
}

/** Kilka obrazków w jednym dymku – pokaz slajdów. */
function galleryNode(items) {
  items.forEach((it, n) => { it.n = n; });
  let at = 0;
  const img = h("img", { class: "attachment-image gallery-main", alt: "", title: tr("Powiększ") });
  const count = h("span", { class: "gallery-count" });
  const save = saveIcon(() => items[at].save(), "image-get");
  // Miniatury małe (liczone w programie) i dopiero, gdy pasek je pokazuje – kilkadziesiąt zdjęć nie zawiesza okna.
  const loadThumb = (b) => {
    if (b.dataset.asked) return;
    b.dataset.asked = "1";
    const t = b.firstChild;
    items[Number(b.dataset.n)].thumb()
      .then((src) => loaded(t, src, b))
      .catch(() => {
        b.classList.remove("loading");
        t.classList.add("missing");
      });
  };
  const thumbs = items.map((it, n) => h("button", { type: "button", class: "gallery-thumb loading", title: tr("Obrazek {number}", { number: n + 1 }),
    "data-n": String(n), onclick: (ev) => {
      ev.stopPropagation();
      go(n);
    } }, h("img", { alt: it.alt })));
  const strip = h("div", { class: "gallery-thumbs" }, ...thumbs);
  if (typeof IntersectionObserver === "function") {
    const seen = new IntersectionObserver((entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        seen.unobserve(e.target);
        loadThumb(e.target);
      }
    }, { root: strip, rootMargin: "0px 120px" });
    thumbs.forEach((b) => seen.observe(b));
  } else thumbs.forEach(loadThumb);
  const stage = h("div", { class: "gallery-stage" });
  const go = (n) => {
    at = (n + items.length) % items.length;
    showItem(img, items[at], null, stage);
    count.textContent = `${at + 1} / ${items.length}`;
    thumbs.forEach((t, i) => t.classList.toggle("active", i === at));
    if (thumbs[at].scrollIntoView) thumbs[at].scrollIntoView({ block: "nearest", inline: "nearest" });
  };
  const arrow = (cls, label, d) => h("button", { type: "button", class: `button gallery-arrow ${cls}`, title: label, "aria-label": label,
    onclick: (ev) => {
      ev.stopPropagation();
      go(at + d);
    } }, d < 0 ? "‹" : "›");
  img.addEventListener("click", (ev) => {
    ev.stopPropagation();
    openImage(items, at, go);
  });
  swipe(img, (d) => go(at + d));
  stage.append(img, arrow("gallery-prev", tr("Poprzedni obrazek"), -1), arrow("gallery-next", tr("Następny obrazek"), 1), count, save);
  const node = h("div", { class: "attachment attachment-gallery" }, stage, strip);
  go(0);
  return node;
}

/** Przesunięcie palcem w bok po `el` (co najmniej 40 px): `fn(-1)` – poprzedni, `fn(1)` – następny. */
function swipe(el, fn) {
  let x0 = null;
  el.dataset.hkSideways = ""; // bez odpowiedzi i szuflad z tego samego ruchu (common.js)
  el.addEventListener("touchstart", (ev) => { x0 = ev.touches.length === 1 ? ev.touches[0].clientX : null; }, { passive: true });
  el.addEventListener("touchend", (ev) => {
    if (x0 === null) return;
    const dx = ev.changedTouches[0].clientX - x0;
    x0 = null;
    if (Math.abs(dx) >= 40) fn(dx < 0 ? 1 : -1);
  }, { passive: true });
}

let viewerKeys = null;
function closeImage() {
  const v = document.getElementById("image-viewer");
  if (!v) return false;
  v.remove();
  viewerKeys = null;
  return true;
}

/** Powiększenie obrazka `items[at]`; przy kilku – ‹ ›, ←/→ i przesunięcie palcem; `moved(n)` – galeria idzie za nim. */
function openImage(items, at, moved) {
  closeImage();
  items.forEach((it, n) => { it.n = n; });
  const many = items.length > 1;
  const img = h("img", { alt: "", title: tr("Rozmiar rzeczywisty") });
  let resetZoom = null;
  const go = (n) => {
    at = (n + items.length) % items.length;
    box.classList.remove("actual");
    if (resetZoom) resetZoom();
    box.setAttribute("aria-label", items[at].alt);
    showItem(img, items[at], null, box);
    box.querySelector(".image-viewer-count").textContent = `${at + 1} / ${items.length}`;
    if (moved) moved(at);
  };
  const arrow = (cls, label, d) => html`<button type="button" class=${`button image-viewer-arrow ${cls}`} title=${label}
    aria-label=${label} @click=${(ev) => { ev.stopPropagation(); go(at + d); }}>${d < 0 ? "‹" : "›"}</button>`;
  // Gesty (chat-viewer.js) obsługują wszystko poza myszą, także rysik – kliknięcie dzieli się z nimi tak samo.
  let touch = false;
  const actual = (ev) => {
    ev.stopPropagation();
    if (touch) return;
    box.classList.toggle("actual");
    img.title = box.classList.contains("actual") ? tr("Dopasuj do okna") : tr("Rozmiar rzeczywisty");
  };
  img.addEventListener("click", actual);
  const box = node(html`<div id="image-viewer" role="dialog" @click=${closeImage}>${img}${
    many ? [arrow("prev", tr("Poprzedni obrazek (←)"), -1), arrow("next", tr("Następny obrazek (→)"), 1)] : nothing}<div
    class="image-viewer-tools" @click=${(ev) => ev.stopPropagation()}><span class="image-viewer-count" ?hidden=${!many}></span>${
    items.some((it) => it.save) ? saveIcon(() => items[at].save && items[at].save(), "image-viewer-get") : nothing}<button
    type="button" class="button" title=${tr("Zamknij (Esc)")} aria-label=${tr("Zamknij")} @click=${closeImage}>✕</button></div></div>`);
  box.addEventListener("pointerdown", (ev) => { touch = ev.pointerType !== "mouse"; }, true);
  resetZoom = viewerTouch(box, img, { close: closeImage, next: many ? (d) => go(at + d) : null });
  viewerKeys = many ? (d) => go(at + d) : null;
  document.body.append(box);
  go(at);
}

// Esc zamyka powiększenie przed innymi obsługami (lista podpowiedzi, cytat, okno); ←/→ – sąsiednie obrazki.
document.addEventListener("keydown", (ev) => {
  if (!document.getElementById("image-viewer")) return;
  if (ev.key === "Escape") closeImage();
  else if ((ev.key === "ArrowLeft" || ev.key === "ArrowRight") && viewerKeys) viewerKeys(ev.key === "ArrowLeft" ? -1 : 1);
  else return;
  ev.preventDefault();
  ev.stopImmediatePropagation();
}, true);
Hejka.onBack(closeImage, () => !!document.getElementById("image-viewer"));

// Grupy obrazków: wiersz z samym obrazkiem (znacznik `{media:}` / `{image:}` albo odnośnik do obrazka), ten sam
// kierunek i nadawca, do `GROUP_WITHIN` s od poprzedniego – razem w galerii pierwszego wiersza.
const GROUP_WITHIN = 90;
const LONE_IMAGE = /^\{image:([0-9a-f]{40}\.(?:png|jpg|gif|webp))\}$/;

const imagePreviews = () => !view.settings || !view.settings.transfers || view.settings.transfers.image_previews !== false;

/** Obrazek wiersza zawierającego tylko obrazek (z `link` – odnośnik pary do pobrania) albo `null`. */
function lineImage(c, line, link) {
  if (!line || line.system || line.retracted || line.styles || line.reply) return null;
  const body = (line.body || "").trim();
  let m = MEDIA_MARK.exec(body);
  if (m) {
    if (mediaKind(m[2]) !== "image") return null;
    const name = m[1];
    return imageItem("media", name, null, link ? () => downloadFrom(link.c, link.url) : () => saveStored(name, true));
  }
  m = LONE_IMAGE.exec(body);
  if (m) return storedImage(m[1]);
  if (!LONE_URL.test(body) || !imagePreviews()) return null;
  try {
    if (!IMAGE_EXT.test(new URL(body).pathname)) return null;
  } catch {
    return null;
  }
  return imageItem("url", body, c.account, () => downloadFrom(c, body), urlFileName(body));
}

/** Obrazek z pamięci obrazków programu (znacznik `{image:}`). */
const storedImage = (name) => imageItem("image", name, null, () => saveStored(name, false));

/** Wiersz z samymi znacznikami kilku obrazków (album sieci: `send-images` albo wiadomość odebrana z kilkoma
 *  obrazkami) – lista obrazków, inaczej `null`. */
const ALBUM_LINE = /^(?:\s*\{image:[0-9a-f]{40}\.(?:png|jpg|gif|webp)\}){2,}\s*$/;
function lineAlbum(line) {
  if (!line || line.system || line.retracted || line.styles || line.reply) return null;
  const body = line.body || "";
  if (!ALBUM_LINE.test(body)) return null;
  return [...body.matchAll(/\{image:([0-9a-f]{40}\.(?:png|jpg|gif|webp))\}/g)].map((m) => storedImage(m[1]));
}

/** Obrazki wiersza z samymi obrazkami (jeden albo album) albo `null`. */
function lineImages(c, line, link) {
  const one = lineImage(c, line, link);
  return one ? [one] : lineAlbum(line);
}

/** Czy `line` może dołączyć do grupy obrazków, którą kończy `prev`. */
function groupsWith(c, prev, line) {
  return Boolean(prev && lineImages(c, prev) && lineImages(c, line) && prev.incoming === line.incoming
    && (prev.resource || "") === (line.resource || "") && Math.abs(line.time - prev.time) <= GROUP_WITHIN);
}

/** Grupy w rozmowie (bez wierszy schowanych w parach): `first` – id pierwszego → elementy galerii,
 *  `hidden` – id pozostałych. Wiersz z kilkoma obrazkami (album) jest galerią także sam. */
function imageGroups(c, pairs) {
  const first = new Map();
  const hidden = new Set();
  let run = [];
  const close = () => {
    const items = run.flatMap((l) => lineImages(c, l, pairs.links.get(l.id)));
    if (items.length > 1) {
      first.set(run[0].id, items);
      run.slice(1).forEach((l) => hidden.add(l.id));
    }
    run = [];
  };
  for (const l of c.lines) {
    if (pairs.hidden.has(l.id)) continue;
    if (!(run.length && groupsWith(c, run[run.length - 1], l))) close();
    if (lineImages(c, l)) run.push(l);
  }
  close();
  return { first, hidden };
}

/** „Pobierz” dla pliku połączonego z odnośnikiem (do folderu odebranych, jak karta odnośnika). */
function downloadButton(link) {
  return h("button", { type: "button", class: "button attachment-get", title: tr("Pobierz do folderu odebranych\n{url}", { url: link.url }),
    onclick: () => invoke("file_download", { account: link.c.account, jid: link.c.jid, url: link.url }).catch(notice) }, tr("Pobierz"));
}

// ------------------------------------------------------------------ odtwarzacz wiadomości głosowych
// Ponad wzór (AQQ nie miał wiadomości głosowych; wygląd jak w klientach z nagraniami): przycisk ▶/⏸,
// falka głośności z treści nagrania (Web Audio `decodeAudioData`), przewijanie kliknięciem albo
// przeciągnięciem po falce, czas „bieżący / całość”. Kolory – zmienne skórki (`--voice-*`).

const VOICE_BARS = 40;
const fmtClock = (s) => (Number.isFinite(s) ? `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}` : "0:00");

/** Poziomy 0…1 dla `VOICE_BARS` słupków (średnia bezwzględna w odcinku, wyrównana do najgłośniejszego). */
/** Bajty adresu `data:` (base64) – bez `fetch`, którego CSP okna (`connect-src`) dla `data:` nie dopuszcza. */
function dataUrlBytes(src) {
  const comma = src.indexOf(",");
  const bin = atob(src.slice(comma + 1));
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out.buffer;
}

async function voiceLevels(src) {
  const Ctx = window.AudioContext || window.webkitAudioContext;
  if (!Ctx || typeof src !== "string" || !src.startsWith("data:")) return null;
  const ctx = new Ctx();
  try {
    const buf = await ctx.decodeAudioData(dataUrlBytes(src));
    const data = buf.getChannelData(0);
    const step = Math.max(1, Math.floor(data.length / VOICE_BARS));
    const out = [];
    for (let b = 0; b < VOICE_BARS; b++) {
      let sum = 0;
      const end = Math.min(data.length, (b + 1) * step);
      for (let i = b * step; i < end; i++) sum += Math.abs(data[i]);
      out.push(end > b * step ? sum / (end - b * step) : 0);
    }
    const max = Math.max(...out) || 1;
    return { levels: out.map((v) => v / max), duration: buf.duration };
  } finally {
    ctx.close().catch(() => {});
  }
}

let playingVoice = null;

/** Odtwarzacz nagrania z falą: `source` – plik sieci z dodatku (nazwa w pamięci programu), odnośnik HTTP
 *  (`{ url, account }` – `audio_preview`) albo gotowy adres `data:` (świeże nagranie przed wysłaniem). */
function voicePlayer(source, link, fallback) {
  const audio = h("audio", { preload: "metadata" });
  const play = h("button", { type: "button", class: "voice-play", title: tr("Odtwórz"), disabled: true });
  // Wysokość słupka przez CSSOM – atrybut `style` blokuje CSP okna (fala była płaska).
  const bars = h("div", { class: "voice-wave" }, Array.from({ length: VOICE_BARS }, () => {
    const bar = h("span", { class: "voice-bar" });
    bar.style.setProperty("--level", "0.12");
    return bar;
  }));
  const clock = h("span", { class: "voice-time" }, "0:00");
  let duration = NaN;
  const paint = () => {
    const t = audio.currentTime || 0;
    const d = Number.isFinite(audio.duration) ? audio.duration : duration;
    const done = d ? Math.floor((t / d) * VOICE_BARS + 0.0001) : 0;
    [...bars.children].forEach((b, i) => b.classList.toggle("played", i < done));
    clock.textContent = audio.paused && !t ? fmtClock(d) : `${fmtClock(t)} / ${fmtClock(d)}`;
  };
  const state = () => {
    const on = !audio.paused;
    play.classList.toggle("playing", on);
    play.title = on ? tr("Wstrzymaj") : tr("Odtwórz");
    paint();
  };
  play.addEventListener("click", () => {
    if (audio.paused) {
      if (playingVoice && playingVoice !== audio) playingVoice.pause();
      playingVoice = audio;
      audio.play().catch(notice);
    } else audio.pause();
  });
  const seek = (ev) => {
    const d = Number.isFinite(audio.duration) ? audio.duration : duration;
    if (!d) return;
    const r = bars.getBoundingClientRect();
    audio.currentTime = Math.min(1, Math.max(0, (ev.clientX - r.left) / r.width)) * d;
    paint();
  };
  bars.addEventListener("pointerdown", (ev) => {
    bars.setPointerCapture(ev.pointerId);
    seek(ev);
  });
  bars.addEventListener("pointermove", (ev) => { if (bars.hasPointerCapture(ev.pointerId)) seek(ev); });
  for (const e of ["play", "pause"]) audio.addEventListener(e, state);
  audio.addEventListener("ended", () => { audio.currentTime = 0; state(); });
  audio.addEventListener("timeupdate", paint);
  audio.addEventListener("loadedmetadata", paint);
  const node = h("div", { class: "voice-player" }, audio, play, bars, clock, link ? downloadButton(link) : null);
  const load = typeof source === "string" && source.startsWith("data:") ? Promise.resolve(source)
    : typeof source === "string" ? invoke("chat_media", { name: source })
      : invoke("audio_preview", { account: source.account, url: source.url });
  load
    .then((src) => {
      audio.src = src;
      play.disabled = false;
      return voiceLevels(src).catch(() => null);
    })
    .then((w) => {
      if (!w) return;
      duration = w.duration;
      w.levels.forEach((v, i) => bars.children[i].style.setProperty("--level", (0.12 + 0.88 * v).toFixed(3)));
      paint();
    })
    .catch(() => { node.replaceWith(fallback ? fallback() : h("span", { class: "dim" }, tr("[nagranie niedostępne]"))); });
  return node;
}

// ------------------------------------------------------------------ plik i jego odnośnik w jednym dymku
// Sieć z wtyczki wysyła plik odnośnikiem (Dysk GG): u nadawcy wiersz „Plik: nazwa – adres” obok kopii
// nagrania, u odbiorcy adres obok pobranej kopii (`{media:…}`). Para tego samego kierunku do 2 minut
// i tego samego rodzaju (obrazek / nagranie / film) – jeden dymek: odtwarzacz albo obrazek z „Pobierz”.

const LINK_LINE = /^(?:Plik: .{1,200} – )?(https?:\/\/[^\s<>"]{1,2040})$/;
const PAIR_WITHIN = 120;
const mediaKind = (ext) => (/^(png|jpe?g|gif|webp)$/i.test(ext) ? "image" : /^(m4a|mp3|ogg|oga|opus|wav|aac|webm)$/i.test(ext) ? "audio"
  : /^(mp4|m4v|mov|mkv)$/i.test(ext) ? "video" : "");

function linkOf(line) {
  const m = !line.system && !line.retracted && LINK_LINE.exec((line.body || "").trim());
  if (!m) return null;
  const ext = (urlFileName(m[1]).match(/\.([a-z0-9]{1,5})$/i) || [])[1] || "";
  return { url: m[1], kind: mediaKind(ext) };
}

function mediaOf(line) {
  const m = !line.system && !line.retracted && MEDIA_MARK.exec(line.body || "");
  return m ? mediaKind(m[2]) : "";
}

/** Pary w rozmowie: `links` – id wiersza z plikiem → odnośnik, `hidden` – id wierszy-odnośników schowanych. */
function mediaPairs(c) {
  const links = new Map();
  const hidden = new Set();
  if (c.room) return { links, hidden };
  c.lines.forEach((l, i) => {
    const kind = mediaOf(l);
    if (!kind) return;
    for (const j of [i - 1, i + 1, i - 2, i + 2]) {
      const o = c.lines[j];
      if (!o || hidden.has(o.id) || o.incoming !== l.incoming || Math.abs(o.time - l.time) > PAIR_WITHIN) continue;
      const link = linkOf(o);
      if (link && link.kind === kind) {
        links.set(l.id, { c, url: link.url });
        hidden.add(o.id);
        return;
      }
    }
  });
  return { links, hidden };
}

// Obrazki w drodze (od 0.9.11): znacznik `{image-wait:<nazwa od wtyczki>}` – sieć dociąga obrazek po wiadomości
// (jak klient GG: najpierw wiadomość z kroplą, potem zdjęcie). W jego miejscu kropla z animacją; gdy obrazek
// przyjdzie, program podmienia znacznik w tym samym wierszu (`chat-line-changed`). Wiersz starszy niż
// `WAIT_STALE` s (program zamknięty w trakcie) – napis zamiast kropli.
const ANY_MARK = /\{image:([0-9a-f]{40}\.(?:png|jpg|gif|webp))\}|((?:\s*\{image-wait:[A-Za-z0-9._-]{1,64}\})+)/g;
const WAIT_STALE = 300;

/** Zastępnik `n` obrazków w drodze (kropla). */
function waitNode(n, line) {
  if (line && line.time && Date.now() / 1000 - line.time > WAIT_STALE) return h("span", { class: "dim" }, tr("[obrazek niedostępny]"));
  const label = n > 1 ? tr("Obrazki w drodze ({n})…", { n }) : tr("Obrazek w drodze…");
  return h("div", { class: "attachment image-wait-row", role: "img", "aria-label": label, title: label },
    ...Array.from({ length: n }, () => h("span", { class: "image-wait" }, h("span", { class: "image-wait-drop" }))));
}

/** Tekst z emotikonami i emoji sieci wtyczki (od 0.9.23); we własnym wierszu także `:nazwa:` z zestawów konta. */
function textNodes(c, text, line) {
  if (!netDomain(c)) return [withEmoticons(text, "chat")];
  const own = line && !line.incoming && !line.system;
  return HejkaEmoji.split(text, own ? (name) => HejkaEmoji.byName(c.account, name, spaceOf[c.account]) : null)
    .map((p) => (typeof p === "string" ? withEmoticons(p, "chat") : HejkaEmoji.node(c.account, p)));
}

/** Treść wiadomości z emotikonami; w rozmowach sieci z obrazkami – znaczniki zamienione na obrazki
 *  (obrazki w drodze – kropla; `line` – wiersz, do sprawdzenia, czy nie za stary). */
function bodyNodes(c, body, link, line) {
  // Naklejki stoją w osobnych wierszach treści; reszta – jak zwykle.
  const parts = HejkaStickers.split(body);
  if (parts.some((p) => typeof p !== "string")) {
    return parts.flatMap((p) => (typeof p === "string" ? bodyNodes(c, p, link, line) : [HejkaStickers.node(c.account, p)]));
  }
  // Znacznik nadaje tylko rdzeń (plik w pamięci programu) – bez czekania na listę sieci z wtyczek: wiersz
  // wyrysowany przed jej wczytaniem (start, wtyczka uruchamiana od nowa) zostawał tekstem znacznika.
  const media = body ? MEDIA_MARK.exec(body.trim()) : null;
  if (media) return [mediaNode(media[1], media[2], link)];
  const wait = body ? MEDIA_WAIT.exec(body.trim()) : null;
  if (wait) return [mediaWaitNode(c, wait[0], wait[1])];
  const marks = body && (body.includes("{image:") || body.includes("{image-wait:"));
  if (!marks || !(imagesNet(c) || LONE_IMAGE.test(body.trim()))) return textNodes(c, body || "", line);
  const out = [];
  let last = 0;
  for (const m of body.matchAll(ANY_MARK)) {
    if (m.index > last) out.push(...textNodes(c, body.slice(last, m.index), line));
    const name = m[1];
    if (name) {
      out.push(h("div", { class: "attachment" },
        chatImage(storedImage(name))));
    } else {
      out.push(waitNode((m[2].match(/\{image-wait:/g) || []).length, line));
    }
    last = m.index + m[0].length;
  }
  if (last < body.length) out.push(...textNodes(c, body.slice(last), line));
  return out;
}

/** Sieć z formatowaniem wiadomości (`formatting`, od 0.9.8): style w oknie, znaczniki w polu pisania. */
const formattingNet = (c) => !!c && Hejka.hasFeature(c.room ? Hejka.roomProtocolOf(c.jid) : Hejka.protocolOf(c.jid), "formatting");

/** Ctrl+B / Ctrl+I / Ctrl+U / Ctrl+S w polu pisania sieci z `formatting`: znaczniki wokół zaznaczenia. */
function wrapSelection(input, mark) {
  const [a, b] = [input.selectionStart, input.selectionEnd];
  const v = input.value;
  input.value = v.slice(0, a) + mark + v.slice(a, b) + mark + v.slice(b);
  input.setSelectionRange(a + mark.length, b + mark.length);
  input.dispatchEvent(new Event("input"));
}

/** Wiersz obok pliku tej samej strony rozmowy – sieć sama przysłała podgląd odnośnika, więc bez drugiego. */
function besideMedia(c, line) {
  const i = c.lines.indexOf(line);
  return i >= 0 && [c.lines[i - 1], c.lines[i + 1]].some((o) => o && mediaOf(o) && o.incoming === line.incoming
    && (o.resource || "") === (line.resource || "") && Math.abs(o.time - line.time) <= PAIR_WITHIN);
}

/** Podglądy odnośników do obrazków, nagrań, filmów i stron z GIF-em w tekście wiadomości. */
function linkPreviews(c, line) {
  if (line.system || line.retracted || !imagePreviews()) return null;
  const found = HejkaMedia.links(line.reply && line.reply.text ? withoutQuote(line.body) : line.body);
  if (!found.length || besideMedia(c, line)) return null;
  return found.map(({ kind, url }) => {
    if (kind === "audio") return voiceLink(c, url, urlFileName(url));
    if (kind === "video") return filmLink(c, url, urlFileName(url));
    const box = h("div", { class: "attachment" });
    // Bez obrazka (usunięty, strona zamiast pliku) nie zostaje pusta ramka – odnośnik i tak jest w tekście.
    const item = imageItem("url", url, c.account, () => downloadFrom(c, url), urlFileName(url));
    box.append(chatImage(item, { missing: "" }));
    item.src().catch(() => box.remove());
    return box;
  });
}

/** Film z odnośnika: kafelek z ▶; błąd – karta pliku. */
const filmLink = (c, url, name) => HejkaMedia.linked(c, url, name, () => downloadFrom(c, url), () => fileCard(c, url, name));

/** Nagranie z odnośnika – odtwarzacz z falą i „Pobierz”; gdy pobranie albo rozpoznanie zawiedzie – karta pliku
 *  (`.webm` bywa filmem – kafelek filmu). */
function voiceLink(c, url, name) {
  const wrap = h("div", { class: "attachment attachment-voice" });
  // Zapas w miejsce całego dymku odtwarzacza (bez ramki w ramce).
  wrap.append(voicePlayer({ account: c.account, url }, { c, url }, () => {
    const other = /\.webm$/i.test(new URL(url).pathname) ? filmLink(c, url, name) : fileCard(c, url, name);
    queueMicrotask(() => wrap.replaceWith(other));
    return document.createTextNode("");
  }));
  return wrap;
}

/** Karta pod wiadomością-odnośnikiem: nazwa pliku, „Pobierz” i (gdy opcja włączona) podgląd albo odtwarzacz;
 *  tekst z odnośnikami – same podglądy. */
function attachmentNode(c, line) {
  const url = (line.body || "").trim();
  if (!LONE_URL.test(url)) return linkPreviews(c, line);
  let path = "";
  try {
    path = new URL(url).pathname;
  } catch {
    return null;
  }
  const secret = SECRET_URL.test(url);
  if (!secret && (!fileLikePath(path) || HejkaMedia.target(url)?.page)) return linkPreviews(c, line);
  const name = secret ? `🔒 ${urlFileName(url.split("#")[0])}` : urlFileName(url);
  // Bez podglądów w ustawieniach – tylko karta (bez pobierania). Film i tak pobiera dopiero ▶.
  const previews = imagePreviews();
  if (previews && AUDIO_EXT.test(path)) return voiceLink(c, url, name);
  if (mediaKind((/\.(\w+)$/.exec(path) || [])[1] || "") === "video") return filmLink(c, url, name);
  return fileCard(c, url, name, previews && IMAGE_EXT.test(path));
}

/** Karta pliku z odnośnika: nazwa, „Pobierz” i (obrazek) podgląd. */
function fileCard(c, url, name, image = false) {
  const card = h("div", { class: "attachment" },
    h("span", { class: "attachment-name", title: url.split("#")[0] }, name),
    h("button", { type: "button", class: "button attachment-get", title: tr("Pobierz do folderu odebranych"),
      onclick: () => downloadFrom(c, url) }, tr("Pobierz")));
  // Podgląd obrazka – „Pobierz” już jest w karcie, więc ⤓ tylko w powiększeniu.
  if (image) card.prepend(chatImage(imageItem("url", url, c.account, () => downloadFrom(c, url), name),
    { icon: false, missing: "" }));
  return card;
}

// ------------------------------------------------------------------ pliki: wysyłanie

/** Najwięcej plików jednej partii (wzór FileTransferDropLimit miał 10; od 0.9.10 kolejka – rdzeń `MAX_BATCH`). */
const MAX_BATCH = 50;

/** Formy doręczenia włączonych wtyczek (od 0.9.10) – przy nich okno „Forma doręczenia” zawsze. */
const uploadForms = () => invoke("plugin_upload_forms").catch(() => []);

/** Po przygotowaniu plików: są obrazki albo formy wtyczek – okno „Forma doręczenia”; same pliki –
 * wysyłka od razu. */
async function deliver(c, staged, forms) {
  if (!staged.length) return;
  if (staged.some((f) => f.image) || (forms || await uploadForms()).length) {
    return invoke("open_delivery", { account: c.account, jid: c.jid, ids: staged.map((f) => f.id) }).catch(notice);
  }
  for (const f of staged) {
    try {
      await invoke("file_send", { account: c.account, jid: c.jid, id: f.id, delivery: "file" });
    } catch (e) {
      notice(e);
      invoke("file_unstage", { ids: staged.map((x) => x.id) }).catch(() => {});
      return;
    }
  }
}

/** Ile plików z okna przygotowujemy naraz (jak `STAGE_PARALLEL` w programie). */
const STAGE_PARALLEL = 4;

/** Pliki z wyboru albo schowka (bajty z okna – działa też na Androidzie). */
async function sendFiles(list) {
  const c = current();
  if (!c || !list.length) return;
  const [info, forms] = await Promise.all([
    invoke("file_upload_info", { account: c.account }).catch(() => null), uploadForms()]);
  // Forma doręczenia wtyczki działa dla każdego konta – także bez serwera plików (limit programu 100 MiB).
  const viaPlugin = forms.length > 0;
  if (!viaPlugin && (!info || !info.available)) {
    return notice(Hejka.protocolOf(c.jid) || Hejka.roomProtocolOf(c.jid)
      ? tr("Ta sieć nie obsługuje wysyłania plików ani obrazków.")
      : tr("Serwer tego konta nie udostępnia wysyłania plików (HTTP File Upload)."));
  }
  let files = [...list];
  if (files.length > MAX_BATCH) {
    notice(tr("Najwięcej {max} plików naraz. Reszta plików została odrzucona.", { max: MAX_BATCH }));
    files = files.slice(0, MAX_BATCH);
  }
  // Konto XMPP: plik ponad limit serwera idzie bezpośrednio do rozmówcy (Jingle).
  const limit = viaPlugin ? 100 * 1024 * 1024
    : info.direct ? Math.max(info.max_size || 0, info.direct_max) : info.max_size;
  files = files.filter((f) => {
    if (!limit || f.size <= limit) return true;
    notice(tr("{name}: plik jest za duży – limit to {limit} KB", { name: f.name, limit: Math.floor(limit / 1024) }));
    return false;
  });
  const stage = async (f) => {
    try {
      const name = f.name || (f.type === "image/png" ? "obrazek.png" : "plik");
      return await invoke("file_stage", await Hejka.fileBody(f), { headers: { "x-name": encodeURIComponent(name) } });
    } catch (e) {
      notice(`${f.name}: ${e}`);
      return null;
    }
  };
  // Po kilka plików naraz (program przygotowuje je w osobnych wątkach), kolejność zostaje.
  const staged = [];
  for (let i = 0; i < files.length; i += STAGE_PARALLEL) {
    const part = await Promise.all(files.slice(i, i + STAGE_PARALLEL).map(stage));
    staged.push(...part.filter(Boolean));
  }
  deliver(c, staged, forms);
}

// ------------------------------------------------------------------ wiadomość głosowa

/** Najdłuższe nagranie (jak klient GG – 10 min). */
const MAX_VOICE_MS = 600000;
/** Formaty nagrania od najlepszego: AAC w MP4 (.m4a), potem Opus; nazwy – jak w `voice.formats` sieci. */
const VOICE_TYPES = [
  ["audio/mp4;codecs=mp4a.40.2", "m4a", ["mp4-flat", "mp4"]],
  ["audio/mp4", "m4a", ["mp4-flat", "mp4"]],
  ["audio/ogg;codecs=opus", "ogg", ["ogg-opus"]],
  ["audio/webm;codecs=opus", "webm", ["webm-opus"]],
];

/** Format nagrania, który umie system i przyjmuje sieć (`limits` – jej `voice`; brak – dowolny). */
function voiceType(limits) {
  const can = VOICE_TYPES.filter(([t]) => MediaRecorder.isTypeSupported(t));
  if (!limits) return can[0];
  return limits.formats.map((f) => can.find((t) => t[2].includes(f))).find(Boolean);
}
let voice = null;

/** Przycisk mikrofonu – tylko gdy widok umie nagrywać. */
$('[data-tool="voice"]').hidden = !(window.MediaRecorder && navigator.mediaDevices && navigator.mediaDevices.getUserMedia);

/** Nagranie zatrzymane, czeka na odsłuch: rozmowa, dane, rozszerzenie i adres `blob:` odtwarzacza. */
let voiceDraft = null;

const modernUi = () => document.documentElement.classList.contains("touch-modern");

function voiceUi(on) {
  // Nowy interfejs telefonu (etap 12d M3.7): nagrywanie jako wyraźny pasek nad polem pisania (pole zostaje).
  const bar = modernUi() && on;
  $("#voice-rec").hidden = !bar;
  $("#voice-preview").classList.toggle("recording", bar);
  if (bar) $("#voice-preview").hidden = false;
  else if (!voiceDraft) $("#voice-preview").hidden = true;
  $('[data-tool="voice"]').classList.toggle("recording", on);
  $('[data-tool="voice"]').title = on ? tr("Zatrzymaj nagrywanie (potem odsłuch, wyślij albo usuń)") : tr("Nagraj wiadomość głosową (kliknij ponownie – zatrzymaj i odsłuchaj)");
  $('[data-tool="voice"]').disabled = !!voiceDraft;
  $("#voice-cancel").hidden = !on;
  $("#voice-time").hidden = !on;
}

/** Mikrofon się włącza (zgoda, urządzenie – na telefonie potrafi to trwać kilka sekund): drugie dotknięcie nie
 *  zaczyna drugiego nagrania. */
let voiceStarting = false;

/** Start nagrania do bieżącej rozmowy albo jego zatrzymanie (do odsłuchu). */
async function toggleVoice(c) {
  if (voice) return stopVoice(true);
  if (voiceDraft || voiceStarting) return;
  voiceStarting = true;
  try {
    await startVoice(c);
  } finally {
    voiceStarting = false;
  }
}

async function startVoice(c) {
  const info = await invoke("file_upload_info", { account: c.account }).catch(() => null);
  if (!info || !info.file) return notice(tr("Ta rozmowa nie przyjmuje plików – nie można wysłać nagrania."));
  const pick = voiceType(info.voice);
  if (!pick) {
    return notice(info.voice && voiceType(null) ? tr("Ta sieć nie przyjmuje nagrań w formacie tego systemu.")
      : tr("Ten system nie umie nagrywać dźwięku w oknie rozmowy."));
  }
  const maxMs = Math.min(MAX_VOICE_MS, info.voice?.max_seconds ? info.voice.max_seconds * 1000 : MAX_VOICE_MS);
  const maxBytes = info.voice?.max_bytes || Infinity;
  let stream;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  } catch (e) {
    return notice(tr("Brak dostępu do mikrofonu: {error}", { error: e.message || e }));
  }
  const rec = new MediaRecorder(stream, { mimeType: pick[0], audioBitsPerSecond: 64000 });
  const v = { c: { account: c.account, jid: c.jid }, rec, stream, ext: pick[1], type: pick[0], chunks: [], size: 0, keep: false, start: Date.now() };
  rec.ondataavailable = (ev) => {
    if (!ev.data || !ev.data.size) return;
    v.chunks.push(ev.data);
    v.size += ev.data.size;
    // Zapas na dwie następne sekundy nagrania – plik ma się zmieścić w limicie sieci.
    if (voice === v && v.size + 32768 >= maxBytes) stopVoice(true);
  };
  rec.onstop = () => finishVoice(v);
  v.timer = setInterval(() => {
    const s = Math.floor((Date.now() - v.start) / 1000);
    $("#voice-time").textContent = `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
    $("#voice-rec-time").textContent = $("#voice-time").textContent;
    if (Date.now() - v.start >= maxMs) stopVoice(true);
  }, 250);
  voice = v;
  $("#voice-time").textContent = "0:00";
  $("#voice-rec-time").textContent = "0:00";
  voiceUi(true);
  rec.start(1000);
}

/** Zatrzymanie nagrywania: `keep` – nagranie do odsłuchu, inaczej przepada; `send` – od razu wysłane. */
function stopVoice(keep, send = false) {
  if (!voice) return;
  voice.keep = keep;
  voice.send = keep && send;
  if (voice.rec.state !== "inactive") voice.rec.stop();
}

/** Koniec nagrania: zwolnienie mikrofonu, zachowane – pasek odsłuchu z „Wyślij” i „Usuń”. */
function finishVoice(v) {
  clearInterval(v.timer);
  v.stream.getTracks().forEach((t) => t.stop());
  if (voice === v) voice = null;
  if (v.keep && v.chunks.length) {
    const blob = new Blob(v.chunks, { type: v.type.split(";")[0] });
    voiceDraft = { c: v.c, blob, ext: v.ext };
    $("#voice-preview").hidden = false;
    // Odsłuch tym samym odtwarzaczem co w rozmowie (fala, przewijanie) – z adresu `data:`: CSP okna nie
    // dopuszcza `blob:` w odtwarzaczu (dawniej podgląd stał na „0:00 / 0:00”).
    if (!v.send) {
      const d = voiceDraft;
      const reader = new FileReader();
      reader.onload = () => {
        if (voiceDraft === d) draw(voicePlayer(String(reader.result)), $("#voice-draft"));
      };
      reader.readAsDataURL(blob);
    }
  }
  voiceUi(false);
  if (v.send && voiceDraft) sendVoiceDraft();
}

/** Zamknięcie paska odsłuchu (po wysłaniu albo usunięciu). */
function closeVoiceDraft() {
  const d = voiceDraft;
  voiceDraft = null;
  $("#voice-draft audio")?.pause();
  draw(nothing, $("#voice-draft"));
  $("#voice-preview").hidden = true;
  voiceUi(false);
  return d;
}

/** Wysyłka odsłuchanego nagrania jako plik `<czas>.<rozszerzenie>` z oznaczeniem nagrania. */
async function sendVoiceDraft() {
  const d = closeVoiceDraft();
  if (!d) return;
  try {
    const name = `${Date.now()}.${d.ext}`;
    const staged = await invoke("file_stage", await Hejka.fileBody(d.blob), { headers: { "x-name": encodeURIComponent(name) } });
    await invoke("file_send", { account: d.c.account, jid: d.c.jid, id: staged.id, delivery: "file", voice: true });
  } catch (e) {
    notice(e);
  }
}

// ------------------------------------------------------------------ zdjęcie z kamery

/** Zdjęcie prosto z kamery (camera.js): „Wyślij” pod zdjęciem jest już potwierdzeniem, więc bez okna „Forma
 *  doręczenia” – obrazkiem, a w sieci bez obrazków plikiem. */
async function sendPhoto(c) {
  const to = { account: c.account, jid: c.jid };
  const info = await invoke("file_upload_info", { account: to.account }).catch(() => null);
  if (!info || !info.available) return notice(tr("Ta rozmowa nie przyjmuje obrazków ani plików – nie można wysłać zdjęcia."));
  const photo = await HejkaCamera.open();
  if (!photo) return;
  try {
    const staged = await invoke("file_stage", await Hejka.fileBody(photo), { headers: { "x-name": encodeURIComponent(photo.name) } });
    const image = info.image && (!info.image_input || photo.size <= info.image_input);
    await invoke("file_send", { ...to, id: staged.id, delivery: image ? "image" : "file" });
  } catch (e) {
    notice(e);
  }
}

$("#file-pick").addEventListener("change", () => {
  const list = $("#file-pick").files;
  sendFiles(list ? [...list] : []);
  $("#file-pick").value = "";
});

// Wklejony obrazek (np. zrzut ekranu ze schowka) – zamiast przechwytywania ekranu (docs/PLAN.md, etap 6).
$("#input").addEventListener("paste", (ev) => {
  const files = [...(ev.clipboardData ? ev.clipboardData.files : [])];
  if (!files.length) return;
  ev.preventDefault();
  sendFiles(files);
});

// Pliki upuszczone na okno – przygotowane przez program (ścieżki od systemu).
listen("files-dropped", (staged) => {
  const c = current();
  if (!c) {
    invoke("file_unstage", { ids: staged.map((f) => f.id) }).catch(() => {});
    return notice(tr("Otwórz rozmowę, aby wysłać pliki."));
  }
  deliver(c, staged);
});

// ------------------------------------------------------------------ pokój: temat, uczestnicy, menu

const ROLE_ORDER = { moderator: 0, participant: 1, visitor: 2, none: 3 };
const ROLE_NAMES = { moderator: tr("Moderator"), participant: tr("Uczestnik"), visitor: tr("Gość"), none: "" };
const AFF_NAMES = { owner: tr("Właściciel"), admin: tr("Administrator"), member: tr("Członek"), outcast: tr("Zbanowany"), none: "" };

/** Nazwa uczestnika pokoju: w konferencji sieci z wtyczki – z listy kontaktów (`names` od rdzenia), inaczej pseudonim. */
function roomName(c, nick) {
  return (c.names && nick && c.names[nick]) || nick;
}

/** Adres uczestnika do ikony stanu: konferencja sieci z wtyczki – `login@sieć` (ikony sieci), pokój Jabbera – bez. */
function occupantJid(c, nick) {
  return c.net && nick ? `${nick}@${c.net}` : "";
}

function myOccupant(c) {
  return c.room && c.room.occupants[c.room.nick];
}

// Plakietka „Dodaj kontakt” przy rozmówcy spoza listy (zamknięta – do końca działania okna).
const strangerHidden = new Set();

/** Rozmówca spoza listy: plakietka z „Dodaj kontakt”; sieć z funkcją `invite` (GG) – „Dodaj i zaproś”
 * (sieć dodaje go do listy i wysyła zaproszenie), inne – okno „Dodaj kontakt” z wpisanym adresem. */
/** Konferencja, w której można rozmawiać w grupie. */
const groupCalls = (c) => !!c && !!c.room && !!c.room.joined && !!c.net && (Hejka.roomProtocolOf(c.jid) || {}).group_calls > 0;

const startGroupCall = (c, video) => invoke("group_call_start", { account: c.account, jid: c.jid, video }).catch(notice);

/** Pasek „Trwa rozmowa grupowa” z „Dołącz” nad rozmową konferencji. */
function renderGroupCall(c) {
  const bar = $("#group-call-bar");
  if (!c) { bar.hidden = true; return; }
  const k = key(c);
  invoke("group_call_state", { account: c.account, jid: c.jid }).then((g) => {
    const now = current();
    if (!now || key(now) !== k) return;
    bar.hidden = !g;
    if (!g) return;
    const who = g.people.join(", ");
    draw(Lit.keyed(k, html`<span class="text">${g.video ? tr("Trwa grupowa rozmowa wideo") : tr("Trwa grupowa rozmowa głosowa")}${
      who ? `: ${who}` : ""}</span>${g.joined ? html`<span>${tr("Jesteś w rozmowie")}</span>` : html`<button type="button" class="button add"
      @click=${() => startGroupCall(c, g.video)}>${tr("Dołącz")}</button>`}`), bar);
  }).catch(() => { bar.hidden = true; });
}
listen("group-call-changed", ({ account, jid }) => {
  const c = current();
  if (c && c.account === account && c.jid === jid) renderGroupCall(groupCalls(c) ? c : null);
});

function renderStranger() {
  const c = current();
  const bar = $("#stranger-bar");
  if (!c || !c.stranger || strangerHidden.has(key(c))) {
    bar.hidden = true;
    return;
  }
  const net = Hejka.protocolOf(c.jid);
  const invite = Hejka.hasFeature(net, "invite");
  const label = invite ? tr("Dodaj i zaproś") : tr("Dodaj kontakt");
  bar.hidden = false;
  const add = async (ev) => {
    const b = ev.currentTarget;
    b.disabled = true;
    try {
      const sent = await invoke("chat_add_contact", { account: c.account, jid: c.jid, name: c.name });
      if (sent) notice(tr("Wysłano zaproszenie do {name}.", { name: c.name }));
    } catch (e) {
      notice(e);
      b.disabled = false;
    }
  };
  // Klucz rozmowy: przycisk wyłączony po wysłaniu nie przechodzi na innego rozmówcę.
  draw(Lit.keyed(key(c), html`<span class="text">${invite ? tr("Tego kontaktu nie ma na twojej liście {name}.", { name: net.name })
    : tr("Tego kontaktu nie ma na twojej liście.")}</span><button type="button" class="button add" @click=${add}>${label}</button><button
    type="button" class="close" title=${tr("Ukryj")} aria-label=${tr("Ukryj")}
    @click=${() => { strangerHidden.add(key(c)); renderStranger(); }}>×</button>`), bar);
}

function renderRoom() {
  fillLatest();
  const c = current();
  const room = c && c.room;
  $("#room-head").hidden = !room;
  $("#occupants").hidden = !room;
  setTool("room", !room);
  setTool("occupants", !room);
  // Nagłówek rozmowy: zaproszenie w pokoju (nie po wyjściu), wizytówka rozmówcy (nie pokój, nie sieć bez
  // wizytówek – konferencja), „Historia” także w pokoju.
  setTool("invite", !room || !room.joined);
  setTool("vcard", !c || !!room);
  if (!room) showOccupants(false);
  // Prośba o uwagę (XEP-0224) – tylko rozmowa z kontaktem; wyłączona w ustawieniach – nieaktywna.
  const att = document.querySelector("[data-tool=attention]");
  att.hidden = !c || !!room || c.jid.includes("/");
  att.disabled = !!view.settings && view.settings.chat.allow_attention === false;
  // Rozmowa głosowa i wideo (Jingle RTP) – kontakt Jabber albo sieci wtyczki z funkcją `calls`
  // (WebRTC ma okno rozmowy, nie to okno).
  const net = c && Hejka.protocolOf(c.jid);
  const calls = !!c && !room && !c.net && (!net || Hejka.hasFeature(net, "calls"));
  // Konferencja sieci z rozmowami grupowymi (`group_calls`) – te same przyciski zaczynają rozmowę grupową.
  const group = groupCalls(c);
  for (const t of ["call", "call-video"]) setTool(t, !calls && !group);
  for (const b of document.querySelectorAll("[data-tool=call], [data-tool=call-video]")) {
    const video = b.dataset.tool === "call-video";
    b.title = group ? (video ? tr("Grupowa rozmowa wideo w tym pokoju") : tr("Grupowa rozmowa głosowa w tym pokoju"))
      : video ? tr("Rozmowa wideo z kontaktem") : tr("Rozmowa głosowa z kontaktem");
  }
  renderGroupCall(group ? c : null);
  renderOmemo(c);
  pluginToolsFor(c);
  // Konferencja tylko do odczytu (sieć wtyczki, od 0.9.8): pole pisania wyłączone z powodem w podpowiedzi.
  const input = $("#input");
  // Tak samo rozmówca, któremu sieć nie pozwala odpisać (`no_reply`, od 0.9.21).
  const why = c && c.no_reply ? tr("Na te wiadomości nie można odpowiedzieć")
    : room && room.joined && typeof room.readonly === "string"
      ? room.readonly || tr("W tej konferencji nie możesz pisać") : "";
  const ro = !!why;
  if (ro || input.dataset.readonly) {
    input.disabled = ro;
    if (ro && !input.dataset.readonly) input.dataset.placeholder = input.placeholder;
    input.placeholder = ro ? why : input.dataset.placeholder || "";
    if (ro) input.dataset.readonly = "1";
    else delete input.dataset.readonly;
  }
  if (!room) return;
  $("#room-head").textContent = room.joined
    ? room.subject ? tr("Temat: {subject}", { subject: room.subject }) : tr("Brak tematu")
    : tr("Nie jesteś w tym pokoju");
  // Konferencja sieci z wtyczki nie ma tematu – pasek tylko po wyjściu z niej. Nowy widok: pokój bez tematu –
  // bez paska (nagłówek mówi, że jesteśmy w pokoju).
  if ((c.net || convOn()) && room.joined && !room.subject) $("#room-head").hidden = true;
  const list = Object.values(room.occupants).sort((a, b) =>
    (ROLE_ORDER[a.role] ?? 3) - (ROLE_ORDER[b.role] ?? 3) || a.nick.localeCompare(b.nick, I18n.language));
  $("#occupants-head").textContent = tr("Uczestnicy ({count})", { count: list.length });
  // Uczestnicy ze szablonu skórki `occupant`; klasy roli i „me” dokłada program.
  const rows = list.map((o) => {
    const el = fragment("occupant", {
      values: { nick: roomName(c, o.nick), jid: o.jid || "", role: o.role, "role-name": ROLE_NAMES[o.role] || "",
        "affiliation-name": AFF_NAMES[o.affiliation] || "", state: o.availability, "status-text": o.status || "" },
      slots: { "state-icon": Hejka.stateDot(o.availability, occupantJid(c, o.nick)) },
      cls: [o.role, o.nick === room.nick ? "me" : ""].join(" "),
      on: {
        open: () => privateChat(c, o),
        contextmenu: (ev) => { ev.preventDefault(); occupantMenu(c, o, ev.clientX, ev.clientY); },
      },
      actions: {
        open: () => privateChat(c, o),
        menu: (ev) => occupantMenu(c, o, ev.clientX, ev.clientY),
      },
    });
    Hejka.moreButton(el, el, tr("Polecenia uczestnika"));
    if (!el.title) el.title = [roomName(c, o.nick), c.net ? `${o.nick}@${c.net}` : null, o.jid, AFF_NAMES[o.affiliation], ROLE_NAMES[o.role], o.status].filter(Boolean).join("\n");
    if (convOn()) markOccupant(el, c, o);
    return { el, o };
  });
  draw(convOn() ? occupantGroups(c, rows) : rows.map((r) => r.el), $("#occupant-list"));
}

// Telefon: dotknięcie wiadomości otwiera jej menu (jak przytrzymanie – odpowiednik bez gestu; „⋮” przy każdej
// wiadomości zaśmiecał rozmowę). Odnośniki, przyciski, obrazki, odtwarzacz, reakcje, cytat i zaznaczony tekst –
// bez zmian.
$("#messages").addEventListener("click", (ev) => {
  if (!document.documentElement.classList.contains("mobile") || !(ev.target instanceof Element)) return;
  const row = ev.target.closest("[data-line]");
  if (!row || ev.target.closest("a, button, img, video, audio, input, textarea, .msg-reactions, .msg-quote")) return;
  const sel = window.getSelection();
  if (sel && !sel.isCollapsed && String(sel).trim()) return;
  ev.stopPropagation(); // kliknięcie na dokumencie zamknęłoby otwierane menu
  const e = new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: ev.clientX, clientY: ev.clientY, button: 2 });
  e.hejkaHold = true;
  row.dispatchEvent(e);
});

// Telefon: lista uczestników nie mieści się obok rozmowy – osobny panel z przycisku „Uczestnicy” (pasek
// narzędzi), zamykany „×”, dotknięciem rozmowy albo Wstecz. Na komputerze panel stoi obok jak dotąd.
/** Panel uczestników otwarty albo właśnie się otwiera (stan docelowy). */
const occupantsOpen = () => (occDrawer && isMobile() ? occDrawer.isOpen() : document.body.classList.contains("occupants-open"));

function showOccupants(on) {
  // Telefon: panel wysuwa się (i chowa) sprężyną, także za palcem (`occDrawer`, niżej).
  if (occDrawer && isMobile()) {
    if (on) occDrawer.open();
    else occDrawer.close();
    return;
  }
  document.body.classList.toggle("occupants-open", on);
}
$("#occupants-close").addEventListener("click", () => showOccupants(false));
$("#messages").addEventListener("click", () => showOccupants(false));
Hejka.onBack(() => {
  if (!occupantsOpen()) return false;
  showOccupants(false);
  return true;
}, occupantsOpen);

function privateChat(c, o) {
  if (o.nick === c.room.nick) return;
  // Konferencja sieci z wtyczki: uczestnik to kontakt sieci – zwykła rozmowa z nim (sieć nie ma wiadomości prywatnych w pokoju).
  invoke("chat_open", { account: c.account, jid: c.net ? occupantJid(c, o.nick) : `${c.jid}/${o.nick}` }).catch(notice);
}

function occupantMenu(c, o, x, y) {
  const me = myOccupant(c);
  const admin = me && (me.affiliation === "owner" || me.affiliation === "admin");
  const setAff = (affiliation) => invoke("room_affiliation_set",
    { account: c.account, room: c.jid, jid: o.jid, affiliation }).catch(notice);
  const p = c.net && Hejka.roomProtocolOf(c.jid);
  popup([
    { label: p ? tr("Napisz wiadomość") : tr("Wiadomość prywatna"), icon: "message", bold: true, disabled: o.nick === c.room.nick,
      action: () => privateChat(c, o) },
    { label: p ? tr("Kopiuj {login}", { login: `${p.login.label.charAt(0).toLowerCase()}${p.login.label.slice(1)}` }) : tr("Kopiuj pseudonim"), icon: "copy",
      action: () => navigator.clipboard.writeText(o.nick).catch(() => {}) },
    o.jid ? { label: tr("Kopiuj identyfikator"), action: () => navigator.clipboard.writeText(o.jid).catch(() => {}) } : undefined,
    // Wizytówka uczestnika konferencji sieci wtyczki (od 0.9.14) – z konferencją, np. role na serwerze.
    p && o.jid ? { label: tr("Wizytówka"), icon: "vcard", action: () =>
      invoke("open_vcard", { account: c.account, jid: o.jid.split("/")[0], room: c.jid }).catch(notice) } : undefined,
    // Role konferencji sieci z wtyczki (od 0.9.34) zmieniają polecenia tej wtyczki, nie program.
    !p && admin && o.jid ? null : undefined,
    !p && admin && o.jid ? { label: tr("Przynależność"), sub: [
      { label: tr("Członek"), checked: o.affiliation === "member", action: () => setAff("member") },
      { label: tr("Administrator"), checked: o.affiliation === "admin", action: () => setAff("admin") },
      { label: tr("Brak"), checked: o.affiliation === "none", action: () => setAff("none") },
      null,
      { label: tr("Zbanuj"), action: async () => {
        if (await confirm(tr("Zbanuj"), tr("Czy na pewno zbanować {nick} w tym pokoju?", { nick: o.nick }))) setAff("outcast");
      } },
    ] } : undefined,
    ...pluginParticipantItems(c, o),
  ].filter((x) => x !== undefined), x, y);
}

/** API 3 (od 0.9.8): polecenia wtyczki sieci w menu uczestnika konferencji (miejsce „participant”). */
function pluginParticipantItems(c, o) {
  const list = pluginCommands.filter((x) => x.place === "participant" && forChat(x, c));
  return list.length && o.jid ? [null, ...pluginMenuItems(list, { participant: o.nick })] : [];
}

/** Zaproszenie do pokoju (Jabber – adres i wiadomość) albo konferencji sieci z wtyczki (login kontaktu). */
async function inviteToRoom(c) {
  const p = c.net && Hejka.roomProtocolOf(c.jid);
  if (Hejka.m.active()) return inviteToRoomPicker(c, p);
  if (p) {
    const v = await ask({ title: tr("Konferencja {name}", { name: p.name }), fields: [
      { name: "id", label: `${p.login.label}:`, max: p.login.max || 64 }] });
    if (v && v.id.trim()) {
      invoke("room_invite", { account: c.account, room: c.jid, jid: `${v.id.trim()}@${c.net}`, reason: "" }).catch(notice);
    }
    return;
  }
  const v = await ask({ title: tr("Zaproś do pokoju"), fields: [
    { name: "jid", label: tr("Identyfikator kontaktu:"), placeholder: tr("nazwa@serwer") },
    { name: "reason", label: tr("Wiadomość:"), value: "" }] });
  if (v) invoke("room_invite", { account: c.account, room: c.jid, jid: v.jid, reason: v.reason }).catch(notice);
}

/** Nowy interfejs telefonu (etap 12d R1): zaproszenie przez wybór kontaktu (K6) – kontakty konta (sieci pokoju),
 *  ostatnie rozmowy i wpisany adres (konferencja sieci z wtyczki – login sieci); potem wiadomość w arkuszu. */
async function inviteToRoomPicker(c, p) {
  const own = view.ownJids[c.account] || "";
  const picked = await Hejka.m.pickContact({ title: p ? tr("Konferencja {name}", { name: p.name }) : tr("Zaproś do pokoju"),
    accounts: [{ id: c.account, jid: own }],
    only: (x) => (p ? Hejka.netOf(x.jid) === c.net : !Hejka.netOf(x.jid)) });
  if (!picked) return;
  let reason = "";
  if (!p) {
    const v = await ask({ title: tr("Zaproś do pokoju"), text: tr("Zaproszenie dla {name}.", { name: picked.name }), ok: tr("Zaproś"),
      fields: [{ name: "reason", label: tr("Wiadomość (opcjonalnie)"), value: "" }] });
    if (!v) return;
    reason = v.reason;
  }
  invoke("room_invite", { account: c.account, room: c.jid, jid: picked.jid, reason })
    .then(() => Hejka.m.snackbar(tr("Wysłano zaproszenie: {name}", { name: picked.name }))).catch(notice);
}

/** Rozmowa dla „Przypnij” (pinned.js). */
const pinOf = (c) => ({ account: c.account, jid: c.jid, room: !!c.room, name: c.name });

async function roomMenu(x, y) {
  const c = current();
  if (!c || !c.room) return;
  const me = myOccupant(c);
  const owner = me && me.affiliation === "owner";
  const joined = c.room.joined;
  const p = c.net && Hejka.roomProtocolOf(c.jid);
  // Konferencja sieci z wtyczki (wzór: konferencja GG): bez konfiguracji i ulubionych, temat – z funkcją `subject`; zaproszenie –
  // login kontaktu sieci; po wyjściu wraca się tylko z nowego zaproszenia.
  if (p) {
    return popup([
      // Temat – tylko sieć z funkcją `subject` (od 0.9.6); nową wartość potwierdza sieć.
      Hejka.hasFeature(p, "subject") ? { label: tr("Zmień temat…"), icon: "edit", disabled: !joined, action: () => askSubject(c) } : undefined,
      { label: tr("Zaproś do konferencji…"), disabled: !joined, action: () => inviteToRoom(c) },
      // Bez drzewa kanałów (np. konferencja GG) wraca się tylko z nowego zaproszenia – nie ma czego przypinać.
      Hejka.hasFeature(p, "channels") || HejkaFlags.shares(c, "pin") ? HejkaPinned.item(pinOf(c)) : undefined,
      ...HejkaFlags.items(c),
      joined ? locationItem(c) : undefined,
      null,
      joined ? { label: tr("Opuść konferencję"), icon: "quit", action: () => closeTab(c) } : undefined,
    ].filter((x) => x !== undefined), x, y);
  }
  popup([
    { label: tr("Zmień temat…"), icon: "edit", disabled: !joined, action: () => askSubject(c) },
    { label: tr("Zaproś do pokoju…"), disabled: !joined, action: () => inviteToRoom(c) },
    { label: tr("Konfiguracja pokoju…"), icon: "settings", disabled: !joined || !owner,
      action: () => invoke("open_room_config", { account: c.account, room: c.jid }).catch(notice) },
    { label: tr("Dodaj do ulubionych…"), icon: "favorite", action: () => invoke("open_service", { window: "favorites", target: { account: c.account, jid: c.jid } }).catch(notice) },
    HejkaPinned.item(pinOf(c)),
    omemoFor(c) ? { label: tr("Klucze OMEMO…"), icon: "notice-secure",
      action: () => invoke("open_omemo", { account: c.account, jid: c.jid }).catch(notice) } : undefined,
    joined ? locationItem(c) : undefined,
    null,
    joined ? { label: tr("Opuść pokój"), icon: "quit", action: () => closeTab(c) }
      : { label: tr("Dołącz ponownie"), action: () => invoke("room_rejoin", { account: c.account, room: c.jid }).catch(notice) },
  ].filter((i) => i !== undefined), x, y);
}

async function askSubject(c) {
  const v = await ask({ title: tr("Temat pokoju"), fields: [{ name: "subject", label: tr("Temat:"), value: c.room.subject, max: 1024 }] });
  if (v) invoke("room_subject", { account: c.account, room: c.jid, subject: v.subject }).catch(notice);
}

/** Kreska „Nowe wiadomości” przed pierwszą nieprzeczytaną (etap 11). */
const newMessagesNode = () => node(html`<div class="new-messages" role="separator"><span>${tr("Nowe wiadomości")}</span></div>`);

// Rozmowa rysuje najpierw ostatnie ROWS wierszy karty, starsze – porcjami przy przewijaniu w górę: zmiana karty
// z 500 wierszami trwała ok. 0,3 s i na ten czas zatrzymywała wszystkie okna (wspólny wątek JS).
var ROWS = 100; // var – renderMessages może zadziałać przed tym wierszem
var ROWS_AHEAD = 800; // tyle px od góry dorysowuje następną porcję
var firstRows = new Map(); // klucz karty → id pierwszego narysowanego wiersza
var topRow = []; // elementy pierwszego narysowanego wiersza (kreska, dzień, dymek)

/** Numer pierwszego rysowanego wiersza karty: zapamiętany albo początek ostatnich ROWS; z „Nowymi
 *  wiadomościami” – trochę przed kreską. Wiersza, którego karta już nie ma – od początku. */
function firstRow(c) {
  const id = firstRows.get(key(c));
  if (id !== undefined) return Math.max(0, c.lines.findIndex((l) => l.id === id));
  const from = Math.max(0, c.lines.length - ROWS);
  const mark = c.first_unread ? c.lines.findIndex((l) => l.id === c.first_unread) : -1;
  return mark < 0 ? from : Math.max(0, Math.min(from, mark - 10));
}

/** Elementy wierszy `from`…`to` (bez `to`) i pierwszego z nich (`top`). */
function rowNodes(c, pairs, groups, from, to) {
  const nodes = [];
  let top = null;
  let prev = null;
  for (let i = from; i < to; i += 1) {
    const l = c.lines[i];
    if (c.first_unread && l.id === c.first_unread && i > 0) nodes.push(newMessagesNode());
    if (pairs.hidden.has(l.id) || groups.hidden.has(l.id)) continue;
    const day = dayNode(l, prev);
    if (day) nodes.push(day);
    nodes.push(lineNode(c, l, prev, pairs.links.get(l.id), groups.first.get(l.id)));
    top ||= nodes.slice();
    prev = l;
  }
  return { nodes, top: top || [] };
}

/** Początek rysowania nie wypada na wierszu schowanym w parze albo galerii – należy do wcześniejszego. */
function shownFrom(c, pairs, groups, from) {
  let i = Math.max(0, from);
  while (i > 0 && (pairs.hidden.has(c.lines[i].id) || groups.hidden.has(c.lines[i].id))) i -= 1;
  return i;
}

/** Dorysowuje wiersze bieżącej karty od `from` nad pokazanymi; czytane zostają na swoim miejscu na ekranie. */
function drawRows(c, from) {
  const old = firstRow(c);
  if (key(c) !== view.active || old <= Math.max(0, from)) return false;
  const box = $("#messages");
  const fromEnd = box.scrollHeight - box.scrollTop;
  const pairs = mediaPairs(c);
  const groups = imageGroups(c, pairs);
  const start = shownFrom(c, pairs, groups, from);
  firstRows.set(key(c), c.lines[start].id);
  if (topRow.length && topRow.every((el) => el.parentNode === box)) {
    // Dotąd pierwszy wiersz od nowa: miał nagłówek i dzień, bo nie miał nad sobą innych.
    const rows = rowNodes(c, pairs, groups, start, old + 1);
    topRow.forEach((el) => el.remove());
    box.prepend(...rows.nodes);
    topRow = rows.top;
    if (!start) showOlder();
  } else renderMessages();
  stickToEnd = false;
  box.scrollTop = box.scrollHeight - fromEnd;
  reading = readingRow();
  return true;
}

function renderMessages() {
  const c = current();
  const box = $("#messages");
  const nodes = [];
  topRow = [];
  if (c) {
    const pairs = mediaPairs(c);
    const groups = imageGroups(c, pairs);
    const from = c.lines.length ? shownFrom(c, pairs, groups, firstRow(c)) : 0;
    if (from) firstRows.set(key(c), c.lines[from].id);
    const top = from ? null : olderNode(c);
    if (top) nodes.push(top);
    const rows = rowNodes(c, pairs, groups, from, c.lines.length);
    nodes.push(...rows.nodes);
    topRow = rows.top;
    // Pusta rozmowa – zachęta zamiast pustego pola (widoczna tylko w nowym interfejsie telefonu, chat.css; M3.8).
    if (!nodes.length) {
      nodes.push(node(html`<div class="empty-chat" role="status">${c.room ? tr("Brak wiadomości w tym pokoju.")
        : tr("Napisz pierwszą wiadomość.")}</div>`));
    }
  }
  box.replaceChildren(...nodes);
  const mark = box.querySelector(".new-messages");
  // Z nieprzeczytanymi – od kreski (jeśli się mieści), inaczej na koniec.
  // Położenie w treści: `offsetTop` liczy się od okna, nie od pola rozmowy.
  const markTop = mark ? mark.offsetTop - (mark.offsetParent === box ? 0 : box.offsetTop) : 0;
  if (mark && box.scrollHeight - markTop > box.clientHeight) {
    box.scrollTop = markTop - 8;
    stickToEnd = false;
  } else scrollToEnd();
  renderSending();
}

// Wysyłane pliki bieżącej rozmowy (nowy interfejs telefonu, etap 12d M3.3): postęp i błąd wysyłki w rozmowie –
// dymek na końcu wiadomości z „Ponów” (rdzeń zachował plik – `transfer_retry`) i „Usuń”; wcześniej błąd był
// tylko w „Powiadomieniach”. Na komputerze i w starym interfejsie – jak dotąd (okno Transfery).
var sendingList = []; // var – renderMessages może zadziałać przed tym wierszem
function sendingOn() { return document.documentElement.classList.contains("touch-modern"); }
// Zdarzenia „transfers-changed” w trakcie pobierania listy – jedno kolejne pobranie zamiast kilku.
let sendingLoading = null;
let sendingAgain = false;
async function loadSending() {
  if (sendingLoading) { sendingAgain = true; return sendingLoading; }
  sendingLoading = (async () => {
    do {
      sendingAgain = false;
      sendingList = await invoke("transfers_list").catch(() => []);
    } while (sendingAgain);
    renderSending();
  })();
  try { await sendingLoading; } finally { sendingLoading = null; }
}
function renderSending() {
  const box = $("#messages");
  box.querySelector(".sending-box")?.remove();
  renderOffers();
  const c = current();
  if (!c || !sendingOn()) return;
  const bare = (j) => String(j || "").split("/")[0].toLowerCase();
  const mine = sendingList.filter((t) => !t.incoming && t.account === c.account && bare(t.jid) === bare(c.jid)
    && (t.state === "negotiation" || t.state === "active" || t.state === "failure"));
  if (!mine.length) return;
  const atEnd = stickToEnd;
  const remove = (t) => invoke("transfer_remove", { id: t.id }).catch(notice);
  const retry = (t) => invoke("transfer_retry", { id: t.id }).catch(notice);
  box.append(node(html`<div class="sending-box">${mine.map((t) => {
    const failed = t.state === "failure";
    const pct = t.size ? Math.min(100, Math.floor((t.done / t.size) * 100)) : 0;
    // Szerokość przez CSSOM – atrybut style blokuje CSP.
    return html`<div class=${`sending${failed ? " failed" : ""}`} role="status"><div class="sending-name">${t.name}</div>
      <div class="sending-state">${failed ? tr("Nie wysłano: {error}", { error: t.error || tr("błąd") })
        : t.state === "negotiation" ? tr("Przygotowanie wysyłki…") : tr("Wysyłanie… {pct}%", { pct })}</div>
      ${failed ? html`<div class="sending-actions">${t.retry
        ? html`<button type="button" class="button" @click=${() => retry(t)}>${tr("Ponów")}</button>` : nothing}<button type="button"
        class="button" @click=${() => remove(t)}>${tr("Usuń")}</button></div>`
        : html`<div class="sending-bar"><span ${Lit.ref((el) => { if (el) el.style.width = `${pct}%`; })}></span></div>`}</div>`;
  })}</div>`));
  if (atEnd) scrollToEnd();
}
listen("transfers-changed", loadSending);

// Pliki od rozmówcy czekające na odpowiedź (komputer i telefon): jeden dymek zamiast osobnych pytań – jeden plik:
// nazwa, rozmiar, „Przyjmij”/„Odrzuć”; kilka: „N plików” z listą nazw i „Przyjmij wszystkie”/„Odrzuć wszystkie”
// (`plugin_file_answer_many`). Odpowiedź tu zamyka też pytanie w oknie głównym i odwrotnie.
function offerSize(n) {
  const v = n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(1)} KB` : `${(n / 1048576).toFixed(1)} MB`;
  return I18n.decimal(v);
}
function renderOffers() {
  const box = $("#messages");
  box.querySelector(".offer-box")?.remove();
  const c = current();
  if (!c) return;
  const bare = (j) => String(j || "").split("/")[0].toLowerCase();
  const mine = sendingList.filter((t) => t.incoming && t.offer && t.account === c.account && bare(t.jid) === bare(c.jid));
  if (!mine.length) return;
  const ids = mine.map((t) => t.id);
  const answer = (accept) => invoke("plugin_file_answer_many", { ids, accept }).catch(notice);
  const one = mine.length === 1;
  const total = mine.reduce((n, t) => n + (t.size || 0), 0);
  const atEnd = stickToEnd;
  box.append(node(html`<div class="offer-box" role="group" aria-label=${tr("Pliki do przyjęcia")}><div class="offer">
    <div class="offer-title">${one && c.room ? tr("{nick} chce wysłać plik", { nick: roomName(c, mine[0].sender) || mine[0].sender || "?" })
      : one ? tr("Rozmówca chce wysłać ci plik")
      : c.room ? trn(mine.length, "{n} plik do przyjęcia (razem {total})", "{n} pliki do przyjęcia (razem {total})",
        "{n} plików do przyjęcia (razem {total})", { total: offerSize(total) })
      : trn(mine.length, "{n} plik od rozmówcy (razem {total})", "{n} pliki od rozmówcy (razem {total})",
        "{n} plików od rozmówcy (razem {total})", { total: offerSize(total) })}</div>
    <ul class="offer-files">${mine.map((t) => html`<li title=${t.name}>${t.name} (${offerSize(t.size)})</li>`)}</ul>
    <div class="offer-actions"><button type="button" class="button" data-icon="down" @click=${() => answer(true)}>${
      one ? tr("Przyjmij") : tr("Przyjmij wszystkie")}</button><button type="button" class="button" @click=${() => answer(false)}>${
      one ? tr("Odrzuć") : tr("Odrzuć wszystkie")}</button></div></div></div>`));
  if (atEnd) scrollToEnd();
}

// Przewijanie na dół jak we wzorze: widok przy dole (≤ 40 px) zostaje przy dole, gdy przybywa treści (nowa
// wiadomość, wczytany obrazek albo podgląd odnośnika) albo gdy pole rozmowy maleje (rosnące pole pisania, pasek
// odpowiedzi, powiadomienia, klawiatura ekranowa). Przewinięty przez użytkownika w górę – nie przeskakuje.
var stickToEnd = true; // var – renderMessages może zadziałać przed tym wierszem
var endTop = 0; // przewinięcie, przy którym widok ostatnio stał na dole
function scrollToEnd() {
  const box = $("#messages");
  box.scrollTop = box.scrollHeight;
  stickToEnd = true;
  endTop = box.scrollTop;
}

// Czytany wiersz (pierwszy zaczynający się w widoku – ucięty u góry może sam urosnąć) zostaje na swoim miejscu na
// ekranie, gdy nad nim zmienia się wysokość – obrazki dorysowanych i dołożonych wierszy wczytują się później
// (WebKit nie ma `overflow-anchor`; w Chromium wyłącza je chat.css, żeby nie wyrównywać dwa razy).
var reading = null; // { el, id, off – w widoku, pos – w treści, scroll } – var jak `stickToEnd`
function readingRow() {
  const box = $("#messages");
  const view = box.getBoundingClientRect();
  const at = (el) => el && { el, id: el.dataset.line, off: el.offsetTop - box.scrollTop, pos: el.offsetTop, scroll: box.scrollTop };
  let partly = null;
  for (const el of box.children) {
    if (!el.dataset.line) continue;
    const r = el.getBoundingClientRect();
    if (r.bottom <= view.top) continue;
    if (r.top >= view.bottom) break;
    if (r.top >= view.top) return at(el);
    partly ||= el;
  }
  return at(partly);
}
/** Po przerysowaniu: wiersz `was` (z `readingRow`) znów w tym samym miejscu; `false` – nie ma go. */
function keepReading(was) {
  const box = $("#messages");
  const el = was && box.querySelector(`:scope > [data-line="${was.id}"]`);
  if (!el) return false;
  box.scrollTop = el.offsetTop - was.off;
  reading = readingRow();
  return true;
}
{
  const box = $("#messages");
  const toEnd = () => box.scrollHeight - box.scrollTop - box.clientHeight;
  /** Użytkownik odszedł od dołu? Zdarzenie „scroll” przychodzi później niż samo przewinięcie, a treść mogła w tym
   *  czasie urosnąć – dlatego porównanie z ostatnim położeniem na dole, nie tylko z obecną wysokością. */
  const leftEnd = () => stickToEnd && box.scrollTop < endTop - 40 && toEnd() >= 40;
  /** Zmiana wysokości nad czytanym wierszem. Daleki skok (cytat, szukanie, koniec) – nowe miejsce, nie poprawka. */
  const settle = () => {
    if (!reading || !reading.el.isConnected || Math.abs(box.scrollTop - reading.scroll) >= box.clientHeight) return;
    const shift = reading.el.offsetTop - reading.pos;
    if (shift) box.scrollTop += shift;
  };
  // Faza przechwytywania – przed dociąganiem starszych wiadomości, które zmienia treść.
  box.addEventListener("scroll", () => {
    if (stickToEnd && !leftEnd()) return;
    if (!stickToEnd) settle();
    stickToEnd = toEnd() < 40;
    if (stickToEnd) endTop = box.scrollTop;
    reading = stickToEnd ? null : readingRow();
  }, { passive: true, capture: true });
  const keep = () => {
    if (leftEnd()) stickToEnd = false;
    else if (stickToEnd) { scrollToEnd(); return; }
    else settle();
    reading = readingRow();
  };
  // Obrazki (load nie bąbelkuje – faza przechwytywania), zmiana rozmiaru pola i treści.
  box.addEventListener("load", keep, true);
  const ro = new ResizeObserver(keep);
  ro.observe(box);
  new MutationObserver((list) => {
    for (const m of list) for (const n of m.addedNodes) if (n.nodeType === 1) ro.observe(n);
    keep();
  }).observe(box, { childList: true, subtree: true, attributes: true, attributeFilter: ["hidden"] });
}

/** Wiadomość w pokoju wspomina pseudonim (cały wyraz) – jak `model::mentions` w rdzeniu. */
function mentions(body, nick) {
  const n = (nick || "").trim().toLowerCase();
  if (!n) return false;
  const b = body.toLowerCase();
  const word = /[\p{L}\p{N}_]/u;
  for (let i = b.indexOf(n); i >= 0; i = b.indexOf(n, i + 1)) {
    const before = [...b.slice(0, i)].pop();
    const after = [...b.slice(i + n.length)][0];
    if (!(before && word.test(before)) && !(after && word.test(after))) return true;
  }
  return false;
}

/** Zegar na pasku stanu: bieżąca godzina; w podpowiedzi data i czas ostatniej wiadomości rozmowy. */
function renderClock() {
  const c = current();
  const last = c && c.lines.length ? c.lines[c.lines.length - 1] : null;
  const now = new Date();
  const el = $("#last-time");
  el.textContent = time(now.getTime() / 1000);
  const title = now.toLocaleDateString(I18n.locale, { weekday: "long", day: "numeric", month: "long", year: "numeric" })
    + (last ? tr("\nOstatnia wiadomość: {date} {time}", { date: smartDate(last.time), time: time(last.time) }) : "");
  if (el.title !== title) el.title = title;
}
// Równo ze zmianą sekundy (`setInterval` z czasem by się rozjechał i przeskakiwał sekundy).
(function tickClock() {
  if (!document.hidden) renderClock();
  setTimeout(tickClock, 1000 - (Date.now() % 1000));
})();
document.addEventListener("visibilitychange", () => { if (!document.hidden) renderClock(); });

function renderStatus() {
  const c = current();
  const typing = c && c.room ? roomTypingText(c)
    : c && c.typing && view.settings && view.settings.chat.show_typing ? CHAT_STATES[c.typing] : "";
  $("#typing").textContent = typing || "";
  // Ikona stanu pisania (typing-active, typing-composing…), bez stanu – bez ikony.
  if (typing) $("#typing").dataset.icon = `typing-${c.room ? "composing" : c.typing}`;
  else delete $("#typing").dataset.icon;
  renderClock();
  // Wzór: „nick - JID - opis”. Na telefonie pasek widoku jest wąski – bez nicku, gdy to sam JID.
  const mobile = document.documentElement.classList.contains("mobile");
  const nick = c && mobile && c.name === c.jid ? "" : c && c.name;
  const title = c ? c.room ? roomTitle(c) : [nick, c.jid, c.status].filter(Boolean).join(" - ") : tr("Rozmowa");
  document.title = title;
  appWindow.setTitle(title).catch(() => {});
  Hejka.setFrameIcon(c ? tabStatus(c) : null); // własna ramka: ikona stanu rozmówcy
  renderHead();
}

/** Tytuł pokoju: konferencja sieci z wtyczki – „Konferencja GG: uczestnicy” (wzór: „Konferencja GG”), Jabber – adres. */
function roomTitle(c) {
  const p = c.net && Hejka.roomProtocolOf(c.jid);
  return p ? tr("Konferencja {network}: {name}", { network: p.name, name: c.name }) : tr("Pokój {jid}", { jid: c.jid });
}

// ------------------------------------------------------------------ nowy widok rozmowy (etap 12c)
// Nagłówek rozmowy (rozmówca albo pokój, sieć, stan i opis albo „pisze…”, akcje), dni w treści, uczestnicy
// pokoju według ról, na telefonie „‹”, „☰” z rozmowami i pokojami z boku i gesty od krawędzi. Opcja
// `chat.header` (Ustawienia → Rozmowa); wyłączona – okno jak we wzorze. Nazwy i opisy – tylko textContent.

const convOn = () => !view.settings || !view.settings.chat || view.settings.chat.header !== false;
const isMobile = () => document.documentElement.classList.contains("mobile");
/** Przyciski polecenia `name` w nagłówku i na pasku narzędzi. */
function setTool(name, hidden) {
  document.querySelectorAll(`[data-tool=${name}]`).forEach((b) => { b.hidden = hidden; });
}
function applyConv() {
  document.documentElement.toggleAttribute("data-hk-conv", convOn());
}
const people = (n) => trn(n, "{n} uczestnik", "{n} uczestników", "{n} uczestników");

/** Sieć rozmowy: nazwa sieci z wtyczki albo Jabber (XMPP). */
function netName(c) {
  const p = c.room ? c.net && Hejka.roomProtocolOf(c.jid) : Hejka.protocolOf(c.jid);
  return p ? p.name : "XMPP";
}

// Nazwa pokoju w nagłówku (etap 12d M3.8): z ulubionych, a bez niej – z serwera (disco#info, tożsamość
// „conference”; jedno zapytanie na pokój i okno); dopóki jej nie ma albo jest taka jak adres – „#pokój”.
function roomHeadName(c) {
  const local = c.jid.split("@")[0];
  const fav = ((view.settings && view.settings.favorite_rooms) || []).find((f) => f.room === c.jid && f.name);
  if (fav) return fav.name;
  const k = c.jid.toLowerCase();
  if (!roomTitles.has(k)) {
    roomTitles.set(k, "");
    invoke("service_query", { account: c.account, query: "disco_info", jid: c.jid, node: null }).catch(() => {});
  }
  const name = roomTitles.get(k);
  return name && name.toLowerCase() !== local.toLowerCase() ? name : `#${local}`;
}
listen("service-event", (p) => {
  if (!p || p.type !== "disco_info" || typeof p.jid !== "string" || p.node) return;
  const k = p.jid.toLowerCase();
  if (roomTitles.get(k) !== "") return;
  const id = (Array.isArray(p.identities) ? p.identities : []).find((i) => i && i.category === "conference" && i.name);
  const name = id ? String(id.name).replace(/\s+/g, " ").trim().slice(0, 100) : "";
  if (!name) return;
  roomTitles.set(k, name);
  renderHead();
  renderTabs();
});

function renderHead() {
  applyConv();
  const c = current();
  const head = $("#conv-head");
  head.hidden = !convOn() || !c;
  if (head.hidden) return;
  const room = c.room;
  const plugin = room && c.net && Hejka.roomProtocolOf(c.jid);
  // Konferencja sieci z wtyczki: obrazek z sieci (np. ikona rozmowy grupowej) nad „#”.
  draw(html`${room ? html`<span class="avatar conv-room" aria-hidden="true">#${
    plugin ? imageOver(c.jid.split("/")[0], "conv-room-av") : nothing}</span>`
    : Hejka.avatarNode(c.jid.split("/")[0], "avatar conv-av")}${Hejka.stateDot(tabStatus(c), c.jid)}`, $("#conv-avatar"));
  $("#conv-name").textContent = room && !plugin ? roomHeadName(c) : c.name;
  $("#conv-net").textContent = room && !plugin ? tr("{network} · pokój", { network: netName(c) }) : netName(c);
  let sub;
  if (room) {
    const n = Object.keys(room.occupants).length;
    sub = !room.joined ? tr("Nie jesteś w tym pokoju")
      : [people(n), plugin ? "" : tr("pseudonim: {nick}", { nick: room.nick }), roomTypingText(c)].filter(Boolean).join(" · ");
  } else {
    const typing = c.typing && view.settings && view.settings.chat.show_typing ? CHAT_STATES[c.typing] : "";
    sub = [Hejka.stateName(c.availability), c.status ? tr("„{text}”", { text: c.status }) : "", c.typing === "composing" ? typing : ""]
      .filter(Boolean).join(" · ");
  }
  $("#conv-sub").textContent = sub;
  head.title = room ? c.jid : [c.name, c.jid, c.status].filter(Boolean).join("\n");
  head.classList.toggle("room", !!room);
  head.classList.toggle("composing", !room && c.typing === "composing");
  // „☰”: telefon – szuflada (kilka rozmów, pokój albo drzewo kanałów), komputer – kolumna drzewa kanałów.
  // Nowy interfejs telefonu: zawsze – widoczny odpowiednik gestu od krawędzi (etap 12d M3.4).
  const modern = document.documentElement.classList.contains("touch-modern");
  drawerBadge();
  $("#conv-context").hidden = isMobile() ? !modern && view.chats.length < 2 && !room && !treeHere() : !treeHere();
}

// Telefon: „‹” = Wstecz okna listy (najpierw warstwy tej strony – arkusz, panel, szuflada).
$("#conv-back").addEventListener("click", () => {
  if (Hejka.back()) return;
  if (HejkaView.inFrame && HejkaView.back()) return;
  appWindow.close();
});
// Temat pokoju w jednym wierszu – dotknięcie albo kliknięcie rozwija cały (nowy widok).
$("#room-head").addEventListener("click", () => {
  if (convOn()) $("#room-head").classList.toggle("expanded");
});

// ------------------------------------------------------------------ szyfrowanie OMEMO (konta Jabbera)

/** Stan szyfrowania rozmów (klucz rozmowy → włączone), pobierany przy pokazaniu rozmowy. */
const omemoOn = new Map();
/** Rozmowa konta Jabbera (bez sieci wtyczki i rozmowy z jednym zasobem); pokój – gdy wiadomo, kto go czyta, albo
 *  szyfrowanie już włączono (po zmianie ustawień pokoju trzeba móc je wyłączyć). */
const omemoFor = (c) => !!c && !c.net && !c.jid.includes("/")
  && (c.room ? c.room.omemo || !!omemoOn.get(key(c)) : !Hejka.protocolOf(c.jid));

/** Kłódka rozmowy sieci wtyczki (akcja `chat-encryption`): stan i podpowiedź podaje wtyczka, kliknięcie do niej wraca. */
function paintNetLock(mark) {
  const text = mark && (mark.text || (mark.state === "on" ? tr("Rozmowa jest szyfrowana")
    : mark.state === "off" ? tr("Rozmowa nie jest szyfrowana") : tr("Rozmowa jest szyfrowana, ale klucz nie jest sprawdzony")));
  setTool("lock", !mark);
  document.querySelectorAll("[data-tool=lock]").forEach((b) => {
    b.classList.toggle("on", !!mark && mark.state === "on");
    b.classList.toggle("untrusted", !!mark && mark.state === "untrusted");
    if (mark) b.title = text;
    if (mark) b.setAttribute("aria-label", text);
  });
  $("#input").classList.toggle("encrypted", !!mark && mark.state !== "off");
}

/** Rozmowa sieci wtyczki: konferencja (`net`) albo kontakt z jej domeny. */
const pluginChat = (c) => !!c && !!(c.net || Hejka.protocolOf(c.jid));

function renderNetLock(c) {
  if (!pluginChat(c)) return setTool("lock", true);
  const k = key(c);
  invoke("chat_encryption", { account: c.account, jid: c.jid }).then((mark) => {
    const now = current();
    if (now && key(now) === k) paintNetLock(mark);
  }).catch(() => {});
}

listen("chat-encryption", ({ account, jid }) => {
  const c = current();
  if (c && c.account === account && c.jid === jid) renderNetLock(c);
});

function paintOmemo(on) {
  document.querySelectorAll("[data-tool=omemo]").forEach((b) => {
    b.classList.toggle("on", on);
    b.setAttribute("aria-pressed", String(on));
    b.title = on ? tr("Szyfrowanie OMEMO włączone – kliknij, aby wyłączyć") : tr("Szyfrowanie OMEMO wyłączone – kliknij, aby włączyć");
  });
  $("#input").classList.toggle("encrypted", on);
}

function renderOmemo(c) {
  const ok = omemoFor(c);
  setTool("omemo", !ok);
  if (pluginChat(c)) {
    paintOmemo(false);
    return renderNetLock(c);
  }
  setTool("lock", true);
  // Pokój: zapisany wybór trzeba znać także bez możliwości szyfrowania – wtedy kłódka służy do wyłączenia.
  if (!ok && !(c && c.room && !c.net)) return paintOmemo(false);
  const k = key(c);
  if (omemoOn.has(k)) return paintOmemo(omemoOn.get(k));
  paintOmemo(false);
  invoke("omemo_chat_get", { account: c.account, jid: c.jid }).then((on) => {
    omemoOn.set(k, on);
    if (current() !== c) return;
    setTool("omemo", !omemoFor(c));
    paintOmemo(on);
  }).catch(() => {});
}

function toggleOmemo(c) {
  const on = !omemoOn.get(key(c));
  invoke("omemo_chat_set", { account: c.account, jid: c.jid, on }).catch(notice);
}

listen("omemo-chat", ({ account, jid, on }) => {
  const k = `${account}|${jid}`;
  omemoOn.set(k, on);
  const c = current();
  if (c && key(c) === k) paintOmemo(on);
});

/** Odnośnik do mapy w polu pisania (okno location.html); rozmowa prywatna w pokoju nie ma własnego adresu. */
const locationItem = (c) => (c.jid.includes("/") ? undefined : { label: tr("Udostępnij położenie…"), icon: "link",
  action: () => invoke("open_location", { account: c.account, jid: c.jid }).catch(notice) });

/** Polecenia „⋯” nagłówka: rozmowa – wizytówka, archiwum, dodanie do listy, uwaga; pokój – menu pokoju. */
function moreMenu(c, x, y) {
  if (c.room) return roomMenu(x, y);
  const bare = c.jid.split("/")[0];
  const attention = !c.jid.includes("/") && !(view.settings && view.settings.chat.allow_attention === false);
  popup([
    { label: tr("Wizytówka"), icon: "vcard", action: () => invoke("open_vcard", { account: c.account, jid: bare }).catch(notice) },
    { label: tr("Archiwum"), icon: "history", action: () => invoke("open_archive", { account: c.account, jid: c.jid }).catch(notice) },
    { label: tr("Znajdź w rozmowie…"), icon: "search", action: () => openFind() },
    // Rozmowa prywatna z uczestnikiem pokoju istnieje tylko, dopóki on w nim jest.
    c.jid.includes("/") ? undefined : HejkaPinned.item(pinOf(c)),
    ...HejkaFlags.items(c),
    c.stranger ? { label: tr("Dodaj do listy kontaktów"), icon: "contact-add",
      action: () => invoke("chat_add_contact", { account: c.account, jid: c.jid, name: c.name }).catch(notice) } : undefined,
    attention ? { label: tr("Poproś o uwagę"), icon: "attention", action: () => document.querySelector("#toolbar [data-tool=attention]")?.click() } : undefined,
    omemoFor(c) ? { label: tr("Klucze OMEMO…"), icon: "notice-secure",
      action: () => invoke("open_omemo", { account: c.account, jid: c.jid }).catch(notice) } : undefined,
    locationItem(c),
    null,
    { label: drawerOn() ? tr("Zamknij rozmowę") : tr("Zamknij zakładkę"), icon: "close", action: () => closeTab(c) },
  ].filter((x) => x !== undefined), x, y);
}

/** Uczestnik (nowy widok): znak właściciela ★ albo administratora ◆ i „(Ty)” przy pseudonimie. */
function markOccupant(el, c, o) {
  const nick = el.querySelector(".occ-nick") || el;
  const mark = o.affiliation === "owner" ? "★" : o.affiliation === "admin" ? "◆" : "";
  if (o.nick === c.room.nick) nick.append(node(html`<span class="occ-me"> ${tr("(Ty)")}</span>`));
  if (mark) nick.after(node(html`<span class="occ-aff" title=${AFF_NAMES[o.affiliation] || nothing}>${mark}</span>`));
}

/** Zwinięte grupy uczestników (do końca działania okna). */
const occupantFolds = new Set();
/** Uczestnicy w grupach (wzór: lista według ról w klientach z pokojami): moderatorzy, uczestnicy, goście. */
function occupantGroups(c, rows) {
  const groups = [
    ["moderator", tr("Właściciele i moderatorzy"), (o) => o.role === "moderator"],
    ["participant", tr("Uczestnicy"), (o) => o.role === "participant" || (o.role !== "moderator" && o.role !== "visitor")],
    ["visitor", tr("Goście"), (o) => o.role === "visitor"],
  ];
  const out = [];
  for (const [id, label, test] of groups) {
    const list = rows.filter((r) => test(r.o));
    if (!list.length) continue;
    const folded = occupantFolds.has(id);
    const fold = () => {
      if (occupantFolds.has(id)) occupantFolds.delete(id); else occupantFolds.add(id);
      renderRoom();
    };
    out.push(html`<li class=${`occ-group${folded ? " folded" : ""}`} role="button" tabindex="0" aria-expanded=${String(!folded)}
      @click=${fold}>${folded ? "▸" : "▾"} ${label} — ${list.length}</li>`);
    if (!folded) out.push(...list.map((r) => r.el));
  }
  return out;
}

// ---------------------------------------------------------------- szuflada rozmów (telefon, etap 12c B)
// Rozmowy i pokoje z boku: szyna kont (gdy rozmowy są z kilku kont) i drzewo – pokoje i rozmowy wybranego
// konta, stan, nieprzeczytane. Otwiera „☰” albo przesunięcie w prawo zaczęte 24–60 px od lewej krawędzi
// (skrajne 24 px – systemowe Wstecz); zamyka dotknięcie tła, przesunięcie w lewo albo Wstecz.

let contextAccount = null;
// Szuflady telefonu (`Hejka.touch.drawer`, tworzone niżej; `var` – funkcje wyżej wołane są też przed nimi).
var ctxDrawer = null; // eslint-disable-line no-var
var occDrawer = null; // eslint-disable-line no-var
/** Szuflada rozmów otwarta albo właśnie się otwiera (stan docelowy). */
const contextOpen = () => (ctxDrawer ? ctxDrawer.isOpen() : document.body.classList.contains("context-open"));

// Drzewo kanałów sieci z dodatku (API 3 `channels`, etap 12c C): konto → węzły z rdzenia (`channels_get`),
// wybrana przestrzeń konta, zwinięte kategorie. Na komputerze – kolumna obok rozmowy (gdy konto bieżącej
// rozmowy ma drzewo; „☰” ją chowa), na telefonie – szuflada.
const trees = {};
const spaceOf = {};
/** Foldery szyny rozwinięte i zwinięte przez użytkownika (`konto|folder`, od 0.9.14). */
const railOpen = new Set();
const railShut = new Set();
const foldedCats = new Set();
const accountDomain = (a) => (view.ownJids[a] || "").split("@")[1] || "";
const nodeRoom = (a, n) => `${n.id}@rooms.${accountDomain(a)}`;
/** Obrazek przestrzeni sieci (`avatar-hint` z `kind: "space"`, od 0.9.6) – adres w pamięci awatarów. */
const spaceImage = (a, n) => `${n.id}@spaces.${accountDomain(a)}`;
/** Obrazek z pamięci awatarów nad zapasem (inicjały, „#”): pusty – widać zapas. */
const imageOver = (jid, cls) => Hejka.avatarNode(jid, `${cls} image-over`);
async function loadTree(account) {
  try {
    trees[account] = await invoke("channels_get", { account });
  } catch (_) {
    trees[account] = [];
  }
  renderContext();
  renderHead();
}
function loadTrees() {
  for (const [a, jid] of Object.entries(view.ownJids)) {
    if (Hejka.hasFeature(Hejka.protocolOf(jid), "channels")) loadTree(Number(a));
  }
}
listen("channels-changed", (account) => loadTree(Number(account)));
/** Kolumna drzewa na komputerze: nowy widok, konto bieżącej rozmowy z drzewem, nie schowana „☰”. */
const treeHere = () => { const c = current(); return !!c && (trees[c.account] || []).length > 0; };
const columnOn = () => convOn() && !isMobile() && treeHere() && !document.body.classList.contains("context-hidden");

function showContext(on) {
  if (!isMobile()) {
    document.body.classList.toggle("context-hidden", !on);
    renderContext();
    return;
  }
  if (on === contextOpen()) return;
  if (ctxDrawer) {
    if (on) ctxDrawer.open();
    else ctxDrawer.close();
    return;
  }
  setContextShown(on);
}

/** Szuflada rozmów widoczna albo schowana (bez animacji; telefon). */
function setContextShown(on) {
  if (on) {
    const c = current();
    contextAccount = c ? c.account : null;
    drawerStart();
    showOccupants(false);
  }
  $("#context").hidden = !on;
  document.body.classList.toggle("context-open", on);
  if (on) renderContext();
}

function renderContext() {
  const mobile = isMobile();
  const box = $("#context");
  if (!mobile && box.parentElement !== $("#middle")) $("#middle").prepend(box);
  const col = !mobile && columnOn();
  document.body.classList.toggle("context-column", col);
  if (!mobile) box.hidden = !col;
  // Telefon: według widoczności, nie `contextOpen()` – warstwa ciągnięta palcem jest widoczna, zanim szuflada ma stan
  // „otwarta” (dopiero po puszczeniu), i bez tego wysuwała się pusta.
  if (mobile ? box.hidden : !col) return;
  if (mobile && Hejka.touch.modern()) return renderDrawer(); // chat-drawer.js
  const account = mobile ? contextAccount : current().account;
  const tree = trees[account] || [];
  if (tree.length) return renderTree(account, tree, mobile);
  treeDrawn = null;
  const accounts = [...new Set(view.chats.map((c) => c.account))];
  if (!accounts.includes(contextAccount)) contextAccount = accounts[0] ?? null;
  box.classList.toggle("with-rail", accounts.length > 1);
  Lit.render(accounts.length > 1 ? Lit.repeat(accounts, (x) => `konto ${x}`, accountRailItem) : Lit.nothing, $("#context-rail"));
  const mine = view.chats.filter((c) => c.account === contextAccount);
  const item = (c) => html`<button type="button" title=${c.jid}
    class=${`ctx-item${key(c) === view.active ? " active" : ""}${c.unread || c.fresh ? " unread" : ""}`}
    @click=${() => { showContext(false); activate(key(c)); }}
    >${c.room ? html`<span class="ctx-hash" aria-hidden="true">#</span>` : dotView(c.availability, c.jid)}<span
    class="ctx-name">${c.name}</span>${c.unread ? html`<span class="ctx-badge">${c.unread}</span>`
      : c.fresh ? html`<span class="ctx-badge fresh">•</span>` : null}</button>`;
  const section = (label, list) => (list.length
    ? html`<div class="ctx-head">${label} (${list.length})</div>${Lit.repeat(list, key, item)}` : null);
  const join = () => {
    showContext(false);
    invoke("open_room_join", { target: null }).catch(notice);
  };
  Lit.render(html`<div class="ctx-title">${view.ownJids[contextAccount] || tr("Rozmowy")}</div>${section(tr("Pokoje"), mine.filter((c) => c.room))}${
    section(tr("Rozmowy"), mine.filter((c) => !c.room))}<button type="button" class="ctx-item ctx-join" @click=${join}><span
    class="ctx-hash" aria-hidden="true">＋</span><span class="ctx-name">${tr("Dołącz do pokoju…")}</span></button>`, $("#context-tree"));
}

/** Konto na szynie szuflady (rozmowy z kilku kont). */
function accountRailItem(a) {
  const jid = view.ownJids[a] || "";
  const unread = view.chats.filter((c) => c.account === a && (c.unread || c.fresh)).length;
  return Lit.html`<button type="button" class=${`rail-item${a === contextAccount ? " active" : ""}`} title=${jid}
    @click=${() => { contextAccount = a; renderContext(); }}><span class="rail-name">${(jid.split("@")[0] || "?").slice(0, 2)}</span>${
    unread ? Lit.html`<span class="rail-badge">${unread}</span>` : null}</button>`;
}

/** Z czego powstało narysowane drzewo (`treeInputs`); to samo – bez ponownego rysowania. */
var treeDrawn = null; // var – renderContext może zadziałać przed tym wierszem
/** Zmiana zwiniętych kategorii i folderów (`foldedCats`, `railOpen`, `railShut`). */
let treeFolds = 0;
const treeInputs = (account, tree) => [account, tree, view.active, view.ownJids, spaceOf[account], treeFolds];

/** Budowa drzewa konta: węzły po identyfikatorze, dzieci, przestrzenie i wybrana z nich. */
function treeParts(account, tree) {
  const byId = new Map(tree.map((n) => [n.id, n]));
  const kids = new Map();
  for (const n of tree) {
    const k = n.parent || "";
    if (!kids.has(k)) kids.set(k, []);
    kids.get(k).push(n);
  }
  const c = current();
  // Przestrzeń bieżącego kanału (idąc w górę drzewa) – wybrana, gdy użytkownik nie wybrał innej.
  const here = c && c.account === account ? spaceAbove(byId, c.jid.split("@")[0]) : null;
  // Przestrzenie na początku drzewa i w folderach (od 0.9.14) – w kolejności sieci.
  const roots = kids.get("") || [];
  const spaces = roots.flatMap((n) => (n.kind === "folder" ? (kids.get(n.id) || []).filter((x) => x.kind === "space")
    : n.kind === "space" ? [n] : []));
  if (spaces.length && !spaces.some((x) => x.id === spaceOf[account])) spaceOf[account] = here ? here.id : spaces[0].id;
  return { byId, kids, roots, spaces, space: spaces.length ? byId.get(spaceOf[account]) : null };
}

/** Przestrzeń, w której leży węzeł `id` (idąc w górę drzewa); null – poza przestrzeniami. */
function spaceAbove(byId, id) {
  let n = byId.get(id);
  while (n && n.kind !== "space") n = n.parent ? byId.get(n.parent) : null;
  return n || null;
}

/** Szyna przestrzeni i folderów konta (szablon Lit); `space` – zaznaczona (null – żadna), `pick` – wybór. */
function treeRail(account, { kids, roots }, space, pick) {
  const sum = (n, f) => (kids.get(n.id) || []).reduce((t, x) => t + f(x) + sum(x, f), 0);
  // Nowy interfejs telefonu: nowe wiadomości bez wzmianki – sama kropka.
  const badge = (n, unread) => (n || (unread && drawerOn()) ? countBadge(n, true, "rail-badge") : null);
  const railItem = (sp) => {
    const mentions = sum(sp, (x) => x.mentions);
    const unread = sum(sp, (x) => (x.muted ? 0 : x.unread));
    const av = spaceImage(account, sp);
    return html`<button type="button" class=${`rail-item${sp === space ? " active" : ""}${unread ? " unread" : ""}`} title=${sp.name}
      @contextmenu=${(ev) => spaceMenu(account, kids, sp, ev, pick)}
      @click=${() => pick(sp)}><span class="rail-name">${[...sp.name].slice(0, 2).join("")}</span><span
      class="rail-av image-over avatar-img empty" aria-hidden="true"
      ${Lit.ref((el) => { if (el && el.dataset.avatarJid !== av) Hejka.fillAvatar(el, av); })}></span>${badge(mentions, unread)}</button>`;
  };
  // Folder (od 0.9.14): zwinięty – jeden przycisk z sumą wzmianek; rozwinięty – ramka z przestrzeniami.
  // Folder z wybraną przestrzenią jest rozwinięty, dopóki użytkownik go nie zwinie.
  const railFolder = (f) => {
    const inner = (kids.get(f.id) || []).filter((x) => x.kind === "space");
    const fk = `${account}|${f.id}`;
    const open = railOpen.has(fk) || (inner.includes(space) && !railShut.has(fk));
    const toggle = () => {
      if (open) { railOpen.delete(fk); railShut.add(fk); } else { railShut.delete(fk); railOpen.add(fk); }
      treeFolds += 1;
      renderContext();
    };
    const mentions = inner.reduce((t, sp) => t + sum(sp, (x) => x.mentions), 0);
    const unread = inner.some((sp) => sum(sp, (x) => (x.muted ? 0 : x.unread)) > 0);
    return html`<div class=${`rail-folder${open ? " open" : ""}`}><button type="button" aria-expanded=${String(open)}
      class=${`rail-item rail-folder-head${unread && !open ? " unread" : ""}`}
      title=${open ? tr("{name} – zwiń folder", { name: f.name }) : tr("{name} – folder ({count})", { name: f.name, count: inner.length })} @click=${toggle}><span
      class="rail-name">${open ? "▾" : "📁"}</span>${open ? null : badge(mentions, unread)}</button>${
      open ? Lit.repeat(inner, (x) => x.id, railItem) : null}</div>`;
  };
  return Lit.repeat(roots.filter((n) => n.kind === "space" || n.kind === "folder"), (n) => n.id,
    (n) => (n.kind === "folder" ? railFolder(n) : railItem(n)));
}

/** Menu kanału albo wątku drzewa (przytrzymanie, prawy przycisk): także kanału nieotwartego. Pod pozycjami programu –
 *  polecenia wtyczki sieci z miejsca „chat” dla tego kanału. */
function nodeMenu(account, n, ev, sub = "") {
  if (!n.kind || n.kind === "voice") return;
  ev.preventDefault();
  const jid = nodeRoom(account, n);
  const open = view.chats.find((x) => x.account === account && x.jid === jid);
  const c = open || { account, jid, name: n.name, room: {} };
  const own = pluginCommands.filter((x) => x.place === "chat" && x.domain && forChat(x, c));
  const items = [
    { label: tr("Otwórz"), icon: "open", quick: true, action: () => enterNode(account, n) },
    // Odczyt trafia do wtyczki tylko z otwartego kanału; nieotwarty oznacza polecenie wtyczki (własne pozycje niżej).
    open && (n.unread || n.mentions) ? { label: tr("Oznacz jako przeczytane"), icon: "message", quick: true, quickLabel: tr("Przeczytane"),
      action: () => invoke("chat_read", { account, jid }).catch(notice) } : undefined,
    { label: tr("Kopiuj nazwę"), icon: "copy", quick: true, quickLabel: tr("Kopiuj"),
      action: () => navigator.clipboard.writeText(n.name).catch(() => {}) },
    HejkaPinned.item({ account, jid, room: true, name: n.name }),
    ...HejkaFlags.items({ account, jid }),
    ...(own.length ? [null, ...pluginMenuItems(own, { chat: { account, jid } })] : []),
    ...(open ? [null, { label: tr("Opuść konferencję"), icon: "quit", danger: true, action: () => closeTab(open) }] : []),
  ].filter((x) => x !== undefined);
  popup(items, ev.clientX, ev.clientY, { head: { name: n.name, sub } });
}

/** Menu przestrzeni (serwera) na szynie: nowe kanały i zwijanie kategorii. */
function spaceMenu(account, kids, sp, ev, pick) {
  ev.preventDefault();
  const channels = [];
  const walk = (id) => { for (const n of kids.get(id) || []) { if (["channel", "forum", "thread"].includes(n.kind)) channels.push(n); walk(n.id); } };
  walk(sp.id);
  const fresh = channels.filter((n) => n.mentions || (n.unread && !n.muted)).sort((a, b) => b.mentions - a.mentions);
  const cats = (kids.get(sp.id) || []).filter((n) => n.kind === "category");
  // Polecenia wtyczki sieci dla przestrzeni (`space_commands`, od 0.9.24).
  const own = pluginCommands.filter((x) => x.place === "space" && forChat(x, { account, jid: nodeRoom(account, sp), room: {} }));
  const fold = (on) => {
    for (const n of cats) { if (on) foldedCats.add(`${account}|${n.id}`); else foldedCats.delete(`${account}|${n.id}`); }
    treeFolds += 1;
    pick(sp);
  };
  popup([
    { label: tr("Pokaż kanały"), icon: "rooms", quick: true, quickLabel: tr("Kanały"), action: () => pick(sp) },
    { label: tr("Kopiuj nazwę"), icon: "copy", quick: true, quickLabel: tr("Kopiuj"),
      action: () => navigator.clipboard.writeText(sp.name).catch(() => {}) },
    ...(fresh.length ? [null, { label: tr("Nieprzeczytane kanały ({n})", { n: fresh.length }), icon: "message",
      sub: fresh.slice(0, 20).map((n) => ({ label: n.mentions ? `${n.name} (@${n.mentions})` : n.name, action: () => enterNode(account, n) })) }] : []),
    ...(own.length ? [null, ...pluginMenuItems(own, { space: { account, id: sp.id } })] : []),
    ...(cats.length ? [null, { label: tr("Zwiń wszystkie kategorie"), icon: "up", action: () => fold(true) },
      { label: tr("Rozwiń wszystkie kategorie"), icon: "down", action: () => fold(false) }] : []),
  ], ev.clientX, ev.clientY, { head: { name: sp.name } });
}

/** Wejście do kanału albo wątku drzewa: otwarta karta albo dołączenie. */
function enterNode(account, n) {
  if (!n.kind || n.kind === "voice") return;
  if (isMobile()) showContext(false);
  const jid = nodeRoom(account, n);
  const open = view.chats.find((x) => x.account === account && x.jid === jid);
  if (open) return activate(key(open));
  invoke("room_join", { account, room: jid, nick: "Hejka", password: null, history: false }).catch(notice);
}

/** Drzewo kanałów konta: szyna przestrzeni, kategorie (zwijane), kanały, wątki, głosowe. Nowy interfejs telefonu
 *  ma własne (`drawerTree`, chat-drawer.js). */
function renderTree(account, tree, mobile) {
  // Zmiana karty albo stanu rozmówcy nie zmienia drzewa (do 2000 węzłów). Telefon – szyna może mieć liczniki kont.
  if (!mobile && treeDrawn && treeInputs(account, tree).every((x, i) => x === treeDrawn[i])) return;
  const parts = treeParts(account, tree);
  const { kids, spaces, space } = parts;
  const c = current();
  const chatAccounts = [...new Set(view.chats.map((x) => x.account))];
  const rail = (spaces.length ? treeRail(account, parts, space, (sp) => { spaceOf[account] = sp.id; renderContext(); })
    : mobile && chatAccounts.length > 1 ? Lit.repeat(chatAccounts, (x) => `konto ${x}`, accountRailItem) : null);
  $("#context").classList.toggle("with-rail", rail !== null);
  Lit.render(rail, $("#context-rail"));
  const ICON = { channel: "#", forum: "💬", thread: "🧵", voice: "🔊" };
  const row = (n) => {
    const active = c && c.account === account && c.jid === nodeRoom(account, n);
    return html`<button type="button" ?disabled=${n.kind === "voice"}
      class=${`ctx-item ${n.kind}${active ? " active" : ""}${n.unread && !n.muted ? " unread" : ""}${n.muted ? " muted" : ""}`}
      title=${n.kind === "voice" ? tr("{name} – kanał głosowy", { name: n.name }) : n.name} @contextmenu=${(ev) => nodeMenu(account, n, ev, space ? space.name : "")}
      @click=${() => enterNode(account, n)}><span class="ctx-hash"
      aria-hidden="true">${ICON[n.kind] || "#"}</span><span class="ctx-name">${n.name}</span>${
      n.muted ? html`<span class="ctx-muted" title=${tr("Wyciszony")}>🔕</span>` : null}${
      n.mentions ? html`<span class="ctx-badge mention" title=${tr("Wzmianki")}>@${n.mentions}</span>`
        : n.unread && !n.muted ? html`<span class="ctx-badge">${n.unread}</span>` : null}</button>`;
  };
  const category = (n, folded, count) => html`<button type="button" class=${`ctx-head fold${folded ? " folded" : ""}`}
    aria-expanded=${String(!folded)} @click=${() => {
      const fk = `${account}|${n.id}`;
      if (folded) foldedCats.delete(fk); else foldedCats.add(fk);
      treeFolds += 1;
      renderContext();
    }}>${folded ? "+" : "−"} ${n.name} (${count})</button>`;
  // Wiersze po kolei: klucz (identyfikator węzła) i szablon.
  const out = [];
  const withThreads = (n) => out.push(...[n, ...(kids.get(n.id) || []).filter((t) => t.kind === "thread")]
    .map((x) => ({ id: x.id, node: row(x) })));
  const top = space ? kids.get(space.id) || [] : (kids.get("") || []).filter((n) => n.kind !== "space" && n.kind !== "folder");
  for (const n of top) {
    if (n.kind !== "category") { withThreads(n); continue; }
    const folded = foldedCats.has(`${account}|${n.id}`);
    const list = kids.get(n.id) || [];
    out.push({ id: n.id, node: category(n, folded, list.length) });
    if (!folded) list.forEach(withThreads);
  }
  Lit.render(html`<div class="ctx-title">${space ? space.name : view.ownJids[account] || tr("Kanały")}</div>${
    Lit.repeat(out, (x) => x.id, (x) => x.node)}`, $("#context-tree"));
  treeDrawn = treeInputs(account, tree);
}

$("#conv-context").addEventListener("click", (ev) => { ev.stopPropagation(); showContext(!contextOpen()); });
$("#context").addEventListener("click", (ev) => { if (ev.target === ev.currentTarget) showContext(false); });
Hejka.onBack(() => {
  if (!contextOpen()) return false;
  if (drawerOn() && drawerBack()) return true;
  showContext(false);
  return true;
}, contextOpen);
// Gesty (tylko nowy interfejs telefonu z włączonymi przesunięciami): od lewej krawędzi – szuflada, od prawej –
// uczestnicy pokoju; przesunięcie w lewo po otwartej szufladzie i w prawo po panelu uczestników – zamknięcie.
// Obie idą za palcem i domykają się sprężyną (`Hejka.touch.drawer`); przyciski i Wstecz – ta sama animacja.
if (isMobile()) {
  ctxDrawer = Hejka.touch.drawer({
    side: "left",
    layer: () => $("#context"),
    panels: () => $("#context").children,
    scrim: 0.45,
    width: () => $("#context-tree").getBoundingClientRect().right,
    show: () => setContextShown(true),
    hide: () => setContextShown(false),
    enabled: () => convOn() && !contextOpen() && !occupantsOpen(),
    // Wiersz z odpowiedzią gestem w prawo zostaje przy odpowiedzi.
    anywhere: (t) => {
      if (!(t instanceof Element) || !t.closest("#messages")) return false;
      const row = t.closest("[data-line]");
      const x = row && lineOf(row);
      return !x || !canReply(x.c, x.l);
    },
  });
  occDrawer = Hejka.touch.drawer({
    side: "right",
    layer: () => $("#occupants"),
    width: () => $("#occupants").offsetWidth,
    show: () => document.body.classList.add("occupants-open"),
    hide: () => document.body.classList.remove("occupants-open"),
    enabled: () => convOn() && !!current()?.room && !contextOpen(),
    anywhere: (t) => t instanceof Element && !!t.closest("#messages"),
  });
}

// ---------------------------------------------------------------- treść: dni, /me, dokańczanie pseudonimu

/** Kreska dnia przed pierwszą wiadomością dnia (nowy widok). */
const dayKey = (t) => { const d = new Date(t * 1000); return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`; };
function dayNode(line, prev) {
  if (!convOn() || (prev && dayKey(prev.time) === dayKey(line.time))) return null;
  return h("div", { class: "day-sep", role: "separator" }, h("span", {}, smartDate(line.time)));
}

/** Akcja `/me` (XEP-0245, wzór: znacznik akcji w szablonach wiadomości): „* nadawca reszta”. */
const meAction = (body) => (typeof body === "string" && body.startsWith("/me ") ? body.slice(4) : null);

// Tab w pokoju: dokończenie pseudonimu przed kursorem (kolejne Tab – następny pasujący), na początku – „nick: ”.
const completion = { base: null, start: 0, list: [], i: 0 };
$("#input").addEventListener("keydown", (ev) => {
  if (ev.key !== "Tab" || ev.ctrlKey || ev.altKey || ev.metaKey) {
    if (ev.key !== "Shift") completion.base = null;
    return;
  }
  const c = current();
  if (!c || !c.room) return;
  const input = ev.currentTarget;
  const pos = input.selectionStart;
  if (completion.base === null) {
    const before = input.value.slice(0, pos);
    const start = before.search(/[^\s]*$/);
    const word = before.slice(start).toLowerCase();
    const list = Object.keys(c.room.occupants).filter((n) => n !== c.room.nick && n.toLowerCase().startsWith(word))
      .sort((a, b) => a.localeCompare(b, I18n.language));
    if (!word || !list.length) return;
    Object.assign(completion, { base: input.value, start, end: pos, list, i: 0 });
  } else {
    completion.i = (completion.i + (ev.shiftKey ? completion.list.length - 1 : 1)) % completion.list.length;
  }
  ev.preventDefault();
  const nick = completion.list[completion.i];
  const tail = completion.start === 0 ? ": " : " ";
  const v = completion.base;
  input.value = v.slice(0, completion.start) + nick + tail + v.slice(completion.end);
  const caret = completion.start + nick.length + tail.length;
  input.setSelectionRange(caret, caret);
}, true);

function activate(k) {
  if (view.active !== k) {
    stopTyping();
    if (view.compose) cancelCompose();
  }
  const changed = view.active !== k;
  // Kreska „Nowe wiadomości” znika z zakładki, którą opuszczamy (była oglądana).
  const left = changed && current();
  if (left) left.first_unread = 0;
  view.active = k;
  if (changed) firstRows.delete(k);
  const c = current();
  // Wtyczki z uprawnieniem tabs.read dostają „tab-activated” (rdzeń sprawdza, że karta jest).
  if (c && changed) invoke("plugin_tab_activated", { account: c.account, jid: c.jid }).catch(() => {});
  // Oglądana zakładka = przeczytana (także pokój z samym znakiem „nowe”); rdzeń zapamiętuje, że była
  // oglądana – jej zamknięcie oznacza rozmowę jako przeczytaną.
  if (c && (!c.seen || c.unread || c.fresh)) {
    c.seen = true;
    c.unread = 0;
    c.fresh = false;
    invoke("chat_read", { account: c.account, jid: c.jid }).catch(() => {});
  }
  render();
  autoFocus();
}

/** Nowy interfejs telefonu: zamknięta oglądana rozmowa wraca do listy, a nie do innego pokoju otwartego w tle. */
const leavesView = (c) => !view.chats.length || (key(c) === view.active && HejkaView.inFrame
  && document.documentElement.classList.contains("touch-modern"));

/** Zamyka okno bez kart. Rozmowa otwarta w tej samej chwili zostaje: okno się nie zamyka, tylko wczytuje karty. */
async function leaveWindow() {
  if (HejkaView.inFrame) return appWindow.close();
  if (!(await invoke("chat_window_leave").catch(() => true))) await load();
}

async function closeTab(c) {
  const active = key(c) === view.active;
  if (active) stopTyping();
  // Niewysłany tekst zamykanej (oglądanej) karty – dla wtyczek (tab-closed, API 3).
  const draft = active && $("#input").value.trim() ? $("#input").value : null;
  try {
    await invoke("chat_close", { account: c.account, jid: c.jid, draft });
  } catch (e) {
    notice(e);
  }
  const i = view.chats.indexOf(c);
  view.chats.splice(i, 1);
  forgetOlder(c);
  if (leavesView(c)) return leaveWindow();
  if (key(c) === view.active) view.active = key(view.chats[Math.min(i, view.chats.length - 1)]);
  render();
}

// ------------------------------------------------------------------ wysyłanie i stan pisania

function sendTyping(state) {
  const c = current();
  // Konferencja – tylko sieci wtyczki, która przyjmuje stan pisania.
  if (!c || (c.room && !c.room.typing) || view.typingSent === state) return;
  view.typingSent = state;
  invoke("chat_typing", { account: c.account, jid: c.jid, typing: state }).catch(() => {});
}

function stopTyping() {
  clearTimeout(view.typingTimer);
  if (view.typingSent === "composing") sendTyping("paused");
  view.typingSent = null;
}

/** Podpowiedzi wtyczki sieci w polu pisania (`protocol.suggest`, od 0.9.8): fragment po znaku (`@`, `/`, `:`, `#`)
 * idzie do wtyczki, lista wraca zdarzeniem `chat-suggestions`; strzałki wybierają, Enter/Tab wstawia, Esc zamyka. */
const suggest = { request: 0, token: null, items: [], i: 0, timer: 0, box: null };
function suggestTriggers(c) {
  const p = c && (c.room ? Hejka.roomProtocolOf(c.jid) : Hejka.protocolOf(c.jid));
  return p && p.suggest && p.suggest.length ? p.suggest : null;
}
function suggestToken(input, triggers) {
  if (input.selectionStart !== input.selectionEnd) return null;
  const pos = input.selectionStart;
  const m = /(^|\s)(\S)([^\s]{0,64})$/u.exec(input.value.slice(0, pos));
  if (!m || !triggers.includes(m[2])) return null;
  return { trigger: m[2], text: m[3], start: pos - m[2].length - m[3].length, end: pos };
}
function closeSuggest() {
  clearTimeout(suggest.timer);
  suggest.token = null;
  suggest.items = [];
  if (suggest.box) suggest.box.hidden = true;
}
function renderSuggest() {
  if (!suggest.box) {
    suggest.box = node(html`<div class="suggest-list" role="listbox"></div>`);
    document.body.append(suggest.box);
  }
  const box = suggest.box;
  if (!suggest.token || !suggest.items.length) return (box.hidden = true);
  const r = $("#input").getBoundingClientRect();
  Object.assign(box.style, { left: `${r.left}px`, bottom: `${window.innerHeight - r.top + 4}px`, width: `${r.width}px` });
  draw(suggest.items.map((it, k) => html`<div class=${k === suggest.i ? "suggest-item selected" : "suggest-item"} role="option"
    @mousedown=${(ev) => { ev.preventDefault(); applySuggest(k); }}>${it.emoji && current() ? html`<span class="suggest-emoji">${
      HejkaEmoji.node(current().account, { id: it.emoji, name: it.label.replace(/[^A-Za-z0-9_~-]/g, "") || "emoji" })}</span>` : nothing}<span class="suggest-label">${it.label}</span>${
    it.description ? html`<span class="suggest-desc dim">${it.description}</span>` : nothing}</div>`), box);
  box.hidden = false;
}
function applySuggest(k) {
  const it = suggest.items[k];
  const t = suggest.token;
  const input = $("#input");
  if (!it || !t) return closeSuggest();
  const v = input.value;
  const after = v.slice(t.end);
  const insert = it.insert + (after.startsWith(" ") ? "" : " ");
  input.value = v.slice(0, t.start) + insert + after;
  const pos = t.start + insert.length;
  input.setSelectionRange(pos, pos);
  closeSuggest();
  input.focus();
}
function askSuggest() {
  const c = current();
  const triggers = suggestTriggers(c);
  const t = triggers && suggestToken($("#input"), triggers);
  if (!t) return closeSuggest();
  suggest.token = t;
  clearTimeout(suggest.timer);
  suggest.timer = setTimeout(() => {
    suggest.request = (suggest.request + 1) % 1000000000;
    invoke("chat_suggest", { account: c.account, jid: c.jid, trigger: t.trigger, text: t.text, request: suggest.request })
      .catch(() => closeSuggest());
  }, 200);
}
listen("chat-suggestions", ({ request, items }) => {
  if (request !== suggest.request || !suggest.token) return;
  suggest.items = items || [];
  suggest.i = 0;
  renderSuggest();
});
// Klawisze listy podpowiedzi przed resztą obsługi pola (faza przechwytywania u rodzica).
$("#input").parentElement.addEventListener("keydown", (ev) => {
  if (ev.target !== $("#input") || !suggest.token || !suggest.items.length || !suggest.box || suggest.box.hidden) return;
  const n = suggest.items.length;
  if (ev.key === "ArrowDown" || ev.key === "ArrowUp") suggest.i = (suggest.i + (ev.key === "ArrowDown" ? 1 : n - 1)) % n;
  else if (ev.key === "Enter" || ev.key === "Tab") applySuggest(suggest.i);
  else if (ev.key === "Escape") closeSuggest();
  else return;
  ev.preventDefault();
  ev.stopPropagation();
  if (suggest.token) renderSuggest();
}, true);
$("#input").addEventListener("blur", () => setTimeout(closeSuggest, 150));

$("#input").addEventListener("input", () => {
  askSuggest();
  if (!$("#input").value) return stopTyping();
  sendTyping("composing");
  clearTimeout(view.typingTimer);
  view.typingTimer = setTimeout(() => sendTyping("paused"), 5000);
});

$("#input").addEventListener("keydown", (ev) => {
  const mark = { b: "**", i: "_", u: "__", s: "~~" }[(ev.ctrlKey || ev.metaKey) && !ev.altKey && !ev.shiftKey ? ev.key.toLowerCase() : ""];
  if (mark && formattingNet(current())) {
    ev.preventDefault();
    return wrapSelection(ev.currentTarget, mark);
  }
  if (ev.key === "Escape" && view.compose) {
    ev.preventDefault();
    return cancelCompose();
  }
  // Strzałka w górę w pustym polu – poprawka ostatniej wysłanej wiadomości (gdy włączone).
  if (ev.key === "ArrowUp" && !$("#input").value && chatOpt("corrections", current())) {
    const c = current();
    const own = c && !c.room && lastOwn(c);
    if (own) {
      ev.preventDefault();
      return startCompose(c, own, "edit");
    }
  }
  if (ev.key !== "Enter" || ev.isComposing) return;
  const onEnter = !view.settings || view.settings.chat.send_on_enter;
  // Enter wysyła, Shift+Enter – nowy wiersz; przy wyłączonej opcji wysyła Ctrl+Enter.
  const send = onEnter ? !ev.shiftKey && !ev.ctrlKey : ev.ctrlKey;
  if (!send) return;
  ev.preventDefault();
  sendMessage();
});

// Nowy interfejs telefonu: przycisk „Wyślij” obok pola (CSS pokazuje go tylko pod `touch-modern`); wysyła jak
// Enter, fokus zostaje w polu (klawiatura się nie chowa).
{
  const btn = node(html`<button type="button" id="touch-send" title=${tr("Wyślij")} aria-label=${tr("Wyślij")}
    @pointerdown=${(ev) => ev.preventDefault()} @click=${() => { sendMessage(); $("#input").focus(); }}>➤</button>`);
  $("#input").after(btn);
}

async function sendMessage() {
  const c = current();
  const input = $("#input");
  const body = input.value;
  // Filtry wtyczek mogą chwilę potrwać – drugi Enter w tym czasie nie wysyła drugi raz.
  if (!c || !body.trim() || view.sending) return;
  clearTimeout(view.typingTimer);
  const compose = view.compose;
  view.sending = true;
  try {
    if (compose && compose.mode === "edit") {
      const line = await invoke("chat_correct", { account: c.account, jid: c.jid, line: compose.line, body });
      cancelCompose();
      return replaceLine(c, line);
    }
    const reply = compose && compose.mode === "reply" ? compose.line : null;
    const line = await invoke("chat_send", { account: c.account, jid: c.jid, body, reply });
    view.typingSent = "active";
    if (input.value === body) input.value = "";
    if (compose) cancelCompose();
    // W pokoju wiersz przychodzi z kopią wiadomości odesłaną przez pokój.
    if (line) appendLine(c, line);
  } catch (e) {
    notice(e);
  } finally {
    view.sending = false;
  }
}

function appendLine(c, line) {
  if (c.lines.some((l) => l.id === line.id)) return;
  const prev = c.lines[c.lines.length - 1];
  c.lines.push(line);
  // Limit karty z programu – większy po przejściu do dawnej cytowanej wiadomości.
  const most = c.max_lines || 500;
  if (c.lines.length > most) c.lines.shift();
  if (key(c) === view.active) {
    const box = $("#messages");
    // Plik i jego odnośnik (para – `mediaPairs`): cały widok od nowa, żeby powstał jeden dymek.
    // Kolejny obrazek tej samej osoby – do galerii poprzedniego dymka.
    if (prev && ((mediaOf(line) && linkOf(prev)) || (linkOf(line) && mediaOf(prev)) || groupsWith(c, prev, line))) {
      if (!line.incoming) stickToEnd = true;
      refreshMessages();
      renderStatus();
      return;
    }
    box.querySelector(".empty-chat")?.remove();
    const sending = box.querySelector(".sending-box");
    const day = dayNode(line, prev);
    if (day) box.append(day);
    box.append(lineNode(c, line, prev));
    if (sending) box.append(sending); // dymki wysyłanych plików zostają na końcu
    while (box.children.length > most) box.firstElementChild.remove();
    // Własna wiadomość zawsze przewija na dół; przychodząca – tylko gdy widok był przy dole.
    if (!line.incoming) stickToEnd = true;
    if (stickToEnd) scrollToEnd();
    renderStatus();
  }
}

// ------------------------------------------------------------------ pasek narzędzi i lista zakładek

document.addEventListener("click", (ev) => {
  const b = ev.target.closest("[data-tool]");
  if (!b) return;
  const c = current();
  if (b.dataset.tool === "file" && c) $("#file-pick").click();
  if (b.dataset.tool === "photo" && c) sendPhoto(c);
  if (b.dataset.tool === "voice" && c) toggleVoice(c);
  if (b.dataset.tool === "occupants") {
    // Telefon – panel nad rozmową; komputer (nowy widok) – kolumna obok rozmowy zwijana tym przyciskiem.
    if (document.documentElement.classList.contains("mobile")) showOccupants(!occupantsOpen());
    else document.body.classList.toggle("occupants-hidden");
  }
  if (b.dataset.tool === "find" && c) openFind();
  if (b.dataset.tool === "vcard" && c) invoke("open_vcard", { account: c.account, jid: c.jid.split("/")[0] }).catch(notice);
  if (b.dataset.tool === "invite" && c && c.room) inviteToRoom(c);
  if (b.dataset.tool === "more" && c) {
    ev.stopPropagation();
    const r = b.getBoundingClientRect();
    moreMenu(c, r.right, r.bottom);
  }
  if (b.dataset.tool === "voice-cancel") stopVoice(false);
  if (b.dataset.tool === "voice-stop") stopVoice(true);
  if (b.dataset.tool === "voice-send-now") stopVoice(true, true);
  if (b.dataset.tool === "voice-send") sendVoiceDraft();
  if (b.dataset.tool === "voice-discard") closeVoiceDraft();
  if (b.dataset.tool === "omemo" && c) toggleOmemo(c);
  if (b.dataset.tool === "lock" && c) invoke("chat_encryption_open", { account: c.account, jid: c.jid }).catch(notice);
  if (b.dataset.tool === "attention" && c) {
    invoke("chat_attention", { account: c.account, jid: c.jid })
      .then((line) => appendLine(c, line))
      .catch(notice);
  }
  if ((b.dataset.tool === "call" || b.dataset.tool === "call-video") && c) {
    ev.stopPropagation();
    const video = b.dataset.tool === "call-video";
    if (groupCalls(c)) startGroupCall(c, video);
    else startCall(c, video, b.getBoundingClientRect());
  }
  if (b.dataset.tool === "history" && c) {
    invoke("open_archive", { account: c.account, jid: c.jid }).catch(notice);
  }
  if (b.dataset.tool === "room") {
    ev.stopPropagation();
    const r = b.getBoundingClientRect();
    // Przycisk w nagłówku – menu pod nim, na pasku narzędzi – nad nim.
    roomMenu(r.left, b.closest("#conv-head") ? r.bottom : r.top - 4 - 22 * 6);
  }
  if (b.dataset.tool === "emots") {
    ev.stopPropagation();
    toggleEmoticonPicker();
  }
  if (b.dataset.tool === "clear" && c) {
    $("#messages").replaceChildren();
    c.lines = [];
  }
});

$("#tab-list").addEventListener("click", async (ev) => {
  ev.stopPropagation();
  const r = ev.currentTarget.getBoundingClientRect();
  let closed = [];
  try {
    closed = await invoke("closed_tabs_list");
  } catch (_) { /* bez listy */ }
  // Wzór: panel zasobnika „Ostatnio zamknięte zakładki” – tu w menu listy zakładek.
  const items = [
    ...view.chats.map((c) => ({ label: c.name, checked: key(c) === view.active, action: () => activate(key(c)) })),
    null,
    { label: tr("Ostatnio zamknięte zakładki"), disabled: !closed.length, sub: closed.map((t) => ({
      label: t.room ? tr("{name} (pokój)", { name: t.name }) : t.name,
      action: () => invoke("recent_open", { account: t.account, jid: t.jid, room: t.room }).catch(notice),
    })) },
  ];
  // Telefon: odpowiedniki skrótów Ctrl+F i Ctrl+W (klawiatury zwykle nie ma).
  const c = current();
  if (document.documentElement.classList.contains("mobile") && c) {
    items.push(null,
      { label: tr("Znajdź w rozmowie…"), icon: "search", action: () => openFind() },
      { label: tr("Zamknij zakładkę"), icon: "close", action: () => closeTab(c) });
  }
  popup(items, r.left, r.top - 4 - 22 * items.length);
});

document.addEventListener("keydown", (ev) => {
  if (ev.ctrlKey && ev.key === "Tab" && view.chats.length > 1) {
    ev.preventDefault();
    const i = view.chats.findIndex((c) => key(c) === view.active);
    const n = (i + (ev.shiftKey ? -1 : 1) + view.chats.length) % view.chats.length;
    activate(key(view.chats[n]));
  } else if (ev.ctrlKey && ev.key.toLowerCase() === "w") {
    ev.preventDefault();
    const c = current();
    if (c) closeTab(c);
  }
});

// ------------------------------------------------------------------ wybór emotki
// Warstwa „Wybierz emotkę…” na polu wpisywania (wzór: okno wyboru emotek 362×208): zakładka
// na każdy włączony zestaw, kliknięcie wstawia pierwszy wyzwalacz i zamyka warstwę. Ponad wzór
// (etap 12d): opcja „emoticons.insert” – zamiast wyzwalacza znak emoji (emotki ze znakiem; „auto” –
// znak na telefonie, kod na komputerze jak wzór).

let pickerSet = 0;
let pickerTab = "emots"; // ostatnio otwarta zakładka: „emots”, „stickers” albo „gifs”
async function toggleEmoticonPicker() {
  const old = $("#emots");
  if (old) return old.remove();
  const e = await Hejka.emoticons();
  if ($("#emots")) return; // drugie kliknięcie w czasie wczytywania
  // Własne emoji sieci wtyczki (serwer otwartego kanału pierwszy) – zakładki za zestawami; wstawiają `:nazwa:`.
  const c = current();
  const netSets = () => (c && netDomain(c) ? HejkaEmoji.setsOf(c.account, spaceOf[c.account]).filter((s) => s.items.length) : []);
  const count = () => e.sets.length + netSets().length;
  const stickers = () => (c ? HejkaStickers.setsOf(c.account, spaceOf[c.account]) : []);
  const gifs = () => Boolean(c && HejkaGifs.of(c.account));
  if (!count() && !stickers().length && !gifs()) return notice(tr("Nie ma włączonych zestawów emotikon (Ustawienia → Emotikony)."));
  const asChar = e.insert === "char" || (e.insert !== "code" && document.documentElement.classList.contains("mobile"));
  const layer = node(html`<div id="emots" role="dialog" aria-label=${tr("Wybierz emotkę")} @click=${(ev) => ev.stopPropagation()}></div>`);
  const ownGrid = (set) => set.items.map((item) => html`<button type="button"
      title=${item.codes.join("  ")} @click=${() => insertCode(asChar && item.text ? item.text : item.codes[0])}>${
      emoticonNode(item.codes[0], item)}</button>`);
  const netGrid = (set) => set.items.map((item) => html`<button type="button" class="emots-net"
      title=${`:${item.name}:`} @click=${() => insertCode(`:${item.name}:`)}>${HejkaEmoji.node(c.account, item, true)}</button>`);
  const stickerPanel = c && HejkaStickers.panel(c.account, spaceOf[c.account], {
    pick: (id) => sendSticker(c, id),
    menu: (id, ev) => {
      const item = HejkaStickers.favoriteItem(c.account, id, notice);
      if (item) popup([item], ev.clientX, ev.clientY);
    },
    redraw: () => fill(),
  });
  const gifPanel = c && HejkaGifs.panel(c.account, {
    pick: (gif) => sendPicked(c, (reply) => invoke("chat_send", { account: c.account, jid: c.jid, body: gif.url, reply })),
    menu: (item, ev) => popup([item], ev.clientX, ev.clientY),
    redraw: () => { if (layer.isConnected && pickerTab === "gifs") fill(); },
    alive: () => layer.isConnected,
    notice,
  });
  const mode = ([name, text]) => html`<button type="button" class=${pickerTab === name ? "active" : nothing}
    aria-pressed=${String(pickerTab === name)} @click=${() => { pickerTab = name; fill(); }}>${text}</button>`;
  const fill = () => {
    const tabs = [count() && ["emots", tr("Emotki")], stickers().length && ["stickers", tr("Naklejki")], gifs() && ["gifs", tr("GIF-y")]].filter(Boolean);
    if (!tabs.length) return layer.remove();
    if (!tabs.some(([name]) => name === pickerTab)) pickerTab = tabs[0][0];
    // Stała wysokość przy kilku zakładkach – inaczej przyciski uciekałyby spod wskaźnika.
    layer.classList.toggle("with-stickers", tabs.length > 1 || pickerTab !== "emots");
    const modes = tabs.length > 1 ? html`<div class="emots-tabs emots-modes">${tabs.map(mode)}</div>` : nothing;
    if (pickerTab !== "emots") {
      return draw(html`${modes}${Lit.keyed(pickerTab, pickerTab === "gifs" ? gifPanel() : stickerPanel())}`, layer);
    }
    const net = netSets();
    pickerSet = Math.min(pickerSet, count() - 1);
    const own = e.sets[pickerSet];
    const set = own || net[pickerSet - e.sets.length];
    draw(html`${modes}<div class="emots-tabs"><span>${tr("Zestawy:")}</span>${[...e.sets, ...net].map((s, i) => html`<button type="button"
      class=${i === pickerSet ? "active" : nothing} @click=${() => { pickerSet = i; fill(); }}>${s.name || tr("Emoji sieci")}</button>`)}</div>
    ${Lit.keyed(own ? pickerSet : `net ${set.set}`, html`<div class="emots-grid">${own ? ownGrid(own) : netGrid(set)}</div>`)}`, layer);
  };
  // Zestawy sieci wczytały się (albo zmieniły) przy otwartej warstwie.
  const refill = () => (layer.isConnected ? fill() : document.removeEventListener("hejka-emoji", refill));
  document.addEventListener("hejka-emoji", refill);
  const restick = () => (layer.isConnected ? fill() : document.removeEventListener("hejka-stickers", restick));
  document.addEventListener("hejka-stickers", restick);
  const regif = () => (layer.isConnected ? fill() : document.removeEventListener("hejka-gifs", regif));
  document.addEventListener("hejka-gifs", regif);
  fill();
  const r = $("#input").getBoundingClientRect();
  layer.style.left = "0px";
  layer.style.width = `${innerWidth}px`;
  // Nowy interfejs telefonu (etap 12d M3.6): panel nad polem pisania, nie na nim – widać, co się wstawia.
  const modern = document.documentElement.classList.contains("touch-modern");
  layer.style.bottom = `${innerHeight - (modern ? r.top : r.bottom)}px`;
  document.body.append(layer);
}

const sendSticker = (c, id) => sendPicked(c, async (reply) => {
  const line = await invoke("sticker_send", { account: c.account, jid: c.jid, id, reply });
  HejkaStickers.record(c.account, id);
  return line;
});
/** Wysyła naklejkę albo GIF z okna wyboru – od razu, także jako odpowiedź; tekst w polu pisania zostaje.
 *  `send(odpowiedź)` – wysłanie, daje wiersz rozmowy. */
async function sendPicked(c, send) {
  if (view.sending) return;
  const compose = view.compose;
  if (compose && compose.mode === "edit") return notice(tr("Najpierw dokończ albo anuluj poprawianie wiadomości."));
  view.sending = true;
  $("#emots")?.remove();
  try {
    const line = await send(compose ? compose.line : null);
    if (compose && view.compose === compose) cancelCompose();
    if (line) appendLine(c, line);
  } catch (e) {
    notice(e);
  } finally {
    view.sending = false;
  }
}

function insertCode(code) {
  const input = $("#input");
  const { selectionStart: a, selectionEnd: b, value } = input;
  const before = value.slice(0, a);
  const text = (before && !/\s$/.test(before) ? " " : "") + code + " ";
  input.value = before + text + value.slice(b);
  input.selectionStart = input.selectionEnd = a + text.length;
  // Nowy interfejs telefonu: panel zostaje (kilka emotek po kolei), bez fokusu – klawiatura nie zasłania panelu;
  // zdarzenie pola jak przy pisaniu (stan „pisze…”).
  if (document.documentElement.classList.contains("touch-modern")) {
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return;
  }
  $("#emots")?.remove();
  input.focus();
}

// Kliknięcie poza warstwą ją zamyka (nie to, które ją otwiera – obietnica w toggleEmoticonPicker
// może się rozwiązać między nasłuchami tego samego kliknięcia).
document.addEventListener("click", (ev) => {
  if (!ev.target.closest("#emots, [data-tool=emots]")) $("#emots")?.remove();
});
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape") $("#emots")?.remove(); });

// ------------------------------------------------------------------ zdarzenia rdzenia

listen("chat-line", async ({ account, jid, line }) => {
  let c = view.chats.find((x) => x.account === account && x.jid === jid);
  if (!c) {
    await load();
    c = view.chats.find((x) => x.account === account && x.jid === jid);
    if (!view.active && c) activate(key(c));
    return;
  }
  appendLine(c, line);
  if (line.incoming) {
    c.typing = null;
    if (c.room && !line.system && !line.history) setTypist(key(c), line.resource, false);
    if (!line.system && !!c.no_reply !== !!line.no_reply) {
      c.no_reply = !!line.no_reply;
      if (c.no_reply) c.stranger = false;
      if (c === current()) {
        renderRoom();
        renderStranger();
      }
    }
    if (key(c) === view.active && document.hasFocus()) invoke("chat_read", { account, jid }).catch(() => {});
    else {
      if (!c.first_unread && !line.history) c.first_unread = line.id;
      // Następne pliki tej samej wiadomości (bez własnego identyfikatora, ciche) – już policzone.
      const more = line.silent && !line.has_id && isMediaMark(line.body);
      // Pokój: licznik tylko ze wzmianką pseudonimu, reszta – sam znak „nowe”. Zaległy obrazek – nic.
      if (!c.room ? !more : mentions(line.body, c.room.nick)) c.unread += 1;
      else if (c.room && !(line.history && isMediaMark(line.body))) c.fresh = true;
    }
    renderTabs();
    renderStatus();
  }
});

// Wiersz zmieniony: poprawiony, wycofany, reakcje.
listen("chat-line-changed", ({ account, jid, line }) => {
  const c = view.chats.find((x) => x.account === account && x.jid === jid);
  if (c) replaceLine(c, line);
});

// Wiersze usunięte u siebie albo po terminie (sieć wtyczki, od 0.9.34).
const mergeSoon = new Map(); // seria wierszy historii – jedno odświeżenie karty
listen("chat-lines-merged", ({ account, jid }) => {
  const k = key({ account, jid });
  if (mergeSoon.has(k)) return;
  mergeSoon.set(k, setTimeout(() => { mergeSoon.delete(k); mergeLines(k); }, 100));
});
listen("chat-lines-removed", ({ account, jid, lines }) => {
  const c = view.chats.find((x) => x.account === account && x.jid === jid);
  if (!c) return;
  const gone = new Set(lines);
  const first = c.lines.findIndex((l) => l.id === firstRows.get(key(c)));
  const rest = c.lines.slice(Math.max(0, first)).find((l) => !gone.has(l.id));
  if (c.first_unread && gone.has(c.first_unread)) {
    const at = c.lines.findIndex((l) => l.id === c.first_unread);
    c.first_unread = (c.lines.slice(at).find((l) => !gone.has(l.id) && !l.system) || { id: 0 }).id;
  }
  c.lines = c.lines.filter((l) => !gone.has(l.id));
  if (firstRows.has(key(c))) {
    if (rest) firstRows.set(key(c), rest.id);
    else firstRows.delete(key(c));
  }
  if (key(c) !== view.active) return;
  if (view.compose && gone.has(view.compose.line)) cancelCompose();
  refreshMessages();
});

// Rozmówca potwierdził doręczenie wysłanej wiadomości (XEP-0184) – klasa „delivered” wiersza.
listen("chat-delivered", ({ account, jid, line }) => markLines(account, jid, [line], "delivered"));
// Rozmówca przeczytał (XEP-0333) – jedno zdarzenie dla wszystkich wierszy objętych znacznikiem.
listen("chat-displayed", ({ account, jid, lines }) => markLines(account, jid, lines, "displayed"));

listen("chat-state", ({ account, jid, state }) => {
  const c = view.chats.find((x) => x.account === account && x.jid === jid);
  if (!c) return;
  c.typing = state;
  if (key(c) === view.active) renderStatus();
});

// Rozmówca prosi o uwagę: zakładka na wierzch i krótkie trzęsienie okna.
listen("chat-attention", async ({ account, jid }) => {
  if (!view.chats.some((x) => x.account === account && x.jid === jid)) await load();
  activate(`${account}|${jid}`);
  document.body.classList.remove("shake");
  void document.body.offsetWidth; // ponowne uruchomienie animacji
  document.body.classList.add("shake");
  setTimeout(() => document.body.classList.remove("shake"), 700);
});

// Karty zmienione przez wtyczkę (API 2): nowa karta bez wybierania, zamknięta karta.
listen("chat-tabs-changed", load);
listen("chat-tab-closed", ({ account, jid }) => {
  const c = view.chats.find((x) => x.account === account && x.jid === jid);
  if (!c) return;
  if (key(c) === view.active) stopTyping();
  const i = view.chats.indexOf(c);
  view.chats.splice(i, 1);
  forgetOlder(c);
  if (leavesView(c)) return leaveWindow();
  if (key(c) === view.active) view.active = key(view.chats[Math.min(i, view.chats.length - 1)]);
  render();
});

listen("chat-focus", async ({ account, jid }) => {
  await load();
  activate(`${account}|${jid}`);
  roomLinkOpened(`${account}|${jid}`);
});

/** Częste zdarzenia: pierwsze od razu, następne razem najwcześniej `ms` po poprzednim przebiegu (bez nakładania). */
function coalesce(fn, ms) {
  let busy = false;
  let again = false;
  return async function run() {
    if (busy) {
      again = true;
      return;
    }
    busy = true;
    try {
      await fn();
    } catch (_) {
      /* okno zamykane */
    }
    setTimeout(() => {
      busy = false;
      if (!again) return;
      again = false;
      run();
    }, ms);
  };
}

// Nazwy i stany rozmówców – bez wierszy (`chat_heads`).
listen("roster-changed", coalesce(async () => {
  const heads = new Map((await invoke("chat_heads")).map((x) => [key(x), x]));
  for (const c of view.chats) {
    const f = heads.get(key(c));
    if (f) Object.assign(c, { name: f.name, availability: f.availability, status: f.status });
  }
  renderTabs();
  renderStatus();
}, 200));

/** Pokoje ze zmianą czekającą na pobranie (`konto|adres` → adres pokoju). */
const roomsChanged = new Map();
const updateRooms = coalesce(async () => {
  const list = [...roomsChanged.values()];
  roomsChanged.clear();
  await Promise.all(list.map(updateRoom));
}, 150);
async function updateRoom({ account, room }) {
  const f = await invoke("room_state", { account, room });
  if (!f) return;
  const c = view.chats.find((x) => x.account === account && x.jid === room);
  if (!c) return load();
  const was = c.room || {};
  const features = ["omemo", "history", "changes"].some((x) => was[x] !== f.room[x]);
  Object.assign(c, { name: f.name, room: f.room });
  renderTabs();
  if (key(c) !== view.active) return;
  renderRoom();
  renderStatus();
  pluginToolsFor(c); // własna rola mogła się zmienić
  // Możliwości pokoju przychodzą po wejściu: kłódka i „☺+” przy pokazanych już wiadomościach.
  if (features) { renderOmemo(c); refreshMessages(); }
}
listen("room-changed", ({ account, room }) => {
  roomsChanged.set(`${account}|${room}`, { account, room });
  updateRooms();
});

async function rerender() {
  await Hejka.emoticons();
  refreshMessages();
  renderStatus();
}

listen("settings-changed", async () => {
  try {
    view.settings = await invoke("settings_get");
  } catch (_) { /* bez zmian */ }
  applyChatFont();
  renderRoom();
  rerender();
});
applyConv();
listen("addons-changed", rerender);

window.addEventListener("focus", () => {
  const c = current();
  if (c && (c.unread || c.fresh || !c.seen)) activate(key(c));
});

/** Treść z adresu xmpp:?message – do pola wpisywania (nie wysyła), gdy pole jest puste. */
async function takePrefill() {
  let p = null;
  try {
    p = await invoke("chat_prefill_take");
  } catch (_) {
    return;
  }
  if (!p) return;
  await load();
  activate(`${p.account}|${p.jid}`);
  const input = $("#input");
  // Wtyczka (insert-text) dopisuje do tekstu; adres xmpp: wpisuje tylko w puste pole.
  if (!p.body) { /* same pliki */ } else if (p.append) input.value = input.value.trim() ? `${input.value.replace(/\s+$/, "")} ${p.body}` : p.body;
  else if (!input.value.trim()) input.value = p.body;
  input.focus();
  // Pliki udostępnione z innej aplikacji (Android) – jak z wyboru pliku.
  if (Array.isArray(p.files) && p.files.length && current()) deliver(current(), p.files);
}
listen("chat-prefill", takePrefill);

// Przyciski wtyczek na pasku narzędzi (polecenia z opisu wtyczki; napisy tylko jako tekst). API 3: ikona
// z paczki wtyczki, polecenia z tym samym `group` – jeden przycisk z menu; polecenia miejsca „text” – w menu
// pola pisania i wiadomości (pluginTextItems).
function runPlugin(c, extra = {}) {
  if (extra.space) {
    invoke("plugin_command", { id: c.plugin, command: c.id, account: extra.space.account, space: extra.space.id }).catch(notice);
    return;
  }
  const cur = extra.chat || current(); // `chat` – inna rozmowa niż bieżąca (menu kanału w szufladzie)
  if (!cur) return;
  invoke("plugin_command", { id: c.plugin, command: c.id, account: cur.account, jid: cur.jid,
    contacts: null, text: extra.text ?? null, line: extra.line ?? null, participant: extra.participant ?? null }).catch(notice);
}
/** Domena sieci z wtyczki rozmowy albo konferencji `c` (null – Jabber). */
function netDomain(c) {
  const p = c && (c.room ? Hejka.roomProtocolOf(c.jid) : Hejka.protocolOf(c.jid));
  return p ? p.domain : null;
}
/** Polecenia wtyczki sieci (`domain`) – tylko w jej rozmowach i konferencjach; reszta – wszędzie. */
const forChat = (cmd, c) => (!cmd.domain || cmd.domain === netDomain(c)) && roleAllows(cmd.roles, c);
/** Od 0.9.34: polecenie dla roli (`command_roles`) – tylko przy takiej własnej roli w konferencji; rdzeń sprawdza ją drugi raz. */
function roleAllows(roles, c) {
  if (!roles || !roles.length) return true;
  const me = c && c.room && c.room.occupants && c.room.occupants[c.room.nick];
  return Boolean(me && roles.includes(me.affiliation));
}
/** API 3 (0.9.6): polecenia wtyczki sieci z menu wiadomości (`message`) dla wiersza `line`. */
function pluginMessageItems(c, line) {
  const list = pluginCommands.filter((x) => x.place === "message" && forChat(x, c));
  return list.length ? [null, ...pluginMenuItems(list, { line: line.id })] : [];
}
/** Przyciski wtyczek na pasku – polecenia sieci tylko w jej oknach. */
function pluginToolsFor(c) {
  document.querySelectorAll("#toolbar .plugin-tool[data-domain]").forEach((b) => {
    b.hidden = b.dataset.domain !== netDomain(c) || !b.hejkaRoles.some((r) => roleAllows(r, c));
  });
}
/** Pozycje menu z poleceń wtyczek; grupy (`group`) – podmenu. */
function pluginMenuItems(list, extra) {
  const out = [];
  const groups = new Map();
  for (const c of list) {
    const it = { label: c.label, img: c.icon || null, icon: c.set_icon || undefined, title: c.plugin_name, domain: c.domain || null, roles: c.roles, action: () => runPlugin(c, extra) };
    if (!c.group) {
      out.push(it);
      continue;
    }
    const k = `${c.plugin}\n${c.group}`;
    if (!groups.has(k)) {
      // Ikona grupy – pierwsza ikona z zestawu programu wśród jej poleceń (przycisk jak wbudowane narzędzia).
      const g = { label: c.group, title: c.plugin_name, domain: c.domain || null, icon: undefined, sub: [] };
      groups.set(k, g);
      out.push(g);
    }
    const g = groups.get(k);
    if (!g.icon && it.icon) g.icon = it.icon;
    g.sub.push(it);
  }
  return out;
}
/** API 3: polecenia wtyczek miejsca „text” dla tekstu (zaznaczenie albo treść); bez poleceń – []. */
function pluginTextItems(text) {
  const list = pluginCommands.filter((c) => c.place === "text");
  if (!list.length || !current()) return [];
  const t = String(text || "").trim();
  if (!t) return [];
  return [null, ...pluginMenuItems(list, { text: t })];
}
async function loadPluginTools() {
  try {
    pluginCommands = await invoke("plugin_ui");
  } catch (_) {
    pluginCommands = [];
  }
  const list = pluginCommands.filter((c) => c.place === "chat");
  document.querySelectorAll("#toolbar .plugin-tool").forEach((b) => b.remove());
  // Bez zatrzymania kliknięcie dochodzi do `document`, który zamyka menu zaraz po otwarciu (common.js).
  const open = (ev, it) => {
    ev.stopPropagation();
    const r = ev.currentTarget.getBoundingClientRect();
    popup(it.sub.filter((x) => roleAllows(x.roles, current())), r.left, r.bottom);
  };
  // Pasek ma też stałe przyciski z HTML – polecenia wtyczek są dokładane jako gotowe elementy.
  $("#toolbar").append(...pluginMenuItems(list, {}).map((it) => node(html`<button type="button"
    class=${`plugin-tool${it.sub ? " has-menu" : ""}`} title=${it.sub ? `${it.label} – ${it.title}` : it.title}
    data-domain=${it.domain || nothing} .hejkaRoles=${it.sub ? it.sub.map((x) => x.roles) : [it.roles]}
    data-icon=${it.icon || nothing} @click=${(ev) => (it.sub ? open(ev, it) : it.action())}>${
    it.sub ? `${it.label} ▾` : html`${it.img ? html`<img class="plugin-tool-img" src=${Hejka.iconUrl(it.img)} alt="">` : nothing}${it.label}`}</button>`)));
  pluginToolsFor(current());
}
// Znaczki wtyczek przy kartach (API 3, tab-badge): krótki tekst albo ikona z paczki wtyczki.
let badges = [];
function tabBadges(c) {
  return badges.filter((b) => b.account === c.account && b.jid === c.jid).map((b) => Lit.html`<span class="tab-badge"
    title=${tr("Wtyczka „{plugin}”", { plugin: b.plugin })}>${b.icon ? Lit.html`<img src=${Hejka.iconUrl(b.icon)} alt="">` : b.text}</span>`);
}
async function loadBadges() {
  try {
    badges = await invoke("plugin_tab_badges");
  } catch (_) {
    badges = [];
  }
  renderTabs();
}
function pluginsUi() {
  loadPluginTools();
  loadBadges();
}
listen("plugins-changed", pluginsUi);
document.addEventListener("hejka-addon-icons", pluginsUi);
// Własne odnośniki wtyczek (API 3, plugin.links) – wiersze rozmowy od nowa.
document.addEventListener("hejka-plugin-links", () => refreshMessages());
// Zestawy emoji sieci wczytane albo zmienione – `:nazwa:` we własnych wierszach.
document.addEventListener("hejka-emoji", () => refreshMessages());
listen("plugins-ui-changed", pluginsUi);
pluginsUi();

// Szkielet okna ze skórki (wzór: Message/body.htm i układ okna rozmowy) – miejsca to elementy programu.
// Pasek odpowiedzi, podgląd nagrania i „Wyślij” telefonu – nieobowiązkowe, przy polu wpisywania; nie mogą
// zostać w #bottom, bo pusty pojemnik znika tylko bez elementów (inaczej wolne 120 px pod paskiem stanu).
// Każdy element #bottom musi być miejscem – pilnuje test `skeleton_containers_hold_only_slots` (hejka-theme).
Hejka.defineSkeleton("chat-body", {
  notices: $("#notices"), head: $("#conv-head"), topic: $("#room-head"), messages: $("#middle"), tabs: $("#tabs"),
  compose: $("#compose-note"), voice: $("#voice-preview"), input: $("#input"), send: $("#touch-send"),
  toolbar: $("#toolbar"), chatbar: $("#chatbar"),
}, { head: { before: "topic" }, compose: { before: "input" }, voice: { before: "input" }, send: "input" });
Hejka.onTemplates(() => {
  refreshMessages();
  renderRoom();
});

const started = Hejka.emoticons().then(load).then(() => { autoFocus(); takePrefill(); takeGoto(); loadSending(); });
// Telefon: strona wczytana zawczasu w ukrytej ramce (views.js, `prewarmChat`) – przy otwarciu widoku
// rozmowy dociąga rozmowy z rdzenia (zdarzenia rozmów rdzeń wysyła tylko do otwartego widoku).
// Otwierana rozmowa jest ostatnia (pokoje otwarte w tle są przed nią) – wybór z wczytania zawczasu nie obowiązuje.
window.hejkaViewShown = () => started.then(() => { view.active = null; return load(); }).then(() => { autoFocus(); takePrefill(); takeGoto(); });

// Pasek narzędzi w wąskim oknie: gdy przyciski z napisami (skórka z napisami) się nie mieszczą, zostają same
// ikony – żaden przycisk nie jest ucięty (pełna nazwa w podpowiedzi).
(() => {
  const bar = $("#toolbar");
  if (!bar || typeof ResizeObserver !== "function") return;
  const fit = () => {
    bar.classList.remove("tight");
    if (bar.scrollWidth > bar.clientWidth + 1) bar.classList.add("tight");
  };
  new ResizeObserver(fit).observe(bar);
  // Nagłówek rozmowy tak samo: gdy na nazwę zostaje za mało miejsca, przyciski są bez napisów.
  const head = $("#conv-head");
  const fitHead = () => {
    head.classList.remove("tight");
    if (head.scrollWidth > head.clientWidth + 1 || $("#conv-info").clientWidth < 160) head.classList.add("tight");
  };
  new ResizeObserver(fitHead).observe(head);
  new MutationObserver(fitHead).observe($("#conv-actions"), { subtree: true, attributes: true, attributeFilter: ["hidden"] });
  new MutationObserver(fit).observe(bar, { subtree: true, attributes: true, attributeFilter: ["hidden"], childList: true });
})();

/**
 * Rozmowa głosowa/wideo z paska rozmowy: rozmowa z wybranym zasobem („kontakt/zasób”) – na ten zasób; z kontaktem
 * przy kilku dostępnych zasobach – menu przy przycisku: „Wszystkie urządzenia” (dzwonią wszystkie) albo jedno.
 */
async function startCall(c, video, r) {
  const call = (jid) => invoke("call_start", { account: c.account, jid, video }).catch(notice);
  if (c.jid.includes("/") || Hejka.protocolOf(c.jid)) return call(c.jid);
  const t = await invoke("contact_chat_targets", { account: c.account, jid: c.jid }).catch(() => null);
  const res = (t && t.resources) || [];
  if (res.length < 2) return call(c.jid);
  popup([
    { label: tr("Wszystkie urządzenia"), icon: video ? "call-video" : "call", bold: true, action: () => call(c.jid) },
    null,
    ...res.slice(0, 20).map((x) => ({ label: x.resource, state: x.availability, action: () => call(`${c.jid}/${x.resource}`) })),
  ], r.left, r.bottom, { head: { jid: c.jid, name: video ? tr("Rozmowa wideo – urządzenie") : tr("Rozmowa głosowa – urządzenie") } });
}
