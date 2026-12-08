// Ekran powitalny (wzór: ekran powitalny AQQ 3.0; na podstawie AQQ-RS app/ui/splash.html, MIT):
// obrazek skórki i napis z wersją; zamyka się po 2,2 s, kliknięciem albo klawiszem.
"use strict";

const { invoke } = window.__TAURI__.core;
const close = () => invoke("splash_close").catch(() => window.close());
/** Czas wyświetlania jak we wzorze. */
const SHOW_MS = 2200;
/** Największy rozmiar okna – jak splash::MAX_SIZE w rdzeniu. */
const MAX_W = 800, MAX_H = 600;

document.getElementById("splash").addEventListener("click", close);
document.addEventListener("keydown", close);

invoke("splash_get").then((page) => {
  const img = document.getElementById("splash-image");
  const text = document.getElementById("splash-text");
  const t = page.text;
  text.textContent = page.label;
  // Wartości sprawdził rdzeń (liczby w zakresie, kolor #rgb / #rrggbb).
  text.style.color = /^#[0-9a-f]{3}([0-9a-f]{3})?$/i.test(t.color) ? t.color : "#000";
  text.style.fontWeight = t.bold ? "bold" : "normal";
  img.onload = () => {
    // Obrazek większy niż okno (800×600) jest pomniejszany – napis razem z nim.
    const scale = Math.min(1, MAX_W / img.naturalWidth, MAX_H / img.naturalHeight);
    text.style.left = `${Number(t.x) * scale}px`;
    text.style.top = `${Number(t.y) * scale}px`;
    text.style.fontSize = `${Number(t.size) * scale}pt`;
    invoke("splash_ready", { width: img.naturalWidth, height: img.naturalHeight })
      .then(() => setTimeout(close, SHOW_MS)).catch(close);
  };
  img.onerror = close;
  img.src = page.image;
}).catch(close);
