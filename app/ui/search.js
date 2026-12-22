// Okno „Wyszukiwanie kontaktów” (wzór frmSearch, XEP-0055): katalogi konta (usługi serwera
// z jabber:iq:search albo jeden katalog z przeglądarki usług), formularz katalogu (XEP-0004 albo
// pola klasyczne), wyniki w tabeli, „Dodaj kontakt”. Konto sieci z wtyczki z katalogiem
// (`protocol.directory`) – rdzeń podaje jedną usługę pod domeną sieci, reszta bez zmian.
// Dane z sieci – tylko textContent i value.
"use strict";

const { invoke, listen, $, notice, ask, netOf } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const NS_SEARCH = "jabber:iq:search";

const view = { account: null, directories: [], directory: null, legacy: false, reader: null, results: null, picked: -1, probing: new Set() };
const status = (t) => { $("#status").textContent = t; };
/** Układ telefonu (etap 12d R2) – {renderResults}; null na komputerze. */
let phone = null;

function renderDirectories() {
  const sel = $("#directory");
  const { html, render: draw, repeat } = Lit;
  draw(repeat(view.directories, (d) => d, (d) => html`<option value=${d}>${d}</option>`), sel);
  if (view.directory) sel.value = view.directory;
}

async function chooseDirectory(jid) {
  view.directory = jid;
  view.reader = null;
  renderDirectories();
  HejkaForms.message($("#form"), tr("Pobieranie formularza…"));
  try {
    await invoke("service_query", { account: view.account, query: "search", jid, node: null });
  } catch (e) {
    notice(e);
  }
}

function addDirectory(jid) {
  if (view.directories.includes(jid)) return;
  view.directories.push(jid);
  renderDirectories();
  if (!view.directory) chooseDirectory(jid);
}

// Wyniki – szablon Lit (lit.js): nagłówek z kolumn formularza, wiersze z komórkami.
function renderResults() {
  const { html, render: draw, nothing } = Lit;
  const r = view.results;
  if (!r) { draw(nothing, $("#head")); draw(nothing, $("#rows")); if (phone) phone.renderResults(); return; }
  const open = Hejka.openEvent();
  draw(html`<tr>${r.columns.map(([, label]) => html`<th>${label}</th>`)}</tr>`, $("#head"));
  draw(r.rows.map((row, i) => html`<tr class=${i === view.picked ? "picked" : nothing}
    @click=${() => { view.picked = i; renderResults(); if (open === "click") addPicked(); }}
    @dblclick=${() => { if (open === "dblclick") { view.picked = i; addPicked(); } }}
    >${row.map((cell) => html`<td>${cell}</td>`)}</tr>`), $("#rows"));
  $("#add").disabled = view.picked < 0;
  if (phone) phone.renderResults();
}

/** JID i pseudonim zaznaczonego wyniku. */
function pickedContact(index = view.picked) {
  const r = view.results;
  if (!r || index < 0 || index >= r.rows.length) return null;
  const row = r.rows[index];
  const col = (names) => r.columns.findIndex(([v]) => names.includes(v.toLowerCase()));
  const j = col(["jid"]);
  const n = col(["nick", "nickname", "name", "first"]);
  return { jid: j >= 0 ? row[j] : "", name: n >= 0 ? row[n] : "" };
}

async function addPicked(index = view.picked) {
  const c = pickedContact(index);
  if (!c || !c.jid) return notice(tr("Wynik nie ma identyfikatora."));
  const v = await ask({ title: tr("Dodaj kontakt"), fields: [
    { name: "jid", label: tr("Identyfikator:"), value: c.jid },
    { name: "name", label: tr("Nazwa:"), value: c.name },
  ], validate: (v) => (v.jid.trim().includes("@") ? null : tr("Podaj identyfikator w postaci nazwa@serwer")) });
  if (!v) return;
  try {
    await invoke("contact_add", { account: view.account, jid: v.jid.trim(), name: v.name.trim() || null, group: null });
    // Sieć z wtyczki (np. GG) nie musi mieć próśb o dodanie.
    const done = netOf(v.jid.trim()) ? tr("Dodano {jid}.", { jid: v.jid.trim() }) : tr("Dodano {jid} – wysłano prośbę o autoryzację.", { jid: v.jid.trim() });
    if (phone) Hejka.m.snackbar(done); else notice(done);
  } catch (e) {
    if (phone) Hejka.m.snackbar(String(e)); else notice(e);
  }
}

