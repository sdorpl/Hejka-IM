// Widok „Powiadomienia” okna głównego (ponad AQQ – etap 11, część C; nazwa jak widok powiadomień AQQ):
// ostatnie rozmowy (z kontaktami i w pokojach) z liczbą nieprzeczytanych, nieprzeczytane na górze.
// Widok zastępuje kartę konta i listę kontaktów, jak „Czaty”; „Kontakty” na pasku widoków albo Escape wraca.
// Wiersze ze szablonu skórki `event`; dane z sieci – tylko textContent.
"use strict";

(() => {
  const { invoke, listen, $, h, notice, popup } = Hejka;

  /** Części okna głównego chowane na czas widoku (jak w rooms-view.js). */
  const CONTACT_PARTS = ["#me", "#auth-requests", "#list", "#seek"];

  const view = {
    rows: [], // RecentView z recent_list
    unreadOnly: false,
    picked: null, // klucz "konto|jid"
    loading: 0,
  };
  const key = (r) => `${r.account}|${r.jid}`;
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
    let rows;
    try {
      rows = await invoke("recent_list");
    } catch (e) {
      notice(e);
      return;
    }
    if (run !== view.loading) return;
    view.rows = Array.isArray(rows) ? rows : [];
    render();
  }

  const unread = (r) => r.unread > 0 || r.fresh;

  function visible() {
    return view.unreadOnly ? view.rows.filter(unread) : view.rows;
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
      const text = r.preview ? (r.outgoing ? `Ja: ${r.preview}` : r.preview) : "";
      const count = r.unread > 0
        ? h("span", { class: "unread-count", title: "Nieprzeczytane" }, r.unread > 999 ? "999+" : String(r.unread))
        : r.fresh ? h("span", { class: "unread-count fresh", title: "Nowe wiadomości" }, "•") : null;
      const cls = ["event-row", `event-${r.kind}`];
      if (unread(r)) cls.push("unread");
      if (r.outgoing) cls.push("out");
      if (r.kind === "room") cls.push("room");
      if (view.picked === key(r)) cls.push("picked");
      const el = Hejka.fragment("event", {
        values: { name: r.name, when: when(r.time), text, kind: r.kind, unread: r.unread ? String(r.unread) : "" },
        slots: {
          icon: icon(r),
          account: r.account_name ? h("span", { class: "ev-account" }, r.account_name) : null,
          count,
        },
        cls: cls.join(" "),
        data: { account: String(r.account), jid: r.jid },
        on: {
          click: () => { pick(r); open(r); },
          contextmenu: (ev) => { ev.preventDefault(); pick(r); menu(r, ev.clientX, ev.clientY); },
        },
        actions: {
          open: () => open(r),
          menu: (ev) => { pick(r); const b = ev.currentTarget.getBoundingClientRect(); menu(r, b.left, b.bottom); },
        },
      });
      if (!el.title) el.title = r.jid;
      return el;
    }));
    const cur = box.querySelector(".picked");
    if (cur) cur.scrollIntoView({ block: "nearest" });
  }

  function pick(r) {
    view.picked = key(r);
    box().querySelectorAll(".event-row").forEach((el) =>
      el.classList.toggle("picked", `${el.dataset.account}|${el.dataset.jid}` === view.picked));
  }
  const box = () => $("#ev-list");
  const current = () => visible().find((r) => key(r) === view.picked);

  // ---------------------------------------------------------------- polecenia

  function open(r) {
    if (!r) return;
    invoke("recent_open", { account: r.account, jid: r.jid, room: r.kind === "room" }).catch(notice);
  }

  const markRead = (r) => invoke("unread_mark_read", { account: r.account, jid: r.jid }).catch(notice);
  const remove = (r) => invoke("recent_remove", { account: r.account, jid: r.jid }).catch(notice);

  function menu(r, x, y) {
    popup([
      { label: "Otwórz", icon: r.kind === "room" ? "rooms" : "message", bold: true, action: () => open(r) },
      { label: "Oznacz jako przeczytane", disabled: !unread(r), action: () => markRead(r) },
      { label: "Historia", icon: "history", action: () =>
        invoke("open_archive", { account: r.account, jid: r.jid }).catch(notice) },
      r.kind === "room" ? undefined : { label: "Wizytówka", icon: "vcard", action: () =>
        invoke("open_vcard", { account: r.account, jid: r.jid }).catch(notice) },
      { label: "Usuń z widoku", icon: "delete", action: () => remove(r) },
      null,
      { label: "Oznacz wszystkie jako przeczytane", action: () =>
        invoke("unread_mark_all_read", { account: null }).catch(notice) },
      { label: "Usuń wszystko z widoku", action: () => invoke("recent_clear").catch(notice) },
    ].filter((it) => it !== undefined), x, y);
  }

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
