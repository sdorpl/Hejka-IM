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
  /** Najczęściej używane reakcje (bez użyć – domyślne). */
  function frequent(n) {
    const list = Object.entries(used()).sort((a, b) => b[1] - a[1]).map(([r]) => r);
    for (const d of DEFAULTS) if (!list.includes(d)) list.push(d);
    return list.slice(0, n);
  }

  let host = null;
  function close() {
    if (!host) return false;
    Lit.render(Lit.nothing, host);
    host.remove();
    host = null;
    return true;
  }
  HejkaView.onBack(close);

  /** Okno wyboru reakcji; `pick(r)` dostaje emoji albo wpisany tekst. `mine` – już dodane (zaznaczone). */
  function picker(pick, mine = []) {
    close();
    host = document.createElement("div");
    host.className = "reaction-picker-back";
    host.addEventListener("click", (ev) => { if (ev.target === host) close(); });
    document.body.append(host);
    let query = "";
    const choose = (r) => { close(); pick(r); };
    const cell = (r, title) => Lit.html`<button type="button" class=${mine.includes(r) ? "mine" : ""}
      title=${title || r} @click=${() => choose(r)}>${r}</button>`;
    const draw = () => {
      const q = query.trim().toLowerCase();
      const sections = q
        ? [[tr("Wyniki"), GROUPS.flatMap(([, l]) => l).filter(([e, w]) => w.includes(q) || e === q)]]
        : [[tr("Często używane"), frequent(18).map((r) => [r, ""])], ...GROUPS];
      Lit.render(Lit.html`<div class="reaction-picker" role="dialog" aria-label=${tr("Dodaj reakcję")}>
        <input type="search" placeholder=${tr("Znajdź reakcję albo wpisz :nazwa:")} maxlength="64" .value=${query}
          @input=${(e) => { query = e.target.value; draw(); }}
          @keydown=${(e) => {
            if (e.key === "Escape") close();
            else if (e.key === "Enter" && query.trim()) {
              const first = host.querySelector(".reaction-grid button");
              choose(first && !query.trim().startsWith(":") ? first.textContent : query.trim());
            }
          }}>
        <div class="reaction-sections">
          ${Lit.repeat(sections.filter(([, l]) => l.length), ([t]) => t, ([t, l]) => Lit.html`
            <h4>${t}</h4><div class="reaction-grid">${l.map(([e, w]) => cell(e, w))}</div>`)}
          ${q && !sections[0][1].length ? Lit.html`<p class="reaction-empty">${tr("Enter – wyślij „{text}” jako reakcję.", { text: query.trim() })}</p>` : Lit.nothing}
        </div></div>`, host);
    };
    draw();
    host.querySelector("input").focus();
  }

  return { record, frequent, picker, close };
})();
