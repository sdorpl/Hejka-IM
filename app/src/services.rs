//! Etapy 3–4: sieć (pośrednik, certyfikaty – okno wzoru `frmSSLCert`, 456×284), zmiana hasła
//! konta (XEP-0077), zapytania usług – wersja programu (XEP-0092), ostatnia aktywność
//! (XEP-0012), przeglądarka usług (`frmServiceDisco`, 657×424), wyszukiwanie (`frmSearch`,
//! 755×424), transporty (`frmTransport`, 433×393) – dymki powiadomień (`frmInfoAlert`, 340×130),
//! zapamiętane opisy i ulubione pokoje (wejście po połączeniu). Argumenty komend to obce dane
//! z okna – sprawdzane tutaj.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use hejka_core::account::{AccountId, Secret};
use hejka_core::contact::{self, Availability};
use hejka_core::room::Form;
use hejka_core::settings::ContactSort;
use hejka_xmpp::{
    AdHocAction, AdHocNote, AdHocStatus, CertInfo, Command, DiscoItem, Event, Identity, Network,
    Proxy, ProxyKind, Query,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
#[cfg(desktop)]
use tauri::{WebviewUrl, WebviewWindowBuilder};

use crate::net::{Net, account_id, bare_jid, lock};
use crate::state::AppState;

/// Okna usług i ich rozmiary (wzory).
const WINDOWS: &[(&str, &str, (f64, f64))] = &[
    ("cert", tr_mark!("Weryfikacja certyfikatu"), (456.0, 284.0)),
    ("disco", tr_mark!("Przeglądarka usług"), (657.0, 424.0)),
    ("search", tr_mark!("Wyszukiwanie kontaktów"), (755.0, 424.0)),
    ("register", tr_mark!("Transporty"), (433.0, 393.0)),
    (
        "favorites",
        tr_mark!("Ulubione pokoje rozmów"),
        (393.0, 431.0),
    ),
    ("adhoc", tr_mark!("Komendy Ad-Hoc"), (703.0, 347.0)),
    (
        "impexp",
        tr_mark!("Import / Eksport kontaktów"),
        (428.0, 373.0),
    ),
    ("tasks", tr_mark!("Lista zadań"), (418.0, 321.0)),
];
/// Dymek powiadomienia.
#[cfg(desktop)]
const POPUP: (f64, f64) = (340.0, 130.0);
/// Odstęp dymka od krawędzi ekranu przypiętego na Waylandzie (px logiczne; panel kompozytor omija sam).
#[cfg(target_os = "linux")]
const POPUP_MARGIN: i32 = 16;
/// Po połączeniu przez tyle czasu „kontakt dostępny” nie pokazuje dymków (napływ stanów).
const QUIET_AFTER_LOGIN: Duration = Duration::from_secs(10);
/// Najdłuższy tekst dymka (znaki).
const MAX_POPUP_TEXT: usize = 200;
/// Najdłuższy węzeł przeglądarki usług.
const MAX_NODE: usize = 1024;

/// Stan usług aplikacji.
#[derive(Default)]
pub struct Services {
    /// Certyfikaty przyjęte „Mimo to połącz” – do końca działania programu.
    session_trusted: Mutex<HashSet<String>>,
    /// Certyfikat czekający na decyzję (okno certyfikatu).
    cert: Mutex<Option<(AccountId, CertView)>>,
    /// Nowe hasła czekające na potwierdzenie serwera.
    new_password: Mutex<HashMap<AccountId, Secret>>,
    /// Cel okien usług: okno → (konto, adres).
    targets: Mutex<HashMap<String, Target>>,
    /// Treść dymka.
    popup: Mutex<Option<PopupView>>,
    /// Chwila połączenia kont (wyciszenie dymków „dostępny”).
    online_since: Mutex<HashMap<AccountId, Instant>>,
    /// Konta czekające na potwierdzenie usunięcia z serwera.
    removing: Mutex<HashSet<AccountId>>,
}

/// Dane certyfikatu dla okna.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct CertView {
    account: u32,
    host: String,
    subject: String,
    issuer: String,
    serial: String,
    valid_from: String,
    valid_to: String,
    sha256: String,
    reason: String,
}

impl CertView {
    fn new(account: AccountId, c: CertInfo) -> Self {
        Self {
            account: account.0,
            host: c.host,
            subject: c.subject,
            issuer: c.issuer,
            serial: c.serial,
            valid_from: c.valid_from,
            valid_to: c.valid_to,
            sha256: c.sha256,
            reason: c.reason,
        }
    }
}

/// Cel okna usług.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Target {
    pub account: Option<u32>,
    pub jid: String,
}

/// Treść dymka.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct PopupView {
    title: String,
    text: String,
    seconds: u32,
    /// Rozmowa do otwarcia kliknięciem.
    account: Option<u32>,
    jid: Option<String>,
}

/// Zdarzenie usług dla okien przeglądarki, wyszukiwania i transportów.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ServicePayload {
    DiscoInfo {
        account: u32,
        jid: String,
        node: Option<String>,
        identities: Vec<Identity>,
        features: Vec<String>,
        extended: Vec<(String, String)>,
    },
    DiscoItems {
        account: u32,
        jid: String,
        node: Option<String>,
        items: Vec<DiscoItem>,
    },
    SearchForm {
        account: u32,
        jid: String,
        form: Box<Form>,
        legacy: bool,
    },
    SearchResults {
        account: u32,
        jid: String,
        columns: Vec<(String, String)>,
        rows: Vec<Vec<String>>,
    },
    RegistrationForm {
        account: u32,
        jid: String,
        form: Box<Form>,
        registered: bool,
        legacy: bool,
    },
    Registered {
        account: u32,
        jid: String,
    },
    Unregistered {
        account: u32,
        jid: String,
    },
    Failed {
        account: u32,
        jid: String,
        query: Query,
        reason: String,
    },
    AdHoc {
        account: u32,
        jid: String,
        node: String,
        session: Option<String>,
        status: AdHocStatus,
        actions: Vec<AdHocAction>,
        default: Option<AdHocAction>,
        notes: Vec<AdHocNote>,
        form: Option<Box<Form>>,
    },
    AdHocFailed {
        account: u32,
        jid: String,
        node: String,
        reason: String,
    },
}

// ---------------------------------------------------------------- sieć

/// Ustawienia sieci dla połączenia: pośrednik z ustawień (hasło z `secrets.json`) i zaufane
/// certyfikaty (zapisane i przyjęte w tej sesji).
pub fn network(app: &AppHandle) -> Network {
    let state = app.state::<AppState>();
    let settings = state.settings().network;
    let p = settings.proxy;
    use hejka_core::settings::ProxyKind as K;
    let kind = match p.kind {
        K::None => None,
        K::Http => Some(ProxyKind::Http),
        K::Socks5 => Some(ProxyKind::Socks5),
        K::Socks4 => Some(ProxyKind::Socks4),
    };
    let proxy = kind.map(|kind| Proxy {
        kind,
        host: p.host,
        port: p.port,
        login: p.login,
        password: state.proxy_password().unwrap_or_default(),
    });
    let mut trusted = settings.trusted_certs;
    trusted.extend(
        lock(&app.state::<Services>().session_trusted)
            .iter()
            .cloned(),
    );
    Network {
        proxy,
        trusted_certs: trusted,
        keepalive: None,
    }
}

#[derive(Serialize)]
pub struct ProxyStatus {
    has_password: bool,
}

