// Widoki wtyczek sieci (API 3, od 0.9.8, akcje „view-open”, „view-close”): zakładka na widok, bloki
// tekstu, listy (wybór elementu), tabeli (wybór wiersza z identyfikatorem), galerii, pól i przycisków.
// Od 0.9.15 (szablony Lit): sekcje (blok `section`) z nawigacją z boku – na telefonie rząd zakładek u góry
// (wzór: ustawienia serwera w kliencie Discorda), pola wyboru (`options`), przełączniki (`check`), pola
// wysyłane od razu po zmianie (`send` → `view-event` z `field`), przyciski ostrzegawcze (`danger`).
// Dane sprawdził rdzeń; Lit wstawia je jako tekst. Działania idą do wtyczki („view-event”), zamknięcie
// zakładki – „view-closed”.
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

let list = [];
/** Pokazany widok: „konto/identyfikator”. */
let active = null;
/** Stan okna na widok: wpisane wartości pól, ostatnie wartości od wtyczki, wybrana sekcja. */
const state = new Map();

const keyOf = (v) => `${v.account}/${v.view.view}`;
const fieldsOf = (v) => v.view.blocks.filter((b) => b.kind === "fields").flatMap((b) => b.fields);

function stateOf(v) {
  const k = keyOf(v);
  if (!state.has(k)) state.set(k, { typed: {}, server: {}, section: 0 });
  const s = state.get(k);
  // Wartość, którą wtyczka zmieniła, zastępuje wpisaną; pozostałe wpisane zostają po odświeżeniu.
  for (const f of fieldsOf(v)) {
    if (s.server[f.name] !== f.value || !(f.name in s.typed)) s.typed[f.name] = f.value;
    s.server[f.name] = f.value;
  }
  return s;
}

/** Wartości pól widoku (wszystkich sekcji, także niepokazanych). */
function values(v) {
  const s = stateOf(v);
  const out = {};
  for (const f of fieldsOf(v)) out[f.name] = s.typed[f.name] ?? f.value;
  return out;
}

async function send(v, extra) {
  try {
    await invoke("plugin_view_event", { account: v.account, view: v.view.view, block: null, item: null, action: null,
      field: null, values: values(v), ...extra });
  } catch (e) {
    notice(e);
  }
}

const imageSrc = (img) => `data:${img.type};base64,${img.data}`;

function field(v, f) {
  const { html } = Lit;
  const s = stateOf(v);
  const value = s.typed[f.name] ?? f.value;
  const set = (val, now) => {
    s.typed[f.name] = val;
    if (now && f.send) send(v, { field: f.name });
  };
  const desc = f.description ? html`<span class="dim field-desc">${f.description}</span>` : Lit.nothing;
  if (f.check) {
    // Etykieta po lewej, przełącznik po prawej, opis pod spodem (A0 – nie kolumna `label.field`).
    return html`<label class="field field-check">
      <span class="field-check-label">${f.label || f.name}</span>
      <input type="checkbox" class="view-switch" role="switch" .checked=${value === "1"}
        @change=${(e) => set(e.target.checked ? "1" : "", true)}>${desc}</label>`;
  }
  if (f.options) {
    return html`<label class="field">${f.label || f.name}
      <select .value=${value} @change=${(e) => set(e.target.value, true)}>
        ${f.options.map((o) => html`<option value=${o.value} ?selected=${o.value === value}>${o.label}</option>`)}
      </select>${desc}</label>`;
  }
  // Tekst: zmiana wysyłana po opuszczeniu pola (Enter w jednym wierszu też).
  const input = f.multiline
    ? html`<textarea maxlength=${f.max} .value=${value} @input=${(e) => set(e.target.value)}
        @change=${(e) => set(e.target.value, true)}></textarea>`
    : html`<input type="text" autocomplete="off" maxlength=${f.max} .value=${value}
        @input=${(e) => set(e.target.value)} @change=${(e) => set(e.target.value, true)}>`;
  return html`<label class="field">${f.label || f.name}${input}${desc}</label>`;
}

