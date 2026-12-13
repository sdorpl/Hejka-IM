// Źródła powiadomień (wzór: frmSourceAdd – „RSS lub Atom”, „Poczta”, Włącz/Wyłącz, Edycja, Usuń,
// Zamknij; edytory frmSourceRSSEditor „Kanał RSS/Atom” i frmSourceMailEditor „Dodawanie poczty
// IMAP”). Wpisy źródeł trafiają do widoku „Powiadomienia”.
"use strict";

const { invoke, listen, $, h, ask, confirm, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const view = { list: [], picked: null };

const picked = () => view.list.find((s) => s.id === view.picked);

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
}

async function load() {
  view.list = await invoke("news_sources").catch(() => []);
  render();
}

/** Edytor kanału RSS/Atom (wzór: „Adres URL kanału”, „Nazwa kanału RSS/Atom”). */
async function editRss(s) {
  await ask({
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
  await ask({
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

$("#add-rss").addEventListener("click", () => editRss(null));
$("#add-mail").addEventListener("click", () => editMail(null));
$("#edit").addEventListener("click", () => edit(picked()));
$("#toggle").addEventListener("click", async () => {
  const s = picked();
  if (!s) return;
  await invoke("news_source_enable", { id: s.id, enabled: !s.enabled }).catch(notice);
  load();
});
$("#remove").addEventListener("click", async () => {
  const s = picked();
  if (!s) return;
  if (!(await confirm("Źródła powiadomień", `Usunąć źródło „${s.name}” razem z jego wpisami w powiadomieniach?`))) return;
  await invoke("news_source_remove", { id: s.id }).catch(notice);
  load();
});
$("#refresh").addEventListener("click", () => invoke("news_refresh").catch(notice));
$("#close").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape" && !document.querySelector("dialog[open]")) appWindow.close();
  if (ev.key === "Delete") $("#remove").click();
});
listen("news-sources-changed", load);
load();