#[tauri::command]
pub fn proxy_status(state: State<'_, AppState>) -> ProxyStatus {
    ProxyStatus {
        has_password: state.has_proxy_password(),
    }
}

/// Hasło pośrednika (puste – usuwa).
#[tauri::command]
pub fn proxy_password_set(state: State<'_, AppState>, password: String) -> Result<(), String> {
    if password.chars().count() > 256 {
        return Err(tr!("Hasło jest za długie"));
    }
    state.set_proxy_password(password)
}

// ---------------------------------------------------------------- certyfikat

#[tauri::command]
pub fn cert_pending(services: State<'_, Services>) -> Option<CertView> {
    lock(&services.cert).as_ref().map(|(_, c)| c.clone())
}

/// Decyzja w oknie certyfikatu: `once` – zaufaj w tej sesji, `always` – dodaj do zaufanych,
/// `cancel` – nie łącz. Po zaufaniu konto łączy się od nowa.
#[tauri::command]
pub fn cert_answer(app: AppHandle, action: String) -> Result<(), String> {
    let services = app.state::<Services>();
    let Some((account, cert)) = lock(&services.cert).take() else {
        return Ok(());
    };
    if !hejka_core::settings::is_fingerprint(&cert.sha256) {
        return Err(tr!("Nieprawidłowy odcisk certyfikatu"));
    }
    match action.as_str() {
        "once" => {
            lock(&services.session_trusted).insert(cert.sha256);
        }
        "always" => {
            app.state::<AppState>().edit_settings(|s| {
                if !s.network.trusted_certs.contains(&cert.sha256) {
                    s.network.trusted_certs.push(cert.sha256.clone());
                }
            })?;
        }
        "cancel" => return Ok(()),
        _ => return Err(tr!("Nieznana decyzja")),
    }
    crate::net::connect(&app, account);
    Ok(())
}

// ---------------------------------------------------------------- hasło konta

/// Zmiana hasła konta na serwerze (XEP-0077). Zapamiętane hasło zmienia się po potwierdzeniu.
#[tauri::command]
pub fn account_password_change(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    services: State<'_, Services>,
    account: u32,
    password: String,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    if password.is_empty() {
        return Err(tr!("Podaj nowe hasło"));
    }
    if password.chars().any(char::is_control) {
        return Err(tr!("Hasło zawiera niedozwolone znaki"));
    }
    let secret = Secret::new(password).map_err(|e| e.to_string())?;
    net.send(
        account,
        Command::ChangePassword {
            password: secret.clone(),
        },
    )?;
    lock(&services.new_password).insert(account, secret);
    Ok(())
}

/// Usunięcie konta z serwera (XEP-0077 `<remove/>` do serwera konta). Z programu konto znika
/// dopiero po potwierdzeniu serwera; odmowa – komunikat, konto zostaje.
#[tauri::command]
pub fn account_unregister(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    services: State<'_, Services>,
    account: u32,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let jid = state
        .accounts()
        .into_iter()
        .find(|a| a.id == account.0)
        .map(|a| a.jid)
        .ok_or_else(|| tr!("Nie ma takiego konta"))?;
    if net.handle(account).is_none() {
        return Err(tr!("Połącz konto, żeby usunąć je z serwera"));
    }
    let domain = jid
        .rsplit_once('@')
        .map_or(jid.as_str(), |(_, d)| d)
        .to_owned();
    lock(&services.removing).insert(account);
    net.send(
        account,
        Command::Query {
            query: Query::Unregister,
            jid: domain,
            node: None,
        },
    )
}

/// Odpowiedź serwera na usunięcie konta; `true` – zdarzenie dotyczyło usuwania konta.
fn unregister_answer(app: &AppHandle, account: u32, service: &str, error: Option<&str>) -> bool {
    let id = AccountId(account);
    let Some(jid) = app
        .state::<AppState>()
        .accounts()
        .into_iter()
        .find(|a| a.id == account)
        .map(|a| a.jid)
    else {
        return false;
    };
    let own_server = jid.rsplit_once('@').is_some_and(|(_, d)| d == service);
    if !own_server || !lock(&app.state::<Services>().removing).remove(&id) {
        return false;
    }
    let text = match error {
        Some(reason) => tr!(
            "Nie udało się usunąć konta {jid} z serwera: {reason}",
            jid = jid,
            reason = reason
        ),
        None => match crate::commands::account_remove(app.clone(), account) {
            Ok(()) => tr!(
                "Konto {jid} zostało usunięte z serwera i z programu.",
                jid = jid
            ),
            Err(e) => tr!(
                "Konto {jid} usunięto z serwera, ale nie z programu: {error}",
                jid = jid,
                error = e
            ),
        },
    };
    let _ = app.emit("notice", text);
    true
}

// ---------------------------------------------------------------- zapytania

fn service_jid(jid: &str) -> Result<String, String> {
    let jid = jid.trim();
    if jid.is_empty() {
        return Err(tr!("Wprowadź adres serwera."));
    }
    // Sam serwer (usługa), adres bez zasobu albo pełny adres klienta (z zasobem).
    let (bare, res) = match jid.split_once('/') {
        Some((b, r)) => (b, Some(r)),
        None => (jid, None),
    };
    let bare = if bare.contains('@') {
        bare_jid(bare)?
    } else {
        hejka_core::jid::normalize_domain(bare).map_err(|e| e.to_string())?
    };
    match res {
        Some(r) => {
            hejka_core::jid::check_resource(r).map_err(|e| e.to_string())?;
            Ok(format!("{bare}/{r}"))
        }
        None => Ok(bare),
    }
}

fn clean_node(node: Option<String>) -> Result<Option<String>, String> {
    match node.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()) {
        Some(n) if n.chars().count() > MAX_NODE || n.chars().any(char::is_control) => {
            Err(tr!("Nieprawidłowy węzeł"))
        }
        n => Ok(n),
    }
}

/// Zapytanie usługi z okna (przeglądarka, wyszukiwanie, transporty).
#[tauri::command]
pub fn service_query(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    query: Query,
    jid: String,
    node: Option<String>,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let node = match query {
        Query::DiscoInfo | Query::DiscoItems => clean_node(node)?,
        _ => None,
    };
    net.send(
        account,
        Command::Query {
            query,
            jid: service_jid(&jid)?,
            node,
        },
    )
}

/// Odpowiedź formularza z okna: limity liczby pól, wartości i długości.
pub(crate) fn check_answer(answer: &[(String, Vec<String>)]) -> Result<(), String> {
    let bad = answer.len() > hejka_core::room::MAX_FIELDS
        || answer.iter().any(|(var, values)| {
            var.is_empty()
                || var.len() > 256
                || var.chars().any(char::is_control)
                || values.len() > hejka_core::room::MAX_VALUES
                || values
                    .iter()
                    .any(|v| v.chars().count() > hejka_core::room::MAX_FIELD_TEXT)
        });
    if bad {
        Err(tr!("Nieprawidłowy formularz"))
    } else {
        Ok(())
    }
}

/// Wysłanie formularza wyszukiwania albo rejestracji.
#[tauri::command]
pub fn service_submit(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    query: Query,
    jid: String,
    answer: Vec<(String, Vec<String>)>,
    legacy: bool,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    if !matches!(query, Query::Search | Query::Register) {
        return Err(tr!("Nieprawidłowe zapytanie"));
    }
    check_answer(&answer)?;
    net.send(
        account,
        Command::Submit {
            query,
            jid: service_jid(&jid)?,
            answer,
            legacy,
        },
    )
}