function block(v, b) {
  const { html, nothing } = Lit;
  switch (b.kind) {
    case "text":
      return b.style === "heading" ? html`<h2 class="plugin-text">${b.text}</h2>`
        : html`<p class=${b.style === "dim" ? "dim plugin-text" : "plugin-text"}>${b.text}</p>`;
    case "list":
      return html`<ul class="view-list">${Lit.repeat(b.items, (it) => it.id, (it) => html`
        <li class="view-item" tabindex="0" @click=${() => send(v, { block: b.id, item: it.id })}
          @keydown=${(ev) => { if (ev.key === "Enter") send(v, { block: b.id, item: it.id }); }}>
          ${it.image ? html`<img src=${imageSrc(it.image)} alt=${it.label}>` : nothing}
          <div class="view-item-text"><span class="view-item-label">${it.label}</span>
            ${it.description ? html`<span class="dim view-item-desc">${it.description}</span>` : nothing}</div>
        </li>`)}</ul>`;
    case "table":
      return html`<div class="panel"><div class="box"><table class="results">
        <thead><tr>${b.columns.map((c) => html`<th>${c}</th>`)}</tr></thead>
        <tbody>${b.rows.map((r) => html`<tr class=${r.id ? "pickable" : ""}
          @click=${() => { if (r.id) send(v, { block: b.id, item: r.id }); }}>
          ${r.cells.map((c) => html`<td>${c}</td>`)}</tr>`)}</tbody></table></div></div>`;
    case "images":
      return html`<div class="view-gallery">${b.images.map((it) => html`<figure>
        <img src=${imageSrc(it.image)} alt=${it.label || ""}>
        ${it.label ? html`<figcaption class="dim">${it.label}</figcaption>` : nothing}</figure>`)}</div>`;
    case "fields":
      return html`<form class="form" novalidate @submit=${(ev) => ev.preventDefault()}>
        ${b.fields.map((f) => field(v, f))}</form>`;
    case "buttons":
      return html`<footer class="view-buttons">${b.buttons.map((btn) => html`<button type="button"
        class=${btn.danger ? "button danger" : "button"} @click=${() => send(v, { action: btn.id })}>${btn.label}</button>`)}
      </footer>`;
    default:
      return nothing;
  }
}

/** Bloki przed pierwszą sekcją (zawsze widoczne) i sekcje `{title, blocks}`. */
function split(blocks) {
  const head = [];
  const sections = [];
  for (const b of blocks) {
    if (b.kind === "section") sections.push({ title: b.title, blocks: [] });
    else (sections.length ? sections[sections.length - 1].blocks : head).push(b);
  }
  return { head, sections };
}

function content(v) {
  const { html, nothing } = Lit;
  const { head, sections } = split(v.view.blocks);
  if (!sections.length) return head.map((b) => block(v, b));
  const s = stateOf(v);
  if (s.section >= sections.length) s.section = 0;
  const pick = (i) => { s.section = i; render(); $("#view").scrollTop = 0; };
  return html`${head.map((b) => block(v, b))}
    <div class="view-sections">
      <nav class="view-section-nav" role="tablist">${sections.map((x, i) => html`<button type="button" role="tab"
        aria-selected=${String(i === s.section)} class=${i === s.section ? "active" : ""}
        @click=${() => pick(i)}>${x.title}</button>`)}</nav>
      <section class="view-section" role="tabpanel">
        <h2 class="view-section-title">${sections[s.section].title}</h2>
        ${sections[s.section].blocks.map((b) => block(v, b))}
      </section>
    </div>${nothing}`;
}

function render() {
  const { html } = Lit;
  const v = list.find((x) => keyOf(x) === active) || list[0];
  if (!v) return;
  active = keyOf(v);
  const tabs = $("#view-tabs");
  tabs.hidden = list.length < 2;
  Lit.render(Lit.repeat(list, keyOf, (x) => html`<button type="button"
      class=${keyOf(x) === active ? "view-tab active" : "view-tab"} @click=${() => { active = keyOf(x); render(); }}>
      ${x.view.title || x.plugin}<span class="view-tab-close" title="Zamknij"
        @click=${(ev) => { ev.stopPropagation(); closeView(x); }}>×</span></button>`), tabs);
  document.title = v.view.title || "Wtyczka";
  $("#source").textContent = `${v.plugin} – ${Hejka.accountShort(v.jid)}`;
  Lit.render(content(v), $("#view"));
}

async function closeView(v) {
  try {
    await invoke("plugin_view_close", { account: v.account, view: v.view.view });
  } catch (e) {
    notice(e);
  }
}

async function load(ev) {
  try {
    list = await invoke("plugin_views");
  } catch (e) {
    return notice(e);
  }
  if (!list.length) return appWindow.close();
  // Stan zamkniętych widoków nie jest potrzebny.
  for (const k of [...state.keys()]) if (!list.some((x) => keyOf(x) === k)) state.delete(k);
  const p = ev && ev.payload;
  if (p && p.fresh) active = `${p.account}/${p.view}`;
  render();
}

document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") {
    const v = list.find((x) => keyOf(x) === active);
    if (v) {
      ev.preventDefault();
      closeView(v);
    }
  }
});
listen("plugin-views", (payload) => load({ payload }));
load();
