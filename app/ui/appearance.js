// Okno „Dostosuj wygląd” (wzór: frmThemeOptions AQQ 3.0, AQQ-RS app/ui/theme_options.js – MIT): styl okna
// głównego i kolorystyka skórki. Zapis przez settings_update (rdzeń sprowadza wartości do zakresu
// i rozsyła „skin-changed” – okna przeliczają skórkę bez restartu).
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const SLIDERS = ["hue", "saturation", "brightness"];
const view = { saved: null, draft: null };
let phone = null;

const clampInt = (v, min, max) => {
  const n = Math.round(Number(v));
  return Number.isFinite(n) ? Math.max(min, Math.min(max, n)) : 0;
};

async function load() {
  let settings;
  let style;
  try {
    [settings, style] = await Promise.all([invoke("settings_get"), invoke("skin_style")]);
  } catch (e) {
    notice(e);
    return;
  }
  // „Według platformy” pokazujemy jako to, co działa teraz (Normalny na komputerze, Kompaktowy na Androidzie).
  const ap = settings.appearance;
  const mainStyle = ap.main_style === "auto" ? style.main_style : ap.main_style;
  // Opcje skórki: wartości jak w oknach (on/off/wybór) → zapis jako true/false albo wybór.
  view.skinOptions = style.system ? [] : style.skin_options || [];
  const skin = {};
  for (const o of view.skinOptions) {
    const v = (style.skin_values || {})[o.id] ?? o.default;
    skin[o.id] = o.type === "bool" ? v === "on" : v;
  }
  view.saved = { main_style: mainStyle, colors: { ...ap.colors }, options: { ...ap.options }, skin,
    frame: ap.system_frame !== true };
  // Własna ramka: tylko skórka, która ją ma, i bez wyglądu systemowego (tam ramka zawsze systemowa).
  const frameOff = style.system ? tr("Przy wyglądzie systemowym ramka okien jest zawsze systemowa.")
    : style.skin_frame !== true ? tr("Aktywna skórka nie ma własnej ramki okien.") : "";
  $("#custom-frame").disabled = !!frameOff;
  $("#custom-frame").parentElement.title = frameOff;
  view.draft = structuredClone(view.saved);
  const off = style.system ? tr("Przy wyglądzie systemowym kolorystyka nie działa.")
    : style.recolor === false ? tr("Aktywna skórka zablokowała możliwość zmiany kolorystyki.") : "";
  $("#colors").classList.toggle("off", !!off);
  $("#colors-off").hidden = !off;
  $("#colors-off").textContent = off;
  for (const id of [...SLIDERS, "defaults"]) $(`#${id}`).disabled = !!off;
  try {
    const skins = await invoke("addon_list", { kind: "skin" });
    const skin = skins.find((a) => a.id === settings.skin);
    $("#skin-name").textContent = style.system ? tr("Wygląd systemowy (bez skórki).")
      : skin ? tr("Skórka: {skin}", { skin: `${skin.name}${skin.version ? ` ${skin.version}` : ""}` }) : "";
  } catch (_) { /* bez nazwy */ }
  buildSkinOptions();
  $("#skin-options-none").textContent = style.system ? tr("Przy wyglądzie systemowym opcje skórki nie działają.")
    : tr("Aktywna skórka nie udostępnia własnych ustawień.");
  render();
}

/** Pola zakładki „Aktywna skórka” z opisu skórki: włącz / wyłącz albo lista wyboru (szablon Lit). */
function buildSkinOptions() {
  const { html, render: draw, repeat } = Lit;
  draw(repeat(view.skinOptions, (o) => o.id, (o) => {
    if (o.type === "bool") {
      return html`<label class="check"><input type="checkbox" data-skin-opt=${o.id}
        @change=${(ev) => { view.draft.skin[o.id] = ev.target.checked; render(); }}> ${o.label}</label>`;
    }
    return html`<label class="choice">${o.label} <select data-skin-opt=${o.id}
      @change=${(ev) => {
        if (o.choices.some(([id]) => id === ev.target.value)) view.draft.skin[o.id] = ev.target.value;
        render();
      }}>${repeat(o.choices, ([id]) => id, ([id, label]) => html`<option value=${id}>${label}</option>`)}</select></label>`;
  }), $("#skin-options"));
  $("#skin-options-none").hidden = view.skinOptions.length > 0;
}

function render() {
  const d = view.draft;
  document.querySelectorAll("input[name=main-style]").forEach((r) => { r.checked = r.value === d.main_style; });
  $("#custom-frame").checked = d.frame;
  document.querySelectorAll("[data-skin-opt]").forEach((el) => {
    const v = d.skin[el.dataset.skinOpt];
    if (el.type === "checkbox") el.checked = v === true; else el.value = v;
  });
  const o = d.options;
  document.querySelectorAll("input[data-opt]").forEach((c) => { c.checked = o[c.dataset.opt] === true; });
  document.querySelectorAll("input[name=avatars-mode]").forEach((r) => {
    r.checked = r.value === (o.avatars_selected_only ? "selected" : "always");
  });
  document.querySelectorAll("input[name=jid-mode]").forEach((r) => {
    r.checked = r.value === (o.jid_selected_only ? "selected" : "always");
  });
  $("#avatar-shape").value = o.avatar_shape || "skin";
  // Pola podrzędne czynne tylko przy włączonej opcji nadrzędnej (jak we wzorze).
  document.querySelectorAll("[data-sub]").forEach((box) => {
    box.querySelectorAll("input").forEach((i) => { i.disabled = !o[box.dataset.sub]; });
  });
  for (const k of SLIDERS) {
    $(`#${k}`).value = d.colors[k];
    $(`#${k}-val`).textContent = d.colors[k];
  }
  const changed = JSON.stringify(d) !== JSON.stringify(view.saved);
  if (changed && phone) phone.save();
  $("#ok").disabled = !changed;
  $("#apply").disabled = !changed;
}

