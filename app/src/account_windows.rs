//! Własne okna konta wtyczek sieci (API 3, sekcja `account` opisu, od 0.9.30): dodanie, rejestracja, edycja, zmiana
//! hasła i usunięcie konta w widoku wtyczki zamiast okna programu.
//!
//! Połączone konto pokazuje okno ze swojej sesji. Gdy sesji nie ma (nowe konto albo rozłączone), program uruchamia
//! **sesję konfiguracji**: ma numer od [`SETUP_BASE`] zamiast identyfikatora konta i tymczasowy magazyn, który po
//! `account-save` przechodzi na konto, a bez zapisu znika razem z oknem. Sesja (`hejka-wasm`) przepuszcza zapis
//! i usunięcie tylko po przycisku użytkownika; tu – reguły kont i sieci, jak w oknach programu.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use hejka_core::account::{Account, AccountDraft, AccountId};
use hejka_wasm::session::{ACCOUNT_VIEW, ACCOUNT_WINDOWS, AccountSave};
use hejka_xmpp::{Command, Event, Handle};
use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::oneshot;

use crate::net::{Net, lock};
use crate::protocols::{self, Owner};
use crate::state::AppState;

/// Numery sesji konfiguracji – poza zakresem identyfikatorów kont.
pub const SETUP_BASE: u32 = 1 << 31;

/// Wynik okna konta dla okna, które o nie poprosiło.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Outcome {
    Saved {
        account: u32,
    },
    /// Zamknięte bez zapisu albo konto usunięte.
    Closed,
    /// Wtyczka nie pokazała okna albo padła – okno programu zastępuje jej okno.
    Failed {
        error: String,
    },
}

/// Otwarte okno konta.
struct Open {
    plugin: String,
    /// Konto, którego dotyczy okno (nowe – po zapisie).
    account: Option<u32>,
    saved: bool,
    /// Uchwyt sesji konfiguracji; `None` – okno pokazuje sesja połączonego konta.
    setup: Option<Handle>,
    /// Co zrobić z połączeniem po zamknięciu okna: `true` – połączyć (od nowa), `false` – rozłączyć.
    connect: Option<bool>,
    done: Option<oneshot::Sender<Outcome>>,
}

/// Otwarte okna: numer sesji (konto albo [`SETUP_BASE`]…) → okno.
#[derive(Default)]
pub struct AccountWindows(Mutex<BTreeMap<u32, Open>>);

fn windows(app: &AppHandle) -> std::sync::MutexGuard<'_, BTreeMap<u32, Open>> {
    lock(&app.state::<AccountWindows>().inner().0)
}

fn setup_dir(app: &AppHandle, session: u32) -> PathBuf {
    app.state::<AppState>()
        .data_path("plugin-store")
        .join(format!("setup-{session}"))
}

fn setup_store(app: &AppHandle, session: u32, plugin: &str) -> PathBuf {
    setup_dir(app, session).join(format!("{plugin}.json"))
}

