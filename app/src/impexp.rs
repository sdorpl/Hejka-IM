//! Import i eksport kontaktów (wzór `frmImpExp`, 428×373: zakładki Import / Eksport / Inne) oraz
//! „Lista zadań” (wzór `frmTaskManager`, 418×321: plan zmian, postęp, Wykonaj / Zakończ; okno
//! „Proszę czekać” wzoru `frmProgress` – pasek postępu tej listy). Zmiany listy kontaktów idą na
//! serwer dopiero po „Wykonaj”; plik z kontaktami to dane z zewnątrz (`hejka-core::contacts_io`).

use std::sync::Mutex;
use std::time::Duration;

use hejka_core::account::AccountId;
use hejka_core::contacts_io::{self, Cleanup, Entry, Op, Parsed, Task};
use hejka_xmpp::Command;
use serde::Serialize;
use tauri::ipc::Request;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::model::STRANGERS;
use crate::net::{Net, account_id, lock};
use crate::state::AppState;

/// Odstęp między zmianami wysyłanymi na serwer (żeby nie zalać serwera przy tysiącach kontaktów).
const STEP: Duration = Duration::from_millis(40);
/// Po wysłaniu wszystkiego – czas na potwierdzenia serwera (zmiany listy) przed sprawdzeniem.
const SETTLE: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    /// Czeka na „Wykonaj”.
    Pending,
    /// Pominięta (bez zmiany).
    Skipped,
    /// Wysłana, czeka na potwierdzenie.
    Sent,
    Done,
    /// Serwer nie potwierdził zmiany.
    Failed,
}

#[derive(Clone, Debug, Serialize)]
pub struct TaskView {
    text: String,
    state: TaskState,
}

#[derive(Clone, Debug, Serialize)]
pub struct TasksView {
    title: String,
    account: String,
    tasks: Vec<TaskView>,
    /// Wykonane / wszystkie do wykonania.
    done: usize,
    total: usize,
    running: bool,
    finished: bool,
}

struct Plan {
    account: AccountId,
    account_jid: String,
    title: String,
    tasks: Vec<(Task, TaskState)>,
    running: bool,
    finished: bool,
}

#[derive(Default)]
pub struct Tasks {
    plan: Mutex<Option<Plan>>,
}

impl Plan {
    fn view(&self) -> TasksView {
        let total = self.tasks.iter().filter(|(t, _)| t.op.is_some()).count();
        let done = self
            .tasks
            .iter()
            .filter(|(_, s)| matches!(s, TaskState::Sent | TaskState::Done | TaskState::Failed))
            .count();
        TasksView {
            title: self.title.clone(),
            account: self.account_jid.clone(),
            tasks: self
                .tasks
                .iter()
                .map(|(t, s)| TaskView {
                    text: t.text.clone(),
                    state: *s,
                })
                .collect(),
            done,
            total,
            running: self.running,
            finished: self.finished,
        }
    }
}

fn account_jid(app: &AppHandle, account: AccountId) -> String {
    app.state::<AppState>()
        .accounts()
        .into_iter()
        .find(|a| a.id == account.0)
        .map(|a| a.jid)
        .unwrap_or_default()
}

/// Kontakty konta z listy na serwerze (bez „Spoza listy”).
fn contacts(app: &AppHandle, account: AccountId) -> Vec<hejka_core::contact::Contact> {
    app.state::<Net>()
        .model()
        .roster
        .contacts(account)
        .into_iter()
        .filter(|c| !c.groups.iter().any(|g| g == STRANGERS))
        .collect()
}

/// Lista zadań wymaga połączonego konta (zmiany idą na serwer).
fn require_online(app: &AppHandle, account: AccountId) -> Result<(), String> {
    if app.state::<Net>().handle(account).is_none() {
        return Err(tr!("Połącz konto, żeby zmieniać jego listę kontaktów"));
    }
    Ok(())
}

