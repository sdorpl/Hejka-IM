// Szuflada rozmów nowego interfejsu telefonu (etap 12d M4, decyzja użytkownika 2026-12-22): szybkie przechodzenie
// między rozmowami wszystkich sieci. Na szynie „Wszystkie rozmowy” i przestrzenie kont z drzewem kanałów; obok –
// wspólna lista (nieprzeczytane, ostatnie) albo drzewo wybranej przestrzeni (`renderTree`, chat.js). Bez konta
// z drzewem kanałów – sama lista, bez szyny. Ładowany przed chat.js (które go woła przy pierwszym
// rysowaniu); stan i części wspólne z chat.js – tylko wewnątrz funkcji.
"use strict";

/** Kanały z drzewa na wspólnej liście: true – otwarte i niedawne, false – tylko ze wzmianką. */
const DRAWER_CHANNELS = true;
/** Najwięcej rozmów w „Ostatnie” (otwarte karty – zawsze). */
const DRAWER_RECENT = 30;
/** Najwięcej nieotwartych kanałów ze wzmianką w „Nieprzeczytane” – reszta po dotknięciu „Pozostałe wzmianki”. */
const DRAWER_MENTIONS = 4;
let drawerMentions = false;

/** Szuflada pokazuje wspólną listę (inaczej – drzewo konta `contextAccount`). */
let drawerAll = true;
/** Ostatnie rozmowy z rdzenia (`recent_list`). */
let recents = [];
/** Co ostatnio narysowano – po zmianie lista zaczyna się od góry. */
let drawerShown = "";

const lowJid = (jid) => jid.toLowerCase();
const rowKey = (account, jid) => `${account}|${lowJid(jid)}`;
const treeAccounts = () => Object.keys(view.ownJids).map(Number).filter((a) => (trees[a] || []).length > 0);
const accountNet = (a) => { const p = Hejka.protocolOf(view.ownJids[a] || ""); return p ? p.name : "XMPP"; };

/** Pobranie ostatnich rozmów; zmiany w trakcie pobierania – jeszcze jeden raz po nim. */
let recentsBusy = false;
let recentsAgain = false;
async function loadRecents() {
  if (!isMobile() || !Hejka.touch.modern()) return;
  if (recentsBusy) { recentsAgain = true; return; }
  recentsBusy = true;
  try {
    do {
      recentsAgain = false;
      recents = (await invoke("recent_list")) || [];
    } while (recentsAgain);
  } catch (_) {
    // Zostaje poprzednia lista; następna zmiana pobierze nową.
  } finally {
    recentsBusy = false;
  }
  drawerBadge();
  renderContext();
}

/** Otwarcie: w kanale z drzewa – drzewo jego przestrzeni, wszędzie indziej – wspólna lista. */
function drawerStart() {
  if (!Hejka.touch.modern()) return;
  drawerShown = "";
  drawerMentions = false;
  const c = current();
  const tree = (c && c.room && trees[c.account]) || [];
  const id = c ? lowJid(c.jid.split("@")[0]) : "";
  const node = tree.find((n) => lowJid(n.id) === id);
  drawerAll = !node;
  if (node) {
    const space = spaceAbove(new Map(tree.map((n) => [n.id, n])), node.id);
    if (space) spaceOf[c.account] = space.id;
  }
  loadRecents();
}

