// Dymek powiadomienia (wzór frmInfoAlert, 340×130): tytuł i tekst, znika po czasie z ustawień;
// kliknięcie otwiera rozmowę, × zamyka. Najechanie myszą wstrzymuje znikanie.
"use strict";

const { invoke, listen, $ } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
let timer = null;
let seconds = 6;

function arm() {
  clearTimeout(timer);
  timer = setTimeout(() => appWindow.close(), seconds * 1000);
}

function show(v) {
  if (!v) return appWindow.close();
  $("#popup-title").textContent = v.title;
  $("#popup-text").textContent = v.text;
  seconds = v.seconds;
  arm();
}

document.body.addEventListener("mouseenter", () => clearTimeout(timer));
document.body.addEventListener("mouseleave", arm);
document.body.addEventListener("click", (ev) => {
  if (ev.target.closest("#popup-close")) return appWindow.close();
  invoke("popup_open").catch(() => appWindow.close());
});
listen("popup", show);
invoke("popup_view").then(show).catch(() => appWindow.close());
