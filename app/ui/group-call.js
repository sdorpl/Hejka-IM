// Rozmowa grupowa w konferencji sieci wtyczki (`group_calls.rs`, od 0.9.29): kafelek na uczestnika i własny,
// te same przyciski co w rozmowie z kontaktem. Każdy uczestnik ma osobne łącze o numerze `call`: tu WebRTC,
// a na Linuksie natywny obieg w rdzeniu (obraz klatkami `hejkaframe://localhost/group/<numer>`, własny – 0).
"use strict";

const { invoke, listen, $, notice } = Hejka;
const { button, initial, duration, iceServers, media } = HejkaCall;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const view = {
  call: null, native: false, ended: false, reason: "", started: 0, timer: null,
  local: null, speaker: "", muted: false, cameraOff: false, hasCamera: false, volume: 100,
  // Numer łącza → uczestnik ({call, name, jid, offer, state, pc, video, frame, chain…}).
  peers: new Map(),
};
/** Własny kafelek: klatka podglądu natywnej kamery. */
const own = { frame: "", loading: false };

const STATES = {
  connecting: tr("Łączenie…"),
  connected: "",
  disconnected: tr("Połączenie przerwane – próba wznowienia…"),
  failed: tr("Nie udało się połączyć"),
};

const link = (p, action) => invoke("group_call_link", { call: p.call, action });

// ------------------------------------------------------------------ widok

/** Strumień w elemencie medium – ustawiany raz (ponowne przypisanie przerywa odtwarzanie). */
const stream = (s) => Lit.ref((el) => { if (el && s && el.srcObject !== s) el.srcObject = s; });

const speaker = () => Lit.ref((el) => {
  if (!el) return;
  el.volume = view.volume / 100;
  if (view.speaker && el.setSinkId && el.sinkId !== view.speaker) el.setSinkId(view.speaker).catch(() => {});
});

function tile({ name, jid, state, failed, video, frame, media: tracks, sound, mine }) {
  const { html, nothing } = Lit;
  const shown = video || !!frame;
  return html`<article class=${`gcall-tile${shown ? " video" : ""}${failed ? " failed" : ""}`} aria-label=${name}>
    ${tracks ? html`<video autoplay playsinline .muted=${true} ?hidden=${!video} ${stream(tracks)}></video>` : nothing}
    ${sound ? html`<audio autoplay ${stream(sound)} ${speaker()}></audio>` : nothing}
    ${frame ? html`<img class="gcall-frame" alt="" src=${frame}>` : nothing}
    ${shown ? nothing : html`<div class="ring-avatar" aria-hidden="true"><span class="ring-initial">${initial(name)}</span>${
      jid ? Hejka.avatarNode(jid, "ring-photo") : nothing}</div>`}
    <div class="gcall-label"><span class="gcall-name" title=${name}>${mine ? tr("Ty") : name}</span>${
      state ? html`<span class="gcall-state">${state}</span>` : nothing}</div>
  </article>`;
}

