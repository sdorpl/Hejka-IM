// Transfery plików (wzór: frmTransfers): lista wysyłanych i pobieranych plików z postępem, menu
// pozycji (Uruchom, Otwórz lokalizację pliku, Usuń), „Folder odebranych”, „Usuń zakończone”. Pliki od kontaktów
// czekające na odpowiedź: pasek „Przyjmij wszystkie”/„Odrzuć wszystkie”, w menu pozycji Przyjmij/Odrzuć, a przy
// kilku zaznaczonych (Ctrl/Shift + kliknięcie) – „Przyjmij zaznaczone”/„Odrzuć zaznaczone”.
"use strict";

const { invoke, listen, $, h, notice, popup } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const view = { list: [], picked: null, marked: new Set(), settings: null };

const STATES = {
  negotiation: tr("Negocjacja"), active: tr("W trakcie"), finished: tr("Zakończono"), aborted: tr("Przerwano"),
  failure: tr("Błąd połączenia"),
};
const stateName = (t) => (t.offer ? tr("Czeka na przyjęcie") : STATES[t.state] || t.state);
const offered = () => view.list.filter((t) => t.incoming && t.offer);
const answer = (ids, accept) => {
  if (ids.length) invoke("plugin_file_answer_many", { ids, accept }).catch(notice);
};

/** Kliknięcie wiersza: zwykłe – jedna pozycja; Ctrl – dodaje/usuwa z zaznaczenia; Shift – zakres. */
function pick(t, ev) {
  if (ev && (ev.ctrlKey || ev.metaKey)) {
    if (!view.marked.size && view.picked != null) view.marked.add(view.picked);
    if (view.marked.has(t.id)) view.marked.delete(t.id); else view.marked.add(t.id);
  } else if (ev && ev.shiftKey && view.picked != null) {
    const order = view.list.slice().reverse().map((x) => x.id);
    const [a, b] = [order.indexOf(view.picked), order.indexOf(t.id)].sort((x, y) => x - y);
    view.marked = new Set(order.slice(a, b + 1));
  } else {
    view.marked.clear();
  }
  view.picked = t.id;
  render();
}

function size(n) {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let u = 0;
  while (v >= 1024 && u < units.length - 1) { v /= 1024; u += 1; }
  return `${I18n.decimal(v.toFixed(1))} ${units[u]}`;
}

function left(t) {
  if (t.state !== "active" || !t.speed || !t.size || t.done >= t.size) return "";
  const s = Math.round((t.size - t.done) / t.speed);
  return s >= 60 ? `${Math.floor(s / 60)} min ${s % 60} s` : `${s} s`;
}

function info(t) {
  const parts = [`${t.incoming ? tr("Pobieranie") : tr("Wysyłanie")} · ${Hejka.transferPeer(t)}`];
  if (t.size) parts.push(tr("{done} z {total}", { done: size(t.done), total: size(t.size) }));
  else if (t.done) parts.push(size(t.done));
  if (t.state === "active" && t.speed) parts.push(`${size(t.speed)}/s`);
  const l = left(t);
  if (l) parts.push(tr("pozostało {time}", { time: l }));
  if (t.error && t.state !== "finished") parts.push(t.error);
  return parts.join(" · ");
}

