// Okno „Import / Eksport kontaktów” (wzór frmImpExp, 428×373): zakładki Import / Eksport / Inne,
// lista możliwości i przycisk wykonania; zmiany listy kontaktów trafiają najpierw do „Listy zadań”.
// Poza wbudowanymi – format własnej sieci konta z dodatku (`impexp` w opisie dodatku).
"use strict";

const { invoke, $, h, notice, ask } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const TABS = {
  import: {
    lead: tr("Możliwe opcje importu kontaktów:"), run: tr("Importuj"),
    options: [
      { id: "json", label: tr("Z pliku Hejka IM (.json)"), desc: tr("Plik z eksportu kontaktów tego programu") },
      { id: "csv", label: tr("Z pliku CSV"), desc: tr("Kolumny: jid, nazwa, grupy (rozdzielone średnikiem)") },
      { id: "copy", label: tr("Z innego mojego konta"), desc: tr("Kopiuje kontakty i grupy z wybranego konta") },
    ],
  },
  export: {
    lead: tr("Możliwe opcje eksportu kontaktów:"), run: tr("Eksportuj"),
    options: [
      { id: "json", label: tr("Do pliku Hejka IM (.json)"), desc: tr("Pełna lista z nazwami i grupami – do importu") },
      { id: "csv", label: tr("Do pliku CSV"), desc: tr("Do arkusza kalkulacyjnego albo innego programu") },
    ],
  },
  other: {
    lead: tr("Możliwe inne opcje zarządzania kontaktami:"), run: tr("Wykonaj"),
    options: [
      { id: "remove_unauthorized", label: tr("Usuń kontakty bez autoryzacji"),
        desc: tr("Kontakty, które nie widzą Twojego stanu i których stanu nie widzisz") },
      { id: "request_authorization", label: tr("Poproś ponownie o autoryzację"),
        desc: tr("Kontakty, których stanu nie widzisz") },
    ],
  },
};

let phone = null;
const view = { tab: "import", picked: 0, accounts: [], net: null };

/** Możliwości zakładki: wbudowane i – dla konta sieci z dodatku – w formacie tej sieci. */
function options(tab = view.tab) {
  const list = TABS[tab].options;
  if (!view.net || !view.net[tab]) return list;
  const name = view.net.name;
  return [...list, tab === "import"
    ? { id: "network", label: tr("Z pliku sieci {name}", { name }), desc: tr("Lista kontaktów w formacie tej sieci") }
    : { id: "network", label: tr("Do pliku sieci {name}", { name }), desc: tr("Lista kontaktów w formacie tej sieci") }];
}

async function loadNetwork() {
  const id = account();
  const net = id ? await invoke("impexp_network", { account: id }).catch(() => null) : null;
  if (id !== account()) return;
  view.net = net;
  view.picked = Math.min(view.picked, options().length - 1);
  render();
}

// Lista możliwości i kont – szablony Lit (lit.js).
function render() {
  const { html, render: draw, repeat, nothing } = Lit;
  const tab = TABS[view.tab];
  document.querySelectorAll("#tabs button").forEach((b) => b.classList.toggle("active", b.dataset.tab === view.tab));
  $("#lead").textContent = tab.lead;
  $("#run").textContent = tab.run;
  draw(repeat(options(), (o) => `${view.tab}:${o.id}`, (o, i) => html`<li
    class=${i === view.picked ? "picked" : nothing}
    @click=${() => { view.picked = i; render(); if (Hejka.openEvent() === "click") run(); }}
    @dblclick=${() => { if (Hejka.openEvent() === "dblclick") { view.picked = i; run(); } }}
    ><b>${o.label}</b><div class="dim">${o.desc}</div></li>`), $("#options"));
  if (phone) phone.render();
}

async function loadAccounts() {
  const { html, render: draw, repeat } = Lit;
  try {
    view.accounts = await invoke("accounts_list");
  } catch (e) {
    notice(e);
  }
  const sel = $("#account");
  const before = sel.value;
  draw(repeat(view.accounts, (a) => a.id, (a) =>
    html`<option value=${a.id} ?selected=${String(a.id) === before}>${Hejka.accountName(a.jid)}</option>`), sel);
  if (before && view.accounts.some((a) => String(a.id) === before)) sel.value = before;
  $("#account-row").hidden = view.accounts.length < 2;
  await loadNetwork();
}

const account = () => Number($("#account").value);

