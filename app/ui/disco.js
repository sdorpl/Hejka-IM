// Okno „Przeglądarka usług” (wzór frmServiceDisco, XEP-0030): adres i węzeł, lista usług
// adresu, dane i właściwości zaznaczonej usługi, historia Wstecz/Dalej. Przyciski według
// właściwości: Rejestruj (jabber:iq:register), Wyszukaj (jabber:iq:search), Dołącz (MUC),
// Wizytówka (vcard-temp). Dane z sieci – tylko textContent.
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const NS = {
  register: "jabber:iq:register",
  search: "jabber:iq:search",
  muc: "http://jabber.org/protocol/muc",
  vcard: "vcard-temp",
  commands: "http://jabber.org/protocol/commands",
};
const view = {
  account: null,
  root: null, // { jid, node }
  items: [], // { jid, node, name }
  info: new Map(), // "jid|node" → { identities, features }
  picked: null, // klucz
  history: [],
  pos: -1,
};
const key = (jid, node) => `${jid}|${node || ""}`;

function status(text) { $("#status").textContent = text; }

async function loadAccounts(preferred) {
  const accounts = await invoke("online_accounts");
  const sel = $("#account");
  const { html, render: draw, repeat } = Lit;
  draw(repeat(accounts, ([id]) => id, ([id, jid]) => html`<option value=${id}>${Hejka.accountName(jid)}</option>`), sel);
  sel.hidden = accounts.length < 2;
  if (preferred && accounts.some(([id]) => id === preferred)) sel.value = String(preferred);
  view.account = accounts.length ? Number(sel.value) : null;
  return accounts;
}

// Drzewo usług – szablon Lit (lit.js): adres na górze, pod nim jego usługi.
function render() {
  const { html, render: draw, repeat, nothing } = Lit;
  const open = Hejka.openEvent();
  // Wiersz: kliknięcie wybiera, otwarcie (dwuklik; na telefonie dotknięcie) przegląda usługę.
  const row = (cls, k, jid, node, title, body) => html`<li class=${`${cls}${view.picked === k ? " picked" : ""}`}
    title=${title || nothing}
    @click=${() => { pick(k); if (open === "click") browse(jid, node, true); }}
    @dblclick=${() => { if (open === "dblclick") browse(jid, node, true); }}>${body}</li>`;
  let tree = nothing;
  if (view.root) {
    const info = view.info.get(key(view.root.jid, view.root.node));
    const name = info && info.identities[0] && info.identities[0].name;
    tree = html`${row("root", key(view.root.jid, view.root.node), view.root.jid, view.root.node, null,
      name ? `${name} (${view.root.jid})` : view.root.jid)}${repeat(view.items, (it, i) => `${i}\0${key(it.jid, it.node)}`, (it) =>
      row("child", key(it.jid, it.node), it.jid, it.node, it.jid, html`${it.name || it.jid}${it.name
        ? html`<span class="dim"> – ${it.jid}</span>` : nothing}${it.node ? html`<span class="dim"> [${it.node}]</span>` : nothing}`))}`;
  }
  draw(tree, $("#tree"));
  details();
}

function pickedEntry() {
  if (!view.picked) return null;
  if (view.root && key(view.root.jid, view.root.node) === view.picked) return { ...view.root, name: "" };
  return view.items.find((i) => key(i.jid, i.node) === view.picked) || null;
}

function details() {
  const e = pickedEntry();
  const info = e && view.info.get(view.picked);
  const id = (info && info.identities[0]) || {};
  $("#d-jid").textContent = e ? e.jid : "";
  $("#d-name").textContent = id.name || (e && e.name) || "";
  $("#d-category").textContent = id.category || "";
  $("#d-type").textContent = id.kind || "";
  const features = info ? info.features : [];
  const { html, render: draw } = Lit;
  const open = Hejka.openEvent();
  const copy = (f) => navigator.clipboard.writeText(f).catch(() => {});
  draw(features.map((f) => html`<li title=${tr("Dwuklik kopiuje")}
    @click=${() => { if (open === "click") copy(f); }} @dblclick=${() => { if (open === "dblclick") copy(f); }}>${f}</li>`), $("#features"));
  const has = (ns) => features.includes(ns);
  const rootInfo = view.root && view.info.get(key(view.root.jid, view.root.node));
  const rootMuc = rootInfo && rootInfo.features.includes(NS.muc);
  $("#register").disabled = !has(NS.register);
  $("#search").disabled = !has(NS.search);
  $("#commands").disabled = !has(NS.commands);
  $("#join").disabled = !(has(NS.muc) || rootMuc);
  $("#vcard").disabled = !has(NS.vcard) || !e || !e.jid.includes("@");
  $("#add").disabled = !e;
  $("#back").disabled = view.pos <= 0;
  $("#forward").disabled = view.pos >= view.history.length - 1;
}

function pick(k) {
  view.picked = k;
  render();
}

async function query(query, jid, node) {
  await invoke("service_query", { account: view.account, query, jid, node: node || null });
}

