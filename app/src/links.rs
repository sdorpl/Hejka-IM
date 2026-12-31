//! Adresy `xmpp:` (RFC 5122, XEP-0147; wzór – ustawienia „Powiązania”): z odnośnika w rozmowie,
//! z wiersza poleceń, z drugiego uruchomienia programu i z systemu (deep-link). Adres otwiera
//! rozmowę (treść z `?message` trafia do pola wpisywania – nigdy nie jest wysyłana sama), okno
//! wejścia do pokoju, dodawanie kontaktu albo wizytówkę.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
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
    /// Pliki do wysyłki w tej rozmowie (udostępnione z innej aplikacji – `share.rs`).
    files: Vec<crate::files::Staged>,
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

/// Adres sieci z wtyczki (`protocol.uri`, API 3): `<schemat>:<login>` – rozmowa,
/// `<schemat>:<login>?add` – dodanie kontaktu.
#[derive(Debug, PartialEq, Eq)]
struct NetUri {
    /// Identyfikator wtyczki sieci.
    plugin: String,
    /// Adres kontaktu `login@domena`.
    jid: String,
    add: bool,
}

/// Włączone sieci z wtyczek ze schematem adresów.
fn net_schemes(app: &AppHandle) -> Vec<(String, hejka_theme::plugin::Protocol)> {
    app.state::<crate::plugins::Plugins>()
        .protocols()
        .into_iter()
        .filter(|(_, enabled, p)| *enabled && p.uri.is_some())
        .map(|(id, _, p)| (id, p))
        .collect()
}

/// Rozpoznaje adres sieci z wtyczki; `None` – to nie adres żadnej z tych sieci. Login sprawdzony
/// jak w oknie konta (`check_login`), dopisek po `?` – tylko `add`.
fn parse_net_uri(
    text: &str,
    nets: &[(String, hejka_theme::plugin::Protocol)],
) -> Option<Result<NetUri, String>> {
    let (scheme, rest) = text.split_once(':')?;
    let (id, p) = nets.iter().find(|(_, p)| {
        p.uri
            .as_deref()
            .is_some_and(|u| u.eq_ignore_ascii_case(scheme))
    })?;
    if text.chars().count() > uri::MAX_URI {
        return Some(Err(tr!("adres jest za długi")));
    }
    let rest = rest.strip_prefix("//").unwrap_or(rest);
    let (login, query) = rest.split_once('?').unwrap_or((rest, ""));
    let add = match query {
        "" => false,
        "add" => true,
        _ => {
            return Some(Err(tr!(
                "nieznane polecenie „{name}” w adresie",
                name = query
            )));
        }
    };
    Some(p.check_login(login).map(|login| NetUri {
        plugin: id.clone(),
        jid: format!("{login}@{}", p.domain),
        add,
    }))
}

/// Adres do otwarcia w programie: `xmpp:` albo adres sieci z wtyczki.
fn is_address(app: &AppHandle, text: &str) -> bool {
    is_uri(text) || parse_net_uri(text, &net_schemes(app)).is_some()
}

/// Argumenty uruchomienia (także drugiego – przekazane przez pierwsze okno): adres `xmpp:`
/// albo paczka dodatku `.hjk`. Pozostałe argumenty są pomijane.
/// Ścieżki względne liczą się od `cwd` – katalogu uruchomienia, przy drugim uruchomieniu innego niż nasz.
pub fn handle_args(app: &AppHandle, args: impl IntoIterator<Item = OsString>, cwd: &Path) {
    for arg in args {
        let text = arg.to_string_lossy().into_owned();
        if is_address(app, &text) {
            open_or_wait(app, &text);
            continue;
        }
        let path = file_arg(arg, cwd);
        if crate::addons::is_package_path(&path) {
            // Okno instalatora – po starcie pętli zdarzeń (utworzone w `setup` zostaje puste).
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                crate::addons::open_package_file(&app, &path);
            });
        }
    }
}

/// Plik z argumentu: ścieżka albo adres `file:` (menedżery plików, `%U` w pliku `.desktop`).
fn file_arg(arg: OsString, cwd: &Path) -> PathBuf {
    if let Some(path) = arg
        .to_str()
        .filter(|a| a.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("file:")))
        .and_then(|a| tauri::Url::parse(a).ok())
        .and_then(|u| u.to_file_path().ok())
    {
        return path;
    }
    cwd.join(arg)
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
        files: Vec::new(),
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

