// Formatowanie wiadomości sieci wtyczek w oknie rozmowy (`formatting`): zakresy `styles` → elementy i z powrotem na
// znaczniki pola pisania. Zakresy sprawdza rdzeń (`hejka_core::format`); pozycje liczą się w znakach Unicode.
"use strict";

/** Treść i style bez pierwszego wiersza cytatu wtyczki (`↪ kto: …`), gdy cytat pokazuje program. */
function quoteless(line) {
  if (!(line.reply && line.reply.text)) return [line.body, line.styles];
  const body = withoutQuote(line.body);
  const cut = Array.from(line.body).length - Array.from(body).length;
  if (!cut) return [line.body, line.styles];
  return [body, line.styles.filter((s) => s.end > cut)
    .map((s) => ({ ...s, start: Math.max(0, s.start - cut), end: s.end - cut }))];
}

/** Napis odnośnika udający inny adres: domena w napisie inna niż w adresie. */
function linkDisguised(label, url) {
  let host;
  try { host = new URL(url).hostname.toLowerCase(); } catch { return ""; }
  const shown = label.toLowerCase().match(/(?:[\p{L}\p{N}-]+\.)+\p{L}{2,}/u);
  if (!shown || host === shown[0] || host === `www.${shown[0]}` || `www.${host}` === shown[0]) return "";
  return host;
}

const isWrap = (s) => Boolean(s.block || s.spoiler || s.link || s.room);

/** Element zakresu, który obejmuje inne: akapit, spoiler, odnośnik. */
function wrapNode(c, s, nodes, text) {
  let inner = nodes;
  if (s.room) inner = [roomLink(c, s, inner)];
  else if (s.link) {
    const other = linkDisguised(text, s.link);
    inner = [h("a", { href: "#", class: "link", title: s.link,
      onclick: (ev) => { ev.preventDefault(); invoke("open_url", { url: s.link }).catch(notice); } }, ...inner),
    other ? h("span", { class: "dim" }, ` (${other})`) : null];
  }
  if (s.spoiler) {
    const el = h("span", { class: "fmt-spoiler", role: "button", tabindex: "0", title: tr("Pokaż ukrytą treść") }, h("span", {}, ...inner));
    const show = (ev) => {
      if (el.classList.contains("shown")) return;
      ev.preventDefault();
      ev.stopPropagation();
      el.classList.add("shown");
      el.removeAttribute("role");
      el.removeAttribute("title");
    };
    el.addEventListener("click", show, true);
    el.addEventListener("keydown", (ev) => { if (ev.key === "Enter" || ev.key === " ") show(ev); });
    inner = [el];
  }
  if (s.block) inner = [h("div", { class: s.block === "code" ? "fmt-block-code" : `fmt-${s.block}` }, ...inner)];
  return inner;
}

/** Treść ze stylami: zakresy obejmujące (akapity, spoilery, odnośniki) zagnieżdżają się, reszta to `span` z klasami
 *  między granicami zakresów. Odnośniki i emotikony jak w zwykłej treści, a w kodzie – sam tekst. */