// Lista transferów – szablon Lit (lit.js): przy częstym odświeżaniu postępu Lit zmienia tylko liczby i paski.
function render() {
  const { html, render: draw, repeat } = Lit;
  const mobile = document.documentElement.classList.contains("mobile"); // nie `phone` – to układ telefonu niżej
  const open = Hejka.openEvent();
  const row = (t) => {
    const pct = t.size ? Math.min(100, Math.round((t.done * 100) / t.size)) : 0;
    return html`<li class=${`transfer${view.picked === t.id || view.marked.has(t.id) ? " picked" : ""}`}
      data-state=${t.state} data-id=${t.id} title=${t.url || t.path || ""}
      @click=${(ev) => { pick(t, ev); if (open === "click") run(t); }}
      @dblclick=${() => { if (open === "dblclick") run(t); }}
      @contextmenu=${(ev) => {
        ev.preventDefault();
        if (!view.marked.has(t.id)) { view.marked.clear(); view.picked = t.id; }
        render();
        menu(t, ev.clientX, ev.clientY);
      }}>
      <span class="transfer-icon">${t.incoming ? "⬇" : "⬆"}</span>
      <span class="transfer-name">${t.name}</span>
      <span class="transfer-state">${stateName(t)}</span>
      <progress max="100" .value=${t.state === "finished" ? 100 : pct}></progress>
      <span class="transfer-info">${info(t)}</span>
      ${mobile ? html`<button type="button" class="row-more" title=${tr("Polecenia transferu")} aria-label=${tr("Polecenia transferu")}
        @click=${(ev) => Hejka.moreFire(ev, ev.currentTarget.closest("li"))}
        @dblclick=${(ev) => ev.stopPropagation()}>⋮</button>` : ""}
    </li>`;
  };
  draw(view.list.length
    ? repeat(view.list.slice().reverse(), (t) => t.id, row)
    : html`<li class="empty">${tr("Brak plików.")}</li>`, $("#transfers"));
  const waiting = offered();
  $("#offer-bar").hidden = !waiting.length;
  $("#offer-count").textContent = tr("Pliki do przyjęcia: {count}", { count: waiting.length });
  const inc = view.list.filter((t) => t.incoming && !done(t)).length;
  const out = view.list.filter((t) => !t.incoming && !done(t)).length;
  $("#transfer-status").textContent = inc || out
    ? tr("Transfery: przychodzące {inc}, wychodzące {out}", { inc, out })
    : tr("Brak aktywnych transferów.");
  if (phone) phone.render();
}

const done = (t) => ["finished", "aborted", "failure"].includes(t.state);
const openable = (t) => t.incoming && t.state === "finished";

function run(t) {
  if (openable(t)) invoke("transfer_open", { id: t.id }).catch(notice);
}

function menu(t, x, y) {
  popup(menuItems(t), x, y);
}

/** Polecenia pozycji – menu kontekstowe na komputerze, „⋮”/przytrzymanie wiersza na telefonie. */
function menuItems(t) {
  if (t.offer) {
    const marked = view.list.filter((x) => x.offer && view.marked.has(x.id)).map((x) => x.id);
    const many = marked.length > 1 && marked.includes(t.id);
    const ids = many ? marked : [t.id];
    return [
      { label: many ? tr("Przyjmij zaznaczone ({count})", { count: ids.length }) : tr("Przyjmij"), icon: "down", bold: true, action: () => answer(ids, true) },
      { label: many ? tr("Odrzuć zaznaczone ({count})", { count: ids.length }) : tr("Odrzuć"), icon: "delete", danger: true, action: () => answer(ids, false) },
    ];
  }
  return [
    { label: tr("Uruchom"), icon: "open", bold: true, disabled: !openable(t), action: () => run(t) },
    { label: tr("Otwórz lokalizację pliku"), icon: "search", disabled: !openable(t),
      action: () => invoke("transfer_reveal", { id: t.id }).catch(notice) },
    null,
    { label: done(t) ? tr("Usuń") : tr("Przerwij"), icon: "delete", danger: !done(t),
      action: () => invoke("transfer_remove", { id: t.id }).catch(notice) },
  ];
}

/** Pozycja „Zawsze usuwaj przy zamykaniu okna” (przełączana). */
function autoClearItem() {
  const on = Boolean(view.settings && view.settings.transfers && view.settings.transfers.auto_clear);
  return { label: tr("Zawsze usuwaj zakończone przy zamykaniu okna"), checked: on, action: async () => {
    try {
      const t = { ...(view.settings.transfers || {}), auto_clear: !on };
      view.settings = await invoke("settings_update", { patch: { transfers: t } });
    } catch (e) { notice(e); }
  } };
}