/// Najdłuższy identyfikator sesji komendy Ad-Hoc.
const MAX_ADHOC_SESSION: usize = 256;

/// Węzeł i sesja komendy Ad-Hoc z okna; poza wykonaniem potrzebna jest sesja.
fn check_adhoc(
    node: String,
    session: Option<String>,
    action: AdHocAction,
) -> Result<(String, Option<String>), String> {
    let node = clean_node(Some(node))?.ok_or_else(|| tr!("Nieprawidłowa komenda"))?;
    let session = session.filter(|s| !s.is_empty());
    let bad = match &session {
        Some(s) => s.len() > MAX_ADHOC_SESSION || s.chars().any(char::is_control),
        None => action != AdHocAction::Execute,
    };
    if bad {
        return Err(tr!("Nieprawidłowa sesja komendy"));
    }
    Ok((node, session))
}

/// Krok komendy Ad-Hoc z okna (XEP-0050): wykonanie, kolejny krok z formularzem, anulowanie.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn adhoc_run(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
    node: String,
    session: Option<String>,
    action: AdHocAction,
    answer: Option<Vec<(String, Vec<String>)>>,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let (node, session) = check_adhoc(node, session, action)?;
    if let Some(answer) = &answer {
        check_answer(answer)?;
    }
    net.send(
        account,
        Command::AdHoc {
            jid: service_jid(&jid)?,
            node,
            session,
            action,
            answer,
        },
    )
}

/// Pełny adres najlepszego zasobu kontaktu (`None` – niedostępny); błąd bez połączenia.
fn best_resource(net: &Net, account: AccountId, jid: &str) -> Result<Option<String>, String> {
    let model = net.model();
    if !matches!(
        model.conn.get(&account),
        Some(crate::model::ConnState::Online { .. })
    ) {
        return Err(tr!("Połącz się z serwerem."));
    }
    Ok(model
        .roster
        .resources(account, jid)
        .into_iter()
        .next()
        .map(|(r, _, _, _)| format!("{jid}/{r}")))
}

/// Komendy Ad-Hoc programu kontaktu (menu kontaktu): okno komend najlepszego zasobu.
#[tauri::command]
pub async fn contact_adhoc(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
) -> Result<(), String> {
    let id = account_id(&state, account)?;
    let jid = bare_jid(&jid)?;
    let full = best_resource(&net, id, &jid)?
        .ok_or_else(|| tr!("Kontakt jest niedostępny – komendy ma tylko połączony klient."))?;
    let target = Target {
        account: Some(account),
        jid: full,
    };
    open_service(app, "adhoc".into(), Some(target)).await
}

/// Wersja programu albo ostatnia aktywność kontaktu (menu kontaktu); wynik – komunikat.
#[tauri::command]
pub fn contact_query(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
    query: Query,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let jid = bare_jid(&jid)?;
    let best = best_resource(&net, account, &jid)?;
    let target = match (query, best) {
        (Query::Version, Some(full)) => full,
        (Query::Version, None) => {
            return Err(tr!(
                "Kontakt jest niedostępny – wersję programu zna tylko połączony klient."
            ));
        }
        (Query::Time, Some(full)) => full,
        (Query::Time, None) => {
            return Err(tr!(
                "Kontakt jest niedostępny – czas zna tylko połączony klient."
            ));
        }
        (Query::LastActivity, Some(full)) => full,
        (Query::LastActivity, None) => jid,
        _ => return Err(tr!("Nieprawidłowe zapytanie")),
    };
    net.send(
        account,
        Command::Query {
            query,
            jid: target,
            node: None,
        },
    )
}

/// Czas w czytelnej postaci: „2 godz. 5 min”.
fn duration_text(secs: u64) -> String {
    let (d, h, m, s) = (secs / 86_400, secs / 3600 % 24, secs / 60 % 60, secs % 60);
    let mut parts = Vec::new();
    if d > 0 {
        parts.push(tr!("{d} dn.", d = d));
    }
    if h > 0 {
        parts.push(tr!("{h} godz.", h = h));
    }
    if m > 0 && d == 0 {
        parts.push(format!("{m} min"));
    }
    if parts.is_empty() {
        parts.push(format!("{s} s"));
    }
    parts.join(" ")
}

/// Czas u kontaktu: „ola@x/Dom – czas: 14:05:09 (UTC+02:00), różnica z Twoim zegarem: 3 s”.
fn entity_time_text(jid: &str, utc: i64, offset: i32) -> String {
    use chrono::{FixedOffset, TimeZone};
    let tz = FixedOffset::east_opt(offset).unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
    let Some(local) = tz.timestamp_opt(utc, 0).single() else {
        return tr!("{jid}: nieprawidłowy czas", jid = jid);
    };
    let (sign, abs) = if offset < 0 {
        ('-', -offset)
    } else {
        ('+', offset)
    };
    let zone = format!("UTC{sign}{:02}:{:02}", abs / 3600, abs / 60 % 60);
    let skew = (utc - chrono::Utc::now().timestamp()).unsigned_abs();
    let skew = if skew < 2 {
        String::new()
    } else {
        let time = tr!(
            "różnica z Twoim zegarem: {time}",
            time = duration_text(skew)
        );
        format!(", {time}")
    };
    let time = tr!(
        "{jid} – czas: {time} ({zone})",
        jid = jid,
        time = local.format("%Y-%m-%d %H:%M:%S"),
        zone = zone
    );
    format!("{time}{skew}")
}

/// Tekst wyniku wersji albo aktywności (komunikat w oknie głównym).
fn info_text(ev: &Event) -> Option<String> {
    match ev {
        Event::SoftwareVersion {
            jid,
            name,
            version,
            os,
        } => Some(if name.is_empty() && version.is_empty() {
            tr!(
                "Brak danych o wersji oprogramowania kontaktu {jid}.",
                jid = jid
            )
        } else {
            let os = if os.is_empty() {
                String::new()
            } else {
                format!(", {}", tr!("system: {os}", os = os))
            };
            {
                let app = tr!(
                    "{jid} – program: {name} {version}",
                    jid = jid,
                    name = name,
                    version = version
                );
                format!("{app}{os}")
            }
        }),
        Event::LastActivity {
            jid,
            seconds,
            status,
        } => {
            let online = jid.contains('/');
            let when = match (seconds, online) {
                (Some(0), true) => tr!("aktywny teraz"),
                (Some(s), true) => tr!("bezczynny od {time}", time = duration_text(*s)),
                (Some(s), false) => tr!("rozłączony {time} temu", time = duration_text(*s)),
                (None, _) => tr!("brak danych"),
            };
            let status = if status.is_empty() {
                String::new()
            } else {
                format!(" („{status}”)")
            };
            Some(tr!("Ostatnia aktywność {jid}: {when}", jid = jid, when = when) + &status)
        }
        Event::EntityTime { jid, utc, offset } => Some(entity_time_text(jid, *utc, *offset)),
        _ => None,
    }
}

// ---------------------------------------------------------------- okna

/// Okno z listy [`WINDOWS`] (inne moduły: import/eksport, lista zadań).
pub(crate) fn open_window(app: &AppHandle, label: &str) -> Result<(), String> {
    open(app, label)
}