/// Udostępnienie z innej aplikacji (`share.rs`) do rozmowy: tekst do pola pisania (dopisany), pliki do
/// wysyłki w oknie rozmowy. Konto i adres – sprawdzone przez wołającego.
pub(crate) fn share_to_chat(
    app: &AppHandle,
    account: u32,
    jid: &str,
    body: String,
    files: Vec<crate::files::Staged>,
) {
    *lock(&app.state::<Links>().prefill) = Some(Prefill {
        account,
        jid: jid.to_owned(),
        body,
        append: true,
        files,
    });
    let app = app.clone();
    let jid = jid.to_owned();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = crate::net::chat_open(app.clone(), account, jid).await {
            notice(&app, e);
        }
        let _ = crate::platform::emit_to(&app, "chat", "chat-prefill", ());
    });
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
        Err(Wait) => notice(app, tr!("Połącz się z serwerem, żeby otworzyć adres xmpp:")),
        Err(Failed(e)) => notice(
            app,
            tr!("Nie można otworzyć adresu xmpp: {error}", error = e),
        ),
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
        notice(
            app,
            tr!("Nie można otworzyć adresu xmpp: {error}", error = e),
        );
    }
}

pub(crate) fn notice(app: &AppHandle, text: String) {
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

/// Adres sieci z wtyczki: rozmowa na pierwszym połączonym koncie tej sieci albo okno dodawania
/// kontaktu (konto tej sieci).
fn open_net(app: &AppHandle, u: NetUri) -> Result<(), OpenError> {
    let accounts = app.state::<AppState>().accounts();
    let mine: Vec<u32> = accounts
        .iter()
        .filter(|a| a.protocol.as_deref() == Some(u.plugin.as_str()))
        .map(|a| a.id)
        .collect();
    if mine.is_empty() {
        return Err(Failed(tr!("nie masz konta w tej sieci")));
    }
    let online = {
        let net = app.state::<Net>();
        let model = net.model();
        mine.iter().copied().find(|id| {
            matches!(
                model.conn.get(&AccountId(*id)),
                Some(ConnState::Online { .. })
            )
        })
    };
    if u.add {
        let account = online.unwrap_or(mine[0]);
        let _ = app.emit_to(
            "main",
            "plugin-add-contact",
            serde_json::json!({ "account": account, "jid": u.jid }),
        );
        return Ok(());
    }
    let account = online.ok_or(Wait)?;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = crate::net::chat_open(app.clone(), account, u.jid).await {
            notice(&app, e);
        }
    });
    Ok(())
}

