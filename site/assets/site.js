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
    for (const el of document.querySelectorAll("[data-latest]")) el.textContent = `(${tag})`;
  })
  .catch(() => {});
