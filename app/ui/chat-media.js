// Filmy w rozmowie i podglądy odnośników w tekście wiadomości (od 0.9.34).
//
// Film odebrany (`{media:….mp4|mov|mkv}`) pokazuje pierwszą klatkę, gdy widać go w oknie; film z odnośnika pobiera się
// dopiero po naciśnięciu ▶. Treść daje program (`chat_video`, `video_preview`) – okno samo nie łączy się z siecią –
// a odtwarza ją element <video> z adresu `blob:`. Krótki film bez dźwięku (GIF w sieciach, które zapisują go jako
// MP4) gra w pętli jak obrazek. Gdy system nie umie odtworzyć filmu, zostaje karta pliku z „Pobierz”.
"use strict";

const HejkaMedia = (() => {
  const { h, invoke, notice } = Hejka;
  const VIDEO_EXT = /\.(mp4|m4v|mov)$/i;
  /** Najdłuższy film bez dźwięku pokazywany jak GIF (s). */
  const LOOP_MAX = 30;
  const KEPT_MAX = 6; // filmy w pamięci okna: klucz → { url, silent, size }, od najdawniej użytych
  const KEPT_BYTES = 96 * 1024 * 1024;
  const POSTERS_MAX = 80;
  const films = new Map();
  const posters = new Map(); // klucz → { src, duration, loop }
  /** WebKitGTK (Linux) sam wstrzymuje wyciszony film, którego nie widać, i zakleszcza przy tym całe okno – tam filmu
   *  nie wyciszamy: samo wczytanie klatki nie gra, a w pętli grają tylko filmy bez dźwięku. Inne widoki bez wyciszenia
   *  nie zaczną odtwarzać same. */
  const canMute = !/Linux/.test(navigator.userAgent) || /Android/.test(navigator.userAgent);
  const calm = matchMedia("(prefers-reduced-motion: reduce)");

  function keep(k, film) {
    films.set(k, film);
    let bytes = [...films.values()].reduce((n, f) => n + f.size, 0);
    for (const [old, f] of films) {
      if (old === k || (films.size <= KEPT_MAX && bytes <= KEPT_BYTES)) break;
      films.delete(old);
      URL.revokeObjectURL(f.url);
      bytes -= f.size;
    }
    return film;
  }

  const running = new Map(); // klucz → pobieranie w toku (ten sam film w dwóch wierszach)
  /** Film `item` z pamięci okna albo z programu. */
  function fetchFilm(item) {
    const had = films.get(item.key);
    if (had) {
      films.delete(item.key);
      films.set(item.key, had);
      return Promise.resolve(had);
    }
    if (!running.has(item.key)) {
      running.set(item.key, item.load().then(({ src, silent }) => {
        const blob = new Blob([dataUrlBytes(src)], { type: src.slice(5, src.indexOf(";")) });
        return keep(item.key, { url: URL.createObjectURL(blob), silent, size: blob.size });
      }).finally(() => running.delete(item.key)));
    }
    return running.get(item.key);
  }

  /** Klatka filmu jako mały JPEG; `null` – jeszcze jej nie ma. */
  function frameOf(video) {
    const k = Math.min(1, 480 / Math.max(video.videoWidth, video.videoHeight, 1));
    const canvas = h("canvas");
    canvas.width = Math.round(video.videoWidth * k);
    canvas.height = Math.round(video.videoHeight * k);
    if (!canvas.width || !canvas.height) return null;
    try {
      canvas.getContext("2d").drawImage(video, 0, 0, canvas.width, canvas.height);
      return canvas.toDataURL("image/jpeg", 0.8);
    } catch {
      return null;
    }
  }

  const seen = new WeakMap(); // kafelek → co zrobić, gdy go widać (true) i gdy zniknie (false)
  const watcher = new IntersectionObserver((entries) => {
    for (const e of entries) seen.get(e.target)?.(e.isIntersecting);
  });

  /** Kafelek filmu. `item`: `key`, `load()` → { src, silent }, `save()`, `name` (z odnośnika), `auto` – klatka od razu,
   *  gdy film widać; `failed()` – element zamiast filmu, którego nie da się pokazać. */
  function filmNode(item) {
    const known = posters.get(item.key);
    const poster = h("img", { class: "film-poster", alt: "" });
    const video = h("video", { class: "film-video", playsinline: "", preload: "auto" });
    const play = h("button", { type: "button", class: "film-play", title: tr("Odtwórz film"), "aria-label": tr("Odtwórz film") });
    const clock = h("span", { class: "film-time" });
    const stage = h("div", { class: "film-stage" }, poster, video, play, clock, item.save ? saveIcon(item.save, "image-get") : null);
    const node = h("div", { class: "attachment film" }, stage);
    if (item.name) node.append(h("span", { class: "attachment-name", title: item.title || item.name }, item.name));
    let ready = null;
    let dead = false;
    let visible = false;
    const still = (p) => {
      if (p.src) poster.src = p.src;
      node.classList.toggle("has-poster", Boolean(p.src));
      clock.textContent = p.loop ? "GIF" : Number.isFinite(p.duration) ? fmtClock(p.duration) : "";
    };
    const fail = () => {
      if (dead) return;
      dead = true;
      watcher.unobserve(node);
      node.replaceWith(item.failed());
    };
    /** Wczytuje film do odtwarzacza; po nim znane są klatka, czas i to, czy grać go jak GIF. */
    const prepare = () => {
      if (!ready) {
        node.classList.add("loading");
        ready = fetchFilm(item).then((film) => new Promise((resolve, reject) => {
          video.addEventListener("loadeddata", () => resolve(film), { once: true });
          video.addEventListener("error", () => reject(new Error(tr("Tego filmu nie da się tu odtworzyć."))), { once: true });
          video.src = film.url;
          video.load();
        })).then((film) => {
          const loop = film.silent && video.duration <= LOOP_MAX;
          const p = { src: frameOf(video), duration: video.duration, loop };
          posters.delete(item.key);
          posters.set(item.key, p);
          if (posters.size > POSTERS_MAX) posters.delete(posters.keys().next().value);
          still(p);
          return p;
        }).finally(() => node.classList.remove("loading"));
      }
      return ready;
    };
    const drop = () => {
      video.removeAttribute("src");
      video.load();
      ready = null;
    };
    const loopNow = () => {
      video.loop = true;
      if (canMute) video.muted = true;
      node.classList.add("playing", "film-loop");
      video.play().catch(() => node.classList.remove("playing"));
    };
    const start = () => {
      play.disabled = true;
      prepare().then((p) => {
        if (p.loop) return loopNow();
        if (playingVoice && playingVoice !== video) playingVoice.pause();
        playingVoice = video;
        video.controls = true;
        node.classList.add("playing");
        return video.play();
      }).catch((e) => {
        // Błąd pobrania (za duży, brak sieci) i film, którego system nie zna – powód i karta pliku.
        notice(e);
        fail();
      }).finally(() => { play.disabled = false; });
    };
    play.addEventListener("click", (ev) => { ev.stopPropagation(); start(); });
    poster.addEventListener("click", (ev) => { ev.stopPropagation(); start(); });
    // GIF: kliknięcie zatrzymuje i wznawia.
    video.addEventListener("click", () => {
      if (!node.classList.contains("film-loop")) return;
      if (video.paused) video.play().catch(() => {});
      else video.pause();
    });
    video.addEventListener("ended", () => {
      video.controls = false;
      node.classList.remove("playing");
    });
    if (known) still(known);
    seen.set(node, (on) => {
      visible = on;
      if (!on) {
        if (node.classList.contains("film-loop")) video.pause();
        return;
      }
      if (node.classList.contains("film-loop")) return void video.play().catch(() => {});
      if (!item.auto || ready || (posters.has(item.key) && !(posters.get(item.key).loop && !calm.matches))) return;
      prepare().then((p) => {
        if (p.loop && !calm.matches && visible) loopNow();
        else if (!node.classList.contains("playing") && !play.disabled) drop(); // została klatka
      }).catch(fail);
    });
    watcher.observe(node);
    return node;
  }

  /** Odebrany film z pamięci programu. */
  const stored = (name, save) => filmNode({ key: `media|${name}`, load: () => invoke("chat_video", { name }), save, auto: true,
    failed: () => h("div", { class: "attachment" }, h("span", { class: "attachment-name" }, tr("[film]")),
      h("button", { type: "button", class: "button attachment-get", title: tr("Pobierz do folderu odebranych"), onclick: save }, tr("Pobierz"))) });

  /** Film z odnośnika; `card()` – karta pliku na wypadek błędu. */
  const linked = (c, url, name, save, card) => filmNode({ key: `url|${c.account}|${url}`, name, title: url.split("#")[0], save,
    load: () => invoke("video_preview", { account: c.account, url }), failed: card });

  // ---------------------------------------------------------------- odnośniki

  /** Podglądy z jednej wiadomości. */
  const LINKS_MAX = 4;
  const WORD_URL = /https?:\/\/[^\s<>"]{1,2040}/gi;

  /** Co pokazać dla adresu: { kind: image | audio | video, url } – plik po rozszerzeniu albo strona z GIF-em
   *  (Giphy, Tenor, `.gifv`), której plik ma stały adres; inny adres – `null`. */
  function target(address) {
    let u;
    try {
      u = new URL(address);
    } catch {
      return null;
    }
    const host = u.hostname.replace(/^www\./, "");
    const path = u.pathname;
    if (host === "giphy.com") {
      const id = /^\/(?:gifs|stickers)\/(?:[^/]*-)?([A-Za-z0-9]{8,32})\/?$/.exec(path);
      return id && { kind: "image", url: `https://i.giphy.com/${id[1]}.gif`, page: true };
    }
    if (host === "tenor.com") {
      return /^\/(?:[a-z]{2}(?:-[A-Z]{2})?\/)?view\/[^/]+-\d+$/.test(path) ? { kind: "image", url: `https://tenor.com${path}.gif`, page: true } : null;
    }
    if (host === "i.imgur.com" && /^\/\w+\.gifv$/.test(path)) {
      return { kind: "video", url: `https://i.imgur.com${path.replace(/\.gifv$/, ".mp4")}`, page: true };
    }
    const kind = IMAGE_EXT.test(path) ? "image" : AUDIO_EXT.test(path) ? "audio" : VIDEO_EXT.test(path) ? "video" : "";
    return kind ? { kind, url: address } : null;
  }

  /** Adresy w tekście (bez znaków przestankowych na końcu, bez powtórzeń), które da się pokazać. */
  function links(text) {
    const out = new Map();
    for (const m of (text || "").matchAll(WORD_URL)) {
      const t = target(m[0].replace(/[.,!?;:)\]"'»”]+$/, ""));
      if (t && !out.has(t.url)) out.set(t.url, t);
      if (out.size >= LINKS_MAX) break;
    }
    return [...out.values()];
  }

  return { stored, linked, target, links };
})();
