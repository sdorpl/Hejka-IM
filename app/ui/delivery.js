// Forma doręczenia (wzór: frmDeliveryType): podgląd obrazka, nawigacja po plikach, „Wyślij jako:”
// Obrazek / Plik / URL / Bezpośrednio (Jingle – rozwinięcie wzoru). Chmura (Dropbox, OneDrive) – ✖ (usługi zewnętrzne, docs/PLAN.md);
// zamiast niej formy doręczenia wtyczek (od 0.9.10, `plugin.upload`) – za formami programu.
"use strict";

const { invoke, listen, $, h, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const view = { target: null, i: 0, sent: new Set(), info: null, forms: [] };

function size(n) {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB"];
  let v = n / 1024;
  let u = 0;
  while (v >= 1024 && u < units.length - 1) { v /= 1024; u += 1; }
  return `${v.toFixed(1).replace(".", ",")} ${units[u]}`;
}

const current = () => view.target && view.target.files[view.i];

/** Obrazek do wysłania formą „Obrazek”: sieć wtyczki (od 0.9.12) – do `image_input` (większy niż jej limit
 *  program zmniejsza przed wysłaniem); konto XMPP – do limitu podglądu i serwera. */
function imageFits(f, info) {
  if (!f.image) return false;
  if (info.image_input) return f.size <= info.image_input;
  return !(f.too_big || (info.max_size && !info.file && f.size > info.max_size));
}

async function render() {
  const f = current();
  if (!f) return;
  const many = view.target.files.length > 1;
  $("#delivery-prev").hidden = !many;
  $("#delivery-next").hidden = !many;
  $("#delivery-prev").disabled = view.i === 0;
  $("#delivery-next").disabled = view.i === view.target.files.length - 1;
  $("#delivery-name").textContent = f.name;
  $("#delivery-info").textContent = many
    ? tr("{size} · plik {number} z {total}", { size: size(f.size), number: view.i + 1, total: view.target.files.length })
    : size(f.size);
  $("#delivery-icon").textContent = f.image ? "🖼" : "📄";
  // Formy, które konto przyjmuje (sieć z wtyczki – bez URL, obrazki i pliki według jej funkcji).
  const info = view.info || { image: true, file: true, url: true };
  $("#delivery-warn").hidden = !f.image || imageFits(f, info);
  renderBar();
  if (deliveryForms) deliveryForms();
  const img = $("#delivery-image");
  img.removeAttribute("src");
  if (f.image && !f.too_big) {
    try {
      img.src = await invoke("file_staged_preview", { id: f.id });
    } catch (e) {
      notice(e);
    }
  }
}

/** Najwięcej obrazków jednej wiadomości, największy obrazek i łączny rozmiar albumu sieci wtyczki (`send-images`). */
const ALBUM_MAX = 10;
const ALBUM_IMAGE_MAX = 1024 * 1024;
const ALBUM_BYTES_MAX = 4 * 1024 * 1024;

/** Kolejka albumów: obrazki po kolei, każdy album do `ALBUM_MAX` sztuk i `ALBUM_BYTES_MAX` bajtów. Obrazek
 *  ponad limit sieci liczy się jako limit – program zmniejsza go przed wysłaniem. */
function albumChunks(files, imageMax) {
  const out = [];
  let cur = [];
  let bytes = 0;
  for (const f of files) {
    const n = Math.min(f.size, imageMax);
    if (cur.length && (cur.length >= ALBUM_MAX || bytes + n > ALBUM_BYTES_MAX)) {
      out.push(cur);
      cur = [];
      bytes = 0;
    }
    cur.push(f);
    bytes += n;
  }
  if (cur.length) out.push(cur);
  return out;
}

async function send(delivery) {
  const t = view.target;
  // Sieć z funkcją `image-album` (od 0.9.10): obrazki formą „Obrazek” – kolejka albumów (do 10 obrazków
  // i 4 MiB każdy), wysyłanych po kolei; album z jednego obrazka idzie zwykłą wysyłką niżej.
  if (delivery === "image" && view.info && view.info.album) {
    const images = t.files.filter((f) => !view.sent.has(f.id) && imageFits(f, view.info));
    for (const chunk of albumChunks(images, view.info.image_max || ALBUM_IMAGE_MAX)) {
      if (chunk.length < 2) continue;
      const ids = chunk.map((f) => f.id);
      try {
        await invoke("file_send_images", { account: t.account, jid: t.jid, ids });
        for (const id of ids) view.sent.add(id);
      } catch (e) {
        notice(e);
        return;
      }
    }
  }
  // Jeden wybór dla wszystkich plików (Obrazek – tylko obrazki; pozostałe jako plik). Forma wtyczki –
  // { plugin }: każdy plik osobną wysyłką tej wtyczki.
  for (const f of t.files) {
    if (view.sent.has(f.id)) continue;
    const d = delivery === "image" && !imageFits(f, view.info || {}) ? "file" : delivery;
    try {
      if (typeof d === "object") {
        await invoke("file_send_plugin", { account: t.account, jid: t.jid, id: f.id, plugin: d.plugin });
      } else {
        await invoke("file_send", { account: t.account, jid: t.jid, id: f.id, delivery: d });
      }
      view.sent.add(f.id);
    } catch (e) {
      notice(e);
      return;
    }
  }
  appWindow.close();
}

async function cancel() {
  const ids = (view.target ? view.target.files : []).map((f) => f.id).filter((id) => !view.sent.has(id));
  await invoke("file_unstage", { ids }).catch(() => {});
  appWindow.close();
}

$("#delivery-prev").addEventListener("click", () => { view.i = Math.max(0, view.i - 1); render(); });
$("#delivery-next").addEventListener("click", () => {
  view.i = Math.min(view.target.files.length - 1, view.i + 1);
  render();
});
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") cancel();
  if (ev.key === "Enter" && !$("#as-image").disabled) send("image");
});

