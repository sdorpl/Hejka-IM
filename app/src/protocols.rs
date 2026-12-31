//! Sieci z wtyczek protokołowych (WASM): lista sieci dla okna konta, sprawdzanie konta
//! i uruchamianie sesji konta w wykonawcy wtyczek (`hejka-wasm`). Sesja daje te same
//! zdarzenia co połączenie XMPP, więc reszta programu (`net.rs`) obsługuje ją bez zmian.
//!
//! Wtyczka musi być zainstalowana i włączona, a program nie może być w trybie awaryjnym
//! (`--bez-wtyczek`). Adresy z opisu wtyczki są dozwolone tylko z zatwierdzonym uprawnieniem
//! `network`; serwer wpisany przez użytkownika w koncie – zawsze.

use std::collections::BTreeMap;
use std::sync::Arc;

use hejka_core::account::{Account, AccountDraft, Secret};
use hejka_theme::plugin::{Login, PasswordUse, Permission, Protocol};
use hejka_wasm::session::Events;
use hejka_wasm::{Allow, Limits};
use hejka_xmpp::Handle;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::plugins::{Plugins, RunState};

/// Sieć dla okna konta.
#[derive(Debug, Clone, Serialize)]
pub struct ProtocolView {
    /// Identyfikator wtyczki (pole `protocol` konta).
    pub id: String,
    pub name: String,
    pub domain: String,
    pub login: Login,
    /// Wtyczka włączona (konto wyłączonej wtyczki się nie połączy).
    pub enabled: bool,
    /// Ikony stanów sieci: stan → adres `data:` (sprawdzony obrazek z paczki).
    pub icons: BTreeMap<String, String>,
    /// Strony sieci, które program umie otworzyć (`register`, `password`, `account`).
    pub links: Vec<String>,
    /// Sieć ma stan „Niewidoczny” (menu konta).
    pub invisible: bool,
    /// Funkcje sieci (`protocol.features`, API 3), np. `rooms` – polecenie „Konferencja…”.
    pub features: Vec<String>,
    /// Najwięcej osób w rozmowie grupowej (`group_calls`, od 0.9.29); 0 – sieć ich nie ma.
    pub group_calls: u8,
    /// Wersja API wtyczki (menu: czego sieć API 1–2 nie ma bez wpisu w `features`).
    pub api: u32,
    /// Schemat odnośników sieci (`protocol.uri`, API 3), np. `gg` – `gg:12345`.
    pub uri: Option<String>,
    /// „Kopiuj → Identyfikator” kopiuje sam login, bez domeny sieci (`protocol.copy`).
    pub copy_login: bool,
    /// Stany sieci (`protocol.states`, API 3); pusta lista – wszystkie stany programu.
    pub states: Vec<String>,
    /// Ustawienia wtyczki zaznaczane w menu ikony sieci (`protocol.menu`, API 3).
    pub menu: Vec<MenuToggle>,
    /// Zdolności rozmów (`protocol.conversation`, od 0.9.5) – co okno pokazuje z drzewa kanałów.
    pub conversation: Vec<String>,
    /// Znaki podpowiedzi pola pisania (`protocol.suggest`, od 0.9.8).
    pub suggest: Vec<String>,
    /// Okna konta wtyczki zamiast okien programu (`account.windows`, od 0.9.30).
    pub account_windows: Vec<String>,
    /// Stany rozmów wspólne z siecią (sekcja `chat_state`, od 0.9.34): `hide`, `mute`, `pin`, `archive`.
    pub chat_state: Vec<String>,
    /// Hasło konta (`password`, od 0.9.36): `required`, `optional` albo `none`.
    pub password: PasswordUse,
}

/// Ustawienie tak/nie wtyczki w menu ikony sieci (wzór: „Tylko dla znajomych” w menu stanów GG).
#[derive(Debug, Clone, Serialize)]
pub struct MenuToggle {
    pub id: String,
    pub label: String,
    pub on: bool,
}

/// Sieci zainstalowanych wtyczek protokołowych (okno konta: „Sieć”).
#[tauri::command]
pub fn protocol_list(app: AppHandle, plugins: State<'_, Plugins>) -> Vec<ProtocolView> {
    plugins
        .protocols()
        .into_iter()
        .map(|(id, enabled, p)| ProtocolView {
            icons: plugins.protocol_icons(&app, &id),
            menu: plugins
                .protocol_menu(&id)
                .into_iter()
                .map(|(id, label, on)| MenuToggle { id, label, on })
                .collect(),
            states: p.states,
            links: p.links.into_keys().collect(),
            invisible: p.invisible,
            features: p.features,
            group_calls: p.group_calls,
            conversation: p.conversation,
            suggest: p.suggest,
            account_windows: p.account_windows,
            chat_state: p.chat_state,
            password: p.password,
            api: p.api,
            uri: p.uri,
            copy_login: p.copy_login,
            id,
            name: p.name,
            domain: p.domain,
            login: p.login,
            enabled,
        })
        .collect()
}

/// Najdłuższa wiadomość w sieci konta (`protocol.limits.message`, API 3): nazwa sieci i limit
/// w znakach; konto Jabber albo sieć bez limitu – `None`.
pub fn message_limit(
    app: &AppHandle,
    account: hejka_core::account::AccountId,
) -> Option<(String, usize)> {
    let plugin = app
        .state::<crate::state::AppState>()
        .accounts()
        .into_iter()
        .find(|a| a.id == account.0)?
        .protocol?;
    let (_, _, p) = app
        .state::<Plugins>()
        .protocols()
        .into_iter()
        .find(|(id, _, _)| *id == plugin)?;
    Some((p.name, p.limits.message?))
}

/// Wiadomość mieści się w limicie sieci (znaki); `Err` – komunikat dla okna rozmowy. Naklejka idzie
/// do sieci jako identyfikator, nie treść – jej znacznik nie liczy się do limitu.
pub fn check_message_limit(body: &str, limit: Option<(String, usize)>) -> Result<(), String> {
    match limit {
        Some(_) if hejka_core::sticker::only(body).is_some() => Ok(()),
        Some((name, max)) if body.chars().count() > max => Err(tr!(
            "Wiadomość jest za długa – sieć {name} przyjmuje najwyżej {max} znaków (jest {count})",
            name = name,
            max = max,
            count = body.chars().count()
        )),
        _ => Ok(()),
    }
}

/// Sieć wtyczki konta `account` (identyfikator wtyczki i opis) albo `None` – konto Jabber.
pub(crate) fn protocol_of(app: &AppHandle, account: u32) -> Option<(String, Protocol)> {
    let plugin = app
        .state::<crate::state::AppState>()
        .accounts()
        .into_iter()
        .find(|a| a.id == account)?
        .protocol?;
    app.state::<Plugins>()
        .protocols()
        .into_iter()
        .find(|(id, _, _)| *id == plugin)
        .map(|(id, _, p)| (id, p))
}

/// Czy sieć konta uzgadnia stan rozmów `state` (sekcja `chat_state`, od 0.9.34); Jabber – nie.
pub fn shares(app: &AppHandle, account: u32, state: &str) -> bool {
    protocol_of(app, account).is_some_and(|(_, p)| p.chat_state.iter().any(|s| s == state))
}

/// Hasło do połączenia konta: zapamiętane albo – gdy sieć go nie wymaga (`password`, od 0.9.36) – puste.
/// Magazyn haseł nieodczytany: bez hasła łączą się tylko sieci, które haseł nie znają.
pub(crate) fn login_password(
    app: &AppHandle,
    account: u32,
    saved: Option<Secret>,
) -> Option<Secret> {
    if saved.is_some() {
        return saved;
    }
    let (_, p) = protocol_of(app, account)?;
    let readable = app.state::<crate::state::AppState>().secrets_readable();
    may_skip_password(p.password, readable).then(Secret::default)
}

fn may_skip_password(rule: PasswordUse, secrets_readable: bool) -> bool {
    match rule {
        PasswordUse::Required => false,
        PasswordUse::Optional => secrets_readable,
        PasswordUse::None => true,
    }
}