/// Kopia magazynu sesji (atomowo, tylko dla właściciela); brak pliku – nic do przeniesienia.
fn copy_store(from: &Path, to: &Path) -> Result<(), String> {
    let data = match std::fs::read(from) {
        Ok(d) => d,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    hejka_core::store::write_atomic_private(to, &data).map_err(|e| e.to_string())
}

/// Polecenie dla sesji konfiguracji `session`.
pub fn send(app: &AppHandle, session: u32, cmd: Command) -> Result<(), String> {
    let handle = windows(app).get(&session).and_then(|w| w.setup.clone());
    match handle {
        Some(h) if h.send(cmd) => Ok(()),
        _ => Err(tr!("Okno konta jest już zamknięte")),
    }
}

/// Czy okno `window` pasuje do prośby: nowe konto – sieć, istniejące – jego identyfikator.
fn check_request(window: &str, protocol: Option<&str>, account: Option<u32>) -> Result<(), String> {
    let new = matches!(window, "add" | "register");
    let fits = if new {
        protocol.is_some() && account.is_none()
    } else {
        protocol.is_none() && account.is_some()
    };
    if ACCOUNT_WINDOWS.contains(&window) && fits {
        Ok(())
    } else {
        Err(tr!("Nieprawidłowe okno konta"))
    }
}

/// Pokazuje okno konta wtyczki i czeka na jego koniec. `add` i `register` – z `protocol` (identyfikator wtyczki),
/// pozostałe – z `account`.
#[tauri::command]
pub async fn account_window(
    app: AppHandle,
    window: String,
    protocol: Option<String>,
    account: Option<u32>,
) -> Result<Outcome, String> {
    check_request(&window, protocol.as_deref(), account)?;
    let state = app.state::<AppState>();
    let existing = match account {
        Some(id) => Some(
            state
                .account_with_password(AccountId(id))
                .ok_or_else(|| tr!("Nie ma takiego konta"))?,
        ),
        None => None,
    };
    let plugin = protocol
        .or_else(|| existing.as_ref().and_then(|(a, _)| a.protocol.clone()))
        .ok_or_else(|| tr!("To konto nie jest kontem sieci z wtyczki"))?;
    let proto = protocols::enabled_protocol(&app, &plugin)?;
    if !proto.account_windows.contains(&window) {
        return Err(tr!("Wtyczka nie ma tego okna konta"));
    }
    // Drugie kliknięcie – otwarte okno na wierzch.
    let open = windows(&app)
        .iter()
        .find(|(_, w)| w.plugin == plugin && w.account == account)
        .map(|(id, _)| *id);
    if let Some(id) = open {
        protocols::view_focus(&app, &Owner::Account(id), ACCOUNT_VIEW);
        return Ok(Outcome::Closed);
    }
    let data = json!({
        "window": window,
        "account": existing.as_ref().map(|(a, password)| json!({
            "login": protocols::login_of(&proto, a),
            "password": password.as_ref().map(|p| p.expose()),
            "server": a.host.as_ref().zip(a.port).map(|(h, p)| json!({ "host": h, "port": p })),
            "auto_connect": a.auto_connect,
        })),
    });
    let (tx, rx) = oneshot::channel();
    let entry = Open {
        plugin: plugin.clone(),
        account,
        saved: false,
        setup: None,
        connect: None,
        done: Some(tx),
    };
    let live = account.filter(|id| app.state::<Net>().handle(AccountId(*id)).is_some());
    if let Some(id) = live {
        windows(&app).insert(id, entry);
        let cmd = Command::Plugin {
            name: "account-window".into(),
            data,
        };
        if let Err(e) = app.state::<Net>().send_session(AccountId(id), cmd) {
            windows(&app).remove(&id);
            return Err(e);
        }
    } else {
        let session = reserve(&app, entry);
        let app2 = app.clone();
        let acc = existing.map(|(a, _)| a);
        let started = tauri::async_runtime::spawn_blocking(move || {
            start_setup(&app2, session, &plugin, acc.as_ref(), data)
        })
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r);
        if let Err(error) = started {
            end(&app, session, Some(&error));
        }
    }
    Ok(rx.await.unwrap_or(Outcome::Closed))
}

/// Miejsce na nową sesję konfiguracji. Bez innych sesji – pozostałości po przerwanych (awaria programu) znikają.
fn reserve(app: &AppHandle, entry: Open) -> u32 {
    let mut w = windows(app);
    let last = w.keys().next_back().copied().filter(|id| *id >= SETUP_BASE);
    if last.is_none()
        && let Ok(dir) = std::fs::read_dir(app.state::<AppState>().data_path("plugin-store"))
    {
        for d in dir.flatten() {
            if d.file_name().to_string_lossy().starts_with("setup-") {
                let _ = std::fs::remove_dir_all(d.path());
            }
        }
    }
    let id = last.map_or(SETUP_BASE, |id| id.saturating_add(1));
    w.insert(id, entry);
    id
}

/// Uruchamia sesję konfiguracji (wczytuje moduł – nie w wątku okien).
fn start_setup(
    app: &AppHandle,
    session: u32,
    plugin: &str,
    account: Option<&Account>,
    data: serde_json::Value,
) -> Result<(), String> {
    let store = setup_store(app, session, plugin);
    if let Some(a) = account {
        copy_store(&protocols::store_path(app, a.id.0, plugin), &store)?;
    }
    let (handle, mut rx) = protocols::spawn_setup(app, plugin, session, account, store, data)?;
    if let Some(w) = windows(app).get_mut(&session) {
        w.setup = Some(handle);
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(ev) = rx.recv().await {
            match ev {
                Event::Error(text) => {
                    let _ = app.emit("notice", text);
                }
                Event::Closed => break,
                _ => {}
            }
        }
        end(&app, session, None);
    });
    Ok(())
}

/// Dane konta po `account-save`: nowe – z domyślnymi wartościami, istniejące – ze zmianami.
fn merged(plugin: &str, old: Option<&Account>, save: &AccountSave) -> Result<AccountDraft, String> {
    let mut d = match (old, &save.login) {
        (Some(a), _) => a.draft(),
        (None, Some(login)) => AccountDraft {
            jid: login.clone(),
            resource: String::new(),
            priority: 0,
            host: None,
            port: None,
            auto_connect: true,
            tls: Default::default(),
            protocol: Some(plugin.to_owned()),
        },
        (None, None) => return Err(tr!("Nieprawidłowe okno konta")),
    };
    if let Some(login) = &save.login {
        d.jid.clone_from(login);
    }
    if let Some(server) = &save.server {
        (d.host, d.port) = match server {
            Some((h, p)) => (Some(h.clone()), Some(*p)),
            None => (None, None),
        };
    }
    if let Some(auto) = save.auto_connect {
        d.auto_connect = auto;
    }
    Ok(d)
}

