// Host wtyczek w oknie listy (okno istnieje przez cały czas działania programu, także na Androidzie).
// Każda wtyczka działa w osobnym Web Workerze z adresu blob: – bez DOM i bez mostu Tauri; Worker
// z blob: dziedziczy CSP okna (bez sieci, bez eval). Wiadomości od wtyczki są obce: okno sprawdza
// wersję API, rozmiar i częstotliwość, a akcje przekazuje do rdzenia (plugin_action), który
// sprawdza uprawnienia i dopiero wykonuje. Zawieszona wtyczka (brak odpowiedzi na ping) jest
// zatrzymywana (terminate) i wyłączana. Protokół – Hejka-IM-SDK/docs/WTYCZKI.md.
"use strict";

const HejkaPlugins = (() => {
  const { invoke, listen, notice } = Hejka;
  const API = 3;
  const PING_EVERY = 3000; // ms między pingami
  const PONG_TIMEOUT = 8000; // brak odpowiedzi tak długo – wtyczka zawieszona
  const START_TIMEOUT = 10000; // pierwszy pong (koniec wykonania skryptu) najpóźniej po tym czasie
  const MAX_MESSAGE = 64 * 1024; // największa wiadomość od wtyczki (JSON)
  const MAX_WINDOW_MESSAGE = 4 * 1024 * 1024; // okna i widoki (od 0.9.20) – z obrazkami; jak w rdzeniu
  const WINDOW_ACTIONS = new Set(["dialog", "dialog-close", "view-open", "view-patch", "view-close"]);
  const MAX_PER_SECOND = 50; // więcej wiadomości na sekundę – zalew, wtyczka zatrzymana

  /** @type {Map<string, any>} */
  const workers = new Map();
  /** Wtyczki z włączonym podglądem („Debugowanie”) – także po ponownym uruchomieniu Workera. */
  const debugged = new Set();
  let commands = [];
  let safeShown = false;

  // Kod wykonywany w Workerze przed skryptem wtyczki: obiekt `hejka` (zdarzenia i akcje) oraz
  // usunięcie dostępu do sieci i zagnieżdżonych Workerów. To tylko druga warstwa – pierwszą jest
  // CSP odziedziczone przez Worker z blob: (docs/ANALIZA.md, „Wtyczki”).
  function prelude() {
    "use strict";
    const post = self.postMessage.bind(self);
    const API = 3;
    const blocked = ["fetch", "XMLHttpRequest", "WebSocket", "EventSource", "importScripts", "Worker",
      "SharedWorker", "BroadcastChannel", "indexedDB", "caches", "WebTransport", "RTCPeerConnection",
      "webkitRTCPeerConnection", "FileReaderSync", "Request", "Response", "Headers", "Notification",
      "navigator"];
    for (let o = self; o && o !== Object.prototype; o = Object.getPrototypeOf(o)) {
      for (const name of blocked) {
        try {
          if (Object.prototype.hasOwnProperty.call(o, name)) delete o[name];
        } catch (_) { /* nieusuwalne – zostaje zasłonięte niżej */ }
      }
    }
    for (const name of blocked) {
      try {
        Object.defineProperty(self, name, { value: undefined, writable: false, configurable: false });
      } catch (_) { /* już niedostępne */ }
    }
    const handlers = new Map();
    const hooks = new Map();
    const filters = { send: [], display: [], status: [] };
    const pending = new Map();
    let seq = 0;
    const settings = {};
    const info = {};
    let catalog = null;
    let plural = null;
    // Podgląd („Debugowanie” na stronie wtyczki): `console.*` i pełne błędy idą do programu tylko, gdy jest włączony.
    // Najwyżej 20 wpisów na sekundę – poniżej granicy zalewu, więc konsola nie zatrzyma wtyczki.
    const debug = { on: false, second: 0, count: 0 };
    function toConsole(level, parts) {
      if (!debug.on) return;
      const second = Math.floor(Date.now() / 1000);
      if (second !== debug.second) Object.assign(debug, { second, count: 0 });
      debug.count += 1;
      if (debug.count > 20) return;
      const text = parts.map((v) => {
        if (typeof v === "string") return v;
        if (v instanceof Error) return `${v}\n${v.stack || ""}`;
        try {
          return JSON.stringify(v) ?? String(v);
        } catch (_) {
          return String(v);
        }
      }).join(" ");
      post({ api: API, type: "console", level, text: text.slice(0, 4000) });
    }
    for (const level of ["debug", "log", "info", "warn", "error"]) {
      const native = console[level].bind(console);
      console[level] = (...parts) => {
        native(...parts);
        try {
          toConsole(level, parts);
        } catch (_) { /* wartość, której nie da się zapisać, nie przerywa wtyczki */ }
      };
    }
    function report(e) {
      // V8 (Android, Windows) zaczyna `stack` od „Error: komunikat”, WebKit – od ramek; bez dublowania.
      const head = String(e);
      const stack = e && typeof e.stack === "string" ? e.stack : "";
      const text = !stack ? head : stack.startsWith(head) ? stack : `${head}\n${stack}`;
      post({ api: API, type: "error", text: text.slice(0, 300) });
      toConsole("error", [text]);
    }
    function emit(name, data) {
      for (const fn of handlers.get(name) || []) {
        try {
          const r = fn(data);
          if (r && typeof r.catch === "function") r.catch(report);
        } catch (e) {
          report(e);
        }
      }
    }
    // Filtry jednego etapu po kolei; wyjątek w filtrze – zgłoszony, treść bez zmian.
    async function runFilters(m) {
      let body = m.data && typeof m.data.body === "string" ? m.data.body : "";
      let cancel = false;
      for (const fn of filters[m.phase] || []) {
        try {
          const r = await fn(Object.freeze(Object.assign({}, m.data, { body })));
          if (typeof r === "string") body = r;
          else if (r === false && m.phase === "send") {
            cancel = true;
            break;
          }
        } catch (e) {
          report(e);
        }
      }
      post({ api: API, type: "filter-result", request: m.request, body, cancel });
    }
    // API 3: zapytanie IQ do nas (zdarzenie „xmpp-iq”) – pierwsza funkcja, która zwróci coś innego
    // niż undefined, odpowiada: element – wynik, null – pusty wynik, false albo wyjątek – błąd.
    // Bez odpowiedzi – błąd „service-unavailable” (program czeka najwyżej 5 s).
    async function answerIq(q) {
      let reply;
      for (const fn of handlers.get("xmpp-iq") || []) {
        try {
          const r = await fn(Object.freeze(Object.assign({}, q)));
          if (r !== undefined) {
            reply = r;
            break;
          }
        } catch (e) {
          report(e);
          reply = false;
          break;
        }
      }
      const args = { request: q.request };
      if (reply === undefined || reply === false) args.error = true;
      else args.payload = reply;
      return call("xmpp-iq-reply", args).catch(report);
    }
    function call(name, args) {
      const id = ++seq;
      // Podgląd: miejsce wywołania akcji – błąd z programu powstaje dopiero przy odpowiedzi i sam go nie zna.
      const site = debug.on ? String(new Error().stack || "").replace(/^Error\n/, "") : "";
      return new Promise((resolve, reject) => {
        pending.set(id, { resolve, reject, site });
        post({ api: API, type: "action", id, name, args: args || {} });
      });
    }
    // Od programu 0.9.29: tłumaczenia z paczki (sekcja `languages`) – kluczem jest tekst z kodu wtyczki.
    const entry = (key) => (catalog && Object.hasOwn(catalog.texts, key) ? catalog.texts[key] : undefined);
    const fill = (text, args) => text.replace(/\{(\w+)\}/g, (all, k) => (args && Object.hasOwn(args, k) ? String(args[k]) : all));
    function translate(text, args) {
      const t = entry(text);
      return fill(typeof t === "string" && t ? t : String(text), args);
    }
    function translateCount(n, one, few, many, args) {
      const t = entry([one, few, many].join("|"));
      let text = n === 1 ? one : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 12 || n % 100 > 14) ? few : many;
      if (t && typeof t === "object") {
        plural = plural || new Intl.PluralRules(catalog.language);
        text = t[plural.select(n)] || t.other || text;
      }
      return fill(text, Object.assign({}, args, { n }));
    }
    const hejka = Object.freeze({
      api: API,
      tr: translate,
      trn: translateCount,
      settings,
      plugin: info,
      on(name, fn) {
        if (typeof fn !== "function") throw new TypeError("hejka.on: druga wartość musi być funkcją");
        if (!handlers.has(name)) handlers.set(name, []);
        handlers.get(name).push(fn);
      },
      call,
      sendMessage: (to, body, account) => call("send-message", { to, body, account }),
      notify: (text, title) => call("notify", { text, title }),
      // API 2: `opts.account` – tylko to konto, `opts.to` – stan kierowany do jednego adresu.
      setStatus: (status, description, opts) => call("set-status", { status, description,
        account: opts && opts.account, to: opts && opts.to }),
      insertText: (account, jid, text) => call("insert-text", { account, jid, text }),
      storage: Object.freeze({
        get: (key) => call("storage-get", { key }),
        set: (key, value) => call("storage-set", { key, value }),
      }),
      log: (text) => call("log", { text: String(text) }),
      // API 2
      contacts: Object.freeze({
        list: (account) => call("contacts-list", { account }),
        get: (account, jid) => call("contact-get", { account, jid }),
        vcard: (account, jid) => call("contact-vcard", { account, jid }),
        add: (account, jid, name, group) => call("contact-add", { account, jid, name, group }),
        remove: (account, jid) => call("contact-remove", { account, jid }),
        block: (account, jid, block = true) => call("contact-block", { account, jid, block }),
        setTooltip: (account, jid, text) => call("contact-tooltip", { account, jid, text }),
        // API 3: prośba o uwagę (XEP-0224).
        attention: (account, jid) => call("attention-send", { account, jid }),
        // API 3: znaczek przy kontakcie na liście – { text } (do 2 znaków) albo { icon } z plugin.icons; null usuwa.
        badge: (account, jid, badge) => call("contact-badge", Object.assign({ account, jid }, badge || {})),
      }),
      // API 3
      accounts: Object.freeze({
        list: () => call("accounts-list", {}),
      }),
      tabs: Object.freeze({
        list: () => call("tabs-list", {}),
        open: (account, jid) => call("tab-open", { account, jid }),
        close: (account, jid) => call("tab-close", { account, jid }),
        focus: (account, jid) => call("tab-focus", { account, jid }),
        // API 3: znaczek przy karcie – { text } (do 8 znaków) albo { icon } z plugin.icons; null usuwa.
        badge: (account, jid, badge) => call("tab-badge", Object.assign({ account, jid }, badge || {})),
      }),
      // API 3: wiersz informacji wtyczki w otwartej karcie (bez archiwum).
      chatInfo: (account, jid, text) => call("chat-info", { account, jid, text }),
      // API 3: okno programu – "settings" | "archive" | "vcard" | "add-contact" | "chat" ({ account, jid }).
      open: (window, args) => call("open", Object.assign({}, args, { window })),
      // API 3: strona https:// w przeglądarce – tylko w ciągu 5 s po kliknięciu polecenia wtyczki.
      openUrl: (url) => call("open-url", { url }),
      // API 3 (od 0.9.25, sekcja „location” opisu): położenie użytkownika za jego zgodą – { lat, lon }
      // przybliżone do ok. 1 km albo null, gdy odmówi. Tylko po działaniu użytkownika, jak openUrl.
      location: () => call("location-get", {}),
      updateCommand: (command, change) => call("command-update", Object.assign({}, change, { command })),
      playSound: (sound) => call("play-sound", { sound }),
      // API 3 (uprawnienie tune): słuchany utwór { artist, title, source, length, uri } albo null –
      // koniec słuchania. Wynik: czy kontakty go zobaczą (ustawienie użytkownika).
      nowPlaying: (tune) => call("now-playing", tune || {}),
      // API 2 (uprawnienie messages.filter): fn(wiadomość) → nowa treść (tekst), false – zatrzymaj
      // wysłanie (tylko "send"), cokolwiek innego – bez zmian. Rdzeń czeka najwyżej 0,5 s.
      // API 3: etap "status" (uprawnienie status.write) – opis stanu ustawiany przez użytkownika.
      filter(phase, fn) {
        if (!(phase in filters)) throw new TypeError('hejka.filter: etap "send", "display" albo "status"');
        if (typeof fn !== "function") throw new TypeError("hejka.filter: druga wartość musi być funkcją");
        filters[phase].push(fn);
        if (filters[phase].length === 1) return call("filter-register", { phase });
        return Promise.resolve(null);
      },
      // API 3: wiadomości między wtyczkami (wzór SendHook/HookEvent) – fn(dane, nadawca); bez
      // uprawnień, dane dostaje każda wtyczka zaczepiona na nazwę. hookSend → liczba odbiorców.
      hook(name, fn) {
        if (typeof fn !== "function") throw new TypeError("hejka.hook: druga wartość musi być funkcją");
        if (!hooks.has(name)) hooks.set(name, []);
        hooks.get(name).push(fn);
        if (hooks.get(name).length === 1) return call("hook-register", { name });
        return Promise.resolve(null);
      },
      hookSend: (name, data) => call("hook-send", { name, data }),
      // API 3 (uprawnienie news): źródło powiadomień i jego wpisy w widoku „Powiadomienia”;
      // zdarzenie „news-fetch” – użytkownik odświeża wpisy.
      news: Object.freeze({
        source: (source, name, icon) => call("news-source", { source, name, icon }),
        item: (source, item) => call("news-item", Object.assign({}, item, { source })),
      }),
      // API 3 (uprawnienie xmpp): elementy { name, ns, attrs, children } z przestrzeni xmpp.namespaces.
      xmpp: Object.freeze({
        iq: (account, to, type, payload) => call("xmpp-iq", { account, to, type, payload })
          .then((r) => r.payload),
        message: (account, to, payload, opts) => call("xmpp-message", { account, to, payload,
          body: opts && opts.body, type: opts && opts.type }),
      }),
      http: Object.freeze({
        get: (url, max) => call("http-get", { url, max }),
        post: (url, body, type, max) => call("http-post", { url, body, type, max }),
        // Od programu 0.9.28: { method, headers, body, max } → { status, headers, body } z każdym kodem odpowiedzi.
        request: (url, opts) => call("http-request", Object.assign({}, opts || {}, { url })),
      }),
         // Od programu 0.9.10 (uprawnienie files.upload): forma doręczenia plików – zdarzenie „file-upload”;
      // send → { status, type, body } (plik wysyła program), done – odnośnik dla rozmówcy, error – powód.
      upload: Object.freeze({
        send: (upload, url, opts) => call("file-upload-send", Object.assign({}, opts || {}, { upload, url })),
        done: (upload, url, text) => call("file-upload-done", { upload, url, text }),
        error: (upload, text) => call("file-upload-error", { upload, text }),
      }),
      // Od programu 0.9.20 (uprawnienie ui.windows): okno z pytaniem – zdarzenie „dialog-reply” – i widoki –
      // „view-event”, „view-closed”. Treść jak w akcjach dialog i view-open wtyczek sieci.
      dialog: (request, content) => call("dialog", Object.assign({}, content, { request })),
      closeDialog: (request) => call("dialog-close", { request }),
      views: Object.freeze({
        open: (view, content) => call("view-open", Object.assign({}, content, { view })),
        patch: (view, blocks) => call("view-patch", { view, blocks }),
        close: (view) => call("view-close", { view }),
      }),
    });
    Object.defineProperty(self, "hejka", { value: hejka, writable: false, configurable: false });
    self.addEventListener("message", (ev) => {
      const m = ev.data;
      if (!m || m.api !== API) return;
      if (m.type === "ping") return post({ api: API, type: "pong", n: m.n });
      if (m.type === "debug") {
        debug.on = m.on === true;
        return undefined;
      }
      if (m.type === "result") {
        const p = pending.get(m.id);
        if (!p) return;
        pending.delete(m.id);
        if (m.ok) return p.resolve(m.value);
        const error = new Error(m.error);
        if (p.site) error.stack = `${error}\n${p.site}`;
        return p.reject(error);
      }
      if (m.type === "start") {
        Object.assign(info, m.plugin);
        Object.freeze(info);
        Object.assign(settings, m.settings);
        catalog = (m.context && m.context.texts) || null;
        return emit("start", m.context || {});
      }
      if (m.type === "filter") return runFilters(m);
      if (m.type === "event") {
        if (m.name === "settings") Object.assign(settings, m.data);
        if (m.name === "xmpp-iq") return answerIq(m.data);
        if (m.name === "hook") {
          for (const fn of hooks.get(m.data.name) || []) {
            try {
              const r = fn(m.data.data, m.data.from);
              if (r && typeof r.catch === "function") r.catch(report);
            } catch (e) {
              report(e);
            }
          }
          return undefined;
        }
        return emit(m.name, m.data);
      }
    });
    self.addEventListener("unhandledrejection", (ev) => { ev.preventDefault(); report(ev.reason); });
  }
  const PRELUDE = `(${prelude.toString()})();\n`;
  const PRELUDE_DEBUG = PRELUDE.replace("debug = { on: false,", "debug = { on: true,");
  const PRELUDE_LINES = PRELUDE.split("\n").length - 1;
  const LOADED = `\n;self.postMessage({ api: ${API}, type: "loaded" });\n`;

  function report(id, state, message = "") {
    invoke("plugin_report", { id, state, message: String(message).slice(0, 300) }).catch(() => {});
  }

  function stop(id, state, message) {
    const w = workers.get(id);
    if (!w) return;
    workers.delete(id);
    try {
      w.worker.terminate();
    } catch (_) { /* już zakończony */ }
    URL.revokeObjectURL(w.url);
    report(id, state, message);
  }

  function start(p) {
    if (workers.has(p.id)) stop(p.id, "stopped");
    // Zakończenie skryptu: znak „loaded” po wykonaniu najwyższego poziomu wtyczki. Wyjątek albo błąd
    // składni w skrypcie – znaku nie ma i wtyczka kończy się stanem „failed” z komunikatem błędu.
    if (p.debug) debugged.add(p.id);
    // Podgląd włączony przed skryptem wtyczki – wiadomość „debug” przyszłaby dopiero po jego najwyższym poziomie.
    const source = [debugged.has(p.id) ? PRELUDE_DEBUG : PRELUDE, p.source, LOADED];
    const blob = new Blob(source, { type: "text/javascript" });
    const url = URL.createObjectURL(blob);
    let worker;
    try {
      worker = new Worker(url, { name: `wtyczka-${p.id}` });
    } catch (e) {
      URL.revokeObjectURL(url);
      report(p.id, "error", tr("Nie można uruchomić wtyczki: {error}", { error: e }));
      return;
    }
    const now = Date.now();
    const w = { id: p.id, sig: p.sig, worker, url, loaded: false, ready: false, pingN: 0, waiting: null,
      last: now, started: now, second: now, count: 0 };
    workers.set(p.id, w);
    worker.onmessage = (ev) => onMessage(w, ev.data);
    worker.onmessageerror = () => fail(w, tr("Wiadomość od wtyczki nie dała się odczytać"));
    worker.onerror = (ev) => {
      ev.preventDefault();
      const line = ev.lineno ? ` ${tr("(wiersz {line})", { line: Math.max(1, ev.lineno - PRELUDE_LINES) })}` : "";
      const text = `${ev.message || tr("Błąd wtyczki")}${line}`;
      // Błąd przed końcem skryptu (wyjątek najwyższego poziomu, błąd składni) – wtyczka nie wystartowała.
      if (!w.loaded) return stop(w.id, "failed", text);
      fail(w, text);
    };
    report(p.id, "starting");
    worker.postMessage({ api: API, type: "start", settings: p.settings, context: p.context,
      plugin: { id: p.id, name: p.name, version: p.version, permissions: p.permissions } });
    ping(w);
  }

  function ping(w) {
    w.pingN += 1;
    w.waiting = { n: w.pingN, at: Date.now() };
    w.worker.postMessage({ api: API, type: "ping", n: w.pingN });
  }

  // Błąd wtyczki – zapisany w stanie; wtyczka działa dalej (wyjątek nie psuje okna ani innych).
  function fail(w, text) {
    if (workers.get(w.id) === w) report(w.id, "error", text);
  }

  /** Miejsca w śladzie błędu: adres blob: i wiersz razem z kodem programu → wiersz w skrypcie wtyczki. */
  const pluginLines = (text) => text.replace(/blob:[^\s()]*?:(\d+)(:\d+)?(?=[\s)]|$)/g,
    (all, line, col = "") => (line > PRELUDE_LINES ? `plugin.js:${line - PRELUDE_LINES}${col}` : "hejka"));

  function reply(w, id, ok, payload) {
    if (typeof id !== "number" || workers.get(w.id) !== w) return;
    w.worker.postMessage(ok ? { api: API, type: "result", id, ok: true, value: payload ?? null }
      : { api: API, type: "result", id, ok: false, error: String(payload) });
  }

  async function onMessage(w, m) {
    if (workers.get(w.id) !== w) return;
    const now = Date.now();
    if (now - w.second >= 1000) {
      w.second = now;
      w.count = 0;
    }
    w.count += 1;
    if (w.count > MAX_PER_SECOND) return stop(w.id, "flood", tr("Za dużo wiadomości od wtyczki"));
    let size;
    try {
      size = JSON.stringify(m).length;
    } catch (_) {
      size = Infinity;
    }
    const max = m && m.type === "action" && WINDOW_ACTIONS.has(m.name) ? MAX_WINDOW_MESSAGE : MAX_MESSAGE;
    if (!(size <= max)) return fail(w, tr("Wiadomość od wtyczki jest za duża – pominięta"));
    if (!m || typeof m !== "object" || m.api !== API) {
      return fail(w, tr("Nieobsługiwana wersja API wiadomości (program zna wersję {version})", { version: API }));
    }
    if (m.type === "loaded") {
      w.loaded = true;
      return;
    }
    if (m.type === "pong") {
      // Skrypt nie doszedł do końca, a błąd nie przyszedł przez `onerror` (np. przechwycony przez wtyczkę).
      if (!w.loaded) return stop(w.id, "failed", tr("Skrypt wtyczki nie wykonał się do końca"));
      if (w.waiting && m.n === w.waiting.n) {
        w.waiting = null;
        w.last = now;
        if (!w.ready) {
          w.ready = true;
          report(w.id, "running");
        }
      }
      return;
    }
    if (m.type === "error") return fail(w, typeof m.text === "string" ? pluginLines(m.text) : tr("Błąd wtyczki"));
    if (m.type === "console") {
      if (debugged.has(w.id)) {
        invoke("plugin_console", { id: w.id, level: String(m.level), text: pluginLines(String(m.text)) }).catch(() => {});
      }
      return;
    }
    if (m.type === "filter-result") {
      if (typeof m.request !== "number" || !Number.isSafeInteger(m.request)) return fail(w, tr("Zły wynik filtra"));
      invoke("plugin_filter_reply", { id: w.id, request: m.request,
        body: typeof m.body === "string" ? m.body : null, cancel: m.cancel === true }).catch(() => {});
      return;
    }
    if (m.type === "action") {
      try {
        const value = await invoke("plugin_action", { id: w.id,
          request: { api: m.api, name: m.name, args: m.args ?? {} } });
        reply(w, m.id, true, value);
      } catch (e) {
        reply(w, m.id, false, e);
      }
      return;
    }
    fail(w, tr("Nieznany rodzaj wiadomości od wtyczki"));
  }

  // Kontrola zawieszenia: ping co kilka sekund; brak odpowiedzi – terminate() i wyłączenie. Program w tle –
  // co 30 s, żeby nie budzić procesora.
  let checkTimer = 0;
  function checkLater() {
    clearTimeout(checkTimer);
    checkTimer = setTimeout(() => { checkLater(); checkWorkers(); }, document.hidden ? 30000 : 1000);
  }
  document.addEventListener("visibilitychange", checkLater);
  checkLater();

  function checkWorkers() {
    const now = Date.now();
    for (const w of [...workers.values()]) {
      const limit = w.ready ? PONG_TIMEOUT : START_TIMEOUT;
      if (w.waiting && now - w.waiting.at > limit) {
        stop(w.id, "hung", tr("Wtyczka przestała odpowiadać"));
      } else if (!w.waiting && now - w.last >= PING_EVERY) {
        ping(w);
      }
    }
  }

  // Uzgadnianie po kolei: zdarzenia „plugins-changed” w trakcie uzgadniania – jeszcze jeden przebieg
  // (dwa równoległe przebiegi uruchomiłyby wtyczkę dwa razy).
  let syncing = null;
  let again = false;
  function sync() {
    if (syncing) {
      again = true;
      return syncing;
    }
    syncing = (async () => {
      do {
        again = false;
        await syncOnce();
      } while (again);
    })().finally(() => { syncing = null; });
    return syncing;
  }

  /** Uruchamia, zatrzymuje i uruchamia ponownie wtyczki według rdzenia. */
  async function syncOnce() {
    let host;
    try {
      host = await invoke("plugin_host_start");
    } catch (e) {
      notice(e);
      return;
    }
    if (host.api !== API) return notice(tr("Host wtyczek: nieznana wersja API {version}", { version: host.api }));
    if (host.safe && !safeShown) {
      safeShown = true;
      showSafe(host.safe);
    }
    const want = new Map(host.plugins.map((p) => [p.id, p]));
    for (const [id, w] of [...workers]) {
      if (!want.has(id) || want.get(id).sig !== w.sig) stop(id, "stopped");
    }
    for (const p of host.plugins) if (!workers.has(p.id)) start(p);
    await loadCommands();
  }

  async function loadCommands() {
    try {
      commands = await invoke("plugin_ui");
    } catch (_) {
      commands = [];
    }
    renderProgramMenu();
  }

  function run(c, ctx = {}) {
    invoke("plugin_command", { id: c.plugin, command: c.id, account: ctx.account ?? null, jid: ctx.jid ?? null,
      contacts: ctx.contacts ?? null, text: ctx.text ?? null })
      .catch(notice);
  }

  /**
   * Pozycje menu z poleceń (API 3: ikona z paczki – `img`, polecenia z tym samym `group` jednej wtyczki –
   * podmenu w miejscu pierwszego z nich). `ctx(c)` – dane polecenia.
   */
  function menuItems(list, ctx) {
    const out = [];
    const groups = new Map();
    for (const c of list) {
      const it = { label: c.label, img: c.icon || null, icon: c.set_icon || undefined, action: () => run(c, ctx(c)) };
      if (!c.group) {
        out.push(it);
        continue;
      }
      const k = `${c.plugin}\n${c.group}`;
      if (!groups.has(k)) {
        const g = { label: c.group, sub: [] };
        groups.set(k, g);
        out.push(g);
      }
      groups.get(k).sub.push(it);
    }
    return out;
  }

  /** Menu Program: polecenia wtyczek (miejsce „program”) nad pozycją „Dodatki…”; grupy – podmenu. */
  function renderProgramMenu() {
    const box = document.getElementById("plugin-commands");
    if (!box) return;
    const list = commands.filter((c) => c.place === "program");
    // Szablon Lit (lit.js); obrazek polecenia tylko jako `src` (adres od wtyczki, bez surowego HTML).
    const { html, render, nothing } = Lit;
    const button = (it, cls) => html`<button type="button" role="menuitem" class=${cls || nothing}
      @click=${it.action ? (ev) => { ev.stopPropagation(); closeMenus(); it.action(); } : nothing}
      >${it.img ? html`<img class="menu-img" src=${Hejka.iconUrl(it.img)} alt="">` : nothing}${it.label}</button>`;
    render(menuItems(list, () => ({})).map((it) => (it.sub
      ? html`<div class="sub-menu">${button(it, "has-sub")}<div class="menu-items sub" role="menu">${it.sub.map((x) => button(x))}</div></div>`
      : button(it))), box);
    box.hidden = !list.length;
  }

  /**
   * Pozycje menu kontaktu od wtyczek: miejsce „contact” i (API 3) „contacts” – dla jednego kontaktu lista
   * z nim samym.
   */
  function contactItems(contact) {
    const list = commands.filter((c) => c.place === "contact" || c.place === "contacts");
    if (!list.length) return [];
    return [null, ...menuItems(list, (c) => (c.place === "contacts"
      ? { contacts: [{ account: contact.account, jid: contact.jid }] } : contact))];
  }

  /**
   * Polecenia wtyczki sieci (miejsce „program”) także w menu jej ikony na pasku stanu i w arkuszu menu
   * telefonu (rozszerzenie względem wzoru – decyzja użytkownika); grupy – podmenu.
   */
  function networkItems(plugin) {
    if (!plugin) return [];
    return menuItems(commands.filter((c) => c.plugin === plugin && c.place === "program"), () => ({}));
  }

  /** API 3: pozycje menu kilku zaznaczonych kontaktów (miejsce „contacts”, wzór `MultiPopup`). */
  function contactsItems(contacts) {
    const list = commands.filter((c) => c.place === "contacts");
    const refs = contacts.slice(0, 100).map((c) => ({ account: c.account, jid: c.jid }));
    return menuItems(list, () => ({ contacts: refs }));
  }

  // Tryb awaryjny (wzór okna „Wykryto problem”): argument – tylko komunikat; przerwane
  // uruchomienie – okno wyboru: wyłącz / usuń / pozostaw wtyczki albo zakończ program.
  function showSafe(safe) {
    if (safe.reason === "argument") {
      notice(tr("Tryb awaryjny: wtyczki nie są uruchamiane (--bez-wtyczek)."));
      return;
    }
    const dlg = document.getElementById("fix-dialog");
    if (!dlg) return;
    document.getElementById("fix-plugins").textContent = safe.suspects.map((s) => s.name).join(", ");
    dlg.showModal();
  }

  document.getElementById("fix-form")?.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const choice = ev.submitter?.value === "quit" ? "quit" : new FormData(ev.target).get("fix");
    if (choice === "quit") return invoke("app_quit").catch(notice);
    try {
      await invoke("plugin_fix", { choice });
      document.getElementById("fix-dialog").close();
    } catch (e) {
      notice(e);
    }
  });
  document.getElementById("fix-dialog")?.addEventListener("cancel", (ev) => ev.preventDefault());

  listen("plugin-event", ({ plugins, name, data }) => {
    for (const id of plugins) {
      const w = workers.get(id);
      if (w) w.worker.postMessage({ api: API, type: "event", name, data });
    }
  });
  // Filtr wiadomości (API 2): rdzeń czeka na odpowiedź; brak Workera – od razu „bez zmian”.
  listen("plugin-filter", ({ plugin, request, phase, data }) => {
    const w = workers.get(plugin);
    if (w) w.worker.postMessage({ api: API, type: "filter", request, phase, data });
    else invoke("plugin_filter_reply", { id: plugin, request, body: null, cancel: false }).catch(() => {});
  });
  listen("plugin-debug", ({ id, on }) => {
    if (on) debugged.add(id);
    else debugged.delete(id);
    workers.get(id)?.worker.postMessage({ api: API, type: "debug", on });
  });
  listen("plugin-restart", (id) => {
    stop(id, "stopped");
    sync();
  });
  listen("plugins-changed", sync);
  listen("plugins-ui-changed", loadCommands);
  document.addEventListener("hejka-addon-icons", loadCommands);
  sync();

  return { contactItems, contactsItems, networkItems, sync };
})();
