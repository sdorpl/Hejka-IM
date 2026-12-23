// Okno „Położenie” (od 0.9.25): wtyczka prosi o położenie (`location-get`) albo użytkownik wstawia odnośnik do
// mapy do rozmowy. Położenie urządzenia ustala się od razu; można też wpisać współrzędne albo wkleić odnośnik z mapy.
// Zamknięcie okna bez „Udostępnij” to odmowa (rdzeń, `location.rs`).
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const MEASURE_MS = 20000;
const fresh = () => ({ target: null, measured: false, text: "", pos: null, error: "", measuring: false, coarse: false, remember: false, sending: false });
let view = fresh();
/** Miejsce treści: okno komputera albo poziom układu telefonu. */
let box = $("#view");
let phone = null;
/** Numer ostatniego odczytu – spóźniony wynik (pomiar, tekst) nie nadpisuje nowszego. */
let turn = 0;

const WHY = {
  1: () => tr("Brak zgody systemu na położenie. Wpisz współrzędne ręcznie."),
  2: () => tr("System nie podał położenia. Wpisz współrzędne ręcznie."),
  3: () => tr("Pomiar trwał za długo. Spróbuj ponownie albo wpisz współrzędne ręcznie."),
};

function measure() {
  if (view.measuring) return;
  const mine = ++turn;
  Object.assign(view, { measuring: true, measured: true, error: "", pos: null, text: "" });
  render();
  Hejka.position({ precise: !view.target.plugin, timeout: MEASURE_MS }).then((pos) => {
    if (mine !== turn) return;
    Object.assign(view, { measuring: false, pos });
    render();
  }, (code) => { if (mine === turn) failed(code); });
}

function failed(code) {
  turn++;
  Object.assign(view, { measuring: false, error: (WHY[code] || WHY[2])() });
  render();
}

async function typed(text) {
  const mine = ++turn;
  Object.assign(view, { text, measuring: false, measured: false, error: "", pos: null });
  render();
  if (!text.trim()) return;
  try {
    const pos = await invoke("location_read", { text });
    if (mine === turn) view.pos = pos;
  } catch (e) {
    if (mine === turn) view.error = String(e);
  }
  if (mine === turn) render();
}

async function share() {
  if (!view.pos || view.sending) return;
  view.sending = true;
  render();
  try {
    await invoke("location_share", { ...view.pos, coarse: view.coarse, remember: view.remember, measured: view.measured });
  } catch (e) {
    view.sending = false;
    render();
    notice(e);
  }
}

/** To, co naprawdę wyjdzie z programu: wtyczka i „tylko okolica” – dwa miejsca po przecinku. */
const shown = (n) => n.toFixed(view.target.plugin || view.coarse ? 2 : 5);
const mapUrl = () => `https://www.openstreetmap.org/?mlat=${shown(view.pos.lat)}&mlon=${shown(view.pos.lon)}`
  + `#map=${view.target.plugin || view.coarse ? 12 : 15}/${shown(view.pos.lat)}/${shown(view.pos.lon)}`;

function render() {
  const { html, nothing } = Lit;
  const t = view.target;
  if (!t) return;
  const check = (name, label) => html`<label class="check"><input type="checkbox" .checked=${Lit.live(view[name])}
    @change=${(ev) => { view[name] = ev.currentTarget.checked; render(); }}> <span>${label}</span></label>`;
  Lit.render(html`
    <h2>${t.plugin ? tr("Wtyczka „{name}” prosi o Twoje położenie", { name: t.name })
    : tr("Udostępnij położenie: {name}", { name: t.name })}</h2>
    ${t.plugin ? html`<p class="reason">${t.reason}</p>
      <p class="dim">${tr("Wtyczka dostanie położenie przybliżone do około 1 km i może wysłać je do swojej sieci.")}</p>`
    : html`<p class="dim">${tr("Odnośnik do mapy trafi do pola pisania – wyślesz go samodzielnie.")}</p>`}
    <button type="button" class="button measure" ?disabled=${view.measuring || view.sending} @click=${measure}>${
      view.measuring ? tr("Ustalanie położenia…") : tr("Ustal moje położenie")}</button>
    <label class="typed"><span>${tr("albo wpisz współrzędne lub wklej odnośnik z mapy")}</span>
      <input type="text" maxlength="2048" autocomplete="off" spellcheck="false" placeholder="52,23 21,01" .value=${Lit.live(view.text)}
        ?disabled=${view.sending} @input=${(ev) => typed(ev.currentTarget.value)}
        @keydown=${(ev) => { if (ev.key === "Enter") share(); }}></label>
    <div class="found" role="status">${view.error ? html`<span class="error">${view.error}</span>` : view.pos
      ? html`<span>${tr("Położenie: {lat}, {lon}", { lat: shown(view.pos.lat), lon: shown(view.pos.lon) })}</span>
        <button type="button" class="link" @click=${() => invoke("open_url", { url: mapUrl() }).catch(notice)}>${tr("Pokaż na mapie")}</button>`
      : nothing}</div>
    ${t.plugin ? check("remember", view.text.trim()
      ? tr("Nie pytaj ponownie – używaj tego miejsca (cofniesz to na stronie dodatku)")
      : tr("Nie pytaj ponownie – używaj położenia urządzenia (cofniesz to na stronie dodatku)"))
    : check("coarse", tr("Tylko okolica (około 1 km)"))}
    <div class="buttons">
      <button type="button" class="button" @click=${() => appWindow.close()}>${t.plugin ? tr("Odmów") : tr("Anuluj")}</button>
      <button type="button" class="button primary" ?disabled=${!view.pos || view.sending} @click=${share}>${
        t.plugin ? tr("Udostępnij") : tr("Wstaw do rozmowy")}</button>
    </div>`, box);
}

async function load() {
  try {
    const target = await invoke("location_target");
    if (!target) return appWindow.close();
    turn++;
    view = { ...fresh(), target };
    measure();
  } catch (e) {
    notice(e);
  }
}

function mobileLayout() {
  if (phone) return;
  phone = Hejka.m.view();
  Lit.render(Lit.nothing, box);
  box = document.createElement("div");
  box.className = "location-view";
  phone.push({ title: tr("Położenie"), body: box });
  render();
}
Hejka.m.whenActive(mobileLayout);

document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape" && !ev.defaultPrevented && !document.querySelector("dialog[open], .popup")) appWindow.close();
});
listen("location-target", load);
load();
