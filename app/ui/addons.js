// Okno „Dodatki”: zainstalowane skórki, zestawy emotikon i dźwięków; instalacja z pliku i usuwanie.
// Opisy dodatków pochodzą z paczek – tylko textContent (Hejka.h).
"use strict";

const { invoke, listen, $, h, notice, confirm } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const view = { kind: "skin", list: [], picked: null };

async function load() {
  try {
    view.list = await invoke("addon_list", { kind: view.kind });
  } catch (e) {
    notice(e);
  }
  if (!view.list.some((a) => a.id === view.picked)) view.picked = view.list.length ? view.list[0].id : null;
  render();
}

function render() {
  document.querySelectorAll("#kinds button").forEach((b) => b.classList.toggle("active", b.dataset.kind === view.kind));
  $("#list").replaceChildren(...view.list.map((a) => h("li", {
    class: [a.id === view.picked ? "picked" : "", a.error ? "broken" : ""].join(" ").trim() || null,
    onclick: () => { view.picked = a.id; render(); },
  }, h("span", {}, a.name), h("span", { class: "ver" }, a.builtin ? "wbudowany" : a.version))));
  const a = view.list.find((x) => x.id === view.picked);
  $("#remove").disabled = !a || a.builtin;
  $("#details").replaceChildren(...(a ? [
    h("div", { class: "title" }, a.name),
    a.error ? h("div", { class: "error" }, a.error) : null,
    [a.author && `Autor: ${a.author}`, a.license && `Licencja: ${a.license}`, `Identyfikator: ${a.id}`]
      .filter(Boolean).join("   "),
    a.description ? `\n${a.description}` : "",
  ] : []));
}

$("#kinds").addEventListener("click", (ev) => {
  const b = ev.target.closest("[data-kind]");
  if (!b) return;
  view.kind = b.dataset.kind;
  view.picked = null;
  load();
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
load();
