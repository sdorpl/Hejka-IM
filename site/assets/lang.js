// Język witryny: strona główna jest po polsku, pozostałe – w <kod>/ (lista w data-langs, składa ją site/_jezyki/build.py).
// Pierwsze wejście: pierwszy znany język przeglądarki, a gdy żadnego nie ma – angielski. Wybór flagą zapisuje się
// i ma pierwszeństwo. Bez JS działa sam odnośnik.
"use strict";
(() => {
  const KEY = "hejka-lang";
  const SOURCE = "pl";
  const page = document.documentElement.lang;
  const known = (document.documentElement.dataset.langs || SOURCE).split(" ");
  let saved = null;
  try { saved = localStorage.getItem(KEY); } catch { /* pamięć wyłączona – samo wykrywanie */ }

  // Roboty wyszukiwarek zgłaszają angielski – bez pominięcia polska strona wypadłaby z wyników.
  const robot = /bot|crawl|spider|slurp/i.test(navigator.userAgent);
  const browser = (navigator.languages && navigator.languages.length ? navigator.languages : [navigator.language || SOURCE])
    .map((code) => code.toLowerCase().split("-")[0]).find((code) => known.includes(code));
  const wanted = known.includes(saved) ? saved : browser || (known.includes("en") ? "en" : SOURCE);
  // Tylko ze strony głównej: odnośnik prosto do <kod>/ zawsze pokazuje ten język.
  if (page === SOURCE && wanted !== SOURCE && !robot) location.replace(`${wanted}/${location.hash}`);

  addEventListener("click", (event) => {
    const link = event.target.closest && event.target.closest("a.lang");
    if (!link) return;
    try { localStorage.setItem(KEY, link.hreflang); } catch { /* jak wyżej */ }
    const part = document.querySelector(".roster nav a[aria-current]");
    if (part) link.hash = part.hash; // ta sama część strony w wybranym języku
  });
})();
