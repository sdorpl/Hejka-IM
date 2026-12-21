// Okno „Dodatki”: zainstalowane skórki, zestawy emotikon i dźwięków oraz wtyczki (menedżer wtyczek:
// włączanie, uprawnienia, ustawienia, stan); instalacja z pliku i usuwanie. Opisy, nazwy poleceń
// i pól pochodzą z paczek – tylko textContent (Hejka.h), bez HTML wtyczki.
"use strict";

const { invoke, listen, $, h, confirm } = Hejka;
// Układ telefonu: pasek komunikatów okna (#notices) zostaje poza poziomami widoku (strona dodatku
// przenosi `#details` na poziom), więc błąd działania nie byłby widoczny – zamiast niego snackbar.
const notice = (e) => (phone ? Hejka.m.snackbar(String(e)) : Hejka.notice(e));
const appWindow = window.__TAURI__.window.getCurrentWindow();
const KINDS = ["skin", "emoticons", "sounds", "plugin"];
// Adres „#rodzaj” albo „#plugin:identyfikator” (strona wtyczki – akcja „open” wtyczki, API 3).
const [hashKind, hashPick] = location.hash.slice(1).split(":");
const view = { kind: KINDS.includes(hashKind) ? hashKind : "skin", list: [], picked: hashPick || null,
  safe: null };

const STATES = { starting: "uruchamia się", running: "działa", error: "błąd", failed: "błąd przy starcie – zatrzymana", hung: "zawieszona – wyłączona",
  flood: "zalew wiadomości – wyłączona", stopped: "zatrzymana" };
const PLACES = { program: "menu Program", contact: "menu kontaktu", chat: "okno rozmów",
  contacts: "menu zaznaczonych kontaktów", text: "menu tekstu w oknie rozmowy", settings: "strona wtyczki" };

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
  if (phone) phone.render();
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

/** Pole ustawień: przełącznik, liczba albo tekst; zmiana zapisuje się od razu (tekst – po chwili). */
function settingField(a, p, f) {
  const v = p.values[f.id];
  const save = () => saveSettings(a, p);
  let input;
  if (f.type === "bool") {
    input = h("input", { type: "checkbox", class: "switch", "data-field": f.id, checked: !!v, onchange: save });
  } else {
    let timer = 0;
    input = h("input", { type: f.type === "number" ? "number" : "text", "data-field": f.id, value: String(v ?? ""),
      min: f.type === "number" ? f.min : null, max: f.type === "number" ? f.max : null,
      maxlength: f.type === "text" ? f.max : null,
      oninput: () => { clearTimeout(timer); timer = setTimeout(save, 700); }, onchange: save });
  }
  const text = h("span", { class: "label" }, f.label, f.help ? h("small", { class: "help" }, f.help) : "");
  return h("label", { class: f.type === "bool" ? "row toggle" : "row field" },
    ...(f.type === "bool" ? [text, input] : [text, input]));
}

/** Elementy z nagłówkami grup (`group`) – bez grupy na początku, potem grupy w kolejności z opisu. */
function grouped(items, draw) {
  const order = [];
  const groups = new Map();
  for (const it of items) {
    const g = it.group || "";
    if (!groups.has(g)) { groups.set(g, []); order.push(g); }
    groups.get(g).push(it);
  }
  return order.flatMap((g) => [g ? h("div", { class: "group" }, g) : "", ...groups.get(g).map(draw)]);
}

function card(title, ...children) {
  return h("section", { class: "card" }, title ? h("h2", {}, title) : "", ...children);
}

/** Strona wtyczki: nagłówek z włączeniem, stan (także kont sieci – `info`), ustawienia z grupami
 * i działaniami (polecenia `settings`), szczegóły z uprawnieniami (rysowane przez program). */
