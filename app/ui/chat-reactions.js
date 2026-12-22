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
  /** Najczęściej używane reakcje (bez użyć – domyślne); `net(e)` – czy emoji sieci wtyczki jest dostępne. */
  function frequent(n, net = () => false) {
    const list = Object.entries(used()).sort((a, b) => b[1] - a[1]).map(([r]) => r)
      .filter((r) => { const e = HejkaEmoji.parse(r); return !e || net(e); });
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
        ? [["Wyniki", [...found(q.replace(/^:|:$/g, "")), ...GROUPS.flatMap(([, l]) => l).filter(([e, w]) => w.includes(q) || e === q)]]]
        : [["Często używane", frequent(18, (e) => !!net && HejkaEmoji.has(net.account, e.id)).map((r) => [r, ""])], ...GROUPS];
      const sets = q || !net ? [] : net.sets();
      Lit.render(Lit.html`<div class="reaction-picker" role="dialog" aria-label="Dodaj reakcję">
        <input type="search" placeholder="Znajdź reakcję albo wpisz :nazwa:" maxlength="64" .value=${query}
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
          ${q && !sections[0][1].length ? Lit.html`<p class="reaction-empty">Enter – wyślij „${query.trim()}” jako reakcję.</p>` : Lit.nothing}
        </div></div>`, host);
    };
    draw();
    host.querySelector("input").focus();
  }

  return { record, frequent, picker, close };
})();