function draw() {
  const { html, render, repeat, nothing } = Lit;
  const name = view.call ? view.call.name : "";
  if (view.ended) {
    document.body.classList.remove("has-video");
    render(html`<section class="gcall-end"><h1>${name || tr("Rozmowa grupowa")}</h1><p aria-live="polite">${view.reason}</p>
      ${view.started ? html`<p>${tr("Czas rozmowy: {time}", { time: duration(view.started) })}</p>` : nothing}</section>
      <footer class="call-controls">${button({ cls: "call-close", icon: "close", label: tr("Zamknij"), onClick: () => appWindow.close() })}</footer>`,
    $("#group-stage"));
    return;
  }
  const peers = [...view.peers.values()];
  const count = peers.length + 1;
  const mine = { name: tr("Ty"), mine: true, state: view.muted ? tr("Mikrofon wyciszony") : "",
    video: !view.native && view.hasCamera && !view.cameraOff, media: view.native ? null : view.local,
    frame: view.native && !view.cameraOff ? own.frame : "" };
  render(html`
    <header class="gcall-head"><b title=${name}>${name}</b><span>${trn(count, "{n} osoba", "{n} osoby", "{n} osób")}</span>${
      view.started ? html`<span>${duration(view.started)}</span>` : nothing}</header>
    <div class=${`gcall-grid ${["one", "two", "three", "four"][Math.min(count, 4) - 1]}`}>
      ${repeat(peers, (p) => p.call, (p) => tile({ name: p.name, jid: p.jid, state: STATES[p.state], failed: p.state === "failed",
        video: p.video, media: p.videoStream, sound: p.audioStream, frame: p.frame }))}
      ${tile(mine)}
    </div>
    ${peers.length ? nothing : html`<p class="gcall-wait" aria-live="polite">${tr("Czekam na inne osoby z tego pokoju…")}</p>`}
    <label class="call-volume" title=${tr("Głośność rozmówców")}><span class="call-volume-icon" aria-hidden="true"
      ${Lit.ref((el) => { if (el) el.style.setProperty("--call-icon", "var(--hk-glyph-sound)"); })}></span>
      <input type="range" min="0" max="100" .value=${String(view.volume)} aria-label=${tr("Głośność rozmówców")} @input=${setVolume}></label>
    <footer class="call-controls">
      ${button({ icon: view.muted ? "mic-off" : "microphone", label: view.muted ? tr("Wyciszony") : tr("Mikrofon"),
        title: view.muted ? tr("Włącz mikrofon") : tr("Wycisz mikrofon"), pressed: view.muted, onClick: toggleMute })}
      ${button({ cls: "call-end", icon: "call-end", label: tr("Rozłącz się"), title: tr("Wyjdź z rozmowy"), onClick: leave })}
      ${view.hasCamera ? button({ icon: view.cameraOff ? "camera-off" : "call-video", label: tr("Kamera"),
        title: view.cameraOff ? tr("Włącz kamerę") : tr("Wyłącz kamerę"), pressed: view.cameraOff, onClick: toggleCamera })
        : html`<span class="call-button call-slot" aria-hidden="true"></span>`}
    </footer>`, $("#group-stage"));
}

// ------------------------------------------------------------------ łącza

function setState(p, state) {
  if (p.state === "failed" || p.state === state) return;
  p.state = state;
  if (state === "connected" && !view.started) {
    view.started = Date.now();
    view.timer = setInterval(draw, 1000);
  }
  draw();
}

/** Łącze nie działa: kafelek zostaje z wyjaśnieniem, dopóki osoba jest w rozmowie. */
function fail(p, why) {
  if (p.state === "failed" || view.ended) return;
  setState(p, "failed");
  if (why) notice(tr("{name}: brak połączenia ({error})", { name: p.name, error: String(why).slice(0, 200) }));
  close(p);
  link(p, { kind: "drop" }).catch(() => {});
}

function close(p) {
  if (p.pc) p.pc.close();
  p.pc = null;
  p.video = false;
  p.frame = "";
}

/** Własne połączenie WebRTC z uczestnikiem `p`. */
function connect(p, servers) {
  const pc = new RTCPeerConnection({ iceServers: iceServers(servers), bundlePolicy: "max-bundle" });
  for (const t of view.local.getTracks()) pc.addTrack(t, view.local);
  pc.onicecandidate = (ev) => {
    if (!ev.candidate || !ev.candidate.candidate) return;
    const c = { kind: "candidate", mid: ev.candidate.sdpMid || "0", candidate: ev.candidate.candidate };
    // Kandydat dopiero po opisie sesji – inaczej druga strona nie zna jeszcze łącza.
    if (p.sent) link(p, c).catch(() => {});
    else p.out.push(c);
  };
  pc.ontrack = (ev) => {
    const s = new MediaStream([ev.track]);
    if (ev.track.kind === "video") {
      p.videoStream = s;
      p.video = !ev.track.muted;
      ev.track.onmute = () => { p.video = false; draw(); };
      ev.track.onunmute = () => { p.video = true; draw(); };
    } else {
      p.audioStream = s;
    }
    draw();
  };
  pc.onconnectionstatechange = () => {
    if (pc.connectionState === "failed") fail(p);
    else if (["connected", "disconnected"].includes(pc.connectionState)) setState(p, pc.connectionState);
  };
  p.pc = pc;
}