fn open(app: &AppHandle, label: &str) -> Result<(), String> {
    let (_, title, size) = WINDOWS
        .iter()
        .find(|(l, _, _)| *l == label)
        .ok_or_else(|| tr!("Nieznane okno"))?;
    let win = crate::platform::Win {
        label,
        title: &hejka_core::i18n::tr(title),
        url: format!("{label}.html"),
        size: *size,
        min_size: (size.0.min(400.0), size.1.min(280.0)),
    };
    crate::platform::open(app, win, true).map(|_| ())
}

/// Okno usług z celem (konto, adres); otwarte okno dostaje nowy cel zdarzeniem.
#[tauri::command]
pub async fn open_service(
    app: AppHandle,
    window: String,
    target: Option<Target>,
) -> Result<(), String> {
    if !matches!(
        window.as_str(),
        "disco" | "search" | "register" | "favorites" | "adhoc"
    ) {
        return Err(tr!("Nieznane okno"));
    }
    let target = target.unwrap_or_default();
    lock(&app.state::<Services>().targets).insert(window.clone(), target.clone());
    let _ = crate::platform::emit_to(&app, &window, "service-target", target);
    open(&app, &window)
}

#[tauri::command]
pub fn service_target(services: State<'_, Services>, window: String) -> Option<Target> {
    lock(&services.targets).get(&window).cloned()
}

/// Konta połączone (id, adres) – wybór konta w oknach usług.
#[tauri::command]
pub fn online_accounts(state: State<'_, AppState>, net: State<'_, Net>) -> Vec<(u32, String)> {
    let model = net.model();
    state
        .accounts()
        .into_iter()
        .filter(|a| {
            matches!(
                model.conn.get(&AccountId(a.id)),
                Some(crate::model::ConnState::Online { .. })
            )
        })
        .map(|a| (a.id, a.jid))
        .collect()
}

// ---------------------------------------------------------------- podpowiedź kontaktu

/// Dane podpowiedzi kontaktu (wzór `frmTooltip`).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ContactTip {
    jid: String,
    name: String,
    subscription: contact::Subscription,
    resources: Vec<(String, Availability, String, i8)>,
    /// Dopiski wtyczek: nazwa wtyczki i tekst (w oknie tylko jako tekst).
    plugins: Vec<crate::plugins::TipLine>,
}

#[tauri::command]
pub fn contact_tip(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
) -> Result<Option<ContactTip>, String> {
    let account = account_id(&state, account)?;
    let jid = bare_jid(&jid)?;
    let model = net.model();
    let plugins = app_plugins_tips(&app, account.0, &jid);
    Ok(model.roster.get(account, &jid).map(|c| ContactTip {
        name: model.roster.display_name(account, &jid),
        subscription: c.subscription,
        resources: model.roster.resources(account, &jid),
        plugins,
        jid,
    }))
}

/// Zasób kontaktu do wyboru rozmowy (dwuklik i menu kontaktu).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ChatResource {
    resource: String,
    availability: Availability,
    status: String,
    priority: i8,
}

/// Cele rozmowy z kontaktem: `open` – zakładka z kontaktem (bez zasobu) jest otwarta; `resources`
/// – dostępne zasoby, najwyższy priorytet pierwszy (domyślny).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ChatTargets {
    open: bool,
    resources: Vec<ChatResource>,
}

/// Do dwukliku i menu kontaktu (wzór: przy kilku zasobach wybór zasobu rozmowy).
#[tauri::command]
pub fn contact_chat_targets(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
) -> Result<ChatTargets, String> {
    let account = account_id(&state, account)?;
    let jid = bare_jid(&jid)?;
    let model = net.model();
    Ok(chat_targets(&model, account, &jid))
}

fn chat_targets(model: &crate::model::Model, account: AccountId, jid: &str) -> ChatTargets {
    ChatTargets {
        open: model
            .chats
            .iter()
            .any(|c| c.account == account.0 && c.jid == jid),
        resources: model
            .roster
            .resources(account, jid)
            .into_iter()
            .map(|(resource, availability, status, priority)| ChatResource {
                resource,
                availability,
                status,
                priority,
            })
            .collect(),
    }
}

/// Dopiski wtyczek (API 2, `contact-tooltip`) w podpowiedzi kontaktu.
fn app_plugins_tips(app: &AppHandle, account: u32, jid: &str) -> Vec<crate::plugins::TipLine> {
    app.try_state::<crate::plugins::Plugins>()
        .map(|p| p.tips_for(account, jid))
        .unwrap_or_default()
}

// ---------------------------------------------------------------- centrum akcji

/// Kontakt znaleziony w centrum akcji.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct FoundContact {
    account: u32,
    jid: String,
    name: String,
    availability: Availability,
    status: String,
}

/// Najwięcej wyników centrum akcji.
const MAX_FOUND: usize = 50;

/// Kontakty pasujące do tekstu (nazwa albo adres), dostępni pierwsi.
#[tauri::command]
pub fn contacts_find(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    text: String,
) -> Vec<FoundContact> {
    let text: String = text.chars().take(256).collect();
    let opts = hejka_core::roster::ViewOptions {
        show_offline: true,
        sort: &[
            hejka_core::roster::SortKey::Status,
            hejka_core::roster::SortKey::Name,
        ],
        filter: Some(&text)
            .filter(|t| !t.trim().is_empty())
            .map(String::as_str),
        ..Default::default()
    };
    let mut out: Vec<FoundContact> = Vec::new();
    for g in net.model().roster.view(&opts) {
        for c in g.contacts {
            if !out.iter().any(|f| f.account == c.account && f.jid == c.jid) {
                out.push(FoundContact {
                    account: c.account,
                    jid: c.jid,
                    name: c.name,
                    availability: c.availability,
                    status: c.status,
                });
            }
        }
    }
    sort_found(&mut out, &net.model(), state.chat_settings().contact_sort);
    out.truncate(MAX_FOUND);
    out
}

/// Sortowanie centrum akcji: „Stan” – dostępni pierwsi; „Ostatnie rozmowy” – otwarte zakładki,
/// potem lista ostatnich rozmów (etap 11), reszta alfabetycznie; pozostałe – alfabetycznie.
fn sort_found(out: &mut [FoundContact], m: &crate::model::Model, sort: ContactSort) {
    let name =
        |a: &FoundContact, b: &FoundContact| a.name.to_lowercase().cmp(&b.name.to_lowercase());
    match sort {
        ContactSort::Status => out.sort_by(|a, b| {
            hejka_core::roster::availability_rank(a.availability)
                .cmp(&hejka_core::roster::availability_rank(b.availability))
                .then_with(|| name(a, b))
        }),
        ContactSort::Recent => {
            // Klucz: 0 – otwarta zakładka (od najnowszej), 1 – czas ostatniej rozmowy, 2 – reszta.
            let rank = |f: &FoundContact| -> (u8, i64) {
                let a = AccountId(f.account);
                if let Some(i) = m
                    .chats
                    .iter()
                    .rposition(|c| c.account == f.account && c.jid == f.jid)
                {
                    return (0, -(i as i64));
                }
                match m.recent.get(a, &f.jid) {
                    Some(e) => (1, -e.time),
                    None => (2, 0),
                }
            };
            out.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| name(a, b)));
        }
        ContactSort::Name | ContactSort::Network | ContactSort::Favorites => out.sort_by(name),
    }
}

// ---------------------------------------------------------------- adresy i wlepki

