// Lista zablokowanych: zmiany zbierane w oknie, „OK” wysyła je na serwer (XEP-0191); w układzie telefonu – od razu.
"use strict";

const { invoke, listen, $, h, notice, ask } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const view = { accounts: [], account: null, server: [], list: [], picked: -1, loaded: false };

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

// Lista – szablon Lit (lit.js): przy każdej zmianie cały szablon, Lit poprawia w DOM tylko to, co się zmieniło.
function render() {
  const { html, render: draw, repeat, classMap } = Lit;
  draw(view.list.length
    ? repeat(view.list, (j) => j, (j, i) => html`<li class=${classMap({ picked: i === view.picked })}
        @click=${() => { view.picked = i; render(); }}>${j}</li>`)
    : html`<li class="empty">${tr("Nikt nie jest zablokowany")}</li>`, $("#list"));
  if (phone) phone.render();
}

$("#add").addEventListener("click", async () => {
  const v = await ask({ title: tr("Dodaj"), fields: [{ name: "jid", label: tr("Identyfikator albo serwer"), max: 3071,
    placeholder: tr("nazwa@serwer.pl") }], validate: (v) => (v.jid.trim() ? null : tr("Podaj identyfikator")) });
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

// Układ telefonu (nowy interfejs, etap 12d R0 – mobile.js): przy kilku kontach poziom „Konta” → lista konta;
// lista (K2) z „⋮” Odblokuj, „Zablokuj…” jako akcja główna (K3) z arkuszem pytania (K5). Zmiana idzie na serwer
// od razu (jak ustawienia na telefonie) z krótkim komunikatem i „Cofnij” (K10) – bez OK/Anuluj.
let phone = null;
function mobileLayout() {
  const M = Hejka.m;
  const mv = M.view();
  const blockedList = M.list({
    label: tr("Zablokowani"),
    row: (jid) => ({
      title: jid,
      sub: jid.includes("@") ? "" : tr("Cały serwer"),
      icon: "block",
      menu: () => [{ label: tr("Odblokuj"), icon: "delete", danger: true, action: () => setBlocked(jid, false) }],
      head: { name: jid, sub: jid.includes("@") ? tr("Zablokowany kontakt") : tr("Zablokowany serwer") },
    }),
    empty: { text: tr("Nikt nie jest zablokowany") },
  });
  const accountList = M.list({
    label: tr("Konta"),
    row: (a) => ({ title: Hejka.accountName(a.jid), icon: "account", open: () => openAccount(a) }),
    empty: { text: tr("Brak konta.") },
  });
  const accountTitle = () => {
    const a = view.accounts.find((x) => x.id === view.account);
    return view.accounts.length > 1 && a ? Hejka.accountName(a.jid) : tr("Lista zablokowanych");
  };
  const blockedLevel = () => ({ title: accountTitle(), body: [blockedList.el,
    M.primary({ label: tr("Zablokuj…"), icon: "block", run: () => addBlocked() })] });
  function openAccount(a) {
    view.account = a.id;
    $("#account").value = String(a.id);
    view.list = [];
    blockedList.update([]);
    mv.push(blockedLevel());
    load();
  }
  /** Blokada albo odblokowanie od razu na serwerze; „Cofnij” odwraca zmianę. */
  async function setBlocked(jid, block, undo = true) {
    try {
      await invoke("blocked_set", { account: view.account, jids: [jid], block });
    } catch (e) {
      return M.snackbar(String(e));
    }
    M.snackbar(block ? tr("Zablokowano: {jid}", { jid }) : tr("Odblokowano: {jid}", { jid }),
      undo ? { action: { label: tr("Cofnij"), run: () => setBlocked(jid, !block, false) } } : {});
    load();
  }
  async function addBlocked() {
    const v = await M.ask({ title: tr("Zablokuj"), text: tr("Kontakt albo cały serwer – nie dostaniesz od nich wiadomości."),
      ok: tr("Zablokuj"), fields: [{ name: "jid", label: tr("Identyfikator albo serwer"), max: 3071, placeholder: tr("nazwa@serwer.pl") }],
      validate: (v) => (v.jid.trim() ? null : tr("Podaj identyfikator")) });
    if (!v) return;
    const jid = v.jid.trim();
    if (view.server.includes(jid)) return M.snackbar(tr("{jid} jest już zablokowany", { jid }));
    setBlocked(jid, true);
  }
  phone = {
    render() { blockedList.update(view.list); },
    /** Konta znane – pierwszy poziom: lista kont (kilka) albo od razu zablokowani jedynego konta. */
    accounts() {
      if (view.accounts.length !== 1) {
        accountList.update(view.accounts);
        mv.push({ title: tr("Lista zablokowanych"), body: [accountList.el] });
      } else {
        mv.push(blockedLevel());
      }
    },
  };
  if (view.loaded) phone.accounts();
}
Hejka.m.whenActive(mobileLayout);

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
    await Hejka.protocolsReady; // nazwy kont sieci z wtyczek (`accountName`)
  } catch (e) {
    notice(e);
  }
  $("#account").replaceChildren(...view.accounts.map((a) => h("option", { value: a.id }, Hejka.accountName(a.jid))));
  $("#account-pick").hidden = view.accounts.length < 2;
  if (view.accounts.length) view.account = view.accounts[0].id;
  view.loaded = true;
  if (phone) phone.accounts();
  if (!view.accounts.length) return notice(tr("Brak konta."));
  load();
})();
