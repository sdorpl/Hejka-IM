// Okienka próśb na komputerze (prompts.rs): przyjęcie plików, zaproszenia do pokoi i konferencji, prośby
// o autoryzację. Małe okno w rogu ekranu, na wierzchu, jak okienko przychodzącej rozmowy. Okienko samo
// czyta dane z rdzenia i odświeża się po zdarzeniach; gdy nie ma już o co pytać – zamyka się. Na telefonie
// te same pytania zadaje okno główne (main.js). Dane z sieci – tylko jako tekst (szablony Lit).
"use strict";

(() => {
  const { invoke, listen, notice } = Hejka;
  const { html, render: draw, repeat, nothing } = Lit;
  const appWindow = window.__TAURI__.window.getCurrentWindow();
  const kind = document.documentElement.dataset.hkWindow;
  const box = document.getElementById("prompt");
  // Zamyka rdzeń: wie o prośbie, która przyszła w trakcie zamykania, i otwiera wtedy okienko od nowa.
  const close = () => invoke("prompt_close", { empty: true }).catch(() => appWindow.close());
  const later = () => invoke("prompt_close", { empty: false }).catch(() => appWindow.close());
  let busy = false;

  /** Rozmiar pliku jak w oknie głównym („80,0 KB”). */
  function size(n) {
    const s = n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(1)} KB` : `${(n / 1048576).toFixed(1)} MB`;
    return s.replace(".", ",");
  }

  /** Odpowiedź: przyciski szare do końca, błąd jako komunikat, potem odświeżenie. */
  async function act(fn) {
    if (busy) return;
    busy = true;
    box.querySelectorAll("button, input").forEach((b) => { b.disabled = true; });
    try {
      await fn();
    } catch (e) {
      notice(e);
    }
    busy = false;
    load();
  }

  const head = (title, more) => html`<header class="prompt-head"><b>${title}</b>${more || nothing}</header>`;

  // ---------------------------------------------------------------- przyjęcie plików
  // Jeden plik – Przyjmij/Odrzuć; kilka – lista z zaznaczeniem: „Przyjmij wszystkie” (po odznaczeniu –
  // „Przyjmij zaznaczone”, reszta odrzucona) i „Odrzuć wszystkie”. „Później” zamyka okienko – pliki czekają
  // w „Transferach plików”.
  const unchecked = new Set();
  async function loadOffers() {
    const list = (await invoke("transfers_list").catch(() => []))
      .filter((t) => t.incoming && t.offer);
    if (!list.length) return close();
    const ids = list.map((t) => t.id);
    for (const id of [...unchecked]) if (!ids.includes(id)) unchecked.delete(id);
    const answer = (accept, reject) => act(async () => {
      if (accept.length) await invoke("plugin_file_answer_many", { ids: accept, accept: true });
      if (reject.length) await invoke("plugin_file_answer_many", { ids: reject, accept: false });
      unchecked.clear();
    });
    const laterButton = html`<button type="button" class="button" @click=${later}>Później</button>`;
    if (list.length === 1) {
      const [t] = list;
      draw(html`${head("Przyjęcie pliku")}
        <p class="prompt-text">${t.jid} chce wysłać ci plik:</p>
        <p class="prompt-text"><b>${t.name}</b> (${size(t.size)})</p>
        <footer class="prompt-buttons">${laterButton}<span class="spacer"></span>
          <button type="button" class="button" @click=${() => answer([], ids)}>Odrzuć</button>
          <button type="button" class="button default" @click=${() => answer(ids, [])}>Przyjmij</button>
        </footer>`, box);
      return;
    }
    const senders = new Set(list.map((t) => t.jid));
    const total = list.reduce((n, t) => n + (t.size || 0), 0);
    const picked = ids.filter((id) => !unchecked.has(id));
    const toggle = (id, on) => { if (on) unchecked.delete(id); else unchecked.add(id); loadOffers(); };
    draw(html`${head("Przyjęcie plików")}
      <p class="prompt-text">${senders.size === 1
        ? `${list[0].jid} chce wysłać ci pliki (${list.length}, razem ${size(total)}):`
        : `Kontakty chcą wysłać ci pliki (${list.length}, razem ${size(total)}):`}</p>
      <div class="prompt-list offer-list">${repeat(list, (t) => t.id, (t) => html`<label class="check"><input type="checkbox"
        .checked=${!unchecked.has(t.id)} @change=${(ev) => toggle(t.id, ev.target.checked)}> ${t.name} (${size(t.size)})${
        senders.size > 1 ? ` – ${t.jid}` : ""}</label>`)}</div>
      <footer class="prompt-buttons">${laterButton}<span class="spacer"></span>
        <button type="button" class="button" @click=${() => answer([], ids)}>Odrzuć wszystkie</button>
        <button type="button" class="button default" ?disabled=${!picked.length}
          @click=${() => answer(picked, ids.filter((id) => unchecked.has(id)))}>${picked.length === ids.length
          ? "Przyjmij wszystkie" : `Przyjmij zaznaczone (${picked.length})`}</button>
      </footer>`, box);
  }

  // ---------------------------------------------------------------- zaproszenia
  // Kolejka w rdzeniu; okienko pokazuje najstarsze („1 z 3”). Konferencja sieci z wtyczki (API 3) –
  // odpowiedź do wtyczki; pokój XMPP – „Dołącz” otwiera okno dołączania (pseudonim, hasło z zaproszenia).
  async function loadInvitation() {
    const list = await invoke("invitations_list").catch(() => []);
    if (!list.length) return close();
    await Hejka.protocolsReady;
    const inv = list[0];
    const net = Hejka.roomProtocolOf(inv.room);
    const who = inv.from || "Ktoś";
    const answer = (accept) => act(async () => {
      try {
        if (net) await invoke("protocol_room_answer", { account: inv.account, room: inv.room, accept });
        else if (accept) {
          await invoke("open_room_join", { target: { account: inv.account, room: inv.room, password: inv.password || "" } });
        }
      } finally {
        await invoke("invitation_done", { id: inv.id });
      }
    });
    draw(html`${head(net ? `Konferencja ${net.name}` : "Zaproszenie do pokoju rozmów",
      list.length > 1 ? html`<span class="prompt-count">1 z ${list.length}</span>` : null)}
      <p class="prompt-text">${net ? `${who} zaprasza cię do konferencji ${net.name}.` : `${who} zaprasza cię do pokoju ${inv.room}.`}</p>
      ${inv.reason ? html`<p class="prompt-text prompt-reason">„${inv.reason}”</p>` : nothing}
      <p class="prompt-text">Czy chcesz dołączyć?</p>
      <footer class="prompt-buttons"><span class="spacer"></span>
        <button type="button" class="button" @click=${() => answer(false)}>Odrzuć</button>
        <button type="button" class="button default" @click=${() => answer(true)}>Dołącz</button>
      </footer>`, box);
  }

  // ---------------------------------------------------------------- prośby o autoryzację
  // Wszystkie czekające prośby jedna pod drugą; „Autoryzuj” dodaje też kontakt w zamian (jak w oknie głównym).
  async function loadAuth() {
    const o = await invoke("overview").catch(() => null);
    const list = (o && o.auth_requests) || [];
    if (!list.length) return close();
    const many = o.accounts.length > 1;
    const accountJid = (id) => (o.accounts.find((a) => a.id === id) || {}).jid || "";
    const answer = (r, grant) => act(() => invoke("auth_answer", { account: r.account, jid: r.jid, grant, addBack: grant }));
    draw(html`${head("Prośba o autoryzację", list.length > 1 ? html`<span class="prompt-count">${list.length}</span>` : null)}
      <div class="prompt-list">${repeat(list, (r) => `${r.account}\0${r.jid}`, (r) => html`<div class="auth-request">
        <p>${r.nick ? html`<b>${r.nick}</b> (${r.jid})` : html`<b>${r.jid}</b>`} prosi o autoryzację${
          many ? ` (konto ${accountJid(r.account)})` : ""}</p>
        <div class="row">
          <button type="button" class="button" @click=${() => answer(r, true)}>Autoryzuj</button>
          <button type="button" class="button" @click=${() => answer(r, false)}>Odrzuć</button>
        </div>
      </div>`)}</div>`, box);
  }

  const load = { offers: loadOffers, invitation: loadInvitation, "auth-request": loadAuth }[kind] || close;
  listen("prompt-changed", load);
  if (kind === "offers") listen("transfers-changed", load);
  if (kind === "auth-request") { listen("auth-request", load); listen("accounts-changed", load); }
  load();
})();
