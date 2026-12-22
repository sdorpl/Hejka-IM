// Własne awatary kont: lista kont z awatarami; „Zmień” otwiera edytor, „Usuń” zdejmuje awatar z serwera.
"use strict";

const { invoke, $, notice, confirm } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const view = { accounts: [], picked: 0 };

// Lista kont z awatarami – szablon Lit (lit.js); awatar wypełniany raz na JID (ref).
function render() {
  const { html, render: draw, repeat, nothing, ref } = Lit;
  draw(view.accounts.length
    ? repeat(view.accounts, (a) => a.id, (a, i) => html`<li
        role="option"
        class=${i === view.picked ? "picked" : nothing}
        aria-selected=${String(i === view.picked)}
        @click=${() => { view.picked = i; render(); if (Hejka.openEvent() === "click") change(); }}
        @dblclick=${() => { if (Hejka.openEvent() === "dblclick") change(); }}>
        <span class="avatar avatar-img empty" aria-hidden="true"
          ${ref((el) => { if (el && (el.dataset.avatarJid ?? null) !== (a.jid || "")) Hejka.fillAvatar(el, a.jid); })}></span>
        <span class="profile-jid">${Hejka.accountName(a.jid)}</span>
      </li>`)
    : html`<li class="empty">${tr("Brak kont")}</li>`, $("#profile-list"));
  // Konto sieci wtyczki bez zapisu awatara (`protocol.features` bez `avatar`) – przyciski szare.
  const a = picked();
  const p = a && Hejka.protocolOf(a.jid);
  const off = !a || Boolean(p && !Hejka.hasFeature(p, "avatar"));
  $("#change").disabled = off;
  $("#remove").disabled = off;
  if (phone) phone.render();
}

const picked = () => view.accounts[view.picked];
/** Konto sieci wtyczki bez zapisu awatara. */
const noAvatar = (a) => { const p = Hejka.protocolOf(a.jid); return Boolean(p && !Hejka.hasFeature(p, "avatar")); };

function change() {
  const a = picked();
  if (a && !$("#change").disabled) invoke("open_avatar_editor", { account: a.id }).catch(notice);
}

// Układ telefonu (nowy interfejs, etap 12d R2 – mobile.js): konta z awatarami jako lista (K2) – dotknięcie
// otwiera edytor, „⋮” Zmień/Usuń; „Ustaw awatar…” jako akcja główna (K3; przy kilku kontach – wybór konta).
let phone = null;
function mobileLayout() {
  const M = Hejka.m;
  const mv = M.view();
  const edit = (a) => invoke("open_avatar_editor", { account: a.id }).catch((e) => M.snackbar(String(e)));
  async function drop(a) {
    if (!(await confirm(tr("Usuń awatar"), tr("Usunąć awatar konta {jid} z serwera?", { jid: Hejka.accountName(a.jid) }), tr("Usuń"), tr("Anuluj")))) return;
    try {
      await invoke("avatar_remove", { account: a.id });
      M.snackbar(tr("Awatar usunięty"));
    } catch (e) {
      M.snackbar(String(e));
    }
  }
  const list = M.list({
    label: tr("Konta"),
    row: (a) => noAvatar(a)
      ? { title: Hejka.accountName(a.jid), sub: tr("Ta sieć nie pozwala zmienić awatara"), avatar: a.jid, disabled: true }
      : { title: Hejka.accountName(a.jid), sub: tr("Dotknij, aby zmienić"), avatar: a.jid, open: () => edit(a),
        head: { jid: a.jid, name: Hejka.accountName(a.jid) },
        menu: () => [{ label: tr("Zmień…"), icon: "edit", bold: true, action: () => edit(a) },
          { label: tr("Usuń"), icon: "delete", danger: true, action: () => drop(a) }] },
    empty: { text: tr("Brak kont.") },
  });
  function pick() {
    const can = view.accounts.filter((a) => !noAvatar(a));
    if (can.length === 1) return edit(can[0]);
    if (!can.length) return M.snackbar(tr("Żadne konto nie pozwala zmienić awatara"));
    Hejka.popup(can.map((a) => ({ label: Hejka.accountName(a.jid), icon: "account", action: () => edit(a) })), 0, 0,
      { head: { name: tr("Ustaw awatar dla konta") } });
  }
  mv.push({ title: tr("Moje awatary"), body: [list.el, M.primary({ label: tr("Ustaw awatar…"), icon: "avatar", run: pick })] });
  phone = { render: () => list.update(view.accounts) };
  phone.render();
}
Hejka.m.whenActive(mobileLayout);

$("#change").addEventListener("click", change);
$("#remove").addEventListener("click", async () => {
  const a = picked();
  if (!a || !(await confirm(tr("Usuń awatar"), tr("Usunąć awatar konta {jid} z serwera?", { jid: a.jid })))) return;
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
