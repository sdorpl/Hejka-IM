//! Źródła powiadomień (etap 10; wzór: okno „Źródła powiadomień” `frmSourceAdd` – „RSS lub Atom”,
//! „Poczta”, Włącz/Wyłącz, Edycja, Usuń; edytory `frmSourceRSSEditor`, `frmSourceMailEditor`).
//! Kanały RSS/Atom i skrzynki IMAP sprawdzane co [`INTERVAL`] i na żądanie („Odśwież”); nowe wpisy
//! trafiają do widoku „Powiadomienia” jak wpisy źródeł wtyczek (rodzaj `news`, wtyczka [`PLUGIN`]).
//!
//! Granice danych: lista w `news.json` (zapis atomowy; uszkodzonego pliku się nie nadpisuje),
//! najwyżej [`MAX_SOURCES`] źródeł, nazwa do 100 znaków, adres kanału – `http(s)://` do 2048 znaków,
//! serwer pocztowy – nazwa hosta, port 1–65535, login do 256 znaków; hasło skrzynki – w sekretach,
//! nie w `news.json` ani w komunikatach. Pobieranie – klient HTTP programu (pośrednik, limity, bez
//! sieci lokalnej) i `hejka-xmpp::news`.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::Duration;

use hejka_core::account::Secret;
use hejka_xmpp::news::{self, Mailbox};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::net::{Net, lock};
use crate::state::AppState;

/// Wtyczka wpisów wbudowanych źródeł (wpisy w `events.json` mają pole `plugin`).
pub const PLUGIN: &str = "hejka";
const FILE: &str = "news.json";
pub const MAX_SOURCES: usize = 32;
/// Co tyle sprawdzane są źródła.
const INTERVAL: Duration = Duration::from_secs(15 * 60);
/// Odstęp na telefonie w tle – bateria; zaległe sprawdzenie robi powrót na ekran ([`on_visible`]).
const BACKGROUND_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// Zapamiętane wpisy kanału (żeby stare nie wracały jako nowe).
const MAX_SEEN: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Rss,
    Mail,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default = "yes")]
    pub tls: bool,
    #[serde(default)]
    pub user: String,
    /// Ostatni błąd sprawdzenia (pusty – w porządku).
    #[serde(default)]
    pub error: String,
    /// Liczba nieprzeczytanych w skrzynce przy ostatnim sprawdzeniu.
    #[serde(default)]
    pub unseen: usize,
    #[serde(default, skip_serializing)]
    pub has_password: bool,
    #[serde(default)]
    seen: Vec<String>,
    #[serde(default)]
    mail_last: Option<(u32, u32)>,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Config {
    #[serde(default)]
    sources: Vec<Source>,
}

#[derive(Default)]
pub struct News {
    /// Czas ostatniego sprawdzenia według zegara (sekundy; 0 – jeszcze nie było).
    last: Mutex<i64>,
    config: Mutex<Option<Config>>,
    /// Trwające sprawdzanie (jedno naraz).
    busy: Mutex<bool>,
    /// Plik źródeł uszkodzony – nie zapisujemy go.
    locked: Mutex<bool>,
}

fn path(app: &AppHandle) -> std::path::PathBuf {
    app.state::<AppState>().data_path(FILE)
}

fn load(app: &AppHandle) -> Config {
    let news = app.state::<News>();
    let mut g = lock(&news.config);
    if let Some(c) = g.as_ref() {
        return c.clone();
    }
    let c = match hejka_core::store::load_json::<Config>(&path(app)) {
        Ok(c) => c.unwrap_or_default(),
        Err(e) => {
            *lock(&news.locked) = true;
            let _ = app.emit(
                "notice",
                tr!(
                    "Plik źródeł powiadomień jest uszkodzony: {error}",
                    error = e
                ),
            );
            Config::default()
        }
    };
    let mut c = c;
    c.sources.retain(|s| validate(s).is_ok());
    c.sources.truncate(MAX_SOURCES);
    *g = Some(c.clone());
    c
}