document.querySelectorAll("input[data-opt]").forEach((c) => c.addEventListener("change", () => {
  if (c.dataset.opt in view.draft.options) view.draft.options[c.dataset.opt] = c.checked;
  render();
}));
for (const [name, key] of [["avatars-mode", "avatars_selected_only"], ["jid-mode", "jid_selected_only"]]) {
  document.querySelectorAll(`input[name=${name}]`).forEach((r) => r.addEventListener("change", () => {
    if (r.checked) view.draft.options[key] = r.value === "selected";
    render();
  }));
}
$("#avatar-shape").addEventListener("change", (ev) => { view.draft.options.avatar_shape = ev.target.value; render(); });
document.querySelectorAll("input[name=main-style]").forEach((r) => r.addEventListener("change", () => {
  if (r.checked && ["normal", "compact", "hybrid"].includes(r.value)) view.draft.main_style = r.value;
  render();
}));
$("#custom-frame").addEventListener("change", () => { view.draft.frame = $("#custom-frame").checked; render(); });
// Podgląd kolorystyki na żywo: okna przeliczają skórkę z wartościami suwaków bez zapisu ustawień
// (przeliczenie obrazków PNG trwa – najwyżej co 150 ms, ostatnia wartość zawsze dochodzi). OK/Zastosuj
// zapisuje, Anuluj i zamknięcie okna wracają do zapisanej kolorystyki.
const live = { timer: 0, sent: null };
function previewColors() {
  if (live.timer) return;
  live.timer = setTimeout(() => {
    live.timer = 0;
    const c = view.draft.colors;
    const same = JSON.stringify(c) === JSON.stringify(view.saved.colors);
    const want = same ? null : { ...c };
    if (JSON.stringify(want) === JSON.stringify(live.sent)) return;
    live.sent = want;
    invoke("skin_colors_preview", { colors: want }).catch(notice);
  }, 150);
}
function dropPreview() {
  clearTimeout(live.timer);
  live.timer = 0;
  if (live.sent === null) return Promise.resolve();
  live.sent = null;
  return invoke("skin_colors_preview", { colors: null }).catch(() => {});
}
for (const k of SLIDERS) {
  const el = $(`#${k}`);
  el.addEventListener("input", () => {
    view.draft.colors[k] = clampInt(el.value, Number(el.min), Number(el.max));
    render();
    previewColors();
  });
}
$("#defaults").addEventListener("click", () => {
  view.draft.colors = { hue: 0, saturation: 0, brightness: 0 };
  render();
  previewColors();
});

document.querySelectorAll("#sheets [data-sheet]").forEach((b) => b.addEventListener("click", () => {
  document.querySelectorAll("#sheets [data-sheet]").forEach((x) => {
    x.classList.toggle("active", x === b);
    x.setAttribute("aria-selected", String(x === b));
  });
  document.querySelectorAll(".sheet").forEach((s) => { s.hidden = s.id !== `sheet-${b.dataset.sheet}`; });
}));

async function apply() {
  if (!view.draft) return false;
  const draft = structuredClone(view.draft); // w czasie zapisu szkic może się dalej zmieniać (telefon)
  try {
    // Reszta wyglądu (wygląd systemowy, Fluent) – świeża z rdzenia, nie z chwili otwarcia okna.
    const fresh = await invoke("settings_get");
    await invoke("settings_update", { patch: { appearance: { ...fresh.appearance,
      main_style: draft.main_style, colors: draft.colors, options: draft.options,
      system_frame: !draft.frame } } });
    if (JSON.stringify(draft.skin) !== JSON.stringify(view.saved.skin)) {
      await invoke("skin_options_set", { values: draft.skin });
    }
    // Zapis wyglądu zdejmuje podgląd w rdzeniu – okno nie musi go cofać.
    clearTimeout(live.timer);
    live.timer = 0;
    live.sent = null;
    view.saved = draft;
    render();
    return true;
  } catch (e) {
    notice(e);
    return false;
  }
}

$("#apply").addEventListener("click", apply);
$("#ok").addEventListener("click", async () => { if (await apply()) appWindow.close(); });
// Anuluj – od razu bez podglądu; zamknięcie krzyżykiem albo Wstecz zdejmuje go rdzeń (`window_closed`).
$("#cancel").addEventListener("click", async () => { await dropPreview(); appWindow.close(); });
// Skórka zmieniona gdzie indziej (Ustawienia, instalator) – blokada kolorystyki mogła się zmienić.
listen("skin-changed", () => { if (view.draft && JSON.stringify(view.draft) === JSON.stringify(view.saved)) load(); });

// ------------------------------------------------------------------ układ telefonu (etap 12d R5)
// Dotychczasowa treść pod paskiem widoku; zmiany zapisują się od razu, bez OK i Zastosuj (jak w Ustawieniach).
Hejka.m.whenActive(() => {
  let timer = 0;
  let saving = Promise.resolve();
  const dirty = () => view.draft && JSON.stringify(view.draft) !== JSON.stringify(view.saved);
  const flush = () => {
    clearTimeout(timer);
    timer = 0;
    // Zapis po zapisie: każdy bierze świeże ustawienia z rdzenia.
    saving = saving.then(() => (dirty() ? apply() : true));
    return saving;
  };
  phone = { save() { clearTimeout(timer); timer = setTimeout(flush, 300); } };
  Hejka.m.adopt({ title: tr("Dostosuj wygląd"), onClose: async () => { await flush(); appWindow.close(); } });
  window.addEventListener("pagehide", () => { if (timer && dirty()) apply(); });
});

load();