async function describe(p, desc) {
  await p.pc.setLocalDescription(desc);
  await link(p, { kind: "sdp", sdp: p.pc.localDescription.sdp });
  p.sent = true;
  for (const c of p.out.splice(0)) link(p, c).catch(() => {});
}

/** Start łącza, gdy są serwery i (WebRTC) mikrofon. */
async function open(p, servers) {
  if (view.native) return link(p, { kind: "native-start", servers });
  await localMedia;
  connect(p, servers);
  if (p.offer) await describe(p, await p.pc.createOffer());
}

async function remote(p, ev) {
  if (!p.pc && !view.native) return;
  if (ev.kind === "candidate") {
    if (view.native) return link(p, { kind: "native-candidate", mid: ev.mid, candidate: ev.candidate });
    // Kandydat, którego WebRTC nie przyjmuje – pomijany.
    return p.pc.addIceCandidate({ candidate: ev.candidate, sdpMid: ev.mid }).catch(() => {});
  }
  if (view.native) return link(p, { kind: "native-remote", sdp: ev.sdp, offer: !!ev.offer });
  await p.pc.setRemoteDescription({ type: ev.offer ? "offer" : "answer", sdp: ev.sdp });
  if (ev.offer) await describe(p, await p.pc.createAnswer());
}

/** Obraz natywny: następna klatka dopiero po wczytaniu poprzedniej (wolniejszy widok gubi klatki, nie zalega). */
function frame(target, call, seq) {
  if (!Number.isSafeInteger(seq) || target.loading) return;
  target.loading = true;
  const url = `hejkaframe://localhost/group/${call}?${seq}`;
  const img = new Image();
  img.onload = () => {
    target.loading = false;
    if (view.ended || target.state === "failed") return;
    target.frame = url;
    draw();
  };
  img.onerror = () => { target.loading = false; };
  img.src = url;
}

function handle(ev) {
  if (view.ended) return;
  if (ev.kind === "ended") return finish(ev.reason);
  if (ev.kind === "notice") return notice(String(ev.text).slice(0, 300));
  if (ev.kind === "peer") {
    const p = { ...ev.peer, state: "connecting", pc: null, video: false, frame: "", sent: false, out: [], loading: false };
    // Czynności łącza po kolei; opisy i kandydaci czekają, aż łącze powstanie (serwery, mikrofon).
    p.chain = new Promise((ok) => { p.start = ok; }).then((servers) => open(p, servers));
    p.chain.catch((e) => fail(p, e.message || e));
    // Nieudane łącze tej samej osoby zastępuje nowe.
    for (const [n, old] of view.peers) if (old.state === "failed" && old.jid === p.jid) view.peers.delete(n);
    view.peers.set(p.call, p);
    return draw();
  }
  if (ev.kind === "frame" && ev.call === 0) return frame(own, 0, ev.seq);
  const p = view.peers.get(ev.call);
  if (!p) return;
  switch (ev.kind) {
    case "servers": p.start(ev.servers); break;
    case "sdp":
    case "candidate":
      p.chain = p.chain.then(() => (p.state === "failed" ? null : remote(p, ev)));
      p.chain.catch((e) => fail(p, e.message || e));
      break;
    case "state":
      if (ev.state === "failed") fail(p);
      else if (ev.state === "connected" || ev.state === "disconnected") setState(p, ev.state);
      break;
    case "error": fail(p, ev.error); break;
    case "frame": frame(p, p.call, ev.seq); break;
    case "gone":
      close(p);
      view.peers.delete(p.call);
      draw();
      break;
    default:
  }
}

