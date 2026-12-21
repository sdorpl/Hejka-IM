// Język witryny: strona główna jest po polsku, angielska – w en/. Pierwsze wejście: język przeglądarki
// (polski → zostaje, inny → en/). Wybór flagą zapisuje się i ma pierwszeństwo. Bez JS działa sam odnośnik.
"use strict";
(() => {
  const KEY = "hejka-lang";
  const page = document.documentElement.lang;
  let saved = null;
  try { saved = localStorage.getItem(KEY); } catch { /* pamięć wyłączona – samo wykrywanie */ }

  // Roboty wyszukiwarek zgłaszają angielski – bez pominięcia polska strona wypadłaby z wyników.
  const robot = /bot|crawl|spider|slurp/i.test(navigator.userAgent);
  const wanted = saved === "pl" || saved === "en" ? saved
    : /^pl\b/i.test((navigator.languages && navigator.languages[0]) || navigator.language || "pl") ? "pl" : "en";
  // Tylko ze strony głównej: odnośnik prosto do en/ zawsze pokazuje angielską.
  if (page === "pl" && wanted === "en" && !robot) location.replace(`en/${location.hash}`);

  addEventListener("click", (event) => {
    const link = event.target.closest && event.target.closest("a.lang");
    if (!link) return;
    try { localStorage.setItem(KEY, link.hreflang); } catch { /* jak wyżej */ }
    const part = document.querySelector(".roster nav a[aria-current]");
    if (part) link.hash = part.hash; // ta sama część strony w drugim języku
  });
})();
