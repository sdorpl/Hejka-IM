// Okno „Historia”: rozmówcy → dni → wiadomości; wyszukiwarka z F2/F3. Treść – tylko textContent.
"use strict";

const { invoke, listen, $, h, notice, confirm, time } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

// `ready` – dni wybranego rozmówcy już wczytane; `searching` – w podglądzie wyniki szukania, nie dzień.
const view = { peers: [], peer: null, days: [], day: null, entries: [], hits: [], hit: -1, ready: true, searching: false };
// Rdzeń czyta archiwum poza swoim wątkiem okien, więc odpowiedzi mogą przyjść w innej kolejności niż prośby:
// numer ostatniej prośby każdego rodzaju, odpowiedź na starszą jest pomijana.
const asked = { peers: 0, days: 0, day: 0, search: 0, target: 0 };
const same = (a, b) => a && b && a.account === b.account && a.jid === b.jid;
let phone = null;

function fmtDate(secs) {
  const d = new Date(secs * 1000);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/** Wczytuje rozmówców; zwraca listę z tej prośby (widok dostaje tylko najnowszą). */
async function loadPeers() {
  const n = ++asked.peers;
  let peers = null;
  try {
    peers = await invoke("archive_peers");
  } catch (e) {
    notice(e);
  }
  if (n === asked.peers) {
    if (peers) view.peers = peers;
    renderPeers();
  }
  return peers || view.peers;
}

function renderPeers() {
  const many = new Set(view.peers.map((p) => p.account)).size > 1;
  // Rozmówcy i dni – szablony Lit (lit.js); wiadomości zostają ze szablonów skórki (`fragment()`).
  const { html, render: draw, repeat, nothing } = Lit;
  draw(view.peers.length
    ? repeat(view.peers, (p) => `${p.account}\0${p.jid}`, (p) => html`<li class=${same(p, view.peer) ? "picked" : nothing}
      title=${many ? `${p.jid} ${tr("(konto {account})", { account: p.account_jid })}` : p.jid} @click=${() => pickPeer(p)}
      >${p.kind === "room" ? "# " : ""}${p.name} <span class="peer-count">(${p.count})</span></li>`)
    : html`<li class="empty">${tr("Archiwum jest puste")}</li>`, $("#peers"));
  if (phone) phone.renderPeers();
}

async function pickPeer(p) {
  const n = ++asked.days;
  asked.day += 1; // dzień poprzedniego rozmówcy już niepotrzebny
  leaveSearch();
  view.hits = [];
  view.day = null;
  view.ready = false;
  if (!same(p, view.peer)) {
    // Dni i wiadomości poprzedniego nie mogą zostać pod nową nazwą (dzień dałoby się kliknąć).
    view.peer = p;
    view.days = [];
    view.entries = [];
    renderDays();
    renderEntries();
  }
  view.peer = p;
  renderPeers();
  let days = [];
  try {
    days = await invoke("archive_days", { account: p.account, jid: p.jid });
  } catch (e) {
    if (n === asked.days) notice(e);
  }
  if (n !== asked.days) return;
  view.days = days;
  view.ready = true;
  if (phone && phone.active()) return phone.showDays(0);
  if (days.length) return loadDay(days[0]);
  view.entries = [];
  renderDays();
  showEntries();
}

function renderDays() {
  const { html, render: draw, repeat, nothing } = Lit;
  draw(repeat(view.days, (d) => d, (d) => html`<li class=${d === view.day ? "picked" : nothing}
    @click=${() => pickDay(d)}>${d}</li>`), $("#days"));
}

function pickDay(d) {
  leaveSearch();
  return loadDay(d);
}

async function loadDay(d) {
  const n = ++asked.day;
  view.day = d;
  renderDays();
  let entries = [];
  try {
    entries = await invoke("archive_day", { account: view.peer.account, jid: view.peer.jid, day: d });
  } catch (e) {
    if (n === asked.day) notice(e);
  }
  if (n !== asked.day) return;
  view.entries = entries;
  showEntries();
}

/** Wczytany dzień – chyba że w międzyczasie zaczęto szukać (wyniki zostają na wierzchu). */
function showEntries() {
  if (!view.searching) renderEntries();
}

/** Wybór rozmówcy albo dnia: podgląd wraca do rozmowy, a szukanie w toku nie może jej przykryć. */
function leaveSearch() {
  view.searching = false;
  asked.search += 1;
}

// Wiadomość ze szablonu skórki (te same co w oknie rozmów – wzór: AQQ-RS Archive/body.htm i Message/*.htm).
// `at` – rozmowa wpisu ({account, jid}): w sieciach wtyczek z obrazkami własnych emoji, jak w oknie rozmów.
const ownTexts = new Map(); // element → rysowanie od nowa po wczytaniu zestawów (własne `:nazwa:`)
function entryText(e, at) {
  // Pierwszy wiersz od wtyczki (`↪ kto: początek`) – to samo co cytat nad treścią.
  const body = e.quote && e.quote.text ? e.body.replace(/^↪ [^\n]*(?:\n|$)/, "") : e.body;
  const plain = Hejka.emojiText(body);
  // Sieć po adresie konta: konferencje mają adresy z kropką (`c2@rooms.<sieć>`), wynik szukania nie ma `account_jid`.
  const own = view.peers.find((p) => p.account === at.account);
  if (!own || !Hejka.netOf(own.account_jid)) return plain;
  const named = e.incoming ? null : (name) => HejkaEmoji.byName(at.account, name);
  const text = (s) => HejkaEmoji.split(s, named)
    .map((p) => (typeof p === "string" ? Hejka.emojiText(p) : HejkaEmoji.node(at.account, p, true)));
  const nodes = () => HejkaStickers.split(body)
    .flatMap((p) => (typeof p === "string" ? text(p) : [HejkaStickers.node(at.account, p)]));
  const el = h("span", {}, ...nodes());
  if (named) ownTexts.set(el, () => el.replaceChildren(...nodes()));
  return el;
}
document.addEventListener("hejka-emoji", () => {
  for (const [el, redraw] of ownTexts) {
    if (el.isConnected) redraw();
    else ownTexts.delete(el);
  }
});

/** Wiadomość bez treści: wycofana przez nadawcę albo usunięta przez moderatora pokoju (`moderated` – powód). */
const goneText = (e) => (typeof e.moderated !== "string" ? tr("(wiadomość wycofana)")
  : e.moderated ? tr("(wiadomość usunięta przez moderatora: {reason})", { reason: e.moderated })
  : tr("(wiadomość usunięta przez moderatora)"));

/** Cytat wiadomości, na którą odpowiada wpis; kliknięcie przechodzi do niej, także w innym dniu. */
function quoteNode(e, name) {
  const q = e.quote;
  if (!q) return null;
  const text = q.retracted ? goneText(q) : Hejka.emojiText(q.text) || tr("wiadomość, której nie ma w archiwum");
  // Spoza archiwum – bez autora, bo podał to tylko nadawca odpowiedzi.
  const who = !q.id ? "" : !q.incoming ? tr("Ja") : e.kind === "room" ? (q.sender || tr("uczestnik")) : name;
  const label = who ? `${who}: ${text}` : text;
  return h("div", { class: "msg-quote", title: label, onclick: () => goToEntry(q) }, label);
}

/** Pokazuje wpis `id` z dnia `time` i krótko go wyróżnia. */
async function goToEntry({ id, time: at }) {
  if (!id) return notice(tr("Tej wiadomości nie ma w archiwum."));
  const find = () => $(`#messages [data-entry="${id}"]`);
  if (!find()) {
    const day = fmtDate(at);
    if (!view.days.includes(day)) return notice(tr("Tej wiadomości nie ma w archiwum."));
    await (phone && phone.active() ? phone.showDays(view.days.indexOf(day)) : pickDay(day));
  }
  const el = find();
  if (!el) return;
  el.scrollIntoView({ block: "center" });
  el.classList.remove("quoted");
  void el.offsetWidth; // ponowne kliknięcie – wyróżnienie od początku
  el.classList.add("quoted");
  setTimeout(() => el.classList.remove("quoted"), 2000);
}

function entryNode(e, at, name, peerLabel, found) {
  const who = e.incoming ? (e.kind === "room" && e.sender ? e.sender : name) : tr("Ja");
  const dir = e.incoming ? "in" : "out";
  const el = Hejka.fragment(`message-${dir}`, {
    values: { name: who, jid: "", time: peerLabel ? `${fmtDate(e.time)} ${time(e.time)}` : time(e.time),
      date: Hejka.smartDate(e.time) },
    slots: { text: e.retracted ? goneText(e) : [quoteNode(e, name), entryText(e, at)], peer: peerLabel ? h("span", { class: "msg-peer" }, peerLabel) : null },
    cls: `msg ${dir}${found ? " found" : ""}${e.encrypted ? " encrypted" : ""}`,
  });
  // Numer wpisu jest wyjątkowy tylko w jednej rozmowie – w wynikach szukania zbędny.
  if (!peerLabel) el.dataset.entry = e.id;
  return el;
}

function renderEntries() {
  if (phone && phone.active()) return phone.renderEntries();
  const p = view.peer;
  $("#view-head").textContent = p ? `${p.name}${view.day ? ` – ${view.day}` : ""}` : "";
  $("#messages").replaceChildren(...(p ? view.entries.map((e) => entryNode(e, p, p.name)) : []));
  $("#messages").scrollTop = $("#messages").scrollHeight;
  appWindow.setTitle(p ? tr("Archiwum - {name}", { name: p.name }) : tr("Archiwum")).catch(() => {});
}

// ------------------------------------------------------------------ wyszukiwarka

let seekTimer = 0;
$("#seek").addEventListener("input", () => {
  clearTimeout(seekTimer);
  seekTimer = setTimeout(search, 300);
});
$("#seek").addEventListener("keydown", (ev) => { if (ev.key === "Enter") { ev.preventDefault(); step(1); } });

async function search() {
  const query = $("#seek").value.trim();
  if (!query) {
    leaveSearch();
    view.hits = [];
    view.hit = -1;
    return renderEntries();
  }
  const n = ++asked.search;
  view.searching = true;
  let hits = [];
  try {
    hits = await invoke("archive_search", { query, account: null, jid: null });
  } catch (e) {
    if (n === asked.search) notice(e);
  }
  if (n !== asked.search) return;
  view.hits = hits;
  view.hit = view.hits.length ? 0 : -1;
  renderHits();
}

function renderHits() {
  view.searching = true;
  $("#view-head").textContent = view.hits.length
    ? view.hits.length >= 1000 ? tr("Znaleziono: {count} (pierwsze 1000)", { count: view.hits.length })
      : tr("Znaleziono: {count}", { count: view.hits.length })
    : tr("Nie znaleziono");
  $("#messages").replaceChildren(...view.hits.map((x, i) => entryNode(x.entry, x, x.name, x.name, i === view.hit)));
  const cur = $("#messages").children[view.hit];
  if (cur) cur.scrollIntoView({ block: "center" });
}

function step(delta) {
  if (!view.hits.length) return search();
  view.hit = (view.hit + delta + view.hits.length) % view.hits.length;
  renderHits();
}

document.addEventListener("keydown", (ev) => {
  if (ev.key === "F2") { ev.preventDefault(); step(-1); }
  else if (ev.key === "F3") { ev.preventDefault(); step(1); }
  else if (ev.key === "Escape" && !ev.target.closest("dialog")) appWindow.close();
});
$("#seek-prev").addEventListener("click", () => step(-1));
$("#seek-next").addEventListener("click", () => step(1));

// ------------------------------------------------------------------ pasek

$("#refresh").addEventListener("click", async () => {
  const peers = await loadPeers();
  if (view.peer) {
    const p = peers.find((x) => same(x, view.peer));
    if (p) pickPeer(p);
  }
});

$("#delete").addEventListener("click", () => removeHistory(view.day));

/** Usuwa dzień rozmowy, a bez dnia (albo gdy jest jedynym) – całą rozmowę. */
async function removeHistory(day) {
  const p = view.peer; // w czasie pytania okno może przejść do innego rozmówcy
  // Dni jeszcze niewczytane – nie wiadomo, czy chodzi o dzień, czy o całą rozmowę.
  if (!p || !view.ready) return;
  const whole = !day || view.days.length === 1;
  const text = whole ? tr("Czy na pewno usunąć całe archiwum rozmów z {name}?", { name: p.name })
    : tr("Czy na pewno usunąć archiwum rozmów z {name} z dnia {day}?", { name: p.name, day });
  if (!await confirm(tr("Usuń"), text)) return;
  try {
    await invoke("archive_delete", { account: p.account, jid: p.jid, day: whole ? null : day });
  } catch (e) {
    notice(e);
  }
  if (whole && same(p, view.peer)) {
    view.peer = null;
    view.day = null;
    asked.days += 1;
    asked.day += 1;
    leaveSearch();
  }
  await loadPeers();
  if (view.peer) pickPeer(view.peer);
  else { view.days = []; view.entries = []; renderDays(); renderEntries(); }
}

$("#close").addEventListener("click", () => appWindow.close());

async function selectTarget(t) {
  if (!t) return;
  const n = ++asked.target;
  const peers = await loadPeers();
  if (n !== asked.target) return;
  const p = peers.find((x) => x.account === t.account && x.jid === t.jid);
  if (p) (phone ? phone.open(p) : pickPeer(p));
  else notice(tr("Brak archiwum rozmów z tym kontaktem."));
}

listen("archive-select", selectTarget);

Hejka.onTemplates(renderEntries);


// ------------------------------------------------------------------ układ telefonu (etap 12d R3)
// Poziom 1: rozmówcy (K2). Poziom 2: cała rozmowa jako jedna przewijana historia z nagłówkami dat (decyzja P8) –
// dni doczytują się przy końcach widoku, „Wybierz dzień” przenosi do dnia; „⋮” – usunięcie dnia albo całości.
function mobileLayout() {
  const M = Hejka.m;
  const mv = M.view();
  const peers = M.list({
    label: tr("Rozmówcy"),
    row: (p) => ({ title: (p.kind === "room" ? "# " : "") + p.name, sub: `${p.jid} · ${p.count}`,
      avatar: p.kind === "room" ? null : p.jid, icon: "archive", open: () => openPeer(p) }),
    empty: { text: tr("Archiwum jest puste") },
  });
  const msgs = $("#messages");
  let level = null;

  // Wczytany ciąg dni: `days` od najstarszego; `from` i `to` – ich miejsca w `view.days` (od najnowszego).
  const hist = { gen: 0, days: [], from: 0, to: -1, busy: false };

  function dayNode(d) {
    const first = d.entries[0];
    return h("section", { class: "m-day", dataset: { day: d.day } },
      h("h2", { class: "m-day-head" }, first ? Hejka.smartDate(first.time) : d.day),
      ...d.entries.map((e) => entryNode(e, view.peer, view.peer.name)));
  }
  /** Dokłada starszy (`older`) albo nowszy dzień; `false` – nie ma czego albo odczyt się nie udał. */
  async function add(older) {
    const i = older ? hist.to + 1 : hist.from - 1;
    const day = view.days[i];
    if (!day || hist.busy || !view.peer) return false;
    const gen = hist.gen;
    hist.busy = true;
    let entries;
    try {
      entries = await invoke("archive_day", { account: view.peer.account, jid: view.peer.jid, day });
    } catch (e) {
      if (gen === hist.gen) { hist.busy = false; notice(e); }
      return false;
    }
    if (gen !== hist.gen) return false; // w międzyczasie inny rozmówca albo dzień
    hist.busy = false;
    const d = { day, entries };
    if (older) {
      // Widoczne wiadomości zostają na miejscu, choć nad nimi przybywa treści.
      const below = msgs.scrollHeight - msgs.scrollTop;
      hist.days.unshift(d);
      hist.to = i;
      msgs.prepend(dayNode(d));
      msgs.scrollTop = msgs.scrollHeight - below;
    } else {
      hist.days.push(d);
      hist.from = i;
      msgs.append(dayNode(d));
    }
    return true;
  }
  /** Doczytuje, dopóki przy końcu widoku brakuje zapasu treści. */
  async function fill() {
    const gen = hist.gen;
    const spare = () => msgs.clientHeight;
    while (gen === hist.gen && msgs.scrollTop < spare() && await add(true));
    while (gen === hist.gen && msgs.scrollHeight - msgs.scrollTop - msgs.clientHeight < spare() && await add(false));
  }
  async function showDays(i) {
    const gen = ++hist.gen;
    Object.assign(hist, { days: [], from: i, to: i - 1, busy: false });
    view.day = view.days[i] || null;
    msgs.replaceChildren();
    if (!await add(true) || gen !== hist.gen) return;
    // Najnowszy dzień – od końca, wybrany z listy – od początku.
    msgs.scrollTop = i ? 0 : msgs.scrollHeight;
    await fill();
  }
  /** Dzień na górze widoku – to jego dotyczy „Usuń dzień”. */
  function visibleDay() {
    const top = msgs.getBoundingClientRect().top + 1;
    const el = [...msgs.children].find((x) => x.getBoundingClientRect().bottom > top);
    return el ? el.dataset.day : view.day;
  }
  msgs.addEventListener("scroll", () => {
    if (!phone.active() || !hist.days.length) return;
    view.day = visibleDay();
    fill();
  }, { passive: true });

  function pickDaySheet() {
    Hejka.popup(view.days.map((d, i) => ({ label: d, checked: d === view.day, action: () => showDays(i) })),
      0, 0, { head: { name: tr("Wybierz dzień") } });
  }
  async function openPeer(p) {
    level = mv.push({ title: p.name, body: [msgs],
      actions: [{ icon: "history", label: tr("Wybierz dzień"), run: pickDaySheet }],
      menu: () => [
        view.day && view.days.length > 1 ? { label: tr("Usuń dzień {day}…", { day: view.day }), icon: "delete", danger: true,
          action: () => removeHistory(view.day) } : undefined,
        { label: tr("Usuń archiwum…"), icon: "delete", danger: true, action: () => removeHistory(null) }],
      onLeave: () => { if (mv.top() !== level) level = null; } }); // po zdjęciu poziomu
    await pickPeer(p);
  }
  phone = {
    active: M.active,
    showDays,
    open(p) { mv.reset(); openPeer(p); },
    renderPeers() {
      peers.update(view.peers);
      if (level && !view.peers.some((p) => same(p, view.peer))) mv.reset();
    },
    /** Szablony skórki albo rozmówca zmienione: te same dni od nowa, w tym samym miejscu. */
    renderEntries() {
      if (!view.peer || !view.days.length) {
        hist.gen += 1;
        Object.assign(hist, { days: [], from: 0, to: -1, busy: false });
      }
      const at = msgs.scrollTop;
      msgs.replaceChildren(...hist.days.map(dayNode));
      msgs.scrollTop = at;
    },
  };
  mv.push({ title: tr("Archiwum"), body: [peers.el],
    actions: [{ icon: "refresh", label: tr("Odśwież"), run: () => $("#refresh").click() }] });
  phone.renderPeers();
}
Hejka.m.whenActive(mobileLayout);

(async () => {
  await Hejka.skinReady;
  await loadPeers();
  const t = await invoke("archive_take_target").catch(() => null);
  if (t) selectTarget(t);
  else if (view.peers.length && !phone) pickPeer(view.peers[0]);
})();
