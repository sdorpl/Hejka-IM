// Okno „Weryfikacja certyfikatu” (wzór frmSSLCert): dane certyfikatu, który nie przeszedł
// weryfikacji, i decyzja: w tej sesji, na stałe (lista zaufanych) albo bez połączenia.
"use strict";

const { invoke, listen, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

async function load() {
  let c;
  try {
    c = await invoke("cert_pending");
  } catch (e) {
    return notice(e);
  }
  if (!c) return;
  $("#c-host").textContent = c.host;
  $("#c-subject").textContent = c.subject;
  $("#c-issuer").textContent = c.issuer;
  $("#c-from").textContent = c.valid_from;
  $("#c-to").textContent = c.valid_to;
  $("#c-serial").textContent = c.serial;
  $("#c-sha").textContent = c.sha256;
  $("#c-reason").textContent = c.reason;
}

async function answer(action) {
  try {
    await invoke("cert_answer", { action });
    appWindow.close();
  } catch (e) {
    notice(e);
  }
}

$("#once").addEventListener("click", () => answer("once"));
$("#always").addEventListener("click", () => answer("always"));
$("#cancel").addEventListener("click", () => answer("cancel"));
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape") answer("cancel"); });
listen("cert-pending", load);
load();

// ------------------------------------------------------------------ układ telefonu (etap 12d R5)
// Pasek widoku („‹” = Anuluj) i dane certyfikatu z przyciskami decyzji jak dotąd.
Hejka.m.whenActive(() => Hejka.m.adopt({ title: tr("Certyfikat serwera"), onClose: () => answer("cancel") }));