function renderPlugin(a, p) {
  const problems = [a.error, p.disabled_reason, p.state === "error" ? p.message : ""].filter(Boolean);
  const actions = p.commands.filter((c) => c.place === "settings");
  // Od 0.9.20: polecenia menu z własnym widokiem (`opens`) – przycisk „Otwórz…” przy działaniach.
  const windows = p.commands.filter((c) => c.place === "program" && c.opens);
  const elsewhere = p.commands.filter((c) => c.place !== "settings");
  const running = p.enabled && !view.safe && (p.state === "running" || p.wasm);
  const status = (p.status || []).map((s) => h("div", { class: "account" },
    h("div", { class: "group" }, s.account), facts(s.rows)));
  $("#details").replaceChildren(
    h("header", { class: "plugin-head" },
      h("div", { class: "title" }, a.name, a.version ? h("span", { class: "ver" }, ` ${a.version}`) : ""),
      h("label", { class: "row toggle" }, h("span", { class: "label" }, "Włączona"),
        h("input", { type: "checkbox", class: "switch", id: "plugin-enabled", checked: p.enabled,
          disabled: !!a.error, onchange: (ev) => setEnabled(a, ev.target.checked) }))),
    view.safe ? h("div", { class: "error" }, view.safe.reason === "argument"
      ? "Tryb awaryjny (--bez-wtyczek): wtyczki nie są uruchamiane."
      : "Tryb awaryjny: wybierz rozwiązanie w oknie „Wykryto problem”.") : "",
    ...problems.map((t) => h("div", { class: "error" }, t)),
    card("Stan", facts([["Wtyczka", stateText(p)]]),
      p.state !== "error" && p.message ? h("div", { class: "meta" }, `Ostatni komunikat: ${p.message}`) : "",
      ...status,
      a.protocol && !status.length ? h("div", { class: "meta" }, p.enabled
        ? `Stan konta pojawi się po połączeniu z siecią ${a.protocol}.`
        : `Konto sieci ${a.protocol} dodasz w Ustawieniach → Konta.`) : ""),
    p.fields.length ? card("Ustawienia", h("div", { id: "plugin-settings", class: "rows" },
      ...grouped(p.fields, (f) => settingField(a, p, f)))) : "",
    actions.length || windows.length ? card("Działania", ...windows.map((c) => h("button", { type: "button",
      class: "button action", disabled: !running, onclick: () => runCommand(a, c) }, `Otwórz: ${c.label}`)), ...grouped(actions, (c) => h("button", { type: "button", class: "button action",
      disabled: !running, onclick: () => runCommand(a, c) }, c.label)),
    !running ? h("div", { class: "meta" }, "Działania są dostępne, gdy wtyczka działa.") : "") : "",
    (p.news || []).length ? card("Źródła powiadomień", h("div", { class: "rows" }, ...p.news.map((n) =>
      h("label", { class: "row toggle" }, h("span", { class: "label" }, n.name),
        h("input", { type: "checkbox", class: "switch", "data-news": n.id, checked: n.enabled,
          onchange: (ev) => setNews(a, n.id, ev.target.checked) }))))) : "",
    h("details", { class: "card more" }, h("summary", {}, "Szczegóły i uprawnienia"),
      facts([["Autor", a.author], ["Licencja", a.license], ["Identyfikator", a.id],
        ["Rodzaj", p.wasm ? "wtyczka sieci (WASM)" : "skrypt JS"], ["API", p.api ? String(p.api) : ""]]),
      a.description ? h("p", { class: "desc" }, a.description) : "",
      h("div", { class: "group" }, "Uprawnienia"),
      p.permissions.length
        ? h("ul", { class: "perms" }, ...p.permissions.map((perm) => h("li", {}, h("label", { class: "check" },
          h("input", { type: "checkbox", "data-perm": perm.id, checked: perm.granted, onchange: () => grant(a) }),
          perm.label))))
        : h("div", { class: "meta" }, "Wtyczka nie prosi o żadne uprawnienia."),
      (a.network || []).length ? h("div", { class: "meta" }, `Serwery: ${a.network.join(", ")}`) : "",
      (a.http || []).length ? h("div", { class: "meta" }, `Pobieranie i wysyłanie (https): ${a.http.join(", ")}`) : "",
      (a.links || []).length ? h("div", { class: "meta" }, `Odnośniki w rozmowach: ${a.links.join("; ")}`) : "",
      (a.xmpp || []).length ? h("div", { class: "meta" }, `Rozszerzenia XMPP: ${a.xmpp.join(", ")}`) : "",
      elsewhere.length ? h("div", { class: "meta" }, `Polecenia w oknach: ${elsewhere
        .map((c) => `${c.label} (${PLACES[c.place]})`).join(", ")}`) : ""),
    a.ui ? contractCard(a) : "",
  );
}

