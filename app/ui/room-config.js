// Okno „Konfiguracja pokoju”: formularz z serwera (XEP-0004) na zakładce „Ustawienia”,
// przynależności na zakładce „Powiązania”, „Zniszcz pokój”. Etykiety i wartości z sieci –
// tylko textContent i value.
"use strict";

const { invoke, listen, $, h, notice, ask, confirm } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const AFF = [["owner", "Właściciele"], ["admin", "Administratorzy"], ["member", "Członkowie"], ["outcast", "Zbanowani"]];
const view = { target: null, form: null, inputs: [], aff: {}, changes: [], picked: null, saving: false };
const same = (p) => view.target && p.account === view.target.account && p.room === view.target.room;

// ------------------------------------------------------------------ zakładki

document.querySelectorAll("#pages button").forEach((b) => b.addEventListener("click", () => {
  document.querySelectorAll("#pages button").forEach((x) => x.classList.toggle("active", x === b));
  document.querySelectorAll(".page").forEach((p) => { p.hidden = p.id !== `page-${b.dataset.page}`; });
}));

// ------------------------------------------------------------------ formularz

const truthy = (v) => v === "1" || v === "true";

function fieldNode(f) {
  const label = f.label || f.var;
  let input;
  let read;
  switch (f.kind) {
    case "fixed":
      return h("p", { class: "fixed" }, f.values.join("\n"));
    case "hidden":
      return { node: null, read: () => f.values, field: f };
    case "boolean":
      input = h("input", { type: "checkbox", checked: truthy(f.values[0]) });
      read = () => [input.checked ? "1" : "0"];
      return { node: h("label", { class: "check" }, input, " ", h("span", { class: f.required ? "required" : null }, label),
        f.desc ? h("span", { class: "desc" }, ` – ${f.desc}`) : null), read, field: f };
    case "list-single":
    case "list-multi": {
      const multi = f.kind === "list-multi";
      input = h("select", { multiple: multi, size: multi ? Math.min(6, Math.max(2, f.options.length)) : null },
        f.options.map((o) => h("option", { value: o.value, selected: f.values.includes(o.value) }, o.label || o.value)));
      read = () => [...input.selectedOptions].map((o) => o.value);
      break;
    }
    case "text-multi":
    case "jid-multi":
      input = h("textarea", { rows: 3, maxlength: 65536 });
      input.value = f.values.join("\n");
      read = () => input.value.split("\n").map((s) => s.trim()).filter(Boolean);
      break;
    default:
      input = h("input", { type: f.kind === "text-private" ? "password" : "text", maxlength: 4096, autocomplete: "off" });
      input.value = f.values[0] || "";
      read = () => (input.value ? [input.value] : []);
  }
  return { node: h("label", { class: "field" }, h("span", { class: f.required ? "required" : null }, label), input,
    f.desc ? h("span", { class: "desc" }, f.desc) : null), read, field: f };
}

function renderForm(form) {
  view.form = form;
  view.inputs = [];
  const nodes = [];
  if (form.instructions) nodes.push(h("p", { class: "instructions" }, form.instructions));
  for (const f of form.fields) {
    const r = fieldNode(f);
    if (r instanceof Node) { nodes.push(r); continue; }
    view.inputs.push(r);
    if (r.node) nodes.push(r.node);
  }
  if (!form.fields.length) nodes.push(h("p", { class: "wait" }, "Pokój nie ma ustawień do zmiany."));
  $("#form").replaceChildren(...nodes);
}

// ------------------------------------------------------------------ powiązania

function renderAff() {
  const items = [];
  for (const [a, title] of AFF) {
    items.push(h("li", { class: "head" }, title));
    for (const jid of view.aff[a] || []) {
      const picked = view.picked && view.picked.jid === jid && view.picked.affiliation === a;
      items.push(h("li", { class: picked ? "picked" : null,
        onclick: () => { view.picked = { jid, affiliation: a }; renderAff(); } }, jid));
    }
  }
  $("#aff-list").replaceChildren(...items);
}

function changeAff(jid, affiliation) {
  for (const [a] of AFF) view.aff[a] = (view.aff[a] || []).filter((j) => j !== jid);
  if (affiliation !== "none") view.aff[affiliation].push(jid);
  view.changes = view.changes.filter((c) => c.jid !== jid);
  view.changes.push({ jid, affiliation });
  renderAff();
}

$("#aff-add").addEventListener("click", async () => {
  const v = await ask({ title: "Dodaj", fields: [
    { name: "jid", label: "Identyfikator:", placeholder: "nazwa@serwer.pl" },
    { name: "affiliation", label: "Przynależność:", type: "select", value: "member",
      options: [["member", "Członek"], ["admin", "Administrator"], ["owner", "Właściciel"], ["outcast", "Zbanowany"]] }],
  validate: (v) => (v.jid.trim().includes("@") ? null : "Podaj identyfikator w postaci nazwa@serwer") });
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
    const answer = view.inputs.filter((i) => i.field.var).map((i) => [i.field.var, i.read()]);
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
  const v = await ask({ title: "Zniszcz pokój", text: `Czy na pewno zniszczyć pokój ${t.room}? Wszyscy uczestnicy zostaną z niego usunięci.`,
    fields: [{ name: "reason", label: "Powód (opcjonalnie):" }], ok: "Zniszcz", cancel: "Anuluj" });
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
  appWindow.setTitle(`Konfiguracja pokoju - ${t.room}`).catch(() => {});
  $("#form").replaceChildren(h("p", { class: "wait" }, "Pobieranie ustawień pokoju…"));
  renderAff();
  try {
    await invoke("room_config_request", { account: t.account, room: t.room });
  } catch (e) {
    notice(e);
  }
}

invoke("room_config_target").then(start).catch(notice);
