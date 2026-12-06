// Okno rozmów z zakładkami. Treść wiadomości i nazwy – tylko textContent (Hejka.h).
"use strict";

const { invoke, listen, $, h, CHAT_STATES, notice, popup, time } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const view = {
  chats: [], // ChatView z rdzenia
  active: null, // klucz "konto|jid"
  settings: null,
  typingSent: null, // stan pisania wysłany w aktywnej rozmowie
  typingTimer: 0,
};

const key = (c) => `${c.account}|${c.jid}`;
const current = () => view.chats.find((c) => key(c) === view.active);

async function load() {
  try {
    const [chats, settings] = await Promise.all([invoke("chat_list"), invoke("settings_get")]);
    view.chats = chats;
    view.settings = settings;
  } catch (e) {
    notice(e);
  }
  if (!current() && view.chats.length) view.active = key(view.chats[view.chats.length - 1]);
  render();
}

function render() {
  renderTabs();
  renderMessages();
  renderStatus();
}

function renderTabs() {
  $("#tab-strip").replaceChildren(...view.chats.map((c) => {
    const k = key(c);
    return h("div", {
      class: `tab${k === view.active ? " active" : ""}${c.unread ? " unread" : ""}`, role: "tab", title: c.jid,
      onclick: () => activate(k),
      onauxclick: (ev) => { if (ev.button === 1) closeTab(c); },
    },
    h("span", { class: "status-dot", dataset: { status: c.availability } }),
    h("span", { class: "tab-name" }, c.unread ? `${c.name} (${c.unread})` : c.name),
    h("button", { type: "button", class: "tab-close", title: "Zamknij",
      onclick: (ev) => { ev.stopPropagation(); closeTab(c); } }, "×"));
  }));
}

function lineNode(c, line) {
  return h("div", { class: `msg ${line.incoming ? "in" : "out"}${line.history ? " history" : ""}` },
    h("div", { class: "msg-head" },
      h("span", { class: "msg-who" }, line.incoming ? c.name : "Ja"),
      h("span", { class: "msg-time" }, time(line.time))),
    h("div", { class: "msg-body" }, line.body));
}

function renderMessages() {
  const c = current();
  const box = $("#messages");
  box.replaceChildren(...(c ? c.lines.map((l) => lineNode(c, l)) : []));
  box.scrollTop = box.scrollHeight;
}

function renderStatus() {
  const c = current();
  const typing = c && c.typing && view.settings && view.settings.chat.show_typing ? CHAT_STATES[c.typing] : "";
  $("#typing").textContent = typing || "";
  const last = c && c.lines.length ? c.lines[c.lines.length - 1] : null;
  $("#last-time").textContent = last ? time(last.time) : "";
  const title = c ? [c.name, c.jid, c.status].filter(Boolean).join(" - ") : "Rozmowa";
  document.title = title;
  appWindow.setTitle(title).catch(() => {});
}

function activate(k) {
  if (view.active !== k) stopTyping();
  view.active = k;
  const c = current();
  if (c && c.unread) {
    c.unread = 0;
    invoke("chat_read", { account: c.account, jid: c.jid }).catch(() => {});
  }
  render();
  $("#input").focus();
}

async function closeTab(c) {
  if (key(c) === view.active) stopTyping();
  try {
    await invoke("chat_close", { account: c.account, jid: c.jid });
  } catch (e) {
    notice(e);
  }
  const i = view.chats.indexOf(c);
  view.chats.splice(i, 1);
  if (!view.chats.length) return appWindow.close();
  if (key(c) === view.active) view.active = key(view.chats[Math.min(i, view.chats.length - 1)]);
  render();
}

// ------------------------------------------------------------------ wysyłanie i stan pisania

function sendTyping(state) {
  const c = current();
  if (!c || view.typingSent === state) return;
  view.typingSent = state;
  invoke("chat_typing", { account: c.account, jid: c.jid, typing: state }).catch(() => {});
}

function stopTyping() {
  clearTimeout(view.typingTimer);
  if (view.typingSent === "composing") sendTyping("paused");
  view.typingSent = null;
}

$("#input").addEventListener("input", () => {
  if (!$("#input").value) return stopTyping();
  sendTyping("composing");
  clearTimeout(view.typingTimer);
  view.typingTimer = setTimeout(() => sendTyping("paused"), 5000);
});

