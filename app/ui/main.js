// Okno listy kontaktów. Dane z rdzenia trafiają do DOM wyłącznie przez textContent
// (bez innerHTML i eval) – nazwy i treści mogą pochodzić z sieci.
"use strict";

const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
const $ = (sel) => document.querySelector(sel);

const view = { settings: null, accounts: [] };

function showNotice(text) {
  const box = document.createElement("div");
  box.className = "notice";
  box.textContent = String(text);
  const close = document.createElement("button");
  close.type = "button";
  close.title = "Zamknij";
  close.textContent = "×";
  close.addEventListener("click", () => box.remove());
  box.append(close);
  $("#notices").append(box);
}

function render() {
  const first = view.accounts[0];
  $("#me-name").textContent = "Ja";
  $("#me-account").textContent = first ? `${first.jid}/${first.resource}` : "Brak konta";
  $("#empty").hidden = view.accounts.length > 0;
  $("#group").hidden = view.accounts.length === 0;
  const toggle = document.querySelector('[data-action="toggle-offline"]');
  if (view.settings) toggle.setAttribute("aria-checked", String(view.settings.show_offline));
}

async function refresh() {
  try {
    const [settings, accounts, notices] = await Promise.all([
      invoke("settings_get"),
      invoke("accounts_list"),
      invoke("notices_take"),
    ]);
    view.settings = settings;
    view.accounts = Array.isArray(accounts) ? accounts : [];
    notices.forEach(showNotice);
  } catch (e) {
    showNotice(e);
  }
  render();
}

// Menu: klik otwiera, klik poza menu albo Escape zamyka.
function closeMenus() {
  document.querySelectorAll(".menu.open").forEach((m) => {
    m.classList.remove("open");
    m.querySelector(".menu-items").hidden = true;
  });
}

document.querySelectorAll(".menu-title").forEach((title) => {
  title.addEventListener("click", (ev) => {
    ev.stopPropagation();
    const menu = title.parentElement;
    const wasOpen = menu.classList.contains("open");
    closeMenus();
    if (!wasOpen) {
      menu.classList.add("open");
      menu.querySelector(".menu-items").hidden = false;
    }
  });
});
document.addEventListener("click", closeMenus);
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") closeMenus();
});

const actions = {
  "add-account": () => {
    $("#account-form").reset();
    $("#account-error").textContent = "";
    $("#account-dialog").showModal();
    $("#account-form [name=jid]").focus();
  },
  "close-dialog": (el) => el.closest("dialog").close(),
  "toggle-offline": async () => {
    try {
      view.settings = await invoke("settings_update", {
        patch: { show_offline: !view.settings.show_offline },
      });
    } catch (e) {
      showNotice(e);
    }
    render();
  },
  about: async () => {
    try {
      const info = await invoke("app_info");
      $("#about-name").textContent = info.name;
      $("#about-version").textContent = `Wersja ${info.version}`;
    } catch (e) {
      showNotice(e);
    }
    $("#about-dialog").showModal();
  },
};

document.addEventListener("click", (ev) => {
  const el = ev.target.closest("[data-action]");
  if (!el || el.disabled) return;
  closeMenus();
  const fn = actions[el.dataset.action];
  if (fn) fn(el);
});

$("#account-form").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  const f = ev.target.elements;
  const account = {
    jid: f.jid.value,
    resource: f.resource.value,
    auto_connect: f.auto_connect.checked,
  };
  try {
    await invoke("account_add", { account, password: f.password.value });
    f.password.value = "";
    $("#account-dialog").close();
    await refresh();
  } catch (e) {
    $("#account-error").textContent = String(e);
  }
});

refresh();