fn save(app: &AppHandle, c: Config) -> Result<(), String> {
    let news = app.state::<News>();
    if *lock(&news.locked) {
        return Err(tr!(
            "Plik źródeł powiadomień jest uszkodzony – zmiany nie zostaną zapisane."
        ));
    }
    hejka_core::store::save_json(&path(app), &c).map_err(|e| e.to_string())?;
    *lock(&news.config) = Some(c);
    let _ = app.emit("news-sources-changed", ());
    Ok(())
}

fn host_ok(h: &str) -> bool {
    !h.is_empty()
        && h.len() <= 253
        && h.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// Sprawdzenie źródła od okna albo z pliku.
pub fn validate(s: &Source) -> Result<(), String> {
    if !hejka_core::events::valid_news_source(&s.id) {
        return Err(tr!("Nieprawidłowy identyfikator źródła"));
    }
    let name = s.name.trim();
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err(tr!("Nazwa źródła musi mieć od 1 do 100 znaków"));
    }
    match s.kind {
        Kind::Rss => {
            let u = s.url.trim();
            let scheme = u.split_once("://").map(|(a, _)| a.to_ascii_lowercase());
            if u.len() > 2048
                || !matches!(scheme.as_deref(), Some("http" | "https"))
                || u.chars().any(|c| c.is_whitespace() || c.is_control())
            {
                return Err(tr!(
                    "Adres kanału musi zaczynać się od http:// albo https://"
                ));
            }
        }
        Kind::Mail => {
            if !host_ok(&s.host) || s.port == 0 {
                return Err(tr!("Podaj adres serwera poczty i port"));
            }
            if s.user.trim().is_empty()
                || s.user.len() > 256
                || s.user.chars().any(char::is_control)
            {
                return Err(tr!("Podaj nazwę użytkownika skrzynki"));
            }
        }
    }
    Ok(())
}

/// Lista źródeł dla okna (bez haseł, z informacją, czy hasło jest zapisane).
#[tauri::command]
pub fn news_sources(app: AppHandle) -> Vec<Source> {
    let state = app.state::<AppState>();
    load(&app)
        .sources
        .into_iter()
        .map(|mut s| {
            s.has_password = s.kind == Kind::Mail && state.mail_password(&s.id).is_some();
            s.seen.clear();
            s
        })
        .collect()
}

/// Dane źródła z okna (dodanie albo edycja).
#[derive(Debug, Deserialize)]
pub struct SourceDraft {
    pub id: Option<String>,
    pub kind: Kind,
    pub name: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default = "yes")]
    pub tls: bool,
    #[serde(default)]
    pub user: String,
}