$("#input").addEventListener("keydown", (ev) => {
  if (ev.key !== "Enter" || ev.isComposing) return;
  const onEnter = !view.settings || view.settings.chat.send_on_enter;
  // Enter wysyła, Shift+Enter – nowy wiersz; przy wyłączonej opcji wysyła Ctrl+Enter.
  const send = onEnter ? !ev.shiftKey && !ev.ctrlKey : ev.ctrlKey;
  if (!send) return;
  ev.preventDefault();
  sendMessage();
});

async function sendMessage() {
  const c = current();
  const input = $("#input");
  const body = input.value;
  if (!c || !body.trim()) return;
  clearTimeout(view.typingTimer);
  try {
    const line = await invoke("chat_send", { account: c.account, jid: c.jid, body });
    view.typingSent = "active";
    input.value = "";
    appendLine(c, line);
  } catch (e) {
    notice(e);
  }
}

function appendLine(c, line) {
  if (c.lines.some((l) => l.id === line.id)) return;
  c.lines.push(line);
  if (c.lines.length > 500) c.lines.shift();
  if (key(c) === view.active) {
    const box = $("#messages");
    const atEnd = box.scrollHeight - box.scrollTop - box.clientHeight < 40;
    box.append(lineNode(c, line));
    while (box.children.length > 500) box.firstElementChild.remove();
    if (atEnd || !line.incoming) box.scrollTop = box.scrollHeight;
    renderStatus();
  }
}

// ------------------------------------------------------------------ pasek narzędzi i lista zakładek

document.addEventListener("click", (ev) => {
  const b = ev.target.closest("[data-tool]");
  if (!b) return;
  const c = current();
  if (b.dataset.tool === "history" && c) {
    invoke("open_archive", { account: c.account, jid: c.jid }).catch(notice);
  }
  if (b.dataset.tool === "clear" && c) {
    $("#messages").replaceChildren();
    c.lines = [];
  }
});

$("#tab-list").addEventListener("click", (ev) => {
  ev.stopPropagation();
  const r = ev.currentTarget.getBoundingClientRect();
  popup(view.chats.map((c) => ({ label: c.name, checked: key(c) === view.active, action: () => activate(key(c)) })),
    r.left, r.top - 4 - 22 * view.chats.length);
});

document.addEventListener("keydown", (ev) => {
  if (ev.ctrlKey && ev.key === "Tab" && view.chats.length > 1) {
    ev.preventDefault();
    const i = view.chats.findIndex((c) => key(c) === view.active);
    const n = (i + (ev.shiftKey ? -1 : 1) + view.chats.length) % view.chats.length;
    activate(key(view.chats[n]));
  } else if (ev.ctrlKey && ev.key.toLowerCase() === "w") {
    ev.preventDefault();
    const c = current();
    if (c) closeTab(c);
  }
});

// ------------------------------------------------------------------ zdarzenia rdzenia

listen("chat-line", async ({ account, jid, line }) => {
  let c = view.chats.find((x) => x.account === account && x.jid === jid);
  if (!c) {
    await load();
    c = view.chats.find((x) => x.account === account && x.jid === jid);
    if (!view.active && c) activate(key(c));
    return;
  }
  appendLine(c, line);
  if (line.incoming) {
    c.typing = null;
    if (key(c) === view.active && document.hasFocus()) invoke("chat_read", { account, jid }).catch(() => {});
    else c.unread += 1;
    renderTabs();
    renderStatus();
  }
});

listen("chat-state", ({ account, jid, state }) => {
  const c = view.chats.find((x) => x.account === account && x.jid === jid);
  if (!c) return;
  c.typing = state;
  if (key(c) === view.active) renderStatus();
});

listen("chat-focus", async ({ account, jid }) => {
  await load();
  activate(`${account}|${jid}`);
});

listen("roster-changed", async () => {
  // Nazwy i stany rozmówców; wiersze zostają (lista z rdzenia jest ta sama).
  try {
    const fresh = await invoke("chat_list");
    for (const c of view.chats) {
      const f = fresh.find((x) => key(x) === key(c));
      if (f) Object.assign(c, { name: f.name, availability: f.availability, status: f.status });
    }
    renderTabs();
    renderStatus();
  } catch (_) {
    /* okno zamykane */
  }
});

listen("settings-changed", async () => {
  try {
    view.settings = await invoke("settings_get");
  } catch (_) { /* bez zmian */ }
});

window.addEventListener("focus", () => {
  const c = current();
  if (c && c.unread) activate(key(c));
});

load().then(() => $("#input").focus());