/// Nowy plan do „Listy zadań” (poprzedni, jeśli nie trwa, jest zastępowany).
fn show_plan(
    app: &AppHandle,
    account: AccountId,
    title: String,
    tasks: Vec<Task>,
) -> Result<(), String> {
    let tasks: Vec<(Task, TaskState)> = tasks
        .into_iter()
        .map(|t| {
            let s = if t.op.is_some() {
                TaskState::Pending
            } else {
                TaskState::Skipped
            };
            (t, s)
        })
        .collect();
    {
        let tasks_state = app.state::<Tasks>();
        let mut plan = lock(&tasks_state.plan);
        if plan.as_ref().is_some_and(|p| p.running) {
            return Err(tr!(
                "Lista zadań jest właśnie wykonywana – poczekaj na koniec"
            ));
        }
        *plan = Some(Plan {
            account,
            account_jid: account_jid(app, account),
            title,
            tasks,
            running: false,
            finished: false,
        });
    }
    let _ = crate::platform::emit_to(app, "tasks", "tasks-changed", ());
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = crate::services::open_window(&app, "tasks") {
            let _ = app.emit("notice", e);
        }
    });
    Ok(())
}

#[tauri::command]
pub async fn open_impexp(app: AppHandle) -> Result<(), String> {
    crate::services::open_window(&app, "impexp")
}

/// Import z pliku: bajty w treści wywołania, konto i nazwa pliku w nagłówkach
/// (`x-account`, `x-file-name`; rodzaj według rozszerzenia – `.csv` albo JSON).
#[tauri::command]
pub fn impexp_import_bytes(app: AppHandle, request: Request<'_>) -> Result<(), String> {
    let bytes = crate::platform::invoke_bytes(request.body(), contacts_io::MAX_FILE + 1)?;
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
            .unwrap_or_default()
    };
    let account = header("x-account")
        .parse::<u32>()
        .map_err(|_| tr!("Nie wybrano konta"))?;
    let account = account_id(&app.state::<AppState>(), account)?;
    require_online(&app, account)?;
    let name = header("x-file-name").to_lowercase();
    let Parsed { entries, skipped } = if name.ends_with(".csv") {
        contacts_io::from_csv(&bytes)
    } else {
        contacts_io::from_json(&bytes)
    }
    .map_err(|e| e.to_string())?;
    if entries.is_empty() {
        return Err(tr!("W pliku nie ma poprawnych kontaktów"));
    }
    let own = account_jid(&app, account);
    let mut tasks = contacts_io::plan_import(&contacts(&app, account), &entries, &own);
    if skipped > 0 {
        tasks.push(Task {
            text: tr!(
                "Pominięto {skipped} błędnych albo powtórzonych wpisów pliku",
                skipped = skipped
            ),
            op: None,
        });
    }
    show_plan(&app, account, tr!("Import kontaktów z pliku"), tasks)
}

/// Polecenia sieci konta w oknie importu i eksportu (`impexp` dodatku, od 0.9.22).
#[tauri::command]
pub fn impexp_network(app: AppHandle, account: u32) -> Option<NetworkOptions> {
    let (plugin, p) = crate::protocols::protocol_of(&app, account)?;
    let offers = |c: &Option<String>| {
        c.as_ref()
            .is_some_and(|c| !app.state::<crate::plugins::Plugins>().hidden(&plugin, c))
    };
    Some(NetworkOptions {
        import: offers(&p.impexp.import),
        export: offers(&p.impexp.export),
        name: p.name,
    })
}

/// Co sieć konta proponuje w oknie importu i eksportu.
#[derive(serde::Serialize)]
pub struct NetworkOptions {
    name: String,
    import: bool,
    export: bool,
}