/** Wiersze wspólnej listy: ostatnie rozmowy, otwarte karty i kanały ze wzmianką. */
function drawerRows() {
  const nodes = new Map();
  for (const a of treeAccounts()) {
    const byId = new Map(trees[a].map((n) => [n.id, n]));
    for (const n of trees[a]) {
      if (["channel", "forum", "thread"].includes(n.kind)) nodes.set(rowKey(a, nodeRoom(a, n)), { n, space: spaceAbove(byId, n.id) });
    }
  }
  const nets = Object.keys(view.ownJids).map(accountNet);
  const many = (net) => nets.filter((x) => x === net).length > 1;
  const open = new Map(view.chats.map((c) => [rowKey(c.account, c.jid), c]));
  const rows = new Map();
  const add = (r) => {
    const k = rowKey(r.account, r.jid);
    if (rows.has(k)) return;
    const chat = open.get(k);
    const at = nodes.get(k);
    const mentions = at ? at.n.mentions : 0;
    const active = Boolean(chat && key(chat) === view.active);
    // Wyciszony kanał – tylko gdy jest otwarty; w wersji bez kanałów – sam kanał ze wzmianką.
    if (at && !active && ((at.n.muted && !chat) || (!DRAWER_CHANNELS && !mentions))) return;
    const net = accountNet(r.account);
    const own = view.ownJids[r.account] || "";
    rows.set(k, { ...r, key: k, chat, active, node: at && at.n, mention: mentions > 0,
      name: at ? at.n.name : chat ? tabName(chat) : r.name,
      unread: active ? 0 : at ? mentions : chat ? chat.unread : r.unread,
      fresh: !active && !at && Boolean(chat ? chat.fresh : r.fresh),
      availability: chat ? tabStatus(chat) : r.availability,
      sub: [[net, many(net) ? own.split("@")[0] : "", at && at.space ? at.space.name : ""].filter(Boolean).join(", "), r.preview]
        .filter(Boolean).join(" · ") });
  };
  for (const r of recents) {
    if (r.account in view.ownJids) {
      add({ account: r.account, jid: r.jid, room: r.kind === "room", name: r.name, availability: r.availability,
        time: r.time, preview: r.preview, unread: r.unread, fresh: r.fresh });
    }
  }
  for (const c of view.chats) {
    if (HejkaFlags.archived(c) && key(c) !== view.active) continue; // ukryta do nowej wiadomości
    const last = c.lines && c.lines[c.lines.length - 1];
    add({ account: c.account, jid: c.jid, room: !!c.room, name: c.name, availability: c.availability,
      time: last ? last.time : 0, preview: "", unread: c.unread, fresh: c.fresh });
  }
  for (const [k, { n }] of nodes) {
    if (!n.mentions || n.muted) continue;
    const account = Number(k.slice(0, k.indexOf("|")));
    add({ account, jid: nodeRoom(account, n), room: true, name: n.name, availability: "unavailable", time: 0,
      preview: "", unread: n.mentions, fresh: false });
  }
  const all = [...rows.values()].sort((x, y) => y.time - x.time);
  const news = all.filter((r) => r.unread || r.fresh);
  const rest = all.filter((r) => !r.unread && !r.fresh);
  return { news, rest: rest.filter((r, i) => i < DRAWER_RECENT || r.chat) };
}

const drawerCount = (news) => news.reduce((t, r) => t + r.unread, 0);
const countBadge = (n, fresh, cls) => (n ? html`<span class=${cls}>${Math.min(n, 99)}</span>`
  : fresh ? html`<span class=${`${cls} fresh`}></span>` : nothing);

/** Licznik na „☰”: nowe w pozostałych rozmowach (sama kropka – nowe w pokojach bez wzmianki). */
function drawerBadge() {
  const badge = $("#conv-context-badge");
  const on = isMobile() && Hejka.touch.modern();
  const { news } = on ? drawerRows() : { news: [] };
  const n = drawerCount(news);
  badge.hidden = !news.length;
  badge.classList.toggle("fresh", !n);
  badge.textContent = n ? String(Math.min(n, 99)) : "";
  const label = n ? tr("Rozmowy, pokoje i kanały – nieprzeczytane: {n}", { n }) : tr("Rozmowy, pokoje i kanały");
  $("#conv-context").setAttribute("aria-label", label);
}

