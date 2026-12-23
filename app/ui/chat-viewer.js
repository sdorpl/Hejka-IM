// Gesty powiększonego obrazka (telefon i ekran dotykowy): szczypanie, przesuwanie powiększonego, podwójne stuknięcie,
// ruch w bok – sąsiedni obrazek, ruch w pionie – zamknięcie. Mysz i klawiatura – w chat.js.
"use strict";

const VIEW_MAX = 6; // największe powiększenie
const VIEW_TAP = 2.5; // powiększenie podwójnym stuknięciem
const VIEW_CLOSE = 110; // px w pionie do zamknięcia (albo szybki ruch)
const VIEW_FLING = 0.6; // px/ms

/** Podpina gesty do okna `box` z obrazkiem `img`; `next(d)` – sąsiedni obrazek albo null. Zwraca powrót do dopasowania. */
function viewerTouch(box, img, { close, next }) {
  const st = { k: 1, x: 0, y: 0 };
  const pts = new Map();
  let g = null; // gest: { mode, x0, y0, … }
  let tap = null;
  const apply = (smooth) => {
    img.style.transition = smooth && !Hejka.touch.reduced() ? "transform 0.18s ease-out" : "";
    img.style.transform = st.k === 1 && !st.x && !st.y ? "" : `translate(${st.x}px, ${st.y}px) scale(${st.k})`;
    box.classList.toggle("zoomed", st.k > 1);
  };
  const reset = (smooth) => {
    Object.assign(st, { k: 1, x: 0, y: 0 });
    box.style.backgroundColor = "";
    apply(smooth === true);
  };
  /** Obrazek nie ucieka poza ekran: większy od okna sięga krawędzi, mniejszy stoi na środku. */
  const clamp = () => {
    for (const [axis, size, room] of [["x", img.offsetWidth, box.clientWidth], ["y", img.offsetHeight, box.clientHeight]]) {
      const over = Math.max(0, (size * st.k - room) / 2);
      st[axis] = Math.min(over, Math.max(-over, st[axis]));
    }
  };
  /** Skala `k` z punktem ekranu (px, py) w miejscu. */
  const zoomAt = (k, px, py, from = { ...st }) => {
    const cx = px - box.clientWidth / 2;
    const cy = py - box.clientHeight / 2;
    st.k = k;
    st.x = cx - (cx - from.x) * (k / from.k);
    st.y = cy - (cy - from.y) * (k / from.k);
  };
  const two = () => {
    const [a, b] = [...pts.values()];
    return { d: Math.max(1, Math.hypot(a.x - b.x, a.y - b.y)), x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  };
  const one = () => {
    const [p] = pts.values();
    return { mode: st.k > 1 ? "pan" : "wait", x0: p.x, y0: p.y, sx: st.x, sy: st.y, t: p.t, lx: p.x, ly: p.y, v: 0 };
  };
  box.addEventListener("pointerdown", (ev) => {
    if (ev.pointerType === "mouse" || ev.target.closest(".button") || pts.size === 2 || box.classList.contains("actual")) return;
    pts.set(ev.pointerId, { x: ev.clientX, y: ev.clientY, t: ev.timeStamp });
    if (pts.size === 2) {
      box.style.backgroundColor = "";
      if (st.k === 1) Object.assign(st, { x: 0, y: 0 });
      g = { mode: "pinch", base: two(), from: { ...st } };
      tap = null;
    } else {
      g = one();
    }
  });
  box.addEventListener("pointermove", (ev) => {
    const p = pts.get(ev.pointerId);
    if (!p || !g) return;
    Object.assign(p, { x: ev.clientX, y: ev.clientY });
    if (g.mode === "pinch") {
      const n = two();
      // Punkt między palcami zostaje pod nimi także wtedy, gdy oba palce się przesuwają.
      zoomAt(Math.min(VIEW_MAX, Math.max(0.7, g.from.k * (n.d / g.base.d))), g.base.x, g.base.y, g.from);
      st.x += n.x - g.base.x;
      st.y += n.y - g.base.y;
      apply();
      return;
    }
    const dx = p.x - g.x0;
    const dy = p.y - g.y0;
    if (g.mode === "wait") {
      if (Math.hypot(dx, dy) < 10) return;
      g.mode = Math.abs(dy) > Math.abs(dx) ? "close" : "side";
    }
    const dt = ev.timeStamp - g.t;
    if (dt > 0) {
      g.v = (g.mode === "side" ? p.x - g.lx : p.y - g.ly) / dt;
      Object.assign(g, { t: ev.timeStamp, lx: p.x, ly: p.y });
    }
    if (g.mode === "pan") {
      Object.assign(st, { x: g.sx + dx, y: g.sy + dy });
      clamp();
    } else if (g.mode === "side") {
      st.x = next ? dx : dx * 0.2;
    } else {
      st.y = dy;
      box.style.backgroundColor = `rgba(0, 0, 0, ${(0.88 * Math.max(0.2, 1 - Math.abs(dy) / 500)).toFixed(3)})`;
    }
    apply();
  });
  const up = (ev) => {
    const p = pts.get(ev.pointerId);
    if (!p || !g) return;
    pts.delete(ev.pointerId);
    const was = g;
    const cancelled = ev.type === "pointercancel";
    if (was.mode === "pinch") {
      Hejka.touch.swallow();
      if (st.k <= 1) reset(true);
      else { clamp(); apply(true); }
      g = pts.size ? one() : null; // drugi palec dalej przesuwa
      return;
    }
    g = null;
    if (was.mode === "wait" || (was.mode === "pan" && Math.hypot(p.x - was.x0, p.y - was.y0) < 10)) {
      const near = tap && ev.timeStamp - tap.t < 300 && Math.hypot(p.x - tap.x, p.y - tap.y) < 40;
      if (cancelled || ev.target !== img) return;
      if (!near) { tap = { t: ev.timeStamp, x: p.x, y: p.y }; return; }
      tap = null;
      if (st.k > 1) return reset(true);
      zoomAt(VIEW_TAP, p.x, p.y);
      clamp();
      apply(true);
      return;
    }
    Hejka.touch.swallow(); // puszczenie po ruchu nie jest kliknięciem w tło
    if (was.mode === "pan") return;
    const d = was.mode === "side" ? p.x - was.x0 : p.y - was.y0;
    const fling = Math.abs(was.v) > VIEW_FLING && Math.sign(was.v) === Math.sign(d) && Math.abs(d) > 24 && ev.timeStamp - was.t < 100;
    if (!cancelled && was.mode === "close" && (Math.abs(d) > VIEW_CLOSE || fling)) return close();
    if (!cancelled && was.mode === "side" && next && (Math.abs(d) > 60 || fling)) return next(d < 0 ? 1 : -1);
    reset(true);
  };
  box.addEventListener("pointerup", up);
  box.addEventListener("pointercancel", up);
  return reset;
}
