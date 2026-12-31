// Okno ustawień: pulpit kategorii i strony. Zmiany opcji czekają na OK/Zastosuj; konta
// zapisują się od razu (jak we wzorze – osobne okna edycji konta).
"use strict";

const { invoke, listen, $, notice, ask, confirm } = Hejka;
const { html, render, nothing, repeat, live, classMap } = Lit;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const view = { settings: null, draft: null, accounts: [], picked: -1 };
const PAGES = ["dashboard", "general", "chat", "media", "auto", "notify", "hotkeys", "language", "skins", "emots", "sounds", "accounts", "proxy", "security", "addons", "links"];

function getPath(obj, path) {
  return path.split(".").reduce((o, k) => (o ? o[k] : undefined), obj);
}
function setPath(obj, path, value) {
  const keys = path.split(".");
  const last = keys.pop();
  keys.reduce((o, k) => o[k], obj)[last] = value;
}

/** Przejście do miejsca w Ustawieniach (adres okna, `settings-page`, przyciski): strona, a dla dodatków także
 * rodzaj i dodatek – „addons:plugin:id”. Telefon podmienia `goPage` na otwarcie poziomu widoku. */
let goPage = showPage;
function goTo(target) {
  const [page, kind, id] = String(target).split(":");
  goPage(page);
  if (page !== "addons") return;
  AddonsPage.close();
  AddonsPage.clearSearch();
  if (kind) AddonsPage.setKind(kind);
  if (id) AddonsPage.open(kind, id);
}

function showPage(name) {
  if (!PAGES.includes(name)) name = "dashboard";
  // Próba kamery albo mikrofonu trwa tylko na swojej stronie.
  if (name !== "media") stopMediaTest();
  else loadMedia();
  for (const p of PAGES) $(`#page-${p}`).hidden = p !== name;
  $("#back").hidden = name === "dashboard";
  const title = name === "dashboard" ? tr("Ustawienia")
    : tr("Ustawienia – {page}", { page: $(`#page-${name} h1`).textContent });
  appWindow.setTitle(title).catch(() => {});
}

async function load() {
  try {
    view.settings = await invoke("settings_get");
    view.draft = structuredClone(view.settings);
    const languages = await invoke("languages");
    render(languages.map((l) => html`<option value=${l.code}>${l.name}</option>`), $("#page-language select"));
  } catch (e) {
    notice(e);
  }
  renderOptions();
  renderSecurity();
  await Promise.all([loadAccounts(), loadAddons()]);
}

function renderOptions() {
  if (!view.draft) return;
  document.querySelectorAll("[data-setting]").forEach((el) => {
    const v = getPath(view.draft, el.dataset.setting);
    if (el.type === "checkbox") el.checked = !!v;
    else el.value = v;
  });
}

document.querySelectorAll("[data-setting]").forEach((el) => {
  el.addEventListener("change", () => {
    if (el.type === "checkbox") return setPath(view.draft, el.dataset.setting, el.checked);
    if (el.tagName === "SELECT" || "text" in el.dataset) return setPath(view.draft, el.dataset.setting, el.value.trim());
    const n = Math.round(Number(el.value));
    const v = Number.isFinite(n) ? Math.max(Number(el.min || 0), Math.min(Number(el.max || n), n)) : 0;
    el.value = v;
    setPath(view.draft, el.dataset.setting, v);
  });
});

async function apply() {
  const d = view.draft;
  const sent = JSON.stringify(d);
  try {
    // Czcionkę rozmowy zmienia szczypanie w oknie rozmowy – zostaje bieżąca, nie ta z otwarcia Ustawień.
    const now = await invoke("settings_get").catch(() => null);
    const touch = d.touch ? { ...d.touch, chat_font: now?.touch?.chat_font ?? d.touch.chat_font } : undefined;
    view.settings = await invoke("settings_update", {
      patch: { language: d.language, show_offline: d.show_offline, net_groups: d.net_groups, show_descriptions: d.show_descriptions, chat: d.chat,
        auto: d.auto, emoticons: d.emoticons, sounds: d.sounds, media: d.media, notify: d.notify, network: d.network, transfers: d.transfers,
        statuses: d.statuses, hide_on_close: d.hide_on_close, show_splash: d.show_splash, appearance: d.appearance, touch,
        skin: d.skin !== view.settings.skin ? d.skin : undefined },
    });
    // Szkic zmieniony w trakcie zapisu (telefon: dotknięcie zaraz po poprzednim) – zostaje, zapisze go następny
    // zapis. Inaczej nowy szkic z zapisanych ustawień i listy narysowane od nowa: wiersze list (skórki, emotikony,
    // dźwięki) pamiętają szkic z chwili rysowania – zmiana trafiłaby do porzuconego i zaraz by zniknęła.
    if (JSON.stringify(view.draft) === sent) {
      view.draft = structuredClone(view.settings);
      renderOptions();
      renderSecurity();
      renderAddons();
    }
    const pw = $("#proxy-password");
    if (pw.value) {
      await invoke("proxy_password_set", { password: pw.value });
      pw.value = "";
    }
    const ts = $("#turn-secret");
    if (ts && ts.value) {
      await invoke("turn_secret_set", { secret: ts.value });
      ts.value = "";
      loadTurnProviders();
    }
    return true;
  } catch (e) {
    notice(e);
    return false;
  }
}

document.addEventListener("click", async (ev) => {
  const page = ev.target.closest("[data-page]");
  if (page && !page.disabled) return goTo(page.dataset.page);
  const bar = ev.target.closest("[data-bar]");
  if (!bar) return;
  if (bar.dataset.bar === "apply") await apply();
  else if (bar.dataset.bar === "ok") { if (await apply()) appWindow.close(); }
  else appWindow.close();
});
$("#back").addEventListener("click", () => showPage("dashboard"));

// ------------------------------------------------------------------ kamera i mikrofon

// Linux: urządzenia i próby prowadzi program (GStreamer – ten sam obieg co rozmowy); inne systemy –
// widok (WebRTC: `enumerateDevices`, `getUserMedia`, `setSinkId`). Identyfikator w ustawieniach: nazwa
// urządzenia GStreamera albo `deviceId` widoku.
const media = { native: null, devices: [], running: null, stream: null, ctx: null, raf: 0, audio: null };
const MEDIA_KINDS = { audioinput: "microphone", audiooutput: "speaker", videoinput: "camera" };
const MEDIA_NAMES = { microphone: tr("Mikrofon"), speaker: tr("Głośnik"), camera: tr("Kamera") };

async function webDevices() {
  const all = await navigator.mediaDevices?.enumerateDevices?.().catch(() => []) || [];
  const n = { microphone: 0, speaker: 0, camera: 0 };
  media.devices = all
    .filter((d) => MEDIA_KINDS[d.kind] && d.deviceId && !["default", "communications"].includes(d.deviceId))
    .map((d) => {
      const kind = MEDIA_KINDS[d.kind];
      n[kind] += 1;
      return { kind, id: d.deviceId, name: d.label || `${MEDIA_NAMES[kind]} ${n[kind]}` };
    });
}

