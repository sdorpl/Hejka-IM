// Forma doręczenia (wzór: frmDeliveryType): podgląd obrazka, nawigacja po plikach, „Wyślij jako:”
// Obrazek / Plik / URL / Bezpośrednio (Jingle – rozwinięcie wzoru). Chmura (Dropbox, OneDrive) – nie w programie, ale
// wtyczki JS mogą dodać własne formy (`plugin.upload`, od 0.9.9 – np. usługa wymiany plików): przyciski za formami
// programu; rozmówca dostaje odnośnik od wtyczki.
"use strict";

const { invoke, listen, $, h, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const view = { target: null, i: 0, sent: new Set(), info: null };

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
  pluginButtons(info.plugins || []);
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

/** Przyciski form doręczenia wtyczek (napis z opisu wtyczki, opis w podpowiedzi). */
function pluginButtons(forms) {
  const box = $("#as-plugins");
  const key = forms.map((f) => f.plugin).join(",");
  if (box.dataset.key === key) return;
  box.dataset.key = key;
  box.replaceChildren(...forms.map((f) => h("button", {
    type: "button", class: "button", "data-plugin": f.plugin,
    title: f.description || `Forma doręczenia wtyczki „${f.label}”`,
    onclick: () => send("plugin", f.plugin),
  }, f.label)));
}

async function send(delivery, plugin) {
  const t = view.target;
  // Jeden wybór dla wszystkich plików (Obrazek – tylko obrazki; pozostałe jako plik).
  for (const f of t.files) {
    if (view.sent.has(f.id)) continue;
    const d = delivery === "image" && (!f.image || f.too_big) ? "file" : delivery;
    try {
      await invoke("file_send", { account: t.account, jid: t.jid, id: f.id, delivery: d, plugin: plugin || null });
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
    disabled: $(sel) ? $(sel).disabled : false,
    open: () => (kind.startsWith("plugin:") ? send("plugin", kind.slice(7)) : send(kind)) }) });
  v.push({ title: "Wyślij jako", body: [$("#delivery-warn"), $("#delivery-preview"), $("#delivery-file"),
    h("h2", { class: "m-section" }, "Wyślij jako"), forms.el] });
  // Wstecz systemu na dnie – jak „‹”: Anuluj (pliki przygotowane do wysyłki są usuwane).
  Hejka.onBack(() => { if (v.depth() > 1) return false; cancel(); return true; });
  deliveryForms = () => forms.update([
    ...DELIVERY_FORMS.filter(([, sel]) => !$(sel).hidden),
    // Formy wtyczek (od 0.9.9) – te same przyciski co na komputerze.
    ...((view.info && view.info.plugins) || []).map((f) => ["plugin:" + f.plugin,
      `#as-plugins [data-plugin="${f.plugin}"]`, f.label, f.description || "Forma doręczenia wtyczki", "link"]),
  ]);
  deliveryForms();
}
Hejka.m.whenActive(mobileLayout);

async function load() {
  view.target = await invoke("delivery_target").catch(() => null);
  view.i = 0;
  view.sent = new Set();
  if (!view.target) { appWindow.close(); return; }
  view.info = await invoke("file_upload_info", { account: view.target.account }).catch(() => null);
  render();
}
listen("delivery-target", load);
load();