/// Import (`export: false`) albo eksport listy w formacie sieci: polecenie dodatku tylko dla tego
/// konta. Plik wybiera użytkownik w oknie systemu (akcje `open-file` i `save-file` dodatku).
#[tauri::command]
pub fn impexp_network_run(app: AppHandle, account: u32, export: bool) -> Result<(), String> {
    let id = account_id(&app.state::<AppState>(), account)?;
    let (plugin, p) = crate::protocols::protocol_of(&app, account)
        .ok_or_else(|| tr!("To konto nie jest kontem sieci z dodatku"))?;
    let command = if export {
        p.impexp.export
    } else {
        p.impexp.import
    }
    .filter(|c| !app.state::<crate::plugins::Plugins>().hidden(&plugin, c))
    .ok_or_else(|| tr!("Ta sieć nie ma własnego formatu listy kontaktów"))?;
    let sent = crate::net::protocol_send(
        &app,
        &plugin,
        Some(id),
        &hejka_xmpp::Command::Plugin {
            name: "command".into(),
            data: serde_json::json!({ "command": command }),
        },
    );
    if sent == 0 {
        return Err(tr!("Konto sieci {name} nie jest połączone", name = p.name));
    }
    Ok(())
}

/// Kopiowanie listy kontaktów z jednego konta na drugie.
#[tauri::command]
pub fn impexp_copy(app: AppHandle, from: u32, to: u32) -> Result<(), String> {
    let state = app.state::<AppState>();
    let from = account_id(&state, from)?;
    let to = account_id(&state, to)?;
    if from == to {
        return Err(tr!("Wybierz dwa różne konta"));
    }
    require_online(&app, to)?;
    let entries = contacts_io::entries_of(&contacts(&app, from));
    if entries.is_empty() {
        return Err(tr!(
            "Lista kontaktów konta źródłowego jest pusta (połącz je, żeby ją pobrać)"
        ));
    }
    let own = account_jid(&app, to);
    let tasks = contacts_io::plan_import(&contacts(&app, to), &entries, &own);
    show_plan(
        &app,
        to,
        tr!(
            "Kopiowanie kontaktów z {account}",
            account = account_jid(&app, from)
        ),
        tasks,
    )
}

/// Porządki na liście konta („Inne”).
#[tauri::command]
pub fn impexp_cleanup(app: AppHandle, account: u32, what: Cleanup) -> Result<(), String> {
    let account = account_id(&app.state::<AppState>(), account)?;
    require_online(&app, account)?;
    let tasks = contacts_io::plan_cleanup(&contacts(&app, account), what);
    if tasks.is_empty() {
        return Err(tr!("Nie ma kontaktów, których to dotyczy"));
    }
    let title = match what {
        Cleanup::RemoveUnauthorized => tr!("Usuwanie kontaktów bez autoryzacji"),
        Cleanup::RequestAuthorization => tr!("Prośby o autoryzację"),
    };
    show_plan(&app, account, title, tasks)
}

