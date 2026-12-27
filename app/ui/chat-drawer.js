// Szuflada rozmów nowego interfejsu telefonu (etap 12d M4, decyzja użytkownika 2026-12-22): szybkie przechodzenie
// między rozmowami wszystkich sieci. Na szynie „Wszystkie rozmowy” i przestrzenie kont z drzewem kanałów; obok –
// wspólna lista (nieprzeczytane, otwarte, ostatnie) albo drzewo wybranej przestrzeni. Zastępuje pasek zakładek
// (decyzja użytkownika 2026-12-27). Bez konta z drzewem kanałów – sama lista, bez szyny. Ładowany przed chat.js (które go woła przy pierwszym
// rysowaniu); stan i części wspólne z chat.js – tylko wewnątrz funkcji.
"use strict";

/** Kanały z drzewa na wspólnej liście: true – otwarte i niedawne, false – tylko ze wzmianką. */
const DRAWER_CHANNELS = true;
/** Najwięcej rozmów w „Ostatnie”. */
const DRAWER_RECENT = 30;
/** Najwięcej nieotwartych kanałów ze wzmianką w „Nieprzeczytane” – reszta po dotknięciu „Pozostałe wzmianki”. */
const DRAWER_MENTIONS = 4;
let drawerMentions = false;
/** Szukany tekst; null – pole szukania schowane. */
let drawerFind = null;
/** Klucze ostatnio oglądanych rozmów, bieżąca na końcu (przytrzymanie „☰”). */
let seenChats = [];
const drawerOn = () => isMobile() && Hejka.touch.modern();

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
  if (!drawerOn()) return;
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
  drawerFind = null;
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
    const from = many(net) ? `${net}, ${own.split("@")[0]}` : net;
    const place = at ? [from, at.space && at.space.name].filter(Boolean).join(" · ")
      : r.room ? tr("{network} · pokój", { network: from }) : from;
    rows.set(k, { ...r, key: k, chat, active, node: at && at.n, mention: mentions > 0,
      name: at ? at.n.name : chat ? tabName(chat) : r.name,
      unread: active ? 0 : at ? mentions : chat ? chat.unread : r.unread,
      fresh: !active && !at && Boolean(chat ? chat.fresh : r.fresh),
      availability: chat ? tabStatus(chat) : r.availability,
      place, sub: [place, r.preview].filter(Boolean).join(" · ") });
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
  return { news, rest: all.filter((r) => !r.unread && !r.fresh) };
}

const drawerCount = (news) => news.reduce((t, r) => t + r.unread, 0);
const countBadge = (n, fresh, cls) => (n ? html`<span class=${cls}>${Math.min(n, 99)}</span>`
  : fresh ? html`<span class=${`${cls} fresh`}></span>` : nothing);

