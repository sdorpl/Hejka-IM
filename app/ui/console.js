// Konsola XML: podgląd strof (hasła maskuje rdzeń) i wysyłanie własnych. Tylko textContent.
"use strict";

const { invoke, listen, $, h, notice, time } = Hejka;
const MAX_ENTRIES = 2000;
let accounts = [];

async function loadAccounts() {
  try {
    accounts = await invoke("accounts_list");
  } catch (e) {
    notice(e);
  }
  const sel = $("#account");
  const keep = sel.value;
  sel.replaceChildren(...accounts.map((a) => h("option", { value: a.id }, Hejka.accountName(a.jid))));
  if (keep && accounts.some((a) => String(a.id) === keep)) sel.value = keep;
}

function jidOf(id) {
  const a = accounts.find((x) => x.id === id);
  return a ? a.jid : `konto ${id}`;
}

listen("console-xml", ({ account, incoming, xml, time: t }) => {
  if ($("#pause").checked) return;
  const log = $("#log");
  const atEnd = log.scrollHeight - log.scrollTop - log.clientHeight < 40;
  log.append(h("div", { class: `xml ${incoming ? "in" : "out"}` },
    h("div", { class: "xml-head" }, `${time(t)} ${incoming ? "◀ od serwera" : "▶ do serwera"} (${jidOf(account)})`),
    h("div", { class: "xml-body" }, xml)));
  while (log.children.length > MAX_ENTRIES) log.firstElementChild.remove();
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
$("#clear").addEventListener("click", () => $("#log").replaceChildren());
listen("accounts-changed", loadAccounts);
loadAccounts();
$("#raw").focus();
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") window.__TAURI__.window.getCurrentWindow().close();
});

// ------------------------------------------------------------------ układ telefonu (etap 12d R5)
// Narzędzie zaawansowane: pasek widoku z „Wyczyść”, dziennik i pole wysyłki jak dotąd.
Hejka.m.whenActive(() => Hejka.m.adopt({ title: "Konsola XML",
  actions: [{ icon: "delete", label: "Wyczyść", run: () => $("#clear").click() }] }));
