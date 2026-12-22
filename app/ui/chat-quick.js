// Szybkie akcje wiadomości na komputerze: pasek przy wiadomości pod kursorem – najczęstsze reakcje, „☺+”,
// „Popraw” i „Wycofaj” (te same reguły co menu wiadomości, `chat.js`). Jeden pasek poza `#messages`, więc
// przerysowanie rozmowy i szablony skórek go nie ruszają. Telefon ma arkusz wiadomości – tam paska nie ma.
"use strict";

{
  const box = $("#messages");
  const host = node(html`<div id="msg-quick" role="toolbar" aria-label=${tr("Szybkie akcje wiadomości")} hidden></div>`);
  $("#middle").append(host);
  let id = null; // `data-line` wiadomości z paskiem
  let emoji = []; // stałe, dopóki pasek stoi przy tej samej wiadomości – przyciski nie uciekają spod kursora

  const hide = () => {
    id = null;
    host.hidden = true;
  };

  /** Pasek w prawym górnym rogu wiadomości, zawsze w obrębie widocznej części rozmowy. */
  function place(row) {
    const r = row.getBoundingClientRect();
    const b = box.getBoundingClientRect();
    if (r.bottom <= b.top || r.top >= b.bottom) return hide();
    const top = Math.min(Math.max(r.top - 19, b.top + 2), b.bottom - host.offsetHeight - 2);
    host.style.top = `${top}px`;
    host.style.left = `${Math.max(b.left, Math.min(r.right, b.left + box.clientWidth) - host.offsetWidth - 4)}px`;
  }

  function draw() {
    const row = id !== null && box.querySelector(`[data-line="${CSS.escape(id)}"]`);
    const found = row && lineOf(row);
    if (!found) return hide();
    const { c, l } = found;
    const reacts = reactable(c, l);
    const edit = canCorrect(c, l);
    const del = canRetract(c, l);
    if (!reacts && !edit && !del) return hide();
    const mine = l.my_reactions || [];
    Lit.render(Lit.html`
      ${reacts ? Lit.html`${Lit.repeat(emoji, (r) => r, (r) => Lit.html`<button type="button"
          class=${mine.includes(r) ? "mine" : ""} aria-pressed=${mine.includes(r) ? "true" : "false"}
          title=${mine.includes(r) ? tr("Wycofaj reakcję") : tr("Dodaj reakcję")} @click=${() => react(c, l, r)}>${reactionLabel(c, r)}</button>`)}
        <button type="button" title=${tr("Inna reakcja")} @click=${() => { hide(); pickReaction(c, l); }}>☺+</button>` : Lit.nothing}
      ${edit ? Lit.html`<button type="button" data-icon="edit" title=${tr("Popraw")} aria-label=${tr("Popraw")}
        @click=${() => { hide(); startCompose(c, l, "edit"); }}></button>` : Lit.nothing}
      ${del ? Lit.html`<button type="button" class="danger" data-icon="delete" aria-label=${tr("Wycofaj")}
        title=${tr("Wycofaj (z klawiszem Shift – bez pytania)")}
        @click=${(ev) => { hide(); retractLine(c, l, ev.shiftKey); }}></button>` : Lit.nothing}`, host);
    host.hidden = false;
    place(row);
  }

  document.addEventListener("mouseover", (ev) => {
    if (!(ev.target instanceof Element) || host.contains(ev.target)) return;
    // Wciśnięty przycisk myszy – trwa zaznaczanie tekstu.
    const row = !document.documentElement.classList.contains("mobile") && !ev.buttons && ev.target.closest("#messages [data-line]");
    if (!row) return hide();
    if (row.dataset.line === id) return;
    id = row.dataset.line;
    emoji = (() => {
      const found = lineOf(row);
      return found ? frequentReactions(found.c, 3) : [];
    })();
    draw();
  });
  document.documentElement.addEventListener("mouseleave", hide);
  box.addEventListener("mousedown", hide);
  box.addEventListener("contextmenu", hide);
  // Przewinięcie i przerysowanie rozmowy (reakcja, poprawka, nowa wiadomość): pasek idzie za wiadomością.
  const follow = () => { if (id !== null) draw(); };
  box.addEventListener("scroll", follow, { passive: true });
  window.addEventListener("resize", follow);
  new MutationObserver(follow).observe(box, { childList: true });
}
