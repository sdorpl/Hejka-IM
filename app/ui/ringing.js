// Przychodząca rozmowa głosowa albo wideo (jak w komunikatorach): awatar dzwoniącego z falami, nazwa,
// rodzaj rozmowy, duże „Odrzuć” (czerwone) i „Odbierz” (zielone). Na komputerze – osobne okienko na wierzchu
// (`ringing.html`, tworzy je rdzeń – `calls.rs`), na telefonie – ekran na całe okno główne (`main.js`, nowy
// i stary interfejs) obok powiadomienia systemu z tymi samymi akcjami. Okienko znika po odebraniu,
// odrzuceniu, rozłączeniu przez dzwoniącego i po czasie (rdzeń kończy dzwonienie).
"use strict";

(() => {
  const { h, avatarNode } = Hejka;

  /**
   * Kółko przycisku z białą ikoną: kształt ikony (wbudowanej albo ze skórki, `--hk-icon-<nazwa>` z common.js)
   * jako maska – także kolorowa ikona skórki jest biała na zielonym i czerwonym.
   */
  function circle(icon) {
    const el = h("span", { class: "ring-circle", "aria-hidden": "true" });
    el.style.setProperty("--ring-icon", `var(--hk-icon-${icon})`);
    return el;
  }

  /** Pierwsza litera nazwy – zamiast pustego awatara. */
  const initial = (s) => (String(s || "?").trim().match(/\p{L}|\p{N}/u) || ["?"])[0].toUpperCase();

  /**
   * Ekran przychodzącej rozmowy `c` (`call_current`: `name`, `jid`, `video`); `answer(true|false)` –
   * Odbierz albo Odrzuć (przyciski blokują się po pierwszym naciśnięciu).
   */
  function screen(c, answer) {
    let done = false;
    const pick = (accept) => {
      if (done) return;
      done = true;
      for (const b of root.querySelectorAll("button")) b.disabled = true;
      answer(accept);
    };
    const name = c.name || c.jid;
    const kind = c.video ? "Przychodząca rozmowa wideo" : "Przychodząca rozmowa głosowa";
    const root = h("section", { class: "ring-screen", role: "alertdialog", "aria-label": `${kind}: ${name}` },
      h("p", { class: "ring-kind", "data-icon": c.video ? "call-video" : "call" }, kind),
      h("div", { class: "ring-avatar", "aria-hidden": "true" },
        h("span", { class: "ring-wave" }), h("span", { class: "ring-wave ring-wave-late" }),
        h("span", { class: "ring-initial" }, initial(name)),
        avatarNode(c.jid, "ring-photo")),
      h("h1", { class: "ring-name", title: name }, name),
      name !== c.jid ? h("p", { class: "ring-jid", title: c.jid }, c.jid) : null,
      h("p", { class: "ring-status" }, "dzwoni…"),
      h("div", { class: "ring-buttons" },
        h("button", { type: "button", class: "ring-button ring-decline", "aria-label": "Odrzuć rozmowę", onclick: () => pick(false) },
          circle("call-end"), h("span", { class: "ring-label" }, "Odrzuć")),
        h("button", { type: "button", class: "ring-button ring-answer", "aria-label": "Odbierz rozmowę", onclick: () => pick(true) },
          circle(c.video ? "call-video" : "call"), h("span", { class: "ring-label" }, "Odbierz"))));
    return root;
  }

  /** Rozmowa dzwoni u nas (przychodząca, bez odpowiedzi). */
  const isRinging = (c) => !!c && c.incoming === true && c.state === "ringing";

  window.HejkaRinging = { screen, isRinging };

  // ------------------------------------------------------------ okienko na komputerze (ringing.html)
  if (document.documentElement.dataset.hkWindow !== "ringing") return;
  const { invoke, listen } = Hejka;
  const appWindow = window.__TAURI__.window.getCurrentWindow();
  let shown = null;
  let timer = null;

  const close = () => { clearInterval(timer); appWindow.close(); };

  async function refresh() {
    const c = await invoke("call_current").catch(() => null);
    if (!isRinging(c)) return close();
    if (shown === c.id) return;
    shown = c.id;
    document.body.replaceChildren(screen(c, (accept) => {
      invoke(accept ? "call_accept" : "call_hangup", { id: c.id }).catch(() => {}).finally(close);
    }));
    // Dzwonek co 3 s (pierwszy zagrał rdzeń), dopóki rozmowa dzwoni.
    clearInterval(timer);
    timer = setInterval(() => invoke("call_current").then((n) => {
      if (!isRinging(n) || n.id !== shown) close();
      else invoke("call_ring").catch(() => {});
    }).catch(close), 3000);
  }

  // Esc – odrzucenie (jak „Odrzuć”); Enter nie odbiera (okienko nie zabiera skupienia, ale na wszelki wypadek).
  document.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape") document.querySelector(".ring-decline")?.click();
  });
  listen("call-changed", refresh);
  refresh();
})();
