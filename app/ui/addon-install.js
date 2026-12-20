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
    if (phone) phone.render(null);
    return;
  }
  const a = p.info;
  $("#kind").textContent = p.kind_label;
  $("#name").textContent = a.name;
  $("#version").textContent = a.version ? `wersja ${a.version}` : "";
  // Fakty, ostrzeżenia i uprawnienia – szablony Lit (lit.js).
  const { html, render: draw, repeat } = Lit;
  draw([
    ["Sieć", a.protocol], ["Autor", a.author], ["Licencja", a.license], ["Identyfikator", a.id], ["Plik", p.file],
    ["Zawartość", `${p.files} ${p.files === 1 ? "plik" : "plików"}, ${size(p.bytes)}`],
  ].filter(([, v]) => v).map(([k, v]) => html`<dt>${k}</dt><dd>${v}</dd>`), $("#facts"));
  $("#description").textContent = a.description || "Autor nie dodał opisu.";
  $("#replace").hidden = p.replaces === null || p.replaces === undefined;
  $("#replace").textContent = `Zastąpi zainstalowaną wersję${p.replaces ? ` ${p.replaces}` : ""}.`;
  draw((a.warnings || []).map((w) => html`<p class="warn">${w}</p>`), $("#warnings"));
  $("#activate-label").textContent = ACTIVATE[a.kind];
  // Wtyczka: uprawnienia z opisu – instalacja oznacza zgodę (można je potem odebrać w menedżerze).
  const plugin = a.kind === "plugin";
  $("#permissions-title").hidden = !plugin;
  $("#permissions").hidden = !plugin || !p.permissions.length;
  $("#permissions-title").textContent = p.permissions.length
    ? "Uprawnienia wtyczki (instalacja oznacza zgodę):"
    : "Wtyczka nie prosi o żadne uprawnienia.";
  // Wtyczka sieci: lista serwerów, z którymi może się łączyć (uprawnienie „network”).
  const extra = (x) => (x.id === "network" && (a.network || []).length ? `: ${a.network.join(", ")}` : "")
    + (x.id === "http" && (a.http || []).length ? `: ${a.http.join(", ")}` : "")
    + (x.id === "xmpp" && (a.xmpp || []).length ? `: ${a.xmpp.join(", ")}` : "");
  draw(html`${repeat(p.permissions, (x) => x.id, (x) => html`<li title=${x.id}>${x.label}${extra(x)}</li>`)}${
    // API 3: własne odnośniki w treści rozmów (wzorzec → adres).
    (a.links || []).map((l) => html`<li class="link-rule">Odnośnik w rozmowach: ${l}</li>`)}`, $("#permissions"));
  $("#install").disabled = false;
  if (phone) phone.render(p);
  else $("#install").focus();
}

$("#install").addEventListener("click", async () => {
  $("#install").disabled = true;
  try {
    const activate = $("#activate").checked;
    const info = await invoke("addon_install", { activate });
    if (activate && info.kind === "skin") await offerSuggested(info);
    if (phone) Hejka.m.snackbarAfterClose(`Zainstalowano: ${info.name || $("#name").textContent}`);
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

// Układ telefonu (nowy interfejs, etap 12d R2 – mobile.js): opis paczki na cały ekran – nagłówek, dane,
// opis, uprawnienia wtyczki jako lista czytelnym pismem (K2), „Włącz po instalacji” jako przełącznik,
// „Zainstaluj” jako akcja główna (K3), po instalacji krótki komunikat w oknie głównym (K10); Wstecz = Anuluj.
let phone = null;
function mobileLayout() {
  const M = Hejka.m;
  const mv = M.view({ onClose: () => $("#cancel").click() });
  const perms = M.list({
    label: "Uprawnienia wtyczki",
    row: (x) => x, // wiersze gotowe (render)
    empty: { text: "Wtyczka nie prosi o żadne uprawnienia." },
  });
  const permsHead = h("h2", { class: "m-section", hidden: true }, "Uprawnienia – instalacja oznacza zgodę");
  const go = M.primary({ label: "Zainstaluj", icon: "save", run: () => $("#install").click() });
  const goButton = go.querySelector("button");
  const activate = $("#activate").closest("label");
  activate.classList.add("m-install-toggle");
  $("#activate").classList.add("m-switch");
  $("#activate").setAttribute("role", "switch");
  const body = h("div", { class: "m-install" }, $("#head"), $("#facts"), $("#description"), $("#replace"), $("#warnings"),
    activate, permsHead, perms.el, document.querySelector(".install-window > p.warn"));
  mv.push({ title: "Instalacja dodatku", body: [body, go] });
  const detail = (p, x) => {
    const list = x.id === "network" ? p.info.network : x.id === "http" ? p.info.http : x.id === "xmpp" ? p.info.xmpp : null;
    return (list || []).join(", ");
  };
  phone = {
    render(p) {
      goButton.disabled = !p;
      const plugin = p && p.info.kind === "plugin";
      permsHead.hidden = !plugin;
      perms.el.hidden = !plugin;
      if (!plugin) return;
      perms.update([
        ...p.permissions.map((x) => ({ title: x.label, sub: detail(p, x), icon: "privacy", cls: "m-row-wrap" })),
        ...(p.info.links || []).map((l) => ({ title: "Odnośnik w rozmowach", sub: l, icon: "link", cls: "m-row-wrap" })),
      ]);
    },
  };
  goButton.disabled = $("#install").disabled;
  new MutationObserver(() => { goButton.disabled = $("#install").disabled; })
    .observe($("#install"), { attributes: true, attributeFilter: ["disabled"] });
  load(); // układ mógł powstać po wczytaniu paczki – uprawnienia jeszcze raz, już na liście
}
Hejka.m.whenActive(mobileLayout);

$("#cancel").addEventListener("click", () => { invoke("addon_cancel").catch(() => {}); appWindow.close(); });
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") $("#cancel").click();
  if (ev.key === "Enter" && !$("#install").disabled && ev.target.tagName !== "BUTTON") $("#install").click();
});
listen("addon-pending", load);
load();
