// Okno ustawień: pulpit kategorii i strony. Zmiany opcji czekają na OK/Zastosuj; konta
// zapisują się od razu (jak we wzorze – osobne okna edycji konta).
"use strict";

const { invoke, listen, $, h, notice, ask, confirm } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const view = { settings: null, draft: null, accounts: [], picked: -1 };
const PAGES = ["dashboard", "general", "chat", "accounts"];

function getPath(obj, path) {
  return path.split(".").reduce((o, k) => (o ? o[k] : undefined), obj);
}
function setPath(obj, path, value) {
  const keys = path.split(".");
  const last = keys.pop();
  keys.reduce((o, k) => o[k], obj)[last] = value;
}

function showPage(name) {
  if (!PAGES.includes(name)) name = "dashboard";
  for (const p of PAGES) $(`#page-${p}`).hidden = p !== name;
  $("#back").hidden = name === "dashboard";
  const title = name === "dashboard" ? "Ustawienia"
    : `Ustawienia – ${$(`#page-${name} h1`).textContent}`;
  appWindow.setTitle(title).catch(() => {});
}

async function load() {
  try {
    view.settings = await invoke("settings_get");
    view.draft = structuredClone(view.settings);
  } catch (e) {
    notice(e);
  }
  renderOptions();
  await loadAccounts();
}

function renderOptions() {
  if (!view.draft) return;
  document.querySelectorAll("[data-setting]").forEach((el) => {
    const v = getPath(view.draft, el.dataset.setting);
    if (el.type === "checkbox") el.checked = !!v;
    else el.value = v;
  });
}

document.querySelectorAll("[data-setting]").forEach((el) => {
  el.addEventListener("change", () => {
    if (el.type === "checkbox") return setPath(view.draft, el.dataset.setting, el.checked);
    const n = Math.round(Number(el.value));
    const v = Number.isFinite(n) ? Math.max(Number(el.min || 0), Math.min(Number(el.max || n), n)) : 0;
    el.value = v;
    setPath(view.draft, el.dataset.setting, v);
  });
});

async function apply() {
  const d = view.draft;
  try {
    view.settings = await invoke("settings_update", {
      patch: { show_offline: d.show_offline, show_descriptions: d.show_descriptions, chat: d.chat },
    });
    view.draft = structuredClone(view.settings);
    return true;
  } catch (e) {
    notice(e);
    return false;
  }
}

document.addEventListener("click", async (ev) => {
  const page = ev.target.closest("[data-page]");
  if (page && !page.disabled) return showPage(page.dataset.page);
  const bar = ev.target.closest("[data-bar]");
  if (!bar) return;
  if (bar.dataset.bar === "apply") await apply();
  else if (bar.dataset.bar === "ok") { if (await apply()) appWindow.close(); }
  else appWindow.close();
});
$("#back").addEventListener("click", () => showPage("dashboard"));

// ------------------------------------------------------------------ konta

async function loadAccounts() {
  try {
    view.accounts = await invoke("accounts_list");
  } catch (e) {
    notice(e);
  }
  if (view.picked >= view.accounts.length) view.picked = view.accounts.length - 1;
  if (view.picked < 0 && view.accounts.length) view.picked = 0;
  renderAccounts();
}

const TLS = { start_tls: "STARTTLS", direct: "TLS bezpośrednio", none: "bez szyfrowania (tylko lokalnie)" };

function renderAccounts() {
  $("#accounts-empty").hidden = view.accounts.length > 0;
  $("#account-list").hidden = view.accounts.length === 0;
  $("#account-list").replaceChildren(...view.accounts.map((a, i) => h("li", {
    class: i === view.picked ? "picked" : null,
    onclick: () => { view.picked = i; renderAccounts(); },
    ondblclick: () => editAccount(a),
  },
  h("span", {}, `${a.jid}/${a.resource}`),
  h("span", { class: "account-flags" },
    [a.auto_connect ? "łącz przy starcie" : "", a.has_password ? "" : "bez hasła"].filter(Boolean).join(", ")))));
}

const picked = () => view.accounts[view.picked];

