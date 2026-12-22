// Okno „Lista zadań” (wzór frmTaskManager, 418×321): plan zmian listy kontaktów (import, kopiowanie,
// porządki), pasek postępu (wzór okna „Proszę czekać”), stan każdej pozycji; „Wykonaj” wysyła zmiany
// na serwer, „Zakończ” zamyka okno. Teksty pozycji pochodzą z pliku – tylko textContent (Hejka.h).
"use strict";

const { invoke, $, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const STATES = {
  pending: [tr("Do wykonania"), ""],
  skipped: [tr("Pominięte"), "dim"],
  sent: [tr("Wysłane…"), ""],
  done: [tr("Gotowe"), "ok"],
  failed: [tr("Bez potwierdzenia serwera"), "error-text"],
};

async function load() {
  let v = null;
  try {
    v = await invoke("tasks_view");
  } catch (e) {
    notice(e);
  }
  if (!v) {
    $("#title").textContent = tr("Brak zadań.");
    $("#run").disabled = true;
    return;
  }
  $("#title").textContent = tr("{title} – konto {account}", { title: v.title, account: Hejka.accountShort(v.account) });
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
    ? failed
      ? tr("Wykonano {done} z {total}, {failed} bez potwierdzenia.", { done: v.done - failed, total: v.total, failed })
      : tr("Wykonano {done} z {total}.", { done: v.done - failed, total: v.total })
    : v.running ? tr("Wykonywanie… {done} z {total}", { done: v.done, total: v.total }) : tr("Zmian do wykonania: {total}", { total: v.total });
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
Hejka.m.whenActive(() => Hejka.m.adopt({ title: tr("Zadania") }));
