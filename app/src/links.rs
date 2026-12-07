//! Adresy `xmpp:` (RFC 5122, XEP-0147; wzór – ustawienia „Powiązania”): z odnośnika w rozmowie,
//! z wiersza poleceń, z drugiego uruchomienia programu i z systemu (deep-link). Adres otwiera
//! rozmowę (treść z `?message` trafia do pola wpisywania – nigdy nie jest wysyłana sama), okno
//! wejścia do pokoju, dodawanie kontaktu albo wizytówkę.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Mutex;

use hejka_core::account::AccountId;
use hejka_core::uri::{self, Action};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::model::ConnState;
use crate::net::{Net, lock};
use crate::state::AppState;

/// Schemat adresów obsługiwany przez program (rejestracja w systemie – Windows, Linux).
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub const SCHEME: &str = "xmpp";

#[derive(Default)]
pub struct Links {
    /// Adres czekający na połączenie konta (podany przy uruchomieniu, zanim konta się połączyły).
    waiting: Mutex<Option<String>>,
    /// Treść do wpisania w pole rozmowy (`?message;body=`): konto, adres, treść.
    prefill: Mutex<Option<Prefill>>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Prefill {
    account: u32,
    jid: String,
    body: String,
    /// Dopisać do tekstu w polu (wtyczka), zamiast wpisać tylko w puste pole (adres xmpp:).
    append: bool,
}

#[derive(Clone, Serialize)]
struct AddContact {
    jid: String,
    name: Option<String>,
    group: Option<String>,
}

fn is_uri(arg: &str) -> bool {
    arg.get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("xmpp:"))
}

/// Argumenty uruchomienia (także drugiego – przekazane przez pierwsze okno): adres `xmpp:`
/// albo paczka dodatku `.hjk`. Pozostałe argumenty są pomijane.
pub fn handle_args(app: &AppHandle, args: impl IntoIterator<Item = OsString>) {
    for arg in args {
        let text = arg.to_string_lossy().into_owned();
        if is_uri(&text) {
            open_or_wait(app, &text);
            continue;
        }
        let path = PathBuf::from(arg);
        if crate::addons::is_package_path(&path) {
            // Okno instalatora – po starcie pętli zdarzeń (utworzone w `setup` zostaje puste).
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                crate::addons::open_package_file(&app, &path);
            });
        }
    }
}

/// Pierwsze połączone konto (dla akcji wtyczek bez podanego konta).
pub(crate) fn first_online(app: &AppHandle) -> Option<AccountId> {
    online_account(app)
}

/// Tekst od wtyczki (akcja `insert-text`) do pola wpisywania rozmowy – otwiera rozmowę, nie
/// wysyła. Argumenty sprawdzone w `plugins.rs`; tu konto i adres jak w `chat_open`.
pub(crate) fn insert_text(
    app: &AppHandle,
    account: u32,
    jid: &str,
    text: &str,
) -> Result<(), String> {
    let account = crate::net::account_id(&app.state::<AppState>(), account)?;
    let jid = crate::net::bare_jid(jid)?;
    let (body, _) = hejka_core::contact::clean_message(text);
    *lock(&app.state::<Links>().prefill) = Some(Prefill {
        account: account.0,
        jid: jid.clone(),
        body,
        append: true,
    });
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = crate::net::chat_open(app.clone(), account.0, jid).await {
            notice(&app, e);
        }
        let _ = crate::platform::emit_to(&app, "chat", "chat-prefill", ());
    });
    Ok(())
}

/// Pierwsze połączone konto (kolejność kont z ustawień).
fn online_account(app: &AppHandle) -> Option<AccountId> {
    let ids = app.state::<AppState>().account_ids();
    let net = app.state::<Net>();
    let model = net.model();
    ids.into_iter()
        .find(|id| matches!(model.conn.get(id), Some(ConnState::Online { .. })))
}

/// Czy któreś konto właśnie się łączy (adres z uruchomienia poczeka na połączenie).
fn connecting(app: &AppHandle) -> bool {
    let net = app.state::<Net>();
    let model = net.model();
    model.conn.values().any(|c| {
        matches!(
            c,
            ConnState::Connecting | ConnState::Retrying { .. } | ConnState::Online { .. }
        )
    })
}

/// Adres z zewnątrz: od razu, a gdy trzeba połączenia, którego jeszcze nie ma – po połączeniu
/// pierwszego konta ([`account_online`]).
pub fn open_or_wait(app: &AppHandle, text: &str) {
    show_main(app);
    match open(app, text) {
        Ok(()) => {}
        Err(Wait) if connecting(app) || has_auto_connect(app) => {
            *lock(&app.state::<Links>().waiting) = Some(text.to_owned());
        }
        Err(Wait) => notice(
            app,
            "Połącz się z serwerem, żeby otworzyć adres xmpp:".into(),
        ),
        Err(Failed(e)) => notice(app, format!("Nie można otworzyć adresu xmpp: {e}")),
    }
}