/// Czy sieć konta działa w sieci lokalnej (`protocol.lan`, np. EmLan); Jabber – nie.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn uses_lan(app: &AppHandle, account: u32) -> bool {
    protocol_of(app, account).is_some_and(|(_, p)| !p.lan.is_empty())
}

/// Znaki podpowiedzi pola pisania sieci konta (`protocol.suggest`, od 0.9.8); Jabber – pusta.
pub fn suggest_of(app: &AppHandle, account: u32) -> Vec<String> {
    protocol_of(app, account)
        .map(|(_, p)| p.suggest)
        .unwrap_or_default()
}

/// Funkcje sieci konta (`protocol.features`) albo `None` – konto Jabber (także konto wtyczki, której
/// już nie ma – wtedy pusta lista).
pub fn features_of(app: &AppHandle, account: u32) -> Option<Vec<String>> {
    let acc = app
        .state::<crate::state::AppState>()
        .accounts()
        .into_iter()
        .find(|a| a.id == account)?;
    acc.protocol.as_ref()?;
    Some(
        protocol_of(app, account)
            .map(|(_, p)| p.features)
            .unwrap_or_default(),
    )
}

/// Adresy uczestników nowej konferencji z okna: kontakty sieci konta, bez powtórzeń, do
/// [`hejka_wasm::session::MAX_PARTICIPANTS`]. Sesja wtyczki sprawdza je jeszcze raz.
fn room_participants(domain: &str, jids: &[String]) -> Result<Vec<String>, String> {
    if jids.is_empty() || jids.len() > hejka_wasm::session::MAX_PARTICIPANTS {
        return Err(tr!(
            "Konferencja: od 1 do {max} uczestników",
            max = hejka_wasm::session::MAX_PARTICIPANTS
        ));
    }
    let mut out: Vec<String> = Vec::new();
    for j in jids {
        let bare = crate::net::bare_jid(j)?;
        let ok = bare
            .rsplit_once('@')
            .is_some_and(|(l, d)| d == domain && hejka_wasm::session::valid_id(l));
        if !ok {
            return Err(tr!("{jid} nie jest kontaktem tej sieci", jid = bare));
        }
        if !out.contains(&bare) {
            out.push(bare);
        }
    }
    Ok(out)
}

/// Nowa konferencja sieci wtyczki z wybranymi kontaktami (menu kontaktu i kilku kontaktów).
/// Adres pokoju nadaje sieć – okno pokoju otwiera się, gdy sesja do niego wejdzie.
#[tauri::command]
pub fn protocol_room_create(app: AppHandle, account: u32, jids: Vec<String>) -> Result<(), String> {
    let (_, p) = protocol_of(&app, account)
        .ok_or_else(|| tr!("To konto nie jest kontem sieci z wtyczki"))?;
    if !p.has("rooms") {
        return Err(tr!("Sieć {name} nie ma konferencji", name = p.name));
    }
    let participants = room_participants(&p.domain, &jids)?;
    let net = app.state::<crate::net::Net>();
    crate::rooms::wish_plugin_room(&net, account);
    net.send(
        hejka_core::account::AccountId(account),
        hejka_xmpp::Command::Plugin {
            name: "room-create".into(),
            data: serde_json::json!({ "participants": participants }),
        },
    )
}

/// Plakietka „Dodaj kontakt” w oknie rozmowy z rozmówcą spoza listy: sieć z funkcją `invite`
/// (np. GG) dodaje go i wysyła zaproszenie (wynik `true`), inne konta – okno „Dodaj kontakt”
/// z wpisanym adresem (`false`; użytkownik zatwierdza je sam).
#[tauri::command]
pub fn chat_add_contact(
    app: AppHandle,
    account: u32,
    jid: String,
    name: String,
) -> Result<bool, String> {
    let id = crate::net::account_id(&app.state::<crate::state::AppState>(), account)?;
    let jid = crate::net::bare_jid(&jid)?;
    if let Some((_, p)) = protocol_of(&app, account)
        && p.has("invite")
    {
        if !jid.ends_with(&format!("@{}", p.domain)) {
            return Err(tr!("To nie jest kontakt sieci {name}", name = p.name));
        }
        // Nagłówek rozmowy z obcym to często sam adres – nazwą zostaje identyfikator bez domeny.
        let name = if name.trim() == jid || name.trim().is_empty() {
            jid.split('@').next().unwrap_or(&jid).to_owned()
        } else {
            hejka_core::contact::clean_text(&name, 64)
        };
        app.state::<crate::net::Net>().send(
            id,
            hejka_xmpp::Command::Plugin {
                name: "contact-invite".into(),
                data: serde_json::json!({ "jid": jid, "name": name }),
            },
        )?;
        return Ok(true);
    }
    if let Some(w) = app.get_webview_window("main") {
        crate::platform::bring_to_front(&w);
    }
    let _ = app.emit_to(
        "main",
        "plugin-add-contact",
        serde_json::json!({ "account": account, "jid": jid }),
    );
    Ok(false)
}

/// Dodanie kontaktu z zaproszeniem (okno „Dodaj kontakt”, pole „Wyślij zaproszenie”) – sesja
/// wtyczki zamienia je na `contact-add` z `invite: true`.
pub fn add_with_invite(
    jid: String,
    name: Option<String>,
    groups: Vec<String>,
) -> hejka_xmpp::Command {
    hejka_xmpp::Command::Plugin {
        name: "contact-add".into(),
        data: serde_json::json!({ "jid": jid, "name": name, "groups": groups, "invite": true }),
    }
}

/// Odpowiedź na zaproszenie do konferencji sieci wtyczki: zgoda – wejście do pokoju (okno pokoju),
/// odmowa – wtyczka dostaje `room-invite-reply` z `accept: false`.
#[tauri::command]
pub fn protocol_room_answer(
    app: AppHandle,
    account: u32,
    room: String,
    accept: bool,
) -> Result<(), String> {
    let (_, p) = protocol_of(&app, account)
        .ok_or_else(|| tr!("To konto nie jest kontem sieci z wtyczki"))?;
    let room = crate::net::bare_jid(&room)?;
    if room
        .rsplit_once('@')
        .is_none_or(|(_, d)| d != format!("rooms.{}", p.domain))
    {
        return Err(tr!("To nie jest konferencja sieci tego konta"));
    }
    let net = app.state::<crate::net::Net>();
    let account_id = hejka_core::account::AccountId(account);
    if !accept {
        return net.send(
            account_id,
            hejka_xmpp::Command::Plugin {
                name: "room-decline".into(),
                data: serde_json::json!({ "room": room }),
            },
        );
    }
    crate::rooms::wish_join(&net, account, &room);
    let nick = app
        .state::<crate::state::AppState>()
        .accounts()
        .into_iter()
        .find(|a| a.id == account)
        .and_then(|a| a.jid.split('@').next().map(str::to_owned))
        .unwrap_or_default();
    net.send(
        account_id,
        hejka_xmpp::Command::JoinRoom {
            room,
            nick,
            password: None,
            history: false,
        },
    )
}

/// Konto sieci z wtyczki, która ma stan „Niewidoczny” (`protocol.invisible`, API 2).
pub fn has_invisible(app: &AppHandle, account: hejka_core::account::AccountId) -> bool {
    let Some(plugin) = app
        .state::<crate::state::AppState>()
        .account_with_password(account)
        .and_then(|(a, _)| a.protocol)
    else {
        return false;
    };
    app.state::<Plugins>()
        .protocols()
        .into_iter()
        .any(|(id, _, p)| id == plugin && p.invisible)
}

/// Otwiera w przeglądarce stronę sieci z opisu wtyczki (rejestracja, przypomnienie hasła,
/// konto). Adres bierze rdzeń z opisu – okno podaje tylko rodzaj strony.
#[tauri::command]
pub fn protocol_link_open(
    app: AppHandle,
    plugins: State<'_, Plugins>,
    id: String,
    kind: String,
) -> Result<(), String> {
    let url = link_of(&plugins.protocols(), &id, &kind)?;
    crate::services::open_url(app, url)
}

