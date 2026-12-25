// Rozmowa audio/video (wzór: frmVOIP – „Rozmawiasz z:”, czas rozmowy, „Głośność”, „Zakończ”; układ jak
// w dzisiejszych komunikatorach – scena z obrazem rozmówcy albo dużym awatarem, okrągłe przyciski).
// Media – WebRTC w tym oknie; sygnalizacja przez rdzeń (Jingle RTP, XEP-0353): oferta, odpowiedź
// i kandydaci idą komendami `call_sdp` / `call_candidate`, od rozmówcy – zdarzeniem „call-event”.
// Rozmówca, stan i przyciski – szablon Lit ze stanu `ui` (lit.js); elementy mediów są stałe w call.html.
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const view = {
  call: null,
  pc: null,
  local: null,
  servers: null,
  // Kandydaci rozmówcy przed jego opisem sesji – dodawani po `setRemoteDescription`.
  pending: [],
  remoteSet: false,
  started: 0,
  timer: null,
  ended: false,
  // Zdarzenia przed przygotowaniem WebRTC (np. oferta przed mikrofonem).
  queue: [],
  ready: false,
  // Linux: dźwięk i obraz natywnie (GStreamer) – WebKitGTK z Debiana nie ma WebRTC; obraz
  // przychodzi klatkami JPEG („native-frame” z numerem, obraz – adres `hejkaframe:`).
  native: false,
};

/** Stan widoku: rozmówca, napis stanu, czas, przełączniki i to, czy widać obraz rozmówcy. */
const ui = {
  name: "", jid: "", avatar: null,
  status: tr("Łączenie…"), time: "", outgoing: false,
  muted: false, cameraOff: false, hasCamera: false, volume: 100, remoteVideo: false,
};

/** Okrągły przycisk z ikoną (maska ze zmiennej `--hk-icon-<nazwa>`, jak okienko dzwonienia – CSP bez `style`). */
function button({ cls = "", icon, label, title, pressed, disabled, onClick }) {
  const { html, ref, nothing } = Lit;
  return html`<button type="button" class=${`call-button ${cls}`} title=${title || label} aria-label=${title || label}
    aria-pressed=${pressed === undefined ? nothing : String(pressed)} ?disabled=${disabled} @click=${onClick}>
    <span class="call-circle" aria-hidden="true"
      ${ref((el) => { if (el) el.style.setProperty("--call-icon", `var(--hk-icon-${icon})`); })}></span>
    <span class="call-label">${label}</span>
  </button>`;
}

