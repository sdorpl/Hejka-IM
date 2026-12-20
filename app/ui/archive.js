// Okno „Historia”: rozmówcy → dni → wiadomości; wyszukiwarka z F2/F3. Treść – tylko textContent.
"use strict";

const { invoke, listen, $, h, notice, confirm, time } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const view = { peers: [], peer: null, days: [], day: null, entries: [], hits: [], hit: -1 };
const same = (a, b) => a && b && a.account === b.account && a.jid === b.jid;
let phone = null;

function fmtDate(secs) {
  const d = new Date(secs * 1000);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

async function loadPeers() {
  try {
    view.peers = await invoke("archive_peers");
  } catch (e) {
    notice(e);
  }
  renderPeers();
}

function renderPeers() {
  const many = new Set(view.peers.map((p) => p.account)).size > 1;
  // Rozmówcy i dni – szablony Lit (lit.js); wiadomości zostają ze szablonów skórki (`fragment()`).
  const { html, render: draw, repeat, nothing } = Lit;
  draw(view.peers.length
    ? repeat(view.peers, (p) => `${p.account}\0${p.jid}`, (p) => html`<li class=${same(p, view.peer) ? "picked" : nothing}
      title=${many ? `${p.jid} (konto ${p.account_jid})` : p.jid} @click=${() => pickPeer(p)}
      >${p.kind === "room" ? "# " : ""}${p.name} <span class="peer-count">(${p.count})</span></li>`)
    : html`<li class="empty">Archiwum jest puste</li>`, $("#peers"));
  if (phone) phone.renderPeers();
}

async function pickPeer(p) {
  view.peer = p;
  view.day = null;
  view.hits = [];
  renderPeers();
  try {
    view.days = await invoke("archive_days", { account: p.account, jid: p.jid });
  } catch (e) {
    notice(e);
    view.days = [];
  }
  renderDays();
  if (view.days.length) pickDay(view.days[0]);
  else renderEntries();
}

function renderDays() {
  const { html, render: draw, repeat, nothing } = Lit;
  draw(repeat(view.days, (d) => d, (d) => html`<li class=${d === view.day ? "picked" : nothing}
    @click=${() => pickDay(d)}>${d}</li>`), $("#days"));
}

async function pickDay(d) {
  view.day = d;
  renderDays();
  try {
    view.entries = await invoke("archive_day", { account: view.peer.account, jid: view.peer.jid, day: d });
  } catch (e) {
    notice(e);
    view.entries = [];
  }
  renderEntries();
}

// Wiadomość ze szablonu skórki (te same co w oknie rozmów – wzór: AQQ-RS Archive/body.htm i Message/*.htm).
function entryNode(e, name, peerLabel, found) {
  const who = e.incoming ? (e.kind === "room" && e.sender ? e.sender : name) : "Ja";
  const dir = e.incoming ? "in" : "out";
  return Hejka.fragment(`message-${dir}`, {
    values: { name: who, jid: "", time: peerLabel ? `${fmtDate(e.time)} ${time(e.time)}` : time(e.time),
      date: Hejka.smartDate(e.time) },
    slots: { text: e.retracted ? "(wiadomość wycofana)" : e.body, peer: peerLabel ? h("span", { class: "msg-peer" }, peerLabel) : null },
    cls: `msg ${dir}${found ? " found" : ""}`,
  });
}

function renderEntries() {
  const p = view.peer;
  $("#view-head").textContent = p ? `${p.name}${view.day ? ` – ${view.day}` : ""}` : "";
  $("#messages").replaceChildren(...(p ? view.entries.map((e) => entryNode(e, p.name)) : []));
  $("#messages").scrollTop = $("#messages").scrollHeight;
  appWindow.setTitle(p ? `Historia - ${p.name}` : "Historia").catch(() => {});
  if (phone) phone.renderEntries();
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
    view.hits = [];
    view.hit = -1;
    return renderEntries();
  }
  try {
    view.hits = await invoke("archive_search", { query, account: null, jid: null });
  } catch (e) {
    notice(e);
    view.hits = [];
  }
  view.hit = view.hits.length ? 0 : -1;
  renderHits();
}

