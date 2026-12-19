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