function styledNodes(c, body, styles, line) {
  const chars = Array.from(body || "");
  const flat = styles.filter((s) => !isWrap(s) || s.bold || s.italic || s.underline || s.strike || s.color || s.code || s.mark);
  const slice = (a, b) => chars.slice(a, b).join("");
  const leaf = (text, on, plain) => {
    if (on.some((s) => s.mark)) return [h("span", { class: "fmt-mark" }, text)];
    if (on.some((s) => s.code)) return [h("code", { class: "fmt-code" }, text)];
    if (!plain) return bodyNodes(c, text, null, line);
    // Napis odnośnika: emoji sieci tak, własne odnośniki i emotikony – nie.
    return HejkaEmoji.split(text, null).map((p) => (typeof p === "string" ? p : HejkaEmoji.node(c.account, p)));
  };
  const inline = (a, b, plain) => {
    if (a >= b) return [];
    const cuts = new Set([a, b]);
    for (const s of flat) for (const p of [s.start, s.end]) if (p > a && p < b) cuts.add(p);
    const points = [...cuts].sort((x, y) => x - y);
    const out = [];
    for (let k = 0; k + 1 < points.length; k += 1) {
      const on = flat.filter((s) => s.start <= points[k] && s.end >= points[k + 1]);
      const nodes = leaf(slice(points[k], points[k + 1]), on, plain);
      const cls = ["bold", "italic", "underline", "strike"].filter((f) => on.some((s) => s[f])).map((f) => `fmt-${f}`);
      const color = [...on].reverse().find((s) => s.color);
      if (!cls.length && !color) {
        out.push(...nodes);
        continue;
      }
      const span = h("span", { class: cls.join(" ") }, ...nodes);
      if (color) span.style.color = color.color;
      out.push(span);
    }
    return out;
  };
  // `list` – zakresy obejmujące posortowane: wcześniejszy i dłuższy najpierw.
  const walk = (a, b, list, plain) => {
    const out = [];
    let pos = a;
    for (let i = 0; i < list.length;) {
      const s = list[i];
      const start = Math.max(s.start, a);
      const end = Math.min(s.end, b);
      i += 1;
      if (start < pos || start >= end) continue;
      // Akapit sam zaczyna i kończy wiersz – sąsiednie znaki nowego wiersza dałyby puste.
      out.push(...inline(pos, s.block && start > pos && chars[start - 1] === "\n" ? start - 1 : start, plain));
      const inside = [];
      while (i < list.length && list[i].start < end) inside.push(list[i++]);
      const nodes = s.block === "code" ? [slice(start, end)] : walk(start, end, inside, plain || Boolean(s.link || s.room));
      out.push(...wrapNode(c, s, nodes, slice(start, end)));
      pos = s.block && end < b && chars[end] === "\n" ? end + 1 : end;
    }
    out.push(...inline(pos, b, plain));
    return out;
  };
  return walk(0, chars.length, styles.filter(isWrap).sort(outerFirst), false);
}

const outerFirst = (x, y) => x.start - y.start || y.end - x.end || Number(Boolean(y.block)) - Number(Boolean(x.block));

/** Treść z adresami odnośników obok napisów – do schowka (jak `format::with_links` dla archiwum). */
function bodyWithLinks(line) {
  const links = (line.styles || []).filter((s) => s.link).sort((a, b) => b.end - a.end);
  if (!links.length) return line.body;
  const chars = Array.from(line.body);
  for (const s of links) {
    if (chars.slice(s.start, s.end).join("").trim() !== s.link) chars.splice(Math.min(s.end, chars.length), 0, ` (${s.link})`);
  }
  return chars.join("");
}

/** Treść z zakrytymi spoilerami – cytat, nagłówek menu (jak `format::hidden`). */
function hiddenBody(line) {
  const cover = (line.styles || []).filter((s) => s.spoiler);
  if (!cover.length) return line.body;
  return Array.from(line.body, (ch, i) => (cover.some((s) => s.start <= i && i < s.end) && ch.trim() ? "▒" : ch)).join("");
}

/** Zakresy jako znaczniki pola pisania (poprawka własnej wiadomości) – jak `format::to_markup` programu; kod, spoiler,
 *  odnośnik i akapity – zapisem Markdown, który sieć dostaje bez zmian. */
function stylesToMarkup(body, styles) {
  // Jabber (XEP-0393): znaki formatujące są już w treści.
  if (styles.some((s) => s.mark)) return body;
  const BLOCK = { h1: ["# ", ""], h2: ["## ", ""], h3: ["### ", ""], small: ["-# ", ""], quote: ["> ", ""], code: ["```\n", "\n```"] };
  const marks = (s) => {
    const pairs = [];
    if (s.block) pairs.push(BLOCK[s.block]);
    if (s.spoiler) pairs.push(["||", "||"]);
    if (s.link) pairs.push(["[", `](${s.link})`]);
    if (s.color) pairs.push([`{${s.color}}`, "{/}"]);
    for (const [on, m] of [[s.bold, "**"], [s.italic, "_"], [s.underline, "__"], [s.strike, "~~"], [s.code, "`"]]) if (on) pairs.push([m, m]);
    return [pairs.map((p) => p[0]).join(""), pairs.map((p) => p[1]).reverse().join("")];
  };
  const chars = Array.from(body || "");
  const list = [...styles].sort(outerFirst);
  let out = "";
  for (let i = 0; i <= chars.length; i += 1) {
    for (const s of [...list].reverse()) if (s.end === i) out += marks(s)[1];
    // Cytat zaczyna każdy swój wiersz.
    if (chars[i - 1] === "\n") for (const s of list) if (s.block === "quote" && s.start < i && s.end > i) out += "> ";
    for (const s of list) if (s.start === i) out += marks(s)[0];
    if (i < chars.length) out += chars[i];
  }
  return out;
}
