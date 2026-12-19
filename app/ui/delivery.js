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
    ? `${size(f.size)} · plik ${view.i + 1} z ${view.target.files.length}`
    : size(f.size);
  $("#delivery-icon").textContent = f.image ? "🖼" : "📄";
  $("#delivery-warn").hidden = !f.too_big;
  // Formy, które konto przyjmuje (sieć z wtyczki – bez URL, obrazki i pliki według jej funkcji).
  const info = view.info || { image: true, file: true, url: true };
  const tooBig = f.too_big || (info.max_size && !info.file && f.size > info.max_size);
  $("#as-image").disabled = !f.image || tooBig || !info.image;
  $("#as-file").disabled = !info.file;
  $("#as-url").disabled = !info.url;
  $("#as-direct").hidden = !info.direct;
  // Bez żadnej formy programu (np. sieć bez plików) zostają formy wtyczek.
  if (!info.available && view.forms.length) {
    for (const sel of ["#as-image", "#as-file", "#as-url"]) $(sel).disabled = true;
  }
  const img = $("#delivery-image");
  img.removeAttribute("src");
  if (f.image && !f.too_big) {
    try {
      img.src = await invoke("file_staged_preview", { id: f.id });
    } catch (e) {
      notice(e);
    }
  }
  if (deliveryForms) deliveryForms();
}

/** Najwięcej obrazków jednej wiadomości i największy obrazek sieci wtyczki (`send-images`). */
const ALBUM_MAX = 10;
const ALBUM_IMAGE_MAX = 1024 * 1024;

async function send(delivery) {
  const t = view.target;
  // Sieć z funkcją `image-album` (od 0.9.10): kilka obrazków formą „Obrazek” – jedną wiadomością.
  if (delivery === "image" && view.info && view.info.album) {
    const ids = t.files
      .filter((f) => !view.sent.has(f.id) && f.image && !f.too_big && f.size <= ALBUM_IMAGE_MAX)
      .map((f) => f.id)
      .slice(0, ALBUM_MAX);
    if (ids.length >= 2) {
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
    const d = delivery === "image" && (!f.image || f.too_big) ? "file" : delivery;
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

$("#as-image").addEventListener("click", () => send("image"));
$("#as-file").addEventListener("click", () => send("file"));
$("#as-url").addEventListener("click", () => send("url"));
$("#as-direct").addEventListener("click", () => send("direct"));
$("#delivery-cancel").addEventListener("click", cancel);
$("#delivery-prev").addEventListener("click", () => { view.i = Math.max(0, view.i - 1); render(); });
$("#delivery-next").addEventListener("click", () => {
  view.i = Math.min(view.target.files.length - 1, view.i + 1);
  render();
});
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") cancel();
  if (ev.key === "Enter" && !$("#as-image").disabled) send("image");
});

// ------------------------------------------------------------------ układ telefonu (etap 12d R1)
// Nowy interfejs telefonu: pasek widoku (K0, „‹” = Anuluj), podgląd na górze, plik z „◀ ▶” przy kilku, formy
// doręczenia jako wiersze listy (K2) z opisem – dotknięcie wysyła. Te same przyciski i ta sama wysyłka.
/** Odświeża wiersze form doręczenia (po `render`); null – bez układu telefonu. */
let deliveryForms = null;
const DELIVERY_FORMS = [
  ["image", "#as-image", "Obrazek", "Podgląd w rozmowie", "avatar"],
  ["file", "#as-file", "Plik", "Do pobrania przez rozmówcę", "save"],
  ["url", "#as-url", "Odnośnik (URL)", "Adres pliku na serwerze w treści wiadomości", "link"],
  ["direct", "#as-direct", "Bezpośrednio", "Do rozmówcy bez serwera plików – musi być połączony", "transfers"],
];
function mobileLayout() {
  const v = Hejka.m.view({ onClose: cancel });
  const forms = Hejka.m.list({ label: "Wyślij jako", row: ([kind, sel, title, sub, icon]) => ({ title, sub, icon,
    disabled: $(sel).disabled, open: () => send(kind) }) });
  v.push({ title: "Wyślij jako", body: [$("#delivery-warn"), $("#delivery-preview"), $("#delivery-file"),
    h("h2", { class: "m-section" }, "Wyślij jako"), forms.el] });
  // Wstecz systemu na dnie – jak „‹”: Anuluj (pliki przygotowane do wysyłki są usuwane).
  Hejka.onBack(() => { if (v.depth() > 1) return false; cancel(); return true; });
  deliveryForms = () => forms.update(DELIVERY_FORMS.concat(pluginForms()).filter(([, sel]) => !$(sel).hidden));
  deliveryForms();
}
Hejka.m.whenActive(mobileLayout);

/** Wiersze form wtyczek dla układu telefonu (jak DELIVERY_FORMS). */
function pluginForms() {
  return view.forms.map((f, i) => [{ plugin: f.plugin }, `#as-plugin-${i}`, f.label, f.description || "Forma doręczenia wtyczki", "transfers"]);
}

/** Przyciski form doręczenia wtyczek w pasku „Wyślij jako:” – za formami programu. */
function showPluginForms() {
  for (const b of document.querySelectorAll(".delivery-plugin")) b.remove();
  const before = $("#delivery-bar .spacer");
  view.forms.forEach((f, i) => {
    const b = h("button", { type: "button", class: "button delivery-plugin", id: `as-plugin-${i}`,
      title: f.description || f.label }, f.label);
    b.addEventListener("click", () => send({ plugin: f.plugin }));
    before.before(b);
  });
}

async function load() {
  view.target = await invoke("delivery_target").catch(() => null);
  view.i = 0;
  view.sent = new Set();
  if (!view.target) { appWindow.close(); return; }
  view.info = await invoke("file_upload_info", { account: view.target.account }).catch(() => null);
  view.forms = await invoke("plugin_upload_forms").catch(() => []);
  showPluginForms();
  render();
}
listen("delivery-target", load);
load();