async function loadMedia() {
  try {
    const list = await invoke("media_devices");
    media.native = list.native;
    media.devices = list.devices || [];
    if (!media.native) await webDevices();
  } catch (e) {
    media.devices = [];
    mediaStatus(String(e));
  }
  renderMedia();
}

function renderMedia() {
  if (!view.draft) return;
  view.draft.media ||= { microphone: "", speaker: "", camera: "" };
  const m = view.draft.media;
  $("#media-fallback").checked = m.fallback_stun !== false;
  renderIceServers();
  for (const sel of document.querySelectorAll(".media-device")) {
    const kind = sel.dataset.kind;
    const cur = view.draft.media[kind] || "";
    const list = media.devices.filter((d) => d.kind === kind);
    const missing = cur && !list.some((d) => d.id === cur);
    render(html`<option value="">${tr("Domyślne urządzenie systemu")}</option>
      ${list.map((d) => html`<option value=${d.id}>${d.name}</option>`)}
      ${missing ? html`<option value=${cur}>${media.native ? tr("{device} (niepodłączone)", { device: cur }) : tr("Zapamiętane urządzenie (niepodłączone)")}</option>` : nothing}`, sel);
    sel.value = cur;
  }
  // Wybór głośnika w widoku – tylko z `setSinkId` (nie ma go np. w widoku Androida).
  const sinkOk = media.native || typeof HTMLMediaElement.prototype.setSinkId === "function";
  $("#media-speaker").disabled = !sinkOk;
  mediaButtons();
}

function mediaStatus(text) {
  $("#media-status").textContent = text || "";
}

function mediaButtons() {
  const r = media.running;
  $("#media-mic-test").textContent = r === "microphone" ? tr("Zatrzymaj") : tr("Sprawdź mikrofon");
  $("#media-camera-test").textContent = r === "camera" ? tr("Zatrzymaj podgląd") : tr("Przetestuj, zobacz jak cię widzą rozmówcy");
  $("#media-speaker-test").disabled = r === "speaker";
  if (r !== "microphone") $("#media-level").style.width = "0";
  if (r !== "camera") {
    $("#media-video").hidden = true;
    $("#media-frame").hidden = true;
    $("#media-preview-note").hidden = false;
  }
}

function stopMediaTest() {
  if (!media.running) return;
  media.running = null;
  if (media.native) invoke("media_test_stop").catch(() => {});
  cancelAnimationFrame(media.raf);
  media.stream?.getTracks().forEach((t) => t.stop());
  media.stream = null;
  media.audio?.pause();
  media.audio = null;
  media.ctx?.close().catch(() => {});
  media.ctx = null;
  $("#media-video").srcObject = null;
  mediaButtons();
}

/** Ograniczenie urządzenia dla `getUserMedia` (wybrane albo domyślne). */
const webPick = (id) => (id ? { deviceId: { exact: id } } : true);

async function startMediaTest(kind) {
  stopMediaTest();
  mediaStatus("");
  const d = view.draft.media;
  media.running = kind;
  mediaButtons();
  try {
    if (media.native) {
      await invoke("media_test_start", { kind, device: d[kind] || "", listen: $("#media-listen").checked, speaker: d.speaker || "" });
      return;
    }
    if (kind === "speaker") return await webTone(d.speaker);
    media.stream = await navigator.mediaDevices.getUserMedia(kind === "camera"
      ? { video: webPick(d.camera) } : { audio: webPick(d.microphone) });
    // Po pierwszej zgodzie widok podaje nazwy urządzeń.
    await webDevices();
    renderMedia();
    media.running = kind;
    mediaButtons();
    if (kind === "camera") {
      const v = $("#media-video");
      v.srcObject = media.stream;
      v.hidden = false;
      $("#media-preview-note").hidden = true;
    } else {
      webMeter();
      if ($("#media-listen").checked) {
        media.audio = new Audio();
        media.audio.srcObject = media.stream;
        if (d.speaker && media.audio.setSinkId) await media.audio.setSinkId(d.speaker).catch(() => {});
        await media.audio.play();
      }
    }
  } catch (e) {
    media.running = null;
    mediaButtons();
    mediaStatus(tr("Nie udało się uruchomić urządzenia: {error}", { error: e.message || e }));
  }
}

/** Wskaźnik poziomu mikrofonu w widoku (Web Audio). */
function webMeter() {
  media.ctx = new AudioContext();
  const an = media.ctx.createAnalyser();
  an.fftSize = 1024;
  media.ctx.createMediaStreamSource(media.stream).connect(an);
  const buf = new Float32Array(an.fftSize);
  const tick = () => {
    an.getFloatTimeDomainData(buf);
    const rms = Math.sqrt(buf.reduce((s, x) => s + x * x, 0) / buf.length);
    const db = 20 * Math.log10(Math.max(rms, 1e-6));
    $("#media-level").style.width = `${Math.round(Math.min(1, Math.max(0, (db + 60) / 60)) * 100)}%`;
    media.raf = requestAnimationFrame(tick);
  };
  tick();
}

/** Dźwięk próbny w widoku (półtorej sekundy), na wybranym głośniku, gdy widok to umie. */
async function webTone(speaker) {
  media.ctx = new AudioContext();
  const osc = media.ctx.createOscillator();
  const gain = media.ctx.createGain();
  osc.frequency.value = 660;
  gain.gain.value = 0.3;
  osc.connect(gain);
  if (speaker && HTMLMediaElement.prototype.setSinkId) {
    const dest = media.ctx.createMediaStreamDestination();
    gain.connect(dest);
    media.audio = new Audio();
    media.audio.srcObject = dest.stream;
    await media.audio.setSinkId(speaker).catch(() => {});
    await media.audio.play();
  } else {
    gain.connect(media.ctx.destination);
  }
  osc.start();
  osc.stop(media.ctx.currentTime + 1.5);
  osc.onended = () => { if (media.running === "speaker") stopMediaTest(); };
}

listen("media-test", (payload) => {
  const e = payload || {};
  if (!media.running) return;
  if (e.kind === "level") $("#media-level").style.width = `${Math.round(e.value * 100)}%`;
  else if (e.kind === "frame") {
    const img = $("#media-frame");
    img.src = `hejkaframe://localhost/test?${e.seq}`;
    img.hidden = false;
    $("#media-preview-note").hidden = true;
  } else if (e.kind === "ended") {
    if (e.error) mediaStatus(tr("Urządzenie przestało działać: {error}", { error: e.error }));
    media.running = null;
    mediaButtons();
  }
});

document.querySelectorAll(".media-device").forEach((sel) => sel.addEventListener("change", () => {
  view.draft.media[sel.dataset.kind] = sel.value;
  stopMediaTest();
}));
const MAX_ICE = 8;
/** Wiersze pól serwerów (z kluczem dla `repeat`) – osobno od szkicu: pusty albo niedokończony wiersz zostaje
 *  w oknie, a do szkicu (i zapisu) trafiają tylko wpisy z adresem `stun:`/`turn:`/`turns:` (resztę sprawdza rdzeń). */