function draw() {
  const { html, render, nothing } = Lit;
  const ended = view.ended;
  const calling = !ended && !view.started && ui.outgoing;
  const state = ended || !view.started ? ui.status : ui.time;
  const initial = (String(ui.name || "?").trim().match(/\p{L}|\p{N}/u) || ["?"])[0].toUpperCase();
  document.body.classList.toggle("has-video", ui.remoteVideo && !ended);
  render(html`
    ${ui.remoteVideo && !ended
      ? html`<header class="call-top"><b>${ui.name}</b><span>${state}</span></header><div class="call-spacer"></div>`
      : html`<section class=${`call-info${calling ? " calling" : ""}${ended ? " ended" : ""}`}>
        <div class="ring-avatar" aria-hidden="true"><span class="ring-wave"></span><span class="ring-wave ring-wave-late"></span><span
          class="ring-initial">${initial}</span>${ui.avatar || nothing}</div>
        <h1 class="call-name" title=${ui.name}>${ui.name}</h1>
        ${ui.jid && ui.jid !== ui.name ? html`<p class="call-jid" title=${ui.jid}>${ui.jid}</p>` : nothing}
        <p class="call-state" aria-live="polite">${state}</p>
      </section>`}
    ${ended ? nothing : html`<label class="call-volume" title=${tr("Głośność rozmówcy")}><span class="call-volume-icon" aria-hidden="true"
        ${Lit.ref((el) => { if (el) el.style.setProperty("--call-icon", "var(--hk-icon-sound)"); })}></span>
      <input type="range" min="0" max="100" .value=${String(ui.volume)} aria-label=${tr("Głośność rozmówcy")} @input=${setVolume}></label>`}
    ${ended && view.retry ? html`<p class="call-retry">${tr("Ponawiam połączenie przez zapasowy serwer TURN")}
      <b>${view.fallback}</b>${view.retryIn ? ` ${tr("za {seconds} s", { seconds: view.retryIn })}` : "…"}. ${tr("Dźwięk i obraz (zaszyfrowane) przejdą przez ten serwer.")}</p>` : nothing}
    <footer class="call-controls">${ended
      ? html`${view.retry ? button({ cls: "call-retry-button", icon: "call", label: tr("Połącz teraz"),
          title: tr("Zadzwoń ponownie przez {fallback}", { fallback: view.fallback }), onClick: retryRelay }) : nothing}
        ${view.retry ? button({ icon: "close", label: tr("Nie ponawiaj"), title: tr("Nie łącz przez zapasowy serwer"),
          onClick: cancelRetry }) : nothing}
        ${button({ cls: "call-close", icon: "close", label: tr("Zamknij"), onClick: () => appWindow.close() })}`
      : html`
        ${button({ icon: ui.muted ? "mic-off" : "microphone", label: ui.muted ? tr("Wyciszony") : tr("Mikrofon"),
          title: ui.muted ? tr("Włącz mikrofon") : tr("Wycisz mikrofon"), pressed: ui.muted, onClick: toggleMute })}
        ${button({ cls: "call-end", icon: "call-end", label: tr("Rozłącz się"), title: tr("Zakończ rozmowę"), onClick: hangup })}
        ${ui.hasCamera ? button({ icon: ui.cameraOff ? "camera-off" : "call-video", label: tr("Kamera"),
          title: ui.cameraOff ? tr("Włącz kamerę") : tr("Wyłącz kamerę"), pressed: ui.cameraOff, onClick: toggleCamera })
          : html`<span class="call-button call-slot" aria-hidden="true"></span>`}`}
    </footer>`, $("#call-ui"));
}

function status(text) {
  ui.status = text;
  draw();
}

function tick() {
  if (!view.started) return;
  const s = Math.floor((Date.now() - view.started) / 1000);
  const p = (n) => String(n).padStart(2, "0");
  ui.time = `${p(Math.floor(s / 3600))}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}`;
  draw();
}

/** Rozmowa połączona: licznik czasu od teraz. */
function connected() {
  if (!view.started) {
    view.started = Date.now();
    view.timer = setInterval(tick, 500);
  }
  tick();
}

/** Serwery STUN/TURN konta (XEP-0215) → `iceServers` WebRTC. */
function iceServers(list) {
  return (list || []).map((s) => {
    const host = s.host.includes(":") && !s.host.startsWith("[") ? `[${s.host}]` : s.host;
    const port = s.port ? `:${s.port}` : "";
    const transport = s.kind !== "stun" && s.transport ? `?transport=${s.transport}` : "";
    const entry = { urls: `${s.kind}:${host}${port}${transport}` };
    if (s.username) entry.username = s.username;
    if (s.password) entry.credential = s.password;
    return entry;
  });
}

/** Urządzenia z ustawień („Kamera i mikrofon”): `deviceId` widoku albo puste – domyślne systemu. */
async function chosenDevices() {
  const s = await invoke("settings_get").catch(() => null);
  return (s && s.media) || { microphone: "", speaker: "", camera: "" };
}

/** Ograniczenie dla `getUserMedia`: wybrane urządzenie (gdy go nie ma – widok weźmie inne) albo dowolne. */
const pick = (id) => (id ? { deviceId: { ideal: id } } : true);

async function media() {
  const dev = await chosenDevices();
  view.speaker = dev.speaker || "";
  try {
    return await navigator.mediaDevices.getUserMedia({ audio: pick(dev.microphone), video: view.call.video && pick(dev.camera) });
  } catch (e) {
    // Bez kamery – sam dźwięk (wzór: rozmowa głosowa).
    if (view.call.video) {
      try {
        notice(tr("Kamera niedostępna – rozmowa tylko głosowa."));
        return await navigator.mediaDevices.getUserMedia({ audio: pick(dev.microphone) });
      } catch {
        // dalej – błąd mikrofonu
      }
    }
    throw new Error(tr("Nie wykryto mikrofonu albo brak do niego dostępu ({error}).", { error: e.message || e }));
  }
}