// Układ telefonu (nowy interfejs, etap 12d R2 – mobile.js): lista (K2) z paskiem postępu w wierszu, dotknięcie
// otwiera odebrany plik (inaczej – polecenia), „⋮” Uruchom/Otwórz lokalizację/Usuń albo Przerwij; w pasku
// widoku „Folder odebranych” i „Usuń zakończone”, w „⋮” paska – usuwanie przy zamykaniu. Wstecz zamyka okno
// (z usunięciem zakończonych, gdy włączone).
let phone = null;
function mobileLayout() {
  const M = Hejka.m;
  const mv = M.view({ onClose: () => close() });
  const status = h("h2", { class: "m-section" });
  // Pliki czekające na odpowiedź – ten sam pasek co na komputerze (przeniesiony nad listę widoku).
  const offerBar = $("#offer-bar");
  const list = M.list({
    label: tr("Transfery plików"),
    row: (t) => {
      const pct = t.state === "finished" ? 100 : t.size ? Math.min(100, Math.round((t.done * 100) / t.size)) : 0;
      return {
        title: t.name, icon: t.incoming ? "down" : "up",
        sub: `${stateName(t)} · ${info(t)}`,
        extra: done(t) ? null : h("progress", { class: "m-row-progress", max: 100, value: pct, "aria-label": tr("Postęp: {pct}%", { pct }) }),
        cls: t.state === "failure" || t.state === "aborted" ? "m-row-error" : "",
        open: openable(t) ? () => run(t) : null,
        menu: () => menuItems(t),
        head: { name: t.name, sub: info(t) },
      };
    },
    empty: { text: tr("Brak plików. Tu pojawią się pliki wysyłane i odbierane w rozmowach.") },
  });
  mv.push({ title: tr("Transfery plików"), body: [offerBar, status, list.el],
    actions: [
      { icon: "open", label: tr("Folder odebranych"), run: () => invoke("incoming_folder_open").catch(notice) },
      { icon: "delete", label: tr("Usuń zakończone"), run: () => invoke("transfers_clear_done").catch(notice) },
    ],
    menu: () => [autoClearItem()] });
  phone = {
    render() {
      status.textContent = $("#transfer-status").textContent;
      status.hidden = !view.list.length; // pusta lista ma własny napis
      list.update(view.list.slice().reverse());
    },
  };
  phone.render();
}

// Zdarzenia „transfers-changed” w trakcie pobierania listy – jedno kolejne pobranie zamiast kilku.
let loading = null;
let loadAgain = false;
async function load() {
  if (loading) { loadAgain = true; return loading; }
  loading = (async () => {
    do {
      loadAgain = false;
      view.list = await invoke("transfers_list").catch(() => []);
    } while (loadAgain);
    for (const id of view.marked) if (!view.list.some((t) => t.id === id)) view.marked.delete(id);
    render();
  })();
  try { await loading; } finally { loading = null; }
}

$("#offer-accept").addEventListener("click", () => answer(offered().map((t) => t.id), true));
$("#offer-reject").addEventListener("click", () => answer(offered().map((t) => t.id), false));
$("#incoming-folder").addEventListener("click", () => invoke("incoming_folder_open").catch(notice));
$("#clear-done").addEventListener("click", () => invoke("transfers_clear_done").catch(notice));
$("#clear-menu").addEventListener("click", (ev) => {
  const r = ev.currentTarget.getBoundingClientRect();
  popup([{ ...autoClearItem(), label: tr("Zawsze usuwaj przy zamykaniu okna") }], r.left, r.bottom);
});

async function close() {
  if (view.settings && view.settings.transfers && view.settings.transfers.auto_clear) {
    await invoke("transfers_clear_done").catch(() => {});
  }
  appWindow.close();
}
$("#close").addEventListener("click", close);
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape" && !document.querySelector(".popup")) close();
  if (ev.key === "Delete" && view.picked != null) invoke("transfer_remove", { id: view.picked }).catch(notice);
  if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "a") {
    ev.preventDefault();
    view.marked = new Set(view.list.map((t) => t.id));
    render();
  }
  if (ev.key === "Enter" && view.picked != null) {
    const t = view.list.find((x) => x.id === view.picked);
    if (t) run(t);
  }
});

Hejka.m.whenActive(mobileLayout);
listen("transfers-changed", load);
(async () => {
  view.settings = await invoke("settings_get").catch(() => null);
  load();
})();