const ice = { rows: null, fallback: null, seq: 0 };
const ICE_URL = /^(stun|turns?):\S+$/i;
const iceEntry = ({ url, username, password }) => ({ url: url.trim(), username, password });

function iceSync() {
  const m = view.draft.media;
  m.ice_servers = ice.rows.filter((r) => ICE_URL.test(r.url.trim())).slice(0, MAX_ICE).map(iceEntry);
  const t = ice.fallback;
  m.fallback_turn = /^turns?:\S+$/i.test(t.url.trim()) ? iceEntry(t) : { url: "", username: "", password: "" };
}

/** Pola jednego serwera STUN/TURN: adres, login, hasło (ukryte). */
function iceFields(e, label, placeholder) {
  const set = (key) => (ev) => { e[key] = key === "url" ? ev.target.value : ev.target.value.trim(); iceSync(); };
  return html`<div class="ice-fields">
    <label>${tr("Adres")} <input type="text" spellcheck="false" autocomplete="off" placeholder=${placeholder}
      aria-label=${tr("{label} – adres", { label })} .value=${e.url} @input=${set("url")}></label>
    <label>${tr("Login")} <input type="text" spellcheck="false" autocomplete="off" aria-label=${tr("{label} – login", { label })}
      .value=${e.username} @input=${set("username")}></label>
    <label>${tr("Hasło")} <input type="password" autocomplete="new-password" aria-label=${tr("{label} – hasło", { label })}
      .value=${e.password} @input=${set("password")}></label>
  </div>`;
}

/** Własne serwery (lista z dodawaniem i usuwaniem) i zapasowy TURN – szablony Lit. */
function renderIceServers() {
  if (!view.draft) return;
  const m = view.draft.media;
  const row = (e) => ({ key: ++ice.seq, url: e?.url || "", username: e?.username || "", password: e?.password || "" });
  // Wiersze od nowa tylko przy pierwszym rysowaniu albo gdy szkic przyszedł inny niż w polach (np. z innego okna).
  if (!ice.rows || JSON.stringify(ice.rows.filter((r) => ICE_URL.test(r.url.trim())).map(iceEntry))
    !== JSON.stringify(m.ice_servers || [])) {
    ice.rows = (m.ice_servers || []).map(row);
  }
  if (!ice.fallback || (ice.fallback.url.trim() !== (m.fallback_turn?.url || "") && m.fallback_turn?.url)) {
    ice.fallback = row(m.fallback_turn);
  }
  const redraw = () => { iceSync(); renderIceServers(); };
  render(html`
    ${repeat(ice.rows, (r) => r.key, (r, i) => html`<div class="ice-row">
      ${iceFields(r, tr("Serwer {number}", { number: i + 1 }), "turn:serwer.example.org:3478")}
      <button type="button" class="button ice-remove" title=${tr("Usuń ten serwer")}
        @click=${() => { ice.rows.splice(i, 1); redraw(); }}>${tr("Usuń")}</button>
    </div>`)}
    <button type="button" class="button ice-add" ?disabled=${ice.rows.length >= MAX_ICE}
      @click=${() => { ice.rows.push(row()); redraw(); }}>${tr("Dodaj serwer")}</button>`,
  $("#media-servers"));
  renderFallback();
}

/** Dostawcy zapasowego TURN (z rdzenia) i stan sekretu; `check` – wynik przycisku „Sprawdź”. */
const turn = { providers: [], hasSecret: false, check: "", checking: false };

async function loadTurnProviders() {
  try {
    const r = await invoke("turn_providers");
    turn.providers = r.providers || [];
    turn.hasSecret = r.has_secret === true;
  } catch (e) {
    notice(e);
  }
  renderFallback();
}

async function checkTurn() {
  turn.checking = true;
  turn.check = tr("Zapisuję ustawienia i pobieram dane…");
  renderFallback();
  try {
    if (!(await apply())) throw new Error(tr("Nie udało się zapisać ustawień"));
    const urls = await invoke("turn_check");
    turn.check = tr("Działa – otrzymane serwery: {servers}", { servers: urls.join(", ") });
  } catch (e) {
    turn.check = String(e.message || e);
  }
  turn.checking = false;
  renderFallback();
}

/** Zapasowy TURN: wybór dostawcy; własny – adres, login, hasło; dostawca – identyfikator i sekret. */
function renderFallback() {
  if (!view.draft || !ice.fallback) return;
  const m = view.draft.media;
  const id = m.fallback_provider || "custom";
  const p = turn.providers.find((x) => x.id === id) || { id: "custom", name: tr("Własny serwer"), note: "" };
  const list = turn.providers.length ? turn.providers : [p];
  const pick = (ev) => { m.fallback_provider = ev.target.value; turn.check = ""; renderFallback(); };
  render(html`
    <label class="ice-provider">${tr("Dostawca")} <select aria-label=${tr("Dostawca zapasowego serwera TURN")} @change=${pick}>
      ${list.map((x) => html`<option value=${x.id} ?selected=${x.id === id}>${x.name}</option>`)}
    </select></label>
    <p class="help">${p.note}${p.site ? html` ${tr("Klucz zakłada się na stronie dostawcy:")}
      <a href=${p.site} @click=${(ev) => { ev.preventDefault(); invoke("open_url", { url: p.site }).catch(notice); }}>${p.site}</a>.
      ${tr("Przed każdą ponowioną rozmową Hejka pobiera od dostawcy dane ważne 10 minut; klucz zostaje w programie.")}` : nothing}</p>
    ${id === "custom" ? iceFields(ice.fallback, tr("Zapasowy serwer TURN"), "turn:zapasowy.example.org:3478") : html`
      <div class="ice-fields ice-provider-fields">
        <label>${p.key_label} <input type="text" spellcheck="false" autocomplete="off" .value=${m.fallback_key || ""}
          @input=${(ev) => { m.fallback_key = ev.target.value.trim(); }}></label>
        <label>${p.secret_label} <input id="turn-secret" type="password" autocomplete="new-password"
          placeholder=${turn.hasSecret ? tr("zapisany – puste pole bez zmian") : ""}></label>
      </div>
      <p class="help">${turn.hasSecret ? tr("Sekret jest zapisany.") : tr("Sekret nie jest zapisany.")}
        <button type="button" class="button" ?disabled=${turn.checking || !m.fallback_key} @click=${checkTurn}>${tr("Sprawdź")}</button>
        ${turn.hasSecret ? html`<button type="button" class="button" @click=${async () => {
          await invoke("turn_secret_set", { secret: "" }).catch(notice); loadTurnProviders(); }}>${tr("Usuń sekret")}</button>` : nothing}</p>
      ${turn.check ? html`<p class="help" aria-live="polite">${turn.check}</p>` : nothing}`}`,
  $("#media-fallback-turn"));
}
loadTurnProviders();

