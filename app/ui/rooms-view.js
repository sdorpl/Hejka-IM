// Widok „Czaty” okna głównego (wzór: pnMultiChat): pokoje usługi rozmów serwera połączonego konta
// albo serwera z edycji serwerów rozmów, filtr pokoi, dołączanie i tworzenie. Widok zastępuje kartę
// konta i listę kontaktów; „Kontakty” na pasku widoków albo „◀” wraca do listy.
// Odkrywanie: disco#info serwera (sam może być usługą pokoi) → disco#items serwera → disco#info pozycji
// (usługa pokoi) → disco#items usługi → disco#info pokoi (stały, hasło, liczba osób – XEP-0128).
// Pozycje usługi z węzłem (bez „@”) to foldery – wejście = disco#items tego węzła, „⬑” wraca. Ten sam
// wzór dla sieci dodatków (API 3 `room-list`): sesja wtyczki udaje usługę `rooms.<domena>`, foldery
// to np. serwery Discorda, kategoria pokoju – pole `x-hejka#group` (nagłówek grupy).
// Dane z sieci – tylko jako tekst (Lit). Na podstawie AQQ-RS (app/ui/chats.js, app/ui/chat_editor.js), MIT.
"use strict";

(() => {
  const { invoke, listen, $, notice, popup } = Hejka;
  const { html, render: draw, nothing, classMap } = Lit;

  const NS_MUC = "http://jabber.org/protocol/muc";
  /** Kategoria pokoju i liczba pozycji folderu (rozszerzone disco#info sesji wtyczki). */
  const F_GROUP = "x-hejka#group";
  const F_COUNT = "x-hejka#count";
  /** Najwięcej jednoczesnych zapytań disco#info (serwery ograniczają liczbę zapytań). */
  const IN_FLIGHT = 10;
  /** Najwięcej wierszy „Przeglądaj” na telefonie naraz – serwery publiczne mają tysiące pokoi; resztę zawęża szukanie. */
  const MAX_ROWS = 200;
  /** Części okna głównego chowane na czas widoku „Czaty”. */
  const CONTACT_PARTS = ["#me", "#auth-requests", "#list", "#seek"];

  const view = {
    info: null, // { sources, filter, own, joined }
    source: null, // { label, host, account, remote }
    service: "", // znaleziona usługa pokoi
    rooms: [], // { jid, name, persistent, password, occupants, group, order }
    folders: [], // { node, name, count }
    path: [], // foldery od początku usługi: { node, name }
    picked: null,
    stage: "", // "service" | "rooms" | ""
    queue: [], // adresy czekające na disco#info
    pending: new Set(), // wysłane, bez odpowiedzi
    total: 0,
    run: 0, // numer wczytywania
    status: "", // napis pod listą
    tree: null, // drzewo kanałów sieci dodatku (API 3 `channels`) – zamiast pokoi usługi
    opened: new Set(), // rozwinięte przestrzenie drzewa – po wejściu do widoku wszystkie zwinięte
  };
  const low = (j) => String(j || "").toLowerCase();
  /** Bieżący folder (węzeł disco) albo null – początek usługi. */
  const node = () => (view.path.length ? view.path[view.path.length - 1].node : null);
  /** Klucz zapytania disco#info: adres i węzeł (folder). */
  const qkey = (jid, n) => `${low(jid)}#${n || ""}`;
  const shown = () => !$("#rooms-view").hidden;

  function status(text) {
    view.status = text;
    $("#rv-status").textContent = text;
  }
  /** Lista „Przeglądaj” nowego interfejsu telefonu (na końcu pliku); null albo wyłączony – układ zwykły. */
  let phoneBrowse = null;
  const onPhone = () => !!phoneBrowse && Hejka.m.active();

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
      $("#rooms-view").hidden = false;
      setTab("rooms");
    }
    // Nowy interfejs telefonu, zakładka „Moje” (etap 12d R6): bez przeglądania serwera – to dopiero w „Przeglądaj”.
    if (mine && mine.on()) return mine.load();
    try {
      await loadSources(true);
    } catch (e) {
      notice(e);
    }
    if (shown() && !onPhone()) $("#rv-rooms").focus({ preventScroll: true }); // widok może jeszcze wsuwać się za palcem
  }

  /** Chowa widok; `next` – widok, na który przechodzimy (inny niż Kontakty sam pokazuje swoje części). */
  function hide(next = "contacts") {
    if (!shown()) return;
    view.opened.clear();
    $("#rooms-view").hidden = true;
    stop();
    if (next === "contacts") {
      CONTACT_PARTS.forEach((s) => $(s).classList.remove("rv-off"));
      setTab("contacts");
      $("#list").focus();
    }
  }

  // ---------------------------------------------------------------- serwery

  async function loadSources(browseNow) {
    const prev = view.source ? `${view.source.account}|${view.source.host}|${view.source.label}` : null;
    view.info = await invoke("room_list_info");
    const sel = $("#rv-source");
    const opt = ([s, i]) => html`<option value=${i} title=${s.net ? s.label : s.host}>${s.label}</option>`;
    const all = view.info.sources.map((s, i) => [s, i]);
    const nets = all.filter(([s]) => s.net);
    draw(nets.length ? html`<optgroup label="Jabber">${all.filter(([s]) => !s.net).map(opt)}</optgroup>
      <optgroup label=${tr("Sieci dodatków")}>${nets.map(opt)}</optgroup>` : all.map(opt), sel);
    const i = view.info.sources.findIndex((s) => `${s.account}|${s.host}|${s.label}` === prev);
    sel.value = String(Math.max(0, i)); // Lit zostawia stare pozycje, więc wybór ustawiamy zawsze
    const online = view.info.sources.length > 0;
    sel.hidden = !online;
    $("#rv-connect").hidden = online;
    if (!online) {
      stop();
      view.rooms = [];
      view.service = "";
      view.source = null;
      status("");
      render();
      return;
    }
    if (browseNow || i < 0) browse();
  }

  function query(q, jid, n = null) {
    return invoke("service_query", { account: view.source.account, query: q, jid, node: n });
  }

  /** Wczytanie pokoi wybranego serwera: najpierw usługa pokoi, potem pokoje. */
  async function browse() {
    view.source = view.info.sources[Number($("#rv-source").value) || 0];
    view.run += 1;
    // Sieć dodatku z drzewem kanałów (etap 12c B): przestrzenie jako grupy-pigułki, bez zapytań usług.
    view.tree = null;
    if (view.source && view.source.net) {
      const run = view.run;
      const tree = await invoke("channels_get", { account: view.source.account }).catch(() => []);
      if (run !== view.run) return;
      if (tree.length) {
        view.tree = tree;
        stop();
        status(tr("Kanały: {count}", { count: tree.filter((n) => n.kind === "channel" || n.kind === "forum").length }));
        return;
      }
    }
    view.service = "";
    view.rooms = [];
    view.folders = [];
    view.path = [];
    view.picked = null;
    view.queue = [];
    view.pending = new Set();
    view.total = 0;
    view.stage = "service";
    status("");
    render();
    setWait(0);
    try {
      await query("disco_info", view.source.host);
    } catch (e) {
      stop();
      notice(e);
    }
  }

  function setWait(pct) {
    $("#rv-wait").hidden = false;
    $("#rv-progress").value = pct;
    $("#rv-join").disabled = true;
    $("#rv-create").disabled = true;
    if (onPhone()) phoneBrowse.render();
  }

  /** Pokoje folderu `n` (null – początek usługi): lista od nowa. */
  function openFolder(n) {
    view.run += 1;
    view.rooms = [];
    view.folders = [];
    view.picked = null;
    view.queue = [];
    view.pending = new Set();
    view.total = 0;
    view.stage = "rooms";
    status("");
    render();
    setWait(0);
    query("disco_items", view.service, n).catch((e) => { stop(); notice(e); });
  }

  function enter(f) {
    view.path.push({ node: f.node, name: f.name });
    openFolder(f.node);
  }

  /** Folder wyżej; `false` – już na początku usługi. */
  function up() {
    if (!view.path.length) return false;
    view.path.pop();
    openFolder(node());
    return true;
  }

  function stop() {
    view.stage = "";
    view.queue = [];
    view.pending = new Set();
    $("#rv-wait").hidden = true;
    render();
  }

  function progress() {
    if (view.total) setWait(Math.round(((view.total - view.queue.length - view.pending.size) * 100) / view.total));
  }

  /** Kolejka disco#info – najwyżej IN_FLIGHT naraz. */
  /** Pozycja kolejki: adres albo { jid, node } (folder). */
  function pump() {
    while (view.queue.length && view.pending.size < IN_FLIGHT) {
      const q = view.queue.shift();
      const [jid, n] = typeof q === "string" ? [q, null] : [q.jid, q.node];
      view.pending.add(qkey(jid, n));
      const run = view.run;
      query("disco_info", jid, n).catch(() => { if (run === view.run) answered(jid, n); });
    }
  }

  function answered(jid, n = null) {
    view.pending.delete(qkey(jid, n));
    pump();
    progress();
    if (view.queue.length || view.pending.size) return;
    if (view.stage === "service" && !view.service) noService();
    else if (view.stage === "rooms") stop();
  }

  function noService() {
    stop();
    notice(view.source.remote
      ? tr("Wybrany serwer nie ma usługi pokoi rozmów (konferencji).")
      : tr("Serwer konta nie ma usługi pokoi rozmów."));
  }

  function serviceFound(jid) {
    view.service = jid;
    view.path = [];
    openFolder(null);
  }

  /** Usługa pokoi: tożsamość „conference”; na serwerze konta też możliwość MUC (nie bramka). */
  function isRoomService(p) {
    const ids = p.identities || [];
    const f = p.features || [];
    if (ids.some((i) => i.category === "conference")) return true;
    return !view.source.remote && f.includes(NS_MUC) && !f.includes("jabber:iq:gateway")
      && !ids.some((i) => i.category === "gateway");
  }

  listen("service-event", (p) => {
    if (!view.stage || !view.source || p.account !== view.source.account) return;
    const jid = low(p.jid);
    const pn = p.node || null;
    // Z węzłem: tylko pozycje bieżącego folderu i opisy folderów usługi.
    if (pn && !(view.stage === "rooms" && jid === low(view.service))) return;
    if (pn && p.type === "disco_info") {
      if (!view.pending.has(qkey(jid, pn))) return;
      const f = view.folders.find((x) => x.node === pn);
      const c = (p.extended || []).find(([k]) => k === F_COUNT);
      if (f && c) { f.count = Math.max(0, Number(c[1]) || 0); render(); }
      answered(p.jid, pn);
      return;
    }
    if (p.type === "disco_info") {
      if (view.stage === "service") {
        if (jid === low(view.source.host) && !view.pending.has(qkey(jid))) {
          // Odpowiedź samego serwera: usługa pokoi albo pytamy o jego usługi.
          if (isRoomService(p)) return serviceFound(p.jid);
          query("disco_items", view.source.host).catch((e) => { stop(); notice(e); });
          return;
        }
        if (!view.pending.has(qkey(jid))) return;
        if (!view.service && isRoomService(p)) return serviceFound(p.jid);
        answered(p.jid);
        return;
      }
      if (!view.pending.has(qkey(jid))) return;
      const r = view.rooms.find((x) => low(x.jid) === jid);
      if (r) {
        const f = p.features || [];
        r.persistent = f.includes("muc_persistent");
        r.password = f.includes("muc_passwordprotected");
        const occ = (p.extended || []).find(([k]) => k === "muc#roominfo_occupants");
        if (occ && occ[1] !== "") r.occupants = Math.max(0, Number(occ[1]) || 0);
        const grp = (p.extended || []).find(([k]) => k === F_GROUP);
        if (grp) r.group = grp[1];
        const id = (p.identities || [])[0];
        if (id && id.name && !r.name) r.name = id.name;
        render();
      }
      answered(p.jid);
    } else if (p.type === "disco_items") {
      if (view.stage === "service" && jid === low(view.source.host)) {
        view.queue = p.items.filter((i) => !i.node).map((i) => i.jid);
        view.total = view.queue.length;
        if (!view.total) return noService();
        pump();
      } else if (view.stage === "rooms" && jid === low(view.service) && pn === node()) {
        view.rooms = p.items.filter((i) => i.jid.includes("@")).map((i, order) => ({
          jid: i.jid, name: i.name, persistent: false, password: false, occupants: null, group: "", order,
        }));
        view.folders = p.items.filter((i) => i.node && low(i.jid) === jid)
          .map((i) => ({ node: i.node, name: i.name || i.node, count: null }));
        view.queue = [...view.folders.map((f) => ({ jid: view.service, node: f.node })), ...view.rooms.map((r) => r.jid)];
        view.total = view.queue.length;
        status(view.folders.length ? tr("Pozycji: {count}", { count: view.folders.length + view.rooms.length }) : tr("Pokoi: {count}", { count: view.rooms.length }));
        render();
        if (!view.total) return stop();
        pump();
      }
    } else if (p.type === "failed" && (p.query === "disco_items" || p.query === "disco_info")) {
      if (view.stage === "service" && jid === low(view.source.host) && !view.pending.has(qkey(jid))) {
        stop();
        notice(view.source.remote
          ? tr("Nie udało się połączyć z serwerem {host}, by pobrać listę pokoi rozmów ({reason}).", { host: view.source.host, reason: p.reason })
          : tr("Nie udało się pobrać listy usług serwera ({reason}).", { reason: p.reason }));
      } else if (view.stage === "rooms" && p.query === "disco_items" && jid === low(view.service) && !view.pending.size) {
        stop();
        notice(tr("Nie udało się pobrać listy pokoi ({reason}).", { reason: p.reason }));
      } else if (view.pending.has(qkey(jid, pn))) {
        answered(p.jid, pn);
      }
    }
  });

  // ---------------------------------------------------------------- lista pokoi

  /** Czytelniejsza nazwa: podkreślenia jako spacje, wielka pierwsza litera. */
  function normalizeName(n) {
    const t = n.replace(/_+/g, " ").trim();
    return t ? t[0].toLocaleUpperCase(I18n.language) + t.slice(1) : t;
  }

  const roomName = (r) => r.name || r.jid.split("@")[0];

  function visibleRooms() {
    const f = view.info ? view.info.filter : { all: true };
    const own = new Set((view.info ? view.info.own : []).map(low));
    return view.rooms
      .filter((r) => {
        if (f.all) return true;
        if (f.own && !own.has(low(r.jid))) return false;
        if (f.persistent && !r.persistent) return false;
        if (f.temporary && r.persistent) return false;
        if (f.no_empty && !(r.occupants > 0)) return false;
        return true;
      })
      // Sieć dodatku – kolejność sieci (np. kanały Discorda w kategoriach); XMPP – najliczniejsze.
      .sort((a, b) => (view.source && view.source.net ? a.order - b.order
        : (b.occupants || 0) - (a.occupants || 0) || roomName(a).localeCompare(roomName(b), I18n.language)));
  }

  /** Znaczek wiersza (miejsce `marks` szablonu skórki `room`). */
  const mark = (text, title, dim = false) => Hejka.node(html`<span class=${`rv-mark${dim ? " dim" : ""}`} title=${title}>${text}</span>`);

  /** Wiersz folderu (szablon `room`, klasa rv-folder): dotknięcie albo dwuklik – wejście. */
  function folderRow(f) {
    const el = Hejka.fragment("room", {
      values: { name: f.name, jid: f.node, occupants: f.count == null ? "" : String(f.count) },
      slots: { marks: [] },
      cls: `rv-folder${view.picked === `#${f.node}` ? " picked" : ""}`,
      data: { node: f.node },
      on: { click: () => pickFolder(f), open: () => enter(f) },
      actions: { join: () => enter(f) },
    });
    el.title = f.count == null ? f.name : tr("{name} – pozycji: {count}", { name: f.name, count: f.count });
    if (f.count == null) el.classList.add("rv-unknown");
    return el;
  }

  function pickFolder(f) {
    view.picked = `#${f.node}`;
    render();
    if (window.matchMedia("(pointer: coarse)").matches) enter(f);
  }

  /** Ścieżka folderów nad listą: „⬑” i nazwy. */
  function renderPath() {
    const bar = $("#rv-path");
    bar.hidden = !view.path.length;
    if (bar.hidden) return;
    draw(html`<button type="button" class="button" title=${tr("Folder wyżej (Backspace)")} @click=${up}>⬑</button>
      <span class="rv-crumbs">${view.path.map((x) => x.name).join(" › ")}</span>`, bar);
  }

  /**
   * Drzewo kanałów jak lista kontaktów (wzór: makieta „Czaty – serwery i pokoje”): przestrzeń – pigułka z −/+
   * i liczbą kanałów z nowymi, kategoria – nagłówek, kanał – wiersz ze szablonu `room` z żółtą plakietką
   * nieprzeczytanych albo czerwoną wzmianek, wątek – wcięty, głosowy – bez wejścia. Dotknięcie – wejście.
   */
  function renderTree() {
    const tree = view.tree;
    const kids = new Map();
    for (const n of tree) {
      const k = n.parent || "";
      if (!kids.has(k)) kids.set(k, []);
      kids.get(k).push(n);
    }
    const domain = view.source.host.replace(/^rooms\./, "");
    const jidOf = (n) => `${n.id}@rooms.${domain}`;
    const joined = new Set((view.info ? view.info.joined : []).map(low));
    const ICON = { channel: "#", forum: "💬", thread: "🧵", voice: "🔊" };
    const CLS = { channel: "rv-channel", forum: "rv-channel rv-forum", thread: "rv-thread", voice: "rv-voice" };
    const row = (n) => {
      const jid = jidOf(n);
      const el = Hejka.fragment("room", {
        values: { name: `${ICON[n.kind] || "#"} ${n.name}`, jid, occupants: "" },
        slots: { marks: [
          n.muted ? mark("🔕", tr("Wyciszony"), true) : null,
          joined.has(low(jid)) ? mark("●", tr("Jesteś w tym kanale"), true) : null,
          n.mentions ? Hejka.node(html`<span class="rv-badge mention" title=${tr("Wzmianki")}>@${n.mentions}</span>`)
            : n.unread && !n.muted ? Hejka.node(html`<span class="rv-badge" title=${tr("Nowe wiadomości")}>${n.unread}</span>`) : null,
        ] },
        cls: `${CLS[n.kind] || "rv-channel"}${view.picked === jid ? " picked" : ""}${n.muted ? " rv-muted" : ""}`,
        data: { jid },
        on: n.kind === "voice" ? {} : { click: () => pick(jid), open: () => join(jid),
          contextmenu: (ev) => roomMenu(ev, jid, n.name) },
        actions: n.kind === "voice" ? {} : { join: () => join(jid) },
      });
      if (!el.title) el.title = n.kind === "voice" ? tr("{name} – kanał głosowy", { name: n.name }) : n.name;
      return el;
    };
    const branch = (n) => [row(n), ...(kids.get(n.id) || []).filter((t) => t.kind === "thread").map(row)];
    const body = (list) => list.flatMap((n) => (n.kind === "category"
      ? [html`<li class="rv-group">${n.name}</li>`, ...(kids.get(n.id) || []).flatMap(branch)]
      : n.kind === "space" || n.kind === "folder" ? [] : branch(n)));
    const fresh = (n) => (kids.get(n.id) || []).reduce((t, x) => t + (x.kind !== "category" && (x.unread && !x.muted || x.mentions) ? 1 : 0) + fresh(x), 0);
    const roots = kids.get("") || [];
    const out = body(roots);
    // Przestrzenie na początku i w folderach (od 0.9.14) – folder jako nagłówek nad swoimi.
    const spaceRoots = roots.flatMap((n) => (n.kind === "folder"
      ? [n, ...(kids.get(n.id) || []).filter((x) => x.kind === "space")] : n.kind === "space" ? [n] : []));
    for (const sp of spaceRoots) {
      if (sp.kind === "folder") {
        out.push(html`<li class="rv-group rv-folder">📁 ${sp.name}</li>`);
        continue;
      }
      const folded = !view.opened.has(sp.id);
      const all = (kids.get(sp.id) || []).reduce((t, x) => t + (x.kind === "category" ? (kids.get(x.id) || []).length : 1), 0);
      const k = fresh(sp);
      const fold = () => { if (folded) view.opened.add(sp.id); else view.opened.delete(sp.id); render(); };
      out.push(html`<li class=${classMap({ "rv-space": true, folded })} role="button" tabindex="0" aria-expanded=${String(!folded)}
        @click=${fold}><span class="rv-fold" aria-hidden="true">${folded ? "+" : "−"}</span><span class="rv-space-name">${
        sp.name}</span><span class="rv-count">${k ? `(${k}/${all})` : `(${all})`}</span></li>`);
      if (!folded) out.push(...body(kids.get(sp.id) || []));
    }
    draw(out, $("#rv-rooms"));
    $("#rv-path").hidden = true;
    $("#rv-join").textContent = tr("Dołącz");
    $("#rv-join").disabled = !view.picked;
    $("#rv-create").disabled = true;
  }

  function render() {
    if (onPhone()) return phoneBrowse.render();
    if (view.tree && view.source) return renderTree();
    const f = view.info ? view.info.filter : {};
    const joined = new Set((view.info ? view.info.joined : []).map(low));
    const list = visibleRooms();
    renderPath();
    const folders = view.folders.map(folderRow);
    let group = null;
    draw([...folders, ...list.flatMap((r) => {
      // Nagłówek kategorii (sieć dodatku: `x-hejka#group`) przed pierwszym pokojem kategorii.
      const head = r.group && r.group !== group ? html`<li class="rv-group">${r.group}</li>` : null;
      group = r.group || group;
      const name = f.normalize ? normalizeName(roomName(r)) : roomName(r);
      // Ze szablonu skórki `room`; znaczki tworzy program.
      const el = Hejka.fragment("room", {
        values: { name, jid: r.jid,
          occupants: r.occupants == null ? (view.source && view.source.net ? "" : "?") : String(r.occupants) },
        slots: {
          marks: [
            r.password ? mark("🔒", tr("Pokój chroniony hasłem")) : null,
            joined.has(low(r.jid)) ? mark("●", tr("Jesteś w tym pokoju"), true) : null,
            // Sieć dodatku: pokoje sieci (kanały) – bez podziału na stałe i tymczasowe.
            view.source && view.source.net ? null : r.persistent ? mark(tr("stały"), tr("Pokój stały"), true)
              : mark(tr("tymcz."), tr("Pokój tymczasowy"), true),
          ],
        },
        cls: view.picked === r.jid ? "picked" : "",
        data: { jid: r.jid },
        on: { click: () => pick(r.jid), open: () => join(r.jid), contextmenu: (ev) => roomMenu(ev, r.jid, name) },
        actions: { join: () => join(r.jid) },
      });
      if (!el.title) el.title = r.jid;
      if (r.occupants == null && view.source && view.source.net) el.classList.add("rv-unknown");
      return head ? [head, el] : [el];
    })], $("#rv-rooms"));
    const folder = view.folders.find((f) => `#${f.node}` === view.picked);
    $("#rv-join").textContent = folder ? tr("Otwórz") : tr("Dołącz");
    $("#rv-join").disabled = !!view.stage || !(folder || list.some((r) => r.jid === view.picked));
    // Sieć dodatku – pokoje zakłada się z kontaktów (okno rozmowy), nie z listy.
    $("#rv-create").disabled = !!view.stage || !view.service || !!(view.source && view.source.net);
  }

  /** Menu pokoju albo kanału z listy (prawy przycisk, przytrzymanie). */
  function roomMenu(ev, jid, name) {
    ev.preventDefault();
    // Pokój spoza kont (serwer wpisany ręcznie) nie ma konta, do którego należałoby przypięcie.
    const { account, net } = view.source || {};
    // Pokoje sieci bez drzewa kanałów (np. konferencje) otwiera tylko zaproszenie.
    const keep = account && (!net || view.tree || HejkaFlags.shares({ jid }, "pin"));
    popup([
      { label: tr("Dołącz"), bold: true, action: () => join(jid) },
      keep ? HejkaPinned.item({ account, jid, room: true, name }) : undefined,
      ...(account ? HejkaFlags.items({ account, jid }) : []),
    ].filter(Boolean), ev.clientX, ev.clientY, { head: { name, sub: jid, desc: "" } });
  }

  function pick(jid) {
    view.picked = jid;
    render();
    // Ekran dotykowy: dotknięcie pokoju dołącza do niego (jak dotknięcie kontaktu).
    if (window.matchMedia("(pointer: coarse)").matches) join(jid);
  }

  function join(jid) {
    if (!jid || !view.source) return;
    const folder = view.folders.find((f) => `#${f.node}` === jid);
    if (folder) return enter(folder);
    // Sieć dodatku: wejście od razu (pseudonim nadaje sieć), okno rozmowy otworzy `room-joined`.
    if (view.source.net) {
      invoke("room_join", { account: view.source.account, room: jid, nick: "Hejka", password: null, history: false })
        .catch(notice);
      return;
    }
    invoke("open_room_join", { target: { account: view.source.account, room: jid, password: "" } }).catch(notice);
  }

  // ---------------------------------------------------------------- ustawienia (filtr)

  async function setFilter(action) {
    try {
      view.info.filter = await invoke("room_filter_set", { action });
      render();
    } catch (e) {
      notice(e);
    }
  }

  function filterMenu(ev, editServers) {
    ev.stopPropagation();
    if (!view.info) return;
    const f = view.info.filter;
    const r = ev.currentTarget.getBoundingClientRect();
    popup([
      { label: tr("Filtr pokoi"), sub: [
        { label: tr("Wszystkie pokoje"), checked: f.all, action: () => setFilter("all") },
        null,
        { label: tr("Własne"), checked: f.own, action: () => setFilter("own") },
        null,
        { label: tr("Stałe"), checked: f.persistent, action: () => setFilter("persistent") },
        { label: tr("Tymczasowe"), checked: f.temporary, action: () => setFilter("temporary") },
        null,
        { label: tr("Nie pokazuj pustych"), checked: f.no_empty, action: () => setFilter("no_empty") },
      ] },
      { label: tr("Normalizuj nazwy"), checked: f.normalize, action: () => setFilter("normalize") },
      null,
      { label: onPhone() ? tr("Serwery rozmów…") : tr("Edycja serwerów rozmów…"), icon: "services", action: editServers },
    ], r.left, r.bottom + 2);
  }
  $("#rv-settings").addEventListener("click", (ev) => filterMenu(ev, openEditor));

  // ---------------------------------------------------------------- edycja serwerów

  const editor = { servers: [], picked: -1 };

  function renderServers() {
    draw(editor.servers.map((s, i) => html`<li class=${i === editor.picked ? "picked" : nothing}
      @click=${() => pickServer(i)}><b>${s.name || tr("(bez nazwy)")}</b><span class="dim"> – ${s.host || "?"}</span><span
      class="dim"> (${s.account || tr("dowolne konto")})</span></li>`), $("#servers"));
    $("#server-remove").disabled = editor.picked < 0;
    $("#server-edit").disabled = editor.picked < 0;
  }

  function pickServer(i) {
    editor.picked = i;
    const s = editor.servers[i] || { name: "", host: "", account: "" };
    $("#server-name").value = s.name;
    $("#server-host").value = s.host;
    $("#server-account").value = s.account;
    renderServers();
  }

  async function openEditor() {
    try {
      const v = await invoke("chat_servers_get");
      editor.servers = v.servers.map((s) => ({ ...s }));
      draw(html`<option value="">${tr("Dowolne konto (domyślnie)")}</option>${v.accounts.map((a) => html`<option value=${a}>${a}</option>`)}`,
        $("#server-account"));
      pickServer(editor.servers.length ? 0 : -1);
      $("#servers-dialog").showModal();
    } catch (e) {
      notice(e);
    }
  }

  for (const [id, key] of [["#server-name", "name"], ["#server-host", "host"], ["#server-account", "account"]]) {
    $(id).addEventListener(id === "#server-account" ? "change" : "input", () => {
      if (editor.picked < 0) return;
      editor.servers[editor.picked][key] = $(id).value;
      renderServers();
    });
  }
  $("#server-add").addEventListener("click", () => {
    editor.servers.push({ name: tr("Serwer rozmów"), host: "", account: "" });
    pickServer(editor.servers.length - 1);
    $("#server-host").focus();
  });
  $("#server-remove").addEventListener("click", () => {
    if (editor.picked < 0) return;
    editor.servers.splice(editor.picked, 1);
    pickServer(Math.min(editor.picked, editor.servers.length - 1));
  });
  $("#servers-cancel").addEventListener("click", () => $("#servers-dialog").close());
  $("#servers-form").addEventListener("submit", async (ev) => {
    ev.preventDefault();
    try {
      await invoke("chat_servers_save", { servers: editor.servers });
      $("#servers-dialog").close();
    } catch (e) {
      // Błąd: [indeks, komunikat] – zaznaczony zostaje błędny serwer.
      if (Array.isArray(e)) {
        if (e[0] < editor.servers.length) pickServer(e[0]);
        notice(e[1]);
      } else {
        notice(e);
      }
    }
  });

  // ---------------------------------------------------------------- przyciski i zdarzenia

  document.querySelectorAll("#tabs [data-tab]").forEach((b) => b.addEventListener("click", () => {
    if (b.dataset.tab === "rooms") show();
    else hide(b.dataset.tab);
  }));
  $("#rv-back").addEventListener("click", () => hide());
  $("#rv-source").addEventListener("change", browse);
  $("#rv-refresh").addEventListener("click", async () => {
    try {
      await loadSources(false);
      if (view.info.sources.length) browse();
      else notice(tr("Połącz się z serwerem."));
    } catch (e) {
      notice(e);
    }
  });
  $("#rv-join").addEventListener("click", () => join(view.picked));
  function createRoom() {
    if (view.service) {
      invoke("open_room_create", { target: { account: view.source.account, server: view.service } }).catch(notice);
    }
  }
  $("#rv-create").addEventListener("click", createRoom);
  $("#rv-rooms").addEventListener("keydown", (ev) => {
    if (ev.key === "Enter") join(view.picked);
    else if (ev.key === "Backspace" && !up()) hide();
  });
  // Faza przechwytywania: Escape zamyka najpierw menu, arkusz i okno dialogowe, dopiero potem widok.
  window.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape" && shown() && !document.querySelector("dialog[open], .popup.root, .menu.open, .sheet-layer, .m-layer")) hide();
  }, true);

  listen("chat-servers-changed", () => { if (shown()) loadSources(true).catch(notice); });
  // Nowe drzewo kanałów konta oglądanej sieci (nieprzeczytane, wzmianki) – lista od nowa.
  listen("channels-changed", (account) => {
    if (shown() && view.source && view.source.net && view.source.account === Number(account)) browse();
  });
  // Wejście do pokoju albo wyjście: „Moje” od nowa, w „Przeglądaj” sam znak otwartego pokoju.
  listen("open-rooms-changed", async () => {
    if (!shown()) return;
    if (mine && mine.on()) return mine.load();
    if (!view.info) return;
    const info = await invoke("room_list_info").catch(() => null);
    if (!info || !view.info) return;
    view.info.joined = info.joined;
    render();
  });
  // Połączenie konta zmienia listę serwerów – wczytujemy ponownie tylko przy zmianie tej listy.
  listen("accounts-changed", async () => {
    if (!shown() || !view.info) return;
    try {
      const info = await invoke("room_list_info");
      view.info.own = info.own;
      view.info.joined = info.joined;
      view.info.filter = info.filter;
      if (JSON.stringify(info.sources) !== JSON.stringify(view.info.sources)) await loadSources(false);
      else render();
    } catch (e) {
      notice(e);
    }
  });

  // Zmiana skórki – wiersze pokoi od nowa ze szablonu `room`.
  Hejka.onTemplates(() => { if (shown() && view.info) render(); });

  // ---------------------------------------------------------------- telefon: „Moje | Przeglądaj” (etap 12d R6)
  // Tylko nowy interfejs (`touch-modern`). „Moje” – pokoje, w których jesteś, i ostatnie rozmowy (K2: dotknięcie
  // otwiera, „⋮” – Opuść pokój / Usuń z ostatnich); „Przeglądaj” – pokoje serwera albo sieci dodatku
  // (`browsePhone`: ta sama logika, własny widok). Wybrana zakładka – tylko w pamięci strony (na czas działania programu).
  /** Zakładka „Moje” – {on(), load()}; null poza nowym interfejsem. */
  let mine = null;
  Hejka.m.whenActive(() => {
    const M = Hejka.m;
    /** Liczba nieprzeczytanych jak w Powiadomieniach; „•” – nowe bez licznika. */
    const badgeOf = (c) => (c.unread ? (c.unread > 999 ? "999+" : String(c.unread)) : c.fresh ? "•" : "");
    let mode = "mine";
    let browsed = false; // „Przeglądaj” już wczytane w tym pokazaniu widoku
    const tabs = Hejka.node(html`<div id="rv-tabs" class="ev-filter" role="tablist" aria-label=${tr("Czaty")}>${
      [["mine", tr("Moje")], ["browse", tr("Przeglądaj")]].map(([k, label]) => html`<button type="button" class="button" role="tab"
        data-rv-tab=${k} @click=${() => setMode(k)}>${label}</button>`)}</div>`);
    const head = (text) => Hejka.node(html`<h2 class="m-section">${text}</h2>`);
    // Rozmowa prywatna z pokoju i konferencja sieci bez drzewa kanałów – nie ma do czego wracać.
    const goneNet = (jid) => { const p = Hejka.roomProtocolOf(jid); return p && !Hejka.hasFeature(p, "channels") && !HejkaFlags.shares({ jid }, "pin"); };
    const pinItems = (r, room) => (r.jid.includes("/") || goneNet(r.jid) ? [] : [HejkaPinned.item({ account: r.account, jid: r.jid, room, name: r.name })])
      .concat(HejkaFlags.items(r));
    const roomsHead = head(tr("Pokoje"));
    const rooms = M.list({ label: tr("Pokoje"), row: (r) => ({ title: r.name, sub: r.sub, icon: "rooms", room: true, badge: badgeOf(r), cls: r.unread || r.fresh ? "m-row-unread" : "",
      open: () => invoke("recent_open", { account: r.account, jid: r.jid, room: true }).catch(notice),
      menu: () => [...pinItems(r, true), { label: tr("Opuść pokój"), icon: "delete", danger: true,
        action: () => { invoke("chat_close", { account: r.account, jid: r.jid, draft: null }); setTimeout(load, 300); } }] }) });
    const chatsHead = head(tr("Ostatnie rozmowy"));
    const chats = M.list({ label: tr("Ostatnie rozmowy"), row: (c) => ({ title: c.name, badge: badgeOf(c), room: true,
      sub: c.preview || c.jid, avatar: c.kind === "room" ? null : c.jid, icon: "rooms",
      cls: c.unread || c.fresh ? "m-row-unread" : "",
      open: () => invoke("recent_open", { account: c.account, jid: c.jid, room: c.kind === "room" }).catch(notice),
      menu: () => [...pinItems(c, c.kind === "room"), c.unread || c.fresh
        ? { label: tr("Oznacz jako przeczytane"), action: () => invoke("unread_mark_read", { account: c.account, jid: c.jid }).catch(notice) }
        : { label: tr("Oznacz jako nieprzeczytane"), action: () => invoke("unread_mark_unread", { account: c.account, jid: c.jid }).catch(notice) },
        { label: tr("Usuń z ostatnich"), icon: "delete",
        action: () => invoke("recent_remove", { account: c.account, jid: c.jid }).catch(notice) }] }) });
    const empty = M.list({ label: tr("Moje czaty"), row: (r) => r, empty: { text: tr("Nie jesteś w żadnym pokoju i nie masz ostatnich rozmów. Pokoje serwera i sieci dodatków znajdziesz w „Przeglądaj”."),
      action: { label: tr("Przeglądaj pokoje"), run: () => setMode("browse") } } });
    const box = Hejka.node(html`<div id="rv-mine" class="rv-mine">${roomsHead}${rooms.el}${chatsHead}${chats.el}${empty.el}</div>`);
    const browser = browsePhone(M);
    $("#rooms-view").prepend(tabs, box, browser.el);

    function setMode(k) {
      mode = k;
      for (const b of tabs.children) {
        const on = b.dataset.rvTab === k;
        b.classList.toggle("active", on);
        b.setAttribute("aria-selected", String(on));
      }
      box.hidden = k !== "mine";
      browser.el.hidden = k === "mine";
      if (!shown()) return;
      if (k === "mine") { view.opened.clear(); stop(); load(); }
      else if (!browsed) { browsed = true; loadSources(true).catch(notice); }
    }
    let seq = 0;
    async function load() {
      const n = ++seq;
      const [info, recent] = await Promise.all([invoke("room_list_info").catch(() => null),
        invoke("recent_list").catch(() => [])]);
      if (n !== seq) return;
      // Ukryte pokoje – w „Ukryte rozmowy” widoku „Powiadomienia”.
      const joined = info ? info.rooms.filter((r) => !HejkaFlags.archived(r)) : [];
      const key = (x) => `${x.account}|${low(x.jid)}`;
      const inRooms = new Set(joined.map(key));
      const many = new Set(joined.map((r) => r.account)).size > 1;
      // Pokój z ostatnich rozmów – podtytuł z początkiem ostatniej wiadomości.
      const last = new Map(recent.map((c) => [key(c), c]));
      rooms.update(joined.map((r) => {
        const c = last.get(key(r));
        const acc = c && c.account_name && many ? Hejka.accountName(c.account_name) : "";
        return { ...r, unread: c ? c.unread : 0, fresh: !!(c && c.fresh), sub: [c ? c.preview : "", acc].filter(Boolean).join(" · ") || r.jid };
      }));
      const rest = recent.filter((c) => !inRooms.has(key(c)));
      chats.update(rest);
      roomsHead.hidden = rooms.el.hidden = !joined.length;
      chatsHead.hidden = chats.el.hidden = !rest.length;
      empty.el.hidden = joined.length > 0 || rest.length > 0;
      empty.update([]);
    }
    mine = { on: () => mode === "mine", load };
    // Widok pokazany na „Przeglądaj” – serwer wczytuje `show()`; schowany – następne „Przeglądaj” wczyta od nowa.
    const observer = new MutationObserver(() => {
      if (!shown()) browsed = false;
      else if (mode === "browse") browsed = true; // `show()` wczytuje serwer sam
    });
    observer.observe($("#rooms-view"), { attributes: true, attributeFilter: ["hidden"] });
    listen("recent-changed", () => { if (shown() && mode === "mine") load(); });
    document.addEventListener("hejka-chat-flags", () => { if (shown() && mode === "mine") load(); });
    listen("accounts-changed", () => { if (shown() && mode === "mine") load(); });
    setMode("mine");
  });

  /**
   * „Przeglądaj” na telefonie: serwer albo sieć (arkusz wyboru), pole szukania, ścieżka folderu, postęp i lista K2
   * – pokoje, foldery, a w sieci z drzewem kanałów przestrzenie, kategorie i kanały. Zwraca {el}.
   */
  function browsePhone(M) {
    const st = { text: "", limit: MAX_ROWS, timer: 0 };
    const matches = (...words) => !st.text || words.some((w) => low(w).includes(low(st.text)));
    const ICONS = { channel: "#", forum: "💬", thread: "↳", voice: "🔊" };
    const openRoom = (jid) => (roomOpen(jid) && !view.source.net
      ? invoke("recent_open", { account: view.source.account, jid, room: true }).catch(notice) : join(jid));
    const roomOpen = (jid) => (view.info ? view.info.joined : []).some((j) => low(j) === low(jid));
    const pin = (jid, name) => {
      const { account, net } = view.source;
      return account && (!net || view.tree || HejkaFlags.shares({ jid }, "pin")) ? HejkaPinned.item({ account, jid, room: true, name }) : undefined;
    };
    const roomItem = (jid, name, more) => ({ title: name, room: true, icon: "rooms", open: () => openRoom(jid),
      head: { name, sub: jid, desc: "" },
      menu: () => [{ label: roomOpen(jid) ? tr("Otwórz") : tr("Dołącz"), icon: "rooms", bold: true, action: () => openRoom(jid) },
        pin(jid, name), ...(view.source.account ? HejkaFlags.items({ account: view.source.account, jid }) : [])].filter(Boolean), ...more });

    /** Pokoje usługi: foldery, potem pokoje według filtra, z nagłówkami kategorii. */
    function serviceRows() {
      const f = view.info.filter;
      const out = view.folders.filter((x) => matches(x.name)).map((x) => ({ title: x.name, glyph: "📁", room: true,
        sub: x.count == null ? "" : trn(x.count, "{n} pozycja", "{n} pozycje", "{n} pozycji"),
        open: () => { clearSearch(); enter(x); } }));
      let group = "";
      for (const r of visibleRooms()) {
        let name = f.normalize ? normalizeName(roomName(r)) : roomName(r);
        // Niektóre serwery dopisują liczbę osób do nazwy – jest już pod nazwą.
        const tail = ` (${r.occupants})`;
        if (r.occupants != null && name.endsWith(tail) && name.length > tail.length) name = name.slice(0, -tail.length);
        if (!matches(name, r.jid)) continue;
        if (r.group && r.group !== group) out.push({ section: r.group });
        group = r.group || group;
        out.push(roomItem(r.jid, name, { sub: [
          roomOpen(r.jid) ? tr("jesteś w pokoju") : "",
          r.occupants == null ? "" : trn(r.occupants, "{n} osoba", "{n} osoby", "{n} osób"),
          r.password ? tr("na hasło") : "",
          view.source.net || r.persistent ? "" : tr("tymczasowy"),
        ].filter(Boolean).join(" · ") || r.jid }));
      }
      return out;
    }

    /** Drzewo kanałów sieci: przestrzeń – zwijany nagłówek, kategoria – nagłówek, kanał i wątek – wiersze. */
    function treeRows() {
      const kids = new Map();
      for (const n of view.tree) {
        const k = n.parent || "";
        if (!kids.has(k)) kids.set(k, []);
        kids.get(k).push(n);
      }
      const of = (id) => kids.get(id) || [];
      const domain = view.source.host.replace(/^rooms\./, "");
      const row = (n) => {
        const jid = `${n.id}@rooms.${domain}`;
        const more = { glyph: ICONS[n.kind] || "#", icon: null, cls: [n.unread && !n.muted || n.mentions ? "m-row-unread" : "",
          n.muted ? "m-row-muted" : "", n.kind === "thread" ? "m-row-thread" : ""].filter(Boolean).join(" "),
        sub: [roomOpen(jid) ? tr("otwarty") : "", n.muted ? tr("wyciszony") : ""].filter(Boolean).join(" · "),
        badge: n.mentions ? `@${n.mentions}` : n.unread && !n.muted ? String(n.unread) : "",
        badgeTitle: n.mentions ? tr("Wzmianki") : tr("Nowe wiadomości") };
        if (n.kind !== "voice") return roomItem(jid, n.name, more);
        return { title: n.name, room: true, ...more, sub: tr("kanał głosowy"), disabled: true };
      };
      const branch = (n) => [n, ...of(n.id).filter((t) => t.kind === "thread")].filter((x) => matches(x.name)).map(row);
      const body = (list) => list.flatMap((n) => {
        if (n.kind === "space" || n.kind === "folder") return [];
        if (n.kind !== "category") return branch(n);
        const inside = of(n.id).flatMap(branch);
        return inside.length ? [{ section: n.name }, ...inside] : [];
      });
      const fresh = (n) => of(n.id).reduce((t, x) => t + (x.kind !== "category" && (x.unread && !x.muted || x.mentions) ? 1 : 0) + fresh(x), 0);
      const roots = of("");
      const out = body(roots);
      const spaces = roots.flatMap((n) => (n.kind === "folder" ? of(n.id).filter((x) => x.kind === "space") : n.kind === "space" ? [n] : []));
      for (const sp of spaces) {
        const inside = body(of(sp.id));
        if (st.text && !inside.length) continue;
        const folded = !st.text && !view.opened.has(sp.id);
        const n = fresh(sp);
        out.push({ section: sp.name, cls: "rv-m-space", folded, count: n ? tr("{n} z nowymi", { n }) : "",
          open: () => { if (view.opened.has(sp.id)) view.opened.delete(sp.id); else view.opened.add(sp.id); render(); } });
        if (!folded) out.push(...inside);
      }
      return out;
    }

    const list = M.list({ label: tr("Pokoje"), row: (x) => x });
    const clearSearch = () => { st.text = ""; st.limit = MAX_ROWS; };
    const search = (ev) => { st.text = ev.currentTarget.value.trim(); st.limit = MAX_ROWS; drawPhone(); };
    const refresh = () => $("#rv-refresh").click();
    const create = M.primary({ label: tr("Utwórz pokój"), icon: "room-add", run: createRoom });

    /** Wybór serwera albo sieci: arkusz z podziałem jak w liście na komputerze. */
    function pickSource(ev) {
      ev.stopPropagation();
      const go = (i) => { $("#rv-source").value = String(i); clearSearch(); browse(); };
      const all = view.info.sources.map((s, i) => [s, i]);
      const item = ([s, i]) => ({ label: s.label, checked: s === view.source, action: () => go(i) });
      const nets = all.filter(([s]) => s.net).map(item);
      const b = ev.currentTarget.getBoundingClientRect();
      popup([...all.filter(([s]) => !s.net).map(item), null, ...nets, null,
        { label: tr("Serwery rozmów…"), icon: "services", action: () => editServersPhone(M) }], b.left, b.bottom);
    }

    const el = Hejka.node(html`<div id="rv-browse" class="rv-browse" hidden></div>`);
    const head = Hejka.node(html`<div class="rv-m-head"></div>`);
    const body = Hejka.node(html`<div class="rv-m-body"></div>`);
    const note = Hejka.node(html`<p class="rv-m-note"></p>`);
    body.append(list.el, note);
    el.append(head, body, create);

    function drawPhone() {
      const online = !!(view.info && view.info.sources.length);
      const src = online ? view.source : null;
      const busy = !!view.stage;
      const done = view.total ? Math.round(((view.total - view.queue.length - view.pending.size) * 100) / view.total) : 0;
      draw(html`${src ? html`<div class="rv-m-source"><button type="button" class="rv-m-pick" @click=${pickSource}
          aria-haspopup="true" aria-label=${tr("Serwer albo sieć: {name}", { name: src.label })}><span class="rv-m-label">${src.label}</span><span
          aria-hidden="true">▾</span></button>
        <button type="button" class="m-bar-action" data-icon="refresh" title=${tr("Odśwież")} aria-label=${tr("Odśwież")} @click=${refresh}></button>
        <button type="button" class="m-bar-action" data-icon="settings" title=${tr("Filtr pokoi")} aria-label=${tr("Filtr pokoi")} ?hidden=${!!view.tree}
          @click=${(ev) => filterMenu(ev, () => editServersPhone(M))}></button></div>
        <input type="search" class="m-pick-field" .value=${Lit.live(st.text)} maxlength="256" autocomplete="off" autocapitalize="off" spellcheck="false"
          placeholder=${view.tree ? tr("Szukaj kanału") : tr("Szukaj pokoju")} aria-label=${view.tree ? tr("Szukaj kanału") : tr("Szukaj pokoju")} @input=${search}>
        ${view.path.length ? html`<button type="button" class="rv-m-path" @click=${() => { clearSearch(); up(); }}><span aria-hidden="true">‹</span>
          <span class="rv-m-label">${view.path.map((x) => x.name).join(" › ")}</span></button>` : nothing}` : nothing}
        ${busy ? html`<progress class="rv-m-progress" max="100" .value=${done} aria-label=${tr("Wczytywanie pokoi rozmów…")}></progress>` : nothing}`, head);
      const rows = src ? (view.tree ? treeRows() : serviceRows()) : [];
      const more = rows.length - st.limit;
      list.update(more > 0 ? [...rows.slice(0, st.limit), { title: tr("Pokaż więcej"), glyph: "…",
        sub: trn(more, "jeszcze {n} pozycja", "jeszcze {n} pozycje", "jeszcze {n} pozycji"), open: () => { st.limit += MAX_ROWS; drawPhone(); } }] : rows);
      list.el.hidden = !rows.length;
      note.hidden = rows.length > 0;
      note.textContent = !view.info ? "" : !src ? tr("Połącz się z serwerem, aby przeglądać pokoje.")
        : busy ? tr("Wczytywanie pokoi rozmów…") : st.text ? tr("Nic nie pasuje do „{text}”.", { text: st.text })
          : view.tree ? tr("Ta sieć nie ma kanałów.") : view.service ? tr("Brak pokoi do pokazania. Sprawdź filtr albo utwórz własny pokój.")
            : tr("Ten serwer nie ma pokoi rozmów. Wybierz inny u góry.");
      create.hidden = busy || !src || !!src.net || !view.service;
    }
    // Odpowiedzi serwera przychodzą seriami (jedna na pokój) – najwyżej jedno rysowanie co 100 ms.
    phoneBrowse = { render: () => { st.timer ||= setTimeout(() => { st.timer = 0; drawPhone(); }, 100); } };
    return { el };
  }

  /** Serwery rozmów na telefonie: warstwa z listą, formularz K4, zapis od razu (na komputerze – `servers-dialog`). */
  async function editServersPhone(M) {
    let servers = [];
    let accounts = [];
    const load = async () => {
      const v = await invoke("chat_servers_get");
      servers = v.servers;
      accounts = v.accounts;
      list.update(servers);
    };
    const save = async (next) => {
      try {
        await invoke("chat_servers_save", { servers: next });
        await load();
        return true;
      } catch (e) {
        M.snackbar(String(Array.isArray(e) ? e[1] : e)); // błąd: [indeks, komunikat]
        return false;
      }
    };
    async function edit(old) {
      const v = await M.form({ title: old ? tr("Edytuj serwer") : tr("Dodaj serwer"), ok: tr("Zapisz"), fields: [
        { name: "host", label: tr("Serwer (host)"), value: old ? old.host : "", max: 255, placeholder: tr("np. jabber.example.org") },
        { name: "name", label: tr("Nazwa wyświetlana"), value: old ? old.name : "", max: 64, placeholder: tr("np. Serwer znajomego") },
        { name: "account", label: tr("Preferowane konto"), type: "select", value: old ? old.account : "",
          options: [["", tr("Dowolne konto (domyślnie)")], ...accounts.map((a) => [a, a])] },
      ], validate: (x) => (x.host.trim() ? null : tr("Podaj adres serwera")) });
      if (!v) return;
      const host = v.host.trim();
      const entry = { name: v.name.trim() || host, host, account: v.account };
      await save(old ? servers.map((s) => (s === old ? entry : s)) : [...servers, entry]);
    }
    async function remove(s) {
      const before = servers;
      if (await save(servers.filter((x) => x !== s))) {
        M.snackbar(tr("Usunięto serwer: {name}", { name: s.name || s.host }), { action: { label: tr("Cofnij"), run: () => save(before) } });
      }
    }
    const list = M.list({ label: tr("Serwery rozmów"), empty: { text: tr("Nie dodano innych serwerów.") },
      row: (s) => ({ title: s.name || s.host, icon: "services", sub: [s.host, s.account].filter(Boolean).join(" · "), open: () => edit(s),
        menu: () => [{ label: tr("Edytuj…"), action: () => edit(s) },
          { label: tr("Usuń"), icon: "delete", danger: true, action: () => remove(s) }] }) });
    try {
      await load();
    } catch (e) {
      notice(e);
      return;
    }
    M.layer({ title: tr("Serwery rozmów"), cls: "rv-servers", parts: [
      Hejka.node(html`<p class="rv-m-note">${tr("Serwery Twoich połączonych kont są na liście zawsze. Tutaj dodasz inne.")}</p>`),
      list.el, M.primary({ label: tr("Dodaj serwer"), run: () => edit(null) })] });
  }

  /** Dla main.js: menu „Czaty”, systemowe Wstecz. */
  window.HejkaRooms = { show, hide, shown, up: () => shown() && !(mine && mine.on() && Hejka.m.active()) && up() };
})();
