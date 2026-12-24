// Rozmowy sieci z wtyczek (od 0.9.26): ankieta w wiadomości, kto pisze w konferencji, powód niewysłanej
// wiadomości i przejście do wiadomości wskazanej przez wtyczkę (przypięte, wyniki szukania); od 0.9.27 wzmianki
// konferencji w treści (zakres `room`).
"use strict";

// ------------------------------------------------------------------ ankieta

/** Karta ankiety w miejscu treści wiadomości. Kliknięcie odpowiedzi od razu głosuje, ponowne – wycofuje głos. */
function pollNode(c, line) {
  const p = line.poll;
  const total = p.answers.reduce((n, a) => n + a.votes, 0);
  const vote = (id) => {
    const mine = p.answers.filter((a) => a.mine).map((a) => a.id);
    const answers = mine.includes(id) ? mine.filter((x) => x !== id) : p.multi ? [...mine, id] : [id];
    invoke("chat_poll_vote", { account: c.account, jid: c.jid, line: line.id, answers }).catch(notice);
  };
  const off = p.closed || !line.has_id || (c.room && !c.room.joined);
  const info = [
    trn(total, "{n} głos", "{n} głosy", "{n} głosów"),
    p.closed ? tr("ankieta zakończona") : p.multi ? tr("można wybrać kilka odpowiedzi") : "",
    !p.closed && p.ends ? tr("do {date} {time}", { date: smartDate(p.ends), time: time(p.ends) }) : "",
  ].filter(Boolean).join(" · ");
  return node(html`<div class="msg-poll" role="group" aria-label=${tr("Ankieta")}>
    <div class="poll-question">${p.question}</div>
    ${p.answers.map((a) => html`<button type="button" class=${`poll-answer${a.mine ? " mine" : ""}`} ?disabled=${off}
      aria-pressed=${String(a.mine)} title=${a.mine ? tr("Wycofaj głos") : tr("Głosuj")} @click=${() => vote(a.id)}><span
      class="poll-text">${a.text}</span><span class="poll-votes">${a.votes}</span><progress max=${Math.max(total, 1)}
      value=${a.votes} aria-hidden="true"></progress></button>`)}
    <div class="poll-info">${info}</div></div>`);
}

/** Powód niewysłanej wiadomości pod jej treścią. */
const failedNode = (line) => (typeof line.failed !== "string" ? null
  : h("div", { class: "msg-failed", role: "status" }, line.failed ? tr("⚠ Nie wysłano: {reason}", { reason: line.failed })
    : tr("⚠ Nie wysłano")));

// ------------------------------------------------------------------ kto pisze w konferencji

/** Rozmowa (`konto|adres`) → pseudonim → zegar; sieci nie zawsze mówią, że ktoś przestał. */
const roomTypists = new Map();
const TYPING_MS = 10000;

function setTypist(k, nick, typing) {
  const list = roomTypists.get(k) || new Map();
  clearTimeout(list.get(nick));
  list.delete(nick);
  if (typing) list.set(nick, setTimeout(() => setTypist(k, nick, false), TYPING_MS));
  if (list.size) roomTypists.set(k, list);
  else roomTypists.delete(k);
  if (k === view.active) renderStatus();
}

/** Napis „kto pisze” konferencji albo pusty. */
function roomTypingText(c) {
  const list = roomTypists.get(key(c));
  if (!list || !(view.settings && view.settings.chat.show_typing)) return "";
  const names = [...list.keys()].map((n) => roomName(c, n) || n);
  if (names.length === 1) return tr("{name} pisze…", { name: names[0] });
  if (names.length === 2) return tr("{first} i {second} piszą…", { first: names[0], second: names[1] });
  return tr("Kilka osób pisze…");
}

Hejka.listen("room-typing", ({ account, room, nick, typing }) => setTypist(`${account}|${room}`, nick, typing));

// ------------------------------------------------------------------ przejście do wskazanej wiadomości

/** Prośba wtyczki czeka w programie, aż okno ją odbierze (okno mogło się dopiero otwierać). */
async function takeGoto() {
  const g = await invoke("chat_goto_take").catch(() => null);
  if (!g) return;
  await load();
  const k = `${g.account}|${g.jid}`;
  if (!view.chats.some((x) => key(x) === k)) return;
  activate(k);
  await goToMessage(current(), g.message, g.time);
}
Hejka.listen("chat-goto", takeGoto);

// ------------------------------------------------------------------ wzmianka konferencji w treści

/** Wiadomość, do której przejdziemy, gdy sieć wpuści do konferencji ze wzmianki. */
let roomLinkWait = null;
const ROOM_LINK_MS = 30000;

/** Odnośnik do konferencji tej samej sieci: zakres `s` z `room` i opcjonalną wiadomością. */
const roomLink = (c, s, nodes) => h("a", { href: "#", class: "link room-link",
  title: s.message ? tr("Przejdź do wiadomości w tej konferencji") : tr("Przejdź do tej konferencji"),
  onclick: (ev) => {
    ev.preventDefault();
    ev.stopPropagation(); // w cytacie kliknięcie obok przechodzi do cytowanej wiadomości
    openRoomLink(c, s);
  } }, ...nodes);

/** Otwarta konferencja – jej karta, inaczej wejście (kartę pokaże `chat-focus`). */
async function openRoomLink(c, s) {
  const domain = netDomain(c);
  if (!domain) return;
  const jid = `${s.room}@rooms.${domain}`;
  const open = view.chats.find((x) => x.account === c.account && x.jid === jid);
  roomLinkWait = null;
  if (open) {
    activate(key(open));
    if (s.message) await goToMessage(open, s.message, s.time);
    return;
  }
  if (s.message) roomLinkWait = { k: `${c.account}|${jid}`, message: s.message, time: s.time, until: Date.now() + ROOM_LINK_MS };
  invoke("room_join", { account: c.account, room: jid, nick: "Hejka", password: null, history: false }).catch((e) => {
    roomLinkWait = null;
    notice(e);
  });
}

/** Konferencja ze wzmianki właśnie się otworzyła – przejście do wskazanej wiadomości. */
function roomLinkOpened(k) {
  const w = roomLinkWait;
  if (!w || w.k !== k) return;
  roomLinkWait = null;
  const c = current();
  if (c && key(c) === k && Date.now() < w.until) goToMessage(c, w.message, w.time);
}

/** Tekst cytatu, w którym nazwy konferencji ze stylów `lines` (odpowiedź, cytowana wiadomość) są odnośnikami. */
function withRoomLinks(c, text, lines) {
  const rooms = new Map();
  for (const l of lines) {
    if (!l || !l.styles) continue;
    const chars = Array.from(l.body || "");
    for (const s of l.styles) {
      const label = s.room ? chars.slice(s.start, s.end).join("").trim() : "";
      if (label && !rooms.has(label)) rooms.set(label, s);
    }
  }
  if (!rooms.size) return [text];
  // Najdłuższe najpierw: „#film-2” nie jest odnośnikiem do „#film”.
  const names = [...rooms.keys()].sort((a, b) => b.length - a.length).map((n) => n.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  return text.split(new RegExp(`(${names.join("|")})`)).filter(Boolean)
    .map((part) => (rooms.has(part) ? roomLink(c, rooms.get(part), [part]) : part));
}
