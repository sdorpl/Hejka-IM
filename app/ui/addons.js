// Okno „Dodatki”: zainstalowane skórki, zestawy emotikon i dźwięków oraz wtyczki (menedżer wtyczek:
// włączanie, uprawnienia, ustawienia, stan); instalacja z pliku i usuwanie. Opisy, nazwy poleceń
// i pól pochodzą z paczek – tylko textContent (Hejka.h), bez HTML wtyczki.
"use strict";

const { invoke, listen, $, h, notice, confirm } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const KINDS = ["skin", "emoticons", "sounds", "plugin"];
// Adres „#rodzaj” albo „#plugin:identyfikator” (strona wtyczki – akcja „open” wtyczki, API 3).
const [hashKind, hashPick] = location.hash.slice(1).split(":");
const view = { kind: KINDS.includes(hashKind) ? hashKind : "skin", list: [], picked: hashPick || null,
  safe: null };

const STATES = { starting: "uruchamia się", running: "działa", error: "błąd", hung: "zawieszona – wyłączona",
  flood: "zalew wiadomości – wyłączona", stopped: "zatrzymana" };
const PLACES = { program: "menu Program", contact: "menu kontaktu", chat: "okno rozmów",
  contacts: "menu zaznaczonych kontaktów", text: "menu tekstu w oknie rozmowy" };

async function load() {
  try {
    if (view.kind === "plugin") {
      const r = await invoke("plugin_list");
      view.safe = r.safe;
      view.list = r.plugins.map((p) => ({ ...p.info, plugin: p }));
    } else {
      view.list = await invoke("addon_list", { kind: view.kind });
    }
  } catch (e) {
    notice(e);
  }
  if (!view.list.some((a) => a.id === view.picked)) view.picked = view.list.length ? view.list[0].id : null;
  render();
}

function stateText(p) {
  if (view.safe) return "tryb awaryjny";
  if (!p.enabled) return "wyłączona";
  return STATES[p.state] || "włączona";
}

function render() {
  document.body.classList.toggle("plugin-kind", view.kind === "plugin");
  document.querySelectorAll("#kinds button").forEach((b) => b.classList.toggle("active", b.dataset.kind === view.kind));
  $("#list").replaceChildren(...view.list.map((a) => h("li", {
    class: [a.id === view.picked ? "picked" : "", a.error || a.plugin?.state === "error" ? "broken" : ""]
      .join(" ").trim() || null,
    onclick: () => { view.picked = a.id; render(); },
  }, h("span", {}, a.name),
  h("span", { class: "ver" }, a.builtin ? "wbudowany" : a.plugin ? stateText(a.plugin) : a.version))));
  if (!view.list.length && view.kind === "plugin") {
    $("#list").append(h("li", { class: "empty" }, "Brak wtyczek. Wtyczkę instaluje się z paczki .hjk."));
  }
  const a = view.list.find((x) => x.id === view.picked);
  $("#remove").disabled = !a || a.builtin;
  if (!a) {
    $("#details").replaceChildren();
    return;
  }
  if (a.plugin) {
    renderPlugin(a, a.plugin);
    return;
  }
  $("#details").replaceChildren(
    h("div", { class: "title" }, a.name),
    a.error ? h("div", { class: "error" }, a.error) : "",
    facts([["Wersja", a.version], ["Autor", a.author], ["Licencja", a.license], ["Identyfikator", a.id]]),
    a.description ? h("p", { class: "desc" }, a.description) : "",
  );
}

/** Opis dodatku jako pary „nazwa – wartość” (jak w instalatorze); puste wartości pominięte. */
function facts(rows) {
  return h("dl", { class: "facts" }, ...rows.filter(([, v]) => v)
    .flatMap(([k, v]) => [h("dt", {}, k), h("dd", {}, v)]));
}

