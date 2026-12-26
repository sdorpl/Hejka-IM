// Widok „Powiadomienia” okna głównego (ponad AQQ – etap 11, część C; nazwa jak widok powiadomień AQQ):
// ostatnie rozmowy (z kontaktami i w pokojach) z liczbą nieprzeczytanych i inne zdarzenia (autoryzacja,
// zaproszenie, odebrany plik, „Daj mi znać”, błąd połączenia); nieprzeczytane na górze.
// Widok zastępuje kartę konta i listę kontaktów, jak „Czaty”; „Kontakty” na pasku widoków albo Escape wraca.
// Wiersze ze szablonu skórki `event`; dane z sieci – tylko textContent.
"use strict";

(() => {
  const { invoke, listen, $, notice, popup } = Hejka;
  const { html, render: draw, nothing, repeat, ref, classMap } = Lit;

  /** Części okna głównego chowane na czas widoku (jak w rooms-view.js). */
  const CONTACT_PARTS = ["#me", "#auth-requests", "#list", "#seek"];

  const view = {
    rows: [], // RecentView z recent_list (event: false) i EventView z events_list (event: true)
    unreadOnly: false,
    picked: null, // klucz "konto|jid"
    loading: 0,
    cat: "all", // filtr nowego interfejsu telefonu ([CATS])
    hidden: [], // rozmowy ukryte na liście (chats_hidden)
    hiddenOpen: false,
    groups: new Set(), // rozwinięte grupy „dostępny” (klucz sekcji)
  };
  /** Nowy interfejs telefonu: sekcje, filtry-pigułki, awatary, akcje w wierszu (2026-12-21). */
  const modern = () => Hejka.touch.modern() && !!window.Lit;
  /** Wiersze usunięte przesunięciem – czekają na „Cofnij” (klucz → licznik czasu). */
  const pending = new Map();
  const key = (r) => (r.event ? `e${r.id}` : `${r.account}|${r.jid}`);
  const shown = () => !$("#events-view").hidden;

  // ---------------------------------------------------------------- przełączanie widoku

  function setTab(name) {
    document.querySelectorAll("#tabs [data-tab]").forEach((b) => {
      const on = b.dataset.tab === name;
      b.classList.toggle("active", on);
      b.setAttribute("aria-selected", String(on));
    });
  }

  async function show() {
    if (!shown()) {
      CONTACT_PARTS.forEach((s) => $(s).classList.add("rv-off"));
      $("#events-view").hidden = false;
      setTab("events");
    }
    await load();
    if (shown()) $("#ev-list").focus({ preventScroll: true }); // widok może jeszcze wsuwać się za palcem
  }

  /** Chowa widok; `next` – widok, na który przechodzimy (inny niż Kontakty sam pokazuje swoje części). */
  function hide(next = "contacts") {
    if (!shown()) return;
    $("#events-view").hidden = true;
    if (next === "contacts") {
      CONTACT_PARTS.forEach((s) => $(s).classList.remove("rv-off"));
      setTab("contacts");
      $("#list").focus();
    }
  }

  // ---------------------------------------------------------------- dane

  async function load() {
    const run = ++view.loading;
    let chats, events, hidden;
    try {
      [chats, events, hidden] = await Promise.all([invoke("recent_list"), invoke("events_list"), invoke("chats_hidden")]);
    } catch (e) {
      notice(e);
      return;
    }
    if (run !== view.loading) return;
    const rows = [
      ...(Array.isArray(chats) ? chats : []).map((r) => ({ ...r, event: false })),
      ...(Array.isArray(events) ? events : []).map((r) => ({ ...r, event: true })),
    ];
    // Nieprzeczytane na górze, potem od najnowszego (rozmowy przychodzą już w tym porządku).
    rows.sort((a, b) => Number(unread(b)) - Number(unread(a)) || b.time - a.time);
    view.rows = rows;
    view.hidden = Array.isArray(hidden) ? hidden : [];
    render();
  }

  const unread = (r) => (r.event ? !r.read : r.unread > 0 || r.fresh);

  /** Ikona rodzaju zdarzenia (nazwa z „Ikony” kontraktu). */
  const EVENT_ICONS = {
    auth: "contact-add", "auth-revoked": "block", "file-done": "save", invite: "rooms", error: "notice-error",
    notice: "notice-warning",
  };

  /** Filtry nowego interfejsu telefonu (pigułki nad listą). */
  const CATS = [
    { id: "all", label: tr("Wszystkie"), test: () => true },
    { id: "unread", label: tr("Nieprzeczytane"), test: (r) => unread(r) },
    { id: "messages", label: tr("Wiadomości"), test: (r) => !r.event },
    { id: "requests", label: tr("Prośby"), test: (r) => r.event && (r.kind === "auth" || r.kind === "invite") },
    { id: "files", label: tr("Pliki"), test: (r) => r.event && r.kind === "file-done" },
    { id: "news", label: tr("Źródła"), test: (r) => r.event && r.kind === "news" },
  ];
  const catOf = (id) => CATS.find((c) => c.id === id) || CATS[0];

  function live() {
    return pending.size ? view.rows.filter((r) => !pending.has(key(r))) : view.rows;
  }

  function visible() {
    const rows = live();
    if (modern()) return rows.filter(catOf(view.cat).test);
    return view.unreadOnly ? rows.filter(unread) : rows;
  }

  /** Czas wiersza: dziś „gg:mm”, wczoraj „wczoraj”, starsze – data. */
  function when(secs) {
    if (!secs) return "";
    const d = new Date(secs * 1000);
    const now = new Date();
    const day = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
    const diff = Math.round((day(now) - day(d)) / 86400000);
    if (diff <= 0) return d.toLocaleTimeString(I18n.locale, { hour: "2-digit", minute: "2-digit" });
    if (diff === 1) return tr("wczoraj");
    return d.toLocaleDateString(I18n.locale, { day: "numeric", month: "numeric",
      year: d.getFullYear() === now.getFullYear() ? undefined : "numeric" });
  }

  function icon(r) {
    if (r.event && r.kind === "online") {
      return html`<span class="status-dot" data-status="available" aria-hidden="true"></span>`;
    }
    // Wpis wtyczki – ikona źródła z paczki (adres data:), bez niej – ikona informacji.
    if (r.event && r.kind === "news" && typeof r.icon === "string" && r.icon.startsWith("data:image/")) {
      return html`<img class="ev-icon ev-plugin-icon" src=${Hejka.iconUrl(r.icon)} alt="">`;
    }
    if (r.event) {
      return html`<span class="ev-icon" data-icon=${EVENT_ICONS[r.kind] || "notice-info"} aria-hidden="true"></span>`;
    }
    if (r.kind === "room") return html`<span class="ev-icon" data-icon="rooms" aria-hidden="true"></span>`;
    return html`<span class="status-dot" data-status=${r.availability || "unavailable"} aria-hidden="true"></span>`;
  }

  /** Rozmowy ukryte do nowej wiadomości (sieć z dodatku): nagłówek pod listą, po rozwinięciu – wiersze. */
  function hiddenT() {
    const list = view.hidden;
    if (!list.length || (modern() && view.cat !== "all" && view.cat !== "messages")) return nothing;
    const openIt = (r) => invoke("recent_open", { account: r.account, jid: r.jid, room: r.room }).catch(notice);
    return html`<li class="ev-hidden"><button type="button" class="ev-hidden-head" aria-expanded=${String(view.hiddenOpen)}
        @click=${() => { view.hiddenOpen = !view.hiddenOpen; render(); }}><span aria-hidden="true">${view.hiddenOpen ? "▾" : "▸"}</span>
        ${tr("Ukryte rozmowy")} (${list.length})</button></li>${view.hiddenOpen
      ? repeat(list, key, (r) => html`<li class="ev-hidden ev-hidden-row"><button type="button" class="ev-hidden-name" title=${r.name}
          @click=${() => openIt(r)}>${r.name}</button>${r.unread || !r.time ? nothing : html`<span class="ev-time">${when(r.time)}</span>`}${
          r.unread ? html`<span class="unread-count">${r.unread > 999 ? "999+" : r.unread}</span>` : nothing}<button type="button"
          class="button" @click=${() => HejkaFlags.archive(r, false)}>${tr("Przywróć")}</button></li>`) : nothing}`;
  }

  function render() {
    if (modern()) return renderModern();
    const list = visible();
    if (view.picked && !list.some((r) => key(r) === view.picked)) view.picked = null;
    const box = $("#ev-list");
    if (!list.length) {
      draw(html`<li class="ev-empty">${view.unreadOnly ? tr("Brak nieprzeczytanych powiadomień") : tr("Brak powiadomień")}</li>${hiddenT()}`, box);
      return;
    }
    // Wiersz ze szablonu skórki `event`; Lit tylko układa gotowe węzły.
    draw(html`${list.map((r) => {
      const text = r.event ? r.text : r.preview ? (r.outgoing ? tr("Ja: {text}", { text: r.preview }) : r.preview) : "";
      const count = r.event ? null : r.unread > 0
        ? Hejka.node(html`<span class="unread-count" title=${tr("Nieprzeczytane")}>${r.unread > 999 ? "999+" : String(r.unread)}</span>`)
        : r.fresh ? Hejka.node(html`<span class="unread-count fresh" title=${tr("Nowe wiadomości")}>•</span>`) : null;
      const cls = ["event-row", `event-${r.kind}`];
      if (unread(r)) cls.push("unread");
      if (r.outgoing) cls.push("out");
      if (r.kind === "room" || r.kind === "invite") cls.push("room");
      if (r.event) cls.push("event");
      if (r.muted) cls.push("muted");
      if (view.picked === key(r)) cls.push("picked");
      const el = Hejka.fragment("event", {
        // Konto sieci z wtyczki bez nazwy (zdarzenie konta, np. „Nie zalogowano”): „Discord ola@example.org”
        // zamiast adresu z `\40` (etap 12d R1).
        values: { name: String(r.name).includes("\\40") && Hejka.protocolOf(r.name) ? Hejka.accountName(r.name) : r.name, when: when(r.time), text, kind: r.kind,
          unread: !r.event && r.unread ? String(r.unread) : "" },
        slots: {
          icon: Hejka.node(icon(r)),
          account: r.account_name ? Hejka.node(html`<span class="ev-account">${Hejka.accountName(r.account_name)}</span>`) : null,
          count,
        },
        cls: cls.join(" "),
        data: { account: String(r.account), jid: r.jid, key: key(r) },
        on: {
          click: () => { pick(r); open(r); },
          contextmenu: (ev) => { ev.preventDefault(); pick(r); menu(r, ev.clientX, ev.clientY); },
        },
        actions: {
          open: () => open(r),
          menu: (ev) => { pick(r); const b = ev.currentTarget.getBoundingClientRect(); menu(r, b.left, b.bottom); },
        },
      });
      Hejka.moreButton(el);
      if (!el.title && r.jid) el.title = r.jid;
      if (!el.title && r.url) el.title = r.url;
      return el;
    })}${hiddenT()}`, box);
    const cur = box.querySelector(".picked");
    if (cur) cur.scrollIntoView({ block: "nearest" });
  }

  // ---------------------------------------------------------------- nowy interfejs telefonu (Lit)

  /** Sekcje: nieprzeczytane („Nowe”), potem według dnia (lista jest już w tym porządku). */
  function sections(list) {
    const day = (t) => { const d = new Date(t); return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime(); };
    const today = day(Date.now());
    const out = [];
    for (const r of list) {
      const t = (r.time || 0) * 1000;
      const title = unread(r) ? tr("Nowe") : t >= today ? tr("Dzisiaj") : t >= today - 86400000 ? tr("Wczoraj") : tr("Wcześniej");
      let s = out[out.length - 1];
      if (!s || s.title !== title) out.push((s = { title, items: [] }));
      // Kolejne „Daj mi znać” w sekcji – jeden wiersz „N kontaktów jest dostępnych” (rozwijany).
      const last = s.items[s.items.length - 1];
      if (r.event && r.kind === "online" && last && (last.online || (last.event && last.kind === "online"))) {
        if (last.online) last.rows.push(r);
        else s.items[s.items.length - 1] = { online: true, key: `g-${title}`, rows: [last, r] };
      } else s.items.push(r);
    }
    return out;
  }

  const initial = (name) => (String(name || "?").trim()[0] || "?").toUpperCase();
  const available = (n) => trn(n, "{n} kontakt jest dostępny", "{n} kontakty są dostępne", "{n} kontaktów jest dostępnych");

  /** Początek wiersza: awatar według ustawień wyglądu (kształt skórki, „Pokazuj awatary”, „Ukryj puste”),
   *  a gdy awatar jest schowany – kropka stanu albo ikona rodzaju jak dotąd (`.ev-fallback`, main.css). */
  function lead(r) {
    const person = r.jid && (!r.event ? r.kind !== "room" : ["auth", "auth-revoked", "online", "file-done"].includes(r.kind));
    if (!person) {
      const name = r.event ? EVENT_ICONS[r.kind] || "notice-info" : "rooms";
      const img = r.event && r.kind === "news" && typeof r.icon === "string" && r.icon.startsWith("data:image/")
        ? html`<img class="ev-plugin-icon" src=${Hejka.iconUrl(r.icon)} alt="">` : html`<span class="ev-icon" data-icon=${name} aria-hidden="true"></span>`;
      return html`<span class="ev-lead"><span class="ev-tile ${r.kind === "error" ? "warn" : ""}">${img}</span></span>`;
    }
    const status = !r.event ? r.availability || "unavailable" : r.kind === "online" ? "available" : null;
    const net = Hejka.netOf(r.jid);
    const dot = status ? html`<span class="status-dot ev-dot" data-status=${status} data-net=${net || nothing}></span>` : nothing;
    const badge = r.event && r.kind !== "online"
      ? html`<span class="ev-kind" data-icon=${EVENT_ICONS[r.kind] || "notice-info"} aria-hidden="true"></span>` : nothing;
    return html`<span class="ev-lead">
      <span class="avatar ev-avatar avatar-img empty" data-initial=${initial(r.name)} aria-hidden="true"
        ${ref((el) => { if (el && el.dataset.avatarJid !== r.jid) Hejka.fillAvatar(el, r.jid); })}></span>
      <span class="ev-fallback">${status ? html`<span class="status-dot" data-status=${status} data-net=${net || nothing}></span>`
        : html`<span class="ev-icon" data-icon=${EVENT_ICONS[r.kind] || "notice-info"} aria-hidden="true"></span>`}</span>
      ${dot}${badge}</span>`;
  }

  /** Akcje w wierszu – te same polecenia co menu i okna, bez otwierania wiersza. */
  function rowActions(r) {
    const b = (label, run, primary = false) => html`<button type="button" class="ev-act ${primary ? "primary" : ""}"
      @click=${(ev) => { ev.stopPropagation(); run(); }}>${label}</button>`;
    let list = [];
    if (r.event && r.kind === "auth" && !r.read) {
      list = [b(tr("Akceptuj"), () => answer(r, true), true), b(tr("Odrzuć"), () => answer(r, false))];
    } else if (r.event && r.kind === "invite" && !r.read) list = [b(tr("Dołącz"), () => open(r), true)];
    else if (r.event && r.kind === "file-done") list = [b(tr("Transfery"), () => open(r))];
    else if (r.event && r.kind === "error") {
      list = [b(tr("Połącz teraz"), () => invoke("account_connect", { id: r.account, online: true })
        .then(() => markRead(r)).catch(notice))];
    }
    return list.length ? html`<span class="ev-acts">${list}</span>` : nothing;
  }

  /** Prośba o autoryzację z wiersza: odpowiedź (z dodaniem w zamian przy zgodzie), wpis znika z widoku. */
  async function answer(r, grant) {
    try {
      await invoke("auth_answer", { account: r.account, jid: r.jid, grant, addBack: grant });
      await invoke("event_remove", { id: r.id });
    } catch (e) {
      notice(e);
    }
    load();
  }

  function rowT(r, sub = false) {
    const text = r.event ? r.text : r.preview ? (r.outgoing ? tr("Ty: {text}", { text: r.preview }) : r.preview) : "";
    const count = r.event ? null : r.unread > 0 ? (r.unread > 999 ? "999+" : String(r.unread)) : r.fresh ? "•" : null;
    const name = String(r.name).includes("\\40") && Hejka.protocolOf(r.name) ? Hejka.accountName(r.name) : r.name;
    const cls = { "event-row": true, [`event-${r.kind}`]: true, unread: unread(r), out: !!r.outgoing,
      room: r.kind === "room" || r.kind === "invite", event: !!r.event, muted: !!r.muted, picked: view.picked === key(r), sub };
    return html`<li class=${classMap(cls)} data-key=${key(r)} data-account=${String(r.account)} data-jid=${r.jid || ""}
      title=${r.jid || r.url || ""}
      @click=${() => { pick(r); open(r); }}
      @contextmenu=${(ev) => { ev.preventDefault(); pick(r); menu(r, ev.clientX, ev.clientY); }}>
      ${lead(r)}
      <span class="ev-text">
        <span class="ev-head"><span class="ev-name">${name}</span>
          ${r.account_name ? html`<span class="ev-account">${Hejka.accountName(r.account_name)}</span>` : nothing}
          <span class="ev-time">${when(r.time)}</span></span>
        <span class="ev-line"><span class="ev-preview">${text}</span>
          ${count ? html`<span class="unread-count ${count === "•" ? "fresh" : ""}">${count}</span>` : nothing}</span>
        ${rowActions(r)}
      </span></li>`;
  }

  function groupT(g) {
    const open = view.groups.has(g.key);
    const names = g.rows.map((r) => r.name || r.jid);
    const toggle = () => { if (open) view.groups.delete(g.key); else view.groups.add(g.key); render(); };
    return html`<li class="ev-group ${open ? "open" : ""}">
        <button type="button" class="ev-group-head" aria-expanded=${String(open)} @click=${toggle}>
          <span class="ev-lead ev-stack">${g.rows.slice(0, 2).map((r) => html`<span class="avatar ev-avatar avatar-img empty"
            data-initial=${initial(r.name)} aria-hidden="true"
            ${ref((el) => { if (el && el.dataset.avatarJid !== r.jid) Hejka.fillAvatar(el, r.jid); })}></span>`)}
            <span class="ev-fallback"><span class="status-dot" data-status="available"></span></span></span>
          <span class="ev-text"><span class="ev-head"><span class="ev-name">${available(g.rows.length)}</span>
            <span class="ev-time">${when(g.rows[0].time)}</span></span>
            <span class="ev-line"><span class="ev-preview">${names.slice(0, 3).join(", ")}${names.length > 3 ? "…" : ""} · ${tr("„Daj mi znać”")}</span></span></span>
          <span class="ev-chevron" aria-hidden="true"></span>
        </button></li>
      ${open ? repeat(g.rows, key, (r) => rowT(r, true)) : nothing}`;
  }

  function renderModern() {
    const all = live();
    // Nagłówek z tytułem i przyciskami, pod nim pigułki: liczba wszystkich, w pozostałych – nieprzeczytane.
    const chip = (c) => {
      const n = c.id === "all" ? all.length : all.filter((r) => c.test(r) && unread(r)).length;
      const on = view.cat === c.id;
      return html`<button type="button" class="ev-chip ${on ? "on" : ""}" aria-pressed=${String(on)}
        @click=${() => { view.cat = c.id; render(); }}>${c.label}${n ? html` · ${n}` : nothing}</button>`;
    };
    draw(html`<div class="ev-bar"><h1 class="ev-title">${tr("Powiadomienia")}</h1>
        <button type="button" class="ev-tool" data-icon="mark-read" aria-label=${tr("Oznacz wszystkie jako przeczytane")}
          title=${tr("Oznacz wszystkie jako przeczytane")}
          @click=${() => invoke("unread_mark_all_read", { account: null }).catch(notice)}></button>
        <button type="button" class="ev-tool" data-icon="settings" aria-label=${tr("Źródła powiadomień")} title=${tr("Źródła powiadomień")}
          @click=${() => invoke("open_news_sources").catch(notice)}></button></div>
      <div class="ev-chips" role="group" aria-label=${tr("Pokaż")}>${CATS.map(chip)}</div>`, $("#ev-top"));
    const list = visible();
    if (view.picked && !list.some((r) => key(r) === view.picked)) view.picked = null;
    const box = $("#ev-list");
    if (!list.length) {
      const unreadOnly = view.cat === "unread";
      draw(html`<li class="ev-empty-state">
        <span class="ev-empty-icon" data-icon="view-notifications" aria-hidden="true"></span>
        <b>${unreadOnly ? tr("Wszystko przeczytane") : tr("Brak powiadomień")}</b>
        <span>${unreadOnly ? tr("Nowe wiadomości, prośby i pliki pojawią się tutaj. Starsze są w filtrze „Wszystkie”.")
          : view.cat === "all" ? tr("Rozmowy i zdarzenia pojawią się tutaj.") : tr("W tym filtrze nic nie ma.")}</span>
        ${view.cat !== "all" ? html`<button type="button" class="ev-act" @click=${() => { view.cat = "all"; render(); }}>${tr("Pokaż wszystkie")}</button>` : nothing}
      </li>${hiddenT()}`, box);
      return;
    }
    draw(html`${repeat(sections(list), (s) => s.title, (s) => html`
      <li class="ev-section" role="presentation">${s.title}</li>
      ${repeat(s.items, (it) => (it.online ? it.key : key(it)), (it) => (it.online ? groupT(it) : rowT(it)))}`)}${hiddenT()}`, box);
    const cur = box.querySelector(".picked");
    if (cur) cur.scrollIntoView({ block: "nearest" });
  }

  function pick(r) {
    view.picked = key(r);
    box().querySelectorAll(".event-row").forEach((el) =>
      el.classList.toggle("picked", el.dataset.key === view.picked));
  }
  const box = () => $("#ev-list");
  const current = () => visible().find((r) => key(r) === view.picked);

  // ---------------------------------------------------------------- polecenia

  function open(r) {
    if (!r) return;
    if (!r.event) {
      invoke("recent_open", { account: r.account, jid: r.jid, room: r.kind === "room" }).catch(notice);
      return;
    }
    // Prośba o autoryzację – pasek nad listą kontaktów.
    if (r.kind === "auth") hide();
    invoke("event_open", { id: r.id }).catch(notice);
  }

  const markRead = (r) => (r.event
    ? invoke("event_mark_read", { id: r.id })
    : invoke("unread_mark_read", { account: r.account, jid: r.jid })).catch(notice);
  const remove = (r) => (r.event
    ? invoke("event_remove", { id: r.id })
    : invoke("recent_remove", { account: r.account, jid: r.jid })).catch(notice);

  /** Pokazuje zdarzeniom wizytówkę i historię tylko przy kontakcie. */
  const isContact = (r) => !r.event ? r.kind !== "room" : ["auth", "auth-revoked", "online", "file-done"].includes(r.kind);

  /** Nagłówek arkusza akcji na telefonie: kto, kiedy i czego dotyczy wiersz. */
  function rowHead(r) {
    return {
      jid: r.event ? "" : r.jid,
      name: r.name || r.jid || "",
      sub: when(r.time),
      desc: r.event ? r.text : r.preview || "",
    };
  }

  function menu(r, x, y) {
    popup([
      { label: tr("Otwórz"), icon: r.event ? undefined : r.kind === "room" ? "rooms" : "message", bold: true,
        action: () => open(r) },
      unread(r) || r.event ? { label: tr("Oznacz jako przeczytane"), disabled: !unread(r), action: () => markRead(r) }
        : { label: tr("Oznacz jako nieprzeczytane"),
          action: () => invoke("unread_mark_unread", { account: r.account, jid: r.jid }).catch(notice) },
      r.event && !isContact(r) ? undefined : { label: tr("Archiwum"), icon: "history", action: () =>
        invoke("open_archive", { account: r.account, jid: r.jid }).catch(notice) },
      !isContact(r) ? undefined : { label: tr("Wizytówka"), icon: "vcard", action: () =>
        invoke("open_vcard", { account: r.account, jid: r.jid }).catch(notice) },
      ...(r.event ? [] : HejkaFlags.items(r)),
      { label: tr("Usuń z widoku"), icon: "delete", danger: true, action: () => remove(r) },
      null,
      { label: tr("Oznacz wszystkie jako przeczytane"), action: () =>
        invoke("unread_mark_all_read", { account: null }).catch(notice) },
      { label: tr("Usuń wszystko z widoku"), danger: true, action: () => invoke("recent_clear").catch(notice) },
      // Kanały RSS/Atom i poczta (etap 10) oraz źródła wtyczek (API 3, „news-fetch”).
      { label: tr("Odśwież źródła powiadomień"), icon: "refresh", action: () => {
        invoke("news_refresh").catch(notice);
        invoke("news_fetch").catch(notice);
      } },
      { label: tr("Źródła powiadomień…"), icon: "settings", action: () => invoke("open_news_sources").catch(notice) },
    ].filter((it) => it !== undefined), x, y, { head: rowHead(r) });
  }

  // ---------------------------------------------------------------- gesty (etap 13 D, nowy interfejs telefonu)

  const UNDO_MS = 5000;
  let undoBar = null;

  function hideUndo() {
    if (undoBar) undoBar.remove();
    undoBar = null;
  }

  /** Usunięcie przesunięciem: wiersz znika od razu, rdzeń dostaje polecenie po 5 s bez „Cofnij”. */
  function swipeRemove(r) {
    const k = key(r);
    if (pending.has(k)) return;
    pending.set(k, setTimeout(() => {
      pending.delete(k);
      remove(r);
      if (!pending.size) hideUndo();
    }, UNDO_MS));
    render();
    hideUndo();
    const undo = (ev) => {
      ev.stopPropagation();
      clearTimeout(pending.get(k));
      pending.delete(k);
      hideUndo();
      render();
    };
    undoBar = Hejka.node(html`<div class="undo-bar" role="status"><span class="undo-text">${
      tr("Usunięto: {name}", { name: r.name || r.jid || tr("zdarzenie") })}</span><button type="button" class="undo-button" @click=${undo}>${tr("Cofnij")}</button></div>`);
    document.body.append(undoBar);
  }

  const rowOf = (el) => view.rows.find((r) => key(r) === el.dataset.key) || null;
  // W prawo – „Oznacz jako przeczytane” (tylko nieprzeczytane), w lewo – „Usuń z widoku” z cofnięciem;
  // odpowiedniki – menu wiersza.
  Hejka.touch.swipe($("#ev-list"), {
    item: ".event-row",
    right: (el) => {
      const r = rowOf(el);
      return r && unread(r) ? { label: tr("Przeczytane"), icon: "message", run: () => markRead(r) } : null;
    },
    left: (el) => (rowOf(el) ? { label: tr("Usuń"), icon: "delete", cls: "warn", run: () => swipeRemove(rowOf(el)) } : null),
  });

  function move(step) {
    const list = visible();
    if (!list.length) return;
    let i = list.findIndex((r) => key(r) === view.picked);
    i = i < 0 ? (step > 0 ? 0 : list.length - 1) : Math.max(0, Math.min(list.length - 1, i + step));
    pick(list[i]);
    const el = box().querySelector(".picked");
    if (el) el.scrollIntoView({ block: "nearest" });
  }

  function setFilter(only) {
    view.unreadOnly = only;
    document.querySelectorAll("#ev-filter [data-filter]").forEach((b) => {
      const on = (b.dataset.filter === "unread") === only;
      b.classList.toggle("active", on);
      b.setAttribute("aria-pressed", String(on));
    });
    render();
  }

  // ---------------------------------------------------------------- licznik na ikonie widoku

  /** Licznik nieodczytanych zdarzeń na ikonie widoku (rozmowa z nowymi = jedno zdarzenie). */
  document.addEventListener("hejka-unread", (ev) => {
    const n = (ev.detail && ev.detail.events) || 0;
    const badge = $("#tabs [data-tab=events] .view-badge");
    if (!badge) return;
    badge.hidden = !n;
    badge.textContent = n > 99 ? "99+" : String(n);
    $("#tabs [data-tab=events]").title = n ? tr("Powiadomienia – nieprzeczytane: {n}", { n }) : tr("Powiadomienia");
  });

  /** Opcja „Pokazuj widok Powiadomienia” – bez niej przycisk widoku znika. */
  async function applyOption() {
    let s;
    try {
      s = await invoke("settings_get");
    } catch {
      return;
    }
    const on = !(s && s.chat && s.chat.notifications_view === false);
    $("#tabs [data-tab=events]").hidden = !on;
    if (!on) hide();
  }

  // ---------------------------------------------------------------- przyciski i zdarzenia

  document.querySelectorAll("#tabs [data-tab]").forEach((b) => b.addEventListener("click", () => {
    if (b.dataset.tab === "events") show();
    else hide(b.dataset.tab);
  }));
  $("#ev-sources").addEventListener("click", () => invoke("open_news_sources").catch(notice));
  document.querySelectorAll("#ev-filter [data-filter]").forEach((b) =>
    b.addEventListener("click", () => setFilter(b.dataset.filter === "unread")));
  $("#ev-list").addEventListener("keydown", (ev) => {
    if (ev.key === "ArrowDown") move(1);
    else if (ev.key === "ArrowUp") move(-1);
    else if (ev.key === "Home") move(-Infinity);
    else if (ev.key === "End") move(Infinity);
    else if (ev.key === "Enter") open(current());
    else if (ev.key === "Delete") { const r = current(); if (r) remove(r); }
    else if (ev.key === "ContextMenu") {
      const r = current();
      const el = box().querySelector(".picked");
      if (r && el) { const b = el.getBoundingClientRect(); menu(r, b.left, b.bottom); }
    } else return;
    ev.preventDefault();
  });
  // Faza przechwytywania: Escape zamyka najpierw menu i okno dialogowe, dopiero potem widok.
  window.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape" && shown() && !document.querySelector("dialog[open], .popup.root, .menu.open")) hide();
  }, true);

  listen("recent-changed", () => { if (shown()) load(); });
  listen("roster-changed", () => { if (shown()) load(); });
  document.addEventListener("hejka-addon-icons", () => { if (shown()) load(); });
  listen("settings-changed", applyOption);
  applyOption();

  // Nowy awatar kontaktu – wiersze telefonu wczytują go od nowa.
  Hejka.onAvatars(() => {
    if (!shown() || !modern()) return;
    document.querySelectorAll("#events-view .ev-avatar").forEach((el) => { el.dataset.avatarJid = ""; });
    render();
  });
  // Zmiana skórki – wiersze od nowa ze szablonu `event`.
  Hejka.onTemplates(() => { if (shown()) render(); });

  /** Dla main.js: systemowe Wstecz, start na Androidzie. */
  window.HejkaEvents = { show, hide, shown };
})();
