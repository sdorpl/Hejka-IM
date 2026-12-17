// Widok „Powiadomienia” okna głównego (ponad AQQ – etap 11, część C; nazwa jak widok powiadomień AQQ):
// ostatnie rozmowy (z kontaktami i w pokojach) z liczbą nieprzeczytanych i inne zdarzenia (autoryzacja,
// zaproszenie, odebrany plik, „Daj mi znać”, błąd połączenia); nieprzeczytane na górze.
// Widok zastępuje kartę konta i listę kontaktów, jak „Czaty”; „Kontakty” na pasku widoków albo Escape wraca.
// Wiersze ze szablonu skórki `event`; dane z sieci – tylko textContent.
"use strict";

(() => {
  const { invoke, listen, $, h, notice, popup } = Hejka;

  /** Części okna głównego chowane na czas widoku (jak w rooms-view.js). */
  const CONTACT_PARTS = ["#me", "#auth-requests", "#list", "#seek"];

  const view = {
    rows: [], // RecentView z recent_list (event: false) i EventView z events_list (event: true)
    unreadOnly: false,
    picked: null, // klucz "konto|jid"
    loading: 0,
  };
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
    $("#ev-list").focus();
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
    let chats, events;
    try {
      [chats, events] = await Promise.all([invoke("recent_list"), invoke("events_list")]);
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
    render();
  }

  const unread = (r) => (r.event ? !r.read : r.unread > 0 || r.fresh);

  /** Ikona rodzaju zdarzenia (nazwa z „Ikony” kontraktu). */
  const EVENT_ICONS = {
    auth: "contact-add", "auth-revoked": "block", "file-done": "save", invite: "rooms", error: "notice-error",
    notice: "notice-warning",
  };

  function visible() {
    const rows = pending.size ? view.rows.filter((r) => !pending.has(key(r))) : view.rows;
    return view.unreadOnly ? rows.filter(unread) : rows;
  }

  /** Czas wiersza: dziś „gg:mm”, wczoraj „wczoraj”, starsze – data. */
  function when(secs) {
    if (!secs) return "";
    const d = new Date(secs * 1000);
    const now = new Date();
    const day = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
    const diff = Math.round((day(now) - day(d)) / 86400000);
    if (diff <= 0) return d.toLocaleTimeString("pl-PL", { hour: "2-digit", minute: "2-digit" });
    if (diff === 1) return "wczoraj";
    return d.toLocaleDateString("pl-PL", { day: "numeric", month: "numeric",
      year: d.getFullYear() === now.getFullYear() ? undefined : "numeric" });
  }

  function icon(r) {
    if (r.event && r.kind === "online") {
      return h("span", { class: "status-dot", "data-status": "available", "aria-hidden": "true" });
    }
    // Wpis wtyczki – ikona źródła z paczki (adres data:), bez niej – ikona informacji.
    if (r.event && r.kind === "news" && typeof r.icon === "string" && r.icon.startsWith("data:image/")) {
      return h("img", { class: "ev-icon ev-plugin-icon", src: r.icon, alt: "" });
    }
    if (r.event) {
      return h("span", { class: "ev-icon", "data-icon": EVENT_ICONS[r.kind] || "notice-info", "aria-hidden": "true" });
    }
    if (r.kind === "room") return h("span", { class: "ev-icon", "data-icon": "rooms", "aria-hidden": "true" });
    return h("span", { class: "status-dot", "data-status": r.availability || "unavailable", "aria-hidden": "true" });
  }

  function render() {
    const list = visible();
    if (view.picked && !list.some((r) => key(r) === view.picked)) view.picked = null;
    const box = $("#ev-list");
    if (!list.length) {
      box.replaceChildren(h("li", { class: "ev-empty" },
        view.unreadOnly ? "Brak nieprzeczytanych powiadomień" : "Brak powiadomień"));
      return;
    }
    box.replaceChildren(...list.map((r) => {
      const text = r.event ? r.text : r.preview ? (r.outgoing ? `Ja: ${r.preview}` : r.preview) : "";
      const count = r.event ? null : r.unread > 0
        ? h("span", { class: "unread-count", title: "Nieprzeczytane" }, r.unread > 999 ? "999+" : String(r.unread))
        : r.fresh ? h("span", { class: "unread-count fresh", title: "Nowe wiadomości" }, "•") : null;
      const cls = ["event-row", `event-${r.kind}`];
      if (unread(r)) cls.push("unread");
      if (r.outgoing) cls.push("out");
      if (r.kind === "room" || r.kind === "invite") cls.push("room");
      if (r.event) cls.push("event");
      if (view.picked === key(r)) cls.push("picked");
      const el = Hejka.fragment("event", {
        // Konto sieci z wtyczki bez nazwy (zdarzenie konta, np. „Nie zalogowano”): „Discord ola@example.org”
        // zamiast adresu z `\40` (etap 12d R1).
        values: { name: String(r.name).includes("\\40") && Hejka.protocolOf(r.name) ? Hejka.accountName(r.name) : r.name, when: when(r.time), text, kind: r.kind,
          unread: !r.event && r.unread ? String(r.unread) : "" },
        slots: {
          icon: icon(r),
          account: r.account_name ? h("span", { class: "ev-account" }, Hejka.accountName(r.account_name)) : null,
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
    }));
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
      { label: "Otwórz", icon: r.event ? undefined : r.kind === "room" ? "rooms" : "message", bold: true,
        action: () => open(r) },
      { label: "Oznacz jako przeczytane", disabled: !unread(r), action: () => markRead(r) },
      r.event && !isContact(r) ? undefined : { label: "Historia", icon: "history", action: () =>
        invoke("open_archive", { account: r.account, jid: r.jid }).catch(notice) },
      !isContact(r) ? undefined : { label: "Wizytówka", icon: "vcard", action: () =>
        invoke("open_vcard", { account: r.account, jid: r.jid }).catch(notice) },
      { label: "Usuń z widoku", icon: "delete", danger: true, action: () => remove(r) },
      null,
      { label: "Oznacz wszystkie jako przeczytane", action: () =>
        invoke("unread_mark_all_read", { account: null }).catch(notice) },
      { label: "Usuń wszystko z widoku", danger: true, action: () => invoke("recent_clear").catch(notice) },
      // Kanały RSS/Atom i poczta (etap 10) oraz źródła wtyczek (API 3, „news-fetch”).
      { label: "Odśwież źródła powiadomień", icon: "refresh", action: () => {
        invoke("news_refresh").catch(notice);
        invoke("news_fetch").catch(notice);
      } },
      { label: "Źródła powiadomień…", icon: "settings", action: () => invoke("open_news_sources").catch(notice) },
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
    undoBar = h("div", { class: "undo-bar", role: "status" },
      h("span", { class: "undo-text" }, `Usunięto: ${r.name || r.jid || "zdarzenie"}`),
      h("button", { type: "button", class: "undo-button", onclick: (ev) => {
        ev.stopPropagation();
        clearTimeout(pending.get(k));
        pending.delete(k);
        hideUndo();
        render();
      } }, "Cofnij"));
    document.body.append(undoBar);
  }

  const rowOf = (el) => view.rows.find((r) => key(r) === el.dataset.key) || null;
  // W prawo – „Oznacz jako przeczytane” (tylko nieprzeczytane), w lewo – „Usuń z widoku” z cofnięciem;
  // odpowiedniki – menu wiersza.
  Hejka.touch.swipe($("#ev-list"), {
    item: ".event-row",
    right: (el) => {
      const r = rowOf(el);
      return r && unread(r) ? { label: "Przeczytane", icon: "message", run: () => markRead(r) } : null;
    },
    left: (el) => (rowOf(el) ? { label: "Usuń", icon: "delete", cls: "warn", run: () => swipeRemove(rowOf(el)) } : null),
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
    $("#tabs [data-tab=events]").title = n ? `Powiadomienia – nieprzeczytane: ${n}` : "Powiadomienia";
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
  listen("settings-changed", applyOption);
  applyOption();

  // Zmiana skórki – wiersze od nowa ze szablonu `event`.
  Hejka.onTemplates(() => { if (shown()) render(); });

  /** Dla main.js: systemowe Wstecz, start na Androidzie. */
  window.HejkaEvents = { show, hide, shown };
})();