/** Typ kandydata z linii SDP (`typ host|srflx|prflx|relay`). */
const candType = (line) => {
  const f = String(line || "").split(" ");
  const t = (/ typ (\w+)/.exec(line || "") || [])[1] || "?";
  return `${t}${f[4] && f[4].includes(":") ? "6" : f[4] && f[4].endsWith(".local") ? "m" : "4"}`;
};

/** Pary kandydatów z `getStats` (najwyżej 6): typy, stan, wysłane sprawdzenia / odpowiedzi. */
async function pairsText(pc) {
  try {
    const st = await pc.getStats();
    const c = {};
    st.forEach((r) => { if (r.type === "local-candidate" || r.type === "remote-candidate") c[r.id] = r; });
    const fam = (r) => (r && r.address && r.address.includes(":") ? "6" : "4");
    const out = [];
    st.forEach((r) => {
      if (r.type !== "candidate-pair" || out.length >= 6) return;
      const l = c[r.localCandidateId], rm = c[r.remoteCandidateId];
      out.push(`${l ? l.candidateType + fam(l) : "?"}→${rm ? rm.candidateType + fam(rm) : "?"} ${r.state} ${r.requestsSent || 0}/${r.responsesReceived || 0}/${r.requestsReceived || 0}`);
    });
    return out.length ? ` ${tr("Pary (wysł./odp./odebr.): {pairs}.", { pairs: out.join("; ") })}` : ` ${tr("Brak par adresów.")}`;
  } catch {
    return "";
  }
}
const diag = { local: {}, remote: {}, errors: new Set() };

/** Krótka diagnoza ICE do komunikatu o błędzie: serwery, kandydaci obu stron, błędy serwerów. */
function diagText() {
  const count = (o) => Object.entries(o).map(([k, n]) => `${k} ${n}`).join(", ") || tr("brak");
  const servers = (view.servers || [])
    .map((s) => `${s.kind}${s.kind !== "stun" ? (s.username ? ` ${tr("z hasłem")}` : ` ${tr("bez hasła")}`) : ""}`).join(", ") || tr("brak");
  const errors = [...diag.errors].slice(0, 3).join("; ");
  return tr("Serwery: {servers}. Nasze adresy: {local}. Adresy rozmówcy: {remote}.",
    { servers, local: count(diag.local), remote: count(diag.remote) })
    + (errors ? ` ${tr("Błędy serwerów: {errors}.", { errors })}` : "");
}

/** Własny kandydat idzie dopiero po własnym opisie (inaczej rozmówca nie zna jeszcze sesji). */
const outQueue = [];
function sendCandidate(c) {
  if (!view.sdpSent) { outQueue.push(c); return; }
  invoke("call_candidate", { id: view.call.id, mid: c.mid, candidate: c.candidate }).catch(() => {});
}
async function sendSdp() {
  await invoke("call_sdp", { id: view.call.id, sdp: view.pc.localDescription.sdp });
  view.sdpSent = true;
  for (const c of outQueue.splice(0)) sendCandidate(c);
}

function setupPeer() {
  const pc = new RTCPeerConnection({ iceServers: iceServers(view.servers), bundlePolicy: "max-bundle" });
  for (const t of view.local.getTracks()) pc.addTrack(t, view.local);
  pc.onicecandidate = (ev) => {
    if (!ev.candidate || !ev.candidate.candidate) return;
    const t = candType(ev.candidate.candidate);
    diag.local[t] = (diag.local[t] || 0) + 1;
    sendCandidate({ mid: ev.candidate.sdpMid || "0", candidate: ev.candidate.candidate });
  };
  pc.onicecandidateerror = (ev) => {
    const host = String(ev.url || "").replace(/\?.*$/, "").slice(0, 80);
    diag.errors.add(`${host} ${ev.errorCode || ""} ${String(ev.errorText || "").slice(0, 60)}`.trim());
  };
  pc.ontrack = (ev) => {
    const stream = ev.streams[0] || new MediaStream([ev.track]);
    if (ev.track.kind === "video") {
      $("#remote-video").srcObject = stream;
      $("#remote-video").hidden = false;
      ui.remoteVideo = true;
      draw();
    } else {
      $("#remote-audio").srcObject = stream;
      // Głośnik z ustawień – gdy widok umie wybrać wyjście (`setSinkId`).
      if (view.speaker && $("#remote-audio").setSinkId) $("#remote-audio").setSinkId(view.speaker).catch(() => {});
    }
  };
  pc.onconnectionstatechange = () => {
    const s = pc.connectionState;
    if (s === "connecting") view.connecting = true;
    if (s === "connected") {
      connected();
    } else if (s === "failed") {
      pairsText(pc).then((pairs) => finish(`${tr("Błąd połączenia. Rozmowa głosowa nie mogła zostać nawiązana.")} ${diagText()}${pairs}`, true, true));
    } else if (s === "disconnected") {
      status(tr("Połączenie przerwane – próba wznowienia…"));
    }
  };
  view.pc = pc;
}

