// Edytor awatara (wzór: frmAvatar): wczytanie zdjęcia, przesuwanie i skala, przybornik (sepia, jasność,
// kontrast, nasycenie, rotacja), zapis JPG/PNG do 100 KB i ustawienie jako awatar konta (XEP-0084 + vCard).
// Pominięte: „Moje obrazy”, „Auto korekta”, „Naświetlenie” i ramka przed zapisem (docs/PLAN.md, etap 6).
"use strict";

const { invoke, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

/** Bok awatara w pikselach (XEP-0153 zaleca 32–96) i limit pliku. */
const OUT = 96;
const MAX_BYTES = 100 * 1024;
/** Największy wczytywany obrazek (bajty) – większe odrzucamy przed dekodowaniem. */
const MAX_INPUT = 20 * 1024 * 1024;

const account = Number(location.hash.slice(1));
const view = { img: null, off: { x: 0, y: 0 }, drag: null, blob: null, encoding: 0 };
const canvas = $("#preview");
const ctx = canvas.getContext("2d");

// ------------------------------------------------------------------ geometria

/** Ramka awatara na podglądzie: kwadrat na środku, 70% krótszego boku. */
function frame() {
  const f = Math.round(Math.min(canvas.width, canvas.height) * 0.7);
  return { x: (canvas.width - f) / 2, y: (canvas.height - f) / 2, size: f };
}

/** Skala obrazka (piksele obrazka → piksele podglądu): „Skalowanie” – od wypełnienia ramki ×¼ do ×4. */
function scale() {
  if (!view.img) return 1;
  if (!$("#scale-on").checked) return 1;
  const fit = frame().size / Math.min(view.img.width, view.img.height);
  return fit * 2 ** ((Number($("#scale").value) - 50) / 25);
}

/** Rysuje obrazek z przesunięciem, skalą i rotacją; `k` – powiększenie podglądu, (cx, cy) – środek ramki. */
function drawImage(c, k, cx, cy) {
  const s = scale() * k;
  c.save();
  c.translate(cx + view.off.x * k, cy + view.off.y * k);
  c.rotate((Number($("#rotate").value) * Math.PI) / 180);
  c.scale(s, s);
  c.imageSmoothingQuality = "high";
  c.drawImage(view.img, -view.img.width / 2, -view.img.height / 2);
  c.restore();
}

// ------------------------------------------------------------------ efekty (na pikselach – bez ctx.filter)

function effect() {
  return document.querySelector("input[name=effect]:checked").value;
}

function applyEffects(c, w, h) {
  const fx = effect();
  if (fx === "none") return;
  const data = c.getImageData(0, 0, w, h);
  const p = data.data;
  const bright = (Number($("#bright").value) - 255) * 0.5; // przesunięcie jasności −128…128
  const contrast = Number($("#contrast").value) / 100; // −1…1
  const cf = (1 + contrast) / (1 - Math.min(contrast, 0.99));
  const sat = Number($("#saturation").value) / 255; // 0…2
  for (let i = 0; i < p.length; i += 4) {
    let r = p[i];
    let g = p[i + 1];
    let b = p[i + 2];
    if (fx === "sepia") {
      [r, g, b] = [0.393 * r + 0.769 * g + 0.189 * b, 0.349 * r + 0.686 * g + 0.168 * b, 0.272 * r + 0.534 * g + 0.131 * b];
    } else {
      const l = 0.299 * r + 0.587 * g + 0.114 * b;
      r = l + (r - l) * sat;
      g = l + (g - l) * sat;
      b = l + (b - l) * sat;
      r = (r - 128) * cf + 128 + bright;
      g = (g - 128) * cf + 128 + bright;
      b = (b - 128) * cf + 128 + bright;
    }
    p[i] = r;
    p[i + 1] = g;
    p[i + 2] = b;
  }
  c.putImageData(data, 0, 0);
}

// ------------------------------------------------------------------ podgląd i plik wynikowy

function render() {
  const r = canvas.getBoundingClientRect();
  const w = Math.max(1, Math.round(r.width));
  const h = Math.max(1, Math.round(r.height));
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  ctx.clearRect(0, 0, w, h);
  const f = frame();
  if (view.img) {
    drawImage(ctx, 1, w / 2, h / 2);
    applyEffects(ctx, w, h);
  }
  // Przyciemnienie poza ramką i sama ramka – w kształcie awatarów skórki (`skin.avatar`: koło albo kwadrat;
  // zapisany obrazek jest zawsze kwadratowy, okna przycinają go tym samym kształtem).
  const circle = document.documentElement.dataset.hkAvatar === "circle";
  const shape = (inset) => {
    if (circle) ctx.arc(f.x + f.size / 2, f.y + f.size / 2, f.size / 2 - inset, 0, Math.PI * 2);
    else ctx.rect(f.x + inset, f.y + inset, f.size - 2 * inset, f.size - 2 * inset);
  };
  ctx.save();
  ctx.fillStyle = "rgba(0, 0, 0, 0.45)";
  ctx.beginPath();
  ctx.rect(0, 0, w, h);
  shape(0);
  ctx.fill("evenodd");
  ctx.strokeStyle = "rgba(255, 255, 255, 0.85)";
  ctx.setLineDash([4, 3]);
  ctx.beginPath();
  shape(0.5);
  ctx.stroke();
  ctx.restore();
  $("#rotate-label").textContent = `${$("#rotate").value}°`;
  $("#stage-hint").hidden = !!view.img;
  encode();
}

/** Awatar OUT×OUT z obszaru ramki; JPG – jakość obniżana, aż plik zmieści się w limicie. */
async function encode() {
  if (!view.img) return;
  const n = ++view.encoding;
  const out = document.createElement("canvas");
  out.width = OUT;
  out.height = OUT;
  const c = out.getContext("2d");
  const type = document.querySelector("input[name=format]:checked").value;
  if (type === "image/jpeg") {
    c.fillStyle = "#ffffff";
    c.fillRect(0, 0, OUT, OUT);
  }
  drawImage(c, OUT / frame().size, OUT / 2, OUT / 2);
  applyEffects(c, OUT, OUT);
  let blob = null;
  for (const q of [0.92, 0.8, 0.65, 0.5]) {
    blob = await new Promise((res) => out.toBlob(res, type, q));
    if (!blob || type !== "image/jpeg" || blob.size <= MAX_BYTES) break;
  }
  if (n !== view.encoding) return;
  view.blob = blob;
  const ok = !!blob && blob.size <= MAX_BYTES;
  $("#size").textContent = blob ? `${Math.max(1, Math.round(blob.size / 1024))} KB` : "0 KB";
  $("#size-ok").className = ok ? "ok" : "bad";
  $("#save").disabled = !ok;
}

// ------------------------------------------------------------------ wczytanie

/** Rodzaj obrazka z pierwszych bajtów (PNG, JPEG, GIF, WebP) – plik z systemu bywa bez typu. */
function sniffType(b) {
  const at = (i, ...v) => v.every((x, k) => b[i + k] === x);
  if (at(0, 0x89, 0x50, 0x4e, 0x47)) return "image/png";
  if (at(0, 0xff, 0xd8, 0xff)) return "image/jpeg";
  if (at(0, 0x47, 0x49, 0x46, 0x38)) return "image/gif";
  if (at(0, 0x52, 0x49, 0x46, 0x46) && at(8, 0x57, 0x45, 0x42, 0x50)) return "image/webp";
  return "";
}

/**
 * Obrazek z wybranego pliku. Telefon (etap 12d M1.4): plik z systemowego wyboru zdjęć (`content://`) bywa
 * bez typu albo czytany leniwie – gdy dekodowanie samego pliku zawiedzie, bajty są czytane wprost (jak przy
 * wysyłaniu obrazka w rozmowie), typ rozpoznany z treści, a na końcu próbuje element `<img>`.
 * Błąd: `"read"` – systemu nie dał treści, `"decode"` – to nie obrazek.
 */
async function decodeImage(file) {
  try {
    const bmp = await createImageBitmap(file);
    if (bmp.width && bmp.height) return bmp;
  } catch {}
  let bytes;
  try {
    bytes = new Uint8Array(await file.arrayBuffer());
  } catch {
    throw new Error("read");
  }
  if (!bytes.length) throw new Error("read");
  if (bytes.length > MAX_INPUT) throw new Error("big");
  const blob = new Blob([bytes], { type: sniffType(bytes) || file.type || "" });
  try {
    const bmp = await createImageBitmap(blob);
    if (bmp.width && bmp.height) return bmp;
  } catch {}
  const url = URL.createObjectURL(blob);
  try {
    const img = new Image();
    img.src = url;
    await img.decode();
    if (!img.naturalWidth || !img.naturalHeight) throw new Error("decode");
    return await createImageBitmap(img);
  } catch {
    throw new Error("decode");
  } finally {
    URL.revokeObjectURL(url);
  }
}

$("#load").addEventListener("click", () => $("#file").click());
$("#file").addEventListener("change", async () => {
  const file = $("#file").files[0];
  $("#file").value = "";
  if (!file) return;
  if (file.size > MAX_INPUT) return notice("Wybrany plik jest zbyt duży.");
  try {
    view.img = await decodeImage(file);
    view.off = { x: 0, y: 0 };
    $("#scale").value = 50;
    $("#rotate").value = 0;
    render();
  } catch (e) {
    if (e.message === "big") notice("Wybrany plik jest zbyt duży.");
    else if (e.message === "read") notice("Nie można odczytać wybranego pliku – wybierz go jeszcze raz albo z innego miejsca.");
    else notice("Wybrany plik nie jest obrazkiem lub jest uszkodzony.");
  }
});

// ------------------------------------------------------------------ sterowanie

$("#tools").addEventListener("click", () => {
  const show = $("#effects").hidden;
  $("#effects").hidden = !show;
  $("#tools").setAttribute("aria-pressed", String(show));
  render();
});
$("#center").addEventListener("click", () => { view.off = { x: 0, y: 0 }; render(); });
for (const id of ["scale", "rotate", "bright", "contrast", "saturation"]) $(`#${id}`).addEventListener("input", render);
for (const id of ["bright", "contrast", "saturation"]) {
  $(`#${id}`).addEventListener("input", () => { document.querySelector("input[name=effect][value=manual]").checked = true; render(); });
}
document.querySelectorAll("input[name=effect], input[name=format], #scale-on").forEach((el) => el.addEventListener("change", render));

canvas.addEventListener("pointerdown", (ev) => {
  if (!view.img) return;
  canvas.setPointerCapture(ev.pointerId);
  canvas.classList.add("dragging");
  view.drag = { x: ev.clientX - view.off.x, y: ev.clientY - view.off.y };
});
canvas.addEventListener("pointermove", (ev) => {
  if (!view.drag) return;
  view.off = { x: ev.clientX - view.drag.x, y: ev.clientY - view.drag.y };
  render();
});
const endDrag = () => { view.drag = null; canvas.classList.remove("dragging"); };
canvas.addEventListener("pointerup", endDrag);
canvas.addEventListener("pointercancel", endDrag);
canvas.addEventListener("wheel", (ev) => {
  if (!view.img || !$("#scale-on").checked) return;
  ev.preventDefault();
  const s = $("#scale");
  s.value = Math.min(100, Math.max(0, Number(s.value) + (ev.deltaY < 0 ? 2 : -2)));
  render();
}, { passive: false });
// Telefon: szczypanie dwoma palcami zmienia skalę (ten sam suwak co kółko myszy; przesuwanie jednym palcem – wyżej).
let pinchFrom = 50;
Hejka.touch.pinch(canvas, {
  phone: true,
  start: () => { endDrag(); pinchFrom = Number($("#scale").value); },
  change: (k) => {
    if (!view.img || !$("#scale-on").checked || !(k > 0)) return;
    $("#scale").value = Math.min(100, Math.max(0, Math.round(pinchFrom + 25 * Math.log2(k))));
    render();
  },
  end: () => {},
});
new ResizeObserver(render).observe($("#stage"));

// ------------------------------------------------------------------ zapis

$("#save").addEventListener("click", async () => {
  if (!view.blob || view.blob.size > MAX_BYTES) return;
  $("#save").disabled = true;
  try {
    const bytes = new Uint8Array(await view.blob.arrayBuffer());
    await invoke("avatar_set", bytes, {
      headers: { "x-account": String(account), "x-width": String(OUT), "x-height": String(OUT) },
    });
    appWindow.close();
  } catch (e) {
    notice(e);
    $("#save").disabled = false;
  }
});
$("#cancel").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape") appWindow.close(); });

// ------------------------------------------------------------------ układ telefonu (etap 12d R4)
// Pasek widoku z „Zapisz”; podgląd, narzędzia i format jak dotąd (przesuwanie palcem – zdarzenia wskaźnika).
Hejka.m.whenActive(() => Hejka.m.adopt({ title: "Edytor awatara",
  actions: [{ icon: "save", label: "Ustaw jako awatar", run: () => { if (!$("#save").disabled) $("#save").click(); } }] }));
