// Powiększanie zrzutów ekranu w oknie dialogowym (bez JS linki otwierają sam obrazek).
"use strict";

const box = document.getElementById("lightbox");
const img = box.querySelector("img");
const caption = box.querySelector(".caption");

for (const link of document.querySelectorAll("a.shot")) {
  link.addEventListener("click", (event) => {
    if (typeof box.showModal !== "function") return;
    event.preventDefault();
    const thumb = link.querySelector("img");
    img.src = link.href;
    img.alt = thumb ? thumb.alt : "";
    caption.textContent = thumb ? thumb.alt : "";
    box.showModal();
  });
}

box.addEventListener("click", (event) => {
  if (event.target === box || event.target === img) box.close();
});

// Numer najnowszego wydania przy przyciskach pobierania (bez sieci zostaje sam napis).
fetch("https://api.github.com/repos/sdorpl/Hejka-IM/releases/latest")
  .then((r) => (r.ok ? r.json() : null))
  .then((rel) => {
    const tag = rel && typeof rel.tag_name === "string" ? rel.tag_name.replace(/^v/, "") : "";
    if (!/^[0-9][0-9A-Za-z.\-]{0,30}$/.test(tag)) return;
    for (const el of document.querySelectorAll("[data-latest]")) el.textContent = tag;
  })
  .catch(() => {});

// Zaznaczenie bieżącej części strony na liście (jak wybrany kontakt); na telefonie zakładka wjeżdża w pasek.
const nav = document.querySelector(".roster nav");
const links = new Map([...nav.querySelectorAll('a[href^="#"]')].map((a) => [a.hash.slice(1), a]));
const sections = [...document.querySelectorAll("main > section[id]")];
let current = null;

function markCurrent() {
  const atEnd = innerHeight + scrollY >= document.documentElement.scrollHeight - 2;
  const passed = sections.filter((s) => s.getBoundingClientRect().top <= innerHeight * 0.35);
  const section = atEnd ? sections.at(-1) : passed.at(-1) || sections[0];
  const link = links.get(section.id);
  if (link === current) return;
  if (current) current.removeAttribute("aria-current");
  current = link;
  link.setAttribute("aria-current", "true");
  if (nav.scrollWidth > nav.clientWidth) nav.scrollLeft = link.offsetLeft - (nav.clientWidth - link.offsetWidth) / 2;
}

let waiting = false;
addEventListener("scroll", () => {
  if (waiting) return;
  waiting = true;
  requestAnimationFrame(() => { waiting = false; markCurrent(); });
}, { passive: true });
addEventListener("resize", markCurrent);
markCurrent();
