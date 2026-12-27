// Okno „Konfiguracja pokoju”: formularz z serwera (XEP-0004) na zakładce „Ustawienia”,
// przynależności na zakładce „Powiązania”, „Zniszcz pokój”. Etykiety i wartości z sieci –
// tylko textContent i value.
"use strict";

const { invoke, listen, $, notice, ask, confirm } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const AFF = [["owner", tr("Właściciele")], ["admin", tr("Administratorzy")], ["member", tr("Członkowie")], ["outcast", tr("Zbanowani")]];
const view = { target: null, form: null, reader: null, aff: {}, changes: [], picked: null, saving: false };
/** Układ telefonu – {affiliations()}; null – układ komputera. */
let phone = null;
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
  if (phone) phone.affiliations();
}

function changeAff(jid, affiliation) {
  for (const [a] of AFF) view.aff[a] = (view.aff[a] || []).filter((j) => j !== jid);
  if (affiliation !== "none") view.aff[affiliation].push(jid);
  view.changes = view.changes.filter((c) => c.jid !== jid);
  view.changes.push({ jid, affiliation });
  renderAff();
}

async function askAff() {
  const v = await ask({ title: tr("Dodaj"), fields: [
    { name: "jid", label: tr("Identyfikator:"), placeholder: tr("nazwa@serwer.pl") },
    { name: "affiliation", label: tr("Przynależność:"), type: "select", value: "member",
      options: [["member", tr("Członek")], ["admin", tr("Administrator")], ["owner", tr("Właściciel")], ["outcast", tr("Zbanowany")]] }],
  validate: (v) => (v.jid.trim().includes("@") ? null : tr("Podaj identyfikator w postaci nazwa@serwer")) });
  return v && { jid: v.jid.trim(), affiliation: v.affiliation };
}
$("#aff-add").addEventListener("click", async () => {
  const v = await askAff();
  if (v) changeAff(v.jid, v.affiliation);
});

$("#aff-remove").addEventListener("click", () => {
  if (!view.picked) return;
  changeAff(view.picked.jid, "none");
  view.picked = null;
});

// ------------------------------------------------------------------ przyciski

async function save() {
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
}
$("#ok").addEventListener("click", save);

async function destroy() {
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
}
$("#destroy").addEventListener("click", destroy);

$("#cancel").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape" && !ev.target.closest("dialog")) appWindow.close(); });

// ------------------------------------------------------------------ układ telefonu (etap 12d)
// Poziom 0: przejście do powiązań, formularz serwera, „Zniszcz pokój” i „Zapisz” na dole. Poziom 1: powiązania –
// zmiana idzie na serwer od razu (odmowa przywraca poprzedni stan).
Hejka.m.whenActive(() => {
  const M = Hejka.m;
  const { html } = Lit;
  const ONE = { owner: tr("Właściciel"), admin: tr("Administrator"), member: tr("Członek"), outcast: tr("Zbanowany") };
  const current = (jid) => (AFF.find(([a]) => (view.aff[a] || []).includes(jid)) || ["none"])[0];
  async function set(jid, affiliation) {
    const t = view.target;
    const before = current(jid);
    if (!t || before === affiliation) return;
    const queued = view.changes;
    changeAff(jid, affiliation);
    view.changes = queued;
    try {
      await invoke("room_affiliation_set", { account: t.account, room: t.room, jid, affiliation });
    } catch (e) {
      if (same(t)) {
        changeAff(jid, before);
        view.changes = queued;
      }
      M.snackbar(String(e));
    }
  }
  const people = M.list({ label: tr("Osoby i role"), empty: { text: tr("Pokój nie ma jeszcze powiązanych osób.") },
    row: (r) => (r.section ? r : { title: r.jid, avatar: r.jid, menu: () => [
      ...AFF.filter(([a]) => a !== r.a).map(([a]) => ({ label: ONE[a], action: () => set(r.jid, a) })),
      null, { label: tr("Usuń"), icon: "delete", danger: true, action: () => set(r.jid, "none") }] }) });
  const links = M.list({ label: tr("Pokój"), row: (r) => r });
  const danger = M.list({ label: tr("Zniszcz pokój"), row: (r) => r });
  danger.update([{ title: tr("Zniszcz pokój"), sub: tr("Usuwa pokój i wszystkich uczestników"), icon: "delete", cls: "m-row-danger", open: destroy }]);
  const mv = M.view();
  const openPeople = () => mv.push({ title: tr("Osoby i role"), body: [people.el, M.primary({ label: tr("Dodaj…"), icon: "contact-add",
    run: async () => { const v = await askAff(); if (v) set(v.jid, v.affiliation); } })] });
  phone = {
    affiliations() {
      people.update(AFF.flatMap(([a, title]) => ((view.aff[a] || []).length
        ? [{ section: title }, ...view.aff[a].map((jid) => ({ jid, a }))] : [])));
      const n = AFF.reduce((t, [a]) => t + (view.aff[a] || []).length, 0);
      links.update([{ title: tr("Osoby i role"), icon: "account", open: openPeople,
        sub: n ? trn(n, "{n} osoba", "{n} osoby", "{n} osób") : tr("Właściciele, administratorzy, członkowie, zbanowani") }]);
    },
  };
  mv.push({ title: tr("Konfiguracja pokoju"), body: [links.el, Hejka.node(html`<div class="m-form room-m">${$("#form")}</div>`), danger.el,
    M.primary({ label: tr("Zapisz"), run: save })] });
  phone.affiliations();
});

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