/// Adres strony `kind` sieci wtyczki `id`.
fn link_of(protocols: &[(String, bool, Protocol)], id: &str, kind: &str) -> Result<String, String> {
    let (_, _, p) = protocols
        .iter()
        .find(|(pid, _, _)| pid == id)
        .ok_or_else(|| tr!("Nie ma zainstalowanej wtyczki tej sieci"))?;
    p.links
        .get(kind)
        .cloned()
        .ok_or_else(|| tr!("Sieć {name} nie podaje tej strony", name = p.name))
}

/// Szkic konta z okna: dla sieci z wtyczki pole `jid` to identyfikator w tej sieci
/// (np. numer GG) – sprawdzany według opisu wtyczki i zamieniany na `numer@domena`.
pub fn prepare_draft(app: &AppHandle, mut draft: AccountDraft) -> Result<AccountDraft, String> {
    let Some(id) = draft.protocol.clone().filter(|p| !p.is_empty()) else {
        draft.protocol = None;
        return Ok(draft);
    };
    let proto = app
        .state::<Plugins>()
        .protocols()
        .into_iter()
        .find(|(pid, _, _)| *pid == id)
        .map(|(_, _, p)| p)
        .ok_or_else(|| tr!("Nie ma zainstalowanej wtyczki tej sieci"))?;
    let raw = draft.jid.trim();
    let login = match raw.rsplit_once('@') {
        Some((l, d)) if d.eq_ignore_ascii_case(&proto.domain) => l,
        // Login jak e-mail – sam ma „@”.
        Some(_) if proto.login.email => raw,
        Some(_) => {
            return Err(tr!(
                "{login}: podaj sam identyfikator",
                login = proto.login.label
            ));
        }
        None => raw,
    };
    draft.jid = format!("{}@{}", proto.check_login(login)?, proto.domain);
    if draft.host.as_deref().is_some_and(|h| !h.trim().is_empty()) && draft.port.is_none() {
        return Err(tr!("Podaj port serwera"));
    }
    Ok(draft)
}

/// Plik magazynu sesji konta sieci wtyczki (`store-*`, API 3): `plugin-store/<konto>/<wtyczka>.json`
/// w katalogu danych; znika razem z kontem ([`remove_account_store`]).
pub fn store_path(app: &AppHandle, account: u32, plugin: &str) -> std::path::PathBuf {
    store_dir(app, account).join(format!("{plugin}.json"))
}

fn store_dir(app: &AppHandle, account: u32) -> std::path::PathBuf {
    app.state::<crate::state::AppState>()
        .data_path("plugin-store")
        .join(account.to_string())
}

/// Usuwa magazyny sesji wtyczek usuniętego konta.
pub fn remove_account_store(app: &AppHandle, account: u32) {
    let _ = std::fs::remove_dir_all(store_dir(app, account));
}

/// Kompiluje na zapas moduł wtyczki sieci `id` (długie – nie w wątku okien). Błąd zgłosi [`spawn`].
pub fn prepare(app: &AppHandle, id: &str) {
    if let Ok(start) = app.state::<Plugins>().protocol_start(id) {
        hejka_wasm::prepare(&start.module, Limits::default());
    }
}

/// Włączona sieć z wtyczki `id`.
pub fn enabled_protocol(app: &AppHandle, id: &str) -> Result<Protocol, String> {
    app.state::<Plugins>()
        .protocols()
        .into_iter()
        .find(|(pid, enabled, _)| pid == id && *enabled)
        .map(|(_, _, p)| p)
        .ok_or_else(|| tr!("Wtyczka tej sieci jest wyłączona albo nie jest zainstalowana"))
}

/// Login konta tak, jak zna go sieć (bez domeny programu); `None` – adres z innej sieci.
pub fn login_of(p: &Protocol, acc: &Account) -> Option<String> {
    let login = acc.jid.strip_suffix(&format!("@{}", p.domain))?;
    Some(if p.login.email {
        hejka_theme::plugin::account_login(login)
    } else {
        login.to_owned()
    })
}

/// Uruchamia sesję konta sieci z wtyczki. Błąd – tekst dla użytkownika.
pub fn spawn(app: &AppHandle, acc: &Account, password: Secret) -> Result<(Handle, Events), String> {
    let id = acc
        .protocol
        .as_deref()
        .ok_or_else(|| tr!("To konto nie jest kontem sieci z wtyczki"))?;
    let store = store_path(app, acc.id.0, id);
    spawn_session(app, id, acc.id.0, Some(acc), password, store, None)
}

/// Uruchamia sesję konfiguracji (okno konta wtyczki, [`crate::account_windows`]) o numerze `session`.
pub fn spawn_setup(
    app: &AppHandle,
    id: &str,
    session: u32,
    acc: Option<&Account>,
    store: std::path::PathBuf,
    setup: serde_json::Value,
) -> Result<(Handle, Events), String> {
    spawn_session(app, id, session, acc, Secret::default(), store, Some(setup))
}

fn spawn_session(
    app: &AppHandle,
    id: &str,
    session: u32,
    acc: Option<&Account>,
    password: Secret,
    store: std::path::PathBuf,
    setup: Option<serde_json::Value>,
) -> Result<(Handle, Events), String> {
    let plugins = app.state::<Plugins>();
    let start = plugins.protocol_start(id)?;
    let version = start.version.clone();
    let login = match acc {
        Some(a) => login_of(&start.protocol, a).ok_or_else(|| {
            tr!(
                "Adres konta nie należy do sieci {name}",
                name = start.protocol.name
            )
        })?,
        None => String::new(),
    };
    let Protocol {
        name,
        domain,
        network,
        login: login_field,
        directory,
        limits,
        features,
        lan,
        conversation,
        group_calls,
        chat_state,
        ..
    } = start.protocol;
    let allow = if start.granted.contains(&Permission::Network) {
        network
            .iter()
            .map(|t| Allow {
                host: t.host.clone(),
                port: t.port,
                plain: t.plain,
            })
            .collect()
    } else {
        Vec::new()
    };
    let host: Arc<dyn hejka_wasm::PluginHost> = Arc::new(crate::plugins::ProtocolHost {
        app: app.clone(),
        id: id.to_owned(),
        granted: start.granted.clone(),
        account: session,
    });
    let cfg = hejka_wasm::Config {
        plugin: id.to_owned(),
        ui: crate::plugins::view_ui(&app.state::<crate::addons::Addons>().lib, id),
        name: name.clone(),
        version: start.version,
        module: Arc::new(start.module),
        domain,
        login,
        password,
        server: acc
            .and_then(|a| Some((a.host.clone()?, a.port.unwrap_or(0))))
            .filter(|(_, port)| *port != 0),
        allow,
        network: crate::services::network(app),
        settings: serde_json::Value::Object(start.settings),
        limits: Limits::default().with_http(start.http_max.unwrap_or(0) as usize),
        api: u64::from(start.api),
        http: start.http,
        http_plain: start.http_plain,
        directory: directory.then_some(login_field.label),
        host: Some(host),
        description_limit: limits.description,
        features,
        // Sieć lokalna – jak lista serwerów, tylko z uprawnieniem `network`.
        lan: if start.granted.contains(&Permission::Network) {
            lan
        } else {
            Vec::new()
        },
        conversation,
        http_test: test_plugin_http(),
        headers: start.headers,
        group_calls,
        chat_state,
        texts: start.texts,
        // Magazyn sesji konta (`store`, API 3, od 0.9.4) – osobny plik na konto i wtyczkę.
        store: Some(store),
        setup,
    };
    let rt = tauri::async_runtime::handle();
    let _enter = rt.inner().enter();
    match hejka_wasm::session::spawn(cfg) {
        Ok(x) => {
            plugins.set_runtime(id, RunState::Running, "");
            hejka_core::plugin_log::push(id, &format!("sesja uruchomiona, wersja {version}"));
            Ok(x)
        }
        Err(e) => {
            plugins.set_runtime(id, RunState::Error, &e.to_string());
            hejka_core::plugin_log::push(id, &format!("sesja nie ruszyła: {e}"));
            Err(tr!("Wtyczka „{name}”: {error}", name = name, error = e))
        }
    }
}