/** Pasek form doręczenia (programu i wtyczek) – szablon Lit (lit.js). */
function renderBar() {
  const { html, render: draw, repeat } = Lit;
  const f = current();
  const info = view.info || { image: true, file: true, url: true };
  // Bez żadnej formy programu (np. sieć bez plików) zostają formy wtyczek.
  const noBuiltIn = !info.available && view.forms.length > 0;
  const imgDisabled = f ? (!imageFits(f, info) || !info.image || noBuiltIn) : false;
  const fileDisabled = f ? (!info.file || Boolean(info.file_max && f.size > info.file_max) || noBuiltIn) : false;
  const urlDisabled = f ? (!info.url || noBuiltIn) : false;
  const directHidden = f ? !info.direct : false;
  draw(html`
    <span>${tr("Wyślij jako:")}</span>
    <button type="button" class="button" id="as-image" ?disabled=${imgDisabled} @click=${() => send("image")}>${tr("Obrazek")}</button>
    <button type="button" class="button" id="as-file" ?disabled=${fileDisabled} @click=${() => send("file")}>${tr("Plik")}</button>
    <button type="button" class="button" id="as-url" ?disabled=${urlDisabled} @click=${() => send("url")}>URL</button>
    <button type="button" class="button" id="as-direct" ?hidden=${directHidden}
      title=${tr("Bezpośrednio do rozmówcy, bez serwera plików (rozmówca musi być połączony)")}
      @click=${() => send("direct")}>${tr("Bezpośrednio")}</button>
    ${repeat(view.forms, (p) => p.plugin, (p, i) => html`<button type="button" class="button delivery-plugin"
      id=${`as-plugin-${i}`} title=${p.description || p.label}
      @click=${() => send({ plugin: p.plugin })}>${p.label}</button>`)}
    <span class="spacer"></span>
    <button type="button" class="button" id="delivery-cancel" @click=${cancel}>${tr("Anuluj")}</button>
  `, $("#delivery-bar"));
}
renderBar();

// ------------------------------------------------------------------ układ telefonu (etap 12d R1)
// Nowy interfejs telefonu: pasek widoku (K0, „‹” = Anuluj), podgląd na górze, plik z „◀ ▶” przy kilku, formy
// doręczenia jako wiersze listy (K2) z opisem – dotknięcie wysyła. Te same przyciski i ta sama wysyłka.
/** Odświeża wiersze form doręczenia (po `render`); null – bez układu telefonu. */
let deliveryForms = null;
const DELIVERY_FORMS = [
  ["image", "#as-image", tr("Obrazek"), tr("Podgląd w rozmowie"), "avatar"],
  ["file", "#as-file", tr("Plik"), tr("Do pobrania przez rozmówcę"), "save"],
  ["url", "#as-url", tr("Odnośnik (URL)"), tr("Adres pliku na serwerze w treści wiadomości"), "link"],
  ["direct", "#as-direct", tr("Bezpośrednio"), tr("Do rozmówcy bez serwera plików – musi być połączony"), "transfers"],
];
function mobileLayout() {
  const v = Hejka.m.view({ onClose: cancel });
  const forms = Hejka.m.list({ label: tr("Wyślij jako"), row: ([kind, sel, title, sub, icon]) => ({ title, sub, icon,
    disabled: $(sel).disabled, open: () => send(kind) }) });
  v.push({ title: tr("Wyślij jako"), body: [$("#delivery-warn"), $("#delivery-preview"), $("#delivery-file"),
    h("h2", { class: "m-section" }, tr("Wyślij jako")), forms.el] });
  // Wstecz systemu na dnie – jak „‹”: Anuluj (pliki przygotowane do wysyłki są usuwane).
  Hejka.onBack(() => { if (v.depth() > 1) return false; cancel(); return true; });
  deliveryForms = () => forms.update(DELIVERY_FORMS.concat(pluginForms()).filter(([, sel]) => !$(sel).hidden));
  deliveryForms();
}
Hejka.m.whenActive(mobileLayout);

/** Wiersze form wtyczek dla układu telefonu (jak DELIVERY_FORMS). */
function pluginForms() {
  return view.forms.map((f, i) => [{ plugin: f.plugin }, `#as-plugin-${i}`, f.label, f.description || tr("Forma doręczenia wtyczki"), "transfers"]);
}

async function load() {
  view.target = await invoke("delivery_target").catch(() => null);
  view.i = 0;
  view.sent = new Set();
  if (!view.target) { appWindow.close(); return; }
  view.info = await invoke("file_upload_info", { account: view.target.account }).catch(() => null);
  view.forms = await invoke("plugin_upload_forms").catch(() => []);
  render();
}
listen("delivery-target", load);
load();
