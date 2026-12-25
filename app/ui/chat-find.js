// Okno rozmów: szukanie w rozmowie (wzór frmFindDialog, 447×105; Ctrl+F, F3 – dalej,
// Shift+F3 – wstecz; całe wyrazy, wielkość liter, kierunek) i centrum akcji (wzór frmFindAction,
// 385×348; tryby F1 Kontakty, F2 Szukaj, F3 Wlepki; Ctrl+T – następny tryb). Obie jako warstwy
// nad oknem rozmów.
// Korzysta z `view`, `current`, `notice` i `sendMessage` z chat.js.
"use strict";

// ------------------------------------------------------------------ szukanie w rozmowie

const find = { text: "", whole: false, caseSensitive: false, up: true, line: -1 };

function findRegex() {
  const esc = find.text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const src = find.whole ? `(^|[^\\p{L}\\p{N}_])(${esc})(?=$|[^\\p{L}\\p{N}_])` : `()(${esc})`;
  return new RegExp(src, find.caseSensitive ? "u" : "iu");
}

/** Zaznacza dopasowanie w węźle wiersza (zakres tekstu przez węzły tekstowe). */
function selectMatch(el, start, length) {
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  let pos = 0;
  let from = null;
  let to = null;
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const len = n.textContent.length;
    if (!from && start < pos + len) from = [n, start - pos];
    if (from && start + length <= pos + len) { to = [n, start + length - pos]; break; }
    pos += len;
  }
  if (!from || !to) return;
  const range = document.createRange();
  range.setStart(from[0], from[1]);
  range.setEnd(to[0], to[1]);
  const sel = getSelection();
  sel.removeAllRanges();
  sel.addRange(range);
}

function findNext(reverse) {
  if (!find.text) return openFind();
  // Szukanie idzie po narysowanych wierszach – najpierw cała karta.
  const chat = current();
  if (chat && drawRows(chat, 0)) find.line = -1;
  const lines = [...document.querySelectorAll("#messages > *")];
  if (!lines.length) return;
  const up = reverse ? !find.up : find.up;
  const re = findRegex();
  const n = lines.length;
  let i = find.line < 0 || find.line >= n ? (up ? n : -1) : find.line;
  for (let step = 0; step < n; step += 1) {
    i = up ? i - 1 : i + 1;
    if (i < 0 || i >= n) break;
    const m = re.exec(lines[i].textContent);
    if (m) {
      document.querySelectorAll("#messages > .found").forEach((e) => e.classList.remove("found"));
      lines[i].classList.add("found");
      lines[i].scrollIntoView({ block: "nearest" });
      selectMatch(lines[i], m.index + m[1].length, m[2].length);
      find.line = i;
      return;
    }
  }
  notice(tr("Nie znaleziono „{text}”.", { text: find.text }));
}

function openFind() {
  if ($("#find")) { $("#find-text").select(); return; }
  const apply = () => {
    const [whole, caseS, up] = form.querySelectorAll('input[type="checkbox"], input[value="up"]');
    if (find.text !== text.value) find.line = -1;
    find.text = text.value;
    find.whole = whole.checked;
    find.caseSensitive = caseS.checked;
    find.up = up.checked;
  };
  const close = () => { $("#find")?.remove(); $("#input").focus(); };
  const form = Hejka.node(html`<form id="find" class="layer" novalidate
    @submit=${(ev) => { ev.preventDefault(); apply(); findNext(false); }}
    @keydown=${(ev) => { if (ev.key === "Escape") { ev.stopPropagation(); close(); } }}>
    <label class="row">${tr("Znajdź:")}<input type="text" id="find-text" maxlength="256" autocomplete="off" .value=${find.text}></label>
    <div class="row"><label><input type="checkbox" .checked=${find.whole}> ${tr("Tylko całe wyrazy")}</label>
      <label><input type="checkbox" .checked=${find.caseSensitive}> ${tr("Uwzględnij wielkość liter")}</label>
      <span class="dir">${tr("Kierunek:")}<label><input type="radio" name="find-dir" value="up" .checked=${find.up}> ${tr("W górę")}</label><label><input
        type="radio" name="find-dir" value="down" .checked=${!find.up}> ${tr("W dół")}</label></span></div>
    <div class="row buttons"><button type="submit" class="button">${tr("Znajdź następny")}</button><button type="button" class="button"
      @click=${close}>${tr("Anuluj")}</button></div></form>`);
  const text = form.querySelector("#find-text");
  document.body.append(form);
  text.focus();
  text.select();
}

