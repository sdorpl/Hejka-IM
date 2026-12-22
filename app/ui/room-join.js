// Okno „Dołącz do pokoju rozmów”: pokój, pseudonim, hasło, ostatnie wiadomości z serwera.
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

// Lista kont – szablon Lit (lit.js).
function fillAccounts(accounts, pick) {
  const { html, render, repeat } = Lit;
  render(repeat(accounts, ([id]) => id, ([id, jid]) =>
    html`<option value=${id} ?selected=${id === pick}>${Hejka.accountName(jid)}</option>`), $("#account"));
  $("#account-pick").hidden = accounts.length < 2;
}

function apply(t) {
  if (!t) return;
  if (t.room) $("#room").value = t.room;
  if (t.password) $("#password").value = t.password;
  if (t.nick) $("#nick").value = t.nick;
  if (t.account != null) $("#account").value = String(t.account);
  // Po odmowie z braku hasła (wzór: hasło wpisuje się w oknie dołączania) – kursor w polu hasła,
  // tekst serwera tylko w podpowiedzi.
  $("#password").title = t.hint || "";
  if (t.hint) {
    $("#password").select();
    $("#password").focus();
    return;
  }
  ($("#room").value ? $("#nick") : $("#room")).focus();
}

$("#join").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  const account = Number($("#account").value);
  if (!$("#account").value) return notice(tr("Brak połączonego konta"));
  try {
    await invoke("room_join", {
      account, room: $("#room").value, nick: $("#nick").value,
      password: $("#password").value || null, history: $("#history").checked,
    });
    appWindow.close();
  } catch (e) {
    notice(e);
  }
});

$("#cancel").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape") appWindow.close(); });
listen("join-target", apply);

(async () => {
  try {
    const d = await invoke("room_defaults");
    fillAccounts(d.accounts, d.accounts.length ? d.accounts[0][0] : null);
    $("#nick").value = d.nick;
    if (!d.accounts.length) notice(tr("Połącz się z serwerem, aby dołączyć do pokoju."));
  } catch (e) {
    notice(e);
  }
  apply(await invoke("room_join_target").catch(() => null));
  if (!$("#room").value) $("#room").focus();
})();
