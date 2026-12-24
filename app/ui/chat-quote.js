// Cytat wiadomości, na którą odpowiada wiersz rozmowy: treść (także spoza okna – z archiwum programu) i przejście
// do cytowanej wiadomości, w razie potrzeby z wczytaniem starszych wierszy.
"use strict";

/** Cytaty spoza rozmowy, o które okno już pytało (`rozmowa|wiersz`), i kolejka tych pytań. */
const quoteAsked = new Set();
let quoteQueue = Promise.resolve();

/** Najwięcej stron starszych wiadomości wczytanych po kliknięciu cytatu; wiadomość nieznana archiwum może być tylko
 *  na serwerze sieci i nie wiadomo, jak daleko – mniej stron. */
const QUOTE_PAGES = 40;
const QUOTE_PAGES_UNKNOWN = 10;

function quoteNode(c, line) {
  const q = line.reply;
  if (!q) return null;
  if (!q.known) askQuote(c, line);
  const text = Hejka.emojiText(withoutQuote(q.text)) || tr("wiadomość, której nie ma w archiwum");
  // Pokój – autor cytowanej wiadomości (pseudonim), rozmowa – nazwa rozmówcy; niesprawdzony cytat – bez autora.
  const who = !q.known ? "" : !q.incoming ? tr("Ja") : c.room ? (q.who || tr("uczestnik")) : c.name;
  const label = who ? `${who}: ${text}` : text;
  return h("div", { class: "msg-quote", title: label, onclick: () => goToQuoted(c, line.id) },
    ...withRoomLinks(c, label, [line, q.line ? c.lines.find((l) => l.id === q.line) : null]));
}

/** Pyta program o cytowaną wiadomość spoza rozmowy – raz na wiersz, po jednym pytaniu naraz. */
function askQuote(c, line) {
  const k = key(c);
  const mark = `${k}|${line.id}`;
  if (quoteAsked.has(mark)) return;
  quoteAsked.add(mark);
  quoteQueue = quoteQueue.then(async () => {
    const r = await invoke("chat_quote", { account: c.account, jid: c.jid, line: line.id, jump: false }).catch(() => null);
    if (r && r.quote.known) setQuote(k, line.id, r.quote);
  });
}

/** Nowa treść cytatu w danych i w pokazanym wierszu. */
function setQuote(k, id, quote) {
  const c = view.chats.find((x) => key(x) === k);
  const line = c && c.lines.find((l) => l.id === id);
  if (!line) return;
  line.reply = quote;
  if (k !== view.active) return;
  $(`#messages [data-line="${id}"] .msg-quote`)?.replaceWith(quoteNode(c, line));
}

/** Przewija do wiersza `id`; schowany w galerii albo parze – do dymka, w którym jest. `false` – nie ma go. */
function showQuoted(c, id) {
  const i = c.lines.findIndex((l) => l.id === id);
  let el = null;
  for (let j = i; j >= 0 && !el; j -= 1) el = $(`#messages [data-line="${c.lines[j].id}"]`);
  if (!el) return false;
  const box = $("#messages");
  const center = () => el.scrollIntoView({ block: "center" });
  stickToEnd = false;
  center();
  el.classList.remove("quoted");
  void el.offsetWidth; // ponowne kliknięcie – wyróżnienie od początku
  el.classList.add("quoted");
  // Obrazki dołożonych wierszy wczytują się po przewinięciu i odsuwałyby wiadomość – do pierwszego ruchu użytkownika.
  const stop = new AbortController();
  box.addEventListener("load", center, { capture: true, signal: stop.signal });
  for (const ev of ["wheel", "touchstart", "pointerdown"]) {
    box.addEventListener(ev, () => stop.abort(), { passive: true, signal: stop.signal });
  }
  document.addEventListener("keydown", () => stop.abort(), { signal: stop.signal });
  setTimeout(() => { stop.abort(); el.classList.remove("quoted"); }, 2000);
  return true;
}

/** Rozmowa, w której trwa przechodzenie do cytatu (jedno naraz). */
let quoteJump = null;

/** Wiersze dołożone w programie pokazane w oknie, bez przesunięcia czytanych. */
async function showLoaded(k) {
  view.chats = await invoke("chat_list");
  if (key(current() || {}) !== k) return;
  const box = $("#messages");
  const fromEnd = box.scrollHeight - box.scrollTop;
  refreshMessages();
  if (!stickToEnd) box.scrollTop = box.scrollHeight - fromEnd;
}

/** Kliknięcie cytatu w wierszu `id`: przejście do cytowanej wiadomości; starszą niż pokazane – po wczytaniu stron. */
const goToQuoted = (chat, id) => goTo(chat, () => invoke("chat_quote", { account: chat.account, jid: chat.jid, line: id, jump: true }), {
  found: (quote) => setQuote(key(chat), id, quote),
  busy: (on) => $(`#messages [data-line="${id}"] .msg-quote`)?.classList.toggle("loading", on),
  missing: tr("Nie udało się dojść do cytowanej wiadomości – jest zbyt dawna albo nie ma jej w archiwum."),
});

/** Przejście do wiadomości o identyfikatorze sieci `message`; `at` – jej czas, gdy sieć go podała. */
const goToMessage = (chat, message, at) => goTo(chat, () => invoke("chat_message_at", { account: chat.account, jid: chat.jid, message, time: at }), {
  missing: tr("Nie udało się dojść do tej wiadomości – jest zbyt dawna albo nie ma jej w archiwum."),
});

/** Szuka wiersza (`ask` – miejsce wiadomości z programu), wczytując starsze strony, i przewija do niego. */
async function goTo(chat, ask, { found = () => {}, busy = () => {}, missing }) {
  const k = key(chat);
  if (quoteJump) return;
  quoteJump = k;
  const here = () => key(current() || {}) === k;
  let target = 0;
  let added = 0;
  try {
    for (let page = 0; page <= QUOTE_PAGES && here(); page += 1) {
      const r = await ask();
      if (!r) return;
      target = r.quote.line;
      if (target) {
        found(r.quote);
        break;
      }
      if (!r.older && (r.quote.known || !hasOlder(chat) || page >= QUOTE_PAGES_UNKNOWN)) break;
      busy(true);
      while (older.get(k)?.state === "loading") await new Promise((done) => setTimeout(done, 100));
      const st = older.get(k)?.state;
      if (st === "end" || (page && st)) break;
      older.delete(k); // karta pełna dostała miejsce (`jump`), po błędzie – ponowna próba
      added += await loadOlder(chat, false, true);
    }
    const c = current();
    // Program może mieć wiersz, którego okno jeszcze nie ma (dołożony tu albo między odczytami).
    if (added || (target && here() && !c.lines.some((l) => l.id === target))) await showLoaded(k);
    if (!here()) return;
    showOlder();
    if (!target || !showQuoted(current(), target)) notice(missing);
  } catch (e) {
    notice(e);
  } finally {
    quoteJump = null;
    busy(false);
  }
}