async function remoteDescription(type, sdp) {
  await view.pc.setRemoteDescription({ type, sdp });
  view.remoteSet = true;
  for (const c of view.pending.splice(0)) await addCandidate(c);
}

async function addCandidate(c) {
  if (!c.counted) {
    c.counted = true;
    const t = candType(c.candidate);
    diag.remote[t] = (diag.remote[t] || 0) + 1;
  }
  if (!view.remoteSet) { view.pending.push(c); return; }
  try {
    await view.pc.addIceCandidate({ candidate: c.candidate, sdpMid: c.mid });
  } catch {
    // Kandydat, którego WebRTC nie przyjmuje (np. inny rodzaj adresu) – pomijany.
  }
}

/** Klatka obrazu z natywnego obiegu (Linux): zdarzenie niesie numer, obraz – adres `hejkaframe:`;
 *  następna klatka dopiero po wczytaniu poprzedniej (wolniejszy widok gubi klatki, nie zalega). */
const frameLoading = { remote: false, local: false };
function showFrame(ev) {
  const which = ev.remote ? "remote" : "local";
  const img = ev.remote ? $("#remote-frame") : $("#local-frame");
  if (!Number.isSafeInteger(ev.seq) || frameLoading[which]) return;
  if (!ev.remote && ui.cameraOff) return;
  frameLoading[which] = true;
  img.onload = () => {
    frameLoading[which] = false;
    if (view.ended) return;
    img.hidden = false;
    if (ev.remote && !ui.remoteVideo) { ui.remoteVideo = true; draw(); }
  };
  img.onerror = () => { frameLoading[which] = false; };
  img.src = `hejkaframe://localhost/${which}?${ev.seq}`;
}

async function handle(ev) {
  if (view.ended) return;
  if (ev.kind === "native-frame") { showFrame(ev); return; }
  if (ev.kind === "servers") view.fallback = typeof ev.fallback === "string" ? ev.fallback.slice(0, 120) : "";
  if (ev.kind === "servers" && typeof ev.fallback_error === "string") {
    notice(tr("Zapasowy serwer TURN niedostępny – {error}", { error: ev.fallback_error.slice(0, 200) }));
  }
  if (ev.kind === "servers" && ev.reachable === false) {
    notice(tr("Brak serwera STUN/TURN – rozmowa połączy się tylko w tej samej sieci. Serwer można dodać w ustawieniach „Kamera i mikrofon”."));
  }
  if (!view.ready && !["servers", "ended", "native-state", "native-error"].includes(ev.kind)) { view.queue.push(ev); return; }
  try {
    if (view.native) return await handleNative(ev);
    switch (ev.kind) {
      case "servers":
        view.servers = ev.servers;
        await start();
        break;
      case "proceed": {
        status(tr("Łączenie…"));
        const offer = await view.pc.createOffer();
        await view.pc.setLocalDescription(offer);
        await sendSdp();
        break;
      }
      case "sdp":
        if (ev.offer) {
          await remoteDescription("offer", ev.sdp);
          const answer = await view.pc.createAnswer();
          await view.pc.setLocalDescription(answer);
          await sendSdp();
        } else {
          await remoteDescription("answer", ev.sdp);
        }
        break;
      case "candidate":
        await addCandidate(ev);
        break;
      case "ended":
        finish(ev.reason, false);
        break;
      default:
    }
  } catch (e) {
    finish(tr("Błąd połączenia. Rozmowa głosowa nie mogła zostać nawiązana. ({error})", { error: e.message || e }), true, true);
  }
}

