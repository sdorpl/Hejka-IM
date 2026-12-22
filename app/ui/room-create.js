// Okno „Utwórz nowy pokój rozmów”: konto, identyfikator, pseudonim, serwer pokoi.
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
let defaults = { accounts: [] };

$("#account").addEventListener("change", () => {
  const jid = (defaults.accounts.find(([id]) => String(id) === $("#account").value) || [0, ""])[1];
  const [local, domain] = jid.split("@");
  $("#nick").value = local || "";
  if (domain) $("#server").value = `conference.${domain}`;
});

// Cel z listy pokoi rozmów: konto i serwer pokoi, na którym powstanie pokój.
function applyTarget(t) {
  if (!t) return;
  if (defaults.accounts.some(([id]) => id === t.account)) {
    $("#account").value = String(t.account);
    $("#account").dispatchEvent(new Event("change"));
  }
  $("#server").value = t.server;
}
listen("create-target", applyTarget);

$("#create").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  if (!$("#account").value) return notice(tr("Brak połączonego konta"));
  try {
    await invoke("room_create", {
      account: Number($("#account").value), name: $("#name").value, nick: $("#nick").value,
      server: $("#server").value, showConfig: $("#show-config").checked,
    });
    appWindow.close();
  } catch (e) {
    notice(e);
  }
});

$("#cancel").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape") appWindow.close(); });

(async () => {
  try {
    defaults = await invoke("room_defaults");
    const { html, render, repeat } = Lit;
    // Lista kont – szablon Lit (lit.js).
    render(repeat(defaults.accounts, ([id]) => id, ([id, jid]) =>
      html`<option value=${id}>${Hejka.accountName(jid)}</option>`), $("#account"));
    $("#nick").value = defaults.nick;
    $("#server").value = defaults.server;
    // Propozycja identyfikatora jak we wzorze: „Pokój-NNNN”.
    $("#name").value = `pokoj-${String(Math.floor(Math.random() * 10000)).padStart(4, "0")}`;
    if (!defaults.accounts.length) notice(tr("Połącz się z serwerem, aby utworzyć pokój."));
    applyTarget(await invoke("room_create_target"));
  } catch (e) {
    notice(e);
  }
  $("#name").focus();
  $("#name").select();
})();