/// Najdłuższy adres do otwarcia w przeglądarce.
const MAX_URL: usize = 2048;
/// Wlepki (centrum akcji): najwięcej i najdłuższa (znaki).
const MAX_NOTES: usize = 100;
const MAX_NOTE: usize = 4096;
const NOTES_FILE: &str = "notes.json";

/// Adres do otwarcia: tylko `http`/`https`, bez odstępów i znaków sterujących.
pub(crate) fn check_url(url: &str) -> Result<String, String> {
    let url = url.trim();
    let lower = url.to_ascii_lowercase();
    let scheme = ["http://", "https://"]
        .iter()
        .find(|s| lower.starts_with(**s))
        .ok_or_else(|| tr!("Można otwierać tylko adresy http:// i https://"))?;
    if url.len() > MAX_URL
        || url.len() == scheme.len()
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(tr!("Nieprawidłowy adres"));
    }
    Ok(url.to_owned())
}

/// Otwiera adres w przeglądarce systemu (odnośniki w rozmowie, wyszukiwarki centrum akcji).
#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = check_url(&url)?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| tr!("Nie można otworzyć przeglądarki: {error}", error = e))
}

// Wyszukiwarki centrum akcji – na podstawie AQQ-RS (`app/src/find_action.rs`), MIT.

/// Najdłuższe zapytanie do wyszukiwarki (znaki).
const MAX_QUERY: usize = 1000;

/// Wyszukiwarki trybu „Szukaj”: nazwa, opis, strona główna, adres wyszukiwania (zapytanie na końcu).
const ENGINES: [(&str, &str, &str, &str); 5] = [
    (
        tr_mark!("Wyszukiwarka Google"),
        tr_mark!("Wyszukaj w Google"),
        "https://www.google.pl",
        "https://www.google.pl/search?q=",
    ),
    (
        "Wikipedia",
        tr_mark!("Encyklopedia internetowa"),
        "https://pl.wikipedia.org",
        "https://pl.wikipedia.org/wiki/Specjalna:Szukaj?search=",
    ),
    (
        tr_mark!("Serwis YouTube"),
        tr_mark!("Wyszukaj filmy"),
        "https://www.youtube.com",
        "https://www.youtube.com/results?search_query=",
    ),
    (
        "Allegro.pl",
        tr_mark!("Wyszukaj na aukcjach"),
        "https://allegro.pl",
        "https://allegro.pl/listing?string=",
    ),
    (
        "Ceneo.pl",
        tr_mark!("Porównywarka cen"),
        "https://www.ceneo.pl",
        "https://www.ceneo.pl/;szukaj-",
    ),
];