function renderHits() {
  $("#view-head").textContent = view.hits.length
    ? `Znaleziono: ${view.hits.length}${view.hits.length >= 1000 ? " (pierwsze 1000)" : ""}`
    : "Nie znaleziono";
  $("#messages").replaceChildren(...view.hits.map((x, i) => entryNode(x.entry, x.name, x.name, i === view.hit)));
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
  await loadPeers();
  if (view.peer) {
    const p = view.peers.find((x) => same(x, view.peer));
    if (p) pickPeer(p);
  }
});

$("#delete").addEventListener("click", async () => {
  const p = view.peer;
  if (!p) return;
  const whole = !view.day || view.days.length === 1;
  const text = whole ? `Czy na pewno usunąć całe archiwum rozmów z ${p.name}?`
    : `Czy na pewno usunąć archiwum rozmów z ${p.name} z dnia ${view.day}?`;
  if (!await confirm("Usuń", text)) return;
  try {
    await invoke("archive_delete", { account: p.account, jid: p.jid, day: whole ? null : view.day });
  } catch (e) {
    notice(e);
  }
  if (whole) view.peer = null;
  await loadPeers();
  if (view.peer) pickPeer(view.peer);
  else { view.days = []; view.entries = []; renderDays(); renderEntries(); }
});

$("#close").addEventListener("click", () => appWindow.close());

async function selectTarget(t) {
  if (!t) return;
  await loadPeers();
  const p = view.peers.find((x) => x.account === t.account && x.jid === t.jid);
  if (p) (phone ? phone.open(p) : pickPeer(p));
  else notice("Brak archiwum rozmów z tym kontaktem.");
}

listen("archive-select", selectTarget);

Hejka.onTemplates(renderEntries);


// ------------------------------------------------------------------ układ telefonu (etap 12d R3)
// Poziom 1: rozmówcy (K2). Poziom 2: rozmowa wybranego dnia z datą w nagłówku – w pasku „Wybierz dzień” (arkusz z datami)
// i „⋮” z Usuń; te same dane i polecenia co na komputerze.
function mobileLayout() {
  const M = Hejka.m;
  const mv = M.view();
  const peers = M.list({
    label: "Rozmówcy",
    row: (p) => ({ title: (p.kind === "room" ? "# " : "") + p.name, sub: `${p.jid} · ${p.count}`,
      avatar: p.kind === "room" ? null : p.jid, icon: "archive", open: () => openPeer(p) }),
    empty: { text: "Archiwum jest puste" },
  });
  const dayHead = h("h2", { class: "m-section" });
  const msgs = $("#messages"); // ta sama lista co na komputerze – renderEntries ją wypełnia
  let level = null;

  function pickDaySheet() {
    Hejka.popup(view.days.map((d) => ({ label: d, checked: d === view.day, action: () => pickDay(d) })),
      0, 0, { head: { name: "Wybierz dzień" } });
  }
  async function openPeer(p) {
    level = mv.push({ title: p.name, body: [dayHead, msgs],
      actions: [{ icon: "history", label: "Wybierz dzień", run: pickDaySheet }],
      menu: () => [{ label: "Usuń historię…", icon: "delete", danger: true, action: () => $("#delete").click() }],
      onLeave: () => { if (mv.top() !== level) level = null; } }); // po zdjęciu poziomu
    await pickPeer(p);
  }
  phone = {
    open(p) { mv.reset(); openPeer(p); },
    renderPeers() {
      peers.update(view.peers);
      if (level && !view.peers.some((p) => same(p, view.peer))) mv.reset();
    },
    renderEntries() {
      dayHead.textContent = view.day || "";
      msgs.scrollTop = msgs.scrollHeight;
    },
  };
  mv.push({ title: "Historia", body: [peers.el],
    actions: [{ icon: "refresh", label: "Odśwież", run: () => $("#refresh").click() }] });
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
