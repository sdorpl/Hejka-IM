// Własne awatary kont: lista kont z awatarami; „Zmień” otwiera edytor, „Usuń” zdejmuje awatar z serwera.
"use strict";

const { invoke, $, h, notice, confirm } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const view = { accounts: [], picked: 0 };

function render() {
  const list = $("#profile-list");
  if (!view.accounts.length) {
    list.replaceChildren(h("li", { class: "empty" }, "Brak kont"));
  } else {
    list.replaceChildren(...view.accounts.map((a, i) => h("li", {
      role: "option", class: i === view.picked ? "picked" : null, "aria-selected": String(i === view.picked),
      onclick: () => { view.picked = i; render(); },
      onopen: change,
    }, Hejka.avatarNode(a.jid, "avatar"), h("span", { class: "profile-jid" }, Hejka.accountName(a.jid)))));
  }
  // Konto sieci wtyczki bez zapisu awatara (`protocol.features` bez `avatar`) – przyciski szare.
  const a = picked();
  const p = a && Hejka.protocolOf(a.jid);
  const off = !a || Boolean(p && !Hejka.hasFeature(p, "avatar"));
  $("#change").disabled = off;
  $("#remove").disabled = off;
}

const picked = () => view.accounts[view.picked];

function change() {
  const a = picked();
  if (a && !$("#change").disabled) invoke("open_avatar_editor", { account: a.id }).catch(notice);
}

$("#change").addEventListener("click", change);
$("#remove").addEventListener("click", async () => {
  const a = picked();
  if (!a || !(await confirm("Usuń awatar", `Usunąć awatar konta ${a.jid} z serwera?`))) return;
  try {
    await invoke("avatar_remove", { account: a.id });
  } catch (e) {
    notice(e);
  }
});
$("#close").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape") appWindow.close(); });

(async () => {
  try {
    await Hejka.protocolsReady;
    view.accounts = await invoke("accounts_list");
  } catch (e) {
    notice(e);
  }
  render();
})();
