// Szybkie akcje wiadomości, tylko komputer: pasek przy treści wiadomości pod kursorem (albo wybranej klawiaturą, Alt+R) –
// pięć najczęstszych reakcji, „☺+”, „Popraw” i „Wycofaj” (te same reguły co menu wiadomości, `chat.js`). Na
// telefonie wystarcza „☺+” w dymku i arkusz wiadomości. Jeden element poza wierszami, więc przerysowanie rozmowy
// i szablony skórek go nie ruszają.
"use strict";

{
  const box = $("#messages");
  const host = node(html`<div id="msg-quick" role="toolbar" aria-label=${tr("Szybkie akcje wiadomości")} hidden></div>`);
  $("#middle").append(host);
  let id = null; // `data-line` wiadomości z paskiem
  let emoji = []; // stałe, dopóki pasek stoi przy tej samej wiadomości – przyciski nie uciekają spod kursora
  let keys = false; // pasek otwarty klawiaturą – ruch myszy nad rozmową go nie przenosi
  const phone = () => document.documentElement.classList.contains("mobile");
  const rowOf = (x) => box.querySelector(`[data-line="${CSS.escape(String(x))}"]`);

  const hide = () => {
    const back = host.contains(document.activeElement);
    id = null;
    keys = false;
    host.hidden = true;
    if (back && !phone()) $("#input")?.focus();
  };

  /** Dopisek „(poprawiona)” jest z arkusza (`::after`) – nie ma go w pomiarze treści. */
  const EDITED_WIDTH = 84;
  /**
   * Prostokąt widocznej treści: dymek skórki (wiersz węższy od rozmowy) albo sama treść w wierszu na całą szerokość.
   * Bez nagłówka – w wielu skórkach godzina stoi w nim przy prawej krawędzi okna.
   */
  function content(row) {
    const r = row.getBoundingClientRect();
    const body = row.querySelector(".msg-body");
    if (!body || r.width < box.clientWidth * 0.85) return { left: r.left, right: r.right, top: r.top };
    const range = document.createRange();
    let left = Infinity;
    let right = -Infinity;
    const walk = document.createTreeWalker(body, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
    for (let n = walk.nextNode(), i = 0; n && i < 400; n = walk.nextNode(), i += 1) {
      let b;
      if (n.nodeType === Node.TEXT_NODE) {
        range.selectNodeContents(n);
        b = range.getBoundingClientRect();
      } else if (n.matches("img, video, audio, button, canvas")) b = n.getBoundingClientRect();
      if (!b || !b.width) continue;
      left = Math.min(left, b.left);
      right = Math.max(right, b.right);
    }
    if (right <= left) return { left: r.left, right: r.right, top: r.top };
    const edited = row.matches(".edited:not(.retracted)") && !row.querySelector(".msg-reactions:not(.add-only)");
    return { left, right: right + 8 + (edited ? EDITED_WIDTH : 0), top: body.getBoundingClientRect().top - 3 };
  }

  /** Pasek obok treści (z prawej, a przy prawej krawędzi – z lewej); bez miejsca – nad jej prawym rogiem. */
  function place(row) {
    const r = row.getBoundingClientRect();
    const b = box.getBoundingClientRect();
    if (r.bottom <= b.top || r.top >= b.bottom) return hide();
    const c = content(row);
    const w = host.offsetWidth;
    const end = b.left + box.clientWidth - 4;
    // 1 px zachodzenia: kursor przechodzi z dymka na pasek bez przerwy, w której pasek by zniknął.
    let left = c.right - 1;
    let top = c.top;
    if (left + w > end) {
      if (r.right < end + 4 && c.left - w + 1 >= b.left + 4 && c.left - b.left > end - c.right) left = c.left - w + 1;
      else {
        left = Math.max(b.left, Math.min(c.right, end) - w);
        top = r.top - 19;
      }
    }
    host.style.top = `${Math.min(Math.max(top, b.top + 2), b.bottom - host.offsetHeight - 2)}px`;
    host.style.left = `${left}px`;
  }

  /** Przyciski reakcji wiadomości `l`. */
  const reactions = (c, l, list) => Lit.repeat(list, (r) => r, (r) => {
    const on = (l.my_reactions || []).includes(r);
    return Lit.html`<button type="button" class=${on ? "mine" : ""} aria-pressed=${String(on)}
      title=${on ? tr("Wycofaj reakcję") : tr("Dodaj reakcję")} @click=${() => react(c, l, r)}>${reactionLabel(c, r)}</button>`;
  });

  function draw() {
    const row = id !== null && rowOf(id);
    const found = row && lineOf(row);
    if (!found) return hide();
    const { c } = found;
    const l = messageOf(c, found.l);
    const reacts = reactable(c, l);
    const edit = canCorrect(c, l);
    const del = canRetract(c, l);
    if (!reacts && !edit && !del) return hide();
    Lit.render(Lit.html`
      ${reacts ? Lit.html`${reactions(c, l, emoji)}
        <button type="button" title=${tr("Inna reakcja")} @click=${() => { hide(); pickReaction(c, l); }}>☺+</button>` : Lit.nothing}
      ${edit ? Lit.html`<button type="button" data-icon="edit" title=${tr("Popraw")} aria-label=${tr("Popraw")}
        @click=${() => { hide(); startCompose(c, l, "edit"); }}></button>` : Lit.nothing}
      ${del ? Lit.html`<button type="button" class="danger" data-icon="delete" aria-label=${tr("Wycofaj")}
        title=${tr("Wycofaj (z klawiszem Shift – bez pytania)")}
        @click=${(ev) => { hide(); retractLine(c, l, ev.shiftKey); }}></button>` : Lit.nothing}`, host);
    host.hidden = false;
    place(row);
  }

  /** Pasek przy wiadomości wiersza `row`. */
  function show(row) {
    id = row.dataset.line;
    const found = lineOf(row);
    emoji = found ? frequentReactions(found.c, 5) : [];
    draw();
  }

  // ---------------------------------------------------------------- komputer: mysz i klawiatura

  document.addEventListener("mouseover", (ev) => {
    if (phone() || keys || !(ev.target instanceof Element) || host.contains(ev.target)) return;
    // Wciśnięty przycisk myszy – trwa zaznaczanie tekstu.
    const row = !ev.buttons && ev.target.closest("#messages [data-line]");
    if (!row) return hide();
    if (row.dataset.line !== id) show(row);
  });
  document.documentElement.addEventListener("mouseleave", () => { if (!phone() && !keys) hide(); });
  for (const type of ["mousedown", "contextmenu"]) box.addEventListener(type, () => { if (!phone()) hide(); });

  /** Wiadomości, przy których pasek ma co pokazać. */
  const usable = () => [...box.querySelectorAll("[data-line]")].filter((row) => {
    const f = lineOf(row);
    const l = f && messageOf(f.c, f.l);
    return l && (reactable(f.c, l) || canCorrect(f.c, l) || canRetract(f.c, l));
  });
  function showByKey(row) {
    row.scrollIntoView({ block: "nearest" });
    show(row);
    keys = !host.hidden;
    host.querySelector("button")?.focus();
  }
  document.addEventListener("keydown", (ev) => {
    if (phone() || !ev.altKey || ev.ctrlKey || ev.metaKey || ev.shiftKey || ev.code !== "KeyR") return;
    // AltGr+R pisze znak w niektórych układach.
    if (ev.getModifierState("AltGraph") || document.querySelector("dialog[open], .popup, .reaction-picker-back")) return;
    const all = usable();
    if (!all.length) return;
    ev.preventDefault();
    // Najpierw ostatnia odebrana – na nią zwykle się reaguje.
    showByKey([...all].reverse().find((row) => lineOf(row).l.incoming) || all[all.length - 1]);
  });
  host.addEventListener("keydown", (ev) => {
    if (phone()) return;
    const buttons = [...host.querySelectorAll("button")];
    const at = buttons.indexOf(document.activeElement);
    if (ev.key === "Escape") hide();
    else if (ev.key === "ArrowRight" || ev.key === "ArrowLeft") {
      buttons[(at + (ev.key === "ArrowRight" ? 1 : -1) + buttons.length) % buttons.length].focus();
    } else if (ev.key === "ArrowUp" || ev.key === "ArrowDown") {
      let all = usable();
      // Nad pierwszą narysowaną wiadomością mogą być starsze wiersze karty.
      if (ev.key === "ArrowUp" && all[0]?.dataset.line === id && drawRows(current(), firstRow(current()) - ROWS)) all = usable();
      const row = all[all.findIndex((x) => x.dataset.line === id) + (ev.key === "ArrowUp" ? -1 : 1)];
      if (row) showByKey(row);
    } else return;
    ev.preventDefault();
    ev.stopPropagation();
  });
  // Kliknięcie poza paskiem z klawiatury zamyka go jak menu.
  document.addEventListener("pointerdown", (ev) => { if (keys && !host.contains(ev.target)) hide(); });

  // Przewinięcie i przerysowanie rozmowy (reakcja, poprawka, nowa wiadomość): pasek idzie za wiadomością.
  const follow = () => {
    if (!phone() && id !== null) draw();
  };
  box.addEventListener("scroll", follow, { passive: true });
  // Kółko nad paskiem przewija wiadomości pod nim (pasek leży poza `#messages`), także prosi o starsze.
  host.addEventListener("wheel", (ev) => {
    box.scrollTop += ev.deltaY;
    box.dispatchEvent(new WheelEvent("wheel", { deltaY: ev.deltaY }));
  }, { passive: true });
  window.addEventListener("resize", follow);
  new MutationObserver(follow).observe(box, { childList: true });
}