/** Plik kontaktów: bajty w treści wywołania, konto i nazwa w nagłówkach. */
function importFile(csv) {
  const android = /Android/i.test(navigator.userAgent);
  const input = h("input", { type: "file", accept: android ? null : csv ? ".csv,text/csv" : ".json,application/json", hidden: true });
  input.addEventListener("change", async () => {
    const file = input.files && input.files[0];
    input.remove();
    if (!file) return;
    if (file.size > 4 * 1024 * 1024) return notice(tr("Plik jest za duży (najwięcej 4 MiB)"));
    try {
      const name = csv && !/\.csv$/i.test(file.name) ? `${file.name}.csv` : file.name;
      await window.__TAURI__.core.invoke("impexp_import_bytes", await Hejka.fileBody(file),
        { headers: { "x-account": String(account()), "x-file-name": encodeURIComponent(name) } });
    } catch (e) {
      notice(e);
    }
  });
  document.body.append(input);
  input.click();
}

async function copyFrom() {
  const others = view.accounts.filter((a) => a.id !== account());
  if (!others.length) return notice(tr("Do kopiowania potrzebne są co najmniej dwa konta."));
  const v = await ask({
    title: tr("Kopiuj kontakty"),
    text: tr("Kontakty trafią na konto {jid}.", { jid: view.accounts.find((a) => a.id === account()).jid }),
    fields: [{ name: "from", label: tr("Z konta"), type: "select", value: others[0].id, options: others.map((a) => [a.id, Hejka.accountName(a.jid)]) }],
    ok: tr("Dalej"),
  });
  if (v) await invoke("impexp_copy", { from: Number(v.from), to: account() });
}

async function run() {
  if (!view.accounts.length) return notice(tr("Najpierw dodaj konto Jabber."));
  const o = options()[view.picked];
  try {
    if (o.id === "network") {
      await invoke("impexp_network_run", { account: account(), export: view.tab === "export" });
    } else if (view.tab === "import") {
      if (o.id === "copy") await copyFrom(); else importFile(o.id === "csv");
    } else if (view.tab === "export") {
      await invoke("impexp_export", { account: account(), csv: o.id === "csv", jids: null });
    } else {
      await invoke("impexp_cleanup", { account: account(), what: o.id });
    }
  } catch (e) {
    notice(e);
  }
}

$("#tabs").addEventListener("click", (ev) => {
  const b = ev.target.closest("[data-tab]");
  if (!b) return;
  view.tab = b.dataset.tab;
  view.picked = 0;
  render();
});
$("#account").addEventListener("change", loadNetwork);
$("#run").addEventListener("click", run);
$("#close").addEventListener("click", () => appWindow.close());
// Klawiatura: ↑/↓ – wybór możliwości, ←/→ – zakładka, Enter – wykonanie, Esc – zamknięcie.
const TAB_ORDER = Object.keys(TABS);
document.addEventListener("keydown", (ev) => {
  if (document.querySelector("dialog[open]")) return;
  if (ev.key === "Escape") return appWindow.close();
  if (ev.target.closest("select, input")) return;
  const n = options().length;
  if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
    view.picked = (view.picked + (ev.key === "ArrowDown" ? 1 : -1) + n) % n;
  } else if (ev.key === "ArrowLeft" || ev.key === "ArrowRight") {
    const i = TAB_ORDER.indexOf(view.tab) + (ev.key === "ArrowRight" ? 1 : -1);
    view.tab = TAB_ORDER[(i + TAB_ORDER.length) % TAB_ORDER.length];
    view.picked = 0;
  } else if (ev.key === "Enter") {
    ev.preventDefault();
    return run();
  } else {
    return;
  }
  ev.preventDefault();
  render();
});

// ------------------------------------------------------------------ układ telefonu (etap 12d R5)
// Jeden poziom: konto (przy kilku), a pod nim wszystkie możliwości w trzech sekcjach – dotknięcie wykonuje.
Hejka.m.whenActive(() => {
  const M = Hejka.m;
  const heads = { import: tr("Import"), export: tr("Eksport"), other: tr("Inne") };
  const icons = { import: "open", export: "save", other: "edit" };
  const lists = Object.keys(TABS).map((tab) => [tab, M.list({ label: heads[tab],
    row: (o) => ({ title: o.label, sub: o.desc, icon: icons[tab], open: () => {
      view.tab = tab;
      view.picked = options().findIndex((x) => x.id === o.id);
      run();
    } }) })]);
  phone = { render() { for (const [tab, l] of lists) l.update(options(tab)); } };
  M.view().push({ title: tr("Import / Eksport kontaktów"),
    body: [$("#account-row"), ...lists.flatMap(([tab, l]) => [h("h2", { class: "m-section" }, heads[tab]), l.el])] });
  phone.render();
});

Hejka.listen("accounts-changed", loadAccounts);
loadAccounts();
render();
