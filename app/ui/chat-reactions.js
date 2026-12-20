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
    ["Buźki", [
      ["😀", "uśmiech radość"], ["😃", "uśmiech"], ["😄", "śmiech"], ["😁", "szeroki uśmiech"], ["😆", "śmiech xd"],
      ["😅", "pot ulga"], ["🤣", "turlam się śmiech"], ["😂", "łzy śmiech"], ["🙂", "uśmiech lekki"], ["🙃", "do góry nogami"],
      ["😉", "oczko"], ["😊", "zadowolony rumieniec"], ["😇", "aniołek"], ["🥰", "zakochany serduszka"], ["😍", "serca oczy"],
      ["🤩", "gwiazdy zachwyt"], ["😘", "buziak całus"], ["😋", "pyszne"], ["😛", "język"], ["😜", "język oczko"],
      ["🤪", "szalony"], ["🤔", "myśli hmm"], ["🤨", "brew podejrzliwy"], ["😐", "obojętny"], ["😑", "bez wyrazu"],
      ["😶", "bez słów"], ["🙄", "przewraca oczami"], ["😏", "uśmieszek"], ["😬", "grymas"], ["🤥", "kłamca"],
      ["😌", "ulga"], ["😔", "zamyślony smutny"], ["😪", "senny"], ["😴", "śpi"], ["😷", "maseczka chory"],
      ["🤢", "mdłości"], ["🤮", "wymioty"], ["🥵", "gorąco"], ["🥶", "zimno"], ["🤯", "wybuch głowy szok"],
      ["🥳", "impreza"], ["😎", "okulary fajny"], ["🤓", "kujon"], ["😕", "zmieszany"], ["😟", "zmartwiony"],
      ["😮", "wow zdziwiony"], ["😲", "zdumiony"], ["🥺", "proszę błagam"], ["😢", "płacz łza smutny"], ["😭", "płacz"],
      ["😱", "krzyk strach"], ["😤", "złość para"], ["😡", "zły wściekły"], ["🤬", "przekleństwa"], ["💀", "czaszka umarłem"],
      ["💩", "kupa"], ["🤡", "klaun"], ["👻", "duch"], ["👽", "kosmita"], ["🤖", "robot"],
    ]],
    ["Gesty", [
      ["👍", "kciuk w górę tak ok"], ["👎", "kciuk w dół nie"], ["👌", "ok"], ["✌️", "pokój"], ["🤞", "kciuki"],
      ["🤟", "kocham"], ["🤘", "rock"], ["👏", "brawo oklaski"], ["🙌", "hurra"], ["👐", "otwarte dłonie"],
      ["🤝", "uścisk zgoda"], ["🙏", "proszę dziękuję"], ["💪", "siła"], ["👋", "cześć machanie"], ["👆", "w górę"],
      ["👇", "w dół"], ["👉", "w prawo"], ["👈", "w lewo"], ["🫡", "salut"], ["🤷", "nie wiem"], ["🤦", "facepalm"],
      ["👀", "oczy patrzę"], ["👂", "ucho"], ["🧠", "mózg"],
    ]],
    ["Serca i symbole", [
      ["❤️", "serce kocham"], ["🧡", "pomarańczowe serce"], ["💛", "żółte serce"], ["💚", "zielone serce"],
      ["💙", "niebieskie serce"], ["💜", "fioletowe serce"], ["🖤", "czarne serce"], ["🤍", "białe serce"],
      ["💔", "złamane serce"], ["💕", "serca"], ["💯", "sto"], ["🔥", "ogień"], ["✨", "iskry"], ["⭐", "gwiazda"],
      ["⚡", "błyskawica"], ["💥", "wybuch"], ["💤", "sen"], ["✅", "tak zrobione"], ["❌", "nie krzyżyk"],
      ["❓", "pytanie"], ["❗", "wykrzyknik"], ["⚠️", "uwaga"], ["🆗", "ok"], ["🆒", "cool"],
    ]],
    ["Inne", [
      ["🎉", "impreza konfetti"], ["🎂", "tort urodziny"], ["🎁", "prezent"], ["🎄", "choinka święta"], ["🏆", "puchar"],
      ["⚽", "piłka"], ["🎮", "gra"], ["🎵", "muzyka"], ["📌", "pinezka"], ["📎", "spinacz"], ["💡", "pomysł"],
      ["💰", "pieniądze"], ["🍕", "pizza"], ["🍺", "piwo"], ["☕", "kawa"], ["🍿", "popcorn"], ["🐶", "pies"],
      ["🐱", "kot"], ["🦄", "jednorożec"], ["🌈", "tęcza"], ["☀️", "słońce"], ["🌧️", "deszcz"], ["❄️", "śnieg"],
      ["🚀", "rakieta"], ["🕯️", "świeczka"],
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
        ? [["Wyniki", GROUPS.flatMap(([, l]) => l).filter(([e, w]) => w.includes(q) || e === q)]]
        : [["Często używane", frequent(18).map((r) => [r, ""])], ...GROUPS];
      Lit.render(Lit.html`<div class="reaction-picker" role="dialog" aria-label="Dodaj reakcję">
        <input type="search" placeholder="Znajdź reakcję albo wpisz :nazwa:" maxlength="64" .value=${query}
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
          ${q && !sections[0][1].length ? Lit.html`<p class="reaction-empty">Enter – wyślij „${query.trim()}” jako reakcję.</p>` : Lit.nothing}
        </div></div>`, host);
    };
    draw();
    host.querySelector("input").focus();
  }

  return { record, frequent, picker, close };
})();
