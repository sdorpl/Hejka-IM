// Układ telefonu (etap 12d R0): wspólne komponenty, z których okna budują swój układ mobilny – funkcja
// `mobileLayout()` w pliku okna. Działają tylko w nowym interfejsie telefonu (`html.touch-modern`); na komputerze
// i w domyślnym interfejsie telefonu okno ma dotychczasowy układ. Logika okna (komendy, walidacja, zdarzenia)
// zostaje jedna – komponenty dostają dane i akcje z okna.
//
// K0 pasek widoku, K1 poziomy w widoku (Wstecz cofa poziom), K2 lista z wierszami 56–72 px, K3 akcja główna,
// K5 arkusz pytania, K10 krótki komunikat. Wygląd – mobile.css (zmienne `--hk-m-*` ze skin-contract.json).
"use strict";

Hejka.m = (() => {
  const { h } = Hejka;
  const html = document.documentElement;
  /** Nowy interfejs telefonu włączony (klasa ustawiana przez common.js, może dojść po wczytaniu skórki). */
  const active = () => html.classList.contains("touch-modern");
  const currentWindow = () => window.__TAURI__.window.getCurrentWindow();
  // Android: widok w ramce okna głównego – ten ma własny pasek z „‹” i tytułem; okno z paskiem K0 prosi o jego
  // ukrycie (main.js, `ownBar`). Na komputerze (test trybu telefonu) okno jest osobne – nie ma czego ukrywać.
  let viewLabel = null;
  try { viewLabel = window.parent !== window ? window.frameElement?.dataset.view || null : null; } catch { /* inne źródło */ }
  const tellParent = (msg) => {
    if (viewLabel) window.parent.postMessage({ hejkaView: viewLabel, ...msg }, location.origin);
  };

  /** Wykonuje `build()` raz, gdy nowy interfejs jest (albo stanie się) włączony; zwraca `true`, gdy już działa. */
  function whenActive(build) {
    if (active()) { build(); return true; }
    const mo = new MutationObserver(() => {
      if (!active()) return;
      mo.disconnect();
      build();
    });
    mo.observe(html, { attributes: true, attributeFilter: ["class"] });
    return false;
  }

  /** Zamyka okno (widok) – dno stosu poziomów. */
  const closeWindow = () => { currentWindow().close(); };

  // ------------------------------------------------------------ K0 + K1: widok z paskiem i poziomami
  /**
   * Korzeń układu mobilnego okna: pasek widoku (K0) i stos poziomów (K1). Jeden na okno.
   * `view.push({ title, body, actions, menu, search, onShow, onLeave })` – nowy poziom: `body` – treść,
   * `actions` – do 2 akcji ikonowych w pasku {icon, label, run}, `menu()` – pozycje „⋮” (jak `Hejka.popup`),
   * `search` – {placeholder, input(text)} – lupa w pasku i pole na żądanie.
   * Wstecz (systemowe, „‹”, Esc): zamyka wyszukiwanie, potem cofa poziom, na dnie – `onClose()` albo okno.
   */
  function view({ onClose } = {}) {
    const back = h("button", { type: "button", class: "m-bar-back", "aria-label": "Wstecz", title: "Wstecz" }, "‹");
    const title = h("h1", { class: "m-bar-title" });
    const tools = h("div", { class: "m-bar-tools" });
    const field = h("input", { type: "search", class: "m-bar-search", hidden: true, autocomplete: "off",
      maxlength: 256, "aria-label": "Szukaj" });
    const bar = h("header", { class: "m-bar" }, back, title, field, tools);
    const levels = h("div", { class: "m-levels" });
    const root = h("div", { class: "m-root" }, bar, levels);
    const stack = [];
    const top = () => stack[stack.length - 1] || null;

    function drawBar() {
      const lv = top();
      title.textContent = lv ? lv.title : "";
      const buttons = [];
      if (lv && lv.search && field.hidden) {
        buttons.push(h("button", { type: "button", class: "m-bar-action", "data-icon": "search", "aria-label": "Szukaj",
          title: "Szukaj", onclick: openSearch }));
      }
      for (const a of (lv && lv.actions ? lv.actions : []).slice(0, 2)) {
        buttons.push(h("button", { type: "button", class: "m-bar-action", "data-icon": a.icon || null,
          "aria-label": a.label, title: a.label, onclick: () => a.run() }, a.icon ? null : a.label));
      }
      if (lv && lv.menu) {
        buttons.push(h("button", { type: "button", class: "m-bar-action m-bar-more", "aria-label": "Więcej poleceń",
          title: "Więcej poleceń", onclick: (ev) => {
            ev.stopPropagation(); // kliknięcie na dokumencie zamyka menu
            const items = lv.menu();
            if (!items || !items.length) return;
            const r = ev.currentTarget.getBoundingClientRect();
            Hejka.popup(items, r.right, r.bottom);
          } }, "⋮"));
      }
      tools.replaceChildren(...buttons);
    }
    function openSearch() {
      const lv = top();
      if (!lv || !lv.search) return;
      field.placeholder = lv.search.placeholder || "Szukaj";
      field.value = "";
      field.hidden = false;
      title.hidden = true;
      drawBar();
      field.focus();
    }
    function closeSearch() {
      if (field.hidden) return false;
      field.hidden = true;
      title.hidden = false;
      field.value = "";
      const lv = top();
      if (lv && lv.search) lv.search.input("");
      drawBar();
      return true;
    }
    field.addEventListener("input", () => { const lv = top(); if (lv && lv.search) lv.search.input(field.value); });

    function show(lv, dir) {
      for (const l of stack) l.el.hidden = l !== lv;
      drawBar();
      if (dir && !Hejka.touch.reduced()) {
        const cls = dir > 0 ? "view-slide-next" : "view-slide-prev";
        lv.el.classList.remove("view-slide-next", "view-slide-prev");
        void lv.el.offsetWidth;
        lv.el.classList.add(cls);
        lv.el.addEventListener("animationend", () => lv.el.classList.remove(cls), { once: true });
      }
      if (lv.onShow) lv.onShow();
    }
    const me = {
      el: root,
      /** Nowy poziom nad bieżącym (albo pierwszy). Zwraca poziom: {el, setTitle, refresh}. */
      push(opts) {
        closeSearch();
        const el = h("section", { class: "m-level" }, opts.body || null);
        const lv = { ...opts, el };
        lv.setTitle = (t) => { lv.title = String(t); if (top() === lv) drawBar(); };
        lv.refresh = () => { if (top() === lv) drawBar(); };
        const prev = top();
        if (prev && prev.onLeave) prev.onLeave();
        stack.push(lv);
        levels.append(el);
        show(lv, prev ? 1 : 0);
        return lv;
      },
      /** Cofa poziom; `false` – był tylko jeden (dno). */
      pop() {
        if (stack.length < 2) return false;
        closeSearch();
        const lv = stack.pop();
        if (lv.onLeave) lv.onLeave();
        lv.el.remove();
        show(top(), -1);
        return true;
      },
      /** Zostawia tylko pierwszy poziom (np. po zmianie danych, które unieważniają głębsze). */
      reset() { while (stack.length > 1) me.pop(); },
      depth: () => stack.length,
      top,
      /** Wstecz wewnątrz widoku; `false` – nie było czego cofnąć. */
      back: () => closeSearch() || me.pop(),
    };
    back.addEventListener("click", () => {
      if (Hejka.back()) return;
      if (onClose) onClose(); else closeWindow();
    });
    Hejka.onBack(() => active() && me.back());
    // Esc (komputer – test trybu telefonu, klawiatura fizyczna) jak Wstecz; przed obsługą Esc okna, która zamyka
    // całe okno, i przed zamykaniem menu w common.js (inaczej jedno naciśnięcie zamknęłoby arkusz i cofnęło poziom).
    window.addEventListener("keydown", (ev) => {
      if (ev.key !== "Escape" || !active() || ev.defaultPrevented) return;
      if (document.querySelector("dialog[open]")) return; // okno pytania zamyka się samo
      ev.preventDefault();
      ev.stopImmediatePropagation();
      if (Hejka.back()) return;
      if (onClose) onClose(); else closeWindow();
    }, true);
    mount(root);
    return me;
  }

  /** Wstawia korzeń do okna; pod `touch-modern` układ komputerowy okna znika (mobile.css), poza nim – korzeń. */
  function mount(root) {
    document.body.append(root);
    document.body.classList.add("m-built");
    const sync = () => tellParent({ ownBar: active() });
    sync();
    new MutationObserver(sync).observe(html, { attributes: true, attributeFilter: ["class"] });
  }

  // ------------------------------------------------------------ K2: lista
  /**
   * Lista z wierszami ≥ 56 px. `row(item)` → {title, sub, icon, avatar (JID), open(), menu() → pozycje,
   * head (nagłówek arkusza akcji, jak w `Hejka.popup`), toggle: {checked, change(on)}}. Dotknięcie – `open`,
   * a bez niego menu; przytrzymanie i „⋮” – menu. `empty` – {text, action: {label, run}} dla pustej listy
   * (akcja tylko wtedy, gdy poziom nie ma akcji głównej K3 z tym samym poleceniem).
   * Zwraca {el, update(items)}.
   */
  function list({ row, empty, label = "" } = {}) {
    const ul = h("ul", { class: "m-list", role: "list", "aria-label": label || null });
    const showMenu = (r, x, y) => {
      const items = r.menu ? r.menu() : null;
      if (items && items.length) Hejka.popup(items, x, y, r.head ? { head: r.head } : {});
    };
    function update(items) {
      if (!items.length) {
        ul.replaceChildren(h("li", { class: "m-empty" },
          h("p", {}, empty && empty.text ? empty.text : "Brak pozycji"),
          empty && empty.action ? h("button", { type: "button", class: "button m-empty-action",
            onclick: () => empty.action.run() }, empty.action.label) : null));
        return;
      }
      ul.replaceChildren(...items.map((item) => {
        const r = row(item);
        const lead = r.avatar ? Hejka.avatarNode(r.avatar, "avatar m-row-avatar")
          : h("span", { class: "m-row-icon", "data-icon": r.icon || null, "aria-hidden": "true" });
        const text = h("div", { class: "m-row-text" }, h("div", { class: "m-row-title" }, r.title),
          r.sub ? h("div", { class: "m-row-sub" }, r.sub) : null);
        const end = h("div", { class: "m-row-end" });
        if (r.toggle) {
          const sw = h("input", { type: "checkbox", class: "m-switch", role: "switch", checked: !!r.toggle.checked,
            "aria-label": r.title });
          sw.addEventListener("click", (ev) => ev.stopPropagation());
          sw.addEventListener("change", () => r.toggle.change(sw.checked));
          end.append(sw);
        }
        if (r.menu) {
          end.append(h("button", { type: "button", class: "m-row-more", "aria-label": "Więcej poleceń", title: "Więcej poleceń",
            onclick: (ev) => {
              ev.stopPropagation();
              const b = ev.currentTarget.getBoundingClientRect();
              showMenu(r, b.right, b.bottom);
            } }, "⋮"));
        }
        if (r.open) end.append(h("span", { class: "m-row-chevron", "aria-hidden": "true" }, "›"));
        const li = h("li", { class: "m-row", tabindex: "0", role: "button" }, lead, text, end);
        li.addEventListener("click", (ev) => {
          if (r.open) return r.open();
          ev.stopPropagation(); // kliknięcie na dokumencie zamyka menu – to właśnie otwierane
          showMenu(r, ev.clientX, ev.clientY);
        });
        li.addEventListener("keydown", (ev) => { if (ev.key === "Enter") li.click(); });
        li.addEventListener("contextmenu", (ev) => {
          if (!r.menu) return;
          ev.preventDefault();
          showMenu(r, ev.clientX, ev.clientY);
        });
        return li;
      }));
    }
    return { el: ul, update };
  }

  // ------------------------------------------------------------ K3: akcja główna
  /** Wyraźny przycisk u dołu poziomu (pełna szerokość) albo – z `fab` – pływający okrągły „+”. */
  function primary({ label, icon, run, fab = false }) {
    if (fab) {
      return h("button", { type: "button", class: "m-fab", "aria-label": label, title: label,
        "data-icon": icon || null, onclick: () => run() }, icon ? null : "+");
    }
    return h("div", { class: "m-primary-box" },
      h("button", { type: "button", class: "button m-primary", "data-icon": icon || null, onclick: () => run() }, label));
  }

  // ------------------------------------------------------------ K5: arkusz pytania
  /**
   * Pytanie jako arkusz od dołu – te same opcje i wynik co `Hejka.ask` (wartości albo null). Wstecz, tło
   * i przeciągnięcie uchwytu = Anuluj. Poza nowym interfejsem – zwykłe okno pytania.
   */
  function ask(opts) {
    if (!active()) return Hejka.ask(opts);
    return new Promise((resolve) => {
      let done = false;
      let sh = null;
      const finish = (v) => {
        if (done) return;
        done = true;
        if (sh) sh.close("done");
        resolve(v);
      };
      const form = Hejka.askForm(opts, finish);
      sh = Hejka.sheet({ cls: "m-ask", label: opts.title || "", parts: [form], onClose: () => finish(null) });
      // Pole do pisania dostaje fokus (klawiatura) tylko przy jednym polu tekstowym – jak w pytaniu „Dodaj”;
      // przy kilku polach użytkownik wybiera sam.
      const typed = form.querySelectorAll("input:not([type=checkbox]), textarea");
      if (typed.length === 1) {
        typed[0].focus();
        if (typed[0].select) typed[0].select();
      }
    });
  }
  const confirm = (title, text, ok = "Tak", cancel = "Nie") =>
    ask({ title, text, ok, cancel }).then((v) => v !== null);

  // ------------------------------------------------------------ K10: krótki komunikat
  let snack = null;
  /** Wynik działania u dołu ekranu na `ms` (domyślnie 4 s), z opcjonalną akcją {label, run} (np. „Cofnij”). */
  function snackbar(text, { action, ms = 4000 } = {}) {
    if (!active()) { Hejka.notice(text); return; }
    if (snack) { snack.bar.remove(); clearTimeout(snack.timer); }
    const bar = h("div", { class: "undo-bar snackbar m-snack", role: "status" }, h("span", { class: "undo-text" }, String(text)),
      h("button", { type: "button", class: "undo-button", onclick: () => {
        bar.remove();
        if (action) action.run();
      } }, action ? action.label : "OK"));
    document.body.append(bar);
    const me = { bar, timer: setTimeout(() => bar.remove(), ms) };
    snack = me;
  }

  return { active, whenActive, view, list, primary, ask, confirm, snackbar };
})();