/// Eksport listy konta do pliku wybranego w oknie „Zapisz jako” (zapis atomowy).
#[tauri::command]
pub fn impexp_export(
    app: AppHandle,
    account: u32,
    csv: bool,
    jids: Option<Vec<String>>,
) -> Result<(), String> {
    use tauri_plugin_dialog::DialogExt;
    let account = account_id(&app.state::<AppState>(), account)?;
    let mut entries = contacts_io::entries_of(&contacts(&app, account));
    // Tylko zaznaczone kontakty (etap 12a): adresy porównane bez wielkości liter, do 500.
    if let Some(jids) = jids {
        if jids.is_empty() || jids.len() > crate::batch::MAX_BATCH {
            return Err(tr!(
                "Zaznacz od 1 do {max} kontaktów",
                max = crate::batch::MAX_BATCH
            ));
        }
        let want: Vec<String> = jids.iter().map(|j| j.to_lowercase()).collect();
        entries.retain(|e| want.contains(&e.jid.to_lowercase()));
    }
    if entries.is_empty() {
        return Err(tr!(
            "Lista kontaktów konta jest pusta (połącz je, żeby ją pobrać)"
        ));
    }
    let jid = account_jid(&app, account);
    let local = jid.split('@').next().unwrap_or("kontakty").to_owned();
    let (body, ext, filter) = if csv {
        (contacts_io::to_csv(&entries), "csv", tr!("Plik CSV"))
    } else {
        (
            contacts_io::to_json(&jid, &entries),
            "json",
            tr!("Kontakty Hejka IM"),
        )
    };
    let count = entries.len();
    let handle = app.clone();
    app.dialog()
        .file()
        .set_title(tr!("Eksport kontaktów"))
        .add_filter(filter, &[ext])
        .set_file_name(format!("kontakty-{local}.{ext}"))
        .save_file(move |path| {
            let Some(path) = path else { return };
            // Zapis poza wątkiem okna dialogowego – na Androidzie czeka na Kotlina.
            std::thread::spawn(move || {
                let text = match save_target(path) {
                    Some(Target::Path(p)) => {
                        match hejka_core::store::write_atomic(&p, body.as_bytes()) {
                            Ok(()) => tr!(
                                "Zapisano {count} kontaktów do {file}",
                                count = count,
                                file = p.display()
                            ),
                            Err(e) => tr!("Nie udało się zapisać kontaktów: {error}", error = e),
                        }
                    }
                    Some(Target::Content(uri)) => {
                        match crate::platform::write_content_uri(&handle, &uri, &body) {
                            Ok(()) => tr!("Zapisano {count} kontaktów", count = count),
                            Err(e) => tr!("Nie udało się zapisać kontaktów: {error}", error = e),
                        }
                    }
                    None => tr!("Zapis do tego miejsca nie jest obsługiwany"),
                };
                let _ = handle.emit("notice", text);
            });
        });
    Ok(())
}

/// Miejsce zapisu wybrane w oknie „Zapisz jako”.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// Zwykła ścieżka (komputer, `file://`).
    Path(std::path::PathBuf),
    /// Android: dokument dostawcy treści (`content://`, np. Pobrane, dysk w chmurze) – zapis przez
    /// system (`platform::write_content_uri`).
    Content(String),
}

/// Granica danych okna systemu: ścieżka albo adres `content://` (do 2048 znaków); inne adresy –
/// `None`.
pub(crate) fn save_target(path: tauri_plugin_dialog::FilePath) -> Option<Target> {
    use tauri_plugin_dialog::FilePath;
    match path {
        FilePath::Path(p) => Some(Target::Path(p)),
        FilePath::Url(u) if u.scheme() == "file" => {
            FilePath::Url(u).into_path().ok().map(Target::Path)
        }
        FilePath::Url(u)
            if u.scheme() == "content" && u.host_str().is_some() && u.as_str().len() <= 2048 =>
        {
            Some(Target::Content(u.as_str().to_owned()))
        }
        FilePath::Url(_) => None,
    }
}

#[tauri::command]
pub fn tasks_view(tasks: State<'_, Tasks>) -> Option<TasksView> {
    lock(&tasks.plan).as_ref().map(Plan::view)
}

/// „Wykonaj”: zmiany po kolei na serwer, potem sprawdzenie potwierdzeń na liście kontaktów.
#[tauri::command]
pub fn tasks_run(app: AppHandle) -> Result<(), String> {
    let account = {
        let tasks = app.state::<Tasks>();
        let mut plan = lock(&tasks.plan);
        let plan = plan.as_mut().ok_or_else(|| tr!("Lista zadań jest pusta"))?;
        if plan.running || plan.finished {
            return Err(tr!("Ta lista zadań została już wykonana"));
        }
        plan.running = true;
        plan.account
    };
    require_online(&app, account).inspect_err(|_| {
        if let Some(p) = lock(&app.state::<Tasks>().plan).as_mut() {
            p.running = false;
        }
    })?;
    let app = app.clone();
    std::thread::spawn(move || run(&app, account));
    Ok(())
}

fn command_of(op: &Op) -> Command {
    match op.clone() {
        Op::Add(Entry { jid, name, groups }) => Command::AddContact { jid, name, groups },
        Op::Update(Entry { jid, name, groups }) => Command::UpdateContact { jid, name, groups },
        Op::Remove { jid } => Command::RemoveContact { jid },
        Op::Subscribe { jid } => Command::RequestAuthorization { jid },
    }
}

