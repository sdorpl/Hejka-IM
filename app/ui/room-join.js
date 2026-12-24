// Okno „Dołącz do pokoju rozmów”: pokój, pseudonim, hasło, ostatnie wiadomości z serwera.
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

/** Układ telefonu: odświeżenie po nowym celu (`t`) albo wczytaniu danych; null – układ komputera. */
let phone = null;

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
  if (phone) phone(t);
  if (t.hint) {
    $("#password").select();
    $("#password").focus();
    return;
  }
  if (!phone) ($("#room").value ? $("#nick") : $("#room")).focus();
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

// ------------------------------------------------------------------ układ telefonu (etap 12d)
// Pola okna w formularzu K4; pokój wybrany z listy – nagłówek zamiast pola adresu; bez celu – ulubione pokoje do
// szybkiego wypełnienia. „Dołącz” na dole, „‹”/Wstecz = Anuluj.
Hejka.m.whenActive(() => {
  const M = Hejka.m;
  const { html, render, nothing } = Lit;
  const field = (id) => $(id).closest("label");
  const parts = { account: $("#account-pick"), room: field("#room"), nick: field("#nick"), password: field("#password"), history: field("#history") };
  const form = $("#join");
  $("#history").classList.add("m-switch"); // przed wyjęciem pól z dokumentu
  form.replaceChildren();
  const st = { target: null, account: null, favorites: [] };
  const favorites = M.list({ label: tr("Ulubione pokoje"), row: (r) => ({ title: r.name || r.room, icon: "favorite", room: true,
    sub: [r.name ? r.room : "", r.nick].filter(Boolean).join(" · "), open: () => {
      $("#room").value = r.room;
      if (r.nick) $("#nick").value = r.nick;
      form.requestSubmit();
    } }) });
  const join = M.primary({ label: tr("Dołącz"), icon: "rooms", run: () => form.requestSubmit() });
  const box = Hejka.node(html`<div class="m-form room-m"></div>`);
  function drawForm() {
    const t = st.target;
    parts.room.hidden = !!t;
    // Pokój z listy ma już swoje konto – inne sieci do niego nie wejdą.
    if (t && st.account != null) parts.account.hidden = true;
    // `render` w formularzu bez `replaceChildren` między rysowaniami – pola zostają tymi samymi elementami.
    render(html`${t ? html`<div class="room-m-head"><span class="m-row-icon m-row-room" data-icon="rooms" aria-hidden="true"></span><div
        class="m-row-text"><b class="room-m-name">${t.split("@")[0]}</b><span class="m-row-sub">${t}</span></div></div>` : nothing}
      ${t && $("#password").title ? html`<p class="error" role="alert">${$("#password").title}</p>` : nothing}
      ${parts.room}${parts.account}${parts.nick}${parts.password}${parts.history}`, form);
    favorites.el.hidden = head.hidden = !!t || !st.favorites.length;
  }
  const head = Hejka.node(html`<h2 class="m-section">${tr("Ulubione pokoje")}</h2>`);
  box.append(form);
  phone = (t) => {
    if (t && t.room) [st.target, st.account] = [t.room, t.account ?? null];
    drawForm();
  };
  M.view().push({ title: tr("Dołącz do pokoju"), body: [box, head, favorites.el, join] });
  drawForm();
  invoke("settings_get").then((s) => {
    st.favorites = s.favorite_rooms || [];
    favorites.update(st.favorites);
    drawForm();
  }).catch(() => {});
});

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
  if (!$("#room").value && !phone) $("#room").focus();
})();