/// Dodaje albo zmienia źródło; `password` – nowe hasło skrzynki (puste – bez zmiany).
#[tauri::command]
pub fn news_source_save(
    app: AppHandle,
    source: SourceDraft,
    password: String,
) -> Result<String, String> {
    let mut c = load(&app);
    let id = match &source.id {
        Some(id) => {
            if !c.sources.iter().any(|s| &s.id == id) {
                return Err(tr!("Nie ma takiego źródła"));
            }
            id.clone()
        }
        None => {
            if c.sources.len() >= MAX_SOURCES {
                return Err(tr!("Najwyżej {max} źródeł powiadomień", max = MAX_SOURCES));
            }
            let prefix = match source.kind {
                Kind::Rss => "rss",
                Kind::Mail => "mail",
            };
            let taken: BTreeSet<&str> = c.sources.iter().map(|s| s.id.as_str()).collect();
            (1..)
                .map(|n| format!("{prefix}-{n}"))
                .find(|id| !taken.contains(id.as_str()))
                .unwrap_or_default()
        }
    };
    let old = c.sources.iter().find(|s| s.id == id).cloned();
    let s = Source {
        id: id.clone(),
        kind: source.kind,
        name: source.name.trim().to_owned(),
        enabled: old.as_ref().is_none_or(|o| o.enabled),
        url: source.url.trim().to_owned(),
        host: source.host.trim().to_ascii_lowercase(),
        port: source.port,
        tls: source.tls,
        user: source.user.trim().to_owned(),
        error: String::new(),
        unseen: 0,
        has_password: false,
        // Zmieniony adres albo skrzynka – od nowa.
        seen: old
            .as_ref()
            .filter(|o| o.url == source.url.trim())
            .map(|o| o.seen.clone())
            .unwrap_or_default(),
        mail_last: old
            .as_ref()
            .filter(|o| {
                o.host == source.host.trim().to_ascii_lowercase() && o.user == source.user.trim()
            })
            .and_then(|o| o.mail_last),
    };
    validate(&s)?;
    if s.kind == Kind::Mail {
        if !password.is_empty() {
            app.state::<AppState>().set_mail_password(&id, password)?;
        } else if app.state::<AppState>().mail_password(&id).is_none() {
            return Err(tr!("Podaj hasło skrzynki"));
        }
    }
    match c.sources.iter_mut().find(|x| x.id == id) {
        Some(x) => *x = s,
        None => c.sources.push(s),
    }
    save(&app, c)?;
    refresh(app, Some(id.clone()));
    Ok(id)
}

/// Włącza albo wyłącza źródło (wyłączone nie jest sprawdzane).
#[tauri::command]
pub fn news_source_enable(app: AppHandle, id: String, enabled: bool) -> Result<(), String> {
    let mut c = load(&app);
    let s = c
        .sources
        .iter_mut()
        .find(|s| s.id == id)
        .ok_or_else(|| tr!("Nie ma takiego źródła"))?;
    s.enabled = enabled;
    save(&app, c)?;
    if enabled {
        refresh(app, Some(id));
    }
    Ok(())
}

/// Usuwa źródło, jego hasło i wpisy w widoku „Powiadomienia”.
#[tauri::command]
pub fn news_source_remove(app: AppHandle, id: String) -> Result<(), String> {
    let mut c = load(&app);
    let before = c.sources.len();
    c.sources.retain(|s| s.id != id);
    if c.sources.len() == before {
        return Err(tr!("Nie ma takiego źródła"));
    }
    save(&app, c)?;
    let _ = app
        .state::<AppState>()
        .set_mail_password(&id, String::new());
    {
        let net = app.state::<Net>();
        let mut m = net.model();
        m.edit_events(|e| e.remove_news(PLUGIN, Some(&id)));
    }
    crate::recent::touch(&app);
    Ok(())
}

/// Sprawdzenie źródeł teraz („Odśwież” w widoku „Powiadomienia”).
#[tauri::command]
pub fn news_refresh(app: AppHandle) {
    refresh(app, None);
}

/// Okno „Źródła powiadomień”.
#[tauri::command]
pub async fn open_news_sources(app: AppHandle) -> Result<(), String> {
    let win = crate::platform::Win {
        label: "news-sources",
        title: &tr!("Źródła powiadomień"),
        url: "news-sources.html".into(),
        size: (626.0, 441.0),
        min_size: (480.0, 360.0),
    };
    crate::platform::open(&app, win, true).map(|_| ())
}

/// Sprawdza źródła co [`INTERVAL`] (pierwszy raz minutę po starcie).
pub fn start(app: &AppHandle) {
    let app = app.clone();
    // Osobny wątek z zegarem (jak automatyczne oddalenie, `auto.rs`); sprawdzanie – w tle Tauri.
    let _ = std::thread::Builder::new()
        .name("hejka-news".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(60));
            loop {
                let background = cfg!(mobile) && crate::platform::in_background();
                refresh_due(&app, background);
                std::thread::sleep(INTERVAL);
            }
        });
}

/// Telefon wrócił na ekran: sprawdzenie zaległe z czasu w tle.
#[cfg(mobile)]
pub fn on_visible(app: &AppHandle) {
    refresh_due(app, false);
}

