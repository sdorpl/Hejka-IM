// Okno „Ulubione pokoje rozmów” (na wzór frmChatEditor): lista ulubionych pokoi, edycja
// zaznaczonego (zmiana pola od razu zmienia wpis), Dodaj/Usuń, OK zapisuje w ustawieniach
// (rdzeń sprawdza adresy i pseudonimy, błędne wpisy odrzuca).
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const view = { rooms: [], picked: -1 };
const FIELDS = ["name", "room", "nick"];

// Lista ulubionych pokoi – szablon Lit (lit.js).
function render() {
  const { html, render: draw, repeat, nothing } = Lit;
  draw(repeat(view.rooms, (_, i) => i, (r, i) => html`<li
    class=${i === view.picked ? "picked" : nothing}
    @click=${() => pick(i)}><b>${r.name || r.room || tr("Nowy pokój")}</b>${r.name
      ? html`<span class="dim"> – ${r.room}</span>` : nothing}${r.autojoin
      ? html`<span class="dim"> ${tr("(po połączeniu)")}</span>` : nothing}</li>`), $("#rooms"));
  $("#remove").disabled = view.picked < 0;
  $("#edit").disabled = view.picked < 0;
}

function pick(i) {
  view.picked = i;
  const r = view.rooms[i] || { name: "", room: "", nick: "", autojoin: false };
  for (const f of FIELDS) $(`#${f}`).value = r[f];
  $("#autojoin").checked = r.autojoin;
  render();
}

for (const f of FIELDS) {
  $(`#${f}`).addEventListener("input", () => {
    if (view.picked < 0) return;
    view.rooms[view.picked][f] = $(`#${f}`).value;
    render();
  });
}
$("#autojoin").addEventListener("change", () => {
  if (view.picked < 0) return;
  view.rooms[view.picked].autojoin = $("#autojoin").checked;
  render();
});

$("#add").addEventListener("click", () => {
  view.rooms.push({ name: "", room: "", nick: "", autojoin: false });
  pick(view.rooms.length - 1);
  $("#room").focus();
});
$("#remove").addEventListener("click", () => {
  if (view.picked < 0) return;
  view.rooms.splice(view.picked, 1);
  pick(Math.min(view.picked, view.rooms.length - 1));
});
$("#ok").addEventListener("click", async () => {
  const bad = view.rooms.findIndex((r) => !/^[^@\s]+@[^@\s]+$/.test(r.room.trim()));
  if (bad >= 0) {
    pick(bad);
    $("#room").focus();
    return notice(tr("Podaj adres pokoju w postaci nazwa@serwer"));
  }
  try {
    const s = await invoke("settings_update", { patch: { favorite_rooms: view.rooms } });
    if (s.favorite_rooms.length < view.rooms.length) notice(tr("Powtórzone albo błędne wpisy zostały pominięte."));
    appWindow.close();
  } catch (e) {
    notice(e);
  }
});
$("#cancel").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape") appWindow.close(); });

async function start(t) {
  try {
    const s = await invoke("settings_get");
    view.rooms = s.favorite_rooms.map((r) => ({ ...r }));
    // „Dodaj do ulubionych” z okna rozmowy – nowy wpis z adresem pokoju.
    if (t && t.jid && !view.rooms.some((r) => r.room === t.jid)) {
      view.rooms.push({ name: "", room: t.jid, nick: "", autojoin: false });
      return pick(view.rooms.length - 1);
    }
    pick(view.rooms.length ? 0 : -1);
  } catch (e) {
    notice(e);
  }
}

listen("service-target", start);
invoke("service_target", { window: "favorites" }).then(start).catch(notice);
