// Wspólne dla okien: wywołania rdzenia, zdarzenia, budowanie DOM bez innerHTML, okna dialogowe.
// Dane z rdzenia (nazwy, opisy, treść wiadomości) pochodzą z sieci – tylko textContent.
"use strict";

const Hejka = (() => {
  const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
  const listen = (name, fn) => window.__TAURI__.event.listen(name, (ev) => fn(ev.payload));
  const $ = (sel, root = document) => root.querySelector(sel);

  /** Element z atrybutami i dziećmi; tekst zawsze jako węzeł tekstowy. */
  function h(tag, attrs = {}, ...children) {
    const el = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs)) {
      if (v === undefined || v === null || v === false) continue;
      if (k === "class") el.className = v;
      else if (k === "dataset") Object.assign(el.dataset, v);
      else if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
      else el.setAttribute(k, v === true ? "" : String(v));
    }
    for (const c of children.flat()) {
      if (c === undefined || c === null || c === false) continue;
      el.append(c instanceof Node ? c : document.createTextNode(String(c)));
    }
    return el;
  }

  /** Stany – kolejność i nazwy jak w menu stanów. */
  const STATES = [
    ["available", "Połączony"],
    ["chatty", "Wolny"],
    null,
    ["away", "Oddalony"],
    ["extended_away", "Nieobecny"],
    ["busy", "Nie przeszkadzać"],
    null,
    ["unavailable", "Rozłączony"],
  ];
  const stateName = (s) => (STATES.find((x) => x && x[0] === s) || [s, "Rozłączony"])[1];

  const CHAT_STATES = {
    active: "Aktywny",
    composing: "Pisze…",
    paused: "Przestał pisać",
    inactive: "Nieaktywny",
    gone: "Zamknął rozmowę",
  };

  function notice(text) {
    const box = $("#notices");
    if (!box) return;
    const item = h("div", { class: "notice" }, String(text),
      h("button", { type: "button", title: "Zamknij", onclick: () => item.remove() }, "×"));
    box.append(item);
    while (box.children.length > 5) box.firstElementChild.remove();
  }

  /** Okno dialogowe z polami; zwraca obiekt wartości albo null (Anuluj). */
  function ask({ title, text, fields = [], ok = "OK", cancel = "Anuluj", validate }) {
    return new Promise((resolve) => {
      const err = h("p", { class: "error", role: "alert" });
      const inputs = fields.map((f) => {
        let input;
        if (f.type === "select") {
          input = h("select", { name: f.name }, f.options.map(([v, label]) =>
            h("option", { value: v, selected: String(v) === String(f.value) }, label)));
        } else if (f.type === "checkbox") {
          input = h("input", { name: f.name, type: "checkbox", checked: !!f.value });
          return h("label", { class: "check" }, input, " ", f.label);
        } else if (f.type === "textarea") {
          input = h("textarea", { name: f.name, rows: 5, maxlength: f.max || 65536 });
          input.value = f.value || "";
        } else {
          input = h("input", { name: f.name, type: f.type || "text", maxlength: f.max || 1024,
            placeholder: f.placeholder, autocomplete: "off" });
          input.value = f.value || "";
        }
        return h("label", {}, f.label, input);
      });
      const form = h("form", { method: "dialog", novalidate: true },
        h("h1", {}, title), text ? h("p", { class: "text" }, text) : null, inputs, err,
        h("div", { class: "buttons" },
          h("button", { type: "submit", class: "button", value: "ok" }, ok),
          cancel ? h("button", { type: "button", class: "button", onclick: () => finish(null) }, cancel) : null));
      const dlg = h("dialog", { class: "ask" }, form);
      let done = false;
      function finish(v) {
        if (done) return;
        done = true;
        dlg.close();
        dlg.remove();
        resolve(v);
      }
      form.addEventListener("submit", async (ev) => {
        ev.preventDefault();
        const values = {};
        for (const el of form.elements) {
          if (!el.name) continue;
          values[el.name] = el.type === "checkbox" ? el.checked : el.value;
        }
        if (validate) {
          const msg = await validate(values);
          if (msg) {
            err.textContent = String(msg);
            return;
          }
        }
        finish(values);
      });
      dlg.addEventListener("cancel", (ev) => { ev.preventDefault(); finish(null); });
      document.body.append(dlg);
      dlg.showModal();
      const first = form.querySelector("input:not([type=checkbox]), textarea, select");
      if (first) { first.focus(); if (first.select) first.select(); }
    });
  }

  const confirm = (title, text, ok = "Tak", cancel = "Nie") =>
    ask({ title, text, ok, cancel }).then((v) => v !== null);

  /** Menu kontekstowe z pozycji: {label, action, disabled, bold, sub:[…]} albo null (separator). */
  function popup(items, x, y) {
    closePopups();
    const build = (list) => h("div", { class: "popup", role: "menu" }, list.map((it) => {
      if (!it) return h("hr");
      const btn = h("button", { type: "button", role: "menuitem", disabled: it.disabled,
        class: [it.bold ? "bold" : "", it.sub ? "has-sub" : "", it.checked ? "checked" : ""].join(" ").trim() || null },
        it.label);
      if (it.sub) {
        const sub = build(it.sub);
        sub.classList.add("sub");
        const wrap = h("div", { class: "sub-wrap" }, btn, sub);
        return wrap;
      }
      btn.addEventListener("click", (ev) => { ev.stopPropagation(); closePopups(); if (it.action) it.action(); });
      return btn;
    }));
    const menu = build(items);
    menu.classList.add("root");
    document.body.append(menu);
    const r = menu.getBoundingClientRect();
    menu.style.left = `${Math.max(0, Math.min(x, innerWidth - r.width - 2))}px`;
    menu.style.top = `${Math.max(0, Math.min(y, innerHeight - r.height - 2))}px`;
  }
  function closePopups() {
    document.querySelectorAll(".popup.root").forEach((m) => m.remove());
  }
  document.addEventListener("click", closePopups);
  document.addEventListener("keydown", (ev) => { if (ev.key === "Escape") closePopups(); });
  window.addEventListener("blur", closePopups);

  const pad = (n) => String(n).padStart(2, "0");
  const time = (secs) => {
    const d = new Date(secs * 1000);
    return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
  };

  return { invoke, listen, $, h, STATES, stateName, CHAT_STATES, notice, ask, confirm, popup, closePopups, time };
})();
