// Okno wtyczki protokołowej (API 3, akcja „dialog”): tytuł, tekst, pola tekstowe, hasła i wyboru,
// obrazek, tabela i przyciski z listy stałych (z napisami programu albo własnymi wtyczki). Dane sprawdził rdzeń; tu wstawiane jako tekst.
// Od 0.8.4: animacja oczekiwania z puli programu („busy”), karta osoby („card” – awatar z „image” albo
// sylwetka) i okno zostające po przycisku z „keep” (czeka z wyłączonymi przyciskami na następne okno wtyczki).
// Kilka kont z oknem naraz – okno pokazuje pierwsze, po odpowiedzi następne.
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

/** Napisy przycisków (nazwy z API wtyczek). */
const LABELS = {
  ok: "OK", cancel: "Anuluj", yes: "Tak", no: "Nie", accept: "Akceptuj", reject: "Odrzuć",
};
/** Przyciski wybierane klawiszem Enter (pierwszy z tych w oknie). */
const DEFAULTS = ["ok", "yes", "accept"];

let current = null;
let answering = false;
/** Okno pokazało już jakąś zawartość (pierwsza bez animacji wejścia – okno samo się otwiera). */
let shown = false;

function el(tag, text) {
  const e = document.createElement(tag);
  if (text !== undefined) e.textContent = text;
  return e;
}

/** Dane okna bez znacznika czekania – do porównania, czy wtyczka podała nową zawartość. */
function shape(d) {
  return JSON.stringify({ ...d, waiting: undefined });
}

/** Czekanie po przycisku z „keep”: przyciski wyłączone do następnego okna wtyczki. */
function setWaiting(on) {
  document.body.classList.toggle("waiting", on);
  for (const b of $("#buttons").querySelectorAll("button")) b.disabled = on;
}

function show(v, fresh) {
  current = v;
  const d = v.dialog;
  // Nowa zawartość (np. karta po animacji losowania) wchodzi płynnie.
  const content = $("#content");
  content.classList.remove("enter");
  if (fresh) {
    void content.offsetWidth;
    content.classList.add("enter");
  }
  const busy = $("#busy");
  busy.hidden = !d.busy;
  document.body.classList.toggle("busy", !!d.busy);
  busy.querySelector(".busy-draw").hidden = d.busy !== "draw";
  busy.querySelector(".busy-wait").hidden = d.busy !== "wait";
  const card = $("#card");
  card.hidden = !d.card;
  $("#card-name").textContent = d.card ? d.card.name : "";
  const dl = $("#card-details");
  dl.replaceChildren();
  for (const [label, value] of (d.card && d.card.details) || []) dl.append(el("dt", label), el("dd", value));
  const photo = $("#card-image");
  photo.hidden = !(d.card && d.image);
  photo.src = d.card && d.image ? `data:${d.image.type};base64,${d.image.data}` : "";
  const title = d.title || `Wtyczka „${v.plugin}”`;
  document.title = title;
  appWindow.setTitle(title).catch(() => {});
  $("#source").textContent = `Wtyczka „${v.plugin}” – konto ${v.jid}`;
  $("#text").textContent = d.text;
  $("#text").hidden = !d.text;
  // Obrazek karty jest jej awatarem; bez karty – zwykły obrazek okna (np. kod do przepisania).
  const img = $("#image");
  img.hidden = !d.image || !!d.card;
  img.src = d.image && !d.card ? `data:${d.image.type};base64,${d.image.data}` : "";
  const box = $("#table-box");
  box.hidden = !d.table;
  $("#head").replaceChildren();
  $("#rows").replaceChildren();
  if (d.table) {
    const tr = el("tr");
    for (const c of d.table.columns) tr.append(el("th", c));
    $("#head").append(tr);
    for (const row of d.table.rows) {
      const r = el("tr");
      for (const c of row) r.append(el("td", c));
      $("#rows").append(r);
    }
  }
  const form = $("#fields");
  form.replaceChildren();
  form.hidden = !d.fields.length;
  for (const f of d.fields) {
    const label = el("label", f.label || f.name);
    label.className = "field";
    let input;
    if (f.kind === "choice") {
      input = el("select");
      for (const o of f.options || []) input.append(new Option(o, o));
      input.value = f.value;
    } else {
      input = el("input");
      input.type = f.kind === "password" ? "password" : "text";
      input.maxLength = f.max;
      input.value = f.value;
      input.autocomplete = "off";
    }
    input.dataset.name = f.name;
    label.append(input);
    form.append(label);
  }
  const footer = $("#buttons");
  footer.replaceChildren();
  for (const b of d.buttons) {
    const button = el("button", (d.labels && d.labels[b]) || LABELS[b] || b);
    button.type = "button";
    button.className = "button";
    button.dataset.button = b;
    button.addEventListener("click", () => answer(b));
    footer.append(button);
  }
  setWaiting(!!d.waiting);
  const first = form.querySelector("input, select");
  if (first) first.focus();
}

async function load() {
  let v;
  try {
    v = await invoke("plugin_dialog");
  } catch (e) {
    return notice(e);
  }
  if (!v) {
    current = null;
    return appWindow.close();
  }
  const same = current && current.account === v.account && current.dialog.request === v.dialog.request;
  // To samo okno (odświeżenie przez wtyczkę bez zmian, czekanie po „keep”) – wpisane wartości zostają.
  if (same && shape(current.dialog) === shape(v.dialog)) {
    current = v;
    return setWaiting(!!v.dialog.waiting);
  }
  show(v, !!shown);
  shown = true;
}

async function answer(button) {
  if (!current || answering) return;
  // Czekanie na następne okno wtyczki – tylko „Anuluj” (Escape, ✕).
  if (current.dialog.waiting && button !== "cancel") return;
  answering = true;
  const values = {};
  for (const input of $("#fields").querySelectorAll("input, select")) {
    values[input.dataset.name] = input.value;
  }
  // „current” zostaje do następnego „load” – okno po „keep” czeka z tą samą zawartością (bez ponownego wejścia).
  const { account, dialog } = current;
  try {
    await invoke("plugin_dialog_reply", { account, request: dialog.request, button, values });
  } catch (e) {
    notice(e);
  }
  answering = false;
  load();
}

document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") {
    ev.preventDefault();
    answer("cancel");
  } else if (ev.key === "Enter" && current) {
    const b = DEFAULTS.find((x) => current.dialog.buttons.includes(x));
    if (b) {
      ev.preventDefault();
      answer(b);
    }
  }
});
$("#fields").addEventListener("submit", (ev) => ev.preventDefault());
// Zamknięcie okna (✕) to „Anuluj” dla pokazanego okna wtyczki – robi to program (`window_closed`).
listen("plugin-dialog", load);
load();