fn refresh_due(app: &AppHandle, background: bool) {
    let last = *lock(&app.state::<News>().last);
    if crate::platform::network_online() && due(last, crate::net::now(), background) {
        refresh(app.clone(), None);
    }
}

/// Czy pora na sprawdzenie. Minuta zapasu – zegar wątku i czas ostatniego sprawdzenia nie idą równo;
/// czas z przyszłości (cofnięty zegar) nie wstrzymuje sprawdzania.
fn due(last: i64, now: i64, background: bool) -> bool {
    let every = if background {
        BACKGROUND_INTERVAL
    } else {
        INTERVAL
    };
    last == 0 || now < last || now - last >= every.as_secs() as i64 - 60
}

/// Sprawdzenie w tle: wszystkie włączone źródła albo jedno.
fn refresh(app: AppHandle, only: Option<String>) {
    {
        let news = app.state::<News>();
        let mut busy = lock(&news.busy);
        if *busy {
            return;
        }
        *busy = true;
        if only.is_none() {
            *lock(&news.last) = crate::net::now();
        }
    }
    tauri::async_runtime::spawn(async move {
        let list: Vec<Source> = load(&app)
            .sources
            .into_iter()
            .filter(|s| s.enabled && only.as_ref().is_none_or(|o| *o == s.id))
            .collect();
        for s in list {
            let result = check(&app, &s).await;
            apply(&app, &s.id, result);
        }
        *lock(&app.state::<News>().busy) = false;
        let _ = app.emit("news-sources-changed", ());
    });
}

/// Wynik sprawdzenia: nowe wpisy (tytuł, tekst, adres, czas) i stan źródła.
struct Checked {
    items: Vec<(String, String, String, Option<i64>)>,
    seen: Option<Vec<String>>,
    mail_last: Option<(u32, u32)>,
    unseen: usize,
}

async fn check(app: &AppHandle, s: &Source) -> Result<Checked, String> {
    match s.kind {
        Kind::Rss => {
            let opts = hejka_xmpp::http::Options {
                proxy: crate::services::network(app).proxy,
                allow_local: false,
                no_redirects: false,
                connect_to: None,
            };
            let feed = news::fetch_feed(&s.url, &opts).await?;
            let known: BTreeSet<&str> = s.seen.iter().map(String::as_str).collect();
            // Pierwsze pobranie: tylko trzy najnowsze wpisy (bez zasypania widoku).
            let first = s.seen.is_empty();
            let items: Vec<_> = feed
                .items
                .iter()
                .filter(|i| !known.contains(i.id.as_str()))
                .take(if first { 3 } else { news::MAX_ITEMS })
                .map(|i| (i.title.clone(), i.text.clone(), i.url.clone(), i.time))
                .collect();
            let mut seen: Vec<String> = feed.items.iter().map(|i| i.id.clone()).collect();
            seen.extend(
                s.seen
                    .iter()
                    .filter(|x| !seen.contains(x))
                    .cloned()
                    .collect::<Vec<_>>(),
            );
            seen.truncate(MAX_SEEN);
            Ok(Checked {
                items,
                seen: Some(seen),
                mail_last: None,
                unseen: 0,
            })
        }
        Kind::Mail => {
            let password = app
                .state::<AppState>()
                .mail_password(&s.id)
                .ok_or_else(|| tr!("Brak hasła skrzynki"))?;
            let mb = Mailbox {
                host: s.host.clone(),
                port: s.port,
                tls: s.tls,
                user: s.user.clone(),
                password: Secret::new(password.expose().to_owned()).map_err(|e| e.to_string())?,
                // Bez szyfrowania – tylko serwer na tym komputerze i osobny katalog danych (testy).
                allow_plain_local: !cfg!(mobile) && std::env::var_os(crate::DATA_DIR_ENV).is_some(),
            };
            let r = news::check_mail(&mb, s.mail_last).await?;
            // Pierwsze sprawdzenie: bez wpisów za stare wiadomości – tylko punkt odniesienia.
            let first = s.mail_last.is_none();
            let last_uid = r
                .new
                .iter()
                .map(|m| m.uid)
                .max()
                .or(s
                    .mail_last
                    .filter(|(v, _)| *v == r.validity)
                    .map(|(_, u)| u))
                .unwrap_or(0);
            let items = if first {
                Vec::new()
            } else {
                r.new
                    .iter()
                    .map(|m| {
                        (
                            format!("{}: {}", s.name, m.subject),
                            format!("Od: {}", m.from),
                            String::new(),
                            m.time,
                        )
                    })
                    .collect()
            };
            Ok(Checked {
                items,
                seen: None,
                mail_last: Some((r.validity, last_uid)),
                unseen: r.unseen,
            })
        }
    }
}