listen("service-event", (p) => {
  if (p.account !== view.account) return;
  switch (p.type) {
    case "disco_items":
      if (p.jid === view.domain) for (const it of p.items.slice(0, 100)) {
        view.probing.add(it.jid);
        invoke("service_query", { account: view.account, query: "disco_info", jid: it.jid, node: null }).catch(() => {});
      }
      break;
    case "disco_info":
      if (view.probing.has(p.jid) && p.features.includes(NS_SEARCH)) addDirectory(p.jid);
      break;
    case "search_form":
      if (p.jid !== view.directory) return;
      view.legacy = p.legacy;
      view.reader = HejkaForms.render($("#form"), p.form, tr("Katalog nie ma pól wyszukiwania."));
      status("");
      break;
    case "search_results":
      if (p.jid !== view.directory) return;
      view.results = { columns: p.columns, rows: p.rows };
      view.picked = -1;
      renderResults();
      status(tr("Znaleziono: {count}", { count: p.rows.length }));
      break;
    case "failed":
      if (p.jid === view.directory && (p.query === "search")) {
        HejkaForms.message($("#form"), tr("Wyszukiwanie w tym katalogu jest obecnie niedostępne."));
        status(p.reason);
      }
      break;
    default:
  }
});

$("#form").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  if (!view.reader) return;
  status(tr("Wyszukiwanie…"));
  try {
    await invoke("service_submit", { account: view.account, query: "search", jid: view.directory,
      answer: view.reader.read(), legacy: view.legacy });
  } catch (e) {
    status("");
    notice(e);
  }
});
$("#directory").addEventListener("change", () => chooseDirectory($("#directory").value));
$("#clear").addEventListener("click", () => {
  if (view.reader) view.reader.clear();
  view.results = null;
  view.picked = -1;
  renderResults();
  status("");
});
$("#add").addEventListener("click", () => addPicked());
$("#account").addEventListener("change", () => start({ account: Number($("#account").value), jid: "" }));
$("#close").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape" && !ev.target.closest("dialog")) appWindow.close(); });

async function start(t) {
  try {
    const accounts = await invoke("online_accounts");
    const sel = $("#account");
    const { html, render: draw, repeat } = Lit;
    draw(repeat(accounts, ([id]) => id, ([id, jid]) => html`<option value=${id}>${Hejka.accountName(jid)}</option>`), sel);
    sel.hidden = accounts.length < 2;
    if (!accounts.length) return status(tr("Połącz się z serwerem."));
    const acc = accounts.find(([id]) => t && id === t.account) || accounts[0];
    sel.value = String(acc[0]);
    view.account = acc[0];
    view.directories = [];
    view.directory = null;
    view.results = null;
    view.probing = new Set();
    renderResults();
    if (t && t.jid) return addDirectory(t.jid);
    // Katalogi z usług serwera konta.
    view.domain = acc[1].split("@")[1];
    HejkaForms.message($("#form"), tr("Szukanie katalogów na serwerze…"));
    await invoke("service_query", { account: view.account, query: "disco_items", jid: view.domain, node: null });
  } catch (e) {
    notice(e);
  }
}

// ------------------------------------------------------------------ układ telefonu (etap 12d R2)
// Poziom 1: konto (przy kilku), sposób wyszukiwania, formularz katalogu i „Szukaj” (K3). Wyniki – poziom wyżej
// jako lista (K2): dotknięcie dodaje kontakt (to samo pytanie co „Dodaj kontakt”).
function mobileLayout() {
  const M = Hejka.m;
  const mv = M.view();
  const results = M.list({ label: tr("Wyniki"), empty: { text: tr("Brak wyników") }, row: ({ row, i }) => {
    const c = pickedContact(i);
    const title = (c && (c.name || c.jid)) || row.filter(Boolean).join(" · ");
    const sub = c && c.name && c.jid ? c.jid : "";
    return { title, sub, avatar: c && c.jid ? c.jid : null, icon: "contact-add", open: () => addPicked(i) };
  } });
  const form = Hejka.node(Lit.html`<div class="m-search-form">${[$("#account"), $("#directory").closest("label"), $("#form"), $("#status")]}</div>`);
  mv.push({ title: tr("Wyszukaj kontakty"), body: [form, M.primary({ label: tr("Szukaj"), icon: "search",
    run: () => $("#form").requestSubmit() })],
    actions: [{ icon: "delete", label: tr("Wyczyść"), run: () => $("#clear").click() }] });
  phone = {
    renderResults() {
      const rows = view.results ? view.results.rows : [];
      results.update(rows.map((row, i) => ({ row, i })));
      if (!view.results) { if (mv.depth() > 1) mv.reset(); return; }
      if (mv.depth() < 2) mv.push({ title: tr("Wyniki ({count})", { count: rows.length }), body: [results.el] });
      else mv.top().setTitle(tr("Wyniki ({count})", { count: rows.length }));
    },
  };
}
Hejka.m.whenActive(mobileLayout);

listen("service-target", start);
invoke("service_target", { window: "search" }).then(start).catch(notice);