$("#media-fallback").addEventListener("change", (ev) => { view.draft.media.fallback_stun = ev.target.checked; });
$("#media-mic-test").addEventListener("click", () => (media.running === "microphone" ? stopMediaTest() : startMediaTest("microphone")));
$("#media-camera-test").addEventListener("click", () => (media.running === "camera" ? stopMediaTest() : startMediaTest("camera")));
$("#media-speaker-test").addEventListener("click", () => startMediaTest("speaker"));
$("#media-listen").addEventListener("change", () => { if (media.running === "microphone") startMediaTest("microphone"); });
window.addEventListener("beforeunload", stopMediaTest);

// ------------------------------------------------------------------ dodatki: skórki, emotikony, dźwięki

/** Przezroczystość Fluent – tylko Windows (co daje system – z `skin_style`), czynna przy wyglądzie systemowym. */
let blurSupport = false;
let fluentSupport = { acrylic: false, mica: false, mica_alt: false };
invoke("skin_style").then((s) => { fluentSupport = s.fluent_support || fluentSupport; blurSupport = s.blur_support === true; renderFluent(); }).catch(() => {});

function renderFluent() {
  $("#blur-box").hidden = !blurSupport;
  if (blurSupport && view.draft) {
    $("#blur").checked = view.draft.appearance.blur === true;
    $("#blur").disabled = !view.draft.appearance.system;
    $("#blur-help").textContent = view.draft.appearance.system ? "" : tr("Tylko przy wyglądzie systemowym.");
  }
  const box = $("#fluent-box");
  box.hidden = !fluentSupport.acrylic;
  if (box.hidden || !view.draft) return;
  const sel = $("#fluent");
  const ok = { none: true, acrylic: fluentSupport.acrylic, mica: fluentSupport.mica, "mica-alt": fluentSupport.mica_alt };
  for (const o of sel.options) o.disabled = !ok[o.value];
  sel.value = view.draft.appearance.fluent;
  sel.disabled = !view.draft.appearance.system;
  $("#fluent-help").textContent = !view.draft.appearance.system ? tr("Tylko przy wyglądzie systemowym.")
    : !fluentSupport.mica ? tr("Mica i Mica Alt wymagają Windows 11 – zapisana wartość działa jak Acrylic.") : "";
}
$("#blur").addEventListener("change", (ev) => {
  if (view.draft) view.draft.appearance.blur = ev.target.checked;
});
$("#fluent").addEventListener("change", (ev) => {
  if (view.draft) view.draft.appearance.fluent = ev.target.value;
});

const addons = { skin: [], emoticons: [], sounds: [], events: [], emotPicked: null };

async function loadAddons() {
  try {
    const [skin, emoticons, sounds, sv, pl] = await Promise.all([
      invoke("addon_list", { kind: "skin" }), invoke("addon_list", { kind: "emoticons" }),
      invoke("addon_list", { kind: "sounds" }), invoke("sounds_view"), invoke("plugin_list")]);
    Object.assign(addons, { skin, emoticons, sounds, events: sv.events, skinSounds: sv.skin_sounds === true });
    AddonsPage.update({ skin, emoticons, sounds, plugins: pl });
  } catch (e) {
    notice(e);
  }
  renderAddons();
}

const addonLine = (a) => html`<span class="addon-name">${a.name}${a.version ? ` ${a.version}` : ""}</span>
  <span class="addon-meta">${a.error || [a.author, a.description].filter(Boolean).join(" – ")}</span>`;

// Strona „Dodatki” (settings-addons.js): „Użyj” zapisuje wybór od razu, bez pozostałych zmian czekających w szkicu
// na OK; „w użyciu” – według zapisanych ustawień, nie szkicu.
AddonsPage.init({
  inUse(kind, a) {
    const s = view.settings;
    if (!s) return false;
    if (kind === "skin") return !s.appearance.system && s.skin === a.id;
    return kind === "emoticons" ? s.emoticons.sets.includes(a.id) : s.sounds.set === a.id;
  },
  async use(kind, a) {
    if (kind === "skin") {
      await saveAddons({ skin: a.id });
      const want = await suggestedSets(a, view.settings);
      if (want) await saveAddons(want);
    } else await saveAddons(kind === "emoticons" ? { sets: firstSet(a.id, view.settings.emoticons.sets) } : { sound: a.id });
  },
});

/** Zestaw emotikon na początek kolejności. */
const firstSet = (id, sets) => [id, ...sets.filter((x) => x !== id)];

/** Zapis wyboru dodatków {skin, sets, sound} z pominięciem szkicu; szkic dostaje te same wartości. */
async function saveAddons({ skin, sets, sound }) {
  const now = await invoke("settings_get");
  const patch = {};
  if (skin) {
    patch.appearance = { ...now.appearance, system: false };
    if (skin !== now.skin) patch.skin = skin;
  }
  if (sets) patch.emoticons = { ...now.emoticons, sets };
  if (sound) patch.sounds = { ...now.sounds, set: sound };
  view.settings = await invoke("settings_update", { patch });
  const d = view.draft;
  if (d && skin) { d.skin = skin; d.appearance.system = false; }
  if (d && sets) d.emoticons.sets = [...sets];
  if (d && sound) d.sounds.set = sound;
  renderAddons();
}

function renderAddons() {
  AddonsPage.render();
  if (!view.draft) return;
  const d = view.draft;
  // Pierwsza pozycja – wygląd systemowy (bez skórki); wybrana skórka zostaje zapamiętana pod spodem.
  const system = d.appearance.system;
  const pickSkin = (a) => {
    if (a.error) return;
    const changed = d.skin !== a.id || d.appearance.system;
    d.skin = a.id;
    d.appearance.system = false;
    renderAddons();
    if (changed) offerSuggested(a);
  };
  const skinRow = (a, on, run) => html`<li class=${classMap({ picked: on, broken: !!a.error })} @click=${run}><input type="radio"
    name="skin" tabindex="-1" .checked=${live(on)} ?disabled=${!!a.error}>${addonLine(a)}</li>`;
  render(html`${skinRow({ name: tr("Wygląd systemowy (bez skórki)"),
    description: tr("barwy, czcionka i kontrolki systemu, jasny lub ciemny motyw według systemu") }, system,
  () => { d.appearance.system = true; renderAddons(); })}
    ${repeat(addons.skin, (a) => a.id, (a) => skinRow(a, !system && a.id === d.skin, () => pickSkin(a)))}`, $("#skin-list"));
  renderFluent();
  renderSkinPreview();

  // Zestawy emotikon: włączone w kolejności priorytetu, potem pozostałe (usunięte z dysku – pomijane).
  d.emoticons.sets = d.emoticons.sets.filter((id) => addons.emoticons.some((a) => a.id === id && !a.error));
  const sets = d.emoticons.sets;
  const ordered = [...sets.map((id) => addons.emoticons.find((a) => a.id === id)).filter(Boolean),
    ...addons.emoticons.filter((a) => !sets.includes(a.id))];
  const setEmoticons = (a, on) => {
    if (on) sets.push(a.id); else d.emoticons.sets = sets.filter((x) => x !== a.id);
    renderAddons();
  };
  render(repeat(ordered, (a) => a.id, (a) => html`<li class=${classMap({ picked: a.id === addons.emotPicked, broken: !!a.error })}
    @click=${() => { addons.emotPicked = a.id; renderAddons(); }}><input type="checkbox" .checked=${live(sets.includes(a.id))}
    ?disabled=${!!a.error} @click=${(ev) => ev.stopPropagation()} @change=${(ev) => setEmoticons(a, ev.currentTarget.checked)}>${addonLine(a)}</li>`),
  $("#emot-list"));

  render(addons.sounds.filter((a) => !a.error).map((a) => html`<option value=${a.id}>${a.name}</option>`), $("#sound-set"));
  $("#sound-set").value = d.sounds.set;
  $("#sound-skin-note").textContent = addons.skinSounds
    ? tr("– grają tam, gdzie wybrany zestaw nie ma swojego dźwięku")
    : tr("– aktywna skórka ich nie ma");
  const mute = (e, on) => {
    d.sounds.muted = d.sounds.muted.filter((x) => x !== e.id);
    if (!on) d.sounds.muted.push(e.id);
  };
  render(repeat(addons.events, (e) => e.id, (e) => html`<li><label class="check"><input type="checkbox"
    .checked=${live(!d.sounds.muted.includes(e.id))} @change=${(ev) => mute(e, ev.currentTarget.checked)}>${e.label}</label><button
    type="button" class="button small" @click=${() => invoke("sound_test", { event: e.id }).catch(notice)}>${tr("Graj")}</button></li>`), $("#sound-events"));
}

