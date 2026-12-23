// Okno „Ulubione pokoje rozmów” (na wzór frmChatEditor): lista ulubionych pokoi, edycja
// zaznaczonego (zmiana pola od razu zmienia wpis), Dodaj/Usuń, OK zapisuje w ustawieniach
// (rdzeń sprawdza adresy i pseudonimy, błędne wpisy odrzuca).
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const view = { rooms: [], picked: -1 };
const FIELDS = ["name", "room", "nick"];
const goodRoom = (room) => /^[^@\s]+@[^@\s]+$/.test(room.trim());
let phone = null;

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
  if (phone) phone.render();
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
  const bad = view.rooms.findIndex((r) => !goodRoom(r.room));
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
      if (phone) { render(); return phone.edit(null, t.jid); }
      view.rooms.push({ name: "", room: t.jid, nick: "", autojoin: false });
      return pick(view.rooms.length - 1);
    }
    pick(view.rooms.length ? 0 : -1);
  } catch (e) {
    notice(e);
  }
}

// ------------------------------------------------------------------ układ telefonu (etap 12d R5)
// Lista pokojów (dotknięcie – edycja, „⋮” – usunięcie z „Cofnij”) i „Dodaj”; każda zmiana zapisuje się od razu.
Hejka.m.whenActive(() => {
  const M = Hejka.m;
  async function save(rooms) {
    try {
      const s = await invoke("settings_update", { patch: { favorite_rooms: rooms } });
      if (s.favorite_rooms.length < rooms.length) notice(tr("Powtórzone albo błędne wpisy zostały pominięte."));
      view.rooms = s.favorite_rooms.map((r) => ({ ...r }));
    } catch (e) {
      notice(e);
    }
    view.picked = -1;
    render();
  }
  /** Formularz pokoju: `r` – edytowany wpis, bez niego nowy (`room` – podpowiedziany adres). */
  async function edit(r, room = "") {
    const old = r || { name: "", room, nick: "", autojoin: false };
    const v = await M.form({ title: r ? tr("Edytuj pokój") : tr("Dodaj pokój"), ok: tr("Zapisz"), fields: [
      { name: "room", label: tr("Adres pokoju"), value: old.room, max: 3071, placeholder: tr("pokoj@conference.serwer.pl") },
      { name: "name", label: tr("Nazwa wyświetlana"), value: old.name, max: 256 },
      { name: "nick", label: tr("Pseudonim (pusty – nazwa konta)"), value: old.nick, max: 64 },
      { name: "autojoin", label: tr("Wchodź do pokoju po połączeniu"), type: "checkbox", value: old.autojoin },
    ], validate: (x) => (goodRoom(x.room) ? null : tr("Podaj adres pokoju w postaci nazwa@serwer")) });
    if (!v) return;
    const entry = { ...old, name: v.name.trim(), room: v.room.trim(), nick: v.nick.trim(), autojoin: v.autojoin };
    await save(r ? view.rooms.map((x) => (x === r ? entry : x)) : [...view.rooms, entry]);
  }
  async function remove(r) {
    const before = view.rooms;
    await save(before.filter((x) => x !== r));
    if (view.rooms !== before) {
      M.snackbar(tr("Usunięto z ulubionych: {name}", { name: r.name || r.room }),
        { action: { label: tr("Cofnij"), run: () => save(before) } });
    }
  }
  const rooms = M.list({ label: tr("Ulubione pokoje rozmów"),
    row: (r) => ({ title: r.name || r.room, icon: "rooms",
      sub: [r.name ? r.room : "", r.autojoin ? tr("po połączeniu") : ""].filter(Boolean).join(" · "),
      open: () => edit(r),
      menu: () => [{ label: tr("Edytuj…"), action: () => edit(r) },
        { label: tr("Usuń"), icon: "delete", danger: true, action: () => remove(r) }] }),
    empty: { text: tr("Nie masz ulubionych pokojów.") } });
  phone = { edit, render: () => rooms.update(view.rooms) };
  M.view().push({ title: tr("Ulubione pokoje rozmów"),
    body: [rooms.el, M.primary({ label: tr("Dodaj pokój"), run: () => edit(null) })] });
  phone.render();
});

listen("service-target", start);
invoke("service_target", { window: "favorites" }).then(start).catch(notice);