/// Kodowanie zapytania w adresie (RFC 3986, spacje jako `+`).
fn encode_query(q: &str) -> String {
    let mut out = String::new();
    for b in q.trim().bytes() {
        match b {
            b' ' => out.push('+'),
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Adres wyszukiwarki: pusty tekst – strona główna.
fn engine_url(engine: usize, text: &str) -> Result<String, String> {
    if text.chars().count() > MAX_QUERY || text.chars().any(|c| c.is_control() && c != '\n') {
        return Err(tr!("Nieprawidłowy tekst do wyszukania"));
    }
    let e = ENGINES
        .get(engine)
        .ok_or_else(|| tr!("Nieznana wyszukiwarka"))?;
    Ok(if text.trim().is_empty() {
        e.2.to_owned()
    } else {
        format!("{}{}", e.3, encode_query(&text.replace('\n', " ")))
    })
}

#[derive(Serialize)]
pub struct Engine {
    name: String,
    description: String,
}

#[tauri::command]
pub fn web_engines() -> Vec<Engine> {
    ENGINES
        .iter()
        .map(|e| Engine {
            name: hejka_core::i18n::tr(e.0),
            description: hejka_core::i18n::tr(e.1),
        })
        .collect()
}

/// Wyszukiwanie w internecie (centrum akcji, tryb „Szukaj”).
#[tauri::command]
pub fn web_search(app: AppHandle, engine: usize, text: String) -> Result<(), String> {
    open_url(app, engine_url(engine, &text)?)
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Notes {
    #[serde(default)]
    notes: Vec<String>,
}

/// Wlepka: bez znaków sterujących (oprócz nowego wiersza), przycięta, do [`MAX_NOTE`] znaków.
fn clean_notes(list: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in list {
        let n: String = n
            .chars()
            .filter(|c| *c == '\n' || !c.is_control())
            .take(MAX_NOTE)
            .collect();
        let n = n.trim().to_owned();
        if !n.is_empty() && !out.contains(&n) && out.len() < MAX_NOTES {
            out.push(n);
        }
    }
    out
}

#[tauri::command]
pub fn notes_list(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let loaded: hejka_core::store::Loaded<Notes> =
        hejka_core::store::load_or_default(&state.data_path(NOTES_FILE))
            .map_err(|e| e.to_string())?;
    Ok(clean_notes(loaded.value.notes))
}

/// Zapisuje wlepki (zapis atomowy); zwraca listę po oczyszczeniu.
#[tauri::command]
pub fn notes_save(state: State<'_, AppState>, notes: Vec<String>) -> Result<Vec<String>, String> {
    if notes.len() > MAX_NOTES * 2 {
        return Err(tr!("Za dużo wlepek"));
    }
    let notes = clean_notes(notes);
    hejka_core::store::save_json(
        &state.data_path(NOTES_FILE),
        &Notes {
            notes: notes.clone(),
        },
    )
    .map_err(|e| e.to_string())?;
    Ok(notes)
}

// ---------------------------------------------------------------- dymki

/// Pokazuje dymek powiadomienia (gdy włączone) i gra dźwięk „notification”; `false` – dymka nie ma
/// (wyłączone dymki, Android bez zgody na powiadomienia).
pub fn popup(app: &AppHandle, title: &str, text: &str, chat: Option<(u32, String)>) -> bool {
    let settings = app.state::<AppState>().settings().notify;
    if !settings.popups {
        return false;
    }
    let view = PopupView {
        title: contact::clean_text(title, 120),
        text: contact::clean_text(
            &hejka_core::recent::image_marks_as_text(text),
            MAX_POPUP_TEXT,
        ),
        seconds: settings.seconds,
        account: chat.as_ref().map(|c| c.0),
        jid: chat.clone().map(|c| c.1),
    };
    *lock(&app.state::<Services>().popup) = Some(view.clone());
    crate::addons::play(app, "notification");
    // Android: zamiast dymka – powiadomienie systemu (dotknięcie otwiera rozmowę).
    #[cfg(mobile)]
    let shown = crate::platform::notify(app, &view.title, &view.text, chat);
    #[cfg(desktop)]
    let shown = {
        // Dymek systemu (położenie i wygląd systemu); bez usługi powiadomień – własny w rogu ekranu.
        let system = settings.system
            && !crate::platform::test_own_popups()
            && crate::sysnotify::show(app, &view.title, &view.text, view.seconds, chat);
        if !system {
            popup_window(app, view);
        }
        true
    };
    shown
}

/// Komunikat wtyczki (akcja `notify`) – często jedyna odpowiedź na polecenie użytkownika (np. „losowanie
/// nie powiodło się”), więc nie może przepaść: dymek, a gdy go nie będzie (wyłączone dymki, Android bez
/// zgody na powiadomienia) albo program jest na ekranie telefonu (powiadomienie systemu to wtedy tylko ikonka
/// na pasku stanu) – pasek komunikatu w oknie głównym.
pub fn plugin_popup(app: &AppHandle, plugin: &str, title: &str, text: &str) {
    let text = plugin_popup_text(title, text);
    let on_screen = cfg!(mobile) && !crate::platform::in_background();
    if on_screen
        || !popup(
            app,
            &tr!("Wtyczka „{plugin}”", plugin = plugin),
            &text,
            None,
        )
    {
        let _ = app.emit(
            "notice",
            tr!("Wtyczka „{plugin}”: {text}", plugin = plugin, text = text),
        );
    }
}

/// Treść komunikatu wtyczki: tytuł i tekst w jednym wierszu (dymek i pasek łączą wiersze).
fn plugin_popup_text(title: &str, text: &str) -> String {
    let title = title.trim();
    if title.is_empty() {
        text.trim().to_owned()
    } else {
        format!("{title} – {}", text.trim())
    }
}

/// Dymek w rogu ekranu (tylko komputery).
#[cfg(desktop)]
fn popup_window(app: &AppHandle, view: PopupView) {
    if app.get_webview_window("popup").is_some() {
        let _ = app.emit_to("popup", "popup", view);
        return;
    }
    corner_window(
        app,
        "popup",
        "popup.html",
        &tr!("Powiadomienie"),
        POPUP,
        0.0,
    );
}

/// Małe okno bez ramki na wierzchu, w prawym dolnym rogu ekranu (dymek, przychodząca rozmowa – `calls.rs`).
/// Nie zabiera skupienia (pisanie w innym oknie trwa dalej).
#[cfg(desktop)]
pub(crate) fn corner_window(
    app: &AppHandle,
    label: &'static str,
    url: &'static str,
    title: &str,
    size: (f64, f64),
    lift: f64,
) {
    let app = app.clone();
    let title = title.to_owned();
    // Okno tworzone poza wywołaniem zdarzenia (pętla okien).
    tauri::async_runtime::spawn(async move {
        let b = WebviewWindowBuilder::new(&app, label, WebviewUrl::App(url.into()));
        let mut b = crate::i18n::with_language(b)
            .title(&title)
            .inner_size(size.0, size.1)
            .resizable(false)
            .focused(false)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true);
        // Linux: okno pokazywane dopiero po przypięciu do rogu (Wayland – layer-shell, przed
        // pierwszym pokazaniem).
        #[cfg(target_os = "linux")]
        {
            b = b.visible(false);
        }
        if let Ok(Some(m)) = app.primary_monitor() {
            let scale = m.scale_factor();
            let screen = m.size().to_logical::<f64>(scale);
            let pos = m.position().to_logical::<f64>(scale);
            b = b.position(
                pos.x + screen.width - size.0 - 16.0,
                pos.y + screen.height - size.1 - 56.0 - lift,
            );
        }
        match b.build() {
            #[cfg(target_os = "linux")]
            Ok(w) => {
                let shown = w.clone();
                let run = app.run_on_main_thread(move || {
                    // Wayland: położenie z `position` kompozytor pomija (dymek na środku ekranu) –
                    // przypięcie do prawego dolnego rogu; X11 – położenie z `position`.
                    if let Ok(gw) = shown.gtk_window() {
                        use gtk::prelude::Cast;
                        crate::layer_shell::pin_bottom_right(
                            gw.upcast_ref(),
                            POPUP_MARGIN,
                            POPUP_MARGIN + lift as i32,
                        );
                    }
                    let _ = shown.show();
                });
                if run.is_err() {
                    let _ = w.show();
                }
            }
            #[cfg(not(target_os = "linux"))]
            Ok(_) => {}
            Err(e) => {
                let _ = app.emit(
                    "notice",
                    tr!(
                        "Nie można pokazać okna „{title}”: {error}",
                        title = title,
                        error = e
                    ),
                );
            }
        }
    });
}

#[tauri::command]
pub fn popup_view(services: State<'_, Services>) -> Option<PopupView> {
    lock(&services.popup).clone()
}

/// Kliknięcie dymka: otwiera rozmowę.
#[tauri::command]
pub async fn popup_open(app: AppHandle) -> Result<(), String> {
    let view = lock(&app.state::<Services>().popup).take();
    crate::platform::close(&app, "popup");
    if let Some(PopupView {
        account: Some(account),
        jid: Some(jid),
        ..
    }) = view
    {
        return crate::net::chat_open(app, account, jid).await;
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
    Ok(())
}

/// Wiadomość przychodząca: dymek, gdy okno rozmów nie jest aktywne.
pub fn message_popup(app: &AppHandle, account: u32, jid: &str, body: &str) {
    let settings = app.state::<AppState>().settings().notify;
    if !settings.on_message {
        return;
    }
    let focused = crate::platform::is_focused(app, "chat");
    if focused {
        return;
    }
    let name = app
        .state::<Net>()
        .model()
        .roster
        .display_name(AccountId(account), jid);
    // Telefon: powiadomienie rozmowy z nadawcą, treścią, awatarem i odpowiedzią (etap 12d M1.3).
    #[cfg(mobile)]
    {
        if !settings.popups {
            return;
        }
        crate::addons::play(app, "notification");
        let title = contact::clean_text(&name, 120);
        let text = contact::clean_text(
            &hejka_core::recent::image_marks_as_text(body),
            MAX_POPUP_TEXT,
        );
        crate::platform::notify_message(
            app,
            crate::platform::MessageNote {
                account,
                jid,
                title: &title,
                sender: &title,
                text: &text,
                avatar: crate::files::avatar_path(app, jid),
                room: false,
                show_content: settings.lock_screen_content,
            },
        );
    }
    #[cfg(desktop)]
    popup(app, &name, body, Some((account, jid.to_owned())));
}

/// Kontakt dostępny: dymek dla „Daj mi znać” (jednorazowo) albo dla wszystkich (opcja),
/// bez dymków tuż po połączeniu.
pub fn online_popup(app: &AppHandle, account: u32, jid: &str) {
    let state = app.state::<AppState>();
    let key = jid.to_lowercase();
    let marked = state.settings().marks.notify_online.contains(&key);
    if marked {
        let _ = state.edit_settings(|s| s.marks.notify_online.retain(|j| *j != key));
        app.state::<Net>().model().add_event(
            AccountId(account),
            hejka_core::events::EventKind::Online,
            jid,
            &tr!("Kontakt jest już dostępny („Daj mi znać”)"),
            None,
            crate::net::now(),
        );
        let _ = app.emit("roster-changed", ());
    } else {
        let quiet = lock(&app.state::<Services>().online_since)
            .get(&AccountId(account))
            .is_some_and(|t| t.elapsed() < QUIET_AFTER_LOGIN);
        if quiet || !state.settings().notify.on_online {
            return;
        }
    }
    let net = app.state::<Net>();
    let (name, status) = {
        let model = net.model();
        let name = model.roster.display_name(AccountId(account), jid);
        let (a, s) = model.roster.presence(AccountId(account), jid);
        (name, if s.is_empty() { state_name(a) } else { s })
    };
    popup(
        app,
        &tr!("{name} jest dostępny(-a)", name = name),
        &status,
        Some((account, jid.to_owned())),
    );
}

fn state_name(a: Availability) -> String {
    match a {
        Availability::Available => tr!("Połączony"),
        Availability::Chatty => tr!("Wolny"),
        Availability::Away => tr!("Oddalony"),
        Availability::ExtendedAway => tr!("Nieobecny"),
        Availability::Busy => tr!("Nie przeszkadzać"),
        Availability::Invisible => tr!("Niewidoczny"),
        Availability::Unavailable => tr!("Rozłączony"),
    }
}

// ---------------------------------------------------------------- połączenie konta

/// Konto połączone: wyciszenie dymków na chwilę i wejście do ulubionych pokoi.
pub fn account_online(app: &AppHandle, account: AccountId) {
    lock(&app.state::<Services>().online_since).insert(account, Instant::now());
    crate::links::account_online(app);
    let state = app.state::<AppState>();
    let Some((acc, _)) = state.account_with_password(account) else {
        return;
    };
    let local = acc.jid.split('@').next().unwrap_or("").to_owned();
    for fav in state.settings().favorite_rooms {
        if !joins_favorite(&acc, &fav) || app.state::<Net>().model().is_room(account, &fav.room) {
            continue;
        }
        let nick = if fav.nick.is_empty() {
            local.clone()
        } else {
            fav.nick
        };
        crate::rooms::join_quietly(app, account, &fav.room, &nick);
    }
}

/// Czy konto po połączeniu wchodzi do ulubionego pokoju: pokoje Jabbera z „Wchodź automatycznie”
/// – tylko konta Jabbera (sieć z wtyczki, np. GG, nie ma pokojów XMPP; wcześniej każde ulubione
/// dawało na koncie GG komunikat „ta funkcja nie jest jeszcze dostępna”).
fn joins_favorite(
    acc: &hejka_core::account::Account,
    fav: &hejka_core::settings::FavoriteRoom,
) -> bool {
    fav.autojoin && acc.protocol.is_none()
}

/// Opis ustawiony przez użytkownika trafia na listę zapamiętanych (gdy włączone).
pub fn remember_status(state: &AppState, status: &str) {
    let status = contact::clean_status(status);
    if status.trim().is_empty() || !state.settings().statuses.remember {
        return;
    }
    let _ = state.edit_settings(|s| {
        s.statuses.recent.retain(|x| *x != status);
        s.statuses.recent.insert(0, status);
    });
}

// ---------------------------------------------------------------- zdarzenia

/// Zdarzenie usług z modelu → okna.
pub fn emit(app: &AppHandle, account: u32, ev: Event) {
    let services = app.state::<Services>();
    if let Some(text) = info_text(&ev) {
        let _ = app.emit("notice", text);
        return;
    }
    let payload = match ev {
        Event::CertificateUntrusted(info) => {
            *lock(&services.cert) =
                Some((AccountId(account), CertView::new(AccountId(account), *info)));
            let _ = crate::platform::emit_to(app, "cert", "cert-pending", ());
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = open(&app, "cert") {
                    let _ = app.emit("notice", e);
                }
            });
            return;
        }
        Event::PasswordChanged => {
            let secret = lock(&services.new_password).remove(&AccountId(account));
            let saved = secret
                .map(|s| {
                    app.state::<AppState>()
                        .replace_saved_password(AccountId(account), s)
                })
                .transpose();
            let text = match saved {
                Ok(Some(true)) => tr!("Hasło zostało zmienione na serwerze i zapamiętane."),
                Ok(_) => tr!("Hasło zostało zmienione na serwerze."),
                Err(e) => tr!(
                    "Hasło zostało zmienione na serwerze, ale nie udało się go zapamiętać: {error}",
                    error = e
                ),
            };
            let _ = app.emit("notice", text);
            return;
        }
        Event::QueryFailed {
            ref jid,
            query: Query::Unregister,
            ref reason,
        } if unregister_answer(app, account, jid, Some(reason)) => return,
        Event::Unregistered { ref service } if unregister_answer(app, account, service, None) => {
            return;
        }
        Event::QueryFailed { jid, query, reason } => match query {
            Query::Version | Query::LastActivity | Query::Time => {
                let text = match query {
                    Query::Version => tr!(
                        "Nie udało się pobrać wersji programu {jid}: {reason}",
                        jid = jid,
                        reason = reason
                    ),
                    Query::Time => tr!(
                        "Nie udało się pobrać czasu {jid}: {reason}",
                        jid = jid,
                        reason = reason
                    ),
                    _ => tr!(
                        "Nie udało się pobrać ostatniej aktywności {jid}: {reason}",
                        jid = jid,
                        reason = reason
                    ),
                };
                let _ = app.emit("notice", text);
                return;
            }
            _ => ServicePayload::Failed {
                account,
                jid,
                query,
                reason,
            },
        },
        Event::DiscoInfo {
            jid,
            node,
            identities,
            features,
            extended,
        } => ServicePayload::DiscoInfo {
            account,
            jid,
            node,
            identities,
            features,
            extended,
        },
        Event::DiscoItems { jid, node, items } => ServicePayload::DiscoItems {
            account,
            jid,
            node,
            items,
        },
        Event::SearchForm {
            service,
            form,
            legacy,
        } => ServicePayload::SearchForm {
            account,
            jid: service,
            form,
            legacy,
        },
        Event::SearchResults { service, results } => ServicePayload::SearchResults {
            account,
            jid: service,
            columns: results.columns,
            rows: results.rows,
        },
        Event::RegistrationForm {
            service,
            form,
            registered,
            legacy,
        } => ServicePayload::RegistrationForm {
            account,
            jid: service,
            form,
            registered,
            legacy,
        },
        Event::Registered { service } => ServicePayload::Registered {
            account,
            jid: service,
        },
        Event::Unregistered { service } => ServicePayload::Unregistered {
            account,
            jid: service,
        },
        Event::AdHoc {
            jid,
            node,
            session,
            status,
            actions,
            default,
            notes,
            form,
        } => ServicePayload::AdHoc {
            account,
            jid,
            node,
            session,
            status,
            actions,
            default,
            notes,
            form,
        },
        Event::AdHocFailed { jid, node, reason } => ServicePayload::AdHocFailed {
            account,
            jid,
            node,
            reason,
        },
        _ => return,
    };
    let _ = app.emit("service-event", payload);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cele rozmowy: zasoby po priorytecie, zakładka kontaktu otwarta albo nie.
    #[test]
    fn chat_targets_by_priority() {
        let mut m = crate::model::Model::default();
        let a = AccountId(1);
        m.roster.replace(
            a,
            vec![contact::Contact::new(
                "ola@x".into(),
                None,
                Vec::<String>::new(),
                contact::Subscription::Both,
                false,
            )],
        );
        m.roster
            .set_presence(a, "ola@x", "Dom", Availability::Available, "", 1);
        m.roster
            .set_presence(a, "ola@x", "Praca", Availability::Away, "", 9);
        m.roster
            .set_presence(a, "ola@x", "Stary", Availability::Unavailable, "", 50);
        let t = chat_targets(&m, a, "ola@x");
        assert!(!t.open);
        let names: Vec<&str> = t.resources.iter().map(|r| r.resource.as_str()).collect();
        assert_eq!(names, ["Praca", "Dom"]);
        m.open_chat(a, "ola@x/Praca");
        assert!(!chat_targets(&m, a, "ola@x").open);
        m.open_chat(a, "ola@x");
        assert!(chat_targets(&m, a, "ola@x").open);
    }

    /// Ulubione pokoje Jabbera – tylko konta Jabbera, nie konto sieci z wtyczki (GG).
    #[test]
    fn favorite_rooms_only_for_jabber_accounts() {
        let acc = |protocol: Option<&str>| {
            serde_json::from_value::<hejka_core::account::Account>(serde_json::json!({
                "id": 1, "jid": "a@b.pl", "protocol": protocol
            }))
            .unwrap()
        };
        let fav = |autojoin| hejka_core::settings::FavoriteRoom {
            room: "p@muc.b.pl".into(),
            autojoin,
            ..Default::default()
        };
        assert!(joins_favorite(&acc(None), &fav(true)));
        assert!(!joins_favorite(&acc(None), &fav(false)));
        assert!(!joins_favorite(&acc(Some("gg")), &fav(true)));
    }

    /// Komunikat wtyczki w jednym wierszu: tytuł i tekst (dymek i pasek nie pokazują podziału wierszy –
    /// wcześniej tytuł zlewał się z tekstem: „Losowanie rozmówcy GG Losowanie nie powiodło się”).
    #[test]
    fn plugin_popup_text_joins_title_and_text() {
        assert_eq!(
            plugin_popup_text("Losowanie rozmówcy GG", "Nie znaleziono nikogo."),
            "Losowanie rozmówcy GG – Nie znaleziono nikogo."
        );
        assert_eq!(plugin_popup_text("  ", " Tekst "), "Tekst");
    }

    #[test]
    fn action_centre_sorts_by_state_name_and_recent_chats() {
        use hejka_core::recent::{Bump, Note, RecentKind};
        let f = |jid: &str, name: &str, availability| FoundContact {
            account: 1,
            jid: jid.into(),
            name: name.into(),
            availability,
            status: String::new(),
        };
        let mut list = vec![
            f("a@x", "Adam", Availability::Unavailable),
            f("b@x", "Bea", Availability::Available),
            f("c@x", "Cezary", Availability::Unavailable),
            f("d@x", "Dorota", Availability::Unavailable),
        ];
        let mut m = crate::model::Model::default();
        let names = |l: &[FoundContact]| l.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
        sort_found(&mut list, &m, ContactSort::Status);
        assert_eq!(names(&list), ["Bea", "Adam", "Cezary", "Dorota"]);
        sort_found(&mut list, &m, ContactSort::Name);
        assert_eq!(names(&list), ["Adam", "Bea", "Cezary", "Dorota"]);
        // Otwarta zakładka pierwsza, potem ostatnie rozmowy od najnowszej, reszta alfabetycznie.
        m.open_chat(AccountId(1), "d@x");
        for (jid, time) in [("a@x", 10), ("c@x", 20)] {
            let note = Note {
                kind: RecentKind::Chat,
                time,
                outgoing: true,
                body: Some("x"),
                sender: "",
                bump: Bump::None,
            };
            m.recent.note(AccountId(1), jid, note);
        }
        sort_found(&mut list, &m, ContactSort::Recent);
        assert_eq!(names(&list), ["Dorota", "Cezary", "Adam", "Bea"]);
    }

    #[test]
    fn service_addresses_are_checked() {
        assert_eq!(service_jid(" Gg.Serwer.pl ").unwrap(), "gg.serwer.pl");
        assert_eq!(service_jid("ola@x.pl/Dom").unwrap(), "ola@x.pl/Dom");
        assert!(service_jid("").is_err());
        assert!(service_jid("zły adres").is_err());
        assert!(clean_node(Some("a\u{7}".into())).is_err());
        assert_eq!(clean_node(Some("  ".into())).unwrap(), None);
    }

    #[test]
    fn adhoc_steps_are_checked() {
        let ok = check_adhoc(" motd ".into(), None, AdHocAction::Execute).unwrap();
        assert_eq!(ok, ("motd".to_owned(), None));
        assert!(check_adhoc(" ".into(), None, AdHocAction::Execute).is_err());
        assert!(check_adhoc("n".into(), None, AdHocAction::Complete).is_err());
        assert!(check_adhoc("n".into(), Some("s\n".into()), AdHocAction::Next).is_err());
        assert!(check_adhoc("n".into(), Some("s".repeat(300)), AdHocAction::Next).is_err());
        assert!(check_adhoc("n".into(), Some("s1".into()), AdHocAction::Cancel).is_ok());
    }

    #[test]
    fn form_answers_are_limited() {
        let ok = vec![("nick".to_owned(), vec!["ola".to_owned()])];
        assert!(check_answer(&ok).is_ok());
        assert!(check_answer(&[(String::new(), vec![])]).is_err());
        assert!(check_answer(&[("a\nb".into(), vec![])]).is_err());
        let long = "x".repeat(hejka_core::room::MAX_FIELD_TEXT + 1);
        assert!(check_answer(&[("nick".into(), vec![long])]).is_err());
        let many: Vec<_> = (0..=hejka_core::room::MAX_FIELDS)
            .map(|i| (format!("f{i}"), vec![]))
            .collect();
        assert!(check_answer(&many).is_err());
    }

    #[test]
    fn urls_and_notes_are_checked() {
        assert_eq!(
            check_url(" https://example.org/a?b=c ").unwrap(),
            "https://example.org/a?b=c"
        );
        for bad in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "https://",
            "http://a b",
            "ftp://x",
        ] {
            assert!(check_url(bad).is_err(), "{bad}");
        }
        assert!(check_url(&format!("https://x/{}", "a".repeat(MAX_URL))).is_err());
        let notes = clean_notes(vec![
            " Dzień dobry \u{7}".into(),
            "Dzień dobry".into(),
            "  ".into(),
            "a\nb".into(),
        ]);
        assert_eq!(notes, ["Dzień dobry", "a\nb"]);
        assert_eq!(
            clean_notes(vec!["x".repeat(MAX_NOTE + 5)])[0]
                .chars()
                .count(),
            MAX_NOTE
        );
    }

    #[test]
    fn search_addresses() {
        assert_eq!(engine_url(0, "  ").unwrap(), "https://www.google.pl");
        assert_eq!(
            engine_url(0, "ala ma kota&x").unwrap(),
            "https://www.google.pl/search?q=ala+ma+kota%26x"
        );
        assert!(
            engine_url(2, "żółw")
                .unwrap()
                .ends_with("%C5%BC%C3%B3%C5%82w")
        );
        assert!(engine_url(9, "x").is_err());
        assert!(engine_url(0, &"x".repeat(MAX_QUERY + 1)).is_err());
        assert!(engine_url(0, "a\u{7}").is_err());
        for i in 0..ENGINES.len() {
            assert!(check_url(&engine_url(i, "test").unwrap()).is_ok());
        }
    }

    #[test]
    fn info_texts() {
        let v = Event::SoftwareVersion {
            jid: "ola@x/Dom".into(),
            name: "Hejka IM".into(),
            version: "0.1".into(),
            os: "Linux".into(),
        };
        assert_eq!(
            info_text(&v).unwrap(),
            "ola@x/Dom – program: Hejka IM 0.1, system: Linux"
        );
        let last = |jid: &str, s| Event::LastActivity {
            jid: jid.into(),
            seconds: Some(s),
            status: String::new(),
        };
        assert!(
            info_text(&last("ola@x/Dom", 0))
                .unwrap()
                .ends_with("aktywny teraz")
        );
        assert!(
            info_text(&last("ola@x", 7500))
                .unwrap()
                .ends_with("rozłączony 2 godz. 5 min temu")
        );
        assert_eq!(duration_text(90_000), "1 dn. 1 godz.");
    }
}