/// Tylko test okna (`tools/screenshots.sh`, scenariusz `gg`): `HEJKA_TEST_PLUGIN_HTTP=127.0.0.1:<port>`
/// kieruje żądania HTTP wtyczek (sieci i – od 0.9.28 – JS) zwykłym TCP do serwera testowego usług (np.
/// losowanie i awatary GG z `hejka-gg-testserver`) – po tych samych sprawdzeniach adresu i hosta.
/// Działa wyłącznie z osobnym katalogiem danych (`HEJKA_DATA_DIR`) i adresem pętli zwrotnej; na
/// Androidzie nigdy.
pub const TEST_PLUGIN_HTTP_ENV: &str = "HEJKA_TEST_PLUGIN_HTTP";

fn test_plugin_http_from(
    addr: Option<&std::ffi::OsStr>,
    data_dir: Option<&std::ffi::OsStr>,
) -> Option<std::net::SocketAddr> {
    let a: std::net::SocketAddr = addr?.to_str()?.trim().parse().ok()?;
    (data_dir.is_some_and(|d| !d.is_empty()) && a.ip().is_loopback() && a.port() != 0).then_some(a)
}

pub(crate) fn test_plugin_http() -> Option<std::net::SocketAddr> {
    if cfg!(mobile) {
        return None;
    }
    static ADDR: std::sync::OnceLock<Option<std::net::SocketAddr>> = std::sync::OnceLock::new();
    *ADDR.get_or_init(|| {
        let a = test_plugin_http_from(
            std::env::var_os(TEST_PLUGIN_HTTP_ENV).as_deref(),
            std::env::var_os(crate::DATA_DIR_ENV).as_deref(),
        );
        if let Some(a) = a {
            eprintln!("Test okna: HTTP wtyczek protokołowych do {a}");
        }
        a
    })
}

// ---------------------------------------------------------------- okna wtyczek (API 3)

/// Właściciel okna albo widoku wtyczki: konto sieci (sesja wtyczki WASM) albo – od 0.9.20 – sama
/// wtyczka (skrypt JS z uprawnieniem `ui.windows`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    Account(u32),
    Plugin(String),
}

impl Owner {
    /// Z argumentów okna: `account` albo `addon` (identyfikator dodatku).
    fn from_window(account: Option<u32>, addon: Option<String>) -> Result<Self, String> {
        match (account, addon) {
            (Some(a), None) => Ok(Self::Account(a)),
            (None, Some(id)) if hejka_core::settings::is_valid_addon_id(&id) => {
                Ok(Self::Plugin(id))
            }
            _ => Err(tr!("Nieprawidłowe okno wtyczki")),
        }
    }

    fn account(&self) -> Option<u32> {
        match self {
            Self::Account(a) => Some(*a),
            Self::Plugin(_) => None,
        }
    }

    fn addon(&self) -> Option<String> {
        match self {
            Self::Account(_) => None,
            Self::Plugin(id) => Some(id.clone()),
        }
    }

    /// Adres konta do pokazania w oknie (wtyczka bez konta – pusty).
    fn jid(&self, accounts: &[crate::state::AccountView]) -> String {
        self.account()
            .and_then(|id| accounts.iter().find(|a| a.id == id))
            .map(|a| a.jid.clone())
            .unwrap_or_default()
    }

    /// Zdarzenie okna do właściciela: sesja konta (także w trakcie łączenia) albo skrypt wtyczki.
    fn send(&self, app: &AppHandle, name: &str, data: serde_json::Value) -> Result<(), String> {
        match self {
            // Sesja konfiguracji (okno konta wtyczki) – nie jest połączeniem konta.
            Self::Account(a) if *a >= crate::account_windows::SETUP_BASE => {
                crate::account_windows::send(
                    app,
                    *a,
                    hejka_xmpp::Command::Plugin {
                        name: name.into(),
                        data,
                    },
                )
            }
            Self::Account(a) => app.state::<crate::net::Net>().send_session(
                hejka_core::account::AccountId(*a),
                hejka_xmpp::Command::Plugin {
                    name: name.into(),
                    data,
                },
            ),
            Self::Plugin(id) => {
                crate::plugins::window_event(app, id, name, &data);
                Ok(())
            }
        }
    }
}

/// Najwięcej okien wtyczek czekających naraz (po jednym na konto albo wtyczkę bez konta).
const MAX_DIALOGS: usize = 16;
/// Okno wtyczki – rozmiar na komputerze.
const DIALOG_SIZE: (f64, f64) = (460.0, 400.0);

/// Okna wtyczek czekające na odpowiedź: właściciel → (nazwa wtyczki, dane okna
/// sprawdzone w `hejka-wasm`). Okno programu pokazuje pierwsze; po odpowiedzi – następne.
#[derive(Default)]
pub struct Dialogs(
    std::sync::Mutex<Vec<(Owner, String, serde_json::Value)>>,
    /// Okno pokazane w oknie programu (właściciel, `request`) – zamknięcie okna to jego „Anuluj”.
    std::sync::Mutex<Option<(Owner, u64)>>,
    /// Okno programu zamyka sam program (wtyczka zamknęła ostatnie okno, `dialog-close`) – jego
    /// zamknięcie nie jest „Anuluj”. Bez tego nowe okno wtyczki, które przyszło, zanim okno
    /// programu się zamknęło (np. „Zaloguj się ponownie…” przy otwartym oknie logowania), dostawało
    /// „Anuluj”, a wtyczka kończyła logowanie błędem.
    std::sync::atomic::AtomicBool,
);

/// Okno wtyczki dla okna programu.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DialogView {
    /// Konto sieci; `None` – wtyczka bez konta (`addon`).
    pub account: Option<u32>,
    pub addon: Option<String>,
    /// Adres konta (żeby było widać, którego konta okno dotyczy); wtyczka bez konta – pusty.
    pub jid: String,
    pub plugin: String,
    pub dialog: serde_json::Value,
}

fn dialogs(app: &AppHandle) -> std::sync::MutexGuard<'_, Vec<(Owner, String, serde_json::Value)>> {
    crate::net::lock(&app.state::<Dialogs>().inner().0)
}

/// Pokazuje, odświeża (`Some`) albo zamyka (`None`) okno wtyczki właściciela `owner`.
pub fn dialog_set(
    app: &AppHandle,
    owner: &Owner,
    plugin: &str,
    view: Option<&serde_json::Value>,
) -> Result<(), String> {
    let (empty, fresh) = {
        let mut list = dialogs(app);
        let pos = list.iter().position(|(o, _, _)| o == owner);
        match (view, pos) {
            (Some(v), Some(i)) => list[i] = (owner.clone(), plugin.to_owned(), v.clone()),
            (Some(v), None) if list.len() < MAX_DIALOGS => {
                list.push((owner.clone(), plugin.to_owned(), v.clone()));
            }
            (Some(_), None) => return Err(tr!("za dużo okien wtyczek naraz")),
            (None, Some(i)) => {
                list.remove(i);
            }
            (None, None) => return Ok(()),
        }
        (list.is_empty(), pos.is_none())
    };
    if empty {
        let d = app.state::<Dialogs>();
        *crate::net::lock(&d.inner().1) = None;
        // Tylko gdy okno programu jest – inaczej znacznik czekałby na zamknięcie innego okna.
        if crate::platform::is_open(app, "plugin-dialog") {
            d.inner().2.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }
    let _ = crate::platform::emit_to(app, "plugin-dialog", "plugin-dialog", ());
    if empty {
        crate::platform::close(app, "plugin-dialog");
        return Ok(());
    }
    // Nowe okno – na wierzch; odświeżone (np. karta po przycisku z „keep”, gdy wtyczka otwiera
    // rozmowę) zostaje, gdzie jest: na telefonie pod rozmową, do której przeszedł użytkownik.
    open_dialog_window(app, fresh);
    Ok(())
}

fn open_dialog_window(app: &AppHandle, focus: bool) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let win = crate::platform::Win {
            label: "plugin-dialog",
            title: &tr!("Wtyczka"),
            url: "plugin-dialog.html".into(),
            size: DIALOG_SIZE,
            min_size: DIALOG_SIZE,
        };
        if let Err(e) = crate::platform::open(&app, win, focus) {
            let _ = tauri::Emitter::emit(&app, "notice", e);
        }
    });
}

