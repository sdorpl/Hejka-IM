// GIF-y: zakładka okna wyboru (popularne, ulubione, szukanie) dla kont z wyszukiwarką (`gif_support`). Wyniki
// przychodzą zdarzeniem `gif-results`, podgląd (`gif_file`) wczytuje się dopiero, gdy go widać. Wybór wysyła adres GIF-a.
"use strict";

const HejkaGifs = (() => {
  const { h, invoke, listen } = Hejka;
  const support = new Map(); // konto → {name, favorites} albo null
  const waiting = new Map(); // „konto|id” → funkcje czekające na podgląd
  const TIMEOUT = 15000;
  const calm = matchMedia("(prefers-reduced-motion: reduce)");

  function load(account) {
    support.set(account, null);
    invoke("gif_support", { account }).then((s) => {
      support.set(account, s);
      if (s) document.dispatchEvent(new CustomEvent("hejka-gifs"));
    }, () => support.delete(account));
  }
  /** Wyszukiwarka konta; pierwsze wywołanie zaczyna wczytywanie. */
  function of(account) {
    if (!support.has(account)) load(account);
    return support.get(account);
  }
  listen("gif-support", ({ account }) => load(account));

  // ---------------------------------------------------------------- podglądy

  function done(k, src) {
    const list = waiting.get(k) || [];
    waiting.delete(k);
    for (const f of list) f(src);
  }
  function fetchFile(account, id) {
    const k = `${account}|${id}`;
    invoke("gif_file", { account, id }).then((src) => { if (src) done(k, src); }, () => done(k, null));
  }
  listen("gif-file", ({ account, id, ok }) => {
    const k = `${account}|${id}`;
    if (!waiting.has(k)) return;
    if (ok) fetchFile(account, id);
    else done(k, null);
  });
  const views = new WeakMap();
  const seen = new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      seen.unobserve(e.target);
      views.get(e.target)?.();
    }
  });
  /** Podgląd: nazwa, a po wczytaniu obrazek (przy ograniczonym ruchu – pierwsza klatka). */
  function face(account, gif) {
    const name = gif.name || "GIF";
    const el = h("span", { class: "gif" }, name);
    views.set(el, () => {
      const k = `${account}|${gif.id}`;
      const show = (src) => {
        if (!src) return;
        const img = h("img", { src, alt: "", draggable: "false" });
        img.addEventListener("error", () => el.replaceChildren(name));
        if (calm.matches) {
          img.addEventListener("load", () => {
            const c = h("canvas", {});
            c.width = img.naturalWidth;
            c.height = img.naturalHeight;
            c.getContext("2d").drawImage(img, 0, 0);
            img.replaceWith(c);
          }, { once: true });
        }
        el.replaceChildren(img);
      };
      if (waiting.has(k)) return waiting.get(k).push(show);
      waiting.set(k, [show]);
      fetchFile(account, gif.id);
    });
    seen.observe(el);
    return el;
  }

  // ---------------------------------------------------------------- wybór

  const panels = new Set(); // otwarte zakładki, którym przekazać wyniki
  listen("gif-results", (r) => { for (const p of panels) p(r); });

  /** Zawartość zakładki „GIF-y”: `pick(gif)` – wybór, `menu(pozycja, ev)` – menu, `redraw()` – narysuj od nowa,
   *  `alive()` – czy okno wyboru jest jeszcze otwarte. Zwraca funkcję dającą szablon Lit. */
  function panel(account, { pick, menu, redraw, alive, notice }) {
    let list = "trending";
    let query = "";
    let state = null; // {items} | {error} | {busy}; null – jeszcze nie szukano
    let request = 0;
    let early = null; // wynik, który wyprzedził numer prośby
    let nodes = new Map();
    let typing = 0;
    let limit = 0;
    const finish = (s) => {
      clearTimeout(limit);
      request = 0;
      state = s;
      nodes = new Map();
      redraw();
    };
    const result = (r) => {
      if (!alive()) return panels.delete(result);
      if (r.account !== account) return;
      if (r.request !== request) { early = r; return; }
      finish(r.error !== undefined ? { error: r.error || tr("Nie udało się pobrać GIF-ów.") } : { items: r.items });
    };
    let turn = 0;
    async function search() {
      const mine = ++turn;
      panels.add(result);
      clearTimeout(limit);
      request = 0;
      early = null;
      state = { busy: true };
      redraw();
      try {
        const q = query.trim();
        const n = await invoke("gif_search", { account, list: q ? "search" : list, query: q });
        if (mine !== turn) return;
        request = n;
        limit = setTimeout(() => { if (mine === turn && alive()) finish({ error: tr("Sieć nie odpowiedziała na czas.") }); }, TIMEOUT);
        if (early && early.request === n) result(early);
      } catch (e) {
        if (mine === turn) finish({ error: String(e) });
      }
    }
    const open = (name) => { list = name; query = ""; search(); };
    const favorite = (gif, ev) => {
      ev.preventDefault();
      if (!of(account)?.favorites) return;
      const on = query.trim() !== "" || list !== "favorites";
      menu({ label: on ? tr("Dodaj GIF do ulubionych") : tr("Usuń GIF z ulubionych"),
        action: () => invoke("gif_favorite", { account, id: gif.id, on }).then(() => {
          if (on || !state?.items || !alive()) return;
          state = { items: state.items.filter((g) => g.id !== gif.id) };
          redraw();
        }).catch(notice) }, ev);
    };
    const cell = (gif) => {
      if (!nodes.has(gif.id)) nodes.set(gif.id, face(account, gif));
      return Lit.html`<button type="button" title=${gif.name} aria-label=${gif.name || "GIF"}
        @click=${() => pick(gif)} @contextmenu=${(ev) => favorite(gif, ev)}>${nodes.get(gif.id)}</button>`;
    };
    const tab = (name, text) => Lit.html`<button type="button" class=${!query.trim() && list === name ? "active" : Lit.nothing}
      aria-pressed=${String(!query.trim() && list === name)} @click=${() => open(name)}>${text}</button>`;
    return () => {
      if (!state) queueMicrotask(() => { if (!state && alive()) search(); });
      const s = of(account);
      const label = s?.name ? tr("Szukaj w {name}", { name: s.name }) : tr("Szukaj GIF-ów");
      const empty = !query.trim() && list === "favorites" ? tr("Ulubiony GIF dodasz w jego menu.") : tr("Nie znaleziono GIF-ów.");
      return Lit.html`<div class="stickers gifs">
        <input type="search" class="stickers-search" maxlength="100" placeholder=${label} aria-label=${label} .value=${query}
          @input=${(ev) => { query = ev.target.value; clearTimeout(typing); typing = setTimeout(() => { if (alive()) search(); }, 400); }}>
        ${s?.favorites ? Lit.html`<div class="emots-tabs">${tab("trending", tr("Popularne"))}${tab("favorites", tr("Ulubione"))}</div>` : Lit.nothing}
        ${state?.error ? Lit.html`<p class="reaction-empty">${state.error}
            <button type="button" class="button" @click=${search}>${tr("Spróbuj ponownie")}</button></p>`
          : !state?.items ? Lit.html`<p class="reaction-empty">${tr("Wczytywanie…")}</p>`
          : !state.items.length ? Lit.html`<p class="reaction-empty">${empty}</p>`
          : Lit.html`<div class="gifs-grid">${Lit.repeat(state.items, (g) => g.id, cell)}</div>`}
      </div>`;
    };
  }

  return { of, panel };
})();
