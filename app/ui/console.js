// Konsola XML: podgląd strof (hasła maskuje rdzeń) i wysyłanie własnych. Tylko textContent.
"use strict";

const { invoke, listen, $, notice, time } = Hejka;
const MAX_ENTRIES = 2000;
let accounts = [];
let entries = [];
let nextId = 1;

// Lista kont i dziennik XML – szablony Lit (lit.js).
function renderLog() {
  const { html, render, repeat } = Lit;
  render(repeat(entries, (e) => e.id, (e) => html`<div class=${`xml ${e.incoming ? "in" : "out"}`}>
    <div class="xml-head">${time(e.time)} ${e.incoming ? tr("◀ od serwera") : tr("▶ do serwera")} (${jidOf(e.account)})</div>
    <div class="xml-body">${e.xml}</div>
  </div>`), $("#log"));
}

async function loadAccounts() {
  const { html, render, repeat } = Lit;
  try {
    accounts = await invoke("accounts_list");
  } catch (e) {
    notice(e);
  }
  const sel = $("#account");
  const keep = sel.value;
  render(repeat(accounts, (a) => a.id, (a) => html`<option value=${a.id}>${Hejka.accountName(a.jid)}</option>`), sel);
  if (keep && accounts.some((a) => String(a.id) === keep)) sel.value = keep;
  renderLog();
}

function jidOf(id) {
  const a = accounts.find((x) => x.id === id);
  return a ? a.jid : tr("konto {id}", { id });
}

listen("console-xml", ({ account, incoming, xml, time: t }) => {
  if ($("#pause").checked) return;
  const log = $("#log");
  const atEnd = log.scrollHeight - log.scrollTop - log.clientHeight < 40;
  entries.push({ id: nextId++, account, incoming, xml, time: t });
  if (entries.length > MAX_ENTRIES) entries.splice(0, entries.length - MAX_ENTRIES);
  renderLog();
  if (atEnd) log.scrollTop = log.scrollHeight;
});

async function send() {
  const xml = $("#raw").value.trim();
  if (!xml) return;
  try {
    await invoke("console_send", { account: Number($("#account").value), xml });
    $("#raw").value = "";
  } catch (e) {
    notice(e);
  }
}

$("#send").addEventListener("click", send);
$("#raw").addEventListener("keydown", (ev) => {
  if (ev.key === "Enter" && ev.ctrlKey) { ev.preventDefault(); send(); }
});
$("#clear").addEventListener("click", () => { entries = []; renderLog(); });
listen("accounts-changed", loadAccounts);
loadAccounts();
$("#raw").focus();
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") window.__TAURI__.window.getCurrentWindow().close();
});

// ------------------------------------------------------------------ układ telefonu (etap 12d R5)
// Narzędzie zaawansowane: pasek widoku z „Wyczyść”, dziennik i pole wysyłki jak dotąd.
Hejka.m.whenActive(() => Hejka.m.adopt({ title: tr("Konsola XML"),
  actions: [{ icon: "delete", label: tr("Wyczyść"), run: () => $("#clear").click() }] }));