fn open(app: &AppHandle, text: &str) -> Result<(), OpenError> {
    if !is_uri(text)
        && let Some(net) = parse_net_uri(text, &net_schemes(app))
    {
        return open_net(app, net.map_err(Failed)?);
    }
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
                if let Err(e) =
                    crate::net::open_vcard(app.clone(), account.0, Some(u.jid), None).await
                {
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
                files: Vec::new(),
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

/// Odnośnik `xmpp:` albo adres sieci z wtyczki kliknięty w oknie programu.
#[tauri::command]
pub fn uri_open(app: AppHandle, uri: String) -> Result<(), String> {
    if uri.chars().count() > uri::MAX_URI || !is_address(&app, &uri) {
        return Err(tr!("Nieprawidłowy adres"));
    }
    match open(&app, &uri) {
        Ok(()) => Ok(()),
        Err(Wait) => Err(tr!("Połącz się z serwerem, żeby otworzyć adres xmpp:")),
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
    addresses: bool,
    /// Program otwiera paczki dodatków `.hjk`.
    packages: bool,
}

/// Rodzaj powiązania zmieniany w Ustawieniach.
#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssociationKind {
    Addresses,
    Packages,
}

/// Stan powiązań (Ustawienia → Powiązania). Poza wątkiem okna – na Linuksie pyta `xdg-mime`.
#[tauri::command(async)]
pub fn associations(app: AppHandle) -> Associations {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    let addresses = {
        use tauri_plugin_deep_link::DeepLinkExt;
        app.deep_link().is_registered(SCHEME).unwrap_or(false)
    };
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let addresses = {
        let _ = app;
        false
    };
    Associations {
        supported: crate::filetype::SUPPORTED,
        addresses,
        packages: crate::filetype::registered(),
    }
}

/// Ustawia albo zdejmuje program jako obsługę adresów `xmpp:` albo paczek `.hjk` (tylko na życzenie
/// użytkownika – zmienia ustawienia systemu: Windows – rejestr użytkownika, Linux – plik `.desktop`).
#[tauri::command(async)]
pub fn associations_set(
    app: AppHandle,
    kind: AssociationKind,
    register: bool,
) -> Result<Associations, String> {
    match kind {
        AssociationKind::Addresses => set_addresses(&app, register)?,
        AssociationKind::Packages => crate::filetype::set(register).map_err(|e| {
            tr!(
                "Nie udało się zmienić powiązania {scheme}: {error}",
                scheme = ".hjk",
                error = e
            )
        })?,
    }
    Ok(associations(app))
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn set_addresses(app: &AppHandle, register: bool) -> Result<(), String> {
    use tauri_plugin_deep_link::DeepLinkExt;
    let dl = app.deep_link();
    // Schemat xmpp: i schematy sieci z wtyczek (`protocol.uri`, API 3).
    let nets: Vec<String> = net_schemes(app)
        .into_iter()
        .filter_map(|(_, p)| p.uri)
        .collect();
    for scheme in std::iter::once(SCHEME).chain(nets.iter().map(String::as_str)) {
        if register {
            dl.register(scheme)
        } else {
            dl.unregister(scheme)
        }
        .map_err(|e| {
            tr!(
                "Nie udało się zmienić powiązania {scheme}: {error}",
                scheme = scheme,
                error = e
            )
        })?;
    }
    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn set_addresses(_app: &AppHandle, _register: bool) -> Result<(), String> {
    Err(tr!(
        "Na tym systemie powiązanie ustawia instalator programu"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_argument_may_be_a_file_address_or_a_relative_path() {
        let cwd = Path::new("/home/ola");
        let f = |a: &str| file_arg(a.into(), cwd);
        #[cfg(unix)]
        assert_eq!(
            f("file:///home/ola/Sk%C3%B3rka%20A.hjk"),
            Path::new("/home/ola/Skórka A.hjk")
        );
        assert_eq!(f("paczka.hjk"), cwd.join("paczka.hjk"));
        assert_eq!(f("/tmp/a.hjk"), Path::new("/tmp/a.hjk"));
        // Plik z innego komputera nie jest plikiem na dysku.
        #[cfg(unix)]
        assert!(!f("file://serwer/a.hjk").exists());
    }

    #[test]
    fn only_xmpp_arguments_are_addresses() {
        assert!(is_uri("xmpp:ola@hejka.test"));
        assert!(is_uri("XMPP:ola@hejka.test?join"));
        assert!(!is_uri("xmp"));
        assert!(!is_uri("/home/ola/paczka.hjk"));
        assert!(!is_uri("https://example.org"));
    }

    fn gg() -> Vec<(String, hejka_theme::plugin::Protocol)> {
        let p = hejka_theme::plugin::Protocol {
            name: "GG".into(),
            domain: "gg".into(),
            login: hejka_theme::plugin::Login {
                label: "Numer GG".into(),
                digits: true,
                max: 10,
                email: false,
            },
            network: Vec::new(),
            lan: Vec::new(),
            conversation: Vec::new(),
            suggest: Vec::new(),
            icons: Default::default(),
            links: Default::default(),
            invisible: false,
            directory: false,
            limits: Default::default(),
            features: Vec::new(),
            uri: Some("gg".into()),
            copy_login: true,
            states: Vec::new(),
            menu: Vec::new(),
            voice: None,
            group_calls: 0,
            impexp: Default::default(),
            account_windows: Vec::new(),
            chat_state: Vec::new(),
            password: Default::default(),
            api: 3,
        };
        vec![("gg-plugin".into(), p)]
    }

    #[test]
    fn network_addresses_from_plugins() {
        let nets = gg();
        let chat = parse_net_uri("gg:012345", &nets).unwrap().unwrap();
        assert_eq!(
            chat,
            NetUri {
                plugin: "gg-plugin".into(),
                jid: "12345@gg".into(),
                add: false
            }
        );
        assert!(parse_net_uri("GG://777?add", &nets).unwrap().unwrap().add);
        // Login spoza reguł sieci i nieznane polecenie – błąd; obcy schemat – nie adres sieci.
        assert!(parse_net_uri("gg:ola", &nets).unwrap().is_err());
        assert!(parse_net_uri("gg:777?usun", &nets).unwrap().is_err());
        assert!(parse_net_uri("gg:", &nets).unwrap().is_err());
        assert!(parse_net_uri("xmpp:ola@hejka.test", &nets).is_none());
        assert!(parse_net_uri("tekst bez schematu", &nets).is_none());
        let long = format!("gg:{}", "1".repeat(uri::MAX_URI));
        assert!(parse_net_uri(&long, &nets).unwrap().is_err());
    }
}