const VAR_TYPES = { color: "kolor", length: "długość", number: "liczba", font: "czcionka", image: "obrazek" };
/** „Dla twórców skórek” (od 0.9.20): kontrakt okien wtyczki – co skórka może zmienić sekcją `plugins`. Szablon Lit,
 *  bo pojemnik jest odnawiany razem ze stroną; napisy pochodzą z paczki. */
function contractCard(a) {
  const box = h("div", { class: "contract" });
  const { html, nothing } = Lit;
  const c = a.ui;
  const rows = (title, map, name, extra) => {
    const all = Object.entries(map || {});
    return all.length ? html`<div class="group">${title}</div><dl class="facts contract-list">${all.map(([k, v]) => html`<dt><code>${name(k)}</code></dt>
      <dd>${typeof v === "string" ? v : v.description}${extra ? extra(v) : nothing}</dd>`)}</dl>` : nothing;
  };
  const names = (o) => Object.keys(o || {});
  const variable = (v) => html`<div class="meta">${VAR_TYPES[v.type] || v.type}, domyślnie <code>${v.default}</code>${v.runtime
    ? " – wartość podaje też wtyczka" : ""}</div>`;
  const hook = (v) => html`<div class="meta">${[
    ["znaczniki", names(v.markers).map((m) => `{{${m}}}`)], ["miejsca", names(v.slots)], ["akcje", names(v.actions)], ["wymagane", v.required || []],
  ].filter(([, l]) => l.length).map(([t, l]) => `${t}: ${l.join(", ")}`).join("; ")}</div>`;
  Lit.render(html`<details class="card more"><summary>Dla twórców skórek</summary>
    <div class="meta">Wersja kontraktu okien: ${c.version}. Skórka zmienia te okna sekcją „plugins” opisu dodatku.</div>
    ${rows("Zmienne", c.variables, (k) => `--px-${a.id}-${k}`, variable)}
    ${rows("Części", c.parts, (k) => `${a.id}.${k}`)}
    ${rows("Stany", c.states, (k) => k)}
    ${rows("Hooki (szablony)", c.hooks, (k) => k, hook)}
    <button type="button" class="button action" @click=${() => invoke("plugin_contract_save", { id: a.id }).catch(notice)}>Zapisz kontrakt…</button>
  </details>`, box);
  return box;
}

async function runCommand(a, c) {
  try {
    await invoke("plugin_command", { id: a.id, command: c.id, account: null, jid: null, contacts: null, text: null });
  } catch (e) {
    notice(e);
  }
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
    Object.assign(p.values, values);
  } catch (e) {
    notice(e);
    load();
  }
}

