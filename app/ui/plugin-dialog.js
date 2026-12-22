// Okno wtyczki protokołowej (API 3, akcja „dialog”): tytuł, tekst, pola tekstowe, hasła i wyboru,
// obrazek, tabela i przyciski z listy stałych (z napisami programu albo własnymi wtyczki). Dane sprawdził rdzeń; tu wstawiane jako tekst.
// Od 0.8.4: czekanie z animacją programu („busy”), karta osoby („card” – awatar z „image” albo
// sylwetka) i okno zostające po przycisku z „keep” (czeka z wyłączonymi przyciskami na następne okno wtyczki).
// Kilka kont z oknem naraz – okno pokazuje pierwsze, po odpowiedzi następne.
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

/** Napisy przycisków (nazwy z API wtyczek). */
const LABELS = {
  ok: "OK", cancel: tr("Anuluj"), yes: tr("Tak"), no: tr("Nie"), accept: tr("Akceptuj"), reject: tr("Odrzuć"),
};
/** Przyciski wybierane klawiszem Enter (pierwszy z tych w oknie). */
const DEFAULTS = ["ok", "yes", "accept"];

let current = null;
let answering = false;
/** Okno pokazało już jakąś zawartość (pierwsza bez animacji wejścia – okno samo się otwiera). */
let shown = false;

/** Wartości pól pokazanego okna (nazwa → tekst; przedział – „od,do”); nowa zawartość zaczyna od podanych. */
let values = {};

/** Dane okna bez znacznika czekania – do porównania, czy wtyczka podała nową zawartość. */
function shape(d) {
  return JSON.stringify({ ...d, waiting: undefined });
}

const imageUrl = (i) => `data:${i.type};base64,${i.data}`;

/** Karta osoby: obrazek okna jest jej awatarem, bez niego – sylwetka programu. */
function cardView(d) {
  const { html, nothing } = Lit;
  return html`<div id="card" class="plugin-card">
    <div class="avatar card-photo">${d.image ? html`<img id="card-image" alt="" src=${imageUrl(d.image)}>` : nothing}</div>
    <div class="card-body">
      <h2 id="card-name">${d.card.name}</h2>
      <dl id="card-details">${(d.card.details || []).map(([label, value]) => html`<dt>${label}</dt><dd>${value}</dd>`)}</dl>
    </div>
  </div>`;
}

const tableView = (t) => Lit.html`<div class="panel" id="table-box"><div class="box"><table class="results">
  <thead id="head"><tr>${t.columns.map((c) => Lit.html`<th>${c}</th>`)}</tr></thead>
  <tbody id="rows">${t.rows.map((row) => Lit.html`<tr>${row.map((c) => Lit.html`<td>${c}</td>`)}</tr>`)}</tbody>
</table></div></div>`;

/** Wybór przyciskami z symbolami (np. ♀ ♂ ⚥): duży znak i napis pod nim. */
const symbolsView = (f) => Lit.html`<div class="symbols" role="radiogroup">${f.options.map((o, i) => Lit.html`<button
  type="button" class="symbol" role="radio" aria-checked=${String(o === values[f.name])} title=${o}
  @click=${() => { values[f.name] = o; render(); }}><span class="sym" aria-hidden="true">${f.symbols[i]}</span><span>${o}</span></button>`)}</div>`;

/** Przedział „od–do” na dwóch suwakach jednej osi. */
function rangeView(f) {
  const { html, live, ref } = Lit;
  const [a, b] = values[f.name].split(",").map(Number);
  const span = f.max - f.min || 1;
  const name = f.label || f.name;
  const move = (low) => (ev) => {
    const n = Number(ev.target.value);
    values[f.name] = low ? `${Math.min(n, b)},${b}` : `${a},${Math.max(n, a)}`;
    render();
  };
  // Położenie paska przez właściwość stylu – CSP nie dopuszcza atrybutu `style` w szablonie.
  const place = (track) => {
    if (!track) return;
    track.style.left = `${((a - f.min) / span) * 100}%`;
    track.style.right = `${100 - ((b - f.min) / span) * 100}%`;
  };
  const slider = (value, low) => html`<input type="range" min=${f.min} max=${f.max} step="1" .value=${live(String(value))}
    aria-label=${low ? tr("{name} – od", { name }) : tr("{name} – do", { name })} @input=${move(low)}>`;
  return html`<span class="range-value">${a} – ${b}</span><div class="range"><div class="range-fill" ${ref(place)}></div>${
    slider(a, true)}${slider(b, false)}</div>`;
}

