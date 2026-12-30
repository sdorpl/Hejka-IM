// Zdjęcie prosto z kamery do rozmowy (od 0.9.34): podgląd, „Zrób zdjęcie”, potem „Wyślij” albo „Powtórz”.
// Linux: obraz daje program (GStreamer, klatki `hejkaframe://localhost/photo`), bo WebKitGTK nie wszędzie ma kamerę;
// inne systemy: `getUserMedia` widoku. Kamera jest włączona tylko przy podglądzie – gaśnie po zrobieniu zdjęcia
// i po zamknięciu.
"use strict";

const HejkaCamera = (() => {
  const { invoke, listen } = Hejka;
  const PHOTO_QUALITY = 0.9;
  const FRAME = "hejkaframe://localhost/photo";
  let view = null; // { done, native, stream, frame, busy, live, shot, error, cameras, facing, run }

  function template() {
    const { html, nothing } = Lit;
    const v = view;
    if (!v) return nothing;
    const phone = /Android/i.test(navigator.userAgent);
    return html`<div id="camera" role="dialog" aria-modal="true" aria-label=${tr("Zdjęcie")}>
      <div class="camera-stage">
        ${v.shot ? html`<img class="camera-shot" src=${v.shot} alt=${tr("Zrobione zdjęcie")}>`
          : v.native ? (v.frame ? html`<img class="camera-live" src=${v.frame} alt=${tr("Podgląd kamery")}>` : nothing)
            : html`<video class=${v.live ? "camera-live" : "camera-live waiting"} playsinline autoplay .muted=${true} .srcObject=${v.stream || null}></video>`}
        ${v.error ? html`<p class="camera-note" role="alert">${v.error}</p>`
          : !v.shot && !v.live ? html`<p class="camera-note" role="status">${tr("Uruchamianie kamery…")}</p>` : nothing}
      </div>
      <div class="camera-bar">
        <button type="button" class="button" @click=${() => close(null)}>${tr("Anuluj")}</button>
        ${v.shot ? html`
          <button type="button" class="button" @click=${start}>${tr("Powtórz")}</button>
          <button type="button" class="button camera-main" ?disabled=${v.busy} @click=${send}>${tr("Wyślij")}</button>`
          : v.error ? html`<button type="button" class="button camera-main" @click=${start}>${tr("Spróbuj ponownie")}</button>`
            : html`
          ${v.cameras > 1 && phone ? html`<button type="button" class="button" @click=${turn}>${tr("Obróć kamerę")}</button>` : nothing}
          <button type="button" class="button camera-main" ?disabled=${!v.live || v.busy} @click=${take}>${tr("Zrób zdjęcie")}</button>`}
      </div></div>`;
  }
  const holder = document.createElement("div");
  function render() {
    if (!holder.isConnected) document.body.append(holder);
    Lit.render(template(), holder);
  }
  /** Główny przycisk ma fokus: Enter i spacja robią zdjęcie, a potem je wysyłają. */
  const focusMain = () => holder.querySelector(".camera-main:not(:disabled)")?.focus();

  function release(v) {
    v.run += 1;
    v.stream?.getTracks().forEach((t) => t.stop());
    v.stream = null;
    if (v.native) invoke("camera_photo_stop").catch(() => {});
    v.frame = null;
    v.live = false;
  }

  async function start() {
    const v = view;
    release(v);
    const run = v.run;
    const gone = () => view !== v || v.run !== run;
    Object.assign(v, { shot: null, error: "", busy: false });
    render();
    try {
      const cam = await invoke("camera_photo_start");
      if (gone()) return void (cam.native && view !== v && invoke("camera_photo_stop").catch(() => {}));
      v.native = cam.native;
      if (!v.native) {
        if (!navigator.mediaDevices?.getUserMedia) throw new Error(tr("Ten system nie daje oknu dostępu do kamery."));
        const phone = /Android/i.test(navigator.userAgent);
        const pick = phone ? { facingMode: v.facing } : cam.camera ? { deviceId: { ideal: cam.camera } } : {};
        const stream = await navigator.mediaDevices.getUserMedia({ audio: false,
          video: { ...pick, width: { ideal: 1920 }, height: { ideal: 1080 } } });
        if (gone()) return stream.getTracks().forEach((t) => t.stop());
        v.stream = stream;
        stream.getVideoTracks()[0]?.addEventListener("ended", () => { if (!gone()) lost(); });
        v.cameras = (await navigator.mediaDevices.enumerateDevices().catch(() => [])).filter((d) => d.kind === "videoinput").length;
        if (gone()) return;
        render();
        const video = holder.querySelector("video");
        if (video.readyState < 2) await new Promise((ok) => { video.addEventListener("loadeddata", ok, { once: true }); });
        if (gone()) return;
        v.live = true;
      }
      render();
      focusMain();
    } catch (e) {
      if (gone()) return;
      release(v);
      v.error = e.name === "NotAllowedError" ? tr("Brak zgody na użycie kamery.")
        : e.name === "NotFoundError" ? tr("Nie wykryto kamery.") : String(e.message || e);
      render();
      focusMain();
    }
  }

  function lost(error) {
    release(view);
    view.error = error || tr("Kamera przestała działać.");
    render();
  }

  function turn() {
    view.facing = view.facing === "environment" ? "user" : "environment";
    start();
  }

  async function take() {
    const v = view;
    if (!v.live || v.busy) return;
    v.busy = true;
    try {
      let shot;
      if (v.native) {
        shot = await invoke("camera_photo_take");
      } else {
        const video = holder.querySelector("video");
        const canvas = document.createElement("canvas");
        canvas.width = video.videoWidth;
        canvas.height = video.videoHeight;
        canvas.getContext("2d").drawImage(video, 0, 0);
        shot = canvas.toDataURL("image/jpeg", PHOTO_QUALITY);
      }
      if (view !== v) return;
      release(v);
      v.shot = shot;
    } catch (e) {
      if (view !== v) return;
      release(v);
      v.error = String(e.message || e);
    }
    v.busy = false;
    render();
    focusMain();
  }

  function send() {
    if (view.busy) return;
    const d = new Date();
    const two = (n) => String(n).padStart(2, "0");
    const name = `zdjecie-${d.getFullYear()}${two(d.getMonth() + 1)}${two(d.getDate())}-${two(d.getHours())}${two(d.getMinutes())}${two(d.getSeconds())}.jpg`;
    close(new File([dataUrlBytes(view.shot)], name, { type: "image/jpeg" }));
  }

  function close(file) {
    const v = view;
    if (!v) return false;
    release(v);
    view = null;
    render();
    v.done(file);
    return true;
  }

  listen("camera-photo", (ev) => {
    const v = view;
    if (!v || !v.native || v.shot || v.busy) return;
    if (ev.kind === "ended") return lost(ev.error || "");
    v.frame = `${FRAME}?${ev.seq}`;
    const first = !v.live;
    v.live = true;
    render();
    if (first) focusMain();
  });
  document.addEventListener("keydown", (ev) => {
    if (!view || ev.key !== "Escape") return;
    close(null);
    ev.preventDefault();
    ev.stopImmediatePropagation();
  }, true);
  // Telefon: program w tle nie trzyma kamery (pytanie systemu o zgodę też przykrywa program – wtedy obrazu jeszcze nie ma).
  document.addEventListener("visibilitychange", () => { if (document.hidden && view?.live) close(null); });
  window.addEventListener("pagehide", () => close(null));
  Hejka.onBack(() => close(null), () => !!view);

  /** Otwiera kamerę; wynik – plik zdjęcia do wysłania albo `null`. */
  function open() {
    if (view) return Promise.resolve(null);
    return new Promise((done) => {
      view = { done, native: false, stream: null, frame: null, busy: false, live: false, shot: null, error: "", cameras: 0,
        facing: "environment", run: 0 };
      start();
    });
  }
  return { open };
})();
