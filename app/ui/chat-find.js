// Okno rozmów: szukanie w rozmowie (wzór frmFindDialog, 447×105; Ctrl+F, F3 – dalej,
// Shift+F3 – wstecz; całe wyrazy, wielkość liter, kierunek) i centrum akcji (wzór frmFindAction,
// 385×348; Ctrl+T – kontakty, Enter otwiera rozmowę). Obie jako warstwy nad oknem rozmów.
// Korzysta z `view`, `current` i `notice` z chat.js.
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
  notice(`Nie znaleziono „${find.text}”.`);
}

function openFind() {
  if ($("#find")) { $("#find-text").select(); return; }
  const text = h("input", { type: "text", id: "find-text", maxlength: 256, autocomplete: "off", value: find.text });
  const whole = h("input", { type: "checkbox", checked: find.whole });
  const caseS = h("input", { type: "checkbox", checked: find.caseSensitive });
  const up = h("input", { type: "radio", name: "find-dir", checked: find.up });
  const down = h("input", { type: "radio", name: "find-dir", checked: !find.up });
  const apply = () => {
    if (find.text !== text.value) find.line = -1;
    find.text = text.value;
    find.whole = whole.checked;
    find.caseSensitive = caseS.checked;
    find.up = up.checked;
  };
  const close = () => { $("#find")?.remove(); $("#input").focus(); };
  const form = h("form", { id: "find", class: "layer", novalidate: true, onsubmit: (ev) => { ev.preventDefault(); apply(); findNext(false); } },
    h("label", { class: "row" }, "Znajdź:", text),
    h("div", { class: "row" },
      h("label", {}, whole, " Tylko całe wyrazy"),
      h("label", {}, caseS, " Uwzględnij wielkość liter"),
      h("span", { class: "dir" }, "Kierunek:", h("label", {}, up, " W górę"), h("label", {}, down, " W dół"))),
    h("div", { class: "row buttons" },
      h("button", { type: "submit", class: "button" }, "Znajdź następny"),
      h("button", { type: "button", class: "button", onclick: close }, "Anuluj")));
  form.addEventListener("keydown", (ev) => { if (ev.key === "Escape") { ev.stopPropagation(); close(); } });
  document.body.append(form);
  text.focus();
  text.select();
}

// ------------------------------------------------------------------ centrum akcji

const action = { list: [], picked: 0 };

async function refreshActions() {
  const text = $("#action-text").value;
  try {
    action.list = await invoke("contacts_find", { text });
  } catch (e) {
    return notice(e);
  }
  action.picked = 0;
  renderActions();
}

function renderActions() {
  const box = $("#action-list");
  if (!box) return;
  box.replaceChildren(...action.list.map((c, i) => h("li", {
    class: i === action.picked ? "picked" : null,
    onclick: () => { action.picked = i; renderActions(); },
    ondblclick: () => runAction(i),
  }, h("span", { class: "status-dot", dataset: { status: c.availability } }), " ", c.name,
  c.name !== c.jid ? h("span", { class: "dim" }, ` – ${c.jid}`) : null)));
  box.children[action.picked]?.scrollIntoView({ block: "nearest" });
  if (!action.list.length) box.append(h("li", { class: "dim" }, "Brak pasujących kontaktów"));
}

function closeActions() {
  $("#actions")?.remove();
  $("#input").focus();
}

function runAction(i) {
  const c = action.list[i];
  if (!c) return;
  closeActions();
  invoke("chat_open", { account: c.account, jid: c.jid }).catch(notice);
}

function openActions() {
  if ($("#actions")) return closeActions();
  const input = h("input", { type: "text", id: "action-text", maxlength: 256, autocomplete: "off",
    placeholder: "Wpisz nazwę albo identyfikator kontaktu" });
  const layer = h("div", { id: "actions", class: "layer", role: "dialog", "aria-label": "Centrum akcji" },
    h("div", { class: "layer-title" }, "Centrum akcji - Kontakty"),
    h("ul", { id: "action-list", class: "list" }),
    h("div", { class: "row" }, input, h("button", { type: "button", class: "button", onclick: closeActions }, "Anuluj")));
  input.addEventListener("input", refreshActions);
  input.addEventListener("keydown", (ev) => {
    if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
      ev.preventDefault();
      const n = action.list.length;
      if (n) action.picked = (action.picked + (ev.key === "ArrowDown" ? 1 : -1) + n) % n;
      renderActions();
    } else if (ev.key === "Enter") {
      ev.preventDefault();
      runAction(action.picked);
    } else if (ev.key === "Escape") {
      ev.stopPropagation();
      closeActions();
    }
  });
  document.body.append(layer);
  input.focus();
  refreshActions();
}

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
