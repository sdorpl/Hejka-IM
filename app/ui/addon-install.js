// Instalator dodatków: opis paczki .hjk sprawdzonej w rdzeniu, instalacja po potwierdzeniu.
// Dane z paczki – tylko textContent (Hejka.h).
"use strict";

const { invoke, listen, $, h, notice, confirm } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const ACTIVATE = { skin: "Używaj tej skórki", emoticons: "Włącz ten zestaw emotikon", sounds: "Używaj tego zestawu dźwięków",
  plugin: "Włącz wtyczkę po instalacji" };

const size = (n) => (n < 1024 * 1024 ? `${Math.max(1, Math.round(n / 1024))} KiB` : `${(n / 1024 / 1024).toFixed(1)} MiB`);

async function load() {
  const p = await invoke("addon_pending").catch(() => null);
  if (!p) {
    $("#name").textContent = "Brak paczki do zainstalowania";
    $("#install").disabled = true;
    return;
  }
  const a = p.info;
  $("#kind").textContent = p.kind_label;
  $("#name").textContent = a.name;
  $("#version").textContent = a.version ? `wersja ${a.version}` : "";
  $("#facts").replaceChildren(...[
    ["Sieć", a.protocol], ["Autor", a.author], ["Licencja", a.license], ["Identyfikator", a.id], ["Plik", p.file],
    ["Zawartość", `${p.files} ${p.files === 1 ? "plik" : "plików"}, ${size(p.bytes)}`],
  ].filter(([, v]) => v).flatMap(([k, v]) => [h("dt", {}, k), h("dd", {}, v)]));
  $("#description").textContent = a.description || "Autor nie dodał opisu.";
  $("#replace").hidden = p.replaces === null || p.replaces === undefined;
  $("#replace").textContent = `Zastąpi zainstalowaną wersję${p.replaces ? ` ${p.replaces}` : ""}.`;
  $("#warnings").replaceChildren(...(a.warnings || []).map((w) => h("p", { class: "warn" }, w)));
  $("#activate-label").textContent = ACTIVATE[a.kind];
  // Wtyczka: uprawnienia z opisu – instalacja oznacza zgodę (można je potem odebrać w menedżerze).
  const plugin = a.kind === "plugin";
  $("#permissions-title").hidden = !plugin;
  $("#permissions").hidden = !plugin || !p.permissions.length;
  $("#permissions-title").textContent = p.permissions.length
    ? "Uprawnienia wtyczki (instalacja oznacza zgodę):"
    : "Wtyczka nie prosi o żadne uprawnienia.";
  // Wtyczka sieci: lista serwerów, z którymi może się łączyć (uprawnienie „network”).
  $("#permissions").replaceChildren(...p.permissions.map((x) => h("li", { title: x.id }, x.label,
    x.id === "network" && (a.network || []).length ? `: ${a.network.join(", ")}` : "",
    x.id === "http" && (a.http || []).length ? `: ${a.http.join(", ")}` : "",
    x.id === "xmpp" && (a.xmpp || []).length ? `: ${a.xmpp.join(", ")}` : "")),
  // API 3: własne odnośniki w treści rozmów (wzorzec → adres).
  ...(a.links || []).map((l) => h("li", { class: "link-rule" }, `Odnośnik w rozmowach: ${l}`)));
  $("#install").disabled = false;
  $("#install").focus();
}

$("#install").addEventListener("click", async () => {
  $("#install").disabled = true;
  try {
    const activate = $("#activate").checked;
    const info = await invoke("addon_install", { activate });
    if (activate && info.kind === "skin") await offerSuggested(info);
    appWindow.close();
  } catch (e) {
    notice(e);
    load();
  }
});
/** Polecane zestawy włączonej skórki – pytanie; nieudane – komunikat, skórka zostaje. */
async function offerSuggested(info) {
  try {
    const sets = await invoke("skin_suggests", { id: info.id });
    if (!sets.length) return;
    const names = sets.map((x) => (x.kind === "emoticons" ? `emotikony „${x.name}”` : `dźwięki „${x.name}”`));
    if (await confirm("Polecane zestawy", `Skórka „${info.name}” poleca ${names.join(" i ")}. Czy włączyć je też?`)) {
      await invoke("skin_suggests_apply", { id: info.id });
    }
  } catch (e) {
    notice(e);
  }
}

$("#cancel").addEventListener("click", () => { invoke("addon_cancel").catch(() => {}); appWindow.close(); });
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") $("#cancel").click();
  if (ev.key === "Enter" && !$("#install").disabled && ev.target.tagName !== "BUTTON") $("#install").click();
});
listen("addon-pending", load);
load();
