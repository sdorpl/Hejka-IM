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
  if (dialogLevel) dialogLevel.setTitle(title);
  $("#source").textContent = `Wtyczka „${v.plugin}”${v.jid ? ` – konto ${Hejka.accountName(v.jid)}` : ""}`;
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
    // Pole obrazka (od 0.9.8): tylko do oglądania, bez wartości w odpowiedzi.
    if (f.kind === "image") {
      label.className = "field image-field";
      const img = el("img");
      img.alt = f.label || "";
      img.src = `data:${f.image.type};base64,${f.image.data}`;
      label.append(img);
      form.append(label);
      continue;
    }
    if (f.kind === "choice" && (f.symbols || []).length) {
      // Wybór przyciskami z symbolami (np. ♀ ♂ ⚥): duży znak i napis pod nim; wartość w ukrytym polu.
      label.className = "field symbols-field";
      input = el("input");
      input.type = "hidden";
      input.value = f.value;
      const group = el("div");
      group.className = "symbols";
      group.setAttribute("role", "radiogroup");
      f.options.forEach((o, i) => {
        const b = el("button");
        b.type = "button";
        b.className = "symbol";
        b.setAttribute("role", "radio");
        b.setAttribute("aria-checked", String(o === f.value));
        b.title = o;
        const sym = el("span", f.symbols[i]);
        sym.className = "sym";
        sym.setAttribute("aria-hidden", "true");
        b.append(sym, el("span", o));
        b.addEventListener("click", () => {
          input.value = o;
          group.querySelectorAll(".symbol").forEach((x) => x.setAttribute("aria-checked", String(x === b)));
        });
        group.append(b);
      });
      label.append(group);
    } else if (f.kind === "range") {
      // Przedział „od–do” na dwóch suwakach jednej osi; wartość „od,do” w ukrytym polu.
      label.className = "field range-field";
      const [a, b] = String(f.value).split(",").map(Number);
      input = el("input");
      input.type = "hidden";
      const out = el("span");
      out.className = "range-value";
      const box = el("div");
      box.className = "range";
      const track = el("div");
      track.className = "range-fill";
      const lo = el("input");
      const hi = el("input");
      for (const r of [lo, hi]) {
        r.type = "range";
        r.min = f.min;
        r.max = f.max;
        r.step = 1;
      }
      lo.value = a;
      hi.value = b;
      lo.setAttribute("aria-label", `${f.label || f.name} – od`);
      hi.setAttribute("aria-label", `${f.label || f.name} – do`);
      const sync = (moved) => {
        let x = Number(lo.value);
        let y = Number(hi.value);
        if (x > y) {
          if (moved === lo) lo.value = x = y;
          else hi.value = y = x;
        }
        input.value = `${x},${y}`;
        out.textContent = `${x} – ${y}`;
        const span = f.max - f.min;
        track.style.left = `${((x - f.min) / span) * 100}%`;
        track.style.right = `${100 - ((y - f.min) / span) * 100}%`;
      };
      lo.addEventListener("input", () => sync(lo));
      hi.addEventListener("input", () => sync(hi));
      box.append(track, lo, hi);
      label.append(out, box);
      sync(null);
    } else if (f.kind === "choice") {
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
  const first = form.querySelector("input:not([type=hidden]), select, .symbol[aria-checked=true]");
  // Telefon (nowy interfejs): bez samoczynnej klawiatury – pole do pisania dostaje fokus dopiero po dotknięciu.
  if (first && !(dialogLevel && first.matches("input"))) first.focus();
}

// ------------------------------------------------------------------ układ telefonu (etap 12d R1)
// Nowy interfejs telefonu: pasek widoku (K0) z tytułem okna wtyczki, treść jako formularz na cały ekran (K4 –
// etykiety nad polami 48 px), przyciski u dołu na całą szerokość – domyślny (OK/Tak/Akceptuj) wyróżniony jak
// akcja główna (K3). „‹” i Wstecz = „Anuluj” (jak ✕ okna). Te same węzły i ta sama odpowiedź.
/** Poziom widoku w układzie telefonu (tytuł okna wtyczki); null – układ komputerowy. */
let dialogLevel = null;
function mobileLayout() {
  const v = Hejka.m.view({ onClose: () => answer("cancel") });
  const footer = $("#buttons");
  footer.classList.add("m-actions");
  dialogLevel = v.push({ title: document.title, body: [$("#source"), $("#content"), footer] });
  Hejka.onBack(() => { if (v.depth() > 1) return false; answer("cancel"); return true; });
}
Hejka.m.whenActive(mobileLayout);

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
  const same = current && current.account === v.account && current.addon === v.addon && current.dialog.request === v.dialog.request;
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
  for (const input of $("#fields").querySelectorAll("[data-name]")) {
    values[input.dataset.name] = input.value;
  }
  // „current” zostaje do następnego „load” – okno po „keep” czeka z tą samą zawartością (bez ponownego wejścia).
  const { account, addon, dialog } = current;
  try {
    await invoke("plugin_dialog_reply", { account, addon, request: dialog.request, button, values });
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