/// Okno wtyczki do pokazania (pierwsze czekające) albo `None`.
#[tauri::command]
pub fn plugin_dialog(app: AppHandle) -> Option<DialogView> {
    let first = dialogs(&app).first().cloned();
    *crate::net::lock(&app.state::<Dialogs>().inner().1) = first
        .as_ref()
        .map(|(o, _, d)| (o.clone(), d["request"].as_u64().unwrap_or(0)));
    let (owner, plugin, dialog) = first?;
    Some(DialogView {
        account: owner.account(),
        addon: owner.addon(),
        jid: owner.jid(&app.state::<crate::state::AppState>().accounts()),
        plugin,
        dialog,
    })
}

/// Okno wtyczki, które dostaje „Anuluj” przy zamknięciu okna programu: pokazane – chyba że okno
/// zamknął sam program (wtyczka zamknęła swoje okno; pokazane może już być następne).
fn cancelled_on_close(by_program: bool, shown: Option<(Owner, u64)>) -> Option<(Owner, u64)> {
    shown.filter(|_| !by_program)
}

/// Okno programu zamknięte (✕, Escape po ostatniej odpowiedzi): pokazane okno wtyczki dostaje
/// „Anuluj”; czekają inne – okno programu otwiera się dla następnego.
pub fn dialog_window_closed(app: &AppHandle) {
    let by_program = app
        .state::<Dialogs>()
        .inner()
        .2
        .swap(false, std::sync::atomic::Ordering::SeqCst);
    let shown = crate::net::lock(&app.state::<Dialogs>().inner().1).take();
    let Some((owner, request)) = cancelled_on_close(by_program, shown) else {
        // Zamknięte przez program – nic do anulowania; nowe okno wtyczki czeka – okno od nowa.
        if !dialogs(app).is_empty() {
            open_dialog_window(app, true);
        }
        return;
    };
    if let Ok(request) = u32::try_from(request) {
        let _ = dialog_reply(
            app,
            &owner,
            request,
            "cancel".into(),
            serde_json::Map::new(),
        );
    }
    if !dialogs(app).is_empty() {
        open_dialog_window(app, true);
    }
}

/// Odpowiedź z okna wtyczki: przycisk i wartości pól. Sesja wtyczki sprawdza ją jeszcze raz
/// z opisem okna; tu – tylko kształt i rozmiar (dane z okna są obce).
#[tauri::command]
pub fn plugin_dialog_reply(
    app: AppHandle,
    account: Option<u32>,
    addon: Option<String>,
    request: u32,
    button: String,
    values: serde_json::Map<String, serde_json::Value>,
) -> Result<(), String> {
    let owner = Owner::from_window(account, addon)?;
    dialog_reply(&app, &owner, request, button, values)
}

fn dialog_reply(
    app: &AppHandle,
    owner: &Owner,
    request: u32,
    button: String,
    values: serde_json::Map<String, serde_json::Value>,
) -> Result<(), String> {
    let data = reply_data(request, &button, values)?;
    {
        let mut shown = crate::net::lock(&app.state::<Dialogs>().inner().1);
        if *shown == Some((owner.clone(), u64::from(request))) {
            *shown = None;
        }
    }
    let known = {
        let mut list = dialogs(app);
        let pos = list
            .iter()
            .position(|(o, _, d)| o == owner && d["request"] == request);
        match pos {
            // Przycisk z `keep` (od 0.8.4): okno zostaje i czeka na następne okno wtyczki
            // (sesja zamknie je sama, gdy wtyczka nic nie poda).
            Some(i) if keeps(&list[i].2, &button) => {
                list[i].2["waiting"] = serde_json::Value::Bool(true);
                true
            }
            Some(i) => {
                list.remove(i);
                true
            }
            None => false,
        }
    };
    let _ = crate::platform::emit_to(app, "plugin-dialog", "plugin-dialog", ());
    if !known {
        return Ok(());
    }
    // Do sesji konta także w trakcie łączenia: wtyczka sieci pyta oknem przy logowaniu (sposób
    // logowania, kod weryfikacji), zanim konto jest połączone. Wcześniej odpowiedź szła tylko do
    // połączonego konta – przepadała, sesja dalej uważała okno za otwarte i każde następne okno
    // wtyczki kończyło się błędem „okno wtyczki już jest otwarte”. Konto rozłączone – sesji z tym
    // oknem już nie ma, odpowiedź nie ma dokąd trafić.
    let _ = owner.send(app, "dialog-reply", data);
    Ok(())
}

/// Czy okno (dane sprawdzone w `hejka-wasm`) zostaje otwarte po tym przycisku – nigdy po „cancel”.
fn keeps(view: &serde_json::Value, button: &str) -> bool {
    button != "cancel"
        && view["keep"]
            .as_array()
            .is_some_and(|k| k.iter().any(|b| b == button))
}

/// Dane `dialog-reply` z okna – przycisk z listy stałych, do 8 pól tekstowych w limicie.
fn reply_data(
    request: u32,
    button: &str,
    values: serde_json::Map<String, serde_json::Value>,
) -> Result<serde_json::Value, String> {
    if !hejka_wasm::session::DIALOG_BUTTONS.contains(&button) {
        return Err(tr!("Nieznany przycisk"));
    }
    if values.len() > hejka_wasm::session::DIALOG_MAX_FIELDS
        || values.iter().any(|(k, v)| {
            k.len() > 32
                || v.as_str()
                    .is_none_or(|s| s.chars().count() > hejka_wasm::session::DIALOG_FIELD_MAX)
        })
    {
        return Err(tr!("Nieprawidłowe wartości pól"));
    }
    Ok(serde_json::json!({ "request": request, "button": button, "values": values }))
}

// ---------------------------------------------------------------- widoki wtyczek (API 3, od 0.9.8)

/// Najwięcej widoków wtyczek naraz (wszystkie konta; sesja pilnuje swojego limitu).
const MAX_VIEWS: usize = 32;
/// Okno widoków – rozmiar na komputerze.
const VIEW_SIZE: (f64, f64) = (560.0, 520.0);
const VIEW_MIN_SIZE: (f64, f64) = (360.0, 280.0);

/// Wspólne okno widoków (zakładki); osobne okna (`window.mode: "own"`) mają etykiety
/// [`hejka_core::settings::PLUGIN_WINDOW`] i skrót.
const VIEW_WINDOW: &str = "plugin-view";

/// Otwarty widok wtyczki.
struct OpenView {
    owner: Owner,
    /// Identyfikator dodatku – jego wygląd okien (`plugin_view_style`).
    addon: String,
    /// Nazwa dodatku (do pokazania).
    plugin: String,
    id: String,
    /// Okno programu, w którym jest widok – ustalone przy otwarciu.
    window: String,
    /// Treść sprawdzona w `hejka-wasm`.
    view: serde_json::Value,
}

/// Otwarte widoki wtyczek. Wspólne okno pokazuje swoje w zakładkach, osobne – tylko swój; na Androidzie
/// wszystkie są w jednym widoku programu.
#[derive(Default)]
pub struct Views(std::sync::Mutex<Vec<OpenView>>);