fn apply(app: &AppHandle, id: &str, result: Result<Checked, String>) {
    let mut c = load(app);
    let Some(src) = c.sources.iter_mut().find(|s| s.id == id) else {
        return;
    };
    let name = src.name.clone();
    match result {
        Err(e) => src.error = e,
        Ok(r) => {
            src.error.clear();
            if let Some(seen) = r.seen {
                src.seen = seen;
            }
            if r.mail_last.is_some() {
                src.mail_last = r.mail_last;
                src.unseen = r.unseen;
            }
            let shown = app.state::<AppState>().settings().notify.events.news;
            if shown && !r.items.is_empty() {
                let now = crate::net::now();
                let net = app.state::<Net>();
                let mut m = net.model();
                m.edit_events(|e| {
                    let before = e.items().len();
                    for (title, text, url, time) in &r.items {
                        let item = hejka_core::events::News {
                            plugin: PLUGIN.into(),
                            source: id.to_owned(),
                            source_name: name.clone(),
                            icon: String::new(),
                            title: title.clone(),
                            url: url.clone(),
                            open: None,
                            notify: None,
                        };
                        e.add_news(&item, text, time.unwrap_or(now), now);
                    }
                    e.items().len() != before
                });
                drop(m);
                crate::recent::touch(app);
            }
        }
    }
    let _ = save(app, c);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rss(url: &str) -> Source {
        Source {
            id: "rss-1".into(),
            kind: Kind::Rss,
            name: "Wiadomości".into(),
            enabled: true,
            url: url.into(),
            host: String::new(),
            port: 0,
            tls: true,
            user: String::new(),
            error: String::new(),
            unseen: 0,
            has_password: false,
            seen: Vec::new(),
            mail_last: None,
        }
    }

    #[test]
    fn background_checks_are_rarer() {
        let t = 1_000_000;
        assert!(due(0, t, true));
        assert!(due(t, t + 15 * 60, false));
        assert!(!due(t, t + 5 * 60, false));
        assert!(!due(t, t + 45 * 60, true));
        assert!(due(t, t + 60 * 60, true));
        assert!(due(t, t - 10, true));
    }

    #[test]
    fn sources_are_validated() {
        assert!(validate(&rss("https://example.org/feed.xml")).is_ok());
        assert!(validate(&rss("ftp://example.org/feed")).is_err());
        assert!(validate(&rss("https://exa mple.org")).is_err());
        let mut bad = rss("https://example.org");
        bad.id = "Zły id".into();
        assert!(validate(&bad).is_err());
        let mut mail = rss("");
        mail.kind = Kind::Mail;
        mail.id = "mail-1".into();
        mail.host = "imap.example.org".into();
        mail.port = 993;
        mail.user = "jan".into();
        assert!(validate(&mail).is_ok());
        mail.host = "imap.example.org\r\nX".into();
        assert!(validate(&mail).is_err());
        mail.host = "imap.example.org".into();
        mail.port = 0;
        assert!(validate(&mail).is_err());
    }
}