/// `account-save` sesji `session`: zapis konta i jego magazynu. Połączenie zmienia się dopiero po zamknięciu okna.
pub fn save(app: &AppHandle, session: u32, save: &AccountSave) -> Result<(), String> {
    let (plugin, account, setup) = windows(app)
        .get(&session)
        .map(|w| (w.plugin.clone(), w.account, w.setup.is_some()))
        .ok_or_else(|| tr!("Okno konta jest już zamknięte"))?;
    let state = app.state::<AppState>();
    let old = match account {
        Some(id) => Some(
            state
                .account_with_password(AccountId(id))
                .ok_or_else(|| tr!("Nie ma takiego konta"))?
                .0,
        ),
        None => None,
    };
    let draft = protocols::prepare_draft(app, merged(&plugin, old.as_ref(), save)?)?;
    let auto = draft.auto_connect;
    let password = save.password.as_ref().map(|p| p.expose().to_owned());
    let (id, moved) = match &old {
        None => (
            state.add_account(draft, password.unwrap_or_default())?,
            false,
        ),
        Some(a) => {
            let moved = !a.jid.eq_ignore_ascii_case(&draft.jid)
                || a.host != draft.host
                || a.port != draft.port;
            state.update_account(a.id.0, draft, password)?;
            (a.id.0, moved)
        }
    };
    if moved {
        // Inne konto albo serwer – zapamiętana lista kontaktów nieaktualna.
        let _ = std::fs::remove_file(crate::net::roster_cache_path(&state, AccountId(id)));
    }
    if let Some(w) = windows(app).get_mut(&session) {
        w.account = Some(id);
        w.saved = true;
        w.connect = match (save.connect, old.is_none()) {
            (Some(c), _) => Some(c),
            (None, true) => Some(auto),
            // Połączone konto z nowym adresem – od nowa; inne zmiany nie ruszają połączenia.
            (None, false) if moved && !setup => Some(true),
            (None, false) => w.connect,
        };
    }
    let _ = app.emit("accounts-changed", ());
    if setup {
        copy_store(
            &setup_store(app, session, &plugin),
            &protocols::store_path(app, id, &plugin),
        )?;
    }
    Ok(())
}

/// `account-delete`: okno wtyczki pyta użytkownika słowami programu ([`account_delete_answer`]).
pub fn delete(app: &AppHandle, session: u32) -> Result<(), String> {
    let account = windows(app).get(&session).and_then(|w| w.account);
    let state = app.state::<AppState>();
    let jid = account
        .and_then(|id| state.account_with_password(AccountId(id)))
        .map(|(a, _)| a.jid)
        .ok_or_else(|| tr!("Nie ma takiego konta"))?;
    protocols::view_emit(
        app,
        &Owner::Account(session),
        ACCOUNT_VIEW,
        "account-delete-ask",
        json!({ "session": session, "jid": jid }),
    )
}

/// Odpowiedź użytkownika na pytanie o usunięcie konta z okna `session`.
#[tauri::command]
pub fn account_delete_answer(app: AppHandle, session: u32, yes: bool) -> Result<(), String> {
    let Some(account) = windows(&app).get(&session).and_then(|w| w.account) else {
        return Err(tr!("Okno konta jest już zamknięte"));
    };
    let reply = |data: serde_json::Value| {
        let cmd = Command::Plugin {
            name: "account-deleted".into(),
            data,
        };
        let _ = if session >= SETUP_BASE {
            send(&app, session, cmd)
        } else {
            app.state::<Net>().send_session(AccountId(session), cmd)
        };
    };
    if !yes {
        reply(json!({ "ok": false, "refused": true }));
        return Ok(());
    }
    // Konta już nie będzie – koniec okna nic nie zapisuje ani nie łączy.
    if let Some(w) = windows(&app).get_mut(&session) {
        w.saved = false;
        w.connect = None;
    }
    // Połączona sesja musi dostać odpowiedź przed `account-removed`; błąd usunięcia jest wtedy komunikatem.
    let live = session < SETUP_BASE;
    if live {
        reply(json!({ "ok": true }));
    }
    let done = crate::commands::account_remove(app.clone(), account);
    if !live {
        reply(match &done {
            Ok(()) => json!({ "ok": true }),
            Err(e) => json!({ "ok": false, "error": e }),
        });
    }
    done
}

