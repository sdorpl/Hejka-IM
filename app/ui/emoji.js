// Własne emoji sieci wtyczek (API 3, od 0.9.23): znacznik `{emoji:<id>:<nazwa>}` w treści i reakcjach, zestawy do
// okna wyboru (`emoji_sets`), obrazki z pamięci programu albo – przy pierwszym użyciu – od wtyczki (`emoji_image`).
"use strict";

const HejkaEmoji = (() => {
  const MARK = "\\{emoji:([a-z0-9_-]{1,32}):([A-Za-z0-9_~-]{1,32})\\}";
  const ONE = new RegExp(`^${MARK}$`);
  const srcs = new Map(); // „konto|id” → adres `data:`
  const waiting = new Map(); // „konto|id” → funkcje czekające na obrazek
  const sets = new Map(); // konto → zestawy
  const loading = new Set();
  const MAX_SRCS = 1500;
  const key = (account, id) => `${account}|${id}`;

  /** Znacznik (np. reakcja) → {id, name}; zwykłe emoji albo tekst – `null`. */
  function parse(s) {
    const m = ONE.exec(s);
    return m && { id: m[1], name: m[2] };
  }
  const mark = (e) => `{emoji:${e.id}:${e.name}}`;

  function done(k, src) {
    if (src) {
      if (srcs.size >= MAX_SRCS) srcs.delete(srcs.keys().next().value);
      srcs.set(k, src);
    }
    const list = waiting.get(k) || [];
    waiting.delete(k);
    for (const f of list) f(src);
  }
  function fetchImage(account, id) {
    const k = key(account, id);
    Hejka.invoke("emoji_image", { account, id }).then((src) => { if (src) done(k, src); }, () => done(k, null));
  }
  /** Obrazek emoji; `then(src)` – raz, `null` – brak. */
  function want(account, id, then) {
    const k = key(account, id);
    const list = waiting.get(k);
    if (list) return list.push(then);
    const mine = [then];
    waiting.set(k, mine);
    fetchImage(account, id);
    // Wtyczka nie odpowiedziała (np. rozłączone konto) – następne narysowanie pyta od nowa.
    setTimeout(() => { if (waiting.get(k) === mine) done(k, null); }, 30000);
  }
  Hejka.listen("emoji-image", ({ account, id, ok }) => {
    const k = key(account, id);
    if (!waiting.has(k)) return;
    if (ok) fetchImage(account, id);
    else done(k, null);
  });

  const picture = (src, name) => Hejka.h("img", { class: "emoticon net-emoji", src, alt: `:${name}:`, title: `:${name}:`, draggable: "false" });
  // Obrazki w oknie wyboru wczytują się dopiero, gdy są widoczne (serwer ma do kilkuset emoji).
  const jobs = new WeakMap();
  const seen = typeof IntersectionObserver === "function" ? new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      seen.unobserve(e.target);
      const job = jobs.get(e.target);
      if (job) job();
    }
  }) : null;

  /** Emoji jako obrazek; do wczytania i bez obrazka – napis `:nazwa:`. */
  function node(account, { id, name }, lazy = false) {
    const src = srcs.get(key(account, id));
    if (src) return picture(src, name);
    const el = Hejka.h("span", { class: "net-emoji-name", title: `:${name}:` }, `:${name}:`);
    const load = () => want(account, id, (got) => { if (got) el.replaceWith(picture(got, name)); });
    if (lazy && seen) {
      jobs.set(el, load);
      seen.observe(el);
    } else {
      load();
    }
    return el;
  }

  /** Zestawy konta, `first` – zestaw na początku (serwer otwartego kanału); pierwsze wywołanie zaczyna wczytywanie. */
  function setsOf(account, first) {
    if (!sets.has(account)) load(account);
    const list = sets.get(account) || [];
    const top = list.find((s) => s.set === first);
    return top ? [top, ...list.filter((s) => s !== top)] : list;
  }
  function load(account) {
    if (loading.has(account)) return;
    loading.add(account);
    Hejka.invoke("emoji_sets", { account }).then((list) => {
      loading.delete(account);
      const had = (sets.get(account) || []).length;
      sets.set(account, list);
      // Wiersze własne z `:nazwa:` narysowane przed wczytaniem zestawów.
      if (had || list.length) document.dispatchEvent(new CustomEvent("hejka-emoji"));
    }, () => loading.delete(account));
  }
  let timer = 0;
  const stale = new Set();
  Hejka.listen("emoji-sets-changed", ({ account }) => {
    if (!sets.has(account)) return;
    // Po połączeniu zestawy przychodzą jeden po drugim – jedno wczytanie na koniec.
    stale.add(account);
    clearTimeout(timer);
    timer = setTimeout(() => {
      for (const a of stale) load(a);
      stale.clear();
    }, 300);
  });
  const has = (account, id) => setsOf(account).some((s) => s.items.some((e) => e.id === id));
  function byName(account, name, first) {
    for (const s of setsOf(account, first)) {
      const e = s.items.find((x) => x.name === name);
      if (e) return e;
    }
    return null;
  }

  /** Dzieli treść na teksty i emoji {id, name}; `named(nazwa)` – emoji dla `:nazwa:` (wiersze własne). */
  function split(body, named) {
    const marks = body.includes("{emoji:");
    if (!marks && !(named && /:[A-Za-z0-9_~-]{1,32}:/.test(body))) return [body];
    const out = [];
    let last = 0;
    const re = new RegExp(named ? `${MARK}|:([A-Za-z0-9_~-]{1,32}):` : MARK, "g");
    for (let m = re.exec(body); m; m = re.exec(body)) {
      const e = m[1] ? { id: m[1], name: m[2] } : named(m[3]);
      if (!e) {
        re.lastIndex = m.index + m[0].length - 1; // końcowy dwukropek może zaczynać następną nazwę
        continue;
      }
      if (m.index > last) out.push(body.slice(last, m.index));
      out.push(e);
      last = m.index + m[0].length;
    }
    if (last < body.length) out.push(body.slice(last));
    return out;
  }

  return { parse, mark, node, setsOf, has, byName, split };
})();