// Układ telefonu (nowy interfejs, etap 12d R2 – mobile.js): poziomy Rodzaje → lista dodatków rodzaju (K2:
// wtyczka z przełącznikiem „Włączona”, „⋮” – Szczegóły/Usuń) → strona dodatku (ta sama co na komputerze –
// `#details` przeniesiony na poziom); „Zainstaluj z pliku…” jako akcja główna (K3). Wstecz cofa poziom.
const KIND_NAMES = { skin: "Skórki", emoticons: "Emotikony", sounds: "Dźwięki", plugin: "Wtyczki" };
const KIND_ICONS = { skin: "skin", emoticons: "emoticons", sounds: "sound", plugin: "addons" };
let phone = null;
function mobileLayout() {
  const M = Hejka.m;
  const mv = M.view();
  const install = () => M.primary({ label: "Zainstaluj z pliku…", icon: "open", run: () => Hejka.pickPackage() });
  const kinds = M.list({
    label: "Rodzaje dodatków",
    row: (k) => ({ title: KIND_NAMES[k], icon: KIND_ICONS[k], open: () => openKind(k) }),
  });
  kinds.update(KINDS);
  const subOf = (a) => (a.error ? a.error : a.builtin ? "wbudowany" : a.plugin ? `${a.version ? `${a.version} · ` : ""}${stateText(a.plugin)}`
    : [a.version, a.author].filter(Boolean).join(" · "));
  const menuOf = (a) => [
    { label: "Szczegóły", icon: "about", bold: true, action: () => openAddon(a) },
    ...(a.builtin ? [] : [null, { label: "Usuń", icon: "delete", danger: true, action: () => removeAddon(a) }]),
  ];
  const addons = M.list({
    label: "Dodatki",
    row: (a) => ({
      title: a.name, sub: subOf(a), icon: KIND_ICONS[view.kind], cls: a.error || a.plugin?.state === "error" ? "m-row-error" : "",
      open: () => openAddon(a), menu: () => menuOf(a),
      head: { name: a.name, sub: [KIND_NAMES[view.kind], a.version].filter(Boolean).join(" ") },
      toggle: a.plugin ? { checked: a.plugin.enabled, disabled: !!a.error, change: (on) => setEnabled(a, on) } : null,
    }),
    empty: { text: "Brak dodatków tego rodzaju. Dodatek instaluje się z paczki .hjk." },
  });
  const details = $("#details");
  const home = details.parentNode;
  function openKind(k) {
    view.kind = k;
    view.picked = null;
    addons.update([]);
    mv.push({ title: KIND_NAMES[k], body: [addons.el, install()] });
    load();
  }
  function openAddon(a) {
    view.picked = a.id;
    render();
    mv.push({ title: a.name, body: [details], menu: () => menuOf(a).slice(1).filter(Boolean),
      onLeave: () => home.append(details) });
  }
  async function removeAddon(a) {
    if (!await confirm("Usuń dodatek", `Czy na pewno usunąć „${a.name}”?`, "Usuń", "Anuluj")) return;
    try {
      await invoke("addon_remove", { kind: view.kind, id: a.id });
      M.snackbar(`Usunięto: ${a.name}`);
    } catch (e) {
      M.snackbar(String(e));
    }
  }
  phone = {
    render() {
      if (mv.depth() < 2) return;
      addons.update(view.list);
      const want = phone.pending && view.list.find((x) => x.id === phone.pending);
      if (want) { phone.pending = null; if (mv.depth() === 2) openAddon(want); return; }
      // Strona dodatku, którego już nie ma (usunięty) – z powrotem do listy.
      if (mv.depth() > 2 && !view.list.some((x) => x.id === view.picked)) mv.pop();
    },
    /** Strona rodzaju (i dodatku `id`) – adres „#rodzaj:id” albo akcja „open” wtyczki. */
    go(kind, id) {
      mv.reset();
      openKind(kind);
      if (id) phone.pending = id;
    },
    pending: null,
  };
  mv.push({ title: "Dodatki", body: [kinds.el, install()] });
  if (hashKind && KINDS.includes(hashKind)) phone.go(hashKind, hashPick || null);
}

function setKind(kind) {
  if (!KINDS.includes(kind)) return;
  if (phone) return phone.go(kind);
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
Hejka.m.whenActive(mobileLayout);
listen("addons-changed", load);
listen("plugins-changed", load);
listen("plugins-state", () => { if (view.kind === "plugin") load(); });
listen("addons-tab", setKind);
listen("addons-pick", (id) => {
  if (phone) return phone.go("plugin", id);
  view.kind = "plugin";
  view.picked = id;
  load();
});
load();