/// Koniec okna konta `session` (drugi raz – nic): wynik dla okna programu, magazyn na konto, połączenie.
pub fn end(app: &AppHandle, session: u32, failed: Option<&str>) {
    let Some(mut w) = windows(app).remove(&session) else {
        return;
    };
    let account = w.account.filter(|_| w.saved);
    if session >= SETUP_BASE {
        let exists = account.filter(|id| {
            app.state::<AppState>()
                .account_with_password(AccountId(*id))
                .is_some()
        });
        if let Some(id) = exists {
            let to = protocols::store_path(app, id, &w.plugin);
            if let Err(e) = copy_store(&setup_store(app, session, &w.plugin), &to) {
                let _ = app.emit("notice", e);
            }
        }
        let _ = std::fs::remove_dir_all(setup_dir(app, session));
    }
    if let Some(id) = w.account {
        match w.connect {
            // Łączenie wczytuje moduł wtyczki – poza wątkiem sesji.
            Some(true) => {
                let app = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    crate::net::reconnect(&app, AccountId(id));
                });
            }
            Some(false) if session < SETUP_BASE => crate::net::disconnect(app, AccountId(id)),
            _ => {}
        }
    }
    let outcome = match (account, failed) {
        (Some(account), _) => Outcome::Saved { account },
        (None, Some(e)) => Outcome::Failed {
            error: hejka_core::contact::clean_text(e, 300),
        },
        (None, None) => Outcome::Closed,
    };
    if let Some(done) = w.done.take() {
        let _ = done.send(outcome);
    }
}

/// Łączenie konta z otwartą sesją konfiguracji: dwie sesje pisałyby do jednego magazynu, więc najpierw kończy się
/// okno, a ono łączy konto. `false` – okna nie ma, łącz od razu.
pub fn defer_connect(app: &AppHandle, account: AccountId) -> bool {
    let handle = {
        let mut w = windows(app);
        let Some(w) = (w.range_mut(SETUP_BASE..).map(|(_, w)| w))
            .find(|w| w.account == Some(account.0) && w.setup.is_some())
        else {
            return false;
        };
        w.connect = Some(true);
        w.setup.clone()
    };
    handle.is_some_and(|h| h.send(Command::Disconnect))
}

/// Wtyczka wyłączona albo usunięta – jej sesje konfiguracji się kończą.
pub fn close_plugin(app: &AppHandle, plugin: &str) {
    let handles: Vec<Handle> = windows(app)
        .values()
        .filter(|w| w.plugin == plugin)
        .filter_map(|w| w.setup.clone())
        .collect();
    for h in handles {
        h.send(Command::Disconnect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_match_the_window() {
        assert!(check_request("add", Some("gg"), None).is_ok());
        assert!(check_request("register", Some("gg"), None).is_ok());
        assert!(check_request("edit", None, Some(1)).is_ok());
        for (w, p, a) in [
            ("add", None, None),
            ("add", Some("gg"), Some(1)),
            ("remove", None, None),
            ("password", Some("gg"), Some(1)),
            ("inne", Some("gg"), None),
        ] {
            assert!(check_request(w, p, a).is_err(), "{w}");
        }
    }

    #[test]
    fn save_changes_only_given_fields() {
        let save = AccountSave {
            login: Some("ola".into()),
            server: Some(Some(("a.pl".into(), 5))),
            ..Default::default()
        };
        assert!(merged("siec", None, &AccountSave::default()).is_err());
        let d = merged("siec", None, &save).unwrap();
        assert_eq!(
            (d.jid.as_str(), d.protocol.as_deref(), d.auto_connect),
            ("ola", Some("siec"), true)
        );
        assert_eq!((d.host.as_deref(), d.port), (Some("a.pl"), Some(5)));
        let mut list = hejka_core::account::AccountList::default();
        let mut d = d;
        d.jid = "ola@siec".into();
        let id = list.add(&d).unwrap();
        let old = list.get(id).unwrap();
        let same = merged("siec", Some(old), &AccountSave::default()).unwrap();
        assert_eq!((same.jid.as_str(), same.port), ("ola@siec", Some(5)));
        let reset = AccountSave {
            server: Some(None),
            auto_connect: Some(false),
            ..Default::default()
        };
        let d = merged("siec", Some(old), &reset).unwrap();
        assert_eq!((d.host, d.port, d.auto_connect), (None, None, false));
    }

    #[test]
    fn store_moves_to_the_account() {
        let dir = std::env::temp_dir().join(format!("hejka-konta-{}", std::process::id()));
        let (from, to) = (dir.join("a/p.json"), dir.join("b/p.json"));
        // Wtyczka nic nie zapisała – magazyn konta zostaje, jaki był.
        copy_store(&from, &to).unwrap();
        assert!(!to.exists());
        std::fs::create_dir_all(from.parent().unwrap()).unwrap();
        std::fs::write(&from, "{}").unwrap();
        copy_store(&from, &to).unwrap();
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "{}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