document.addEventListener("click", (ev) => {
  const a = ev.target.closest("[data-addon]");
  if (a) {
    if (a.dataset.addon === "install") Hejka.pickPackage();
    return;
  }
  const m = ev.target.closest("[data-emot]");
  if (!m || !view.draft) return;
  const sets = view.draft.emoticons.sets;
  const i = sets.indexOf(addons.emotPicked);
  const j = i + (m.dataset.emot === "up" ? -1 : 1);
  if (i < 0 || j < 0 || j >= sets.length) return;
  [sets[i], sets[j]] = [sets[j], sets[i]];
  renderAddons();
});

/** Polecane zestawy skórki (`skin.suggests`): zainstalowane i jeszcze nie wybrane w `now` (ustawienia albo
 * szkic) – pytanie, czy włączyć je razem ze skórką. Zwraca {sets, sound} do ustawienia albo `null`. */
async function suggestedSets(skin, now) {
  const want = skin.suggests || {};
  const pick = (list, id) => id && list.find((x) => x.id === id && !x.error);
  const emot = pick(addons.emoticons, want.emoticons);
  const snd = pick(addons.sounds, want.sounds);
  const names = [
    emot && now.emoticons.sets[0] !== emot.id ? tr("emotikony „{name}”", { name: emot.name }) : null,
    snd && now.sounds.set !== snd.id ? tr("dźwięki „{name}”", { name: snd.name }) : null,
  ].filter(Boolean);
  if (!names.length) return null;
  if (!await confirm(tr("Polecane zestawy"), tr("Skórka „{skin}” poleca {sets}. Czy włączyć je też?", { skin: skin.name,
    sets: names.length > 1 ? tr("{first} i {second}", { first: names[0], second: names[1] }) : names[0] }))) return null;
  return { sets: emot ? firstSet(emot.id, now.emoticons.sets) : null, sound: snd ? snd.id : null };
}

/** Skórka wybrana na stronie „Skórki”: polecane zestawy trafiają do szkicu (zapis z OK / Zastosuj). */
async function offerSuggested(skin) {
  const want = await suggestedSets(skin, view.draft);
  if (!want) return;
  if (want.sets) view.draft.emoticons.sets = want.sets;
  if (want.sound) view.draft.sounds.set = want.sound;
  renderAddons();
}

// Podgląd skórki: zrzut z paczki (`skin.preview`, rdzeń sprawdza plik i zwraca adres data:);
// wzór – strona „Kompozycje” AQQ 3.0 z przełącznikiem rodzaju podglądu. Wygląd systemowy nie ma
// zrzutu – rysunek w barwach systemu (`--sys-*`, `.sys-preview` w system.css).
const preview = { kind: "list", cache: new Map(), shown: "" };
const systemPreview = () => (preview.kind === "list" ? html`
  <div class="sp-bar"><span class="sp-dot"></span>${tr("Dostępny")}</div>
  <div class="sp-group">${tr("Znajomi")}</div>
  <div class="sp-contact picked"><span class="sp-dot"></span>Ania</div>
  <div class="sp-contact"><span class="sp-dot away"></span>Bartek</div>
  <div class="sp-contact"><span class="sp-dot off"></span>Celina</div>` : html`
  <div class="sp-bar"><span class="sp-dot"></span>Ania</div>
  <div class="sp-messages"><p><b>Ania</b><br>${tr("Cześć!")}</p><p><b>${tr("Ja")}</b><br>${tr("Cześć!")}</p></div>
  <div class="sp-write"><span>${tr("Wiadomość")}</span><span>${tr("Wyślij")}</span></div>`);
async function renderSkinPreview() {
  const d = view.draft;
  const img = $("#skin-preview");
  const none = $("#skin-nopreview");
  $("#skin-preview-kind").textContent = preview.kind === "list" ? tr("Podgląd: lista") : tr("Podgląd: rozmowa");
  $("#skin-customize").disabled = d.appearance.system;
  const sys = $("#sys-preview");
  sys.hidden = !d.appearance.system;
  render(d.appearance.system ? systemPreview() : nothing, sys);
  none.hidden = d.appearance.system || !img.hidden;
  const skin = d.appearance.system ? null : addons.skin.find((a) => a.id === d.skin && !a.error);
  const key = skin && (skin.previews || []).includes(preview.kind) ? `${skin.id}/${preview.kind}` : "";
  if (key === preview.shown) return;
  preview.shown = key;
  let uri = null;
  if (key) {
    if (!preview.cache.has(key)) {
      try {
        preview.cache.set(key, await invoke("skin_preview", { id: skin.id, kind: preview.kind }));
      } catch (e) {
        preview.cache.set(key, null);
        notice(e);
      }
    }
    if (preview.shown !== key) return; // w międzyczasie wybrano inną skórkę
    uri = preview.cache.get(key);
  }
  img.hidden = !uri;
  if (uri) img.src = uri; else img.removeAttribute("src");
  none.hidden = !!uri || d.appearance.system;
}
$("#skin-preview-kind").addEventListener("click", () => {
  preview.kind = preview.kind === "list" ? "chat" : "list";
  renderSkinPreview();
});
$("#skin-customize").addEventListener("click", () => invoke("open_appearance").catch(notice));

// Okno „Dostosuj wygląd” zapisuje styl okna głównego i kolorystykę – szkic przejmuje je, żeby
// „Zastosuj” w Ustawieniach ich nie cofnął.
listen("settings-changed", async () => {
  try {
    const fresh = await invoke("settings_get");
    if (view.draft) {
      view.draft.appearance.main_style = fresh.appearance.main_style;
      view.draft.appearance.colors = fresh.appearance.colors;
    }
    if (view.settings) {
      view.settings.appearance.main_style = fresh.appearance.main_style;
      view.settings.appearance.colors = fresh.appearance.colors;
    }
  } catch (_) { /* bez zmian */ }
});

