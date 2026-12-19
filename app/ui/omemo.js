// Klucze OMEMO rozmowy: włączenie szyfrowania, urządzenia rozmówcy i własne (odcisk, zaufanie). Lista
// przychodzi od sesji zdarzeniem `omemo-devices`; zmiana zaufania od razu idzie do sesji.
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const view = { target: null, peer: null, own: null };

const TRUST = { verified: "Sprawdzone", undecided: "Niesprawdzone", untrusted: "Odrzucone" };

function trust(jid, device, value) {
  invoke("omemo_trust", { account: view.target.account, jid, device, trust: value }).catch(notice);
}

function rows(jid, list, empty) {
  const { html, repeat, classMap } = Lit;
  if (list === null) return html`<li class="empty">Pobieranie…</li>`;
  if (!list.length) return html`<li class="empty">${empty}</li>`;
  return repeat(list, (d) => d.device, (d) => {
    const status = d.own ? "To urządzenie"
      : !d.fingerprint ? "Klucze niedostępne"
      : `${TRUST[d.trust] || d.trust}${d.trusted ? "" : " – nie dostaje wiadomości"}`;
    const btn = (value, label) => html`<button type="button" class=${classMap({ button: true, on: d.trust === value })}
      ?disabled=${d.trust === value} @click=${() => trust(jid, d.device, value)}>${label}</button>`;
    return html`<li class=${classMap({ verified: d.trust === "verified" && !d.own, untrusted: d.trust === "untrusted" })}>
      <span class="omemo-fp">${d.fingerprint || "—"}</span>
      <span class="omemo-meta">Urządzenie ${d.device} · ${status}${d.active ? "" : " · nie ma go już na liście"}</span>
      ${d.own || !d.fingerprint ? "" : html`${btn("verified", "Sprawdzone")}${btn("untrusted", "Odrzuć")}${btn("undecided", "Bez oceny")}`}
    </li>`;
  });
}

function render() {
  const t = view.target;
  if (!t) return;
  Lit.render(rows(t.jid, view.peer, "Rozmówca nie ma OMEMO albo nie udostępnia kluczy."), $("#peer"));
  Lit.render(rows(t.own, view.own, "Brak danych."), $("#own"));
}

async function load() {
  try {
    view.target = await invoke("omemo_target");
  } catch (e) {
    return notice(e);
  }
  const t = view.target;
  document.title = `Klucze OMEMO – ${t.name}`;
  $("#on").checked = t.on;
  $("#on-label").textContent = `Szyfruj rozmowę z ${t.name} (OMEMO)`;
  $("#peer-head").textContent = `Urządzenia: ${t.name}`;
  view.peer = null;
  view.own = null;
  render();
  refresh();
}

function refresh() {
  const t = view.target;
  if (!t) return;
  invoke("omemo_devices", { account: t.account, jid: t.jid }).catch(notice);
  invoke("omemo_devices", { account: t.account, jid: t.own }).catch(notice);
}

listen("omemo-devices", ({ account, jid, devices }) => {
  const t = view.target;
  if (!t || account !== t.account) return;
  if (jid === t.jid) view.peer = devices;
  if (jid === t.own) view.own = devices;
  render();
});
listen("omemo-target", load);
listen("omemo-chat", ({ account, jid, on }) => {
  const t = view.target;
  if (t && account === t.account && jid === t.jid) $("#on").checked = on;
});

$("#on").addEventListener("change", () => {
  const t = view.target;
  if (!t) return;
  invoke("omemo_chat_set", { account: t.account, jid: t.jid, on: $("#on").checked }).catch((e) => {
    $("#on").checked = !$("#on").checked;
    notice(e);
  });
});
$("#refresh").addEventListener("click", refresh);
$("#close").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") appWindow.close();
});

load();