fn run(app: &AppHandle, account: AccountId) {
    let count = lock(&app.state::<Tasks>().plan)
        .as_ref()
        .map_or(0, |p| p.tasks.len());
    for i in 0..count {
        let op = {
            let tasks = app.state::<Tasks>();
            let mut plan = lock(&tasks.plan);
            let Some(p) = plan.as_mut() else { return };
            match p.tasks.get_mut(i) {
                Some((t, s @ TaskState::Pending)) => {
                    *s = TaskState::Sent;
                    t.op.clone()
                }
                _ => None,
            }
        };
        let Some(op) = op else { continue };
        if app.state::<Net>().send(account, command_of(&op)).is_err()
            && let Some(p) = lock(&app.state::<Tasks>().plan).as_mut()
            && let Some((_, s)) = p.tasks.get_mut(i)
        {
            *s = TaskState::Failed;
        }
        let _ = crate::platform::emit_to(app, "tasks", "tasks-changed", ());
        std::thread::sleep(STEP);
    }
    std::thread::sleep(SETTLE);
    // Potwierdzenia: kontakt jest (dodany, uzupełniony) albo go nie ma (usunięty) na liście.
    let list = contacts(app, account);
    if let Some(p) = lock(&app.state::<Tasks>().plan).as_mut() {
        for (t, s) in &mut p.tasks {
            if *s != TaskState::Sent {
                continue;
            }
            let found = |jid: &str| list.iter().find(|c| c.jid == jid);
            *s = match &t.op {
                Some(Op::Add(e)) => found(&e.jid).map_or(TaskState::Failed, |_| TaskState::Done),
                Some(Op::Update(e)) => found(&e.jid)
                    .filter(|c| e.groups.iter().all(|g| c.groups.contains(g)))
                    .map_or(TaskState::Failed, |_| TaskState::Done),
                Some(Op::Remove { jid }) => {
                    if found(jid).is_none() {
                        TaskState::Done
                    } else {
                        TaskState::Failed
                    }
                }
                Some(Op::Subscribe { .. }) => TaskState::Done,
                None => TaskState::Skipped,
            };
        }
        p.running = false;
        p.finished = true;
    }
    let _ = crate::platform::emit_to(app, "tasks", "tasks-changed", ());
    let _ = app.emit("roster-changed", ());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_target_accepts_paths_and_content_documents_only() {
        use std::str::FromStr;
        use tauri_plugin_dialog::FilePath;
        let fp = |s: &str| FilePath::from_str(s).unwrap();
        assert_eq!(
            save_target(fp("/tmp/k.json")),
            Some(Target::Path("/tmp/k.json".into()))
        );
        assert_eq!(
            save_target(fp("file:///tmp/k.json")),
            Some(Target::Path("/tmp/k.json".into()))
        );
        let doc = "content://com.android.providers.downloads.documents/document/12";
        assert_eq!(save_target(fp(doc)), Some(Target::Content(doc.into())));
        assert_eq!(save_target(fp("https://example.com/k.json")), None);
        assert_eq!(save_target(fp("content:///bez-dostawcy")), None);
        let long = format!("content://a.b/{}", "x".repeat(2100));
        assert_eq!(save_target(fp(&long)), None);
    }

    #[test]
    fn ops_become_roster_commands() {
        let e = Entry {
            jid: "ola@hejka.test".into(),
            name: None,
            groups: vec!["A".into()],
        };
        assert!(matches!(
            command_of(&Op::Add(e.clone())),
            Command::AddContact { .. }
        ));
        assert!(matches!(
            command_of(&Op::Update(e)),
            Command::UpdateContact { .. }
        ));
        assert!(matches!(
            command_of(&Op::Remove { jid: "x@y".into() }),
            Command::RemoveContact { .. }
        ));
    }
}