function fieldView(f) {
  const { html, live } = Lit;
  const label = f.label || f.name;
  // Pole obrazka (od 0.9.8): tylko do oglądania, bez wartości w odpowiedzi.
  if (f.kind === "image") return html`<label class="field image-field">${label}<img alt=${f.label || ""} src=${imageUrl(f.image)}></label>`;
  if (f.kind === "choice" && (f.symbols || []).length) return html`<label class="field symbols-field">${label}${symbolsView(f)}</label>`;
  if (f.kind === "range") return html`<label class="field range-field">${label}${rangeView(f)}</label>`;
  const change = (ev) => { values[f.name] = ev.target.value; };
  if (f.kind === "choice") {
    return html`<label class="field">${label}<select data-name=${f.name} @change=${change}>${(f.options || []).map((o) =>
      html`<option value=${o} ?selected=${o === values[f.name]}>${o}</option>`)}</select></label>`;
  }
  return html`<label class="field">${label}<input type=${f.kind === "password" ? "password" : "text"} data-name=${f.name}
    maxlength=${f.max} autocomplete="off" .value=${live(values[f.name])} @input=${change}></label>`;
}

/** Całe okno ze stanu `current` i `values`; czekanie po przycisku z „keep” – przyciski wyłączone. */
function render() {
  const { html, nothing, repeat } = Lit;
  const v = current;
  const d = v.dialog;
  document.body.classList.toggle("waiting", !!d.waiting);
  document.body.classList.toggle("busy", !!d.busy);
  $("#source").textContent = v.jid
    ? tr("Wtyczka „{plugin}” – konto {account}", { plugin: v.plugin, account: Hejka.accountName(v.jid) })
    : tr("Wtyczka „{plugin}”", { plugin: v.plugin });
  // Obrazek karty jest jej awatarem; bez karty – zwykły obrazek okna (np. kod do przepisania).
  Lit.render(html`${d.busy ? html`<div id="busy" class="plugin-busy"><div class="busy-wait" aria-hidden="true"></div></div>` : nothing}
    ${d.card ? cardView(d) : nothing}
    ${d.text ? html`<p class="lead plugin-text" id="text">${d.text}</p>` : nothing}
    ${d.image && !d.card ? html`<img id="image" class="plugin-image" alt=${tr("Obrazek wtyczki")} src=${imageUrl(d.image)}>` : nothing}
    ${d.table ? tableView(d.table) : nothing}
    ${d.fields.length ? html`<form id="fields" class="form" novalidate @submit=${(ev) => ev.preventDefault()}>${
      repeat(d.fields, (f) => `${v.account}:${d.request}:${f.name}`, fieldView)}</form>` : nothing}`, $("#content"));
  Lit.render(d.buttons.map((b) => html`<button type="button" class="button" data-button=${b} ?disabled=${!!d.waiting}
    @click=${() => answer(b)}>${(d.labels && d.labels[b]) || LABELS[b] || b}</button>`), $("#buttons"));
}

function show(v, fresh) {
  current = v;
  const d = v.dialog;
  values = Object.fromEntries(d.fields.filter((f) => f.kind !== "image").map((f) => [f.name, String(f.value ?? "")]));
  // Nowa zawartość (np. karta po losowaniu) wchodzi płynnie.
  const content = $("#content");
  content.classList.remove("enter");
  render();
  if (fresh) {
    void content.offsetWidth;
    content.classList.add("enter");
  }
  const title = d.title || tr("Wtyczka „{plugin}”", { plugin: v.plugin });
  document.title = title;
  appWindow.setTitle(title).catch(() => {});
  if (dialogLevel) dialogLevel.setTitle(title);
  const first = content.querySelector("#fields input, #fields select, #fields .symbol[aria-checked=true]");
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
    return render();
  }
  show(v, !!shown);
  shown = true;
}

async function answer(button) {
  if (!current || answering) return;
  // Czekanie na następne okno wtyczki – tylko „Anuluj” (Escape, ✕).
  if (current.dialog.waiting && button !== "cancel") return;
  answering = true;
  // „current” zostaje do następnego „load” – okno po „keep” czeka z tą samą zawartością (bez ponownego wejścia).
  const { account, addon, dialog } = current;
  try {
    await invoke("plugin_dialog_reply", { account, addon, request: dialog.request, button, values: { ...values } });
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
// Zamknięcie okna (✕) to „Anuluj” dla pokazanego okna wtyczki – robi to program (`window_closed`).
listen("plugin-dialog", load);
load();
