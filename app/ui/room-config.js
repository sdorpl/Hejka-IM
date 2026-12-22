// Okno „Konfiguracja pokoju”: formularz z serwera (XEP-0004) na zakładce „Ustawienia”,
// przynależności na zakładce „Powiązania”, „Zniszcz pokój”. Etykiety i wartości z sieci –
// tylko textContent i value.
"use strict";

const { invoke, listen, $, notice, ask, confirm } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const AFF = [["owner", tr("Właściciele")], ["admin", tr("Administratorzy")], ["member", tr("Członkowie")], ["outcast", tr("Zbanowani")]];
const view = { target: null, form: null, reader: null, aff: {}, changes: [], picked: null, saving: false };
const same = (p) => view.target && p.account === view.target.account && p.room === view.target.room;

// ------------------------------------------------------------------ zakładki

document.querySelectorAll("#pages button").forEach((b) => b.addEventListener("click", () => {
  document.querySelectorAll("#pages button").forEach((x) => x.classList.toggle("active", x === b));
  document.querySelectorAll(".page").forEach((p) => { p.hidden = p.id !== `page-${b.dataset.page}`; });
}));

// ------------------------------------------------------------------ formularz

function renderForm(form) {
  view.form = form;
  view.reader = HejkaForms.render($("#form"), form, tr("Pokój nie ma ustawień do zmiany."));
}

// ------------------------------------------------------------------ powiązania

// Lista powiązań – szablon Lit (lit.js).
function renderAff() {
  const { html, render, repeat, nothing } = Lit;
  render(repeat(AFF, ([a]) => a, ([a, title]) => html`
    <li class="head">${title}</li>
    ${repeat(view.aff[a] || [], (jid) => jid, (jid) => {
      const picked = view.picked && view.picked.jid === jid && view.picked.affiliation === a;
      return html`<li class=${picked ? "picked" : nothing}
        @click=${() => { view.picked = { jid, affiliation: a }; renderAff(); }}>${jid}</li>`;
    })}
  `), $("#aff-list"));
}

function changeAff(jid, affiliation) {
  for (const [a] of AFF) view.aff[a] = (view.aff[a] || []).filter((j) => j !== jid);
  if (affiliation !== "none") view.aff[affiliation].push(jid);
  view.changes = view.changes.filter((c) => c.jid !== jid);
  view.changes.push({ jid, affiliation });
  renderAff();
}

$("#aff-add").addEventListener("click", async () => {
  const v = await ask({ title: tr("Dodaj"), fields: [
    { name: "jid", label: tr("Identyfikator:"), placeholder: tr("nazwa@serwer.pl") },
    { name: "affiliation", label: tr("Przynależność:"), type: "select", value: "member",
      options: [["member", tr("Członek")], ["admin", tr("Administrator")], ["owner", tr("Właściciel")], ["outcast", tr("Zbanowany")]] }],
  validate: (v) => (v.jid.trim().includes("@") ? null : tr("Podaj identyfikator w postaci nazwa@serwer")) });
  if (v) changeAff(v.jid.trim(), v.affiliation);
});

$("#aff-remove").addEventListener("click", () => {
  if (!view.picked) return;
  changeAff(view.picked.jid, "none");
  view.picked = null;
});

// ------------------------------------------------------------------ przyciski

$("#ok").addEventListener("click", async () => {
  const t = view.target;
  if (!t || view.saving) return;
  try {
    for (const c of view.changes) {
      await invoke("room_affiliation_set", { account: t.account, room: t.room, jid: c.jid, affiliation: c.affiliation });
    }
    view.changes = [];
    if (!view.form) return appWindow.close();
    const answer = view.reader.read();
    view.saving = true;
    await invoke("room_config_submit", { account: t.account, room: t.room, answer });
  } catch (e) {
    view.saving = false;
    notice(e);
  }
});

$("#destroy").addEventListener("click", async () => {
  const t = view.target;
  if (!t) return;
  const v = await ask({ title: tr("Zniszcz pokój"), text: tr("Czy na pewno zniszczyć pokój {room}? Wszyscy uczestnicy zostaną z niego usunięci.", { room: t.room }),
    fields: [{ name: "reason", label: tr("Powód (opcjonalnie):") }], ok: tr("Zniszcz"), cancel: tr("Anuluj") });
  if (!v) return;
  try {
    await invoke("room_destroy", { account: t.account, room: t.room, reason: v.reason });
    appWindow.close();
  } catch (e) {
    notice(e);
  }
});

$("#cancel").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape" && !ev.target.closest("dialog")) appWindow.close(); });

// ------------------------------------------------------------------ zdarzenia

listen("room-config", (p) => { if (same(p)) renderForm(p.form); });
listen("room-affiliations", (p) => {
  if (!same(p)) return;
  view.aff[p.affiliation] = p.jids;
  renderAff();
});
listen("room-config-saved", (p) => { if (same(p)) appWindow.close(); });
listen("room-config-target", (t) => start(t));

async function start(t) {
  if (!t) return;
  view.target = t;
  view.form = null;
  view.aff = {};
  view.changes = [];
  appWindow.setTitle(tr("Konfiguracja pokoju - {room}", { room: t.room })).catch(() => {});
  HejkaForms.message($("#form"), tr("Pobieranie ustawień pokoju…"));
  renderAff();
  try {
    await invoke("room_config_request", { account: t.account, room: t.room });
  } catch (e) {
    notice(e);
  }
}

invoke("room_config_target").then(start).catch(notice);