// ------------------------------------------------------------------ centrum akcji

const MODES = [tr("Kontakty"), tr("Szukaj"), tr("Wlepki")];
const MAX_NOTES = 100;
const action = { mode: 0, list: [], picked: 0, engines: null, notes: null, chat: null };
const $$ = (sel) => [...document.querySelectorAll(sel)];

async function refreshActions() {
  const text = $("#action-text")?.value ?? "";
  try {
    if (action.mode === 0) {
      const [found, settings] = await Promise.all([invoke("contacts_find", { text }), invoke("settings_get")]);
      action.list = found.map((c) => ({ kind: "contact", c }));
      action.chat = settings.chat;
    } else if (action.mode === 1) {
      action.engines ??= await invoke("web_engines");
      action.list = action.engines.map((e, i) => ({ kind: "engine", i, e }));
    } else {
      action.notes ??= await invoke("notes_list");
      const t = text.trim().toLowerCase();
      action.list = action.notes.map((n, i) => ({ kind: "note", i, n }))
        .filter((x) => !t || x.n.toLowerCase().includes(t));
    }
  } catch (e) {
    return notice(e);
  }
  if (action.picked >= action.list.length) action.picked = 0;
  renderActions();
}

function actionItem(x) {
  if (x.kind === "contact") {
    const c = x.c;
    return html`${Hejka.stateDot(c.availability, c.jid)} ${c.name}${c.name !== c.jid
      ? html`<span class="dim"> – ${c.jid}</span>` : nothing}`;
  }
  if (x.kind === "engine") return html`<b>${x.e.name}</b><span class="dim"> – ${x.e.description}</span>`;
  return x.n.length > 200 ? `${x.n.slice(0, 200)}…` : x.n;
}

const PLACEHOLDERS = [
  tr("Wpisz nazwę albo identyfikator kontaktu"),
  tr("Wpisz tekst i wybierz wyszukiwarkę"),
  tr("Filtruj wlepki"),
];

function emptyText() {
  if (action.mode === 0) return tr("Brak pasujących kontaktów");
  if (action.notes && action.notes.length) return tr("Brak pasujących wlepek");
  return tr("Brak wlepek. Zaznacz tekst w polu wpisywania i wybierz z jego menu „Zapisz jako wlepkę”.");
}

function renderActions() {
  const box = $("#action-list");
  if (!box) return;
  $("#actions .layer-title").textContent = tr("Centrum akcji - {mode}", { mode: MODES[action.mode] });
  $$("#action-modes button").forEach((b, i) => b.classList.toggle("active", i === action.mode));
  $("#action-text").placeholder = PLACEHOLDERS[action.mode];
  const pick = (i) => { action.picked = i; renderActions(); };
  const menu = (ev, i) => {
    ev.preventDefault();
    pick(i);
    if (action.mode === 0) sortMenu(ev.clientX, ev.clientY);
    else noteMenu(ev.clientX, ev.clientY);
  };
  const touch = Hejka.openEvent() === "click";
  draw(action.list.length ? action.list.map((x, i) => html`<li class=${i === action.picked ? "picked" : nothing}
      title=${x.kind === "note" ? x.n : nothing} @click=${() => { pick(i); if (touch) runAction(i); }}
      @dblclick=${() => { if (!touch) runAction(i); }} @contextmenu=${(ev) => menu(ev, i)}>${actionItem(x)}${touch
      ? html`<button type="button" class="row-more" title=${tr("Więcej poleceń")} aria-label=${tr("Więcej poleceń")}
        @click=${(ev) => Hejka.moreFire(ev, ev.currentTarget.parentNode)}>⋮</button>` : nothing}</li>`)
    : html`<li class="dim">${emptyText()}</li>`, box);
  box.children[action.picked]?.scrollIntoView({ block: "nearest" });
}