listen("addons-changed", async () => {
  preview.cache.clear();
  preview.shown = "";
  // Zmiany z instalatora: ustawienia mogły się zmienić (włączony dodatek), szkic zostaje dla reszty.
  try {
    const fresh = await invoke("settings_get");
    view.settings = fresh;
    if (view.draft) {
      view.draft.skin = fresh.skin;
      view.draft.emoticons.sets = fresh.emoticons.sets;
      view.draft.sounds.set = fresh.sounds.set;
    }
  } catch (_) { /* bez zmian */ }
  loadAddons();
});

listen("plugins-changed", loadAddons);

// ------------------------------------------------------------------ konta

async function loadAccounts() {
  try {
    [view.accounts, view.protocols] = await Promise.all([invoke("accounts_list"), invoke("protocol_list")]);
  } catch (e) {
    notice(e);
  }
  if (view.picked >= view.accounts.length) view.picked = view.accounts.length - 1;
  if (view.picked < 0 && view.accounts.length) view.picked = 0;
  renderAccounts();
}

const TLS = { start_tls: tr("wybierane samo (zalecane)"), direct: tr("TLS bezpośrednio"), none: tr("bez szyfrowania (tylko lokalnie)") };

function renderAccounts() {
  $("#accounts-empty").hidden = view.accounts.length > 0;
  $("#account-list").hidden = view.accounts.length === 0;
  // Otwarcie: dwuklik, na telefonie dotknięcie (razem z wyborem).
  const touch = Hejka.openEvent() === "click";
  const pick = (a, i) => {
    view.picked = i;
    renderAccounts();
    if (touch) editAccount(a);
  };
  render(repeat(view.accounts, (a) => a.id, (a, i) => html`<li class=${i === view.picked ? "picked" : nothing} @click=${() => pick(a, i)}
    @dblclick=${() => { if (!touch) editAccount(a); }}><span>${accountLabel(a)}</span><span class="account-flags">${[
    a.auto_connect ? tr("łącz przy starcie") : "", a.has_password || !Hejka.needsPassword(protocolOf(a.protocol)) ? "" : tr("bez hasła")].filter(Boolean).join(", ")}</span></li>`), $("#account-list"));
}

const picked = () => view.accounts[view.picked];

/** Sieć konta z wtyczki (opis z `protocol_list`); `undefined` – konto Jabber. */
const protocolOf = (id) => (view.protocols || []).find((p) => p.id === id);

/** Konto na liście: Jabber – adres z zasobem, sieć z wtyczki – „GG: 12345”. */
function accountLabel(a) {
  if (!a.protocol) return `${a.jid}/${a.resource}`;
  const p = protocolOf(a.protocol);
  return `${p ? p.name : a.protocol}: ${Hejka.accountLogin(a.jid)}${p && !p.enabled ? ` ${tr("(wtyczka wyłączona)")}` : ""}`;
}

/** Pola konta sieci z wtyczki (wzór: konto GG w ustawieniach wtyczki sieci GG AQQ). */
function protocolFields(p, a) {
  return [
    { name: "jid", label: p.login.label, value: a ? Hejka.accountLogin(a.jid) : "", max: p.login.max },
    a || p.password === "none" ? null : { name: "password", label: Hejka.passwordLabel(p), type: "password", max: 1024 },
    { name: "host", label: tr("Serwer (puste – domyślny sieci)"), value: a && a.host ? a.host : "", max: 253 },
    { name: "port", label: tr("Port"), value: a && a.port ? String(a.port) : "", max: 5 },
    { name: "auto_connect", label: tr("Łącz przy starcie"), type: "checkbox", value: a ? a.auto_connect : true },
    // Strony sieci (wzór: rejestracja i przypomnienie hasła w ustawieniach konta GG).
    ...Hejka.protocolLinkFields(p, a ? ["password", "account"] : ["register", "password"]),
  ].filter(Boolean);
}

/** Pola formularza konta sieci z wtyczki → AccountDraft (identyfikator sprawdza rdzeń). */
function protocolDraftOf(p, v) {
  let port = null;
  if (v.port.trim()) {
    port = Number(v.port);
    if (!Number.isInteger(port) || port < 1 || port > 65535) throw tr("Port musi być liczbą od 1 do 65535");
  }
  return { jid: v.jid, protocol: p.id, host: v.host.trim() || null, port, auto_connect: v.auto_connect };
}

/** Szkic z zapisanego konta (np. przy zmianie hasła) – bez zmian danych. */
function draftFromAccount(a) {
  if (a.protocol) {
    return { jid: a.jid, protocol: a.protocol, host: a.host || null, port: a.port || null,
      auto_connect: a.auto_connect };
  }
  return draftOf({ ...a, priority: String(a.priority), host: a.host || "", port: a.port ? String(a.port) : "" });
}

function accountFields(a) {
  return [
    { name: "jid", label: tr("Identyfikator"), value: a ? a.jid : "", placeholder: tr("nazwa@serwer.pl"), max: 3071 },
    a ? null : { name: "password", label: tr("Hasło"), type: "password", max: 1024 },
    { name: "resource", label: tr("Zasób"), value: a ? a.resource : "Hejka", max: 1023 },
    { name: "priority", label: tr("Priorytet (−128…127)"), value: a ? String(a.priority) : "0", max: 4 },
    { name: "host", label: tr("Serwer (puste – z DNS)"), value: a && a.host ? a.host : "", max: 253 },
    { name: "port", label: tr("Port (puste – 5222)"), value: a && a.port ? String(a.port) : "", max: 5 },
    { name: "tls", label: tr("Szyfrowanie"), type: "select", value: a ? a.tls : "start_tls",
      options: Object.entries(TLS) },
    { name: "auto_connect", label: tr("Łącz przy starcie"), type: "checkbox", value: a ? a.auto_connect : true },
  ].filter(Boolean);
}

/** Pola formularza → AccountDraft; liczby sprawdza tu, resztę rdzeń. */
function draftOf(v) {
  const priority = Number(v.priority || 0);
  if (!Number.isInteger(priority) || priority < -128 || priority > 127) throw tr("Priorytet musi być liczbą od −128 do 127");
  let port = null;
  if (v.port.trim()) {
    port = Number(v.port);
    if (!Number.isInteger(port) || port < 1 || port > 65535) throw tr("Port musi być liczbą od 1 do 65535");
  }
  return { jid: v.jid, resource: v.resource, priority, host: v.host.trim() || null, port,
    tls: v.tls, auto_connect: v.auto_connect };
}

async function addAccount() {
  // Kreator kont (forms.js; wzór: kreator kont – „Chcę założyć nowe konto Jabber” albo „dodać już
  // istniejące”), także sieci z wtyczek protokołowych (np. GG).
  const nets = (view.protocols || []).filter((p) => p.enabled);
  if (await HejkaForms.accountWizard(nets) !== null) await loadAccounts();
}