/** Licznik na „☰”: nowe w pozostałych rozmowach (sama kropka – nowe w pokojach bez wzmianki). */
function drawerBadge() {
  const badge = $("#conv-context-badge");
  const on = drawerOn();
  if (on && view.active && seenChats.at(-1) !== view.active) {
    seenChats = [...seenChats.filter((k) => k !== view.active), view.active].slice(-10);
  }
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
    r.chat ? { label: r.room ? tr("Opuść pokój") : tr("Zamknij rozmowę"), icon: r.room ? "quit" : "close", danger: r.room,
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

/** Zamknięcie rozmowy z listy („×”). Pokój – po pytaniu, bo zamknięcie oznacza wyjście z niego. */
async function drawerClose(r) {
  if (r.room && !(await Hejka.confirm(tr("Opuść pokój"), tr("Wyjść z pokoju „{name}”?", { name: r.name }), tr("Wyjdź"), tr("Anuluj")))) return;
  const c = view.chats.find((x) => rowKey(x.account, x.jid) === r.key);
  if (!c) return;
  if (leavesView(c) || view.chats.length === 1) showContext(false);
  await closeTab(c);
}

/** Poprzednio oglądana, dalej otwarta rozmowa (przytrzymanie „☰”); bez niej – szuflada. */
function drawerPrevious() {
  const k = seenChats.findLast((x) => x !== view.active && view.chats.some((c) => key(c) === x));
  if (!k) return showContext(true);
  showContext(false);
  activate(k);
}

// ---------------------------------------------------------------- wyszukiwanie

/** Bez wielkości liter i znaków diakrytycznych („ł” nie rozkłada się w NFD). */
const plain = (s) => String(s || "").normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replaceAll("ł", "l");
const drawerHit = (name) => !drawerFind || plain(name).includes(plain(drawerFind.trim()));

function setFind(text) {
  const opened = drawerFind === null && text !== null;
  drawerFind = text;
  renderContext();
  $("#context-tree").scrollTop = 0;
  if (opened) $("#context-tree .ctx-find")?.focus();
}

/** Wstecz: najpierw zamyka wyszukiwanie; true – obsłużone. */
function drawerBack() {
  if (drawerFind === null) return false;
  setFind(null);
  return true;
}

// ---------------------------------------------------------------- rysowanie

/** Nagłówek listy: tytuł z siecią, lupa i przycisk menu albo pole szukania. */
function drawerBar(title, sub, hint, menu) {
  if (drawerFind !== null) {
    return html`<div class="ctx-bar"><input type="search" class="ctx-find" placeholder=${hint} aria-label=${hint} autocomplete="off"
      enterkeyhint="search" .value=${drawerFind} @input=${(ev) => setFind(ev.currentTarget.value)}><button type="button"
      class="ctx-act" title=${tr("Zamknij wyszukiwanie")} aria-label=${tr("Zamknij wyszukiwanie")} @click=${() => setFind(null)}>×</button></div>`;
  }
  return html`<div class="ctx-bar"><div class="ctx-bar-title">${title}${sub ? html`<span class="ctx-sub">${sub}</span>` : nothing}</div><button
    type="button" class="ctx-act" data-icon="search" title=${hint} aria-label=${hint} @click=${() => setFind("")}></button>${menu
    ? html`<button type="button" class="ctx-act" title=${menu.label} aria-label=${menu.label} @click=${menu.run}>${menu.sign}</button>` : nothing}</div>`;
}

/** Czas wiersza: dziś „gg:mm”, wczoraj „wczoraj”, w ostatnim tygodniu dzień („czw.”), starsze – data. */
function rowTime(secs) {
  if (!secs) return "";
  const d = new Date(secs * 1000);
  const now = new Date();
  const day = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((day(now) - day(d)) / 86400000);
  if (days <= 0) return d.toLocaleTimeString(I18n.locale, { hour: "2-digit", minute: "2-digit" });
  if (days === 1) return tr("wczoraj");
  if (days < 7) return d.toLocaleDateString(I18n.locale, { weekday: "short" });
  return d.toLocaleDateString(I18n.locale, { day: "numeric", month: "numeric", year: d.getFullYear() === now.getFullYear() ? undefined : "numeric" });
}

/** Awatar rozmowy ze stanem albo „#” pokoju. */
function rowPic(r) {
  if (r.room) return html`<span class="ctx-pic room" aria-hidden="true">#</span>`;
  const jid = r.jid.includes("/") ? "" : r.jid;
  return html`<span class="ctx-pic"><span class="avatar ctx-av avatar-img empty" aria-hidden="true"
    ${Lit.ref((el) => { if (el && el.dataset.avatarJid !== jid) Hejka.fillAvatar(el, jid); })}></span>${dotView(r.availability, r.jid)}</span>`;
}

/** Wiersz wspólnej listy: `full` – z początkiem wiadomości, inaczej nazwa i sieć w jednej linii; `close` – z „×”. */
function drawerRow(r, full, close) {
  const news = r.unread || r.fresh;
  const badge = r.mention && r.unread ? html`<span class="ctx-badge mention" title=${tr("Wzmianki")}>@${r.unread}</span>`
    : countBadge(r.unread, r.fresh, "ctx-badge");
  return html`<div class=${`ctx-row${full ? " full" : ""}${r.active ? " active" : ""}`}><button type="button" title=${r.jid}
    class=${`ctx-item${news ? " unread" : ""}`} aria-current=${r.active ? "true" : nothing} @contextmenu=${(ev) => rowMenu(r, ev)}
    @click=${() => openRow(r)}>${rowPic(r)}<span class="ctx-name">${r.name}<span class="ctx-sub">${full ? r.sub : r.place}</span></span>${
    close ? nothing : html`<span class="ctx-end">${rowTime(r.time)}${badge}</span>`}</button>${close
    ? html`<button type="button" class="ctx-close" title=${tr("Zamknij rozmowę")} aria-label=${tr("Zamknij rozmowę {name}", { name: r.name })}
      @click=${() => drawerClose(r)}>×</button>` : nothing}</div>`;
}

/** „＋”: nowa rozmowa albo pokój. */
function drawerAdd(ev) {
  ev.stopPropagation();
  Hejka.popup([
    { label: tr("Nowa rozmowa…"), icon: "message", action: drawerNewChat },
    { label: tr("Dołącz do pokoju…"), icon: "rooms", action: drawerJoin },
  ], ev.clientX, ev.clientY);
}

/** Wspólna lista: nieprzeczytane, otwarte, ostatnie – każda rozmowa w jednej sekcji. */
function drawerList({ news, rest }) {
  const hit = (r) => drawerHit(r.name);
  // Kanały z samą wzmianką (bez rozmowy) zajmowały cały ekran i spychały „Ostatnie”.
  const far = drawerFind ? [] : news.filter((r) => r.node && !r.chat && !r.time);
  const extra = far.length > DRAWER_MENTIONS + 1 ? far.slice(DRAWER_MENTIONS) : [];
  const unread = (drawerMentions ? news : news.filter((r) => !extra.includes(r))).filter(hit);
  // Kanały drzewa nie są „otwarte”: mają swoje miejsce na serwerze, a tu – w ostatnich.
  const isOpen = (r) => r.chat && !r.node;
  const open = rest.filter((r) => isOpen(r) && hit(r));
  const recent = rest.filter((r) => !isOpen(r) && hit(r)).filter((r, i) => drawerFind || i < DRAWER_RECENT || r.active);
  const section = (label, count, list, row) => (list.length
    ? html`<div class="ctx-sec"><span>${label}</span><span class="ctx-count">${count || ""}</span></div>${Lit.repeat(list, (r) => r.key, row)}` : nothing);
  const more = extra.length ? html`<button type="button" class="ctx-item ctx-join" aria-expanded=${String(drawerMentions)}
    @click=${() => { drawerMentions = !drawerMentions; renderContext(); }}><span class="ctx-hash"
    aria-hidden="true">${drawerMentions ? "▴" : "▾"}</span><span class="ctx-name">${drawerMentions ? tr("Zwiń wzmianki")
      : tr("Pozostałe wzmianki ({n})", { n: extra.length })}</span></button>` : nothing;
  return html`${drawerBar(tr("Rozmowy"), "", tr("Szukaj rozmowy"), { sign: "＋", label: tr("Nowa rozmowa albo pokój"), run: drawerAdd })}${
    section(tr("Nieprzeczytane"), drawerCount(news), unread, (r) => drawerRow(r, true, false))}${more}${
    section(tr("Otwarte"), open.length, open, (r) => drawerRow(r, false, true))}${
    section(tr("Ostatnie"), 0, recent, (r) => drawerRow(r, false, false))}${unread.length || open.length || recent.length ? nothing
      : html`<p class="empty">${drawerFind ? tr("Brak wyników") : tr("Brak rozmów")}</p>`}`;
}

/** Drzewo kanałów wybranej przestrzeni (albo konta bez przestrzeni). */
function drawerTree(account) {
  const { kids, spaces, space } = treeParts(account, trees[account]);
  const c = current();
  const searching = Boolean(drawerFind);
  const SIGN = { forum: "💬", thread: "↳" };
  const row = (n) => {
    const active = c && c.account === account && c.jid === nodeRoom(account, n);
    const fresh = n.unread && !n.muted;
    const voice = n.kind === "voice";
    return html`<div class=${`ctx-row${active ? " active" : ""}`}><button type="button" ?disabled=${voice}
      class=${`ctx-item ${n.kind}${fresh || n.mentions ? " unread" : ""}${n.muted ? " muted" : ""}`} aria-current=${active ? "true" : nothing}
      title=${voice ? tr("{name} – kanał głosowy", { name: n.name }) : n.name}
      @contextmenu=${(ev) => nodeMenu(account, n, ev, space ? space.name : "")} @click=${() => enterNode(account, n)}><span class="ctx-hash"
      data-icon=${voice ? "sound" : nothing} aria-hidden="true">${voice ? "" : SIGN[n.kind] || "#"}</span><span class="ctx-name">${n.name}</span>${
      n.mentions ? html`<span class="ctx-badge mention" title=${tr("Wzmianki")}>@${n.mentions}</span>`
        : countBadge(0, fresh, "ctx-badge")}</button></div>`;
  };
  const category = (n, folded) => html`<button type="button" class="ctx-sec fold" aria-expanded=${String(!folded)} @click=${() => {
    const fk = `${account}|${n.id}`;
    if (folded) foldedCats.delete(fk); else foldedCats.add(fk);
    treeFolds += 1;
    renderContext();
  }}><span>${folded ? "▸" : "▾"} ${n.name}</span></button>`;
  const withThreads = (n) => [n, ...(kids.get(n.id) || []).filter((t) => t.kind === "thread")]
    .filter((x) => drawerHit(x.name)).map((x) => ({ id: x.id, node: row(x) }));
  const top = space ? kids.get(space.id) || [] : (kids.get("") || []).filter((n) => n.kind !== "space" && n.kind !== "folder");
  const out = top.flatMap((n) => {
    if (n.kind !== "category") return withThreads(n);
    // Szukanie obejmuje też zwinięte kategorie; bez trafień kategoria znika.
    const folded = !searching && foldedCats.has(`${account}|${n.id}`);
    const inner = folded ? [] : (kids.get(n.id) || []).flatMap(withThreads);
    return searching && !inner.length ? [] : [{ id: n.id, node: category(n, folded) }, ...inner];
  });
  const menu = spaces.length && space ? { sign: "⋯", label: tr("Menu serwera"),
    run: (ev) => { ev.stopPropagation(); spaceMenu(account, kids, space, ev, (sp) => pickSpace(account, sp)); } } : null;
  return html`${drawerBar(space ? space.name : view.ownJids[account] || tr("Kanały"), space ? accountNet(account) : "", tr("Szukaj kanału"), menu)}${
    Lit.repeat(out, (x) => x.id, (x) => x.node)}${out.length ? nothing
      : html`<p class="empty">${searching ? tr("Brak wyników") : tr("Brak kanałów")}</p>`}`;
}

/** Wybór na szynie: drzewo konta `a` (i przestrzeni `sp`). */
function pickSpace(a, sp) {
  drawerAll = false;
  drawerFind = null;
  contextAccount = a;
  if (sp) spaceOf[a] = sp.id;
  renderContext();
}

/** Szyna: wspólna lista i przestrzenie kont z drzewem; null – żadne konto nie ma drzewa. */
function drawerRail(news) {
  const accounts = treeAccounts();
  if (!accounts.length) return null;
  const n = drawerCount(news);
  const label = tr("Wszystkie rozmowy");
  return html`<button type="button" class=${`rail-item rail-all${drawerAll ? " active" : ""}`} data-icon="message"
    title=${label} aria-label=${label} aria-pressed=${String(drawerAll)}
    @click=${() => { drawerAll = true; drawerFind = null; renderContext(); }}>${countBadge(n, news.length > 0, "rail-badge")}</button><span
    class="rail-line" aria-hidden="true"></span>${Lit.repeat(accounts, (a) => a, (a) => {
      const parts = treeParts(a, trees[a]);
      const on = !drawerAll && contextAccount === a;
      if (parts.spaces.length) return treeRail(a, parts, on ? parts.space : null, (sp) => pickSpace(a, sp));
      const mentions = trees[a].reduce((t, x) => t + x.mentions, 0);
      const fresh = trees[a].some((x) => x.unread && !x.muted);
      return html`<button type="button" class=${`rail-item${on ? " active" : ""}`} title=${view.ownJids[a]}
        @click=${() => pickSpace(a)}><span class="rail-name">${accountNet(a).slice(0, 2)}</span>${countBadge(mentions, fresh, "rail-badge")}</button>`;
    })}`;
}

function renderDrawer() {
  if (!drawerAll && !(trees[contextAccount] || []).length) drawerAll = true;
  const rows = drawerRows();
  const rail = drawerRail(rows.news);
  const pane = $("#context-tree");
  const now = drawerAll ? "all" : `${contextAccount}|${spaceOf[contextAccount] || ""}`;
  $("#context").classList.toggle("with-rail", rail !== null);
  draw(rail || nothing, $("#context-rail"));
  draw(drawerAll ? drawerList(rows) : drawerTree(contextAccount), pane);
  if (now === drawerShown) return;
  drawerShown = now;
  // Lista od góry; drzewo – z bieżącym kanałem na widoku.
  pane.scrollTop = 0;
  const here = drawerAll ? null : pane.querySelector(".ctx-row.active");
  if (here) {
    const d = here.getBoundingClientRect().bottom - pane.getBoundingClientRect().bottom;
    if (d > 0) pane.scrollTop = d + pane.clientHeight / 2;
  }
}

// Dopiero po wczytaniu chat.js: zdarzenie między skryptami wołało funkcje, których jeszcze nie było.
document.addEventListener("DOMContentLoaded", () => {
  $("#conv-context").addEventListener("contextmenu", (ev) => {
    if (!drawerOn()) return;
    ev.preventDefault();
    drawerPrevious();
  });
  Hejka.listen("recent-changed", loadRecents);
  document.addEventListener("hejka-chat-flags", loadRecents);
  Hejka.m.whenActive(loadRecents);
});