fn views(app: &AppHandle) -> std::sync::MutexGuard<'_, Vec<OpenView>> {
    crate::net::lock(&app.state::<Views>().inner().0)
}

/// Czy etykieta to okno widoków wtyczek (wspólne albo osobne).
pub fn is_view_window(label: &str) -> bool {
    label == VIEW_WINDOW || label.starts_with(hejka_core::settings::PLUGIN_WINDOW)
}

/// Etykieta osobnego okna widoku: ta sama po ponownym uruchomieniu programu (po niej program pamięta
/// rozmiar i położenie), więc skrót o stałym wyniku (FNV-1a), nie `DefaultHasher`.
fn own_window_label(owner: &Owner, addon: &str, id: &str) -> String {
    // Sesje konfiguracji mają za każdym razem inny numer – jedno zapamiętane okno na dodatek.
    let account = owner
        .account()
        .filter(|a| *a < crate::account_windows::SETUP_BASE)
        .unwrap_or_default();
    let key = format!("{addon}\n{account}\n{id}");
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{}{hash:016x}", hejka_core::settings::PLUGIN_WINDOW)
}

/// Okno nowego widoku: etykieta, rozmiar i ikona. Rozmiar to tylko podpowiedź wtyczki (granice sprawdza
/// `hejka-wasm`); zapamiętany przez program ma pierwszeństwo.
fn view_window(
    owner: &Owner,
    addon: &str,
    id: &str,
    view: &serde_json::Value,
) -> (String, (f64, f64), Option<String>) {
    let w = &view["window"];
    if cfg!(mobile) || w["mode"] != "own" {
        return (VIEW_WINDOW.into(), VIEW_SIZE, None);
    }
    let size = (
        w["width"].as_f64().unwrap_or(VIEW_SIZE.0),
        w["height"].as_f64().unwrap_or(VIEW_SIZE.1),
    );
    (
        own_window_label(owner, addon, id),
        size,
        w["icon"].as_str().map(str::to_owned),
    )
}

/// Pokazuje albo podmienia (`Some`) albo zamyka (`None`) widok `id` właściciela `owner` – dodatku `addon`
/// o nazwie `plugin`.
pub fn view_set(
    app: &AppHandle,
    owner: &Owner,
    addon: &str,
    plugin: &str,
    id: &str,
    view: Option<&serde_json::Value>,
) -> Result<(), String> {
    let mut size = VIEW_SIZE;
    let mut icon = None;
    let (window, empty, fresh) = {
        let mut list = views(app);
        let pos = list.iter().position(|v| v.owner == *owner && v.id == id);
        let (window, fresh) = match (view, pos) {
            (Some(v), Some(i)) => {
                // Ta sama treść (`rev` rośnie z każdą zmianą) – polecenie `opens` otwartego widoku: na wierzch.
                let again = list[i].view == *v;
                list[i].view = v.clone();
                (list[i].window.clone(), again)
            }
            (Some(_), None) if list.len() >= MAX_VIEWS => {
                return Err(tr!("za dużo widoków wtyczek naraz"));
            }
            (Some(v), None) => {
                let window;
                (window, size, icon) = view_window(owner, addon, id, v);
                list.push(OpenView {
                    owner: owner.clone(),
                    addon: addon.to_owned(),
                    plugin: plugin.to_owned(),
                    id: id.to_owned(),
                    window: window.clone(),
                    view: v.clone(),
                });
                (window, true)
            }
            (None, Some(i)) => (list.remove(i).window, false),
            (None, None) => return Ok(()),
        };
        let empty = !list.iter().any(|v| v.window == window);
        (window, empty, fresh)
    };
    let _ = crate::platform::emit_to(
        app,
        &window,
        "plugin-views",
        serde_json::json!({ "account": owner.account(), "addon": owner.addon(), "view": id, "fresh": fresh }),
    );
    if empty {
        crate::platform::close(app, &window);
        return Ok(());
    }
    if fresh {
        let title = view
            .and_then(|v| v["title"].as_str())
            .filter(|t| window != VIEW_WINDOW && !t.is_empty())
            .unwrap_or(&tr!("Wtyczka"))
            .to_owned();
        let (app, addon) = (app.clone(), addon.to_owned());
        tauri::async_runtime::spawn(async move {
            let win = crate::platform::Win {
                label: &window,
                title: &title,
                url: "plugin-view.html".into(),
                size,
                min_size: (VIEW_MIN_SIZE.0.min(size.0), VIEW_MIN_SIZE.1.min(size.1)),
            };
            if let Err(e) = crate::platform::open(&app, win, true) {
                let _ = tauri::Emitter::emit(&app, "notice", e);
            }
            #[cfg(desktop)]
            if let Some(name) = icon {
                set_view_icon(&app, &window, &addon, &name);
            }
            #[cfg(mobile)]
            let _ = (icon, addon);
        });
    }
    Ok(())
}

/// Otwarty widok na wierzch.
pub fn view_focus(app: &AppHandle, owner: &Owner, id: &str) {
    let open = views(app)
        .iter()
        .find(|v| v.owner == *owner && v.id == id)
        .map(|v| (v.addon.clone(), v.plugin.clone(), v.view.clone()));
    if let Some((addon, plugin, view)) = open {
        let _ = view_set(app, owner, &addon, &plugin, id, Some(&view));
    }
}

/// Zdarzenie dla okna programu, w którym jest widok.
pub fn view_emit(
    app: &AppHandle,
    owner: &Owner,
    id: &str,
    event: &str,
    data: serde_json::Value,
) -> Result<(), String> {
    let window = views(app)
        .iter()
        .find(|v| v.owner == *owner && v.id == id)
        .map(|v| v.window.clone())
        .ok_or_else(|| tr!("Okno konta jest już zamknięte"))?;
    crate::platform::emit_to(app, &window, event, data).map_err(|e| e.to_string())
}

/// Okna widoków z własną ikoną: okno → (dodatek, nazwa ikony). Skórka może ją zmienić.
#[cfg(desktop)]
static VIEW_ICONS: std::sync::Mutex<BTreeMap<String, (String, String)>> =
    std::sync::Mutex::new(BTreeMap::new());

/// Ikona okna widoku po zmianie skórki; `false` – okno nie ma własnej.
#[cfg(desktop)]
pub fn refresh_view_icon(app: &AppHandle, window: &str) -> bool {
    let icon = crate::net::lock(&VIEW_ICONS).get(window).cloned();
    if let Some((addon, name)) = &icon {
        set_view_icon(app, window, addon, name);
    }
    icon.is_some()
}

/// Ikona osobnego okna widoku – obrazek PNG `name` z `plugin.icons`. Inny rodzaj albo brak – ikona programu.
#[cfg(desktop)]
fn set_view_icon(app: &AppHandle, window: &str, addon: &str, name: &str) {
    let Some(png) = crate::plugins::own_icon_png(app, addon, name) else {
        hejka_core::plugin_log::push(addon, &format!("okno widoku – brak ikony PNG „{name}”"));
        return;
    };
    match tauri::image::Image::from_bytes(&png) {
        Ok(image) => {
            if let Some(w) = app.get_webview_window(window) {
                let _ = w.set_icon(image);
                crate::net::lock(&VIEW_ICONS)
                    .insert(window.to_owned(), (addon.to_owned(), name.to_owned()));
            }
        }
        Err(e) => hejka_core::plugin_log::push(addon, &format!("ikona „{name}”: {e}")),
    }
}

/// Widok dla okna: konto (albo wtyczka bez konta – `addon`), adres konta, nazwa wtyczki i treść.
#[derive(Debug, Clone, Serialize)]
pub struct ViewEntry {
    pub account: Option<u32>,
    pub addon: Option<String>,
    pub jid: String,
    /// Dodatek, do którego należy widok (także konta sieci) – po nim okno pyta o wygląd.
    pub source: String,
    pub plugin: String,
    pub view: serde_json::Value,
}