/** Własne okno konta wtyczki; `false` – pokaż okno programu. */
async function pluginAccountWindow(a, window) {
  const p = a.protocol && protocolOf(a.protocol);
  if (!p || (await Hejka.accountWindow(p, window, a.id)).status === "default") return false;
  await loadAccounts();
  return true;
}

async function editAccount(a) {
  if (!a) return;
  const p = a.protocol && protocolOf(a.protocol);
  if (a.protocol && !p) return notice(tr("Konto sieci „{protocol}” – wtyczka tej sieci nie jest zainstalowana.", { protocol: a.protocol }));
  if (await pluginAccountWindow(a, "edit")) return;
  await ask({ title: tr("Edycja konta"), fields: p ? protocolFields(p, a) : accountFields(a),
    text: tr("Zmiany obowiązują od następnego połączenia (połączone konto zostanie rozłączone)."),
    validate: async (v) => {
      try {
        await invoke("account_update", { id: a.id, account: p ? protocolDraftOf(p, v) : draftOf(v),
          password: null });
        return null;
      } catch (e) {
        return e;
      }
    } });
  await loadAccounts();
}

/** Sieć bez haseł – zamiast okna hasła komunikat. */
function noPasswords(a) {
  const p = protocolOf(a.protocol);
  if (p?.password !== "none") return false;
  notice(tr("Sieć {name} nie używa haseł.", { name: p.name }));
  return true;
}

async function changePassword(a) {
  if (!a || await pluginAccountWindow(a, "password") || noPasswords(a)) return;
  await ask({ title: tr("Zmień hasło"),
    text: tr("Hasło zapamiętane dla {jid} w programie (bez zmiany na serwerze).", { jid: a.jid }),
    fields: [{ name: "password", label: tr("Hasło"), type: "password", max: 1024 }],
    validate: async (v) => {
      try {
        await invoke("account_update", { id: a.id, account: draftFromAccount(a), password: v.password });
        return null;
      } catch (e) {
        return e;
      }
    } });
  await loadAccounts();
}

async function changeServerPassword(a) {
  if (!a || await pluginAccountWindow(a, "password") || noPasswords(a)) return;
  if (a.protocol) return networkPage(a, tr("Zmień hasło na serwerze"), tr("Hasło konta {net} zmienisz na stronie sieci."));
  await ask({ title: tr("Zmień hasło na serwerze"),
    text: tr("Nowe hasło konta {jid} zostanie ustawione na serwerze (konto musi być połączone). Zapamiętane hasło zmieni się po potwierdzeniu serwera.", { jid: a.jid }),
    fields: [{ name: "password", label: tr("Nowe hasło"), type: "password", max: 1024 },
      { name: "again", label: tr("Powtórz hasło"), type: "password", max: 1024 }],
    validate: async (v) => {
      if (!v.password) return tr("Podaj nowe hasło");
      if (v.password !== v.again) return tr("Hasła się różnią");
      try {
        await invoke("account_password_change", { account: a.id, password: v.password });
        return null;
      } catch (e) {
        return e;
      }
    } });
}

// ------------------------------------------------------------------ bezpieczeństwo i proxy

let certPicked = -1;
async function renderSecurity() {
  if (!view.draft) return;
  const certs = view.draft.network.trusted_certs;
  render(certs.map((c, i) => html`<li class=${i === certPicked ? "picked" : nothing}
    @click=${() => { certPicked = i; renderSecurity(); }}><span class="mono">${c}</span></li>`), $("#cert-list"));
  $("#cert-empty").hidden = certs.length > 0;
  $("#cert-remove").disabled = certPicked < 0;
  $("#cert-clear").disabled = !certs.length;
  try {
    const p = await invoke("proxy_status");
    $("#proxy-password-state").textContent = p.has_password ? tr("Hasło jest zapamiętane (puste pole – bez zmian).") : tr("Hasło nie jest zapamiętane.");
  } catch (e) {
    notice(e);
  }
}
$("#cert-remove").addEventListener("click", () => {
  if (certPicked < 0) return;
  view.draft.network.trusted_certs.splice(certPicked, 1);
  certPicked = -1;
  renderSecurity();
});
$("#cert-clear").addEventListener("click", async () => {
  if (!await confirm(tr("Wyczyść listę"), tr("Czy na pewno usunąć wszystkie zaufane certyfikaty? Zmiana działa po OK albo Zastosuj."))) return;
  view.draft.network.trusted_certs = [];
  certPicked = -1;
  renderSecurity();
});
$("#statuses-clear").addEventListener("click", async () => {
  if (!await confirm(tr("Wyczyść opisy"), tr("Czy na pewno usunąć zapamiętane opisy? Zmiana działa po OK albo Zastosuj."))) return;
  view.draft.statuses.recent = [];
});

/** Zmiana na serwerze sieci z wtyczki – tylko na stronie konta sieci (wzór: „Zmiana awatara jest możliwa
 * tylko przez serwis WWW… Czy chcesz przejść do serwisu?” wtyczki GG). Sieć bez strony konta – komunikat. */
async function networkPage(a, title, text) {
  const p = protocolOf(a.protocol);
  const net = p ? p.name : a.protocol;
  const what = text.replace("{net}", net);
  if (!p || !(p.links || []).includes("account")) return notice(`${what} ${tr("Ta sieć nie podała adresu strony konta.")}`);
  if (!await confirm(title, `${what} ${tr("Czy otworzyć stronę konta {net} w przeglądarce?", { net })}`)) return;
  invoke("protocol_link_open", { id: p.id, kind: "account" }).catch(notice);
}

async function removeAccount(a) {
  if (!a || await pluginAccountWindow(a, "remove")) return;
  // Konto sieci z wtyczki usuwa się z serwera na stronie sieci – w oknie tylko usunięcie z programu.
  const p = a.protocol ? protocolOf(a.protocol) : null;
  const v = await ask({
    title: tr("Usuń konto"),
    text: [tr("Czy na pewno usunąć konto {jid} z programu?", { jid: a.jid }), a.protocol
      ? tr("Konto w sieci {net} zostaje – usuniesz je na stronie sieci.", { net: p ? p.name : a.protocol }) : ""].filter(Boolean).join(" "),
    fields: a.protocol ? [] : [{ name: "server", type: "checkbox", value: false,
      label: tr("Usuń konto także z serwera (nieodwracalne; konto musi być połączone)") }],
    ok: tr("Usuń"),
  });
  if (v === null) return;
  try {
    if (v.server) {
      if (!await confirm(tr("Usuń konto z serwera"), tr("Konto {jid} zniknie z serwera razem z listą kontaktów. Tego nie da się cofnąć. Kontynuować?", { jid: a.jid }))) return;
      await invoke("account_unregister", { account: a.id });
      notice(tr("Wysłano prośbę o usunięcie konta z serwera – konto zniknie z programu po potwierdzeniu."));
    } else {
      await invoke("account_remove", { id: a.id });
    }
  } catch (e) {
    notice(e);
  }
  await loadAccounts();
}

