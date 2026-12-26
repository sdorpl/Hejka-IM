// Przychodząca rozmowa głosowa albo wideo (jak w komunikatorach): awatar dzwoniącego z falami, nazwa,
// rodzaj rozmowy, duże „Odrzuć” (czerwone) i „Odbierz” (zielone). Na komputerze – osobne okienko na wierzchu
// (`ringing.html`, tworzy je rdzeń – `calls.rs`), na telefonie – ekran na całe okno główne (`main.js`, nowy
// i stary interfejs) obok powiadomienia systemu z tymi samymi akcjami. Okienko znika po odebraniu,
// odrzuceniu, rozłączeniu przez dzwoniącego i po czasie (rdzeń kończy dzwonienie).
"use strict";

(() => {
  const { avatarNode } = Hejka;

  /**
   * Kółko przycisku z białą ikoną: kształt ikony (wbudowanej albo ze skórki, `--hk-glyph-<nazwa>` z common.js)
   * jako maska – także kolorowa ikona skórki jest biała na zielonym i czerwonym. Zmienna CSS przez CSSOM
   * (`ref`), bo CSP nie dopuszcza atrybutu `style`.
   */
  const circle = (icon) => Lit.html`<span class="ring-circle" aria-hidden="true"
    ${Lit.ref((el) => { if (el) el.style.setProperty("--ring-icon", `var(--hk-glyph-${icon})`); })}></span>`;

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
    const kind = c.group ? (c.video ? tr("Przychodząca grupowa rozmowa wideo") : tr("Przychodząca grupowa rozmowa głosowa"))
      : c.video ? tr("Przychodząca rozmowa wideo") : tr("Przychodząca rozmowa głosowa");
    // Rozmowa grupowa: pod nazwą zapraszającego – nazwa konferencji zamiast adresu.
    const under = c.group || c.jid;
    // Ekran – szablon Lit (lit.js), rysowany raz do fragmentu; wywołujący wstawia gotowy węzeł.
    const { html, render, nothing } = Lit;
    const box = document.createDocumentFragment();
    render(html`<section class="ring-screen" role="alertdialog" aria-label=${`${kind}: ${name}`}>
      <p class="ring-kind" data-icon=${c.video ? "call-video" : "call"}>${kind}</p>
      <div class="ring-avatar" aria-hidden="true"><span class="ring-wave"></span><span class="ring-wave ring-wave-late"></span><span
        class="ring-initial">${initial(name)}</span>${avatarNode(c.jid, "ring-photo")}</div>
      <h1 class="ring-name" title=${name}>${name}</h1>
      ${name !== under ? html`<p class="ring-jid" title=${under}>${under}</p>` : nothing}
      <p class="ring-status">${tr("dzwoni…")}</p>
      <div class="ring-buttons">
        <button type="button" class="ring-button ring-decline" aria-label=${tr("Odrzuć rozmowę")} @click=${() => pick(false)}
          >${circle("call-end")}<span class="ring-label">${tr("Odrzuć")}</span></button>
        <button type="button" class="ring-button ring-answer" aria-label=${tr("Odbierz rozmowę")} @click=${() => pick(true)}
          >${circle(c.video ? "call-video" : "call")}<span class="ring-label">${tr("Odbierz")}</span></button>
      </div>
    </section>`, box);
    const root = box.querySelector(".ring-screen");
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