/// Widoki okna, które pyta (na Androidzie okno jest jedno – wszystkie).
#[tauri::command]
pub fn plugin_views(app: AppHandle, window: tauri::Window) -> Vec<ViewEntry> {
    let accounts = app.state::<crate::state::AppState>().accounts();
    views(&app)
        .iter()
        .filter(|v| cfg!(mobile) || v.window == window.label())
        .map(|v| ViewEntry {
            account: v.owner.account(),
            addon: v.owner.addon(),
            jid: v.owner.jid(&accounts),
            source: v.addon.clone(),
            plugin: v.plugin.clone(),
            view: v.view.clone(),
        })
        .collect()
}

/// Działanie w widoku: przycisk `action` albo element `item` bloku `block`, wartości pól. Sesja
/// sprawdza je z treścią widoku; tu – kształt i rozmiar (dane z okna są obce).
#[tauri::command]
#[allow(clippy::too_many_arguments)] // komenda Tauri – pola okna osobno
pub fn plugin_view_event(
    app: AppHandle,
    account: Option<u32>,
    addon: Option<String>,
    view: String,
    block: Option<String>,
    item: Option<String>,
    action: Option<String>,
    values: Option<serde_json::Map<String, serde_json::Value>>,
    field: Option<String>,
    value: Option<String>,
    menu: Option<u32>,
    order: Option<Vec<String>>,
    tab: Option<u32>,
    section: Option<u32>,
    file: Option<serde_json::Value>,
    remove: Option<bool>,
) -> Result<(), String> {
    let owner = Owner::from_window(account, addon)?;
    let mut data = view_event_data(&view, block, item, action, values.unwrap_or_default())?;
    // Od 0.9.15: pole z `send` zmienione w oknie (sesja sprawdza, czy pole ma `send`).
    if let Some(f) = field {
        if f.is_empty() || f.len() > 32 {
            return Err(tr!("Nieprawidłowe działanie widoku"));
        }
        data["field"] = serde_json::Value::String(f);
    }
    // Od 0.9.20: przełącznik w wierszu (`value`), pozycja menu „⋮” (`menu`), nowa kolejność
    // (`order`), zakładka podstrony (`tab`), dział (`section`) – sesja sprawdza je z treścią widoku; tu tylko
    // kształt i rozmiar.
    view_event_extra(&mut data, value, menu, order)?;
    view_event_place(&mut data, tab, section)?;
    // Plik wybrany w oknie (pole obrazka, przycisk z `file`): rozmiar i typ po zawartości – tu, żeby
    // okno pokazało błąd; sesja sprawdza jeszcze rodzaj i limit z treści widoku.
    if let Some(f) = file {
        data["file"] = hejka_wasm::session::view_file(&f)?;
    }
    if remove == Some(true) {
        data["remove"] = serde_json::json!(true);
    }
    if !views(&app).iter().any(|v| v.owner == owner && v.id == view) {
        return Ok(());
    }
    owner.send(&app, "view-event", data)
}

fn view_event_data(
    view: &str,
    block: Option<String>,
    item: Option<String>,
    action: Option<String>,
    values: serde_json::Map<String, serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let short = |s: &str| s.len() <= 32 && !s.is_empty();
    if !short(view)
        || [&block, &item, &action]
            .iter()
            .any(|x| x.as_deref().is_some_and(|s| !short(s)))
        || values.len() > hejka_wasm::session::VIEW_MAX_FIELDS
        || values.iter().any(|(k, v)| {
            !short(k)
                || v.as_str()
                    .is_none_or(|s| s.chars().count() > hejka_wasm::session::VIEW_FIELD_MAX)
        })
    {
        return Err(tr!("Nieprawidłowe działanie widoku"));
    }
    let mut d = serde_json::json!({ "view": view, "values": values });
    for (k, v) in [("block", block), ("item", item), ("action", action)] {
        if let Some(v) = v {
            d[k] = serde_json::Value::String(v);
        }
    }
    Ok(d)
}

fn view_event_extra(
    data: &mut serde_json::Value,
    value: Option<String>,
    menu: Option<u32>,
    order: Option<Vec<String>>,
) -> Result<(), String> {
    let bad = || tr!("Nieprawidłowe działanie widoku");
    if let Some(v) = value {
        if v.chars().count() > 16 {
            return Err(bad());
        }
        data["value"] = serde_json::Value::String(v);
    }
    if let Some(m) = menu {
        if m >= 64 {
            return Err(bad());
        }
        data["menu"] = serde_json::json!(m);
    }
    if let Some(o) = order {
        if o.len() > hejka_wasm::session::VIEW_MAX_ITEMS
            || o.iter().any(|i| i.is_empty() || i.len() > 32)
        {
            return Err(bad());
        }
        data["order"] = serde_json::json!(o);
    }
    Ok(())
}

/// Miejsce w widoku wybrane w oknie: numer zakładki podstrony albo działu.
fn view_event_place(
    data: &mut serde_json::Value,
    tab: Option<u32>,
    section: Option<u32>,
) -> Result<(), String> {
    for (key, n) in [("tab", tab), ("section", section)] {
        if let Some(n) = n {
            if n >= 64 {
                return Err(tr!("Nieprawidłowe działanie widoku"));
            }
            data[key] = serde_json::json!(n);
        }
    }
    Ok(())
}

/// Widok zamknięty przez użytkownika (✕ zakładki) – wtyczka dostaje `view-closed`.
#[tauri::command]
pub fn plugin_view_close(
    app: AppHandle,
    account: Option<u32>,
    addon: Option<String>,
    view: String,
) -> Result<(), String> {
    view_closed_by_user(&app, &Owner::from_window(account, addon)?, &view);
    Ok(())
}

fn view_closed_by_user(app: &AppHandle, owner: &Owner, view: &str) {
    let _ = view_set(app, owner, "", "", view, None);
    let _ = owner.send(app, "view-closed", serde_json::json!({ "view": view }));
}

