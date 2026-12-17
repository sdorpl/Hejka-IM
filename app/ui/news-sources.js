// Źródła powiadomień (wzór: frmSourceAdd – „RSS lub Atom”, „Poczta”, Włącz/Wyłącz, Edycja, Usuń,
// Zamknij; edytory frmSourceRSSEditor „Kanał RSS/Atom” i frmSourceMailEditor „Dodawanie poczty
// IMAP”). Wpisy źródeł trafiają do widoku „Powiadomienia”.
"use strict";

const { invoke, listen, $, h, ask, confirm, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const view = { list: [], picked: null };

const picked = () => view.list.find((s) => s.id === view.picked);
/** Edytor źródła: na telefonie (nowy interfejs) formularz na cały ekran, inaczej okno pytania. */
const editor = (opts) => (Hejka.m.active() ? Hejka.m.form(opts) : ask(opts));
const whatOf = (s) => (s.kind === "rss" ? s.url : `${s.user} @ ${s.host}:${s.port}`);
const stateOf = (s) => (!s.enabled ? "Wyłączone" : s.error ? `Błąd: ${s.error}`
  : s.kind === "mail" ? `Nieprzeczytane: ${s.unseen}` : "Działa");

function render() {
  if (view.picked && !picked()) view.picked = null;
  const box = $("#sources");
  if (!view.list.length) {
    box.replaceChildren(h("li", { class: "empty" }, "Brak źródeł. Dodaj kanał RSS/Atom albo skrzynkę pocztową."));
  } else {
    box.replaceChildren(...view.list.map((s) => {
      const what = s.kind === "rss" ? s.url : `${s.user} @ ${s.host}:${s.port}`;
      const state = !s.enabled ? "Wyłączone"
        : s.error ? `Błąd: ${s.error}`
        : s.kind === "mail" ? `Nieprzeczytane: ${s.unseen}` : "Działa";
      const li = h("li", { class: `transfer${s.id === view.picked ? " picked" : ""}${s.enabled ? "" : " dim"}`, tabindex: -1,
        onclick: () => { view.picked = s.id; render(); },
        ondblclick: () => edit(s) },
        h("span", { class: "t-icon", "data-icon": s.kind === "rss" ? "link" : "message", "aria-hidden": "true" }),
        h("span", { class: "t-main" },
          h("b", {}, s.name),
          h("span", { class: "dim" }, `${s.kind === "rss" ? "RSS/Atom" : "Poczta IMAP"} · ${what}`),
          h("span", { class: s.error && s.enabled ? "error" : "dim" }, state)));
      return li;
    }));
  }
  const s = picked();
  $("#toggle").disabled = !s;
  $("#toggle").textContent = s && !s.enabled ? "Włącz" : "Wyłącz";
  $("#edit").disabled = !s;
  $("#remove").disabled = !s;
  if (phone) phone.render();
}

async function load() {
  view.list = await invoke("news_sources").catch(() => []);
  render();
}

/** Edytor kanału RSS/Atom (wzór: „Adres URL kanału”, „Nazwa kanału RSS/Atom”). */
async function editRss(s) {
  await editor({
    title: "Kanał RSS/Atom",
    fields: [
      { name: "url", label: "Adres URL kanału", value: s ? s.url : "", placeholder: "https://…", max: 2048 },
      { name: "name", label: "Nazwa kanału RSS/Atom", value: s ? s.name : "", max: 100 },
    ],
    ok: "OK",
    validate: async (v) => {
      let name = v.name.trim();
      if (!name) {
        try { name = new URL(v.url.trim()).hostname; } catch { name = ""; }
      }
      try {
        await invoke("news_source_save", { source: { id: s ? s.id : null, kind: "rss", name, url: v.url }, password: "" });
        return null;
      } catch (e) {
        return e;
      }
    },
  });
  load();
}

/** Edytor skrzynki IMAP (wzór: nazwa skrzynki, użytkownik, hasło, serwer, port, SSL/TLS). */
async function editMail(s) {
  await editor({
    title: "Dodawanie poczty IMAP",
    text: "Hejka sprawdza nowe, nieprzeczytane wiadomości w skrzynce odbiorczej (tylko odczyt – protokół IMAP).",
    fields: [
      { name: "name", label: "Nazwa skrzynki pocztowej", value: s ? s.name : "", placeholder: "np. Moja skrzynka pocztowa", max: 100 },
      { name: "user", label: "Nazwa użytkownika", value: s ? s.user : "", placeholder: "np. janek@example.org", max: 256 },
      { name: "password", label: s && s.has_password ? "Hasło (puste – bez zmiany)" : "Hasło", type: "password", max: 1024 },
      { name: "host", label: "Adres serwera", value: s ? s.host : "", placeholder: "np. imap.example.org", max: 253 },
      { name: "port", label: "Port", value: s ? String(s.port) : "993", max: 5 },
      { name: "tls", label: "Serwer wymaga połączeń szyfrowanych SSL/TLS", type: "checkbox", value: s ? s.tls : true },
    ],
    ok: "OK",
    validate: async (v) => {
      const port = Number(v.port);
      if (!Number.isInteger(port) || port < 1 || port > 65535) return "Port musi być liczbą od 1 do 65535";
      if (!v.name.trim() || !v.user.trim() || !v.host.trim()) return "Proszę wypełnić cały formularz – wszystkie pola są wymagane.";
      try {
        await invoke("news_source_save", {
          source: { id: s ? s.id : null, kind: "mail", name: v.name, user: v.user, host: v.host, port, tls: v.tls },
          password: v.password,
        });
        return null;
      } catch (e) {
        return e;
      }
    },
  });
  load();
}

function edit(s) {
  if (!s) return;
  return s.kind === "rss" ? editRss(s) : editMail(s);
}

async function setEnabled(s, enabled) {
  await invoke("news_source_enable", { id: s.id, enabled }).catch(notice);
  load();
}

async function removeSource(s) {
  const text = `Usunąć źródło „${s.name}” razem z jego wpisami w powiadomieniach?`;
  const ok = Hejka.m.active() ? await confirm("Usuń źródło", text, "Usuń", "Anuluj") : await confirm("Źródła powiadomień", text);
  if (!ok) return false;
  await invoke("news_source_remove", { id: s.id }).catch(notice);
  load();
  return true;
}

// Układ telefonu (nowy interfejs, etap 12d R2 – mobile.js): lista źródeł (K2, przełącznik włączenia) → strona
// źródła (stan, adres, przełącznik); „Odśwież” w pasku listy, „Edytuj”/„Usuń” w pasku strony (K0), „Dodaj
// źródło…” jako akcja główna (K3) z wyborem rodzaju w arkuszu; edytory jako formularze na cały ekran (K4).
let phone = null;
function mobileLayout() {
  const M = Hejka.m;
  const mv = M.view();
  const icon = (s) => (s.kind === "rss" ? "link" : "message");
  const sources = M.list({
    label: "Źródła powiadomień",
    row: (s) => ({ title: s.name, sub: `${s.kind === "rss" ? "RSS/Atom" : "Poczta IMAP"} · ${stateOf(s)}`, icon: icon(s),
      cls: s.enabled && s.error ? "m-row-error" : "",
      toggle: { checked: s.enabled, change: (on) => setEnabled(s, on) }, open: () => openSource(s) }),
    empty: { text: "Brak źródeł. Dodaj kanał RSS/Atom albo skrzynkę pocztową – nowe wpisy pojawią się w Powiadomieniach." },
  });
  const facts = M.list({ label: "Źródło", row: (r) => ({ title: r.value, sub: r.label, icon: r.icon, toggle: r.toggle || null,
    cls: r.cls || "" }) });
  function add() {
    Hejka.popup([
      { label: "Kanał RSS lub Atom", icon: "link", action: () => editRss(null) },
      { label: "Skrzynka pocztowa (IMAP)", icon: "message", action: () => editMail(null) },
    ], 0, 0, { head: { name: "Dodaj źródło" } });
  }
  function openSource(s) {
    view.picked = s.id;
    mv.push({ title: s.name, body: [facts.el],
      actions: [{ icon: "edit", label: "Edytuj", run: () => edit(picked()) },
        { icon: "delete", label: "Usuń", run: async () => { const x = picked(); if (x && await removeSource(x)) mv.pop(); } }] });
    drawSource();
  }
  function drawSource() {
    const s = picked();
    if (!s) return;
    mv.top().setTitle(s.name);
    facts.update([
      { label: "Sprawdzanie", value: s.enabled ? "Włączone" : "Wyłączone", icon: "refresh",
        toggle: { checked: s.enabled, change: (on) => setEnabled(s, on) } },
      { label: "Stan", value: stateOf(s), icon: "notify", cls: s.enabled && s.error ? "m-row-error m-row-wrap" : "m-row-wrap" },
      { label: "Rodzaj", value: s.kind === "rss" ? "Kanał RSS/Atom" : "Poczta IMAP", icon: icon(s) },
      { label: s.kind === "rss" ? "Adres kanału" : "Skrzynka", value: whatOf(s), icon: "link", cls: "m-row-wrap" },
    ]);
  }
  phone = {
    render() {
      sources.update(view.list);
      if (mv.depth() < 2) return;
      if (picked()) drawSource(); else mv.pop();
    },
  };
  mv.push({ title: "Źródła powiadomień", body: [sources.el, M.primary({ label: "Dodaj źródło…", icon: "notify", run: add })],
    actions: [{ icon: "refresh", label: "Odśwież",
      run: () => invoke("news_refresh").then(() => M.snackbar("Sprawdzanie źródeł…"), (e) => M.snackbar(String(e))) }] });
  phone.render();
}
Hejka.m.whenActive(mobileLayout);

$("#add-rss").addEventListener("click", () => editRss(null));
$("#add-mail").addEventListener("click", () => editMail(null));
$("#edit").addEventListener("click", () => edit(picked()));
$("#toggle").addEventListener("click", () => {
  const s = picked();
  if (s) setEnabled(s, !s.enabled);
});
$("#remove").addEventListener("click", () => {
  const s = picked();
  if (s) removeSource(s);
});
$("#refresh").addEventListener("click", () => invoke("news_refresh").catch(notice));
$("#close").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape" && !document.querySelector("dialog[open]")) appWindow.close();
  if (ev.key === "Delete") $("#remove").click();
});
listen("news-sources-changed", load);
load();