fn has_auto_connect(app: &AppHandle) -> bool {
    app.state::<AppState>()
        .accounts()
        .iter()
        .any(|a| a.auto_connect)
}

/// Konto się połączyło – adres czekający od uruchomienia.
pub fn account_online(app: &AppHandle) {
    let waiting = lock(&app.state::<Links>().waiting).take();
    if let Some(text) = waiting
        && let Err(Failed(e)) = open(app, &text)
    {
        notice(app, format!("Nie można otworzyć adresu xmpp: {e}"));
    }
}

fn notice(app: &AppHandle, text: String) {
    let _ = app.emit("notice", text);
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        crate::platform::bring_to_front(&w);
    }
}

use OpenError::{Failed, Wait};

enum OpenError {
    /// Potrzebne połączone konto.
    Wait,
    Failed(String),
}

fn open(app: &AppHandle, text: &str) -> Result<(), OpenError> {
    let u = uri::parse(text).map_err(|e| Failed(e.to_string()))?;
    match u.action {
        Action::Roster { name, group } => {
            let _ = app.emit_to(
                "main",
                "uri-add-contact",
                AddContact {
                    jid: u.jid,
                    name,
                    group,
                },
            );
        }
        Action::Subscribe => {
            let _ = app.emit_to(
                "main",
                "uri-add-contact",
                AddContact {
                    jid: u.jid,
                    name: None,
                    group: None,
                },
            );
        }
        Action::Join { password } => {
            let target = crate::rooms::JoinTarget::new(None, u.jid, password.unwrap_or_default());
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = crate::rooms::open_room_join(app.clone(), Some(target)).await {
                    notice(&app, e);
                }
            });
        }
        Action::Vcard => {
            let account = online_account(app).ok_or(Wait)?;
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = crate::net::open_vcard(app.clone(), account.0, Some(u.jid)).await {
                    notice(&app, e);
                }
            });
        }
        Action::Message { body } => {
            let account = online_account(app).ok_or(Wait)?;
            let jid = match u.resource {
                Some(r) => format!("{}/{r}", u.jid),
                None => u.jid,
            };
            *lock(&app.state::<Links>().prefill) = body.map(|body| Prefill {
                account: account.0,
                jid: jid.clone(),
                body,
                append: false,
            });
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = crate::net::chat_open(app.clone(), account.0, jid).await {
                    notice(&app, e);
                }
                let _ = crate::platform::emit_to(&app, "chat", "chat-prefill", ());
            });
        }
    }
    Ok(())
}

/// Odnośnik `xmpp:` kliknięty w oknie programu.
#[tauri::command]
pub fn uri_open(app: AppHandle, uri: String) -> Result<(), String> {
    if uri.chars().count() > uri::MAX_URI || !is_uri(&uri) {
        return Err("Nieprawidłowy adres xmpp:".into());
    }
    match open(&app, &uri) {
        Ok(()) => Ok(()),
        Err(Wait) => Err("Połącz się z serwerem, żeby otworzyć adres xmpp:".into()),
        Err(Failed(e)) => Err(e),
    }
}

/// Treść z adresu do pola wpisywania (okno rozmów pyta po otwarciu i po zdarzeniu „chat-prefill”).
#[tauri::command]
pub fn chat_prefill_take(links: State<'_, Links>) -> Option<Prefill> {
    lock(&links.prefill).take()
}

#[derive(Serialize)]
pub struct Associations {
    /// Rejestracja w systemie jest możliwa (Windows, Linux).
    supported: bool,
    /// Program obsługuje adresy xmpp: w systemie.
    registered: bool,
}

/// Stan powiązania adresów `xmpp:` (Ustawienia → Powiązania).
#[tauri::command]
pub fn associations(app: AppHandle) -> Associations {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        use tauri_plugin_deep_link::DeepLinkExt;
        Associations {
            supported: true,
            registered: app.deep_link().is_registered(SCHEME).unwrap_or(false),
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = app;
        Associations {
            supported: false,
            registered: false,
        }
    }
}

/// Ustawia albo zdejmuje program jako obsługę adresów `xmpp:` (tylko na życzenie użytkownika –
/// zmienia ustawienia systemu: Windows – rejestr użytkownika, Linux – plik `.desktop`).
#[tauri::command]
pub fn associations_set(app: AppHandle, register: bool) -> Result<Associations, String> {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        use tauri_plugin_deep_link::DeepLinkExt;
        let dl = app.deep_link();
        if register {
            dl.register(SCHEME)
        } else {
            dl.unregister(SCHEME)
        }
        .map_err(|e| format!("Nie udało się zmienić powiązania: {e}"))?;
    }
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        Ok(associations(app))
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (app, register);
        Err("Na tym systemie powiązanie ustawia instalator programu".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_xmpp_arguments_are_addresses() {
        assert!(is_uri("xmpp:ola@hejka.test"));
        assert!(is_uri("XMPP:ola@hejka.test?join"));
        assert!(!is_uri("xmp"));
        assert!(!is_uri("/home/ola/paczka.hjk"));
        assert!(!is_uri("https://example.org"));
    }
}