/** Natywny dźwięk (Linux – WebKitGTK bez WebRTC): rdzeń prowadzi obieg GStreamer, okno steruje. */
async function handleNative(ev) {
  const id = view.call.id;
  switch (ev.kind) {
    case "servers": {
      const camera = await invoke("call_native_start", { id, servers: ev.servers || [] });
      view.ready = true;
      ui.hasCamera = Boolean(view.call.video && camera);
      draw();
      for (const q of view.queue.splice(0)) await handleNative(q);
      break;
    }
    case "native-notice":
      if (typeof ev.text === "string") notice(ev.text.slice(0, 300));
      break;
    case "proceed":
      status(tr("Łączenie…"));
      await invoke("call_native_offer", { id });
      break;
    case "sdp":
      await invoke("call_native_remote", { id, sdp: ev.sdp, offer: ev.offer });
      break;
    case "candidate":
      await invoke("call_native_candidate", { id, mid: ev.mid, candidate: ev.candidate });
      break;
    case "native-state":
      if (ev.state === "connected") {
        connected();
      } else if (ev.state === "failed") {
        finish(tr("Błąd połączenia. Rozmowa głosowa nie mogła zostać nawiązana."), true, true);
      } else if (ev.state === "disconnected") {
        status(tr("Połączenie przerwane – próba wznowienia…"));
      }
      break;
    case "native-error":
      finish(tr("Błąd połączenia. Rozmowa głosowa nie mogła zostać nawiązana. ({error})", { error: ev.error }), true, true);
      break;
    case "ended":
      finish(ev.reason, false);
      break;
    default:
  }
}

function nativeControls() {
  if (!view.native || !view.call || view.ended) return;
  invoke("call_native_controls", { id: view.call.id, mute: ui.muted, cameraOff: ui.cameraOff, volume: ui.volume })
    .catch(() => {});
}

/** Mikrofon (i kamera), potem WebRTC; zdarzenia, które przyszły wcześniej, idą po kolei. */
async function start() {
  if (view.pc) return;
  view.local = await media();
  const hasVideo = view.local.getVideoTracks().length > 0;
  $("#local-video").srcObject = view.local;
  $("#local-video").hidden = !hasVideo;
  ui.hasCamera = hasVideo;
  draw();
  setupPeer();
  view.ready = true;
  for (const ev of view.queue.splice(0)) await handle(ev);
}

/** Koniec rozmowy: powód w oknie (wzór: „Zakończono.”), WebRTC i urządzenia zwolnione; zostaje „Zamknij”.
 *  `failed` – połączenia nie udało się zestawić. */
function finish(reason, hangup, failed) {
  if (view.ended) return;
  view.ended = true;
  // Nieudane zestawienie (nie odrzucenie ani rozłączenie) – propozycja zapasowego TURN, gdy jest w ustawieniach.
  // Także gdy rozmówca rozłączył w trakcie łączenia (jego strona pierwsza uznała połączenie za nieudane).
  view.retry = Boolean(view.fallback && view.call && !view.started && !view.userEnded
    && (failed || view.connecting));
  if (hangup && view.call) invoke("call_hangup", { id: view.call.id }).catch(() => {});
  if (view.retry) scheduleRetry();
  if (view.pc) view.pc.close();
  if (view.local) view.local.getTracks().forEach((t) => t.stop());
  clearInterval(view.timer);
  for (const id of ["#remote-video", "#local-video", "#remote-frame", "#local-frame"]) $(id).hidden = true;
  ui.status = `${reason || tr("Zakończono.")}${view.started && ui.time ? tr("\nCzas rozmowy: {time}", { time: ui.time }) : ""}`;
  draw();
}

/** Samoczynne ponowienie przez zapasowy TURN. Dzwoniący ponawia od razu; odbierający czeka dłużej,
 *  bo zwykle to dzwoniący oddzwania (nowa rozmowa w tym czasie odwołuje odliczanie – bez dwóch
 *  rozmów naraz). Rozmowa przez zapasowy serwer nie ponawia się już (rdzeń nie podaje wtedy `fallback`). */
