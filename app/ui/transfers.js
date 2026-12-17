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
  if (phone) phone.render();
}

const done = (t) => ["finished", "aborted", "failure"].includes(t.state);
const openable = (t) => t.incoming && t.state === "finished";

function run(t) {
  if (openable(t)) invoke("transfer_open", { id: t.id }).catch(notice);
}

function menu(t, x, y) {
  popup(menuItems(t), x, y);
}

/** Polecenia pozycji – menu kontekstowe na komputerze, „⋮”/przytrzymanie wiersza na telefonie. */
function menuItems(t) {
  return [
    { label: "Uruchom", icon: "open", bold: true, disabled: !openable(t), action: () => run(t) },
    { label: "Otwórz lokalizację pliku", icon: "search", disabled: !openable(t),
      action: () => invoke("transfer_reveal", { id: t.id }).catch(notice) },
    null,
    { label: done(t) ? "Usuń" : "Przerwij", icon: "delete", danger: !done(t),
      action: () => invoke("transfer_remove", { id: t.id }).catch(notice) },
  ];
}

/** Pozycja „Zawsze usuwaj przy zamykaniu okna” (przełączana). */
function autoClearItem() {
  const on = Boolean(view.settings && view.settings.transfers && view.settings.transfers.auto_clear);
  return { label: "Zawsze usuwaj zakończone przy zamykaniu okna", checked: on, action: async () => {
    try {
      const t = { ...(view.settings.transfers || {}), auto_clear: !on };
      view.settings = await invoke("settings_update", { patch: { transfers: t } });
    } catch (e) { notice(e); }
  } };
}

// Układ telefonu (nowy interfejs, etap 12d R2 – mobile.js): lista (K2) z paskiem postępu w wierszu, dotknięcie
// otwiera odebrany plik (inaczej – polecenia), „⋮” Uruchom/Otwórz lokalizację/Usuń albo Przerwij; w pasku
// widoku „Folder odebranych” i „Usuń zakończone”, w „⋮” paska – usuwanie przy zamykaniu. Wstecz zamyka okno
// (z usunięciem zakończonych, gdy włączone).
let phone = null;
function mobileLayout() {
  const M = Hejka.m;
  const mv = M.view({ onClose: () => close() });
  const status = h("h2", { class: "m-section" });
  const list = M.list({
    label: "Transfery plików",
    row: (t) => {
      const pct = t.state === "finished" ? 100 : t.size ? Math.min(100, Math.round((t.done * 100) / t.size)) : 0;
      return {
        title: t.name, icon: t.incoming ? "down" : "up",
        sub: `${STATES[t.state] || t.state} · ${info(t)}`,
        extra: done(t) ? null : h("progress", { class: "m-row-progress", max: 100, value: pct, "aria-label": `Postęp: ${pct}%` }),
        cls: t.state === "failure" || t.state === "aborted" ? "m-row-error" : "",
        open: openable(t) ? () => run(t) : null,
        menu: () => menuItems(t),
        head: { name: t.name, sub: info(t) },
      };
    },
    empty: { text: "Brak plików. Tu pojawią się pliki wysyłane i odbierane w rozmowach." },
  });
  mv.push({ title: "Transfery plików", body: [status, list.el],
    actions: [
      { icon: "open", label: "Folder odebranych", run: () => invoke("incoming_folder_open").catch(notice) },
      { icon: "delete", label: "Usuń zakończone", run: () => invoke("transfers_clear_done").catch(notice) },
    ],
    menu: () => [autoClearItem()] });
  phone = {
    render() {
      status.textContent = $("#transfer-status").textContent;
      status.hidden = !view.list.length; // pusta lista ma własny napis
      list.update(view.list.slice().reverse());
    },
  };
  phone.render();
}

async function load() {
  view.list = await invoke("transfers_list").catch(() => []);
  render();
}

$("#incoming-folder").addEventListener("click", () => invoke("incoming_folder_open").catch(notice));
$("#clear-done").addEventListener("click", () => invoke("transfers_clear_done").catch(notice));
$("#clear-menu").addEventListener("click", (ev) => {
  const r = ev.currentTarget.getBoundingClientRect();
  popup([{ ...autoClearItem(), label: "Zawsze usuwaj przy zamykaniu okna" }], r.left, r.bottom);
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

Hejka.m.whenActive(mobileLayout);
listen("transfers-changed", load);
(async () => {
  view.settings = await invoke("settings_get").catch(() => null);
  load();
})();
