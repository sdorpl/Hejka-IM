// Lista zablokowanych: zmiany zbierane w oknie, „OK” wysyła je na serwer (XEP-0191).
"use strict";

const { invoke, listen, $, h, notice, ask } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const view = { accounts: [], account: null, server: [], list: [], picked: -1 };

async function load() {
  try {
    view.server = await invoke("blocked_list", { account: view.account });
  } catch (e) {
    notice(e);
    view.server = [];
  }
  view.list = [...view.server];
  view.picked = view.list.length ? 0 : -1;
  render();
}

function render() {
  $("#list").replaceChildren(...view.list.map((j, i) => h("li", {
    class: i === view.picked ? "picked" : null, onclick: () => { view.picked = i; render(); },
  }, j)));
  if (!view.list.length) $("#list").replaceChildren(h("li", { class: "empty" }, "Nikt nie jest zablokowany"));
}

$("#add").addEventListener("click", async () => {
  const v = await ask({ title: "Dodaj", fields: [{ name: "jid", label: "Identyfikator albo serwer", max: 3071,
    placeholder: "nazwa@serwer.pl" }], validate: (v) => (v.jid.trim() ? null : "Podaj identyfikator") });
  if (!v) return;
  const jid = v.jid.trim();
  if (!view.list.includes(jid)) view.list.push(jid);
  view.picked = view.list.indexOf(jid);
  render();
});

$("#remove").addEventListener("click", () => {
  if (view.picked < 0) return;
  view.list.splice(view.picked, 1);
  view.picked = Math.min(view.picked, view.list.length - 1);
  render();
});

$("#ok").addEventListener("click", async () => {
  const added = view.list.filter((j) => !view.server.includes(j));
  const removed = view.server.filter((j) => !view.list.includes(j));
  try {
    if (added.length) await invoke("blocked_set", { account: view.account, jids: added, block: true });
    if (removed.length) await invoke("blocked_set", { account: view.account, jids: removed, block: false });
    appWindow.close();
  } catch (e) {
    notice(e);
  }
});
$("#cancel").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape" && !document.querySelector("dialog[open]")) appWindow.close();
});
$("#account").addEventListener("change", () => { view.account = Number($("#account").value); load(); });
listen("blocklist-changed", (account) => { if (account === view.account) load(); });

(async () => {
  try {
    view.accounts = await invoke("accounts_list");
  } catch (e) {
    notice(e);
  }
  $("#account").replaceChildren(...view.accounts.map((a) => h("option", { value: a.id }, a.jid)));
  $("#account-pick").hidden = view.accounts.length < 2;
  if (!view.accounts.length) return notice("Brak konta.");
  view.account = view.accounts[0].id;
  load();
})();
