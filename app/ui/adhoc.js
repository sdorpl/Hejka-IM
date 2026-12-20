// Okno „Komendy Ad-Hoc” (wzór frmAdHoc, XEP-0050): lista komend serwera konta albo usługi
// wskazanej w przeglądarce usług → formularz kolejnego kroku → wynik. „Wykonaj” wysyła akcję
// domyślną usługi, „Wstecz” – poprzedni krok (gdy usługa na to pozwala), „Anuluj” przerywa sesję.
// Napisy i pola z sieci – tylko textContent (forms.js).
"use strict";

const { invoke, listen, $, h, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const NS_COMMANDS = "http://jabber.org/protocol/commands";
const MAX_COMMANDS = 200;

const view = {
  account: null,
  jid: "", // adres, którego komendy są na liście
  commands: [], // { jid, node, name }
  picked: null, // indeks na liście
  current: null, // komenda w toku { jid, node, name }
  session: null,
  actions: [],
  def: null,
  reader: null,
};
const status = (t) => { $("#status").textContent = t; };
const same = (p, c) => c && p.jid === c.jid && p.node === c.node;

// Uwagi i lista komend – szablony Lit (lit.js).
function notes(list) {
  const { html, render, repeat } = Lit;
  render(list.length
    ? repeat(list, (_, i) => i, (n) => html`<p class=${n.kind}>${n.text}</p>`)
    : html`<p class="wait">Brak dodatkowej informacji.</p>`, $("#notes"));
}

function buttons() {
  $("#run").disabled = !(view.session || view.picked !== null);
  $("#prev").hidden = !(view.session && view.actions.includes("prev"));
}

function reset() {
  view.current = null;
  view.session = null;
  view.actions = [];
  view.def = null;
  view.reader = null;
  $("#form").replaceChildren();
  buttons();
}

function renderCommands() {
  const { html, render, repeat, nothing } = Lit;
  render(repeat(view.commands, (c, i) => `${c.jid}\0${c.node}\0${i}`, (c, i) => html`<li
    class=${i === view.picked ? "picked" : nothing}
    title=${c.node}
    @click=${() => { view.picked = i; renderCommands(); buttons(); if (Hejka.openEvent() === "click") execute(); }}
    @dblclick=${() => { if (Hejka.openEvent() === "dblclick") { view.picked = i; renderCommands(); execute(); } }}
    >${c.name || c.node}</li>`), $("#commands"));
}

async function send(action, answer) {
  const c = view.current;
  status("Wysyłanie…");
  try {
    await invoke("adhoc_run", { account: view.account, jid: c.jid, node: c.node, session: view.session, action,
      answer: answer || null });
  } catch (e) {
    status("");
    notice(e);
  }
}

// Nowa sesja wybranej komendy; trwająca sesja innej komendy jest anulowana.
async function execute() {
  const c = view.commands[view.picked];
  if (!c) return;
  if (view.session) await send("cancel");
  reset();
  view.current = c;
  notes([]);
  $("#form").replaceChildren(h("p", { class: "wait" }, "Trwa pobieranie danych z serwera…"));
  await send("execute");
}

listen("service-event", (p) => {
  if (p.account !== view.account) return;
  switch (p.type) {
    case "disco_items":
      if (p.jid !== view.jid || p.node !== NS_COMMANDS) return;
      view.commands = p.items.filter((i) => i.node).slice(0, MAX_COMMANDS)
        .map((i) => ({ jid: i.jid, node: i.node, name: i.name }));
      view.picked = view.commands.length ? 0 : null;
      renderCommands();
      buttons();
      status(view.commands.length ? "" : "Serwer nie posiada obsługi komend Ad-Hoc.");
      break;
    case "failed":
      if (p.jid !== view.jid || p.query !== "disco_items") return;
      view.commands = [];
      renderCommands();
      status("Serwer nie posiada obsługi komend Ad-Hoc.");
      break;
    case "ad_hoc":
      if (!same(p, view.current)) return;
      status("");
      notes(p.notes);
      if (p.status === "executing") {
        view.session = p.session;
        view.actions = p.actions;
        view.def = p.default;
        view.reader = p.form ? HejkaForms.render($("#form"), p.form, "") : null;
        if (!p.form) $("#form").replaceChildren();
      } else {
        // Wynik (formularz typu „result” – do odczytu) i koniec sesji.
        if (p.form) HejkaForms.render($("#form"), p.form, "");
        else $("#form").replaceChildren();
        if (p.status === "completed") {
          if (!p.notes.length) notes([{ kind: "info", text: "Polecenie zostało wykonane." }]);
          status("Polecenie zostało wykonane.");
        } else {
          status("Anulowano.");
        }
        view.session = null;
        view.reader = null;
      }
      buttons();
      break;
    case "ad_hoc_failed":
      if (!same(p, view.current)) return;
      status("");
      notes([{ kind: "error", text: `Serwer odmówił: ${p.reason}` }]);
      $("#form").replaceChildren();
      view.session = null;
      view.reader = null;
      buttons();
      break;
    default:
  }
});

$("#run").addEventListener("click", () => {
  if (!view.session) return execute();
  // Bez listy akcji jedyną jest „execute” (równoważne „complete”).
  const has = (a) => view.actions.includes(a);
  const action = view.def || (has("complete") ? "complete" : has("next") ? "next" : "execute");
  send(action, view.reader ? view.reader.read() : null);
});
$("#prev").addEventListener("click", () => view.session && send("prev"));

async function close() {
  if (view.session) await send("cancel");
  appWindow.close();
}
$("#close").addEventListener("click", close);
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape" && !ev.target.closest("dialog")) close(); });

async function start(t) {
  try {
    if (view.session) await send("cancel");
    reset();
    notes([]);
    view.commands = [];
    view.picked = null;
    renderCommands();
    const accounts = await invoke("online_accounts");
    if (!accounts.length) return status("Połącz się z serwerem.");
    const acc = accounts.find(([id]) => t && id === t.account) || accounts[0];
    view.account = acc[0];
    view.jid = (t && t.jid) || acc[1].split("@")[1];
    $("#target").textContent = `Komendy ${view.jid}:`;
    status("Pobieranie listy komend…");
    await invoke("service_query", { account: view.account, query: "disco_items", jid: view.jid, node: NS_COMMANDS });
  } catch (e) {
    notice(e);
  }
}

notes([]);
listen("service-target", start);
invoke("service_target", { window: "adhoc" }).then(start).catch(notice);

// ------------------------------------------------------------------ układ telefonu (etap 12d R5)
// Narzędzie zaawansowane: pasek widoku i dotychczasowa treść (lista komend, formularz, Wykonaj).
Hejka.m.whenActive(() => Hejka.m.adopt({ title: "Komendy Ad-Hoc" }));