function closeActions() {
  $("#actions")?.remove();
  $("#input").focus();
}

/** Wkleja tekst do pola wpisywania w miejscu kursora; `send` – od razu wysyła. */
function pasteText(text, send) {
  const input = $("#input");
  const { selectionStart: a, selectionEnd: b, value } = input;
  input.value = value.slice(0, a) + text + value.slice(b);
  input.selectionStart = input.selectionEnd = a + text.length;
  if (send) sendMessage();
}

function runAction(i, send = false) {
  const x = action.list[i];
  if (!x) return;
  const text = $("#action-text").value;
  closeActions();
  if (x.kind === "contact") invoke("chat_open", { account: x.c.account, jid: x.c.jid }).catch(notice);
  else if (x.kind === "engine") invoke("web_search", { engine: x.i, text }).catch(notice);
  else pasteText(x.n, send);
}

async function saveNotes(notes) {
  try {
    action.notes = await invoke("notes_save", { notes });
    return true;
  } catch (e) {
    notice(e);
    return false;
  }
}

async function deleteNote(all) {
  const x = action.list[action.picked];
  if (!action.notes || (!all && !x)) return;
  if (all && !(await confirm(tr("Wlepki"), tr("Usunąć wszystkie wlepki?")))) return;
  await saveNotes(all ? [] : action.notes.filter((_, i) => i !== x.i));
  refreshActions();
  $("#action-text")?.focus();
}

/** Sortowanie trybu Kontakty (wzór: menu „Sortowanie:” centrum akcji); wybór w ustawieniach. */
const SORTS = [["name", tr("Alfabetyczne")], ["status", tr("Stan")], ["network", tr("Sieć")], ["recent", tr("Ostatnie rozmowy")],
  ["favorites", tr("Ulubione")]];

function sortMenu(x, y) {
  const chat = action.chat;
  if (!chat) return;
  const cur = chat.contact_sort;
  Hejka.popup([
    { label: tr("Sortowanie:"), disabled: true },
    null,
    ...SORTS.map(([id, label]) => ({ label, checked: cur === id, action: async () => {
      try {
        await invoke("settings_update", { patch: { chat: { ...chat, contact_sort: id } } });
      } catch (e) {
        return notice(e);
      }
      refreshActions();
    } })),
  ], x, y);
}

function noteMenu(x, y) {
  if (action.mode !== 2 || !action.list.length) return;
  Hejka.popup([
    { label: tr("Wklej"), icon: "open", bold: true, action: () => runAction(action.picked) },
    { label: tr("Wklej i wyślij"), action: () => runAction(action.picked, true) },
    null,
    { label: tr("Usuń"), icon: "delete", action: () => deleteNote(false) },
    { label: tr("Usuń wszystko"), action: () => deleteNote(true) },
  ], x, y);
}

/** Dodaje wlepkę (menu pola wpisywania „Zapisz jako wlepkę”). */
async function addNote(text) {
  text = text.trim();
  $("#input").focus();
  if (!text) return;
  try {
    const notes = action.notes ?? await invoke("notes_list");
    if (notes.includes(text)) return notice(tr("Taka wlepka już jest."));
    if (notes.length >= MAX_NOTES) return notice(tr("Wlepek może być najwyżej 100 – usuń którąś w centrum akcji (Ctrl+T, F3)."));
    if (await saveNotes([...notes, text])) notice(tr("Dodano wlepkę – wkleisz ją z centrum akcji (Ctrl+T, F3)."));
  } catch (e) {
    notice(e);
  }
}

function setMode(mode) {
  action.mode = (mode + MODES.length) % MODES.length;
  action.picked = 0;
  refreshActions();
}

