// Naklejki: znacznik `{sticker:<id>:<nazwa>}` w treści, zestawy konta (`sticker_sets`), pliki z pamięci programu
// albo – przy pierwszym użyciu – z sieci (`sticker_file`), wybór w oknie emotek i ulubione. Okno nie pyta o rodzaj
// sieci: konto ma naklejki, gdy ma zestawy.
//
// Pliki to obrazki (PNG, APNG, GIF, WebP) i animacje Lottie. Lottie rysuje na `canvas` biblioteka lottie-web 5.13.0
// (MIT, vendor/LICENSE-lottie-web.txt; plik build/player/lottie_light_canvas.min.js z npm bez zmian – odmiana bez
// wyrażeń, więc bez `eval`), wczytywana dopiero przy pierwszej takiej naklejce. Treść animacji sprawdza rdzeń.
"use strict";

const HejkaStickers = (() => {
  const { h, invoke, listen } = Hejka;
  const MARK = /\{sticker:([a-z0-9_-]{1,64}):([^{}\n]{1,64})\}/g;
  const RECENT = "hejka-stickers-recent";
  const MAX_RECENT = 24;
  const MAX_BYTES = 40e6; // pliki w pamięci okna
  const files = new Map(); // „konto|id” → {kind, data}, od najdawniej użytych
  let bytes = 0;
  const waiting = new Map(); // „konto|id” → funkcje czekające na plik
  const sets = new Map(); // konto → zestawy
  const loading = new Set();
  const key = (account, id) => `${account}|${id}`;
  const calm = matchMedia("(prefers-reduced-motion: reduce)");

  // ---------------------------------------------------------------- treść

  /** Dzieli treść na teksty i naklejki {id, name}; naklejka zabiera znak nowego wiersza po obu stronach. */
  function split(body) {
    if (!body || !body.includes("{sticker:")) return [body || ""];
    const out = [];
    let last = 0;
    const text = (s, before, after) => {
      const t = s.slice(before && s.startsWith("\n") ? 1 : 0);
      const cut = after && t.endsWith("\n") ? t.slice(0, -1) : t;
      if (cut) out.push(cut);
    };
    for (const m of body.matchAll(MARK)) {
      text(body.slice(last, m.index), last > 0, true);
      out.push({ id: m[1], name: m[2] });
      last = m.index + m[0].length;
    }
    if (last < body.length) text(body.slice(last), last > 0, false);
    return out;
  }
  /** Sama naklejka (jedna albo kilka) bez tekstu. */
  const only = (body) => split(body).every((p) => typeof p !== "string") && Boolean(body);
  const has = (body) => split(body).some((p) => typeof p !== "string");
  const label = (name) => tr("[naklejka: {name}]", { name });

  // ---------------------------------------------------------------- pliki

  function keep(k, file) {
    files.set(k, file);
    bytes += file.data.length;
    for (const [old, f] of files) {
      if (bytes <= MAX_BYTES || old === k) break;
      files.delete(old);
      bytes -= f.data.length;
    }
  }
  function done(k, file) {
    if (file && !files.has(k)) keep(k, file);
    const list = waiting.get(k) || [];
    waiting.delete(k);
    for (const f of list) f(file);
  }
  function fetchFile(account, id) {
    const k = key(account, id);
    invoke("sticker_file", { account, id }).then((file) => { if (file) done(k, file); }, () => done(k, null));
  }
  /** Plik naklejki; `then(plik)` – raz, `null` – brak. */
  function want(account, id, then) {
    const k = key(account, id);
    if (files.has(k)) return then(files.get(k));
    const list = waiting.get(k);
    if (list) return list.push(then);
    const mine = [then];
    waiting.set(k, mine);
    fetchFile(account, id);
    // Sieć nie odpowiedziała (np. rozłączone konto) – następne narysowanie pyta od nowa.
    setTimeout(() => { if (waiting.get(k) === mine) done(k, null); }, 30000);
  }
  listen("sticker-file", ({ account, id, ok }) => {
    const k = key(account, id);
    if (!waiting.has(k)) return;
    if (ok) fetchFile(account, id);
    else done(k, null);
  });

  let engine = null;
  /** Biblioteka Lottie – wczytana raz, gdy jest potrzebna. */
  function lottieReady() {
    engine ||= new Promise((resolve, reject) => {
      const s = document.createElement("script");
      s.src = "vendor/lottie-light-canvas.min.js";
      s.onload = () => resolve(window.lottie);
      s.onerror = () => { engine = null; reject(new Error("lottie")); };
      document.head.append(s);
    });
    return engine;
  }

  // ---------------------------------------------------------------- obrazek

  // Naklejka wczytuje się dopiero, gdy ją widać; animacja Lottie poza widokiem stoi, a po usunięciu z okna znika.
  const views = new WeakMap();
  const seen = new IntersectionObserver((entries) => {
    for (const e of entries) {
      const v = views.get(e.target);
      if (!v) continue;
      if (e.isIntersecting) v.show();
      else v.hide();
    }
  });
  const playing = new Set();
  document.addEventListener("visibilitychange", () => {
    for (const v of playing) v.turn(v.visible && !document.hidden);
  });

  /** Naklejka: puste pole, potem obrazek albo animacja; bez pliku – napis. `still` – animacja tylko pod wskaźnikiem. */
  function node(account, { id, name }, still = false) {
    const el = h("span", { class: "sticker", role: "img", "aria-label": label(name), title: name });
    const v = { anim: null, asked: false, visible: false, turn(on) { if (v.anim) v.anim[on ? "play" : "pause"](); } };
    const fail = () => el.replaceWith(h("span", { class: "sticker-name" }, label(name)));
    const image = (src) => {
      const img = h("img", { src, alt: "", draggable: "false" });
      img.addEventListener("error", fail);
      // Ograniczony ruch: pierwsza klatka zamiast GIF-a i APNG.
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
    const animation = async (text) => {
      try {
        const lottie = await lottieReady();
        if (!el.isConnected) { v.asked = false; return; }
        const data = JSON.parse(text);
        const canvas = h("canvas", {});
        const side = Math.round((el.clientWidth || 160) * Math.min(devicePixelRatio || 1, 2));
        const scale = side / Math.max(data.w, data.h);
        canvas.width = Math.max(1, Math.round(data.w * scale));
        canvas.height = Math.max(1, Math.round(data.h * scale));
        v.anim = lottie.loadAnimation({ renderer: "canvas", loop: true, autoplay: false, animationData: data,
          rendererSettings: { context: canvas.getContext("2d"), clearCanvas: true, preserveAspectRatio: "xMidYMid meet" } });
        v.anim.goToAndStop(0, true);
        el.replaceChildren(canvas);
        if (!calm.matches && !still) {
          playing.add(v);
          v.turn(v.visible && !document.hidden);
        }
      } catch {
        fail();
      }
    };
    v.show = () => {
      v.visible = true;
      if (v.anim) return playing.has(v) ? v.turn(!document.hidden) : undefined;
      if (v.asked) return;
      v.asked = true;
      want(account, id, (file) => {
        if (!file) return fail();
        if (file.kind === "lottie") animation(file.data);
        else image(file.data);
      });
    };
    v.hide = () => {
      v.visible = false;
      if (!v.anim) return;
      v.turn(false);
      if (el.isConnected) return;
      playing.delete(v);
      v.anim.destroy();
      v.anim = null;
      v.asked = false;
    };
    if (still) {
      el.addEventListener("pointerenter", () => { if (!calm.matches) v.turn(true); });
      el.addEventListener("pointerleave", () => v.turn(false));
    }
    views.set(el, v);
    seen.observe(el);
    return el;
  }

  // ---------------------------------------------------------------- zestawy

  function load(account) {
    if (loading.has(account)) return;
    loading.add(account);
    invoke("sticker_sets", { account }).then((list) => {
      sets.set(account, list);
      document.dispatchEvent(new CustomEvent("hejka-stickers"));
    }, () => {}).finally(() => loading.delete(account));
  }
  /** Zestawy konta: ulubione, zestaw `first` (serwer otwartego kanału), reszta; pierwsze wywołanie zaczyna wczytywanie. */
  function setsOf(account, first) {
    if (!sets.has(account)) load(account);
    const rank = (s) => (s.favorites ? 0 : s.set === first ? 1 : 2);
    return [...(sets.get(account) || [])].sort((a, b) => rank(a) - rank(b));
  }
  let timer = 0;
  const stale = new Set();
  listen("sticker-sets-changed", ({ account }) => {
    if (!sets.has(account)) return;
    // Po połączeniu zestawy przychodzą jeden po drugim – jedno wczytanie na koniec.
    stale.add(account);
    clearTimeout(timer);
    timer = setTimeout(() => {
      for (const a of stale) load(a);
      stale.clear();
    }, 300);
  });

  const favoritesOf = (account) => setsOf(account).find((s) => s.favorites);
  /** Pozycja menu naklejki `id`: ulubione; `undefined` – sieć ich nie ma. */
  function favoriteItem(account, id, notice) {
    const f = favoritesOf(account);
    if (!f) return undefined;
    const on = !f.items.some((s) => s.id === id);
    return { label: on ? tr("Dodaj naklejkę do ulubionych") : tr("Usuń naklejkę z ulubionych"),
      action: () => invoke("sticker_favorite", { account, id, on }).catch(notice) };
  }

  function recentOf(account) {
    try {
      const list = (JSON.parse(localStorage.getItem(RECENT) || "{}") || {})[account];
      return Array.isArray(list) ? list.filter((x) => typeof x === "string") : [];
    } catch {
      return [];
    }
  }
  /** Zapamiętuje wysłaną naklejkę („Ostatnio używane”). */
  function record(account, id) {
    try {
      const all = JSON.parse(localStorage.getItem(RECENT) || "{}") || {};
      all[account] = [id, ...recentOf(account).filter((x) => x !== id)].slice(0, MAX_RECENT);
      localStorage.setItem(RECENT, JSON.stringify(all));
    } catch { /* pamięć okna niedostępna – bez ostatnich */ }
  }

  // ---------------------------------------------------------------- wybór

  /** Zawartość zakładki „Naklejki”: szukanie i rozwijane zestawy. `pick(id)` – wybór, `menu(id, ev)` – menu naklejki,
   *  `redraw()` – narysuj od nowa. Zwraca funkcję dającą szablon Lit. */
  function panel(account, first, { pick, menu, redraw }) {
    let query = "";
    const folds = new Map(); // zestaw → rozwinięty (kliknięty nagłówek)
    const nodes = new Map(); // naklejka w wyborze → element (rysowanie od nowa nie wczytuje jej drugi raz)
    const face = (place, s) => {
      const k = `${place} ${s.id}`;
      if (!nodes.has(k)) nodes.set(k, node(account, s, true));
      return nodes.get(k);
    };
    const cell = (place) => (s) => Lit.html`<button type="button" title=${s.name} aria-label=${s.name}
      @click=${() => pick(s.id)} @contextmenu=${(ev) => { ev.preventDefault(); menu(s.id, ev); }}>${face(place, s)}</button>`;
    const grid = (place, items) => Lit.html`<div class="stickers-grid">${Lit.repeat(items, (s) => s.id, cell(place))}</div>`;
    const section = (s, i) => {
      const open = folds.has(s.set) ? folds.get(s.set) : i === 0 || s.favorites;
      return Lit.html`<h4><button type="button" class="reaction-set" aria-expanded=${String(open)}
          @click=${() => { folds.set(s.set, !open); redraw(); }}>${open ? "▾" : "▸"} ${s.name || tr("Naklejki")} (${s.items.length})</button></h4>
        ${!open ? Lit.nothing : s.items.length ? grid(s.set, s.items)
          : Lit.html`<p class="reaction-empty">${tr("Ulubioną dodasz w menu naklejki.")}</p>`}`;
    };
    return () => {
      const list = setsOf(account, first);
      const all = new Map(list.flatMap((s) => s.items).map((s) => [s.id, s]));
      const q = query.trim().toLowerCase();
      const found = q ? [...all.values()].filter((s) => `${s.name} ${s.tags || ""}`.toLowerCase().includes(q)).slice(0, 200) : [];
      const recent = recentOf(account).map((id) => all.get(id)).filter(Boolean);
      const plain = list.filter((s) => !s.favorites);
      return Lit.html`<div class="stickers">
        <input type="search" class="stickers-search" maxlength="64" placeholder=${tr("Znajdź naklejkę")} aria-label=${tr("Znajdź naklejkę")}
          .value=${query} @input=${(ev) => { query = ev.target.value; redraw(); }}>
        ${q ? (found.length ? grid("?", found) : Lit.html`<p class="reaction-empty">${tr("Nie ma takiej naklejki.")}</p>`) : Lit.html`
          ${list.filter((s) => s.favorites).map(section)}
          ${recent.length ? Lit.html`<h4>${tr("Ostatnio używane")}</h4>${grid("ostatnie", recent)}` : Lit.nothing}
          ${Lit.repeat(plain, (s) => s.set, section)}`}
      </div>`;
    };
  }

  return { split, only, has, node, setsOf, favoriteItem, record, panel };
})();
