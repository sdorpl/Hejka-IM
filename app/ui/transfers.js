// Transfery plików (wzór: frmTransfers): lista wysyłanych i pobieranych plików z postępem, menu
// pozycji (Uruchom, Otwórz lokalizację pliku, Usuń), „Folder odebranych”, „Usuń zakończone”.
"use strict";

const { invoke, listen, $, h, notice, popup } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const view = { list: [], picked: null, settings: null };

const STATES = {
  negotiation: "Negocjacja", active: "W trakcie", finished: "Zakończono", aborted: "Przerwano",
  failure: "Błąd połączenia",
};

function size(n) {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let u = 0;
  while (v >= 1024 && u < units.length - 1) { v /= 1024; u += 1; }
  return `${v.toFixed(1).replace(".", ",")} ${units[u]}`;
}

function left(t) {
  if (t.state !== "active" || !t.speed || !t.size || t.done >= t.size) return "";
  const s = Math.round((t.size - t.done) / t.speed);
  return s >= 60 ? `${Math.floor(s / 60)} min ${s % 60} s` : `${s} s`;
}

function info(t) {
  const parts = [`${t.incoming ? "Pobieranie" : "Wysyłanie"} · ${t.jid}`];
  if (t.size) parts.push(`${size(t.done)} z ${size(t.size)}`);
  else if (t.done) parts.push(size(t.done));
  if (t.state === "active" && t.speed) parts.push(`${size(t.speed)}/s`);
  const l = left(t);
  if (l) parts.push(`pozostało ${l}`);
  if (t.error && t.state !== "finished") parts.push(t.error);
  return parts.join(" · ");
}

function render() {
  const box = $("#transfers");
  if (!view.list.length) {
    box.replaceChildren(h("li", { class: "empty" }, "Brak plików."));
  } else {
    box.replaceChildren(...view.list.slice().reverse().map((t) => {
      const pct = t.size ? Math.min(100, Math.round((t.done * 100) / t.size)) : 0;
      return h("li", {
        class: `transfer${view.picked === t.id ? " picked" : ""}`,
        dataset: { state: t.state, id: t.id },
        title: t.url || t.path || "",
        onclick: () => { view.picked = t.id; render(); },
        onopen: () => run(t),
        oncontextmenu: (ev) => { ev.preventDefault(); view.picked = t.id; render(); menu(t, ev.clientX, ev.clientY); },
      },
      h("span", { class: "transfer-icon" }, t.incoming ? "⬇" : "⬆"),
      h("span", { class: "transfer-name" }, t.name),
      h("span", { class: "transfer-state" }, STATES[t.state] || t.state),
      h("progress", { max: 100, value: t.state === "finished" ? 100 : pct }),
      h("span", { class: "transfer-info" }, info(t)));
    }).map((li) => Hejka.moreButton(li, li, "Polecenia transferu")));
  }
  const inc = view.list.filter((t) => t.incoming && !done(t)).length;
  const out = view.list.filter((t) => !t.incoming && !done(t)).length;
  $("#transfer-status").textContent = inc || out
    ? `Transfery: przychodzące ${inc}, wychodzące ${out}`
    : "Brak aktywnych transferów.";
}

const done = (t) => ["finished", "aborted", "failure"].includes(t.state);
const openable = (t) => t.incoming && t.state === "finished";

function run(t) {
  if (openable(t)) invoke("transfer_open", { id: t.id }).catch(notice);
}

function menu(t, x, y) {
  popup([
    { label: "Uruchom", icon: "open", bold: true, disabled: !openable(t), action: () => run(t) },
    { label: "Otwórz lokalizację pliku", icon: "search", disabled: !openable(t),
      action: () => invoke("transfer_reveal", { id: t.id }).catch(notice) },
    null,
    { label: done(t) ? "Usuń" : "Przerwij", icon: "delete",
      action: () => invoke("transfer_remove", { id: t.id }).catch(notice) },
  ], x, y);
}

async function load() {
  view.list = await invoke("transfers_list").catch(() => []);
  render();
}

$("#incoming-folder").addEventListener("click", () => invoke("incoming_folder_open").catch(notice));
$("#clear-done").addEventListener("click", () => invoke("transfers_clear_done").catch(notice));
$("#clear-menu").addEventListener("click", (ev) => {
  const r = ev.currentTarget.getBoundingClientRect();
  const on = Boolean(view.settings && view.settings.transfers && view.settings.transfers.auto_clear);
  popup([{ label: "Zawsze usuwaj przy zamykaniu okna", checked: on, action: async () => {
    try {
      const t = { ...(view.settings.transfers || {}), auto_clear: !on };
      view.settings = await invoke("settings_update", { patch: { transfers: t } });
    } catch (e) { notice(e); }
  } }], r.left, r.bottom);
});

async function close() {
  if (view.settings && view.settings.transfers && view.settings.transfers.auto_clear) {
    await invoke("transfers_clear_done").catch(() => {});
  }
  appWindow.close();
}
$("#close").addEventListener("click", close);
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape" && !document.querySelector(".popup")) close();
  if (ev.key === "Delete" && view.picked != null) invoke("transfer_remove", { id: view.picked }).catch(notice);
  if (ev.key === "Enter" && view.picked != null) {
    const t = view.list.find((x) => x.id === view.picked);
    if (t) run(t);
  }
});

listen("transfers-changed", load);
(async () => {
  view.settings = await invoke("settings_get").catch(() => null);
  load();
})();
