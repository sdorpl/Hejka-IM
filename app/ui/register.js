// Okno „Transporty” (wzór frmTransport, XEP-0077/0100): lista bramek serwera (usługi
// z jabber:iq:register) → formularz rejestracji z serwera → wynik; „Odłącz transport”
// wyrejestrowuje. Otwarte z przeglądarki usług zaczyna od formularza wskazanej bramki.
"use strict";

const { invoke, listen, $, notice, confirm } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const NS_REGISTER = "jabber:iq:register";

const view = { account: null, domain: "", page: "list", gateway: null, gateways: [], legacy: false, reader: null,
  registered: false, direct: false, probing: new Set() };
const status = (t) => { $("#status").textContent = t; };

function show(page) {
  view.page = page;
  for (const p of ["list", "form", "done"]) $(`#page-${p}`).hidden = p !== page;
  $("#back").disabled = page === "list" || (page === "form" && view.direct);
  $("#next").textContent = page === "form" ? tr("Zarejestruj") : tr("Dalej >>");
  $("#next").hidden = page === "done";
  $("#close").textContent = page === "done" ? tr("Zakończ") : tr("Anuluj");
  $("#unregister").disabled = !(page === "form" && view.registered);
}

// Lista transportów – szablon Lit (lit.js).
function renderGateways() {
  const { html, render, repeat, nothing } = Lit;
  const picked = $("#gateway").value;
  render(repeat(view.gateways, (g) => g.jid, (g) => html`<li
    class=${g.jid === picked ? "picked" : nothing}
    @click=${() => { $("#gateway").value = g.jid; renderGateways(); if (Hejka.openEvent() === "click") openForm(g.jid); }}
    @dblclick=${() => { if (Hejka.openEvent() === "dblclick") { $("#gateway").value = g.jid; openForm(g.jid); } }}
    >${g.name || g.jid}${g.name ? html`<span class="dim"> – ${g.jid}</span>` : nothing}</li>`), $("#gateways"));
}

async function openForm(jid) {
  jid = (jid || "").trim();
  if (!jid) return notice(tr("Wybierz transport albo wpisz adres bramki."));
  view.gateway = jid;
  view.reader = null;
  view.registered = false;
  $("#registered").hidden = true;
  $("#form-title").textContent = tr("Rejestracja w {jid}:", { jid });
  HejkaForms.message($("#form"), tr("Trwa pobieranie danych z serwera…"));
  show("form");
  try {
    await invoke("service_query", { account: view.account, query: "register", jid, node: null });
  } catch (e) {
    notice(e);
  }
}

listen("service-event", (p) => {
  if (p.account !== view.account) return;
  switch (p.type) {
    case "disco_items":
      if (p.jid !== view.domain) return;
      for (const it of p.items.slice(0, 100)) {
        view.probing.add(it.jid);
        invoke("service_query", { account: view.account, query: "disco_info", jid: it.jid, node: null }).catch(() => {});
      }
      break;
    case "disco_info":
      if (!view.probing.has(p.jid) || !p.features.includes(NS_REGISTER)) return;
      if (!p.identities.some((i) => i.category === "gateway")) return;
      if (!view.gateways.some((g) => g.jid === p.jid)) {
        view.gateways.push({ jid: p.jid, name: (p.identities[0] || {}).name || "" });
        renderGateways();
      }
      status("");
      break;
    case "registration_form":
      if (p.jid !== view.gateway) return;
      view.legacy = p.legacy;
      view.registered = p.registered;
      $("#registered").hidden = !p.registered;
      view.reader = HejkaForms.render($("#form"), p.form, tr("Usługa nie wymaga danych – wystarczy zarejestrować."));
      // Obrazek do przepisania (CAPTCHA) – jednorazowy; po błędzie trzeba pobrać nowy.
      view.captcha = p.form.fields.some((f) => f.media);
      show("form");
      break;
    case "registered":
      if (p.jid !== view.gateway) return;
      $("#done-text").textContent = tr("Zarejestrowano w {jid}. Ukończono wykonywanie zadania.", { jid: p.jid });
      show("done");
      break;
    case "unregistered":
      if (p.jid !== view.gateway) return;
      $("#done-text").textContent = tr("Odłączono transport {jid}. Ukończono wykonywanie zadania.", { jid: p.jid });
      show("done");
      break;
    case "failed":
      if (p.jid !== view.gateway) return;
      if (p.query === "register" && view.page === "form" && !view.reader) {
        HejkaForms.message($("#form"), tr("Usługa nie przyjmuje rejestracji: {reason}", { reason: p.reason }));
      } else {
        notice(tr("Serwer odmówił: {reason}", { reason: p.reason }));
        if (p.query === "register" && view.captcha) openForm(view.gateway);
      }
      break;
    default:
  }
});

$("#next").addEventListener("click", async () => {
  if (view.page === "list") return openForm($("#gateway").value);
  if (view.page !== "form" || !view.reader) return;
  status(tr("Wysyłanie…"));
  try {
    await invoke("service_submit", { account: view.account, query: "register", jid: view.gateway,
      answer: view.reader.read(), legacy: view.legacy });
  } catch (e) {
    notice(e);
  }
  status("");
});
$("#back").addEventListener("click", () => show("list"));
$("#unregister").addEventListener("click", async () => {
  if (!view.gateway) return;
  if (!await confirm(tr("Odłącz transport"), tr("Czy na pewno usunąć rejestrację w {gateway}?", { gateway: view.gateway }))) return;
  try {
    await invoke("service_query", { account: view.account, query: "unregister", jid: view.gateway, node: null });
  } catch (e) {
    notice(e);
  }
});
$("#gateway").addEventListener("keydown", (ev) => { if (ev.key === "Enter") openForm($("#gateway").value); });
$("#close").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape" && !ev.target.closest("dialog")) appWindow.close(); });

async function start(t) {
  try {
    const accounts = await invoke("online_accounts");
    if (!accounts.length) { show("list"); return status(tr("Połącz się z serwerem.")); }
    const acc = accounts.find(([id]) => t && id === t.account) || accounts[0];
    view.account = acc[0];
    view.domain = acc[1].split("@")[1];
    view.gateways = [];
    view.probing = new Set();
    renderGateways();
    view.direct = !!(t && t.jid);
    if (view.direct) return openForm(t.jid);
    show("list");
    status(tr("Pobieranie listy transportów…"));
    await invoke("service_query", { account: view.account, query: "disco_items", jid: view.domain, node: null });
  } catch (e) {
    notice(e);
  }
}

// Układ telefonu (etap 12d R5): pasek widoku nad dotychczasową treścią; Wstecz z formularza wraca do listy.
Hejka.m.whenActive(() => {
  Hejka.m.adopt({ title: tr("Transporty") });
  Hejka.onBack(() => {
    if (view.page !== "form" || view.direct || !Hejka.m.active()) return false;
    show("list");
    return true;
  });
});

listen("service-target", start);
invoke("service_target", { window: "register" }).then(start).catch(notice);