document.addEventListener("click", async (ev) => {
  const b = ev.target.closest("[data-acc]");
  if (!b) return;
  const a = picked();
  switch (b.dataset.acc) {
    case "add": return addAccount();
    case "edit": return editAccount(a);
    case "password": return changePassword(a);
    case "server-password": return changeServerPassword(a);
    case "remove": return removeAccount(a);
    case "up":
    case "down":
      if (!a) return;
      try {
        if (await invoke("account_move", { id: a.id, up: b.dataset.acc === "up" })) {
          view.picked += b.dataset.acc === "up" ? -1 : 1;
        }
      } catch (e) {
        notice(e);
      }
      return loadAccounts();
  }
});

listen("settings-page", goTo);
listen("accounts-changed", loadAccounts);

// ------------------------------------------------------------------ powiązania xmpp:

function renderAssociations(a) {
  const show = (id, on, text) => {
    $(`#${id}-state`).textContent = text;
    $(`#${id}-set`).disabled = !a.supported || on;
    $(`#${id}-unset`).disabled = !a.supported || !on;
  };
  show("assoc", a.addresses, !a.supported
    ? tr("Na tym systemie powiązanie adresów ustawia instalacja programu.")
    : a.addresses ? tr("Adresy xmpp: otwiera Hejka IM.") : tr("Adresy xmpp: otwiera inny program albo żaden."));
  show("assoc-hjk", a.packages, !a.supported
    ? tr("Na tym systemie powiązanie plików ustawia instalacja programu.")
    : a.packages ? tr("Pliki .hjk otwiera Hejka IM.") : tr("Pliki .hjk otwiera inny program albo żaden."));
}

async function loadAssociations() {
  try {
    renderAssociations(await invoke("associations"));
  } catch (e) {
    notice(e);
  }
}

for (const [id, kind] of [["assoc", "addresses"], ["assoc-hjk", "packages"]]) {
  for (const [end, register] of [["set", true], ["unset", false]]) {
    $(`#${id}-${end}`).addEventListener("click", async () => {
      try {
        renderAssociations(await invoke("associations_set", { kind, register }));
      } catch (e) {
        notice(e);
        loadAssociations();
      }
    });
  }
}

// Działanie w tle (Android): wyjątek od oszczędzania baterii; stan odświeżany po powrocie do programu.
async function loadBackground() {
  const b = await invoke("background_status").catch(() => null);
  $("#background").hidden = !b?.supported;
  if (!b?.supported) return;
  $("#background-state").textContent = b.unrestricted
    ? tr("System nie usypia programu – wiadomości docierają także przy wyłączonym ekranie.")
    : tr("System może uśpić program przy wyłączonym ekranie (oszczędzanie baterii).");
  $("#background-request").disabled = b.unrestricted;
  // Tryb każdego konta Jabbera: powiadomienia push albo stałe połączenie (z powodem) – tylko tekst.
  render((b.push?.accounts || []).map((a) => html`<li>${a.jid}: ${a.reason}</li>`), $("#background-push"));
}
listen("accounts-changed", () => loadBackground());
listen("settings-changed", () => loadBackground());
$("#background-request").addEventListener("click", () => invoke("background_request").catch(notice));
document.addEventListener("visibilitychange", () => { if (!document.hidden) loadBackground(); });

AddonsPage.render();
goTo(location.hash.slice(1) || "dashboard");
load();
loadAssociations();
loadBackground();

document.addEventListener("keydown", (ev) => {
  if (ev.key !== "Escape" || document.querySelector("dialog[open]")) return;
  // Ze strony dodatku najpierw do listy.
  if (!$("#page-addons").hidden && AddonsPage.close()) return;
  appWindow.close();
});


// ------------------------------------------------------------------ układ telefonu (etap 12d R3)
// Pulpit kategorii jako lista (K2), strona – poziom wyżej (Wstecz wraca do pulpitu). Na telefonie każda zmiana
// opcji zapisuje się od razu (bez OK/Zastosuj); strony tylko komputerowe (skróty klawiaturowe, powiązania) ukryte.
const PHONE_HIDDEN_PAGES = new Set(["hotkeys", "links"]);
function mobileLayout() {
  const M = Hejka.m;
  let timer = 0;
  // Szkic inny niż zapisane ustawienia – nie tylko pola `data-setting`: lista skórek i wygląd systemowy,
  // zestawy emotikon i ich kolejność, dźwięki zdarzeń, urządzenia, wyczyszczone listy, hasło pośrednika.
  const dirty = () => !!view.draft && (JSON.stringify(view.draft) !== JSON.stringify(view.settings)
    || !!$("#proxy-password").value || !!$("#turn-secret")?.value);
  const flush = async () => {
    clearTimeout(timer);
    timer = 0;
    return dirty() ? apply() : true;
  };
  // Po każdej zmianie i dotknięciu (słuchacze stron zmieniły już szkic) – zapis z krótkim opóźnieniem, by suwaki
  // i pola nie zapisywały przy każdym znaku; przed zamknięciem okna zaległy zapis idzie od razu.
  const later = () => {
    clearTimeout(timer);
    timer = setTimeout(() => { timer = 0; if (dirty()) apply(); }, 400);
  };
  document.addEventListener("change", later);
  document.addEventListener("click", later);
  const mv = M.view({ onClose: async () => { await flush(); appWindow.close(); } });
  const pages = [...document.querySelectorAll("#page-dashboard .link[data-page]")]
    .filter((b) => !PHONE_HIDDEN_PAGES.has(b.dataset.page))
    .map((b) => ({ id: b.dataset.page, label: b.textContent.trim(), icon: b.dataset.icon || null, btn: b }));
  const list = M.list({ label: tr("Ustawienia"),
    row: (x) => ({ title: x.label, icon: x.icon, disabled: x.btn.disabled, open: () => goTo(x.id) }) });
  list.update(pages);

  const home = $("#page-dashboard").parentNode;
  function openPage(id) {
    const x = pages.find((p) => p.id === id);
    const page = $(`#page-${id}`);
    if (!x || !page) return;
    if (mv.depth() > 1) mv.reset();
    showPage(id);
    const lv = mv.push({ title: x.label, body: [page], onGone: () => {
      // Z powrotem na miejsce – showPage i zapytania okna ją znajdują; ta sama strona otwarta od nowa
      // jeszcze w trakcie animacji jest już w nowym poziomie.
      if (lv.el.contains(page)) home.append(page);
      flush();
      if (mv.depth() < 2) showPage("dashboard"); // przejście na inną stronę już ją pokazało
    } });
  }
  // Odnośniki do innych stron z wnętrza strony (np. „Dodatki…”) – na telefonie jako nowy poziom.
  document.addEventListener("click", (ev) => {
    const b = ev.target.closest(".m-level [data-page]");
    if (!b || b.disabled) return;
    ev.stopImmediatePropagation();
    goTo(b.dataset.page);
  }, true);
  mv.push({ title: tr("Ustawienia"), body: [list.el] });
  AddonsPage.mobile(mv);
  goPage = openPage;
  if (location.hash.length > 1) goTo(location.hash.slice(1));
}
Hejka.m.whenActive(mobileLayout);