/** Do przypięcia nadaje się to, do czego można wrócić: bez rozmów prywatnych z pokoju i konferencji z zaproszenia. */
const canPin = (r) => !r.jid.includes("/") && (!Hejka.roomProtocolOf(r.jid) || Boolean(r.node) || HejkaFlags.shares(r, "pin"));

function openRow(r) {
  if (r.chat) { showContext(false); return activate(key(r.chat)); }
  if (r.node) return enterNode(r.account, r.node);
  showContext(false);
  invoke("recent_open", { account: r.account, jid: r.jid, room: r.room }).catch(notice);
}

/** Przytrzymanie wiersza wspólnej listy: kanał – jak w drzewie, rozmowa – otwarcie, przeczytane, karta i lista. */
function rowMenu(r, ev) {
  if (r.node) return nodeMenu(r.account, r.node, ev, r.sub);
  ev.preventDefault();
  const at = { account: r.account, jid: r.jid };
  Hejka.popup([
    { label: tr("Otwórz"), icon: "open", quick: true, action: () => openRow(r) },
    r.unread || r.fresh ? { label: tr("Oznacz jako przeczytane"), icon: "message", quick: true, quickLabel: tr("Przeczytane"),
      action: () => invoke("chat_read", at).catch(notice) } : undefined,
    { label: tr("Kopiuj adres"), icon: "copy", quick: true, quickLabel: tr("Kopiuj"),
      action: () => navigator.clipboard.writeText(r.jid).catch(() => {}) },
    canPin(r) ? HejkaPinned.item(r) : undefined,
    ...HejkaFlags.items(r),
    null,
    r.chat ? { label: r.room ? tr("Opuść pokój") : tr("Zamknij kartę"), icon: r.room ? "quit" : "close", danger: r.room,
      action: () => closeTab(r.chat) } : undefined,
    r.room ? undefined : { label: tr("Usuń z ostatnich"), icon: "delete",
      action: () => invoke("recent_remove", at).catch(notice) },
  ].filter((x) => x !== undefined), ev.clientX, ev.clientY, { head: { jid: r.room ? "" : r.jid, name: r.name, sub: r.sub } });
}

async function drawerNewChat() {
  showContext(false);
  const accounts = Object.entries(view.ownJids).map(([id, jid]) => ({ id: Number(id), jid }));
  const c = await Hejka.m.pickContact({ title: tr("Nowa rozmowa"), accounts, focus: true });
  if (c) invoke("chat_open", { account: c.account, jid: c.jid }).catch(notice);
}

function drawerJoin() {
  showContext(false);
  invoke("open_room_join", { target: null }).catch(notice);
}

/** Szyna: wspólna lista i przestrzenie kont z drzewem; null – żadne konto nie ma drzewa. */
function drawerRail(news) {
  const accounts = treeAccounts();
  if (!accounts.length) return null;
  const n = drawerCount(news);
  const label = tr("Wszystkie rozmowy");
  const pick = (a, sp) => {
    drawerAll = false;
    contextAccount = a;
    if (sp) spaceOf[a] = sp.id;
    renderContext();
  };
  return html`<button type="button" class=${`rail-item rail-all${drawerAll ? " active" : ""}`} data-icon="message"
    title=${label} aria-label=${label} aria-pressed=${String(drawerAll)}
    @click=${() => { drawerAll = true; renderContext(); }}>${countBadge(n, news.length > 0, "rail-badge")}</button><span
    class="rail-line" aria-hidden="true"></span>${Lit.repeat(accounts, (a) => a, (a) => {
      const parts = treeParts(a, trees[a]);
      const on = !drawerAll && contextAccount === a;
      if (parts.spaces.length) return treeRail(a, parts, on ? parts.space : null, (sp) => pick(a, sp));
      const mentions = trees[a].reduce((t, x) => t + x.mentions, 0);
      return html`<button type="button" class=${`rail-item${on ? " active" : ""}`} title=${view.ownJids[a]}
        @click=${() => pick(a)}><span class="rail-name">${accountNet(a).slice(0, 2)}</span>${countBadge(mentions, false, "rail-badge")}</button>`;
    })}`;
}

