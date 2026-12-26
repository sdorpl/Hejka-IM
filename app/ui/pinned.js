// Przypięte rozmowy (etap 12e): grupa „Przypięte” na górze listy kontaktów (`#pinned`, tylko okno główne) i polecenie
// „Przypnij” / „Odepnij” dla menu wszystkich okien. Dane – z rdzenia (`pinned_list`, app/src/pinned.rs): nazwy,
// miejsce i liczniki są tam policzone. Ładowany przed skryptem okna.
"use strict";

const HejkaPinned = (() => {
  const { invoke, listen } = Hejka;
  const { html, nothing, repeat } = Lit;
  const say = (e) => Hejka.notice(e);
  /** Najwięcej jedno pobranie na tyle ms – przy strumieniu obecności jak lista kontaktów. */
  const INTERVAL = 250;
  let list = { collapsed: false, items: [] };
  let filtered = false; // szukajka zawęża listę – przypięte schowane
  const host = document.querySelector("#pinned");

  const low = (s) => s.toLowerCase();
  const idOf = (p) => `${p.account}|${low(p.jid)}`;
  const has = (account, jid) => list.items.some((p) => idOf(p) === `${account}|${low(jid)}`);

  let timer = 0;
  let last = -Infinity;
  let seq = 0;
  async function load() {
    const n = ++seq;
    last = performance.now();
    let next;
    try {
      next = await invoke("pinned_list");
    } catch (_) {
      return; // zostaje poprzednia lista; następna zmiana pobierze nową
    }
    if (n !== seq || !next) return;
    list = next;
    render();
  }
  function soon() {
    if (timer) return;
    timer = setTimeout(() => { timer = 0; load(); }, Math.max(0, last + INTERVAL - performance.now()));
  }

  const set = (r, on) => invoke("pinned_set", { account: r.account, jid: r.jid.split("/")[0], room: !!r.room, name: r.name || "", on })
    .catch(say);
  /** Pozycja menu dla rozmowy `{account, jid, room, name}`. */
  function item(r) {
    const on = has(r.account, r.jid.split("/")[0]);
    return { label: on ? tr("Odepnij") : tr("Przypnij"), action: () => set(r, !on) };
  }

  const collapse = () => invoke("pinned_collapse", { collapsed: !list.collapsed }).catch(say);

  function open(p) {
    if (p.missing) return say(tr("Tego kanału nie ma już w sieci albo nie masz do niego dostępu."));
    invoke("recent_open", { account: p.account, jid: p.jid, room: p.room }).catch(say);
  }

  /** Przestawia wiersz `p` na miejsce `to` (od razu na ekranie, potem zapis). */
  function moveTo(p, to) {
    const rest = list.items.filter((x) => x !== p);
    if (to < 0 || to > rest.length || list.items.indexOf(p) === to) return;
    const before = rest[to] || null;
    rest.splice(to, 0, p);
    list = { ...list, items: rest };
    render();
    const ref = (x) => x && { account: x.account, jid: x.jid };
    invoke("pinned_move", { item: ref(p), before: ref(before) }).catch((e) => { say(e); load(); });
  }

  function menu(p, ev) {
    ev.preventDefault();
    ev.stopPropagation();
    const at = list.items.indexOf(p);
    Hejka.popup([
      { label: tr("Otwórz"), icon: "message", bold: true, disabled: p.missing, action: () => open(p) },
      // Kanał sieci z dodatku – stan przeczytania prowadzi sieć (po wejściu do kanału).
      (p.unread || p.fresh) && !Hejka.roomProtocolOf(p.jid) ? { label: tr("Oznacz jako przeczytane"),
        action: () => invoke("unread_mark_read", { account: p.account, jid: p.jid }).catch(say) } : undefined,
      ...HejkaFlags.items(p),
      null,
      { label: tr("Przenieś wyżej"), disabled: at <= 0, action: () => moveTo(p, at - 1) },
      { label: tr("Przenieś niżej"), disabled: at >= list.items.length - 1, action: () => moveTo(p, at + 1) },
      null,
      { label: tr("Odepnij"), action: () => set(p, false) },
    ].filter((x) => x !== undefined), ev.clientX, ev.clientY, { head: { name: p.name, sub: p.place, desc: "" } });
  }

  // Przeciąganie myszą (na telefonie kolejność zmienia menu): kreska pokazuje miejsce, puszczenie przestawia.
  let drag = null;
  let dragged = 0; // koniec przeciągania – kliknięcie zaraz po nim nie otwiera rozmowy
  const rows = () => [...host.querySelectorAll(".pinned-row")];
  function dropAt(y) {
    const all = rows();
    const i = all.findIndex((el) => { const r = el.getBoundingClientRect(); return y < r.top + r.height / 2; });
    return i < 0 ? all.length : i;
  }
  function mark(at) {
    rows().forEach((el, i, all) => {
      el.classList.toggle("drop-before", i === at);
      el.classList.toggle("drop-after", at === all.length && i === all.length - 1);
    });
  }
  function down(p, ev) {
    if (ev.pointerType !== "mouse" || ev.button !== 0) return;
    drag = { p, y: ev.clientY, el: ev.currentTarget, id: ev.pointerId, on: false };
  }
  function dragEnd(ev) {
    const d = drag;
    if (!d || (ev && ev.pointerId !== d.id)) return;
    drag = null;
    if (!d.on) return;
    d.el.classList.remove("dragging");
    mark(-1);
    dragged = performance.now();
    if (!ev || ev.type !== "pointerup") return;
    const from = list.items.findIndex((x) => idOf(x) === idOf(d.p));
    if (from < 0) return; // odpięta w trakcie
    const at = dropAt(ev.clientY);
    moveTo(list.items[from], at > from ? at - 1 : at);
  }
  if (host) {
    document.addEventListener("pointermove", (ev) => {
      if (!drag || ev.pointerId !== drag.id) return;
      if (!drag.on) {
        if (Math.abs(ev.clientY - drag.y) < 6) return;
        drag.on = true;
        drag.el.classList.add("dragging");
      }
      ev.preventDefault();
      mark(dropAt(ev.clientY));
    });
    document.addEventListener("pointerup", dragEnd);
    document.addEventListener("pointercancel", dragEnd);
    document.addEventListener("keydown", (ev) => {
      if (ev.key !== "Escape" || !drag || !drag.on) return;
      ev.stopPropagation();
      dragEnd();
    }, true);
  }

  /** Klawiatura wiersza; reszta klawiszy (szukajka, nawigacja listy) – jak dotąd w `#list`. */
  function rowKey(p, ev) {
    const step = ev.key === "ArrowUp" ? -1 : ev.key === "ArrowDown" ? 1 : 0;
    if (ev.key === "Enter" || ev.key === " ") open(p);
    else if (ev.key === "Delete") set(p, false);
    else if (step && ev.altKey) {
      moveTo(p, list.items.indexOf(p) + step);
      rows()[list.items.findIndex((x) => idOf(x) === idOf(p))]?.focus();
    } else if (step && rows()[rows().indexOf(ev.currentTarget) + step]) rows()[rows().indexOf(ev.currentTarget) + step].focus();
    else return;
    ev.preventDefault();
    ev.stopPropagation();
  }

  const short = (n) => (n > 99 ? "99+" : String(n));
  function badge(p) {
    if (p.mentions) return html`<span class="unread-count mention" title=${tr("Wzmianki")}>@${short(p.mentions)}</span>`;
    if (p.unread) return html`<span class=${`unread-count${p.room ? " quiet" : ""}`} title=${tr("Nowe wiadomości")}>${short(p.unread)}</span>`;
    return p.fresh ? html`<span class="unread-count quiet fresh" title=${tr("Nowe wiadomości")}></span>` : nothing;
  }
  function row(p) {
    const off = p.missing || !p.online;
    const why = p.missing ? tr("Kanał niedostępny") : p.online ? "" : tr("Konto rozłączone");
    const news = p.unread || p.fresh;
    return html`<div role="button" tabindex="0" title=${why ? `${p.name} – ${why}` : p.name}
      class=${`contact pinned-row${news ? " unread" : ""}${off ? " off" : ""}${p.muted ? " muted" : ""}`}
      @pointerdown=${(ev) => down(p, ev)} @click=${() => { if (performance.now() - dragged > 200) open(p); }}
      @contextmenu=${(ev) => menu(p, ev)} @keydown=${(ev) => rowKey(p, ev)}>${
      p.room ? html`<span class="pinned-hash" aria-hidden="true">#</span>` : Hejka.stateDot(p.availability, p.jid)}<span
      class="contact-text"><span class="contact-name">${p.name}</span><span class="contact-status">${
      p.missing ? why : p.place}</span></span>${badge(p)}</div>`;
  }

  function render() {
    if (!host) return;
    host.hidden = filtered || !list.items.length;
    if (host.hidden) return;
    const { items, collapsed } = list;
    // Zwinięta grupa nie ukrywa nowych: suma w nagłówku (wzmianki przed zwykłymi).
    const mentions = items.reduce((t, p) => t + p.mentions, 0);
    const unread = items.reduce((t, p) => t + p.unread, 0);
    const fresh = items.some((p) => p.fresh);
    Lit.render(html`<div class=${`group-head${unread || fresh ? " unread" : ""}`} role="button" tabindex="0"
        aria-expanded=${String(!collapsed)} @click=${collapse} @keydown=${(ev) => {
          if (ev.key !== "Enter" && ev.key !== " ") return;
          ev.preventDefault();
          ev.stopPropagation();
          collapse();
        }}><span class="group-toggle" aria-hidden="true">${collapsed ? "+" : "-"}</span><span
        class="group-name">${tr("Przypięte")}</span><span class="group-count">(${items.length})</span>${
        collapsed ? badge({ mentions, unread, fresh, room: true }) : nothing}</div>${
      collapsed ? nothing : repeat(items, idOf, row)}`, host);
  }

  listen("pinned-changed", load);
  if (host) {
    for (const ev of ["recent-changed", "channels-changed", "roster-changed", "accounts-changed", "plugins-changed"]) listen(ev, soon);
  }
  load();

  return {
    has, item,
    /** Szukajka listy: przypięte tylko bez filtra. */
    show(on) { if (filtered === !on) return; filtered = !on; render(); },
  };
})();