function scheduleRetry() {
  view.retryIn = view.call.incoming ? 8 : 2;
  view.retryTimer = setInterval(() => {
    view.retryIn -= 1;
    if (view.retryIn <= 0) retryRelay();
    else draw();
  }, 1000);
}

function cancelRetry() {
  clearInterval(view.retryTimer);
  view.retry = false;
  draw();
}

/** Ta sama rozmowa jeszcze raz, z zapasowym serwerem TURN (okno od nowa). */
async function retryRelay() {
  const c = view.call;
  clearInterval(view.retryTimer);
  if (!view.retry) return;
  view.retry = false;
  draw();
  try {
    await invoke("call_start", { account: c.account, jid: c.jid, video: Boolean(c.video), relay: true });
    location.reload();
  } catch (e) {
    ui.status = `${ui.status}\n${e.message || e}`;
    draw();
  }
}

function hangup() {
  if (view.ended) { appWindow.close(); return; }
  view.userEnded = true;
  finish(tr("Rozmowa głosowa została zakończona."), true);
}

function toggleMute() {
  if (!view.native && !view.local) return;
  ui.muted = !ui.muted;
  if (view.native) nativeControls();
  else view.local.getAudioTracks().forEach((t) => { t.enabled = !ui.muted; });
  draw();
}

function toggleCamera() {
  if (!view.native && !view.local) return;
  ui.cameraOff = !ui.cameraOff;
  if (view.native) {
    $("#local-frame").hidden = ui.cameraOff;
    nativeControls();
  } else {
    view.local.getVideoTracks().forEach((t) => { t.enabled = !ui.cameraOff; });
    $("#local-video").hidden = ui.cameraOff;
  }
  draw();
}

function setVolume(ev) {
  ui.volume = Number(ev.target.value);
  nativeControls();
  $("#remote-audio").volume = ui.volume / 100;
  $("#remote-video").volume = ui.volume / 100;
}

document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape" && view.ended) appWindow.close();
});

async function load() {
  view.native = await invoke("call_native_available").catch(() => false);
  if (!view.native && (!window.RTCPeerConnection || !navigator.mediaDevices)) {
    const r = await invoke("call_ready").catch(() => null);
    if (r) view.call = r.call;
    finish(tr("Ten system nie obsługuje rozmów audio/video w oknie programu (brak WebRTC)."), true);
    return;
  }
  // Nasłuch przed `call_ready` (zdarzenia tuż po nim by przepadły); do tego czasu – bufor.
  let chain = Promise.resolve();
  const run = (ev) => { chain = chain.then(() => handle(ev)); };
  const early = [];
  let live = false;
  await listen("call-event", (ev) => (live ? run(ev) : early.push(ev)));
  // Okno zakończonej rozmowy zostawione na ekranie: nowa rozmowa (wychodząca albo odebrana) wczytuje je
  // od nowa – inaczej nie wysłałoby `call_ready` (odebrania) i nowa rozmowa by się nie zestawiła.
  await listen("call-changed", async () => {
    if (!view.ended) return;
    const c = await invoke("call_current").catch(() => null);
    // Rozmówca już oddzwania (np. sam przez zapasowy serwer) – własne ponowienie odwołane.
    if (c && view.retry && (!view.call || c.id !== view.call.id) && c.state !== "ended") cancelRetry();
    if (c && (!view.call || c.id !== view.call.id) && c.state !== "ended" && !(c.incoming && c.state === "ringing")) {
      location.reload();
    }
  });
  let r;
  try {
    r = await invoke("call_ready");
  } catch (e) {
    view.ended = true;
    status(String(e));
    return;
  }
  view.call = r.call;
  ui.name = r.call.name;
  ui.jid = r.call.jid;
  ui.outgoing = !r.call.incoming;
  ui.avatar = Hejka.avatarNode(r.call.jid.split("/")[0], "ring-photo");
  document.title = tr("Rozmowa audio/video – {name}", { name: r.call.name });
  status(r.call.incoming ? tr("Łączenie…") : r.call.video ? tr("Dzwonię (wideo)…") : tr("Dzwonię…"));
  // Najpierw zdarzenia z kolejki, potem bieżące – po kolei, jedno po drugim.
  for (const ev of r.events) run(ev);
  for (const ev of early.splice(0)) run(ev);
  live = true;
}
draw();
load();