/// Okno widoków `label` zamknięte (✕ okna, „Wstecz” na telefonie): zamykają się wszystkie jego widoki.
pub fn view_window_closed(app: &AppHandle, label: &str) {
    #[cfg(desktop)]
    crate::net::lock(&VIEW_ICONS).remove(label);
    let open: Vec<(Owner, String)> = views(app)
        .iter()
        .filter(|v| v.window == label)
        .map(|v| (v.owner.clone(), v.id.clone()))
        .collect();
    for (owner, view) in open {
        view_closed_by_user(app, &owner, &view);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_events_from_window_are_checked() {
        let ok = view_event_data(
            "v1",
            Some("lista".into()),
            Some("m1".into()),
            None,
            Default::default(),
        )
        .unwrap();
        assert_eq!(ok["item"], "m1");
        let long = "x".repeat(hejka_wasm::session::VIEW_FIELD_MAX + 1);
        let mut values = serde_json::Map::new();
        values.insert("pole".into(), serde_json::Value::String(long));
        assert!(view_event_data("v1", None, None, Some("ok".into()), values).is_err());
        assert!(view_event_data("", None, None, Some("ok".into()), Default::default()).is_err());
        assert!(
            view_event_data("v1", None, Some("y".repeat(40)), None, Default::default()).is_err()
        );
    }

    /// Od 0.9.20 (B1, B2): właściciel z okna i okno widoku – stała etykieta w granicach pamięci okien.
    #[test]
    fn api3_views_owner_and_window() {
        assert_eq!(Owner::from_window(Some(3), None), Ok(Owner::Account(3)));
        let js = Owner::from_window(None, Some("notatki".into())).unwrap();
        assert_eq!(js, Owner::Plugin("notatki".into()));
        for (a, p) in [(None, None), (Some(1), Some("x")), (None, Some("../x"))] {
            assert!(Owner::from_window(a, p.map(String::from)).is_err());
        }
        let own = serde_json::json!({ "window": { "mode": "own", "width": 400, "icon": "logo" } });
        let (label, size, icon) = view_window(&js, "notatki", "v", &own);
        assert_eq!(size, (400.0, VIEW_SIZE.1));
        assert_eq!(icon.as_deref(), Some("logo"));
        assert!(is_view_window(&label) && hejka_core::settings::valid_window_label(&label));
        assert_eq!(label, view_window(&js, "notatki", "v", &own).0);
        assert_ne!(label, view_window(&js, "notatki", "w", &own).0);
        assert_ne!(
            label,
            view_window(&Owner::Account(1), "notatki", "v", &own).0
        );
        let tab = view_window(&js, "notatki", "v", &serde_json::json!({}));
        assert_eq!(tab, (VIEW_WINDOW.to_owned(), VIEW_SIZE, None));
        assert!(!is_view_window("plugin-dialog"));
    }

    /// Od 0.9.20: przełącznik w wierszu, pozycja menu i kolejność – kształt i rozmiar.
    #[test]
    fn api3_views_window_extras_are_checked() {
        let mut d = serde_json::json!({ "view": "v" });
        view_event_extra(
            &mut d,
            Some("1".into()),
            Some(3),
            Some(vec!["a".into(), "b".into()]),
        )
        .unwrap();
        view_event_place(&mut d, Some(2), Some(1)).unwrap();
        assert_eq!(
            d,
            serde_json::json!({ "view": "v", "value": "1", "menu": 3, "order": ["a", "b"], "tab": 2, "section": 1 })
        );
        assert!(view_event_extra(&mut d, Some("x".repeat(17)), None, None).is_err());
        assert!(view_event_extra(&mut d, None, Some(64), None).is_err());
        assert!(view_event_extra(&mut d, None, None, Some(vec![String::new()])).is_err());
        assert!(view_event_place(&mut d, Some(64), None).is_err());
        assert!(view_event_place(&mut d, None, Some(64)).is_err());
        let many = vec!["a".to_string(); hejka_wasm::session::VIEW_MAX_ITEMS + 1];
        assert!(view_event_extra(&mut d, None, None, Some(many)).is_err());
    }

    #[test]
    fn empty_password_only_where_the_network_allows_it() {
        assert!(!may_skip_password(PasswordUse::Required, true));
        assert!(may_skip_password(PasswordUse::Optional, true));
        // Hasło mogło być zapamiętane, tylko nie dało się go odczytać.
        assert!(!may_skip_password(PasswordUse::Optional, false));
        assert!(may_skip_password(PasswordUse::None, false));
    }

    fn gg() -> (String, bool, Protocol) {
        let p = Protocol {
            name: "GG".into(),
            domain: "gg".into(),
            login: Login {
                label: "Numer GG".into(),
                digits: true,
                max: 10,
                email: false,
            },
            network: Vec::new(),
            lan: Vec::new(),
            conversation: Vec::new(),
            suggest: Vec::new(),
            icons: BTreeMap::new(),
            links: BTreeMap::from([("register".into(), "https://login.gg.pl/register/".into())]),
            invisible: true,
            directory: false,
            limits: Default::default(),
            features: vec!["rooms".into()],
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
        ("gg".into(), true, p)
    }

    /// Okno zostaje po przycisku z `keep` (nigdy po „cancel”); HTTP wtyczek do serwera testowego
    /// tylko w teście okna – osobny katalog danych i adres pętli zwrotnej.
    #[test]
    fn dialog_keep_and_test_http() {
        let v = serde_json::json!({ "request": 3, "buttons": ["ok", "cancel"], "keep": ["ok"] });
        assert!(keeps(&v, "ok"));
        assert!(!keeps(&v, "cancel"));
        assert!(!keeps(&serde_json::json!({ "keep": ["cancel"] }), "cancel"));
        assert!(!keeps(&serde_json::json!({ "request": 3 }), "ok"));
        let os = |s: &'static str| Some(std::ffi::OsStr::new(s));
        assert_eq!(
            test_plugin_http_from(os("127.0.0.1:18075"), os("/tmp/dane")),
            Some("127.0.0.1:18075".parse().unwrap())
        );
        assert_eq!(test_plugin_http_from(os("127.0.0.1:18075"), None), None);
        assert_eq!(test_plugin_http_from(os("127.0.0.1:18075"), os("")), None);
        assert_eq!(test_plugin_http_from(os("192.0.2.1:80"), os("/d")), None);
        assert_eq!(test_plugin_http_from(os("127.0.0.1:0"), os("/d")), None);
        assert_eq!(
            test_plugin_http_from(os("vegas.mpa.gg.pl:443"), os("/d")),
            None
        );
        assert_eq!(test_plugin_http_from(None, os("/d")), None);
    }

    /// Okno podaje rodzaj strony, adres bierze rdzeń z opisu wtyczki – innego nie otworzy.
    #[test]
    fn links_come_only_from_the_plugin() {
        let list = [gg()];
        assert_eq!(
            link_of(&list, "gg", "register").unwrap(),
            "https://login.gg.pl/register/"
        );
        assert!(link_of(&list, "gg", "password").is_err());
        assert!(link_of(&list, "gg", "https://zly.example/").is_err());
        assert!(link_of(&list, "inna", "register").is_err());
    }

    /// Uczestnicy konferencji z okna: tylko kontakty sieci konta, bez powtórzeń, w limicie.
    #[test]
    fn room_participants_from_window() {
        assert_eq!(
            room_participants("gg", &["123@gg".into(), "123@GG".into(), "45@gg".into()]).unwrap(),
            ["123@gg", "45@gg"]
        );
        assert!(room_participants("gg", &[]).is_err());
        assert!(room_participants("gg", &["ala@example.org".into()]).is_err());
        assert!(room_participants("gg", &["a b@gg".into()]).is_err());
        assert!(room_participants("gg", &["45@gg/x".into()]).is_err());
        let many: Vec<String> = (0..101).map(|i| format!("{i}@gg")).collect();
        assert!(room_participants("gg", &many).is_err());
        assert!(gg().2.has("rooms"));
    }

    #[test]
    fn message_limit_of_network() {
        assert!(check_message_limit("{sticker:55:kot}", Some(("Sieć".into(), 3))).is_ok());
        assert!(check_message_limit("a {sticker:55:kot}", Some(("Sieć".into(), 3))).is_err());
        assert!(check_message_limit("abc", None).is_ok());
        assert!(check_message_limit("żółw", Some(("GG".into(), 4))).is_ok());
        let e = check_message_limit("żółwie", Some(("GG".into(), 4))).unwrap_err();
        assert!(e.contains("najwyżej 4 znaków"), "{e}");
    }

    /// Zamknięcie okna programu: „Anuluj” tylko, gdy zamknął je użytkownik.
    #[test]
    fn closing_window_cancels_only_user_close() {
        assert_eq!(
            cancelled_on_close(false, Some((Owner::Account(2), 7))),
            Some((Owner::Account(2), 7))
        );
        assert_eq!(cancelled_on_close(true, Some((Owner::Account(2), 8))), None);
        assert_eq!(cancelled_on_close(false, None), None);
    }

    /// Odpowiedź z okna wtyczki: tylko przyciski z listy stałych i pola tekstowe w limicie.
    #[test]
    fn dialog_reply_from_window() {
        let ok = serde_json::json!({ "kod": "1234" });
        let values = ok.as_object().unwrap().clone();
        assert_eq!(
            reply_data(5, "ok", values.clone()).unwrap(),
            serde_json::json!({ "request": 5, "button": "ok", "values": { "kod": "1234" } })
        );
        assert!(reply_data(5, "usun", values).is_err());
        let num = serde_json::json!({ "kod": 5 });
        assert!(reply_data(5, "ok", num.as_object().unwrap().clone()).is_err());
        let long = serde_json::json!({ "kod": "x".repeat(1001) });
        assert!(reply_data(5, "ok", long.as_object().unwrap().clone()).is_err());
        let many: serde_json::Map<_, _> = (0..9)
            .map(|i| (format!("p{i}"), serde_json::Value::from("")))
            .collect();
        assert!(reply_data(5, "ok", many).is_err());
    }
}