function renderDrawer() {
  if (!drawerAll && !(trees[contextAccount] || []).length) drawerAll = true;
  const { news, rest } = drawerRows();
  const rail = drawerRail(news);
  const pane = $("#context-tree");
  const now = drawerAll ? "all" : `${contextAccount}|${spaceOf[contextAccount] || ""}`;
  if (!drawerAll) renderTree(contextAccount, trees[contextAccount], true, rail);
  else {
    treeDrawn = null;
    $("#context").classList.toggle("with-rail", rail !== null);
    draw(rail || nothing, $("#context-rail"));
    const row = (r) => html`<button type="button" title=${r.jid}
      class=${`ctx-item${r.active ? " active" : ""}${r.unread || r.fresh ? " unread" : ""}`}
      @contextmenu=${(ev) => rowMenu(r, ev)} @click=${() => openRow(r)}>${
      r.room ? html`<span class="ctx-hash" aria-hidden="true">#</span>` : dotView(r.availability, r.jid)}<span
      class="ctx-name">${r.name}<span class="ctx-sub">${r.sub}</span></span>${r.mention && r.unread
        ? html`<span class="ctx-badge mention" title=${tr("Wzmianki")}>@${r.unread}</span>`
        : countBadge(r.unread, r.fresh, "ctx-badge")}</button>`;
    const section = (label, list) => (list.length
      ? html`<div class="ctx-head">${label}</div>${Lit.repeat(list, (r) => r.key, row)}` : nothing);
    const action = (label, run) => html`<button type="button" class="ctx-item ctx-join" @click=${run}><span
      class="ctx-hash" aria-hidden="true">＋</span><span class="ctx-name">${label}</span></button>`;
    // Kanały z samą wzmianką (bez rozmowy) zajmowały cały ekran i spychały „Ostatnie”.
    const far = news.filter((r) => r.node && !r.chat && !r.time);
    const extra = far.length > DRAWER_MENTIONS + 1 ? far.slice(DRAWER_MENTIONS) : [];
    const near = drawerMentions ? news : news.filter((r) => !extra.includes(r));
    const more = extra.length ? html`<button type="button" class="ctx-item ctx-join" aria-expanded=${String(drawerMentions)}
      @click=${() => { drawerMentions = !drawerMentions; renderContext(); }}><span class="ctx-hash"
      aria-hidden="true">${drawerMentions ? "▴" : "▾"}</span><span class="ctx-name">${drawerMentions ? tr("Zwiń wzmianki")
        : tr("Pozostałe wzmianki ({n})", { n: extra.length })}</span></button>` : nothing;
    draw(html`<div class="ctx-title">${tr("Rozmowy")}</div>${section(tr("Nieprzeczytane ({n})", { n: news.length }), near)}${more}${
      section(tr("Ostatnie"), rest)}${action(tr("Nowa rozmowa…"), drawerNewChat)}${
      action(tr("Dołącz do pokoju…"), drawerJoin)}`, pane);
  }
  if (now === drawerShown) return;
  drawerShown = now;
  // Lista od góry; drzewo – z bieżącym kanałem na widoku.
  pane.scrollTop = 0;
  const here = drawerAll ? null : pane.querySelector(".ctx-item.active");
  if (here) {
    const d = here.getBoundingClientRect().bottom - pane.getBoundingClientRect().bottom;
    if (d > 0) pane.scrollTop = d + pane.clientHeight / 2;
  }
}

// Dopiero po wczytaniu chat.js: zdarzenie między skryptami wołało funkcje, których jeszcze nie było.
document.addEventListener("DOMContentLoaded", () => {
  Hejka.listen("recent-changed", loadRecents);
  document.addEventListener("hejka-chat-flags", loadRecents);
  Hejka.m.whenActive(loadRecents);
});