function accountFields(a) {
  return [
    { name: "jid", label: "Identyfikator", value: a ? a.jid : "", placeholder: "nazwa@serwer.pl", max: 3071 },
    a ? null : { name: "password", label: "Hasło", type: "password", max: 1024 },
    { name: "resource", label: "Zasób", value: a ? a.resource : "Hejka", max: 1023 },
    { name: "priority", label: "Priorytet (−128…127)", value: a ? String(a.priority) : "0", max: 4 },
    { name: "host", label: "Serwer (puste – z DNS)", value: a && a.host ? a.host : "", max: 253 },
    { name: "port", label: "Port (puste – 5222)", value: a && a.port ? String(a.port) : "", max: 5 },
    { name: "tls", label: "Szyfrowanie", type: "select", value: a ? a.tls : "start_tls",
      options: Object.entries(TLS) },
    { name: "auto_connect", label: "Łącz przy starcie", type: "checkbox", value: a ? a.auto_connect : true },
  ].filter(Boolean);
}

/** Pola formularza → AccountDraft; liczby sprawdza tu, resztę rdzeń. */
function draftOf(v) {
  const priority = Number(v.priority || 0);
  if (!Number.isInteger(priority) || priority < -128 || priority > 127) throw "Priorytet musi być liczbą od −128 do 127";
  let port = null;
  if (v.port.trim()) {
    port = Number(v.port);
    if (!Number.isInteger(port) || port < 1 || port > 65535) throw "Port musi być liczbą od 1 do 65535";
  }
  return { jid: v.jid, resource: v.resource, priority, host: v.host.trim() || null, port,
    tls: v.tls, auto_connect: v.auto_connect };
}

async function addAccount() {
  await ask({ title: "Nowe konto Jabber", fields: accountFields(null), ok: "Dodaj",
    validate: async (v) => {
      try {
        const id = await invoke("account_add", { account: draftOf(v), password: v.password });
        if (v.auto_connect) invoke("account_connect", { id, online: true }).catch(notice);
        return null;
      } catch (e) {
        return e;
      }
    } });
  await loadAccounts();
}

async function editAccount(a) {
  if (!a) return;
  await ask({ title: "Edycja konta", fields: accountFields(a),
    text: "Zmiany obowiązują od następnego połączenia (połączone konto zostanie rozłączone).",
    validate: async (v) => {
      try {
        await invoke("account_update", { id: a.id, account: draftOf(v), password: null });
        return null;
      } catch (e) {
        return e;
      }
    } });
  await loadAccounts();
}

async function changePassword(a) {
  if (!a) return;
  await ask({ title: "Zmień hasło",
    text: `Hasło zapamiętane dla ${a.jid} (zmiana na serwerze – w kolejnym etapie).`,
    fields: [{ name: "password", label: "Hasło", type: "password", max: 1024 }],
    validate: async (v) => {
      try {
        await invoke("account_update", { id: a.id, account: draftOf({ ...a, priority: String(a.priority),
          host: a.host || "", port: a.port ? String(a.port) : "" }), password: v.password });
        return null;
      } catch (e) {
        return e;
      }
    } });
  await loadAccounts();
}

async function removeAccount(a) {
  if (!a) return;
  if (!await confirm("Usuń konto", `Czy na pewno usunąć konto ${a.jid} z programu?`)) return;
  try {
    await invoke("account_remove", { id: a.id });
  } catch (e) {
    notice(e);
  }
  await loadAccounts();
}

document.addEventListener("click", async (ev) => {
  const b = ev.target.closest("[data-acc]");
  if (!b) return;
  const a = picked();
  switch (b.dataset.acc) {
    case "add": return addAccount();
    case "edit": return editAccount(a);
    case "password": return changePassword(a);
    case "remove": return removeAccount(a);
    case "up":
    case "down":
      if (!a) return;
      try {
        if (await invoke("account_move", { id: a.id, up: b.dataset.acc === "up" })) {
          view.picked += b.dataset.acc === "up" ? -1 : 1;
        }
      } catch (e) {
        notice(e);
      }
      return loadAccounts();
  }
});

listen("settings-page", showPage);
listen("accounts-changed", loadAccounts);

showPage(location.hash.slice(1) || "dashboard");
load();

document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape" && !document.querySelector("dialog[open]")) appWindow.close();
});
