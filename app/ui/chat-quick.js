// Szybkie akcje wiadomości. Komputer: pasek przy treści wiadomości pod kursorem (albo wybranej klawiaturą, Alt+R) –
// pięć najczęstszych reakcji, „☺+”, „Popraw” i „Wycofaj” (te same reguły co menu wiadomości, `chat.js`). Nowy
// interfejs telefonu: mały widżet pod ostatnią odebraną wiadomością (najczęstsza reakcja i „☺”, które rozwija
// resztę); starsze wiadomości mają arkusz. Jeden element poza wierszami, więc przerysowanie rozmowy i szablony
// skórek go nie ruszają.
"use strict";

{
  const box = $("#messages");
  const host = node(html`<div id="msg-quick" role="toolbar" aria-label=${tr("Szybkie akcje wiadomości")} hidden></div>`);
  $("#middle").append(host);
  let id = null; // `data-line` wiadomości z paskiem
  let emoji = []; // stałe, dopóki pasek stoi przy tej samej wiadomości – przyciski nie uciekają spod kursora
  let keys = false; // pasek otwarty klawiaturą – ruch myszy nad rozmową go nie przenosi
  let wide = false; // telefon: rozwinięte wszystkie reakcje
  const phone = () => document.documentElement.classList.contains("mobile");
  const widget = () => phone() && Hejka.touch.modern();
  const rowOf = (x) => box.querySelector(`[data-line="${CSS.escape(String(x))}"]`);

  const hide = () => {
    const back = host.contains(document.activeElement);
    id = null;
    keys = false;
    wide = false;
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
    const edited = row.matches(".edited:not(.retracted)") && !row.querySelector(".msg-reactions");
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
  const reactions = (c, l, list, after) => Lit.repeat(list, (r) => r, (r) => {
    const on = (l.my_reactions || []).includes(r);
    return Lit.html`<button type="button" class=${on ? "mine" : ""} aria-pressed=${String(on)}
      title=${on ? tr("Wycofaj reakcję") : tr("Dodaj reakcję")} @click=${() => { react(c, l, r); after?.(); }}>${reactionLabel(c, r)}</button>`;
  });

  function draw() {
    const row = id !== null && rowOf(id);
    const found = row && lineOf(row);
    if (!found) return hide();
    const { c, l } = found;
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

  // ---------------------------------------------------------------- telefon

  /** Widżet pod ostatnią odebraną wiadomością – w treści rozmowy, więc przewija się z nią i niczego nie zasłania. */
  function drawPhone() {
    const c = current();
    const l = c && [...c.lines].reverse().find((x) => x.incoming && reactable(c, x) && rowOf(x.id));
    if (!l) {
      host.remove();
      return hide();
    }
    const now = `${key(c)}|${l.id}`;
    if (now !== id) {
      id = now;
      wide = false;
      emoji = frequentReactions(c, 5);
    }
    const again = () => { wide = false; drawPhone(); };
    Lit.render(Lit.html`${reactions(c, l, wide ? emoji : emoji.slice(0, 1), again)}${wide
      ? Lit.html`<button type="button" title=${tr("Inna reakcja")} aria-label=${tr("Inna reakcja")}
          @click=${() => { again(); pickReaction(c, l); }}>☺+</button>`
      : Lit.html`<button type="button" title=${tr("Więcej reakcji")} aria-label=${tr("Więcej reakcji")} aria-expanded="false"
          @click=${() => { wide = true; drawPhone(); }}>☺</button>`}`, host);
    host.hidden = false;
    const row = rowOf(l.id);
    if (row.nextElementSibling === host) return;
    const end = stickToEnd;
    row.after(host);
    host.style.top = host.style.left = "";
    if (end) scrollToEnd();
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
    return f && (reactable(f.c, f.l) || canCorrect(f.c, f.l) || canRetract(f.c, f.l));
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
      const all = usable();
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
    if (widget()) return drawPhone();
    if (phone()) return;
    if (id !== null) draw();
  };
  box.addEventListener("scroll", () => { if (!phone()) follow(); }, { passive: true });
  window.addEventListener("resize", follow);
  new MutationObserver(follow).observe(box, { childList: true });
  follow();
}