async function browse(jid, node, push) {
  jid = (jid || "").trim();
  node = (node || "").trim();
  if (!jid) return notice(tr("Wprowadź adres serwera."));
  if (view.account === null) return notice(tr("Połącz się z serwerem."));
  $("#address").value = jid;
  $("#node").value = node;
  if (push) {
    view.history = view.history.slice(0, view.pos + 1);
    view.history.push({ jid, node });
    view.pos = view.history.length - 1;
  }
  view.root = { jid, node };
  view.items = [];
  view.info = new Map();
  view.picked = key(jid, node);
  render();
  status(tr("Pobieranie…"));
  try {
    await query("disco_info", jid, node);
    await query("disco_items", jid, node);
  } catch (e) {
    status("");
    notice(e);
  }
}

listen("service-event", async (p) => {
  if (p.account !== view.account || !view.root) return;
  if (p.type === "disco_items" && p.jid === view.root.jid && (p.node || "") === view.root.node) {
    view.items = p.items;
    render();
    // Właściwości usług – oprócz pokoi serwera rozmów (może ich być bardzo dużo).
    const rootInfo = view.info.get(key(view.root.jid, view.root.node));
    const conference = rootInfo && rootInfo.identities.some((i) => i.category === "conference");
    if (!conference) {
      for (const it of p.items.slice(0, 100)) query("disco_info", it.jid, it.node).catch(() => {});
    }
    status(tr("Usług: {count}", { count: p.items.length }));
  } else if (p.type === "disco_info") {
    view.info.set(key(p.jid, p.node), { identities: p.identities, features: p.features });
    render();
  } else if (p.type === "failed" && (p.query === "disco_items" || p.query === "disco_info")) {
    if (p.jid === view.root.jid) {
      status(tr("Błąd: {reason}", { reason: p.reason }));
    } else {
      view.info.set(key(p.jid, null), { identities: [], features: [] });
    }
  }
});

$("#go").addEventListener("submit", (ev) => { ev.preventDefault(); browse($("#address").value, $("#node").value, true); });
$("#refresh").addEventListener("click", () => view.root && browse(view.root.jid, view.root.node, false));
$("#back").addEventListener("click", () => {
  if (view.pos <= 0) return;
  view.pos -= 1;
  const e = view.history[view.pos];
  browse(e.jid, e.node, false);
});
$("#forward").addEventListener("click", () => {
  if (view.pos >= view.history.length - 1) return;
  view.pos += 1;
  const e = view.history[view.pos];
  browse(e.jid, e.node, false);
});
$("#account").addEventListener("change", () => { view.account = Number($("#account").value); });
$("#register").addEventListener("click", () => {
  const e = pickedEntry();
  if (e) invoke("open_service", { window: "register", target: { account: view.account, jid: e.jid } }).catch(notice);
});
$("#search").addEventListener("click", () => {
  const e = pickedEntry();
  if (e) invoke("open_service", { window: "search", target: { account: view.account, jid: e.jid } }).catch(notice);
});
$("#commands").addEventListener("click", () => {
  const e = pickedEntry();
  if (e) invoke("open_service", { window: "adhoc", target: { account: view.account, jid: e.jid } }).catch(notice);
});
$("#join").addEventListener("click", () => {
  const e = pickedEntry();
  if (!e) return;
  // Na serwerze rozmów bez wybranego pokoju – propozycja nowego pokoju.
  const room = e.jid.includes("@") ? e.jid : `pokoj-${Math.floor(1000 + Math.random() * 9000)}@${e.jid}`;
  invoke("open_room_join", { target: { account: view.account, room, password: "" } }).catch(notice);
});
$("#add").addEventListener("click", async () => {
  const e = pickedEntry();
  if (!e) return;
  try {
    await invoke("contact_add", { account: view.account, jid: e.jid, name: e.name || null, group: null });
    notice(tr("Kontakt został dodany do listy kontaktów."));
  } catch (err) {
    notice(err);
  }
});
$("#vcard").addEventListener("click", () => {
  const e = pickedEntry();
  if (e) invoke("open_vcard", { account: view.account, jid: e.jid }).catch(notice);
});
$("#close").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape") appWindow.close(); });

async function start(t) {
  try {
    const accounts = await loadAccounts(t && t.account);
    if (!accounts.length) return status(tr("Połącz się z serwerem."));
    const jid = (t && t.jid) || accounts.find(([id]) => id === view.account)[1].split("@")[1];
    browse(jid, "", true);
  } catch (e) {
    notice(e);
  }
}

listen("service-target", start);
invoke("service_target", { window: "disco" }).then(start).catch(notice);

// ------------------------------------------------------------------ układ telefonu (etap 12d R5)
// Narzędzie zaawansowane: pasek widoku i dotychczasowa treść (adres, drzewo usług, dane, polecenia).
Hejka.m.whenActive(() => Hejka.m.adopt({ title: tr("Przeglądarka usług"),
  actions: [{ icon: "refresh", label: tr("Odśwież"), run: () => $("#refresh").click() }] }));
