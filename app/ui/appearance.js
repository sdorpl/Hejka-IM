// Okno „Dostosuj wygląd” (wzór: frmThemeOptions AQQ 3.0, AQQ-RS app/ui/theme_options.js – MIT): styl okna
// głównego i kolorystyka skórki. Zapis przez settings_update (rdzeń sprowadza wartości do zakresu
// i rozsyła „skin-changed” – okna przeliczają skórkę bez restartu).
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const SLIDERS = ["hue", "saturation", "brightness"];
const view = { saved: null, draft: null };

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
  view.saved = { main_style: mainStyle, colors: { ...ap.colors }, options: { ...ap.options } };
  view.draft = structuredClone(view.saved);
  const off = style.system ? "Przy wyglądzie systemowym kolorystyka nie działa."
    : style.recolor === false ? "Aktywna skórka zablokowała możliwość zmiany kolorystyki." : "";
  $("#colors").classList.toggle("off", !!off);
  $("#colors-off").hidden = !off;
  $("#colors-off").textContent = off;
  for (const id of [...SLIDERS, "defaults"]) $(`#${id}`).disabled = !!off;
  try {
    const skins = await invoke("addon_list", { kind: "skin" });
    const skin = skins.find((a) => a.id === settings.skin);
    $("#skin-name").textContent = style.system ? "Wygląd systemowy (bez skórki)."
      : skin ? `Skórka: ${skin.name}${skin.version ? ` ${skin.version}` : ""}` : "";
  } catch (_) { /* bez nazwy */ }
  render();
}

function render() {
  const d = view.draft;
  document.querySelectorAll("input[name=main-style]").forEach((r) => { r.checked = r.value === d.main_style; });
  const o = d.options;
  document.querySelectorAll("input[data-opt]").forEach((c) => { c.checked = o[c.dataset.opt] === true; });
  document.querySelectorAll("input[name=avatars-mode]").forEach((r) => {
    r.checked = r.value === (o.avatars_selected_only ? "selected" : "always");
  });
  document.querySelectorAll("input[name=jid-mode]").forEach((r) => {
    r.checked = r.value === (o.jid_selected_only ? "selected" : "always");
  });
  // Pola podrzędne czynne tylko przy włączonej opcji nadrzędnej (jak we wzorze).
  document.querySelectorAll("[data-sub]").forEach((box) => {
    box.querySelectorAll("input").forEach((i) => { i.disabled = !o[box.dataset.sub]; });
  });
  for (const k of SLIDERS) {
    $(`#${k}`).value = d.colors[k];
    $(`#${k}-val`).textContent = d.colors[k];
  }
  const changed = JSON.stringify(d) !== JSON.stringify(view.saved);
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
document.querySelectorAll("input[name=main-style]").forEach((r) => r.addEventListener("change", () => {
  if (r.checked && (r.value === "normal" || r.value === "compact")) view.draft.main_style = r.value;
  render();
}));
for (const k of SLIDERS) {
  const el = $(`#${k}`);
  el.addEventListener("input", () => {
    view.draft.colors[k] = clampInt(el.value, Number(el.min), Number(el.max));
    render();
  });
}
$("#defaults").addEventListener("click", () => {
  view.draft.colors = { hue: 0, saturation: 0, brightness: 0 };
  render();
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
  try {
    // Reszta wyglądu (wygląd systemowy, Fluent) – świeża z rdzenia, nie z chwili otwarcia okna.
    const fresh = await invoke("settings_get");
    await invoke("settings_update", { patch: { appearance: { ...fresh.appearance,
      main_style: view.draft.main_style, colors: view.draft.colors, options: view.draft.options } } });
    view.saved = structuredClone(view.draft);
    render();
    return true;
  } catch (e) {
    notice(e);
    return false;
  }
}

$("#apply").addEventListener("click", apply);
$("#ok").addEventListener("click", async () => { if (await apply()) appWindow.close(); });
$("#cancel").addEventListener("click", () => appWindow.close());
// Skórka zmieniona gdzie indziej (Ustawienia, instalator) – blokada kolorystyki mogła się zmienić.
listen("skin-changed", () => { if (view.draft && JSON.stringify(view.draft) === JSON.stringify(view.saved)) load(); });

load();
