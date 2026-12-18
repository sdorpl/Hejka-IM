// Widoki wtyczek sieci (API 3, od 0.9.8, akcje „view-open”, „view-close”): zakładka na widok, bloki
// tekstu, listy (wybór elementu), tabeli (wybór wiersza z identyfikatorem), galerii, pól i przycisków.
// Dane sprawdził rdzeń; tu wstawiane jako tekst. Działania idą do wtyczki („view-event”), zamknięcie
// zakładki – „view-closed”.
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

let list = [];
/** Pokazany widok: „konto/identyfikator”. */
let active = null;

const keyOf = (v) => `${v.account}/${v.view.view}`;

function el(tag, text, cls) {
  const e = document.createElement(tag);
  if (text !== undefined) e.textContent = text;
  if (cls) e.className = cls;
  return e;
}

function imageOf(img, alt) {
  const i = el("img");
  i.alt = alt || "";
  i.src = `data:${img.type};base64,${img.data}`;
  return i;
}

/** Wartości pól pokazanego widoku. */
function values() {
  const out = {};
  for (const input of $("#view").querySelectorAll("[data-name]")) out[input.dataset.name] = input.value;
  return out;
}

async function send(v, extra) {
  try {
    await invoke("plugin_view_event", { account: v.account, view: v.view.view, block: null, item: null, action: null,
      values: values(), ...extra });
  } catch (e) {
    notice(e);
  }
}

function block(v, b) {
  switch (b.kind) {
    case "text": {
      const p = el(b.style === "heading" ? "h2" : "p", b.text, b.style === "dim" ? "dim plugin-text" : "plugin-text");
      return p;
    }
    case "list": {
      const ul = el("ul", undefined, "view-list");
      for (const it of b.items) {
        const li = el("li", undefined, "view-item");
        li.tabIndex = 0;
        if (it.image) li.append(imageOf(it.image, it.label));
        const text = el("div", undefined, "view-item-text");
        text.append(el("span", it.label, "view-item-label"));
        if (it.description) text.append(el("span", it.description, "dim view-item-desc"));
        li.append(text);
        const pick = () => send(v, { block: b.id, item: it.id });
        li.addEventListener("click", pick);
        li.addEventListener("keydown", (ev) => { if (ev.key === "Enter") pick(); });
        ul.append(li);
      }
      return ul;
    }
    case "table": {
      const box = el("div", undefined, "panel");
      const inner = el("div", undefined, "box");
      const table = el("table", undefined, "results");
      const head = el("tr");
      for (const c of b.columns) head.append(el("th", c));
      table.append(el("thead"));
      table.tHead.append(head);
      const body = el("tbody");
      for (const r of b.rows) {
        const tr = el("tr");
        for (const c of r.cells) tr.append(el("td", c));
        if (r.id) {
          tr.classList.add("pickable");
          tr.addEventListener("click", () => send(v, { block: b.id, item: r.id }));
        }
        body.append(tr);
      }
      table.append(body);
      inner.append(table);
      box.append(inner);
      return box;
    }
    case "images": {
      const g = el("div", undefined, "view-gallery");
      for (const it of b.images) {
        const f = el("figure");
        f.append(imageOf(it.image, it.label));
        if (it.label) f.append(el("figcaption", it.label, "dim"));
        g.append(f);
      }
      return g;
    }
    case "fields": {
      const form = el("form", undefined, "form");
      form.noValidate = true;
      form.addEventListener("submit", (ev) => ev.preventDefault());
      for (const f of b.fields) {
        const label = el("label", f.label || f.name, "field");
        const input = el(f.multiline ? "textarea" : "input");
        if (!f.multiline) input.type = "text";
        input.maxLength = f.max;
        input.value = f.value;
        input.autocomplete = "off";
        input.dataset.name = f.name;
        label.append(input);
        form.append(label);
      }
      return form;
    }
    case "buttons": {
      const bar = el("footer", undefined, "view-buttons");
      for (const btn of b.buttons) {
        const button = el("button", btn.label, "button");
        button.type = "button";
        button.addEventListener("click", () => send(v, { action: btn.id }));
        bar.append(button);
      }
      return bar;
    }
    default:
      return el("div");
  }
}

function render() {
  const v = list.find((x) => keyOf(x) === active) || list[0];
  if (!v) return;
  active = keyOf(v);
  const tabs = $("#view-tabs");
  tabs.hidden = list.length < 2;
  tabs.replaceChildren(...list.map((x) => {
    const t = el("button", x.view.title || x.plugin, keyOf(x) === active ? "view-tab active" : "view-tab");
    t.type = "button";
    t.addEventListener("click", () => { active = keyOf(x); render(); });
    const close = el("span", "×", "view-tab-close");
    close.title = "Zamknij";
    close.addEventListener("click", (ev) => { ev.stopPropagation(); closeView(x); });
    t.append(close);
    return t;
  }));
  document.title = v.view.title || "Wtyczka";
  $("#source").textContent = `${v.plugin} – ${Hejka.accountShort(v.jid)}`;
  // Wpisane wartości pól zostają po odświeżeniu tego samego widoku przez wtyczkę.
  const typed = values();
  $("#view").replaceChildren(...v.view.blocks.map((b) => block(v, b)));
  for (const input of $("#view").querySelectorAll("[data-name]")) {
    if (typed[input.dataset.name] !== undefined && input.value === "") input.value = typed[input.dataset.name];
  }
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
