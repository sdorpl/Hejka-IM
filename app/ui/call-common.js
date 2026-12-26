// Wspólne części okien rozmowy z kontaktem (call.js) i rozmowy grupowej (group-call.js): okrągły przycisk,
// serwery WebRTC, urządzenia z ustawień, mikrofon i kamera, licznik czasu.
"use strict";

window.HejkaCall = (() => {
  const { invoke, notice } = Hejka;

  /** Okrągły przycisk z ikoną (maska ze zmiennej `--hk-glyph-<nazwa>`, jak okienko dzwonienia – CSP bez `style`). */
  function button({ cls = "", icon, label, title, pressed, disabled, onClick }) {
    const { html, ref, nothing } = Lit;
    return html`<button type="button" class=${`call-button ${cls}`} title=${title || label} aria-label=${title || label}
      aria-pressed=${pressed === undefined ? nothing : String(pressed)} ?disabled=${disabled} @click=${onClick}>
      <span class="call-circle" aria-hidden="true"
        ${ref((el) => { if (el) el.style.setProperty("--call-icon", `var(--hk-glyph-${icon})`); })}></span>
      <span class="call-label">${label}</span>
    </button>`;
  }

  /** Pierwsza litera nazwy – zamiast pustego awatara. */
  const initial = (name) => (String(name || "?").trim().match(/\p{L}|\p{N}/u) || ["?"])[0].toUpperCase();

  /** Czas rozmowy od `started` (ms) – `gg:mm:ss`. */
  function duration(started) {
    const s = Math.floor((Date.now() - started) / 1000);
    const p = (n) => String(n).padStart(2, "0");
    return `${p(Math.floor(s / 3600))}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}`;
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

  /** Mikrofon i kamera (`video`): `{stream, speaker}`; bez kamery – sam dźwięk z komunikatem. */
  async function media(video) {
    const dev = await chosenDevices();
    const speaker = dev.speaker || "";
    try {
      return { stream: await navigator.mediaDevices.getUserMedia({ audio: pick(dev.microphone), video: video && pick(dev.camera) }), speaker };
    } catch (e) {
      // Bez kamery – sam dźwięk (wzór: rozmowa głosowa).
      if (video) {
        try {
          notice(tr("Kamera niedostępna – rozmowa tylko głosowa."));
          return { stream: await navigator.mediaDevices.getUserMedia({ audio: pick(dev.microphone) }), speaker };
        } catch {
          // dalej – błąd mikrofonu
        }
      }
      throw new Error(tr("Nie wykryto mikrofonu albo brak do niego dostępu ({error}).", { error: e.message || e }));
    }
  }

  return { button, initial, duration, iceServers, media };
})();
