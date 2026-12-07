// Dymek powiadomienia (wzór frmInfoAlert, 340×130): tytuł i tekst, znika po czasie z ustawień;
// kliknięcie otwiera rozmowę, × zamyka. Najechanie myszą wstrzymuje znikanie.
"use strict";

const { invoke, listen, $, h, fragment } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
let timer = null;
let seconds = 6;

function arm() {
  clearTimeout(timer);
  timer = setTimeout(() => appWindow.close(), seconds * 1000);
}

const closeButton = $("#popup-close");
let shown = null;

/** Dymek ze szablonu skórki `toast` – tytuł i treść jako tekst, przycisk zamykania – element programu. */
function render() {
  if (!shown) return;
  document.body.replaceChildren(fragment("toast", {
    values: { title: shown.title, text: shown.text },
    slots: {
      "state-icon": h("span", { class: "status-dot", dataset: { status: "available" }, "aria-hidden": "true" }),
      close: closeButton,
    },
    cls: "toast-body",
  }));
}

function show(v) {
  if (!v) return appWindow.close();
  shown = { title: String(v.title ?? ""), text: String(v.text ?? "") };
  render();
  seconds = v.seconds;
  arm();
}
Hejka.onTemplates(render);

document.body.addEventListener("mouseenter", () => clearTimeout(timer));
document.body.addEventListener("mouseleave", arm);
document.body.addEventListener("click", (ev) => {
  if (ev.target.closest("#popup-close")) return appWindow.close();
  invoke("popup_open").catch(() => appWindow.close());
});
listen("popup", show);
invoke("popup_view").then(show).catch(() => appWindow.close());