function finish(reason) {
  if (view.ended) return;
  view.ended = true;
  view.reason = reason || tr("Zakończono.");
  for (const p of view.peers.values()) close(p);
  if (view.local) view.local.getTracks().forEach((t) => t.stop());
  clearInterval(view.timer);
  draw();
  // „Rozłącz się” znika razem z fokusem – klawiatura (Enter, Escape) działa dalej na „Zamknij”.
  $(".call-close").focus({ preventScroll: true });
}

// ------------------------------------------------------------------ przyciski

function controls() {
  if (!view.native || view.ended) return Promise.resolve(false);
  return invoke("group_call_controls", { mute: view.muted, cameraOff: view.cameraOff, volume: view.volume });
}

function toggleMute() {
  view.muted = !view.muted;
  if (view.native) controls().catch(notice);
  else if (view.local) view.local.getAudioTracks().forEach((t) => { t.enabled = !view.muted; });
  draw();
}

function toggleCamera() {
  view.cameraOff = !view.cameraOff;
  own.frame = "";
  if (view.native) controls().catch(notice);
  else if (view.local) view.local.getVideoTracks().forEach((t) => { t.enabled = !view.cameraOff; });
  draw();
}

function setVolume(ev) {
  view.volume = Number(ev.target.value);
  controls().catch(() => {});
  draw();
}

function leave() {
  invoke("group_call_leave").catch(() => {});
  finish(tr("Rozmowa grupowa została zakończona."));
}

document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape" && view.ended) appWindow.close();
});

// ------------------------------------------------------------------ start

/** Mikrofon i kamera okna (WebRTC); łącza czekają na nie. */
let localMedia = Promise.resolve();

async function load() {
  const early = [];
  let live = false;
  await listen("group-call-event", (ev) => (live ? handle(ev) : early.push(ev)));
  // Okno zakończonej rozmowy zostawione na ekranie: nowa rozmowa wczytuje je od nowa.
  await listen("group-call-reload", () => { if (view.ended) location.reload(); });
  // Osoba, z którą łącze się nie udało, wyszła z rozmowy – jej kafelek znika.
  await listen("group-call-changed", async (ev) => {
    const c = view.call;
    if (!c || ev.account !== c.account || ev.jid !== c.room) return;
    const now = await invoke("group_call_state", { account: c.account, jid: c.room }).catch(() => null);
    if (!now) return;
    for (const [n, p] of view.peers) if (p.state === "failed" && !now.people.includes(p.name)) view.peers.delete(n);
    draw();
  });
  let r;
  try {
    r = await invoke("group_call_ready");
  } catch (e) {
    return finish(String(e));
  }
  view.call = r.call;
  view.native = r.native;
  document.title = tr("Rozmowa grupowa – {name}", { name: r.call.name });
  if (!view.native && (!window.RTCPeerConnection || !navigator.mediaDevices)) {
    leave();
    view.reason = tr("Ten system nie obsługuje rozmów audio/video w oknie programu (brak WebRTC).");
    return draw();
  }
  if (view.native) {
    controls().then((camera) => { view.hasCamera = Boolean(r.call.video && camera); draw(); }).catch(notice);
  } else {
    localMedia = media(r.call.video).then((m) => {
      // Rozmowa skończyła się w czasie pytania o mikrofon.
      if (view.ended) { m.stream.getTracks().forEach((t) => t.stop()); return; }
      view.local = m.stream;
      view.speaker = m.speaker;
      view.hasCamera = m.stream.getVideoTracks().length > 0;
      if (view.muted) m.stream.getAudioTracks().forEach((t) => { t.enabled = false; });
      draw();
    });
    // Bez mikrofonu nie ma rozmowy – wyjście z powodem w oknie.
    localMedia.catch((e) => { leave(); view.reason = e.message || String(e); draw(); });
  }
  draw();
  for (const ev of r.events) handle(ev);
  for (const ev of early.splice(0)) handle(ev);
  live = true;
}
draw();
load();