/** Otwiera centrum akcji w trybie `mode` (0–2) z tekstem `text`; przy otwartym – następny tryb. */
function openActions(mode = 0, text = "") {
  if ($("#actions")) {
    setMode(action.mode + 1);
    return;
  }
  action.mode = mode;
  action.picked = 0;
  const layer = Hejka.node(html`<div id="actions" class="layer" role="dialog" aria-label=${tr("Centrum akcji")}>
    <div class="layer-title"></div>
    <div id="action-modes">${MODES.map((m, i) => html`<button type="button" title=${`F${i + 1}`}
      @click=${() => { setMode(i); input.focus(); }}>${m}</button>`)}</div>
    <ul id="action-list" class="list"></ul>
    <div class="row"><input type="text" id="action-text" maxlength="1000" autocomplete="off" .value=${text}><button type="button"
      class="button" @click=${closeActions}>${tr("Anuluj")}</button></div></div>`);
  const input = layer.querySelector("#action-text");
  input.addEventListener("input", () => { if (action.mode !== 1) refreshActions(); });
  // Klawisze warstwy nie trafiają do okna (F3 nie szuka dalej w rozmowie).
  layer.addEventListener("keydown", (ev) => {
    const n = action.list.length;
    const fn = /^F([1-3])$/.exec(ev.key);
    if (fn) {
      setMode(Number(fn[1]) - 1);
    } else if (ev.ctrlKey && ev.key.toLowerCase() === "t") {
      setMode(action.mode + 1);
    } else if ((ev.key === "ArrowLeft" || ev.key === "ArrowRight") && !input.value) {
      setMode(action.mode + (ev.key === "ArrowRight" ? 1 : -1));
    } else if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
      if (n) action.picked = (action.picked + (ev.key === "ArrowDown" ? 1 : -1) + n) % n;
      renderActions();
    } else if (ev.key === "Enter") {
      runAction(action.picked);
    } else if (ev.key === "Escape") {
      closeActions();
    } else if (ev.key === "Delete" && action.mode === 2 && !input.value) {
      deleteNote(false);
    } else {
      return;
    }
    ev.preventDefault();
    ev.stopPropagation();
  });
  document.body.append(layer);
  input.focus();
  input.select();
  refreshActions();
}

// Menu pola wpisywania: edycja, wlepki i wyszukiwanie zaznaczonego tekstu.
$("#input").addEventListener("contextmenu", (ev) => {
  ev.preventDefault();
  const input = $("#input");
  const sel = input.value.slice(input.selectionStart, input.selectionEnd);
  const text = (sel || input.value).trim();
  const edit = (cmd) => () => { input.focus(); document.execCommand(cmd); };
  Hejka.popup([
    { label: tr("Wytnij"), disabled: !sel, action: edit("cut") },
    { label: tr("Kopiuj"), icon: "copy", disabled: !sel, action: edit("copy") },
    { label: tr("Wklej"), action: () => navigator.clipboard.readText()
      .then((t) => { input.focus(); pasteText(t, false); }).catch(() => {}) },
    null,
    { label: tr("Zapisz jako wlepkę"), icon: "save", disabled: !text, action: () => addNote(text) },
    { label: tr("Znajdź w internecie"), disabled: !text, action: () => openActions(1, text) },
    { label: tr("Wlepki…"), action: () => openActions(2) },
    // API 3: polecenia wtyczek miejsca „text” (zaznaczony tekst, bez zaznaczenia – całe pole).
    ...pluginTextItems(text),
  ], ev.clientX, ev.clientY);
});

document.addEventListener("keydown", (ev) => {
  const k = ev.key.toLowerCase();
  if (ev.ctrlKey && !ev.shiftKey && k === "f") {
    ev.preventDefault();
    openFind();
  } else if (ev.key === "F3") {
    ev.preventDefault();
    findNext(ev.shiftKey);
  } else if (ev.ctrlKey && k === "t") {
    ev.preventDefault();
    openActions();
  }
});