/** Strona wtyczki: włączenie, stan, uprawnienia, polecenia i pola ustawień (rysowane przez program). */
function renderPlugin(a, p) {
  const problems = [a.error, p.disabled_reason, p.state === "error" ? p.message : ""].filter(Boolean);
  const fields = p.fields.map((f) => {
    const v = p.values[f.id];
    const input = f.type === "bool"
      ? h("input", { type: "checkbox", "data-field": f.id, checked: !!v })
      : h("input", { type: f.type === "number" ? "number" : "text", "data-field": f.id, value: String(v ?? ""),
        min: f.type === "number" ? f.min : null, max: f.type === "number" ? f.max : null,
        maxlength: f.type === "text" ? f.max : null });
    return h("label", { class: f.type === "bool" ? "check" : "field" },
      ...(f.type === "bool" ? [input, f.label] : [f.label, input]));
  });
  $("#details").replaceChildren(
    h("div", { class: "title" }, a.name, a.version ? ` ${a.version}` : ""),
    view.safe ? h("div", { class: "error" }, view.safe.reason === "argument"
      ? "Tryb awaryjny (--bez-wtyczek): wtyczki nie są uruchamiane."
      : "Tryb awaryjny: wybierz rozwiązanie w oknie „Wykryto problem”.") : "",
    ...problems.map((t) => h("div", { class: "error" }, t)),
    h("label", { class: "check" }, h("input", { type: "checkbox", id: "plugin-enabled", checked: p.enabled,
      disabled: !!a.error, onchange: (ev) => setEnabled(a, ev.target.checked) }), "Wtyczka włączona"),
    facts([["Stan", stateText(p)], ["Autor", a.author], ["Licencja", a.license], ["Identyfikator", a.id],
      ["Rodzaj", p.wasm ? "wtyczka sieci (WASM)" : "skrypt JS"], ["API", p.api ? String(p.api) : ""]]),
    p.state !== "error" && p.message ? h("div", { class: "meta" }, `Ostatni komunikat: ${p.message}`) : "",
    a.description ? h("p", { class: "desc" }, a.description) : "",
    h("div", { class: "section" }, "Uprawnienia"),
    p.permissions.length
      ? h("ul", { class: "perms" }, ...p.permissions.map((perm) => h("li", {}, h("label", { class: "check" },
        h("input", { type: "checkbox", "data-perm": perm.id, checked: perm.granted, onchange: () => grant(a) }),
        perm.label))))
      : h("div", { class: "meta" }, "Wtyczka nie prosi o żadne uprawnienia."),
    a.protocol ? h("div", { class: "section" }, `Sieć ${a.protocol}`) : "",
    a.protocol ? h("div", { class: "meta" }, "Konto tej sieci dodasz w Ustawieniach → Konta.") : "",
    (a.network || []).length ? h("div", { class: "meta" }, `Serwery: ${a.network.join(", ")}`) : "",
    (a.http || []).length ? h("div", { class: "meta" }, `Pobieranie i wysyłanie (https): ${a.http.join(", ")}`) : "",
    (a.links || []).length ? h("div", { class: "meta" }, `Odnośniki w rozmowach: ${a.links.join("; ")}`) : "",
    (a.xmpp || []).length ? h("div", { class: "meta" }, `Rozszerzenia XMPP: ${a.xmpp.join(", ")}`) : "",
    // API 3: źródła powiadomień – wyłączone nie dodają wpisów, ich wpisy znikają z widoku.
    (p.news || []).length ? h("div", { class: "section" }, "Źródła powiadomień") : "",
    (p.news || []).length ? h("ul", { class: "perms" }, ...p.news.map((n) => h("li", {}, h("label", { class: "check" },
      h("input", { type: "checkbox", "data-news": n.id, checked: n.enabled, onchange: (ev) => setNews(a, n.id, ev.target.checked) }),
      n.name)))) : "",
    p.commands.length ? h("div", { class: "section" }, "Polecenia") : "",
    p.commands.length ? h("div", { class: "meta" }, p.commands.map((c) => `${c.label} (${PLACES[c.place]})`)
      .join(", ")) : "",
    fields.length ? h("div", { class: "section" }, "Ustawienia") : "",
    fields.length ? h("form", { id: "plugin-settings", onsubmit: (ev) => { ev.preventDefault(); saveSettings(a, p); } },
      ...fields, h("button", { type: "submit", class: "button" }, "Zapisz ustawienia")) : "",
  );
}

async function setEnabled(a, enabled) {
  try {
    await invoke("plugin_set_enabled", { id: a.id, enabled });
  } catch (e) {
    notice(e);
  }
  load();
}

async function setNews(a, source, enabled) {
  try {
    await invoke("plugin_news_set", { id: a.id, source, enabled });
  } catch (e) {
    notice(e);
  }
  load();
}

async function grant(a) {
  const granted = [...document.querySelectorAll("[data-perm]")].filter((c) => c.checked).map((c) => c.dataset.perm);
  try {
    await invoke("plugin_grant", { id: a.id, granted });
  } catch (e) {
    notice(e);
  }
  load();
}

async function saveSettings(a, p) {
  const values = {};
  for (const f of p.fields) {
    const el = document.querySelector(`[data-field="${CSS.escape(f.id)}"]`);
    if (!el) continue;
    values[f.id] = f.type === "bool" ? el.checked : f.type === "number" ? Number(el.value) : el.value;
  }
  try {
    await invoke("plugin_settings_set", { id: a.id, values });
    notice("Zapisano ustawienia wtyczki.");
  } catch (e) {
    notice(e);
  }
}

function setKind(kind) {
  if (!KINDS.includes(kind)) return;
  view.kind = kind;
  view.picked = null;
  load();
}

$("#kinds").addEventListener("click", (ev) => {
  const b = ev.target.closest("[data-kind]");
  if (b) setKind(b.dataset.kind);
});
$("#install").addEventListener("click", () => Hejka.pickPackage());
$("#remove").addEventListener("click", async () => {
  const a = view.list.find((x) => x.id === view.picked);
  if (!a || a.builtin) return;
  if (!await confirm("Usuń dodatek", `Czy na pewno usunąć „${a.name}”?`)) return;
  try {
    await invoke("addon_remove", { kind: view.kind, id: a.id });
  } catch (e) {
    notice(e);
  }
});
$("#close").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape" && !document.querySelector("dialog[open]")) appWindow.close();
});
listen("addons-changed", load);
listen("plugins-changed", load);
listen("plugins-state", () => { if (view.kind === "plugin") load(); });
listen("addons-tab", setKind);
listen("addons-pick", (id) => {
  view.kind = "plugin";
  view.picked = id;
  load();
});
load();
