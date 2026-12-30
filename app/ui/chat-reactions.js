// Szybkie reakcje (wzór: klient Discorda, zachowanie – kod własny): rząd najczęściej używanych emoji w menu
// wiadomości, przycisk „+” przy reakcjach pod wiadomością i okno wyboru z wyszukiwaniem („Często używane”,
// grupy emoji, dowolny tekst – np. `:nazwa:` własnego emoji serwera sieci wtyczki). Dla wszystkich rozmów
// z włączonymi reakcjami. Okno wyboru – szablon Lit (bez Shadow DOM).
"use strict";

const HejkaReactions = (() => {
  const KEY = "hejka.reactions.used";
  const DEFAULTS = ["👍", "❤️", "😂", "😮", "😢", "🙏"];
  // Grupy emoji z polskimi słowami do wyszukiwania.
  const GROUPS = [
    [tr("Buźki"), [
      ["😀", tr("uśmiech radość")], ["😃", tr("uśmiech")], ["😄", tr("śmiech")], ["😁", tr("szeroki uśmiech")], ["😆", tr("śmiech xd")],
      ["😅", tr("pot ulga")], ["🤣", tr("turlam się śmiech")], ["😂", tr("łzy śmiech")], ["🙂", tr("uśmiech lekki")], ["🙃", tr("do góry nogami")],
      ["😉", tr("oczko")], ["😊", tr("zadowolony rumieniec")], ["😇", tr("aniołek")], ["🥰", tr("zakochany serduszka")], ["😍", tr("serca oczy")],
      ["🤩", tr("gwiazdy zachwyt")], ["😘", tr("buziak całus")], ["😋", tr("pyszne")], ["😛", tr("język")], ["😜", tr("język oczko")],
      ["🤪", tr("szalony")], ["🤔", tr("myśli hmm")], ["🤨", tr("brew podejrzliwy")], ["😐", tr("obojętny")], ["😑", tr("bez wyrazu")],
      ["😶", tr("bez słów")], ["🙄", tr("przewraca oczami")], ["😏", tr("uśmieszek")], ["😬", tr("grymas")], ["🤥", tr("kłamca")],
      ["😌", tr("ulga")], ["😔", tr("zamyślony smutny")], ["😪", tr("senny")], ["😴", tr("śpi")], ["😷", tr("maseczka chory")],
      ["🤢", tr("mdłości")], ["🤮", tr("wymioty")], ["🥵", tr("gorąco")], ["🥶", tr("zimno")], ["🤯", tr("wybuch głowy szok")],
      ["🥳", tr("impreza")], ["😎", tr("okulary fajny")], ["🤓", tr("kujon")], ["😕", tr("zmieszany")], ["😟", tr("zmartwiony")],
      ["😮", tr("wow zdziwiony")], ["😲", tr("zdumiony")], ["🥺", tr("proszę błagam")], ["😢", tr("płacz łza smutny")], ["😭", tr("płacz")],
      ["😱", tr("krzyk strach")], ["😤", tr("złość para")], ["😡", tr("zły wściekły")], ["🤬", tr("przekleństwa")], ["💀", tr("czaszka umarłem")],
      ["💩", tr("kupa")], ["🤡", tr("klaun")], ["👻", tr("duch")], ["👽", tr("kosmita")], ["🤖", tr("robot")],
    ]],
    [tr("Gesty"), [
      ["👍", tr("kciuk w górę tak ok")], ["👎", tr("kciuk w dół nie")], ["👌", tr("ok")], ["✌️", tr("pokój")], ["🤞", tr("kciuki")],
      ["🤟", tr("kocham")], ["🤘", tr("rock")], ["👏", tr("brawo oklaski")], ["🙌", tr("hurra")], ["👐", tr("otwarte dłonie")],
      ["🤝", tr("uścisk zgoda")], ["🙏", tr("proszę dziękuję")], ["💪", tr("siła")], ["👋", tr("cześć machanie")], ["👆", tr("w górę")],
      ["👇", tr("w dół")], ["👉", tr("w prawo")], ["👈", tr("w lewo")], ["🫡", tr("salut")], ["🤷", tr("nie wiem")], ["🤦", tr("facepalm")],
      ["👀", tr("oczy patrzę")], ["👂", tr("ucho")], ["🧠", tr("mózg")],
    ]],
    [tr("Serca i symbole"), [
      ["❤️", tr("serce kocham")], ["🧡", tr("pomarańczowe serce")], ["💛", tr("żółte serce")], ["💚", tr("zielone serce")],
      ["💙", tr("niebieskie serce")], ["💜", tr("fioletowe serce")], ["🖤", tr("czarne serce")], ["🤍", tr("białe serce")],
      ["💔", tr("złamane serce")], ["💕", tr("serca")], ["💯", tr("sto")], ["🔥", tr("ogień")], ["✨", tr("iskry")], ["⭐", tr("gwiazda")],
      ["⚡", tr("błyskawica")], ["💥", tr("wybuch")], ["💤", tr("sen")], ["✅", tr("tak zrobione")], ["❌", tr("nie krzyżyk")],
      ["❓", tr("pytanie")], ["❗", tr("wykrzyknik")], ["⚠️", tr("uwaga")], ["🆗", tr("ok")], ["🆒", tr("cool")],
    ]],
    [tr("Inne"), [
      ["🎉", tr("impreza konfetti")], ["🎂", tr("tort urodziny")], ["🎁", tr("prezent")], ["🎄", tr("choinka święta")], ["🏆", tr("puchar")],
      ["⚽", tr("piłka")], ["🎮", tr("gra")], ["🎵", tr("muzyka")], ["📌", tr("pinezka")], ["📎", tr("spinacz")], ["💡", tr("pomysł")],
      ["💰", tr("pieniądze")], ["🍕", tr("pizza")], ["🍺", tr("piwo")], ["☕", tr("kawa")], ["🍿", tr("popcorn")], ["🐶", tr("pies")],
      ["🐱", tr("kot")], ["🦄", tr("jednorożec")], ["🌈", tr("tęcza")], ["☀️", tr("słońce")], ["🌧️", tr("deszcz")], ["❄️", tr("śnieg")],
      ["🚀", tr("rakieta")], ["🕯️", tr("świeczka")],
    ]],
  ];

  const used = () => {
    try { return JSON.parse(localStorage.getItem(KEY) || "{}") || {}; } catch { return {}; }
  };
  /** Zapamiętuje użycie reakcji (do „Często używane”). */
  function record(r) {
    const u = used();
    u[r] = (u[r] || 0) + 1;
    // Najwyżej 60 pozycji – najrzadsze wypadają.
    const top = Object.entries(u).sort((a, b) => b[1] - a[1]).slice(0, 60);
    try { localStorage.setItem(KEY, JSON.stringify(Object.fromEntries(top))); } catch {}
  }
  /** Najczęściej używane reakcje (bez użyć – domyślne); `net(e)` – czy emoji sieci wtyczki jest dostępne. */
  function frequent(n, net = () => false) {
    const list = Object.entries(used()).sort((a, b) => b[1] - a[1]).map(([r]) => r)
      .filter((r) => { const e = HejkaEmoji.parse(r); return !e || net(e); });
    for (const d of DEFAULTS) if (!list.includes(d)) list.push(d);
    return list.slice(0, n);
  }

  let host = null;
  let redraw = null;
  // Zestawy emoji sieci przyszły po otwarciu okna.
  document.addEventListener("hejka-emoji", () => { if (redraw) redraw(); });
  function close() {
    if (!host) return false;
    redraw = null;
    Lit.render(Lit.nothing, host);
    host.remove();
    host = null;
    return true;
  }
  HejkaView.onBack(close, () => !!host);

  /** Okno wyboru reakcji; `pick(r)` dostaje emoji albo wpisany tekst. `mine` – już dodane (zaznaczone); `net` – konto
   *  i zestawy emoji sieci wtyczki (`{ account, sets() }`): pierwszy rozwinięty, reszta po kliknięciu nagłówka. */
  function picker(pick, mine = [], net = null) {
    close();
    host = document.createElement("div");
    host.className = "reaction-picker-back";
    host.addEventListener("click", (ev) => { if (ev.target === host) close(); });
    document.body.append(host);
    let query = "";
    const choose = (r) => { close(); pick(r); };
    const folds = new Map(); // zestaw → rozwinięty (kliknięty nagłówek)
    const face = (r) => {
      const e = net && HejkaEmoji.parse(r);
      return e ? HejkaEmoji.node(net.account, e, true) : r;
    };
    const cell = (r, title) => Lit.html`<button type="button" class=${mine.includes(r) ? "mine" : ""}
      data-r=${r} title=${title || (net && HejkaEmoji.parse(r) ? `:${HejkaEmoji.parse(r).name}:` : r)}
      @click=${() => choose(r)}>${face(r)}</button>`;
    /** Emoji sieci z nazwą zawierającą `q` (najpierw zaczynające się od niej), do 100. */
    const found = (q) => (net && q ? net.sets().flatMap((s) => s.items)
      .filter((e) => e.name.toLowerCase().includes(q))
      .sort((a, b) => b.name.toLowerCase().startsWith(q) - a.name.toLowerCase().startsWith(q))
      .slice(0, 100).map((e) => [HejkaEmoji.mark(e), ""]) : []);
    const setView = (s, i) => {
      const open = folds.has(s.set) ? folds.get(s.set) : i === 0;
      return Lit.html`<h4><button type="button" class="reaction-set" aria-expanded=${String(open)}
          @click=${() => { folds.set(s.set, !open); draw(); }}>${open ? "▾" : "▸"} ${s.name || tr("Emoji sieci")} (${s.items.length})</button></h4>
        ${open ? Lit.html`<div class="reaction-grid">${Lit.repeat(s.items, (e) => e.id, (e) => cell(HejkaEmoji.mark(e), ""))}</div>` : Lit.nothing}`;
    };
    const draw = () => {
      const q = query.trim().toLowerCase();
      const sections = q
        ? [[tr("Wyniki"), [...found(q.replace(/^:|:$/g, "")), ...GROUPS.flatMap(([, l]) => l).filter(([e, w]) => w.includes(q) || e === q)]]]
        : [[tr("Często używane"), frequent(18, (e) => !!net && HejkaEmoji.has(net.account, e.id)).map((r) => [r, ""])], ...GROUPS];
      const sets = q || !net ? [] : net.sets();
      Lit.render(Lit.html`<div class="reaction-picker" role="dialog" aria-label=${tr("Dodaj reakcję")}>
        <input type="search" placeholder=${tr("Znajdź reakcję albo wpisz :nazwa:")} maxlength="64" .value=${query}
          @input=${(e) => { query = e.target.value; draw(); }}
          @keydown=${(e) => {
            if (e.key === "Escape") close();
            else if (e.key === "Enter" && query.trim()) {
              const first = host.querySelector(".reaction-grid button");
              // Pełna `:nazwa:` spoza zestawów idzie do wtyczki jak wpisana.
              const exact = !query.trim().startsWith(":") || (first && HejkaEmoji.parse(first.dataset.r));
              choose(first && exact ? first.dataset.r : query.trim());
            }
          }}>
        <div class="reaction-sections">
          ${Lit.repeat(sections.filter(([, l]) => l.length), ([t]) => t, ([t, l], i) => Lit.html`
            <h4>${t}</h4><div class="reaction-grid">${l.map(([e, w]) => cell(e, w))}</div>
            ${i === 0 ? Lit.repeat(sets, (s) => s.set, setView) : Lit.nothing}`)}
          ${q && !sections[0][1].length ? Lit.html`<p class="reaction-empty">${tr("Enter – wyślij „{text}” jako reakcję.", { text: query.trim() })}</p>` : Lit.nothing}
        </div></div>`, host);
    };
    draw();
    redraw = draw;
    // Dotyk: klawiatura zasłaniałaby połowę emoji – dopiero po dotknięciu pola (jak w Discordzie).
    if (!matchMedia("(pointer: coarse)").matches) host.querySelector("input").focus();
  }

  return { record, frequent, picker, close };
})();
