// Okno „Lista zadań” (wzór frmTaskManager, 418×321): plan zmian listy kontaktów (import, kopiowanie,
// porządki), pasek postępu (wzór okna „Proszę czekać”), stan każdej pozycji; „Wykonaj” wysyła zmiany
// na serwer, „Zakończ” zamyka okno. Teksty pozycji pochodzą z pliku – tylko textContent (Hejka.h).
"use strict";

const { invoke, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const STATES = {
  pending: ["Do wykonania", ""],
  skipped: ["Pominięte", "dim"],
  sent: ["Wysłane…", ""],
  done: ["Gotowe", "ok"],
  failed: ["Bez potwierdzenia serwera", "error-text"],
};

async function load() {
  let v = null;
  try {
    v = await invoke("tasks_view");
  } catch (e) {
    notice(e);
  }
  if (!v) {
    $("#title").textContent = "Brak zadań.";
    $("#run").disabled = true;
    return;
  }
  $("#title").textContent = `${v.title} – konto ${Hejka.accountShort(v.account)}`;
  $("#progress").max = Math.max(1, v.total);
  $("#progress").value = v.done;
  // Lista zadań – szablon Lit (lit.js).
  const { html, render, repeat } = Lit;
  render(repeat(v.tasks, (t, i) => `${i}\0${t.text}`, (t) => {
    const [label, cls] = STATES[t.state] || [t.state, ""];
    return html`<li class=${`task ${t.state}`}>
      <div class="task-text">${t.text}</div>
      <div class=${`task-state ${cls}`}>${label}</div>
    </li>`;
  }), $("#tasks"));
  const failed = v.tasks.filter((t) => t.state === "failed").length;
  $("#summary").textContent = v.finished
    ? `Wykonano ${v.done - failed} z ${v.total}${failed ? `, ${failed} bez potwierdzenia` : ""}.`
    : v.running ? `Wykonywanie… ${v.done} z ${v.total}` : `Zmian do wykonania: ${v.total}`;
  $("#run").disabled = v.running || v.finished || v.total === 0;
}

$("#run").addEventListener("click", async () => {
  try {
    await invoke("tasks_run");
  } catch (e) {
    notice(e);
  }
  load();
});
$("#close").addEventListener("click", () => appWindow.close());
document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") appWindow.close();
});
Hejka.listen("tasks-changed", load);
load();

// ------------------------------------------------------------------ układ telefonu (etap 12d R5)
// Pasek widoku i dotychczasowa treść (postęp, lista zadań, Wykonaj).
Hejka.m.whenActive(() => Hejka.m.adopt({ title: "Zadania" }));
