//! Host wtyczek (etap 8; wzór zachowania – host wtyczek programu-wzoru, `frmFix`). Format
//! wtyczki – `Hejka-IM-SDK/Hejka-IM-SDK/docs/WTYCZKI.md`, opis w `addon.json` sprawdza `hejka_theme::plugin`.
//!
//! Skrypt wtyczki działa w osobnym Web Workerze okna listy (`app/ui/plugins.js`), bez DOM i bez
//! mostu Tauri. Wtyczka dostaje **zdarzenia** (wysyła je rdzeń – [`dispatch`] – tylko do wtyczek
//! z uprawnieniem) i odpowiada **akcjami**, które okno przekazuje do [`plugin_action`]: tu, na
//! granicy, każda akcja jest sprawdzana (wersja API, rozmiar, częstotliwość, uprawnienie,
//! argumenty) i dopiero wtedy wykonywana. Ani okno, ani Worker niczego nie wykonują same, więc
//! później ten sam protokół obsłuży wykonawca WASM w rdzeniu.
//!
//! Stan wtyczek (włączone, zatwierdzone uprawnienia, wartości ustawień, dane wtyczki) jest
//! w `plugins.json` (zapis atomowy, uszkodzony plik odkładany na bok). Tryb awaryjny (wzór
//! `frmFix`): argument `--bez-wtyczek` albo znacznik `plugins-start.json`, który zostaje na
//! dysku, gdy poprzednie uruchomienie wtyczek nie dobiegło końca (program przerwany albo
//! zawieszony w trakcie startu wtyczek).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use std::time::Instant;

use hejka_core::account::AccountId;
use hejka_core::contact::{self, Availability};
use hejka_core::i18n;
use hejka_core::plugin_trace;
use hejka_core::settings::is_valid_addon_id;
use hejka_core::store::{self, StoreError};
use hejka_core::{tr, tr_mark};
use hejka_theme::plugin::{API, MIN_API, Permission, Place, Plugin, Protocol};
use hejka_theme::{AddonInfo, Kind, Library};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::model::ConnState;
use crate::net::{Net, lock};
use crate::protocols::Owner;
use crate::state::AppState;

/// Argument uruchomienia: start bez wtyczek (tryb awaryjny).
pub const SAFE_MODE_ARG: &str = "--bez-wtyczek";
/// Największa akcja wtyczki (JSON) i najdłuższy tekst w akcji.
pub const MAX_ACTION_BYTES: usize = 16 * 1024;
/// Największa akcja z oknem albo widokiem (`dialog`, `view-open`, `view-patch`): do 2 MiB obrazków w base64
/// i treść (granice treści sprawdza `hejka-wasm`). To samo w `app/ui/plugins.js`.
pub const MAX_WINDOW_ACTION_BYTES: usize = 4 * 1024 * 1024;
const MAX_TEXT: usize = 2000;
/// Dane wtyczki (`storage`): klucze, klucz, wartość, razem.
const MAX_KEYS: usize = 256;
const MAX_KEY: usize = 64;
const MAX_VALUE: usize = 16 * 1024;
const MAX_DATA: usize = 64 * 1024;
/// Akcje wtyczki: najwięcej naraz i na sekundę (dalej – odmowa „za często”).
const BURST: f64 = 20.0;
const PER_SECOND: f64 = 5.0;
/// Najdłuższy komunikat o stanie wtyczki.
const MAX_MESSAGE: usize = 300;
/// API 2: dopisek wtyczki w podpowiedzi kontaktu (znaki) i najwięcej dopisków jednej wtyczki.
const MAX_TIP: usize = 200;
const MAX_TIPS: usize = 1000;
/// API 3: wiersz informacji wtyczki w oknie rozmowy (`chat-info`).
const MAX_INFO: usize = 500;
/// API 3: tekst znaczka karty (`tab-badge`) i najwięcej znaczków jednej wtyczki.
const MAX_BADGE: usize = 8;
const MAX_BADGES: usize = 200;
/// API 3: tekst znaczka kontaktu (`contact-badge`) i najwięcej znaczków jednej wtyczki.
const MAX_CONTACT_BADGE: usize = 2;
const MAX_CONTACT_BADGES: usize = 1000;
/// API 3: jak długo po kliknięciu polecenia wtyczka może otworzyć stronę (`open-url`).
const URL_GESTURE: Duration = Duration::from_secs(5);
/// API 3: najwięcej kontaktów w poleceniu miejsca `contacts` (wzór `MultiPopup`).
const MAX_COMMAND_CONTACTS: usize = 100;
/// API 3: najdłuższy tekst w poleceniu miejsca `text` (dłuższy zaznaczony tekst – przycięty).
const MAX_COMMAND_TEXT: usize = 4000;
/// API 3: najdłuższy niewysłany tekst w `tab-closed` (`draft`), jak wiadomość z okna.
const MAX_DRAFT: usize = MAX_TEXT * 2;
/// API 2: najwięcej kontaktów w `contacts-list`.
const MAX_CONTACTS: usize = 5000;
/// API 2: czekanie na wizytówkę i najwięcej czekających zapytań naraz (wszystkie wtyczki).
const VCARD_WAIT: Duration = Duration::from_secs(15);
const MAX_VCARD_WAITERS: usize = 64;
/// API 3: zapytania IQ wtyczki (`xmpp-iq`) – czekanie na odpowiedź i najwięcej naraz na wtyczkę.
const XMPP_IQ_WAIT: Duration = Duration::from_secs(15);
const MAX_XMPP_IQ: usize = 16;
/// API 3: czas wtyczki na odpowiedź na zapytanie do nas (potem „service-unavailable”) i najwięcej
/// takich zapytań naraz (wszystkie wtyczki).
const XMPP_REPLY_WAIT: Duration = Duration::from_secs(5);
const MAX_XMPP_IN: usize = 64;
/// API 3: najwięcej zaczepów (`hook-register`) jednej wtyczki i najdłuższa nazwa.
const MAX_HOOKS: usize = 64;
const MAX_HOOK_NAME: usize = 64;
/// API 3: najwięcej źródeł powiadomień jednej wtyczki.
const MAX_NEWS_SOURCES: usize = 8;
/// API 2: klient HTTP – domyślna i największa odpowiedź.
const HTTP_DEFAULT: usize = 64 * 1024;
const HTTP_MAX: usize = 256 * 1024;
/// API 2: największa treść `http-post` (bajty; cała akcja ma najwyżej [`MAX_ACTION_BYTES`]) i
/// jej domyślny typ.
const HTTP_POST_MAX: usize = 12 * 1024;
const POST_TYPE: &str = "text/plain; charset=utf-8";
/// API 2: czekanie rdzenia na filtr jednej wtyczki i liczba spóźnień z rzędu, po której filtr
/// wtyczki jest wyłączany (do jej ponownego uruchomienia).
const FILTER_WAIT: Duration = Duration::from_millis(500);
const FILTER_MISSES: u8 = 3;
/// Najwięcej filtrów czekających naraz (wszystkie wtyczki).
const MAX_FILTER_WAITERS: usize = 256;

// ---------------------------------------------------------------- stan na dysku

/// Zapis wtyczki w `plugins.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub enabled: bool,
    /// Uprawnienia zatwierdzone przez użytkownika (podzbiór zadeklarowanych).
    pub granted: Vec<Permission>,
    /// Wartości pól ustawień (sprawdzane z opisem przy każdym użyciu).
    pub values: BTreeMap<String, Value>,
    /// Własne dane wtyczki (akcje `storage-*`).
    pub data: BTreeMap<String, String>,
    /// Powód wyłączenia przez program (zawieszenie, zalew wiadomości) – do pokazania.
    pub error: String,
    /// API 3: źródła powiadomień wyłączone przez użytkownika w menedżerze.
    pub news_off: Vec<String>,
    /// Stała zgoda na położenie dla tej wtyczki (od 0.9.25) – bez pytania.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<crate::location::Consent>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    pub plugins: BTreeMap<String, Record>,
}

impl Store {
    /// Poprawia plik z dysku: złe identyfikatory, powtórzenia i dane ponad limit – precz.
    pub fn sanitize(&mut self) {
        self.plugins.retain(|id, _| is_valid_addon_id(id));
        for r in self.plugins.values_mut() {
            r.granted.sort();
            r.granted.dedup();
            r.values.retain(|k, _| is_valid_addon_id(k));
            let mut total = 0;
            r.data.retain(|k, v| {
                total += k.len() + v.len();
                valid_key(k) && v.len() <= MAX_VALUE && total <= MAX_DATA
            });
            while r.data.len() > MAX_KEYS {
                r.data.pop_last();
            }
            r.error = contact::clean_text(&r.error, MAX_MESSAGE);
            r.location = r.location.and_then(crate::location::Consent::checked);
            r.news_off
                .retain(|s| hejka_core::events::valid_news_source(s));
            r.news_off.sort();
            r.news_off.dedup();
            r.news_off.truncate(MAX_NEWS_SOURCES);
        }
    }
}

fn valid_key(k: &str) -> bool {
    !k.is_empty()
        && k.len() <= MAX_KEY
        && k.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Znacznik startu wtyczek: wtyczki uruchamiane, które jeszcze nie odpowiedziały.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Marker {
    starting: Vec<String>,
}

/// Powód trybu awaryjnego.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum Safe {
    /// Argument `--bez-wtyczek`.
    Argument,
    /// Poprzednie uruchomienie wtyczek nie dobiegło końca; podejrzane wtyczki.
    Crash { suspects: Vec<Suspect> },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Suspect {
    id: String,
    name: String,
}

/// Stan działania wtyczki (zgłaszany przez okno listy).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    Starting,
    Running,
    Error,
    /// Skrypt wtyczki nie wykonał się do końca (wyjątek najwyższego poziomu, błąd składni) – zatrzymana.
    Failed,
    Hung,
    Flood,
    Stopped,
}

#[derive(Clone, Debug, Serialize)]
struct Runtime {
    state: RunState,
    message: String,
}

/// Ograniczenie częstotliwości akcji (wiadro żetonów).
#[derive(Clone, Debug)]
pub struct Bucket {
    tokens: f64,
    last: Instant,
}

impl Bucket {
    pub fn new(now: Instant) -> Self {
        Self {
            tokens: BURST,
            last: now,
        }
    }

    /// Czy wolno wykonać akcję teraz.
    pub fn take(&mut self, now: Instant) -> bool {
        let dt = now.saturating_duration_since(self.last).as_secs_f64();
        self.last = now;
        self.tokens = (self.tokens + dt * PER_SECOND).min(BURST);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

/// Dane startu sesji wtyczki protokołowej.
pub struct ProtocolStart {
    pub protocol: Protocol,
    pub granted: Vec<Permission>,
    pub version: String,
    pub module: Vec<u8>,
    pub settings: serde_json::Map<String, Value>,
    /// Wersja API modułu (1 albo 2).
    pub api: u32,
    /// Hosty `http-get` (puste bez zatwierdzonego uprawnienia `http`).
    pub http: Vec<String>,
    /// Hosty z `http`, z których wolno też `http://` (`plain` w opisie).
    pub http_plain: Vec<String>,
    /// Największa odpowiedź HTTP (`http.max_response`, od 0.9.21).
    pub http_max: Option<u32>,
    /// Własne nagłówki żądań (`plugin.headers`, API 3, od 0.9.4; małymi literami).
    pub headers: Vec<String>,
    /// Tłumaczenia wtyczki w języku programu (`languages`, od 0.9.29).
    pub texts: Option<Value>,
}

/// Wtyczki w programie.
pub struct Plugins {
    pub(crate) lib: Library,
    path: PathBuf,
    marker_path: PathBuf,
    store: Mutex<Store>,
    /// `plugins.json` nieczytelny (błąd systemu plików) – nie zapisujemy na ślepo.
    locked: bool,
    safe: Mutex<Option<Safe>>,
    runtime: Mutex<BTreeMap<String, Runtime>>,
    buckets: Mutex<HashMap<String, Bucket>>,
    marker: Mutex<Marker>,
    /// API 2: zmiany poleceń w trakcie działania (`command-update`): (wtyczka, polecenie) → zmiana.
    overrides: Mutex<HashMap<(String, String), CommandOverride>>,
    /// API 2: dopiski w podpowiedziach kontaktów: (konto, adres) → wtyczka → tekst.
    tips: Mutex<HashMap<(u32, String), BTreeMap<String, String>>>,
    /// API 2: karty okna rozmów znane wtyczkom: (konto, adres) → pokój.
    tabs: Mutex<BTreeMap<(u32, String), bool>>,
    /// API 2: wtyczki czekające na wizytówkę: (konto, adres) → odbiorcy.
    vcards: Mutex<HashMap<(u32, String), Vec<VCardWaiter>>>,
    /// API 2: filtry wiadomości zgłoszone przez uruchomione wtyczki: wtyczka → etapy i liczba
    /// spóźnień z rzędu.
    filters: Mutex<BTreeMap<String, FilterReg>>,
    /// API 2: filtry czekające na odpowiedź wtyczki: numer → (wtyczka, kanał odpowiedzi).
    filter_waiters: Mutex<HashMap<u64, (String, mpsc::SyncSender<FilterReply>)>>,
    filter_seq: std::sync::atomic::AtomicU64,
    /// API 3: konta z listą kontaktów wczytaną w tym połączeniu (`contacts-ready`, `ready`
    /// w `accounts-list`; wzór `ListReady`, `IsListReady`).
    ready: Mutex<BTreeSet<u32>>,
    /// API 3: znaczki kart okna rozmów (`tab-badge`): (konto, adres) → wtyczka → znaczek.
    badges: Mutex<BadgeMap>,
    /// API 3: znaczki kontaktów na liście (`contact-badge`), jak znaczki kart.
    contact_badges: Mutex<BadgeMap>,
    /// API 3: słuchany utwór z wtyczki (`now-playing`) czekający na publikację.
    tune: Mutex<TuneState>,
    /// API 3: ostatnie kliknięcie polecenia wtyczki – `open-url` tylko krótko po nim, raz.
    gestures: Mutex<HashMap<String, Instant>>,
    /// API 3: niewysłany tekst zamykanej karty – czeka na `tab-closed` (`draft`).
    drafts: Mutex<HashMap<(u32, String), String>>,
    /// API 3: zapytania IQ wtyczek czekające na odpowiedź: numer → (wtyczka, kanał wyniku).
    xmpp_out: Mutex<HashMap<u64, (String, mpsc::SyncSender<XmppResult>)>>,
    /// API 3: zapytania do nas czekające na odpowiedź wtyczki: numer → (wtyczka, konto, klucz sesji).
    xmpp_in: Mutex<HashMap<u64, (String, u32, u64)>>,
    xmpp_seq: std::sync::atomic::AtomicU64,
    /// API 3: zaczepy wtyczek w kolejności rejestracji: (wtyczka, nazwa).
    hooks: Mutex<Vec<(String, String)>>,
    /// API 3: źródła powiadomień zgłoszone w tym uruchomieniu: (wtyczka, źródło) → (nazwa, ikona).
    /// API 3: stan kont wtyczek sieci na stronie wtyczki (`info`): (wtyczka, konto) → wiersze.
    status: Mutex<BTreeMap<(String, u32), InfoRows>>,
    news: Mutex<BTreeMap<(String, String), (String, String)>>,
    /// API 3 (od 0.9.20): okna i widoki wtyczek JS (`ui.windows`).
    windows: Mutex<HashMap<String, PluginWindows>>,
    /// Opisy sieci wtyczek protokołowych z dysku – [`Plugins::protocols`] woła każde odświeżenie list.
    protocols: Mutex<ProtocolCache>,
}

/// Zapamiętane opisy sieci; „włączona” tu nie ma – jest w stanie wtyczek. Unieważnia je każda zmiana zestawu
/// ([`Plugins::installed`], [`Plugins::removed`], [`changed`]). Pliki zmienione poza programem – po ponownym
/// uruchomieniu (połączenie konta i tak wczytuje wtyczkę z dysku od nowa).
#[derive(Default)]
struct ProtocolCache {
    /// Numer zestawu wtyczek: odczyt zaczęty przed zmianą nie trafia do pamięci.
    version: u64,
    list: Option<Arc<Vec<(String, Protocol)>>>,
}

/// Kontrakt okien zainstalowanej wtyczki; brak albo uszkodzony – `None` (paczkę sprawdziła instalacja).
pub fn view_ui(lib: &Library, id: &str) -> Option<std::sync::Arc<hejka_core::plugin_ui::ViewUi>> {
    match lib.plugin_ui(id) {
        Ok(ui) => ui.map(|u| std::sync::Arc::new(u.view_ui())),
        Err(e) => {
            hejka_core::plugin_log::push(id, &e.to_string());
            None
        }
    }
}

/// Okno (`dialog`) i widoki jednej wtyczki JS – jak w sesji wtyczki sieci.
#[derive(Default)]
struct PluginWindows {
    views: hejka_wasm::session::ViewSet,
    dialog: Option<hejka_wasm::Dialog>,
    /// Okno po przycisku z `keep` czeka na następne: `request` i numer czekania (dla terminu).
    kept: Option<(u32, u64)>,
    waits: u64,
}

impl PluginWindows {
    /// Okna wtyczki z kontraktem okien (sekcja `ui` opisu) – nim sprawdzane są jej widoki.
    fn new(lib: &Library, id: &str) -> Self {
        Self {
            views: hejka_wasm::session::ViewSet::new(view_ui(lib, id)),
            ..Self::default()
        }
    }

    /// Czy `dialog` może się pokazać: nowe okno tylko po zamknięciu poprzedniego, ten sam `request` –
    /// odświeżenie.
    fn dialog_free(&self, request: u32) -> Result<(), String> {
        if self.dialog.as_ref().is_some_and(|d| d.request != request) {
            return Err("okno wtyczki już jest otwarte (najpierw „dialog-close”)".into());
        }
        Ok(())
    }

    fn has_dialog(&self, request: u32) -> bool {
        self.dialog.as_ref().is_some_and(|d| d.request == request)
            || self.kept.is_some_and(|(r, _)| r == request)
    }

    /// Odpowiedź z okna → dane `dialog-reply` i numer czekania, gdy okno zostaje (`keep`).
    fn dialog_reply(&mut self, data: &Value) -> Result<(Value, Option<u64>), String> {
        let Some(dialog) = &self.dialog else {
            // Okno czekające po `keep` zamknięte przez użytkownika – wtyczka dostaje „cancel”.
            let (request, _) = self
                .kept
                .filter(|(r, _)| data["button"] == "cancel" && data["request"] == *r)
                .ok_or("okna już nie ma")?;
            self.kept = None;
            let reply = json!({ "request": request, "button": "cancel", "values": {} });
            return Ok((reply, None));
        };
        let reply = dialog.reply(data)?;
        let keep = reply["button"].as_str().is_some_and(|b| dialog.keeps(b));
        let request = dialog.request;
        self.dialog = None;
        self.kept = None;
        if !keep {
            return Ok((reply, None));
        }
        self.waits += 1;
        self.kept = Some((request, self.waits));
        Ok((reply, Some(self.waits)))
    }
}

/// Wynik zapytania IQ wtyczki: element odpowiedzi albo warunek błędu.
type XmppResult = Result<Option<hejka_xmpp::XmlElement>, String>;

/// Niewysłany tekst karty dla wtyczek: niepusty, nie dłuższy niż wiadomość z okna.
fn draft_ok(t: &str) -> bool {
    !t.trim().is_empty() && t.chars().count() <= MAX_DRAFT
}

/// Znaczki wtyczek: (konto, adres) → wtyczka → znaczek.
type BadgeMap = HashMap<(u32, String), BTreeMap<String, Badge>>;

/// Ustawia albo usuwa (`None`) znaczek wtyczki; `max` – najwięcej znaczków jednej wtyczki.
fn put_badge(
    map: &mut BadgeMap,
    id: &str,
    key: (u32, String),
    badge: Option<Badge>,
    max: usize,
) -> Result<(), String> {
    match badge {
        None => {
            if let Some(by) = map.get_mut(&key) {
                by.remove(id);
                if by.is_empty() {
                    map.remove(&key);
                }
            }
        }
        Some(b) => {
            let mine = map.values().filter(|by| by.contains_key(id)).count();
            let has = map.get(&key).is_some_and(|by| by.contains_key(id));
            if !has && mine >= max {
                return Err(format!("najwięcej {max} znaczków"));
            }
            map.entry(key).or_default().insert(id.to_owned(), b);
        }
    }
    Ok(())
}

/// Znaczek wtyczki przy karcie rozmowy albo kontakcie: krótki tekst albo ikona z `plugin.icons`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Badge {
    pub text: Option<String>,
    pub icon: Option<String>,
}

/// Etap filtra wiadomości (API 2, uprawnienie `messages.filter`; wzór `PreSendMsg`, `AddLine`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Wiadomość pisana w oknie rozmów, przed wysłaniem (może ją zmienić albo zatrzymać).
    Send,
    /// Wiadomość przychodząca, przed pokazaniem (tylko zmiana treści; archiwum – oryginał).
    Display,
    /// API 3: opis stanu ustawiany przez użytkownika, przed wysłaniem (wzór `PreSetNote`;
    /// uprawnienie `status.write`, tylko zmiana treści).
    Status,
}

impl Phase {
    /// Uprawnienie wymagane do filtra etapu.
    fn permission(self) -> Permission {
        match self {
            Phase::Send | Phase::Display => Permission::MessagesFilter,
            Phase::Status => Permission::StatusWrite,
        }
    }
}

/// Filtry jednej wtyczki.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct FilterReg {
    send: bool,
    display: bool,
    status: bool,
    misses: u8,
}

impl FilterReg {
    fn has(&self, phase: Phase) -> bool {
        match phase {
            Phase::Send => self.send,
            Phase::Display => self.display,
            Phase::Status => self.status,
        }
    }
}

/// Odpowiedź filtra: nowa treść (`None` – bez zmian) albo zatrzymanie wysłania.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilterReply {
    pub body: Option<String>,
    pub cancel: bool,
}

/// Wtyczka czekająca na wizytówkę: od kiedy i kanał odpowiedzi.
type VCardWaiter = (Instant, mpsc::Sender<hejka_core::vcard::VCard>);

/// Zmiana polecenia wtyczki w trakcie działania (znika z wtyczką).
#[derive(Clone, Debug, Default, PartialEq)]
struct CommandOverride {
    label: Option<String>,
    hidden: bool,
}

/// Dopisek wtyczki w podpowiedzi kontaktu.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TipLine {
    pub plugin: String,
    pub text: String,
}

impl Plugins {
    /// Wczytuje stan; `safe_arg` – uruchomienie z `--bez-wtyczek`.
    pub fn load(lib: Library, path: PathBuf, marker_path: PathBuf, safe_arg: bool) -> Self {
        let (mut store, locked, mut notice) = match store::load_or_default::<Store>(&path) {
            Ok(l) => (
                l.value,
                false,
                l.quarantined.map(|p| {
                    tr!(
                        "Plik wtyczek był uszkodzony – odłożono go jako {file}",
                        file = p.display()
                    )
                }),
            ),
            Err(e) => (Store::default(), true, Some(e.to_string())),
        };
        store.sanitize();
        let marker: Option<Marker> = store::load_json(&marker_path).ok().flatten();
        let safe = if safe_arg {
            Some(Safe::Argument)
        } else {
            marker.and_then(|m| {
                let suspects: Vec<Suspect> = m
                    .starting
                    .iter()
                    .filter(|id| store.plugins.get(*id).is_some_and(|r| r.enabled))
                    .take(32)
                    .map(|id| Suspect {
                        id: id.clone(),
                        name: lib
                            .plugin(id)
                            .map(|(m, _, _)| m.name)
                            .unwrap_or_else(|_| id.clone()),
                    })
                    .collect();
                (!suspects.is_empty()).then_some(Safe::Crash { suspects })
            })
        };
        if safe.is_none() {
            let _ = std::fs::remove_file(&marker_path);
        }
        if let Some(n) = notice.take() {
            eprintln!("Hejka IM: {n}");
        }
        Self {
            lib,
            path,
            marker_path,
            store: Mutex::new(store),
            locked,
            safe: Mutex::new(safe),
            runtime: Mutex::new(BTreeMap::new()),
            buckets: Mutex::new(HashMap::new()),
            marker: Mutex::new(Marker::default()),
            overrides: Mutex::new(HashMap::new()),
            tips: Mutex::new(HashMap::new()),
            tabs: Mutex::new(BTreeMap::new()),
            vcards: Mutex::new(HashMap::new()),
            filters: Mutex::new(BTreeMap::new()),
            filter_waiters: Mutex::new(HashMap::new()),
            filter_seq: std::sync::atomic::AtomicU64::new(1),
            ready: Mutex::new(BTreeSet::new()),
            badges: Mutex::new(HashMap::new()),
            contact_badges: Mutex::new(HashMap::new()),
            drafts: Mutex::new(HashMap::new()),
            xmpp_out: Mutex::new(HashMap::new()),
            xmpp_in: Mutex::new(HashMap::new()),
            xmpp_seq: std::sync::atomic::AtomicU64::new(0),
            hooks: Mutex::new(Vec::new()),
            news: Mutex::new(BTreeMap::new()),
            status: Mutex::new(BTreeMap::new()),
            gestures: Mutex::new(HashMap::new()),
            windows: Mutex::new(HashMap::new()),
            tune: Mutex::new(TuneState::default()),
            protocols: Mutex::new(ProtocolCache::default()),
        }
    }

    fn save(&self, store: &Store) -> Result<(), String> {
        if self.locked {
            return Err(tr!(
                "Plik wtyczek jest nieczytelny – zmiany nie zostaną zapisane"
            ));
        }
        store::save_json(&self.path, store).map_err(|e: StoreError| e.to_string())
    }

    /// Zmiana zapisu wtyczki z zapisem pliku; przy błędzie zapisu stan w pamięci bez zmian.
    fn edit<R>(&self, id: &str, f: impl FnOnce(&mut Record) -> R) -> Result<R, String> {
        let mut store = lock(&self.store);
        let mut next = store.clone();
        let r = f(next.plugins.entry(id.to_owned()).or_default());
        self.save(&next)?;
        *store = next;
        Ok(r)
    }

    fn record(&self, id: &str) -> Option<Record> {
        lock(&self.store).plugins.get(id).cloned()
    }

    fn safe_mode(&self) -> bool {
        lock(&self.safe).is_some()
    }

    fn save_marker(&self, marker: &Marker) {
        if marker.starting.is_empty() {
            let _ = std::fs::remove_file(&self.marker_path);
        } else if let Err(e) = store::save_json(&self.marker_path, marker) {
            eprintln!("Hejka IM: nie zapisano znacznika startu wtyczek: {e}");
        }
    }

    /// Wtyczki włączone z danym uprawnieniem (adresaci zdarzenia).
    fn recipients(&self, perm: Option<Permission>, except: Option<&str>) -> Vec<String> {
        if self.safe_mode() {
            return Vec::new();
        }
        lock(&self.store)
            .plugins
            .iter()
            .filter(|(id, r)| {
                r.enabled
                    && perm.is_none_or(|p| r.granted.contains(&p))
                    && Some(id.as_str()) != except
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// API 3: włączone wtyczki z uprawnieniem `xmpp` i ich przestrzenie nazw (według
    /// identyfikatora – pierwsza z przestrzenią odpowiada na zapytania IQ w niej).
    fn xmpp_plugins(&self) -> Vec<(String, Vec<String>)> {
        self.recipients(Some(Permission::Xmpp), None)
            .into_iter()
            .filter_map(|id| {
                let (_, p, _) = self.lib.plugin(&id).ok()?;
                (!p.xmpp.is_empty()).then_some((id, p.xmpp))
            })
            .collect()
    }

    /// Przestrzenie nazw wtyczki `id` (puste bez uprawnienia albo wyłączonej).
    fn xmpp_namespaces_of(&self, id: &str) -> Vec<String> {
        self.xmpp_plugins()
            .into_iter()
            .find(|(p, _)| p == id)
            .map(|(_, ns)| ns)
            .unwrap_or_default()
    }

    /// Zmiany poleceń i dopiski wtyczki giną razem z jej uruchomieniem (start, wyłączenie,
    /// usunięcie). Zwraca, czy coś usunięto (okna trzeba odświeżyć).
    fn clear_runtime_ui(&self, id: &str) -> bool {
        let mut changed = false;
        lock(&self.overrides).retain(|(p, _), _| {
            let keep = p != id;
            changed |= !keep;
            keep
        });
        lock(&self.tips).retain(|_, by| {
            changed |= by.remove(id).is_some();
            !by.is_empty()
        });
        for map in [&self.badges, &self.contact_badges] {
            lock(map).retain(|_, by| {
                changed |= by.remove(id).is_some();
                !by.is_empty()
            });
        }
        // Utwór zatrzymanej wtyczki – koniec słuchania (wyśle go najbliższa publikacja).
        {
            let mut t = lock(&self.tune);
            if t.owner.as_deref() == Some(id) {
                t.owner = None;
                if t.shown {
                    t.pending = Some(None);
                }
            }
        }
        // Filtry zgłasza skrypt przy każdym uruchomieniu; czekające kończą się bez zmian.
        lock(&self.filters).remove(id);
        lock(&self.filter_waiters).retain(|_, (p, _)| p != id);
        // Zapytania IQ zatrzymanej wtyczki – bez odpowiedzi (czekające kończą się po czasie).
        lock(&self.xmpp_out).retain(|_, (p, _)| p != id);
        // Zaczepy i źródła powiadomień zgłasza skrypt przy każdym uruchomieniu (wpisy zostają).
        lock(&self.hooks).retain(|(p, _)| p != id);
        lock(&self.news).retain(|(p, _), _| p != id);
        changed
    }

    /// Wtyczki z filtrem etapu `phase` (włączone, z uprawnieniem), po kolei według identyfikatora.
    fn filter_chain(&self, phase: Phase) -> Vec<String> {
        let regs = lock(&self.filters).clone();
        if regs.is_empty() {
            return Vec::new();
        }
        self.recipients(Some(phase.permission()), None)
            .into_iter()
            .filter(|id| regs.get(id).is_some_and(|r| r.has(phase)))
            .collect()
    }

    /// Zgłoszenie filtra przez wtyczkę (akcja `filter-register`).
    fn register_filter(&self, id: &str, phase: Phase) {
        let mut regs = lock(&self.filters);
        let r = regs.entry(id.to_owned()).or_default();
        match phase {
            Phase::Send => r.send = true,
            Phase::Display => r.display = true,
            Phase::Status => r.status = true,
        }
    }

    /// Nowe czekanie na filtr wtyczki `id`; `None` – za dużo czekających.
    fn filter_wait(&self, id: &str) -> Option<(u64, mpsc::Receiver<FilterReply>)> {
        let mut w = lock(&self.filter_waiters);
        if w.len() >= MAX_FILTER_WAITERS {
            return None;
        }
        let n = self
            .filter_seq
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (tx, rx) = mpsc::sync_channel(1);
        w.insert(n, (id.to_owned(), tx));
        Some((n, rx))
    }

    /// Odpowiedź filtra – tylko od wtyczki, do której poszło zapytanie.
    fn filter_answer(&self, id: &str, request: u64, reply: FilterReply) -> bool {
        let mut w = lock(&self.filter_waiters);
        if w.get(&request).is_none_or(|(p, _)| p != id) {
            return false;
        }
        w.remove(&request)
            .is_some_and(|(_, tx)| tx.try_send(reply).is_ok())
    }

    /// Wynik czekania na filtr wtyczki: spóźnienia z rzędu; po [`FILTER_MISSES`] filtr wtyczki
    /// jest wyłączany (zwraca `true`).
    fn filter_result(&self, id: &str, request: u64, late: bool) -> bool {
        lock(&self.filter_waiters).remove(&request);
        let mut regs = lock(&self.filters);
        let Some(r) = regs.get_mut(id) else {
            return false;
        };
        if !late {
            r.misses = 0;
            return false;
        }
        r.misses += 1;
        if r.misses >= FILTER_MISSES {
            regs.remove(id);
            return true;
        }
        false
    }

    /// Dopiski wtyczek w podpowiedzi kontaktu (nazwa wtyczki, tekst) – tylko włączonych.
    pub fn tips_for(&self, account: u32, jid: &str) -> Vec<TipLine> {
        let by = lock(&self.tips)
            .get(&(account, jid.to_owned()))
            .cloned()
            .unwrap_or_default();
        by.into_iter()
            .filter(|(id, _)| self.record(id).is_some_and(|r| r.enabled) && !self.safe_mode())
            .map(|(id, text)| TipLine {
                plugin: self.lib.plugin(&id).map(|(m, _, _)| m.name).unwrap_or(id),
                text,
            })
            .collect()
    }

    /// Ustawia albo usuwa (`None`) dopisek wtyczki w podpowiedzi kontaktu.
    fn set_tip(
        &self,
        id: &str,
        account: u32,
        jid: String,
        text: Option<String>,
    ) -> Result<(), String> {
        let mut tips = lock(&self.tips);
        match text {
            None => {
                if let Some(by) = tips.get_mut(&(account, jid.clone())) {
                    by.remove(id);
                    if by.is_empty() {
                        tips.remove(&(account, jid));
                    }
                }
            }
            Some(t) => {
                let key = (account, jid);
                let mine = tips.values().filter(|by| by.contains_key(id)).count();
                let has = tips.get(&key).is_some_and(|by| by.contains_key(id));
                if !has && mine >= MAX_TIPS {
                    return Err(format!("najwięcej {MAX_TIPS} dopisków w podpowiedziach"));
                }
                tips.entry(key).or_default().insert(id.to_owned(), t);
            }
        }
        Ok(())
    }

    /// Ustawia albo usuwa (`None`) znaczek wtyczki przy karcie rozmowy.
    fn set_badge(
        &self,
        id: &str,
        account: u32,
        jid: String,
        badge: Option<Badge>,
    ) -> Result<(), String> {
        put_badge(
            &mut lock(&self.badges),
            id,
            (account, jid),
            badge,
            MAX_BADGES,
        )
    }

    /// Ustawia albo usuwa (`None`) znaczek wtyczki przy kontakcie na liście.
    fn set_contact_badge(
        &self,
        id: &str,
        account: u32,
        jid: String,
        badge: Option<Badge>,
    ) -> Result<(), String> {
        put_badge(
            &mut lock(&self.contact_badges),
            id,
            (account, jid),
            badge,
            MAX_CONTACT_BADGES,
        )
    }

    /// Kliknięcie polecenia wtyczki (`open-url` może po nim otworzyć jedną stronę).
    fn gesture(&self, id: &str, at: Instant) {
        lock(&self.gestures).insert(id.to_owned(), at);
    }

    /// Stała zgoda użytkownika na położenie dla wtyczki (`location.rs`).
    pub fn location(&self, id: &str) -> Option<crate::location::Consent> {
        self.record(id).and_then(|r| r.location)
    }

    pub fn set_location(
        &self,
        id: &str,
        p: Option<crate::location::Consent>,
    ) -> Result<(), String> {
        self.edit(id, |r| r.location = p)
    }

    /// Zużywa kliknięcie: prawda, gdy było nie dawniej niż `URL_GESTURE` przed `now`.
    fn take_gesture(&self, id: &str, now: Instant) -> bool {
        lock(&self.gestures)
            .remove(id)
            .is_some_and(|at| now.saturating_duration_since(at) <= URL_GESTURE)
    }

    /// Niewysłany tekst zamykanej karty (z okna rozmów) – dla `tab-closed`.
    pub fn set_draft(&self, account: u32, jid: &str, draft: Option<String>) {
        let mut d = lock(&self.drafts);
        match draft {
            Some(t) if draft_ok(&t) => {
                d.insert((account, jid.to_owned()), t);
            }
            _ => {
                d.remove(&(account, jid.to_owned()));
            }
        }
    }

    /// Wizytówka przyszła z serwera – oddaje ją czekającym wtyczkom.
    pub fn vcard_arrived(&self, account: u32, jid: &str, card: &hejka_core::vcard::VCard) {
        if let Some(waiters) = lock(&self.vcards).remove(&(account, jid.to_owned())) {
            for (_, w) in waiters {
                let _ = w.send(card.clone());
            }
        }
    }

    fn wait_vcard(
        &self,
        account: u32,
        jid: &str,
    ) -> Result<mpsc::Receiver<hejka_core::vcard::VCard>, String> {
        let mut map = lock(&self.vcards);
        // Odbiorcy po czasie oczekiwania – precz (już nie czekają).
        let now = Instant::now();
        for list in map.values_mut() {
            list.retain(|(at, _)| now.saturating_duration_since(*at) <= VCARD_WAIT);
        }
        map.retain(|_, l| !l.is_empty());
        if map.values().map(Vec::len).sum::<usize>() >= MAX_VCARD_WAITERS {
            return Err("za dużo zapytań o wizytówki naraz".into());
        }
        let (tx, rx) = mpsc::channel();
        map.entry((account, jid.to_owned()))
            .or_default()
            .push((now, tx));
        Ok(rx)
    }

    /// Po instalacji: uprawnienia zadeklarowane zatwierdzone, `enable` – włączona.
    pub fn installed(&self, info: &AddonInfo, enable: bool) -> Result<(), String> {
        // Pliki są już podmienione – także gdy zapis stanu niżej się nie uda.
        self.forget_protocols();
        self.edit(&info.id, |r| {
            r.granted = info.permissions.clone();
            if enable {
                r.enabled = true;
                r.error.clear();
            }
        })
    }

    /// Po usunięciu wtyczki – jej zapis (z danymi) też znika.
    pub fn removed(&self, id: &str) -> Result<(), String> {
        self.forget_protocols();
        let mut store = lock(&self.store);
        let mut next = store.clone();
        next.plugins.remove(id);
        self.save(&next)?;
        *store = next;
        lock(&self.runtime).remove(id);
        hejka_core::plugin_log::clear(id);
        plugin_trace::forget(id);
        self.clear_runtime_ui(id);
        Ok(())
    }

    /// Wtyczki protokołowe: (identyfikator, włączona, opis sieci). Uszkodzone – pomijane.
    /// Opisy z pamięci ([`ProtocolCache`]); „włączona” – zawsze z bieżącego stanu wtyczek.
    pub fn protocols(&self) -> Vec<(String, bool, Protocol)> {
        let list = self.protocol_descriptions();
        let store = lock(&self.store);
        list.iter()
            .map(|(id, p)| {
                let enabled = store.plugins.get(id).is_some_and(|r| r.enabled);
                (id.clone(), enabled, p.clone())
            })
            .collect()
    }

    fn protocol_descriptions(&self) -> Arc<Vec<(String, Protocol)>> {
        let version = {
            let cache = lock(&self.protocols);
            if let Some(list) = &cache.list {
                return list.clone();
            }
            cache.version
        };
        // Odczyt bez blokady; zestaw zmieniony w jego trakcie – wyniku nie pamiętamy.
        let (list, complete) = self.lib.protocols();
        let list = Arc::new(list);
        let mut cache = lock(&self.protocols);
        if complete && cache.version == version {
            cache.list = Some(list.clone());
        }
        list
    }

    /// Zestaw plików wtyczek się zmienił – opisy sieci przy następnym użyciu z dysku.
    fn forget_protocols(&self) {
        let mut cache = lock(&self.protocols);
        cache.version += 1;
        cache.list = None;
    }

    /// Ustawienia tak/nie wtyczki sieci z menu jej ikony (`protocol.menu`): (pole, etykieta, wartość).
    pub fn protocol_menu(&self, id: &str) -> Vec<(String, String, bool)> {
        let Ok((_, p, _)) = self.lib.plugin(id) else {
            return Vec::new();
        };
        let Some(menu) = p.protocol.as_ref().map(|x| x.menu.clone()) else {
            return Vec::new();
        };
        let values = {
            let store = lock(&self.store);
            let r = store.plugins.get(id).cloned().unwrap_or_default();
            Self::values(&p, &r)
        };
        menu.into_iter()
            .filter_map(|f| {
                let label = p.field(&f)?.label.clone();
                let on = values.get(&f).and_then(Value::as_bool).unwrap_or(false);
                Some((f, label, on))
            })
            .collect()
    }

    /// Ikony stanów sieci wtyczki jako adresy `data:` (stan → adres); uszkodzone – brak ikon.
    /// Ikony ze skórki ([`crate::skin_icons`]) mają pierwszeństwo.
    pub fn protocol_icons(&self, app: &AppHandle, id: &str) -> BTreeMap<String, String> {
        let mut icons = self.package_protocol_icons(id);
        crate::skin_icons::protocol_icons(app, id, &mut icons);
        icons
    }

    fn package_protocol_icons(&self, id: &str) -> BTreeMap<String, String> {
        use base64::Engine;
        let b64 = base64::engine::general_purpose::STANDARD;
        self.lib
            .plugin_icons(id)
            .map(|icons| {
                icons
                    .into_iter()
                    .map(|(state, (mime, bytes))| {
                        (state, format!("data:{mime};base64,{}", b64.encode(bytes)))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Wtyczka ukryła teraz swoje polecenie (`command-set`).
    pub fn hidden(&self, id: &str, command: &str) -> bool {
        lock(&self.overrides)
            .get(&(id.to_owned(), command.to_owned()))
            .is_some_and(|o| o.hidden)
    }

    /// Dane do uruchomienia sesji konta sieci z wtyczki (sprawdzone przy każdym połączeniu).
    pub fn protocol_start(&self, id: &str) -> Result<ProtocolStart, String> {
        if self.safe_mode() {
            return Err(tr!("Program działa bez wtyczek (tryb awaryjny)"));
        }
        let r = self
            .record(id)
            .filter(|r| r.enabled)
            .ok_or_else(|| tr!("Wtyczka tej sieci jest wyłączona albo nie jest zainstalowana"))?;
        let (m, p, module) = self.lib.plugin_module(id).map_err(|e| e.to_string())?;
        let settings = Self::values(&p, &r);
        let protocol = p
            .protocol
            .ok_or_else(|| tr!("To nie jest wtyczka protokołowa"))?;
        let (http, http_plain) = if r.granted.contains(&Permission::Http) {
            (p.http, p.http_plain)
        } else {
            (Vec::new(), Vec::new())
        };
        let headers = p.headers;
        let http_max = p.http_max;
        Ok(ProtocolStart {
            http_max,
            protocol,
            granted: r.granted,
            version: m.version,
            module,
            settings,
            api: p.api,
            http,
            http_plain,
            headers,
            texts: self.lib.plugin_texts(id),
        })
    }

    /// Stan działania wtyczki dla menedżera (wtyczki protokołowe – zgłasza rdzeń).
    pub fn set_runtime(&self, id: &str, state: RunState, message: &str) {
        lock(&self.runtime).insert(
            id.to_owned(),
            Runtime {
                state,
                message: contact::clean_text(message, MAX_MESSAGE),
            },
        );
    }

    /// Wartości ustawień wtyczki: zapisane i pasujące do pola albo domyślne.
    fn values(p: &Plugin, r: &Record) -> serde_json::Map<String, Value> {
        p.settings
            .iter()
            .map(|f| {
                let v = r
                    .values
                    .get(&f.id)
                    .and_then(|v| f.check(v))
                    .unwrap_or_else(|| f.default.clone());
                (f.id.clone(), v)
            })
            .collect()
    }
}

// ---------------------------------------------------------------- akcje (granica danych)

/// Akcje okien i widoków wtyczki JS (od 0.9.20, `ui.windows`).
const WINDOW_ACTIONS: [&str; 5] = [
    "dialog",
    "dialog-close",
    "view-open",
    "view-patch",
    "view-close",
];

/// Akcja wtyczki po sprawdzeniu.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Od 0.9.20: okno albo widok – treść sprawdza `hejka-wasm` przy wykonaniu (zmiana zależy od otwartego
    /// widoku).
    Window {
        name: &'static str,
        args: Value,
    },
    SendMessage {
        account: Option<u32>,
        to: String,
        body: String,
    },
    Notify {
        title: String,
        text: String,
    },
    SetStatus {
        status: Option<Availability>,
        description: Option<String>,
        /// API 2: tylko to konto.
        account: Option<u32>,
        /// API 2: stan kierowany do jednego adresu (wymaga `account`).
        to: Option<String>,
    },
    InsertText {
        account: u32,
        jid: String,
        text: String,
    },
    StorageGet {
        key: String,
    },
    StorageSet {
        key: String,
        value: Option<String>,
    },
    Log {
        text: String,
    },
    // ---- API 2
    ContactsList {
        account: Option<u32>,
    },
    ContactGet {
        account: u32,
        jid: String,
    },
    ContactVCard {
        account: u32,
        jid: String,
    },
    ContactAdd {
        account: u32,
        jid: String,
        name: Option<String>,
        group: Option<String>,
    },
    ContactRemove {
        account: u32,
        jid: String,
    },
    ContactBlock {
        account: u32,
        jid: String,
        block: bool,
    },
    ContactTooltip {
        account: u32,
        jid: String,
        text: Option<String>,
    },
    TabsList,
    Tab {
        kind: TabAction,
        account: u32,
        jid: String,
    },
    CommandUpdate {
        command: String,
        label: Option<String>,
        hidden: Option<bool>,
    },
    PlaySound {
        sound: &'static str,
    },
    HttpGet {
        url: String,
        host: String,
        max: usize,
    },
    /// API 2: zgłoszenie filtra wiadomości (`hejka.filter`).
    FilterRegister {
        phase: Phase,
    },
    /// API 2: `http-post` (uprawnienie `http` – decyzja użytkownika 2026-12-09).
    HttpPost {
        url: String,
        host: String,
        max: usize,
        body: String,
        content_type: String,
    },
    // ---- API 3
    /// Od 0.9.28: `http-request` (uprawnienie `http` – decyzja użytkownika 2026-12-25) – metoda, nagłówki, treść;
    /// odpowiedź z każdym kodem ocenia wtyczka.
    HttpRequest {
        method: String,
        url: String,
        host: String,
        max: usize,
        headers: Vec<(String, String)>,
        body: String,
    },
    /// Konta programu (wzór `GetUserUID`, `GetNetworkState`, `GetAccountInfo`, `DefaultNick`).
    AccountsList,
    /// Prośba o uwagę (XEP-0224, wzór `Contacts/Attention`).
    AttentionSend {
        account: u32,
        jid: String,
    },
    /// Wiersz informacji w otwartej karcie (wzór `AddLineInfo`, `System/Error`).
    ChatInfo {
        account: u32,
        jid: String,
        text: String,
    },
    /// Znaczek przy karcie (wzór `TabCaption`, `TabImage`); `None` usuwa.
    TabBadge {
        account: u32,
        jid: String,
        badge: Option<Badge>,
    },
    /// Znaczek przy kontakcie na liście (wzór `BuddyFill`, `SetHTMLStatus` – bez HTML).
    ContactBadge {
        account: u32,
        jid: String,
        badge: Option<Badge>,
    },
    /// Okno programu ze stałej listy (wzór `RunAction`, `AddForm`).
    Open(OpenTarget),
    /// Słuchany utwór (wzór `CurrentSong`); `None` – koniec słuchania.
    NowPlaying(Option<hejka_xmpp::Tune>),
    /// Strona `https://` w przeglądarce systemu (wzór `OpenURL`) – tylko po poleceniu użytkownika.
    /// API 3 (od 0.9.25): położenie użytkownika za jego zgodą (`location.rs`).
    LocationGet,
    OpenUrl {
        url: String,
    },
    /// Zapytanie IQ w przestrzeni wtyczki (wzór `SendXML`); odpowiedź do [`XMPP_IQ_WAIT`].
    XmppIq {
        account: u32,
        to: String,
        set: bool,
        payload: hejka_xmpp::XmlElement,
    },
    /// Wiadomość z elementem rozszerzenia wtyczki (i opcjonalną treścią).
    XmppMessage {
        account: u32,
        to: String,
        chat: bool,
        body: String,
        payload: hejka_xmpp::XmlElement,
    },
    /// Źródło powiadomień (wzór `NewsSource/Add`): identyfikator, nazwa, ikona z `plugin.icons`.
    NewsSource {
        source: String,
        name: String,
        icon: Option<String>,
    },
    /// Wpis źródła w widoku „Powiadomienia” (wzór `NewsSource/Item`).
    NewsItem {
        source: String,
        title: String,
        text: String,
        time: Option<i64>,
        url: String,
        /// Rozmowa w programie (od 0.9.9) – tylko od sesji konta wtyczki sieci (`room`).
        open: Option<hejka_core::events::NewsTarget>,
        /// Klucz wpisu (`key`, od 0.9.14) i konto sesji – przeczytanie wraca do wtyczki sieci.
        notify: Option<hejka_core::events::NewsKey>,
        key: Option<String>,
    },
    /// Zaczep na wiadomości innych wtyczek o tej nazwie (wzór `HookEvent`).
    HookRegister {
        name: String,
    },
    /// Wiadomość do wtyczek zaczepionych na nazwę (wzór `SendHook`); bez odpowiedzi.
    HookSend {
        name: String,
        data: Value,
    },
    /// Odpowiedź na zdarzenie `xmpp-iq`: element (`None` – pusty wynik) albo błąd.
    XmppIqReply {
        request: u64,
        payload: Option<hejka_xmpp::XmlElement>,
        error: bool,
    },
    /// Forma doręczenia (od 0.9.10): program wysyła plik wysyłki `upload` formularzem na `url`.
    FileUploadSend {
        upload: u64,
        url: String,
        host: String,
        form: hejka_xmpp::http::Form,
        max: usize,
    },
    /// Koniec wysyłki: rozmówca dostaje `text` i odnośnik `url`.
    FileUploadDone {
        upload: u64,
        url: String,
        text: Option<String>,
    },
    /// Wysyłka nieudana – komunikat z powodem i „Ponów”.
    FileUploadError {
        upload: u64,
        text: String,
    },
}

/// Okno programu otwierane przez wtyczkę (`open`, API 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenTarget {
    /// Strona wtyczki w Ustawieniach → Dodatki (jej ustawienia).
    Settings,
    /// Historia rozmów z kontaktem (pokojem).
    Archive { account: u32, jid: String },
    /// Wizytówka kontaktu.
    VCard { account: u32, jid: String },
    /// Okno „Dodaj kontakt” z wypełnionym adresem.
    AddContact { account: Option<u32>, jid: String },
    /// Rozmowa z kontaktem (karta na wierzchu).
    Chat { account: u32, jid: String },
    /// Konferencja, w której konto jest (karta na wierzchu).
    Room { account: u32, room: String },
}

/// Akcja na karcie okna rozmów (API 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabAction {
    Open,
    Close,
    Focus,
}

impl Action {
    /// Uprawnienie wymagane przez akcję (`log` – żadne).
    pub fn permission(&self) -> Option<Permission> {
        Some(match self {
            Action::SendMessage { .. } => Permission::MessagesSend,
            Action::Window { .. } => Permission::UiWindows,
            Action::Notify { .. } => Permission::Notify,
            Action::SetStatus { .. } => Permission::StatusWrite,
            Action::InsertText { .. } => Permission::ChatInsert,
            Action::StorageGet { .. } | Action::StorageSet { .. } => Permission::Storage,
            Action::ContactsList { .. }
            | Action::ContactGet { .. }
            | Action::ContactVCard { .. }
            | Action::ContactTooltip { .. } => Permission::ContactsRead,
            Action::ContactAdd { .. }
            | Action::ContactRemove { .. }
            | Action::ContactBlock { .. } => Permission::ContactsWrite,
            Action::TabsList => Permission::TabsRead,
            Action::Tab { .. } => Permission::TabsWrite,
            Action::PlaySound { .. } => Permission::Sound,
            Action::HttpGet { .. } | Action::HttpPost { .. } | Action::HttpRequest { .. } => {
                Permission::Http
            }
            Action::FileUploadSend { .. }
            | Action::FileUploadDone { .. }
            | Action::FileUploadError { .. } => Permission::FilesUpload,
            Action::FilterRegister { phase } => phase.permission(),
            Action::NowPlaying(_) => Permission::Tune,
            Action::XmppIq { .. } | Action::XmppMessage { .. } | Action::XmppIqReply { .. } => {
                Permission::Xmpp
            }
            Action::NewsSource { .. } | Action::NewsItem { .. } => Permission::News,
            Action::AccountsList => Permission::StatusRead,
            Action::AttentionSend { .. } => Permission::MessagesSend,
            Action::ChatInfo { .. } => Permission::ChatInfo,
            Action::TabBadge { .. } => Permission::TabsWrite,
            Action::ContactBadge { .. } => Permission::ContactsRead,
            // Rozmowa na wierzchu – jak otwarcie karty (`tab-open`); inne okna nie dają wtyczce danych.
            Action::Open(OpenTarget::Chat { .. }) => Permission::TabsWrite,
            Action::Log { .. }
            | Action::CommandUpdate { .. }
            | Action::Open(_)
            | Action::OpenUrl { .. }
            | Action::LocationGet
            | Action::HookRegister { .. }
            | Action::HookSend { .. } => return None,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    api: u32,
    name: String,
    #[serde(default)]
    args: Value,
}

fn text_arg(args: &Value, key: &str, max: usize, required: bool) -> Result<Option<String>, String> {
    match args.get(key) {
        None | Some(Value::Null) if !required => Ok(None),
        None | Some(Value::Null) => Err(format!("brak argumentu „{key}”")),
        Some(Value::String(s)) => {
            if s.chars().count() > max {
                return Err(format!("„{key}” jest za długi (najwięcej {max} znaków)"));
            }
            Ok(Some(s.clone()))
        }
        Some(_) => Err(format!("„{key}” musi być tekstem")),
    }
}

fn account_arg(args: &Value) -> Result<Option<u32>, String> {
    match args.get("account") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| "„account” musi być numerem konta".into()),
    }
}

fn required_account(args: &Value) -> Result<u32, String> {
    account_arg(args)?.ok_or_else(|| "brak argumentu „account”".into())
}

/// Znaczek (`tab-badge`, `contact-badge`): `text` do `max` znaków albo `icon` – nazwa
/// z `plugin.icons`; bez obu – usunięcie.
fn badge_arg(a: &Value, max: usize) -> Result<Option<Badge>, String> {
    let text = match text_arg(a, "text", max, false)? {
        None => None,
        Some(t) => {
            let t = contact::clean_text(&t, max);
            if t.trim().is_empty() {
                return Err("„text” nie może być pusty".into());
            }
            Some(t)
        }
    };
    let icon = text_arg(a, "icon", 64, false)?;
    if icon
        .as_deref()
        .is_some_and(|i| !hejka_theme::is_valid_id(i))
    {
        return Err("„icon”: nazwa ikony z „plugin.icons”".into());
    }
    Ok((text.is_some() || icon.is_some()).then_some(Badge { text, icon }))
}

/// Adres kontaktu (bez zasobu) z argumentu.
fn bare_arg(args: &Value, key: &str) -> Result<String, String> {
    let raw = text_arg(args, key, 3071, true)?.unwrap_or_default();
    crate::net::bare_jid(&raw).map_err(|e| format!("„{key}”: {e}"))
}

/// Nazwa zaczepu: litery, cyfry, `.`, `_`, `-`, `/` (ASCII), 1–[`MAX_HOOK_NAME`] znaków.
fn hook_name(args: &Value) -> Result<String, String> {
    let n = text_arg(args, "name", MAX_HOOK_NAME, true)?.unwrap_or_default();
    if n.is_empty()
        || !n
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
    {
        return Err(format!(
            "„name”: litery, cyfry, „.”, „_”, „-”, „/”, do {MAX_HOOK_NAME} znaków"
        ));
    }
    Ok(n)
}

/// Zaczep `name` wtyczki `id` (powtórzony – bez zmian); najwyżej [`MAX_HOOKS`] na wtyczkę.
fn add_hook(hooks: &mut Vec<(String, String)>, id: &str, name: &str) -> Result<(), String> {
    if hooks.iter().any(|(p, n)| p == id && n == name) {
        return Ok(());
    }
    if hooks.iter().filter(|(p, _)| p == id).count() >= MAX_HOOKS {
        return Err(format!("najwyżej {MAX_HOOKS} zaczepów jednej wtyczki"));
    }
    hooks.push((id.to_owned(), name.to_owned()));
    Ok(())
}

/// Odbiorcy wiadomości `name` od `from`: zaczepione wtyczki w kolejności rejestracji, bez nadawcy.
fn hook_recipients(hooks: &[(String, String)], from: &str, name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (p, n) in hooks {
        if n == name && p != from && !out.contains(p) {
            out.push(p.clone());
        }
    }
    out
}

/// Wiadomość zaczepu `name` od wtyczki `from` do zaczepionych wtyczek: JS – zdarzeniem `hook`,
/// protokołowym (WASM, API 3) – do każdej ich połączonej sesji konta. Zwraca liczbę wtyczek.
fn hook_deliver(app: &AppHandle, from: &str, name: &str, data: Value) -> usize {
    let plugins = app.state::<Plugins>();
    // Tylko wtyczki włączone i bez trybu awaryjnego (jak inne zdarzenia).
    let enabled = plugins.recipients(None, Some(from));
    let to: Vec<String> = hook_recipients(&lock(&plugins.hooks), from, name)
        .into_iter()
        .filter(|p| enabled.contains(p))
        .collect();
    let n = to.len();
    let protocols: Vec<String> = plugins.protocols().into_iter().map(|(p, _, _)| p).collect();
    let (wasm, js): (Vec<String>, Vec<String>) =
        to.into_iter().partition(|p| protocols.contains(p));
    let payload = json!({ "name": name, "data": data, "from": from });
    if !wasm.is_empty() {
        let net = app.state::<crate::net::Net>();
        for acc in app.state::<crate::state::AppState>().accounts() {
            if acc.protocol.as_ref().is_some_and(|p| wasm.contains(p)) {
                // Konto rozłączone – sesji nie ma, wiadomość przepada (jak dla wyłączonej wtyczki).
                let _ = net.send(
                    hejka_core::account::AccountId(acc.id),
                    hejka_xmpp::Command::Plugin {
                        name: "hook".into(),
                        data: payload.clone(),
                    },
                );
            }
        }
    }
    emit_event(app, js, "hook", payload);
    n
}

/// Adresat strofy wtyczki (`to`): konto, serwer albo usługa, z zasobem albo bez.
fn xmpp_to_arg(args: &Value) -> Result<String, String> {
    let raw = text_arg(args, "to", 3071, true)?.unwrap_or_default();
    let raw = raw.trim();
    let (bare, resource) = match raw.split_once('/') {
        Some((b, r)) => (b, Some(r)),
        None => (raw, None),
    };
    let bare = if bare.contains('@') {
        crate::net::bare_jid(bare)
    } else {
        hejka_core::jid::normalize_domain(bare).map_err(|e| e.to_string())
    }
    .map_err(|e| format!("„to”: {e}"))?;
    match resource {
        None => Ok(bare),
        Some(r) => {
            hejka_core::jid::check_resource(r).map_err(|e| format!("„to”: {e}"))?;
            Ok(format!("{bare}/{r}"))
        }
    }
}

/// Element XML wtyczki (`payload`, API 3) – kształt; przestrzeń i limity sprawdza wykonanie
/// ([`hejka_xmpp::XmlElement::build`] z przestrzeniami wtyczki).
fn xml_arg(args: &Value) -> Result<hejka_xmpp::XmlElement, String> {
    let v = args.get("payload").ok_or("brak argumentu „payload”")?;
    let el: hejka_xmpp::XmlElement = serde_json::from_value(v.clone())
        .map_err(|_| "„payload”: element { name, ns, attrs, children }".to_owned())?;
    // Tu kształt, limity i przestrzeń spoza rdzenia; przestrzeń z opisu wtyczki – przy wykonaniu.
    let ns = el.ns.clone().unwrap_or_default();
    el.check(&[ns]).map_err(|e| format!("„payload”: {e}"))?;
    Ok(el)
}

/// Adres rozmówcy (także „pokój/pseudonim” i pokój) z argumentu.
fn peer_arg(args: &Value, key: &str) -> Result<String, String> {
    let raw = text_arg(args, key, 3071, true)?.unwrap_or_default();
    crate::net::peer_jid(&raw).map_err(|e| format!("„{key}”: {e}"))
}

fn bool_arg(args: &Value, key: &str) -> Result<Option<bool>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(format!("„{key}” musi być true albo false")),
    }
}

/// Adres dla klienta HTTP wtyczki: tylko `https`, host do sprawdzenia z listą `plugin.http`.
fn http_url(raw: &str) -> Result<(String, String), String> {
    let url = hejka_xmpp::http::Url::parse(raw).map_err(|e| format!("„url”: {e}"))?;
    if !url.https {
        return Err("„url”: tylko adresy https://".into());
    }
    if url.host.parse::<std::net::IpAddr>().is_ok() || url.host.starts_with('[') {
        return Err("„url”: nazwa serwera, nie adres IP".into());
    }
    Ok((url.to_string(), url.host.to_ascii_lowercase()))
}

/// Numer wysyłki formy doręczenia (`upload`).
fn upload_arg(args: &Value) -> Result<u64, String> {
    args.get("upload")
        .and_then(Value::as_u64)
        .ok_or_else(|| "„upload” musi być numerem wysyłki".into())
}

/// Nagłówek żądania formy doręczenia: `Authorization`, `Accept`, `Accept-Language` albo `X-*`.
fn upload_header_ok(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let token = !name.is_empty()
        && name.len() <= 64
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    token
        && (matches!(
            lower.as_str(),
            "authorization" | "accept" | "accept-language"
        ) || (lower.starts_with("x-") && lower.len() > 2 && !lower.starts_with("x-forwarded")))
}

/// Pary `{ nazwa: tekst }` (pola formularza albo nagłówki) – najwyżej `limit`, każda sprawdzona.
fn pairs_arg(
    args: &Value,
    key: &str,
    limit: usize,
    ok: impl Fn(&str, &str) -> bool,
) -> Result<Vec<(String, String)>, String> {
    let map = match args.get(key) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Object(m)) => m,
        Some(_) => return Err(format!("„{key}” musi być obiektem {{ nazwa: tekst }}")),
    };
    if map.len() > limit {
        return Err(format!("„{key}”: najwięcej {limit} wpisów"));
    }
    map.iter()
        .map(|(n, v)| {
            let v = v.as_str().ok_or_else(|| {
                format!("„{key}.{}” musi być tekstem", contact::clean_text(n, 40))
            })?;
            if !ok(n, v) {
                return Err(format!(
                    "„{key}”: niedozwolony wpis „{}”",
                    contact::clean_text(n, 40)
                ));
            }
            Ok((n.clone(), v.to_owned()))
        })
        .collect()
}

/// Sprawdza akcję wtyczki: wersja API, rozmiar, nazwa, argumenty i uprawnienie.
pub fn parse_action(granted: &[Permission], request: &Value) -> Result<Action, String> {
    let size = serde_json::to_vec(request)
        .map(|v| v.len())
        .unwrap_or(usize::MAX);
    let max = if request["name"]
        .as_str()
        .is_some_and(|n| WINDOW_ACTIONS.contains(&n))
    {
        MAX_WINDOW_ACTION_BYTES
    } else {
        MAX_ACTION_BYTES
    };
    if size > max {
        return Err(format!("akcja jest za duża (najwięcej {} KiB)", max / 1024));
    }
    let req: Request =
        serde_json::from_value(request.clone()).map_err(|e| format!("zła akcja: {e}"))?;
    if !(MIN_API..=API).contains(&req.api) {
        return Err(format!(
            "nieobsługiwana wersja API {} (program zna wersje {MIN_API}–{API})",
            req.api
        ));
    }
    let a = &req.args;
    if !(a.is_object() || a.is_null()) {
        return Err("argumenty akcji muszą być obiektem".into());
    }
    let window = WINDOW_ACTIONS.iter().find(|n| **n == req.name);
    let action = match req.name.as_str() {
        _ if let Some(name) = window => Action::Window {
            name,
            args: req.args.clone(),
        },
        "send-message" => Action::SendMessage {
            account: account_arg(a)?,
            to: text_arg(a, "to", 3071, true)?.unwrap_or_default(),
            body: text_arg(a, "body", MAX_TEXT * 2, true)?.unwrap_or_default(),
        },
        "notify" => Action::Notify {
            title: text_arg(a, "title", 120, false)?.unwrap_or_default(),
            text: text_arg(a, "text", 400, true)?.unwrap_or_default(),
        },
        "set-status" => {
            let status = match a.get("status") {
                None | Some(Value::Null) => None,
                Some(v) => Some(
                    serde_json::from_value::<Availability>(v.clone())
                        .map_err(|_| "nieznany stan".to_owned())?,
                ),
            };
            let description = text_arg(a, "description", contact::MAX_STATUS, false)?;
            if status.is_none() && description.is_none() {
                return Err("podaj „status” albo „description”".into());
            }
            let account = account_arg(a)?;
            let to = match a.get("to") {
                None | Some(Value::Null) => None,
                Some(_) => Some(peer_arg(a, "to")?),
            };
            if to.is_some() && account.is_none() {
                return Err("stan kierowany („to”) wymaga argumentu „account”".into());
            }
            Action::SetStatus {
                status,
                description,
                account,
                to,
            }
        }
        "insert-text" => Action::InsertText {
            account: account_arg(a)?.ok_or("brak argumentu „account”")?,
            jid: text_arg(a, "jid", 3071, true)?.unwrap_or_default(),
            text: text_arg(a, "text", MAX_TEXT, true)?.unwrap_or_default(),
        },
        "storage-get" | "storage-set" => {
            let key = text_arg(a, "key", MAX_KEY, true)?.unwrap_or_default();
            if !valid_key(&key) {
                return Err("klucz: litery, cyfry, „.”, „_”, „-” (do 64 znaków)".into());
            }
            if req.name == "storage-get" {
                Action::StorageGet { key }
            } else {
                let value = match a.get("value") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(s)) if s.len() <= MAX_VALUE => Some(s.clone()),
                    Some(Value::String(_)) => {
                        return Err(format!(
                            "wartość jest za długa (najwięcej {} KiB)",
                            MAX_VALUE / 1024
                        ));
                    }
                    Some(_) => return Err("wartość musi być tekstem albo null".into()),
                };
                Action::StorageSet { key, value }
            }
        }
        // Dziennik: dłuższy tekst przycięty (nie błąd).
        "log" => Action::Log {
            text: contact::clean_text(
                &text_arg(a, "text", MAX_TEXT, true)?.unwrap_or_default(),
                MAX_MESSAGE,
            ),
        },
        "contacts-list" => Action::ContactsList {
            account: account_arg(a)?,
        },
        "contact-get" | "contact-vcard" | "contact-remove" => {
            let account = required_account(a)?;
            let jid = bare_arg(a, "jid")?;
            match req.name.as_str() {
                "contact-get" => Action::ContactGet { account, jid },
                "contact-vcard" => Action::ContactVCard { account, jid },
                _ => Action::ContactRemove { account, jid },
            }
        }
        "contact-add" => Action::ContactAdd {
            account: required_account(a)?,
            jid: bare_arg(a, "jid")?,
            name: text_arg(a, "name", contact::MAX_NAME, false)?
                .map(|n| contact::clean_text(&n, contact::MAX_NAME))
                .filter(|n| !n.is_empty()),
            group: text_arg(a, "group", contact::MAX_NAME, false)?,
        },
        "contact-block" => Action::ContactBlock {
            account: required_account(a)?,
            jid: bare_arg(a, "jid")?,
            block: bool_arg(a, "block")?.unwrap_or(true),
        },
        "contact-tooltip" => Action::ContactTooltip {
            account: required_account(a)?,
            jid: bare_arg(a, "jid")?,
            text: text_arg(a, "text", MAX_TIP, false)?
                .map(|t| contact::clean_text(&t, MAX_TIP))
                .filter(|t| !t.is_empty()),
        },
        "tabs-list" => Action::TabsList,
        "accounts-list" => Action::AccountsList,
        "attention-send" => Action::AttentionSend {
            account: required_account(a)?,
            jid: bare_arg(a, "jid")?,
        },
        "chat-info" => {
            let text = contact::clean_text(
                &text_arg(a, "text", MAX_INFO, true)?.unwrap_or_default(),
                MAX_INFO,
            );
            if text.trim().is_empty() {
                return Err("„text” nie może być pusty".into());
            }
            Action::ChatInfo {
                account: required_account(a)?,
                jid: peer_arg(a, "jid")?,
                text,
            }
        }
        "tab-badge" => Action::TabBadge {
            account: required_account(a)?,
            jid: peer_arg(a, "jid")?,
            badge: badge_arg(a, MAX_BADGE)?,
        },
        "open" => {
            let window = text_arg(a, "window", 32, true)?.unwrap_or_default();
            Action::Open(match window.as_str() {
                "settings" => OpenTarget::Settings,
                "archive" => OpenTarget::Archive {
                    account: required_account(a)?,
                    jid: peer_arg(a, "jid")?,
                },
                "vcard" => OpenTarget::VCard {
                    account: required_account(a)?,
                    jid: bare_arg(a, "jid")?,
                },
                "add-contact" => OpenTarget::AddContact {
                    account: account_arg(a)?,
                    jid: bare_arg(a, "jid")?,
                },
                "chat" => OpenTarget::Chat {
                    account: required_account(a)?,
                    jid: peer_arg(a, "jid")?,
                },
                _ => {
                    return Err("„window”: settings, archive, vcard, add-contact albo chat".into());
                }
            })
        }
        "news-source" => {
            let source = text_arg(a, "source", hejka_core::events::MAX_NEWS_SOURCE_ID, true)?
                .unwrap_or_default();
            if !hejka_core::events::valid_news_source(&source) {
                return Err("„source”: małe litery, cyfry, „-”, „_”, do 32 znaków".into());
            }
            let name = contact::clean_text(
                &text_arg(a, "name", hejka_core::events::MAX_NEWS_NAME * 4, true)?
                    .unwrap_or_default(),
                hejka_core::events::MAX_NEWS_NAME,
            );
            if name.trim().is_empty() {
                return Err("„name” nie może być pusty".into());
            }
            Action::NewsSource {
                source,
                name,
                icon: text_arg(a, "icon", 64, false)?,
            }
        }
        "news-item" => {
            let source = text_arg(a, "source", hejka_core::events::MAX_NEWS_SOURCE_ID, true)?
                .unwrap_or_default();
            let title = contact::clean_text(
                &text_arg(a, "title", hejka_core::events::MAX_NEWS_TITLE * 4, true)?
                    .unwrap_or_default(),
                hejka_core::events::MAX_NEWS_TITLE,
            );
            if title.trim().is_empty() {
                return Err("„title” nie może być pusty".into());
            }
            let url = text_arg(a, "url", hejka_core::events::MAX_NEWS_URL, false)?
                .unwrap_or_default()
                .trim()
                .to_owned();
            if !hejka_core::events::valid_news_url(&url) {
                return Err("„url”: tylko adres https://".into());
            }
            let time = match a.get("time") {
                None | Some(Value::Null) => None,
                Some(v) => Some(
                    v.as_i64()
                        .filter(|t| *t >= 0)
                        .ok_or("„time”: sekundy od 1970 r.")?,
                ),
            };
            let key = match a.get("key") {
                None | Some(Value::Null) => None,
                Some(v) => Some(
                    v.as_str()
                        .filter(|k| hejka_core::events::valid_news_key(k))
                        .ok_or("„key”: do 64 znaków – litery, cyfry, . _ : -")?
                        .to_owned(),
                ),
            };
            Action::NewsItem {
                source,
                title,
                text: text_arg(a, "text", MAX_TEXT, false)?.unwrap_or_default(),
                time,
                url,
                open: None,
                notify: None,
                key,
            }
        }
        "hook-register" => Action::HookRegister {
            name: hook_name(a)?,
        },
        "hook-send" => {
            let data = a.get("data").cloned().unwrap_or(Value::Null);
            if data.to_string().len() > MAX_VALUE {
                return Err(format!("„data”: najwyżej {} KiB", MAX_VALUE / 1024));
            }
            Action::HookSend {
                name: hook_name(a)?,
                data,
            }
        }
        "xmpp-iq" => Action::XmppIq {
            account: required_account(a)?,
            to: xmpp_to_arg(a)?,
            set: match text_arg(a, "type", 8, true)?.as_deref() {
                Some("get") => false,
                Some("set") => true,
                _ => return Err("„type”: get albo set".into()),
            },
            payload: xml_arg(a)?,
        },
        "xmpp-message" => Action::XmppMessage {
            account: required_account(a)?,
            to: xmpp_to_arg(a)?,
            chat: match text_arg(a, "type", 8, false)?.as_deref() {
                None | Some("chat") => true,
                Some("normal") => false,
                _ => return Err("„type”: chat albo normal".into()),
            },
            body: match text_arg(a, "body", MAX_TEXT * 2, false)? {
                None => String::new(),
                Some(b) => {
                    let (b, truncated) = contact::clean_message(&b);
                    if truncated {
                        return Err("„body”: za długa treść".into());
                    }
                    b
                }
            },
            payload: xml_arg(a)?,
        },
        "xmpp-iq-reply" => Action::XmppIqReply {
            request: a
                .get("request")
                .and_then(Value::as_u64)
                .ok_or("„request”: numer zapytania ze zdarzenia „xmpp-iq”")?,
            error: bool_arg(a, "error")?.unwrap_or(false),
            payload: match a.get("payload") {
                None | Some(Value::Null) => None,
                Some(_) => Some(xml_arg(a)?),
            },
        },
        "now-playing" => {
            let field = |k: &str, max: usize| -> Result<String, String> {
                Ok(text_arg(a, k, max * 4, false)?
                    .map(|t| contact::clean_text(&t, max))
                    .unwrap_or_default())
            };
            let max = hejka_xmpp::MAX_TUNE_FIELD;
            let uri = text_arg(a, "uri", hejka_xmpp::MAX_TUNE_URI, false)?.unwrap_or_default();
            let clean_uri = hejka_xmpp::clean_tune_uri(&uri);
            if !uri.trim().is_empty() && clean_uri.is_empty() {
                return Err("„uri”: tylko adres http:// albo https://".into());
            }
            let length = match a.get("length") {
                None | Some(Value::Null) => None,
                Some(v) => Some(
                    v.as_u64()
                        .and_then(|n| u16::try_from(n).ok())
                        .ok_or("„length”: sekundy, 0–65535")?,
                ),
            };
            let tune = hejka_xmpp::Tune {
                artist: field("artist", max)?,
                title: field("title", max)?,
                source: field("source", max)?,
                length,
                uri: clean_uri,
            };
            Action::NowPlaying(hejka_xmpp::clean_tune(&tune))
        }
        "location-get" => Action::LocationGet,
        "open-url" => {
            let url = text_arg(a, "url", 2048, true)?.unwrap_or_default();
            if !url.trim().to_ascii_lowercase().starts_with("https://") {
                return Err("„url”: tylko adres https://".into());
            }
            Action::OpenUrl {
                url: crate::services::check_url(&url)?,
            }
        }
        "contact-badge" => Action::ContactBadge {
            account: required_account(a)?,
            jid: bare_arg(a, "jid")?,
            badge: badge_arg(a, MAX_CONTACT_BADGE)?,
        },
        "tab-open" | "tab-close" | "tab-focus" => Action::Tab {
            kind: match req.name.as_str() {
                "tab-open" => TabAction::Open,
                "tab-close" => TabAction::Close,
                _ => TabAction::Focus,
            },
            account: required_account(a)?,
            jid: peer_arg(a, "jid")?,
        },
        "command-update" => {
            let command = text_arg(a, "command", 64, true)?.unwrap_or_default();
            if !is_valid_addon_id(&command) {
                return Err("„command”: identyfikator polecenia z opisu wtyczki".into());
            }
            let label = match text_arg(a, "label", 64, false)? {
                None => None,
                Some(l) => {
                    let l = contact::clean_text(&l, 64);
                    if l.trim().is_empty() {
                        return Err("„label” nie może być pusty".into());
                    }
                    Some(l)
                }
            };
            let hidden = bool_arg(a, "hidden")?;
            if label.is_none() && hidden.is_none() {
                return Err("podaj „label” albo „hidden”".into());
            }
            Action::CommandUpdate {
                command,
                label,
                hidden,
            }
        }
        "play-sound" => {
            let name = text_arg(a, "sound", 40, true)?.unwrap_or_default();
            let sound = hejka_theme::sounds::EVENTS
                .iter()
                .find(|e| e.id == name)
                .map(|e| e.id)
                .ok_or_else(|| format!("nieznany dźwięk „{}”", contact::clean_text(&name, 40)))?;
            Action::PlaySound { sound }
        }
        "filter-register" => Action::FilterRegister {
            phase: match text_arg(a, "phase", 16, true)?.as_deref() {
                Some("send") => Phase::Send,
                Some("display") => Phase::Display,
                Some("status") => Phase::Status,
                _ => return Err("„phase”: „send”, „display” albo „status”".into()),
            },
        },
        "http-get" | "http-post" | "http-request" => {
            let (url, host) = http_url(
                &text_arg(a, "url", hejka_xmpp::http::MAX_URL, true)?.unwrap_or_default(),
            )?;
            let max = match a.get("max") {
                None | Some(Value::Null) => HTTP_DEFAULT,
                Some(v) => v
                    .as_u64()
                    .filter(|n| (1..=HTTP_MAX as u64).contains(n))
                    .ok_or_else(|| format!("„max”: od 1 do {HTTP_MAX} bajtów"))?
                    as usize,
            };
            if req.name == "http-get" {
                Action::HttpGet { url, host, max }
            } else {
                let given = a.get("body").is_some_and(|b| !b.is_null());
                let body = match a.get("body") {
                    None | Some(Value::Null) => String::new(),
                    Some(Value::String(b)) if b.len() <= HTTP_POST_MAX => b.clone(),
                    Some(Value::String(_)) => {
                        return Err(format!("„body”: najwięcej {HTTP_POST_MAX} bajtów"));
                    }
                    Some(_) => return Err("„body” musi być tekstem".into()),
                };
                if req.name == "http-request" {
                    let method = text_arg(a, "method", 8, false)?.unwrap_or_else(|| "GET".into());
                    if !hejka_xmpp::http::METHODS.contains(&method.as_str()) {
                        return Err("„method”: GET, POST, PUT, PATCH albo DELETE".into());
                    }
                    if method == "GET" && given {
                        return Err("GET bez treści".into());
                    }
                    let headers = hejka_wasm::session::check_headers(
                        a,
                        false,
                        hejka_wasm::session::request_header_allowed,
                    )?;
                    Action::HttpRequest {
                        method,
                        url,
                        host,
                        max,
                        headers,
                        body,
                    }
                } else {
                    let content_type = match text_arg(a, "type", 128, false)? {
                        None => POST_TYPE.to_owned(),
                        Some(t) if hejka_xmpp::http::content_type_ok(&t) => t,
                        Some(_) => {
                            return Err("„type”: typ/podtyp, opcjonalnie „; charset=…”".into());
                        }
                    };
                    Action::HttpPost {
                        url,
                        host,
                        max,
                        body,
                        content_type,
                    }
                }
            }
        }
        "file-upload-send" => {
            let (url, host) = http_url(
                &text_arg(a, "url", hejka_xmpp::http::MAX_URL, true)?.unwrap_or_default(),
            )?;
            let method = match text_arg(a, "method", 8, false)?.as_deref() {
                None | Some("POST") => "POST",
                Some("PUT") => "PUT",
                Some(_) => return Err("„method”: „POST” albo „PUT”".into()),
            };
            let field = text_arg(a, "field", 64, false)?.unwrap_or_else(|| "file".into());
            if !hejka_xmpp::http::form_field_ok(&field) {
                return Err("„field”: litery, cyfry, „-”, „_”, „.”, do 64 znaków".into());
            }
            let fields = pairs_arg(a, "form", 16, |n, v| {
                hejka_xmpp::http::form_field_ok(n) && v.len() <= 4096
            })?;
            let headers = pairs_arg(a, "headers", 8, |n, v| {
                upload_header_ok(n) && hejka_xmpp::http::header_value_ok(v)
            })?;
            let max = match a.get("max") {
                None | Some(Value::Null) => HTTP_DEFAULT,
                Some(v) => v
                    .as_u64()
                    .filter(|n| (1..=HTTP_MAX as u64).contains(n))
                    .ok_or_else(|| format!("„max”: od 1 do {HTTP_MAX} bajtów"))?
                    as usize,
            };
            Action::FileUploadSend {
                upload: upload_arg(a)?,
                url,
                host,
                form: hejka_xmpp::http::Form {
                    method: method.into(),
                    field,
                    fields,
                    headers,
                    file_name: String::new(),
                    content_type: String::new(),
                },
                max,
            }
        }
        "file-upload-done" => {
            let url = text_arg(a, "url", hejka_xmpp::http::MAX_URL, true)?
                .unwrap_or_default()
                .trim()
                .to_owned();
            if !hejka_xmpp::http::Url::parse(&url).is_ok_and(|u| u.https) {
                return Err("„url”: tylko adres https://".into());
            }
            let text = text_arg(a, "text", 500, false)?
                .map(|t| contact::clean_text(&t, 500))
                .filter(|t| !t.trim().is_empty());
            Action::FileUploadDone {
                upload: upload_arg(a)?,
                url,
                text,
            }
        }
        "file-upload-error" => {
            let text =
                contact::clean_text(&text_arg(a, "text", 300, true)?.unwrap_or_default(), 300);
            Action::FileUploadError {
                upload: upload_arg(a)?,
                text: if text.trim().is_empty() {
                    tr!("wysyłka nieudana")
                } else {
                    text
                },
            }
        }
        other => {
            return Err(format!(
                "nieznana akcja „{}”",
                contact::clean_text(other, 40)
            ));
        }
    };
    if let Some(p) = action.permission()
        && !granted.contains(&p)
    {
        return Err(tr!(
            "brak uprawnienia „{id}” ({label})",
            id = p.id(),
            label = i18n::tr(p.label()).to_lowercase()
        ));
    }
    Ok(action)
}

/// Usługi programu dla wtyczki protokołowej API 2 (`hejka-wasm` [`PluginHost`]): powiadomienie
/// i dane wtyczki – z tymi samymi uprawnieniami i limitami co dla wtyczek JS.
///
/// [`PluginHost`]: hejka_wasm::PluginHost
pub struct ProtocolHost {
    pub app: AppHandle,
    pub id: String,
    pub granted: Vec<Permission>,
    /// Konto sesji (okna wtyczki API 3) albo numer sesji konfiguracji ([`crate::account_windows`]).
    pub account: u32,
}

impl ProtocolHost {
    /// Nazwa wtyczki z opisu (do okien programu).
    fn name(&self) -> String {
        self.app
            .state::<Plugins>()
            .lib
            .plugin(&self.id)
            .map(|(m, _, _)| m.name)
            .unwrap_or_else(|_| self.id.clone())
    }

    fn need(&self, p: Permission) -> Result<(), String> {
        if self.granted.contains(&p) {
            Ok(())
        } else {
            Err(tr!("brak uprawnienia „{id}”", id = p.id()))
        }
    }
}

/// Wiersze stanu konta wtyczki sieci (`info`): napis – wartość.
type InfoRows = Vec<(String, String)>;

/// Koniec sesji konta – jej stan znika ze strony wtyczki.
impl Drop for ProtocolHost {
    fn drop(&mut self) {
        let plugins = self.app.state::<Plugins>();
        if lock(&plugins.status)
            .remove(&(self.id.clone(), self.account))
            .is_some()
        {
            let _ = self.app.emit("plugins-state", ());
        }
    }
}

impl hejka_wasm::PluginHost for ProtocolHost {
    fn news(&self, name: &str, args: &Value) -> Result<(), String> {
        // Wpis z kluczem przeczytany w innym programie (od 0.9.27; pola sprawdziła sesja).
        if name == "news-read" {
            self.need(Permission::News)?;
            let source = args["source"].as_str().unwrap_or_default().to_owned();
            let key = hejka_core::events::NewsKey {
                account: self.account,
                key: args["key"].as_str().unwrap_or_default().to_owned(),
            };
            let (app, id) = (self.app.clone(), self.id.clone());
            // Tą samą drogą co `news-item`, żeby odczyt nie wyprzedził dodania wpisu.
            tauri::async_runtime::spawn(async move {
                app.state::<crate::net::Net>()
                    .model()
                    .edit_events(|e| e.mark_news_read(&id, &source, &key));
                crate::recent::touch(&app);
            });
            return Ok(());
        }
        let req = json!({ "api": 3, "name": name, "args": args });
        let mut action = parse_action(&self.granted, &req)?;
        // Cel w programie ustala sesja (`target` z adresem pokoju tej sieci) – konto tej sesji.
        if let (Action::NewsItem { open, .. }, Some(t)) = (&mut action, args.get("target")) {
            *open = t["jid"].as_str().map(|jid| hejka_core::events::NewsTarget {
                account: self.account,
                jid: jid.to_owned(),
                room: t["room"].as_bool().unwrap_or(false),
            });
        }
        // Klucz wpisu (od 0.9.14) – przeczytanie wraca do sesji tego konta (`news-read`).
        if let Action::NewsItem { notify, key, .. } = &mut action {
            *notify = key.take().map(|key| hejka_core::events::NewsKey {
                account: self.account,
                key,
            });
        }
        let (app, id) = (self.app.clone(), self.id.clone());
        tauri::async_runtime::spawn(async move {
            if let Err(e) = execute(&app, &id, action).await {
                hejka_core::plugin_log::push(&id, &e.to_string());
            }
        });
        Ok(())
    }

    fn notify(&self, title: &str, text: &str) -> Result<(), String> {
        self.need(Permission::Notify)?;
        let plugins = self.app.state::<Plugins>();
        let name = plugins
            .lib
            .plugin(&self.id)
            .map(|(m, _, _)| m.name)
            .unwrap_or_else(|_| self.id.clone());
        crate::services::plugin_popup(&self.app, &name, title, text);
        Ok(())
    }

    fn storage_get(&self, key: &str) -> Result<Option<String>, String> {
        self.need(Permission::Storage)?;
        if !valid_key(key) {
            return Err("zły klucz".into());
        }
        Ok(self
            .app
            .state::<Plugins>()
            .record(&self.id)
            .and_then(|r| r.data.get(key).cloned()))
    }

    fn storage_set(&self, key: &str, value: Option<String>) -> Result<(), String> {
        self.need(Permission::Storage)?;
        if !valid_key(key) {
            return Err("zły klucz".into());
        }
        if value.as_ref().is_some_and(|v| v.len() > MAX_VALUE) {
            return Err(format!(
                "wartość jest za długa (najwięcej {} KiB)",
                MAX_VALUE / 1024
            ));
        }
        self.app.state::<Plugins>().edit(&self.id, |r| {
            storage_set(&mut r.data, key.to_owned(), value)
        })?
    }

    fn account_password(&self, password: hejka_core::account::Secret) -> Result<(), String> {
        let state = self.app.state::<crate::state::AppState>();
        let saved = state.replace_saved_password(AccountId(self.account), password)?;
        let jid = state
            .accounts()
            .into_iter()
            .find(|a| a.id == self.account)
            .map(|a| a.jid)
            .unwrap_or_default();
        let text = if saved {
            tr!("Nowe hasło konta {jid} zostało zapamiętane.", jid = jid)
        } else {
            tr!(
                "Hasło konta {jid} zostało zmienione (program nie pamięta hasła tego konta).",
                jid = jid
            )
        };
        let _ = self.app.emit("notice", text);
        Ok(())
    }

    fn account_save(&self, save: &hejka_wasm::session::AccountSave) -> Result<(), String> {
        crate::account_windows::save(&self.app, self.account, save)
    }

    fn account_delete(&self) -> Result<(), String> {
        crate::account_windows::delete(&self.app, self.account)
    }

    fn account_window_end(&self, failed: Option<&str>) {
        crate::account_windows::end(&self.app, self.account, failed);
    }

    fn save_image(&self, name: &str, data: &[u8]) -> Result<(), String> {
        crate::files::save_chat_image(&self.app, name, data)
    }

    fn chat_media(&self, from: &str, name: &str, data: &[u8]) -> Result<(), String> {
        crate::files::plugin_chat_media(&self.app, self.account, from, name, data)
    }

    fn media_file(&self, key: &str) -> Option<String> {
        crate::files::linked_media(&self.app, key)
    }

    fn keep_media(&self, key: &str, name: &str, data: &[u8]) -> Result<String, String> {
        crate::files::keep_linked_media(&self.app, key, name, data)
    }

    fn file_offer(
        &self,
        transfer: u32,
        from: &str,
        room: Option<(&str, &str)>,
        name: &str,
        size: u64,
    ) -> Result<(), String> {
        crate::files::plugin_file_offer(&self.app, self.account, transfer, from, room, name, size)
    }

    fn file_data(&self, transfer: u32, data: &[u8]) -> Result<(), String> {
        crate::files::plugin_file_data(&self.app, self.account, transfer, data)
    }

    fn file_read(&self, transfer: u32, offset: u64, max: usize) -> Result<Vec<u8>, String> {
        crate::files::plugin_file_read(&self.app, self.account, transfer, offset, max)
    }

    fn file_end(&self, transfer: u32, result: Result<(), String>) {
        crate::files::plugin_file_end(&self.app, self.account, transfer, result);
    }

    fn hook_register(&self, name: &str) -> Result<(), String> {
        let name = hook_name(&json!({ "name": name }))?;
        add_hook(
            &mut lock(&self.app.state::<Plugins>().hooks),
            &self.id,
            &name,
        )
    }

    fn hook_send(&self, name: &str, data: Value) -> Result<usize, String> {
        let name = hook_name(&json!({ "name": name }))?;
        if data.to_string().len() > MAX_VALUE {
            return Err(format!("„data”: najwyżej {} KiB", MAX_VALUE / 1024));
        }
        Ok(hook_deliver(&self.app, &self.id, &name, data))
    }

    fn save_file(&self, request: u32, name: &str, text: &str) -> Result<(), String> {
        crate::userfile::save(&self.app, self.account, &self.name(), request, name, text);
        Ok(())
    }

    fn pick_file(&self, request: u32, title: &str, peer: &str) -> Result<(), String> {
        crate::userfile::pick(&self.app, self.account, &self.name(), request, title, peer);
        Ok(())
    }

    fn open_file(&self, request: u32, title: &str) -> Result<(), String> {
        crate::userfile::open(&self.app, self.account, &self.name(), request, title);
        Ok(())
    }

    fn location(&self, request: u32) -> Result<(), String> {
        crate::location::ask_session(&self.app, self.account, &self.id, request)
    }

    fn open(&self, target: &hejka_wasm::Open) -> Result<(), String> {
        use hejka_wasm::Open;
        let account = self.account;
        let target = match target {
            Open::Url(url) => return crate::services::open_url(self.app.clone(), url.clone()),
            Open::Chat(jid) => OpenTarget::Chat {
                account,
                jid: jid.clone(),
            },
            Open::Room(room) => OpenTarget::Room {
                account,
                room: room.clone(),
            },
            Open::Message { jid, id, time } => {
                let (app, plugin) = (self.app.clone(), self.id.clone());
                let (jid, id, time) = (jid.clone(), id.clone(), *time);
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = crate::net::chat_goto(app, account, jid, id, time).await {
                        hejka_core::plugin_log::push(&plugin, &format!("okno: {e}"));
                    }
                });
                return Ok(());
            }
            Open::VCard(jid) => OpenTarget::VCard {
                account,
                jid: jid.clone(),
            },
            Open::AddContact(jid) => OpenTarget::AddContact {
                account: Some(account),
                jid: jid.clone(),
            },
        };
        let (app, id) = (self.app.clone(), self.id.clone());
        tauri::async_runtime::spawn(async move {
            if let Err(e) = open_window(&app, &id, target).await {
                hejka_core::plugin_log::push(&id, &format!("okno: {e}"));
            }
        });
        Ok(())
    }

    fn info(&self, rows: &[(String, String)]) -> Result<(), String> {
        let plugins = self.app.state::<Plugins>();
        let key = (self.id.clone(), self.account);
        let mut st = lock(&plugins.status);
        if rows.is_empty() {
            st.remove(&key);
        } else {
            st.insert(key, rows.to_vec());
        }
        drop(st);
        let _ = self.app.emit("plugins-state", ());
        Ok(())
    }

    fn dialog(&self, dialog: Option<&hejka_wasm::Dialog>) -> Result<(), String> {
        crate::protocols::dialog_set(
            &self.app,
            &Owner::Account(self.account),
            &self.name(),
            dialog.map(|d| &d.view),
        )
    }

    fn view(&self, id: &str, view: Option<&Value>) -> Result<(), String> {
        let name = self.name();
        let owner = Owner::Account(self.account);
        crate::protocols::view_set(&self.app, &owner, &self.id, &name, id, view)
    }
}

/// Zapis klucza w danych wtyczki z limitami.
fn storage_set(
    data: &mut BTreeMap<String, String>,
    key: String,
    value: Option<String>,
) -> Result<(), String> {
    let mut next = data.clone();
    match value {
        None => {
            next.remove(&key);
        }
        Some(v) => {
            next.insert(key, v);
        }
    }
    let total: usize = next.iter().map(|(k, v)| k.len() + v.len()).sum();
    if next.len() > MAX_KEYS || total > MAX_DATA {
        return Err(format!(
            "dane wtyczki przekroczyłyby limit ({MAX_KEYS} kluczy, {} KiB)",
            MAX_DATA / 1024
        ));
    }
    *data = next;
    Ok(())
}

// ---------------------------------------------------------------- zdarzenia

#[derive(Clone, Serialize)]
struct EventPayload {
    plugins: Vec<String>,
    name: &'static str,
    data: Value,
}

/// Zdarzenie dla wtyczek z uprawnieniem `perm` (bez `except` – wtyczki, która je wywołała).
pub fn dispatch(
    app: &AppHandle,
    name: &'static str,
    perm: Option<Permission>,
    data: Value,
    except: Option<&str>,
) {
    let Some(plugins) = app.try_state::<Plugins>() else {
        return;
    };
    emit_event(app, plugins.recipients(perm, except), name, data);
}

/// Forma doręczenia wtyczki w oknie „Forma doręczenia” (API 3, od 0.9.10).
#[derive(Debug, Clone, Serialize)]
pub struct UploadFormView {
    pub plugin: String,
    pub label: String,
    pub description: String,
}

/// Formy doręczenia włączonych wtyczek z zatwierdzonym `files.upload` (według identyfikatora).
pub fn upload_forms(app: &AppHandle) -> Vec<UploadFormView> {
    let Some(plugins) = app.try_state::<Plugins>() else {
        return Vec::new();
    };
    plugins
        .recipients(Some(Permission::FilesUpload), None)
        .into_iter()
        .filter_map(|id| {
            let (_, p, _) = plugins.lib.plugin(&id).ok()?;
            let u = p.upload?;
            Some(UploadFormView {
                plugin: id,
                label: u.label,
                description: u.description,
            })
        })
        .collect()
}

#[tauri::command]
pub fn plugin_upload_forms(app: AppHandle) -> Vec<UploadFormView> {
    upload_forms(&app)
}

/// Zdarzenie formy doręczenia (`file-upload`, `file-upload-cancel`) tylko dla wtyczki `id`.
pub fn upload_event(app: &AppHandle, id: &str, name: &'static str, data: Value) {
    emit_event(app, vec![id.to_owned()], name, data);
}

/// Zdarzenie dla wskazanych wtyczek (okno listy przekazuje je do ich Workerów).
fn emit_event(app: &AppHandle, recipients: Vec<String>, name: &'static str, data: Value) {
    if recipients.is_empty() {
        return;
    }
    for id in &recipients {
        plugin_trace::push(id, plugin_trace::Kind::Event, name, &data, None, None);
    }
    let _ = app.emit_to(
        "main",
        "plugin-event",
        EventPayload {
            plugins: recipients,
            name,
            data,
        },
    );
}

/// Wiadomość przychodząca (rozmowa, nie pokój).
pub fn message_in(app: &AppHandle, account: u32, from: &str, body: &str) {
    dispatch(
        app,
        "message-in",
        Some(Permission::MessagesRead),
        json!({ "account": account, "from": from, "body": body }),
        None,
    );
}

/// Wiadomość wysłana (z okna albo przez wtyczkę `except`).
pub fn message_out(app: &AppHandle, account: u32, to: &str, body: &str, except: Option<&str>) {
    dispatch(
        app,
        "message-out",
        Some(Permission::MessagesRead),
        json!({ "account": account, "to": to, "body": body }),
        except,
    );
}

/// Stan kontaktu (jednego zasobu).
pub fn contact_status(
    app: &AppHandle,
    account: u32,
    jid: &str,
    availability: Availability,
    description: &str,
) {
    dispatch(
        app,
        "contact-status",
        Some(Permission::ContactsRead),
        json!({ "account": account, "jid": jid, "status": availability, "description": description }),
        None,
    );
}

/// Własny stan (makro stanów, autostan albo stan jednego konta).
pub fn own_status(
    app: &AppHandle,
    account: Option<u32>,
    availability: Availability,
    description: &str,
) {
    dispatch(
        app,
        "own-status",
        Some(Permission::StatusRead),
        json!({ "account": account, "status": availability, "description": description }),
        None,
    );
}

/// Konto połączone.
pub fn account_connected(app: &AppHandle, account: u32, jid: &str) {
    dispatch(
        app,
        "account-connected",
        Some(Permission::StatusRead),
        json!({ "account": account, "jid": jid }),
        None,
    );
}

/// Zmienił się zestaw wtyczek (instalacja, usunięcie, włączenie, uprawnienia): okna uruchamiają je
/// od nowa, sesje XMPP dostają przestrzenie nazw wtyczek, utwór wyłączonej wtyczki znika.
pub(crate) fn changed(app: &AppHandle) {
    if let Some(plugins) = app.try_state::<Plugins>() {
        plugins.forget_protocols();
    }
    let _ = app.emit("plugins-changed", ());
    sync_xmpp(app);
    tune_flush(app);
}

// ---------------------------------------------------------------- rozszerzenia XMPP (API 3)

/// Przestrzenie nazw wszystkich włączonych wtyczek z uprawnieniem `xmpp`.
pub fn xmpp_namespaces(app: &AppHandle) -> Vec<String> {
    let Some(plugins) = app.try_state::<Plugins>() else {
        return Vec::new();
    };
    let mut all: Vec<String> = plugins
        .xmpp_plugins()
        .into_iter()
        .flat_map(|(_, ns)| ns)
        .collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// Przestrzenie wtyczek do połączonych kont Jabber (disco#info, caps, zapytania do wtyczek).
fn sync_xmpp(app: &AppHandle) {
    let ns = xmpp_namespaces(app);
    let state = app.state::<AppState>();
    let net = app.state::<Net>();
    for id in state.account_ids() {
        if !is_protocol_account(app, id)
            && let Some(h) = net.handle(id)
        {
            h.send(hejka_xmpp::Command::SetPluginNamespaces(ns.clone()));
        }
    }
}

/// Zapytanie IQ wtyczki: czeka na wynik z sesji najwyżej [`XMPP_IQ_WAIT`].
async fn xmpp_iq(
    app: &AppHandle,
    id: &str,
    account: u32,
    to: String,
    set: bool,
    payload: hejka_xmpp::XmlElement,
) -> Result<Value, String> {
    let acc = checked_account(app, account)?;
    if is_protocol_account(app, acc) {
        return Err(tr!("rozszerzenia XMPP – tylko dla kont Jabber"));
    }
    let plugins = app.state::<Plugins>();
    payload.check(&plugins.xmpp_namespaces_of(id))?;
    let (tx, rx) = mpsc::sync_channel(1);
    let request = plugins
        .xmpp_seq
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        + 1;
    {
        let mut w = lock(&plugins.xmpp_out);
        if w.values().filter(|(p, _)| p == id).count() >= MAX_XMPP_IQ {
            return Err(tr!("najwyżej {max} zapytań XMPP naraz", max = MAX_XMPP_IQ));
        }
        w.insert(request, (id.to_owned(), tx));
    }
    let sent = app.state::<Net>().send(
        acc,
        hejka_xmpp::Command::PluginIq {
            request,
            to,
            set,
            payload,
        },
    );
    let result = match sent {
        Err(e) => Err(e),
        Ok(()) => tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(XMPP_IQ_WAIT))
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r.map_err(|_| tr!("brak odpowiedzi (15 s)"))),
    };
    lock(&app.state::<Plugins>().xmpp_out).remove(&request);
    match result? {
        Ok(payload) => Ok(json!({ "payload": payload })),
        Err(condition) => Err(tr!("błąd XMPP: {error}", error = condition)),
    }
}

/// Wynik zapytania IQ wtyczki z sesji.
pub fn xmpp_iq_result(app: &AppHandle, request: u64, result: XmppResult) {
    if let Some(plugins) = app.try_state::<Plugins>()
        && let Some((_, tx)) = lock(&plugins.xmpp_out).remove(&request)
    {
        let _ = tx.try_send(result);
    }
}

/// Zapytanie IQ do nas w przestrzeni wtyczki: do wtyczki, która ją zgłosiła (zdarzenie `xmpp-iq`);
/// bez odpowiedzi w [`XMPP_REPLY_WAIT`] – „service-unavailable”.
pub fn xmpp_iq_in(
    app: &AppHandle,
    account: u32,
    key: u64,
    from: &str,
    set: bool,
    payload: hejka_xmpp::XmlElement,
) {
    let refuse = move |app: &AppHandle| {
        if let Ok(acc) = checked_account(app, account) {
            let _ = app
                .state::<Net>()
                .send(acc, hejka_xmpp::Command::PluginIqReply { key, reply: None });
        }
    };
    let Some(plugins) = app.try_state::<Plugins>() else {
        return refuse(app);
    };
    let ns = payload.ns.clone().unwrap_or_default();
    let Some(owner) = plugins
        .xmpp_plugins()
        .into_iter()
        .find(|(_, list)| list.contains(&ns))
        .map(|(id, _)| id)
    else {
        return refuse(app);
    };
    let request = plugins
        .xmpp_seq
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        + 1;
    {
        let mut w = lock(&plugins.xmpp_in);
        if w.len() >= MAX_XMPP_IN {
            drop(w);
            return refuse(app);
        }
        w.insert(request, (owner.clone(), account, key));
    }
    emit_event(
        app,
        vec![owner],
        "xmpp-iq",
        json!({
            "request": request,
            "account": account,
            "from": from,
            "type": if set { "set" } else { "get" },
            "payload": payload,
        }),
    );
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(XMPP_REPLY_WAIT);
        let late = lock(&app.state::<Plugins>().xmpp_in)
            .remove(&request)
            .is_some();
        if late {
            refuse(&app);
        }
    });
}

/// Element z przestrzeni wtyczki w wiadomości albo obecności – do wtyczek z tą przestrzenią.
pub fn xmpp_extension(
    app: &AppHandle,
    account: u32,
    from: &str,
    presence: bool,
    payload: &hejka_xmpp::XmlElement,
) {
    let Some(plugins) = app.try_state::<Plugins>() else {
        return;
    };
    let ns = payload.ns.clone().unwrap_or_default();
    let recipients: Vec<String> = plugins
        .xmpp_plugins()
        .into_iter()
        .filter(|(_, list)| list.contains(&ns))
        .map(|(id, _)| id)
        .collect();
    emit_event(
        app,
        recipients,
        "xmpp-extension",
        json!({
            "account": account,
            "from": from,
            "stanza": if presence { "presence" } else { "message" },
            "payload": payload,
        }),
    );
}

/// Zmieniły się tylko polecenia albo dopiski wtyczek – okna odświeżają menu i przyciski.
fn ui_changed(app: &AppHandle) {
    let _ = app.emit("plugins-ui-changed", ());
}

// ---------------------------------------------------------------- zdarzenia API 2

/// Kontakt dodany do listy na serwerze (także z innego urządzenia).
pub fn contact_added(app: &AppHandle, account: u32, c: &contact::Contact) {
    dispatch(
        app,
        "contact-added",
        Some(Permission::ContactsRead),
        json!({ "account": account, "jid": c.jid, "name": c.name, "groups": c.groups }),
        None,
    );
}

/// Kontakt usunięty z listy na serwerze.
pub fn contact_removed(app: &AppHandle, account: u32, jid: &str) {
    dispatch(
        app,
        "contact-removed",
        Some(Permission::ContactsRead),
        json!({ "account": account, "jid": jid }),
        None,
    );
}

/// Rozmówca pisze, przerwał, zamknął rozmowę (stan rozmowy XEP-0085).
pub fn typing(app: &AppHandle, account: u32, jid: &str, state: contact::ChatState) {
    dispatch(
        app,
        "typing",
        Some(Permission::MessagesRead),
        json!({ "account": account, "jid": jid, "state": state }),
        None,
    );
}

/// Wiadomość w pokoju: od innych (`incoming`) albo własna (echo pokoju).
pub fn room_message(
    app: &AppHandle,
    account: u32,
    room: &str,
    nick: &str,
    body: &str,
    incoming: bool,
) {
    let (name, data) = if incoming {
        (
            "room-message-in",
            json!({ "account": account, "room": room, "nick": nick, "body": body }),
        )
    } else {
        (
            "room-message-out",
            json!({ "account": account, "room": room, "body": body }),
        )
    };
    dispatch(app, name, Some(Permission::RoomsRead), data, None);
}

/// Uczestnik pokoju wszedł, zmienił stan albo wyszedł (`left`).
pub fn room_presence(
    app: &AppHandle,
    account: u32,
    room: &str,
    occupant: &hejka_core::room::Occupant,
    left: bool,
    new_nick: Option<&str>,
) {
    dispatch(
        app,
        "room-presence",
        Some(Permission::RoomsRead),
        json!({
            "account": account, "room": room, "nick": occupant.nick, "jid": occupant.jid,
            "status": if left { Availability::Unavailable } else { occupant.availability },
            "description": occupant.status, "left": left, "new_nick": new_nick,
        }),
        None,
    );
}

/// Konto straciło połączenie (rozłączenie, ponawianie, zły login).
pub fn account_disconnected(app: &AppHandle, account: u32, reason: &str) {
    dispatch(
        app,
        "account-disconnected",
        Some(Permission::StatusRead),
        json!({ "account": account, "reason": contact::clean_text(reason, MAX_MESSAGE) }),
        None,
    );
}

// ---------------------------------------------------------------- zdarzenia API 3

/// Zmiana nazwy albo grup kontaktu z listy (także z innego urządzenia; wzór `Contacts/Update`).
pub fn contact_updated(app: &AppHandle, account: u32, c: &contact::Contact) {
    dispatch(
        app,
        "contact-updated",
        Some(Permission::ContactsRead),
        json!({ "account": account, "jid": c.jid, "name": c.name, "groups": c.groups }),
        None,
    );
}

/// Lista kontaktów konta wczytana w tym połączeniu (wzór `ListReady`).
pub fn contacts_ready(app: &AppHandle, account: u32) {
    if let Some(p) = app.try_state::<Plugins>() {
        lock(&p.ready).insert(account);
    }
    dispatch(
        app,
        "contacts-ready",
        Some(Permission::ContactsRead),
        json!({ "account": account }),
        None,
    );
}

/// Konto bez połączenia – lista przestaje być „gotowa” do następnego wczytania.
pub fn contacts_unready(app: &AppHandle, account: u32) {
    if let Some(p) = app.try_state::<Plugins>() {
        lock(&p.ready).remove(&account);
    }
}

/// Kontakt prosi o uwagę (XEP-0224) – przyjęta przez program (opcja włączona, kontakt z listy,
/// nie częściej niż okno rozmowy ją pokazuje).
pub fn attention(app: &AppHandle, account: u32, jid: &str) {
    dispatch(
        app,
        "attention",
        Some(Permission::MessagesRead),
        json!({ "account": account, "jid": jid }),
        None,
    );
}

// ---------------------------------------------------------------- filtry wiadomości (API 2)

#[derive(Clone, Serialize)]
struct FilterPayload {
    plugin: String,
    request: u64,
    phase: Phase,
    data: Value,
}

/// Wynik filtrów: treść po zmianach albo nazwa wtyczki, która zatrzymała wysłanie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filtered {
    Body(String),
    Cancelled(String),
}

/// Odpowiedź filtra wtyczki zastosowana do treści: zmiana sprawdzona jak tekst z okna (pusta albo
/// za długa – bez zmian), zatrzymanie – tylko przed wysłaniem.
pub fn apply_filter(phase: Phase, body: &str, reply: &FilterReply) -> Option<String> {
    if reply.cancel && phase == Phase::Send {
        return None;
    }
    let Some(new) = &reply.body else {
        return Some(body.to_owned());
    };
    // Opis stanu: jak opis z okna (wiersze, limit długości); pusty – wolno (bez opisu).
    if phase == Phase::Status {
        return Some(if new.chars().count() > contact::MAX_STATUS {
            body.to_owned()
        } else {
            contact::clean_status(new)
        });
    }
    let (clean, truncated) = contact::clean_message(new);
    if truncated || clean.trim().is_empty() {
        return Some(body.to_owned());
    }
    Some(clean)
}

/// Filtry wiadomości wtyczek (uprawnienie `messages.filter`): treść idzie po kolei przez wtyczki,
/// które zgłosiły filtr etapu `phase`; na każdą rdzeń czeka najwyżej [`FILTER_WAIT`] – spóźniona
/// odpowiedź znaczy „bez zmian”. Bez zgłoszonych filtrów – od razu, bez czekania.
pub async fn filter(app: &AppHandle, phase: Phase, info: Value, body: String) -> Filtered {
    let Some(plugins) = app.try_state::<Plugins>() else {
        return Filtered::Body(body);
    };
    let mut body = body;
    for id in plugins.filter_chain(phase) {
        let Some((request, rx)) = plugins.filter_wait(&id) else {
            break;
        };
        let mut data = info.clone();
        data["body"] = Value::String(body.clone());
        plugin_trace::push(&id, plugin_trace::Kind::Event, "filter", &data, None, None);
        let payload = FilterPayload {
            plugin: id.clone(),
            request,
            phase,
            data,
        };
        if app.emit_to("main", "plugin-filter", payload).is_err() {
            plugins.filter_result(&id, request, false);
            continue;
        }
        let reply = tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(FILTER_WAIT))
            .await
            .ok()
            .and_then(Result::ok);
        let late = reply.is_none();
        if plugins.filter_result(&id, request, late) {
            let name = plugins
                .lib
                .plugin(&id)
                .map(|(m, _, _)| m.name)
                .unwrap_or_else(|_| id.clone());
            let text = tr!(
                "Filtr wiadomości wtyczki „{name}” nie odpowiadał na czas i został wyłączony do jej ponownego uruchomienia.",
                name = name
            );
            if let Some(rt) = lock(&plugins.runtime).get_mut(&id) {
                rt.message = text.clone();
            }
            let _ = app.emit("notice", &text);
            let _ = app.emit("plugins-state", ());
        }
        let Some(reply) = reply else {
            continue;
        };
        match apply_filter(phase, &body, &reply) {
            Some(b) => body = b,
            None => {
                let name = plugins
                    .lib
                    .plugin(&id)
                    .map(|(m, _, _)| m.name)
                    .unwrap_or(id);
                return Filtered::Cancelled(name);
            }
        }
    }
    Filtered::Body(body)
}

/// Okno listy: odpowiedź filtra wtyczki `id` na zapytanie `request`.
#[tauri::command]
pub fn plugin_filter_reply(
    app: AppHandle,
    id: String,
    request: u64,
    body: Option<String>,
    cancel: bool,
) -> Result<(), String> {
    if !is_valid_addon_id(&id) {
        return Err(tr!("Nieprawidłowy identyfikator wtyczki"));
    }
    if body
        .as_ref()
        .is_some_and(|b| b.len() > 2 * contact::MAX_MESSAGE)
    {
        return Err(tr!("Treść filtra jest za długa"));
    }
    // Spóźniona odpowiedź (filtr już skończył czekać) – bez błędu, nic się nie dzieje.
    app.state::<Plugins>()
        .filter_answer(&id, request, FilterReply { body, cancel });
    Ok(())
}

/// Porównuje karty okna rozmów z tymi, które znają wtyczki: zdarzenia `tab-opened` i
/// `tab-closed`. Wołane po każdej zmianie rozmów (zdarzenie połączenia, komendy okna).
pub fn tabs_sync(app: &AppHandle) {
    let Some(plugins) = app.try_state::<Plugins>() else {
        return;
    };
    let now: BTreeMap<(u32, String), bool> = app
        .state::<Net>()
        .model()
        .chats
        .iter()
        .map(|c| ((c.account, c.jid.clone()), c.room.is_some()))
        .collect();
    let (opened, closed) = {
        let mut known = lock(&plugins.tabs);
        if *known == now {
            return;
        }
        let opened: Vec<_> = now
            .iter()
            .filter(|(k, _)| !known.contains_key(*k))
            .map(|(k, r)| (k.clone(), *r))
            .collect();
        let closed: Vec<_> = known
            .iter()
            .filter(|(k, _)| !now.contains_key(*k))
            .map(|(k, r)| (k.clone(), *r))
            .collect();
        *known = now;
        (opened, closed)
    };
    // API 3: niewysłany tekst zamkniętej karty – tylko wtyczkom, które czytają też wiadomości.
    let readers = plugins.recipients(Some(Permission::MessagesRead), None);
    for ((account, jid), room) in closed {
        let draft = lock(&plugins.drafts).remove(&(account, jid.clone()));
        let data = json!({ "account": account, "jid": jid, "room": room });
        let Some(draft) = draft else {
            dispatch(app, "tab-closed", Some(Permission::TabsRead), data, None);
            continue;
        };
        let (with, without): (Vec<String>, Vec<String>) = plugins
            .recipients(Some(Permission::TabsRead), None)
            .into_iter()
            .partition(|p| readers.contains(p));
        let mut with_draft = data.clone();
        with_draft["draft"] = Value::String(draft);
        emit_event(app, without, "tab-closed", data);
        emit_event(app, with, "tab-closed", with_draft);
    }
    for ((account, jid), room) in opened {
        dispatch(
            app,
            "tab-opened",
            Some(Permission::TabsRead),
            json!({ "account": account, "jid": jid, "room": room }),
            None,
        );
    }
}

/// Najczęstsza publikacja słuchanego utworu (częstsze zmiany zastępują czekającą).
const TUNE_EVERY: Duration = Duration::from_secs(10);

/// Słuchany utwór z wtyczki (API 3, `now-playing`; XEP-0118 na kontach Jabber).
#[derive(Default)]
struct TuneState {
    /// Wtyczka, której utwór jest pokazywany.
    owner: Option<String>,
    /// Utwór czekający na publikację (`Some(None)` – koniec słuchania).
    pending: Option<Option<hejka_xmpp::Tune>>,
    /// Ostatnia publikacja.
    last: Option<Instant>,
    /// Publikacja zaplanowana (wątek czeka na koniec okna [`TUNE_EVERY`]).
    scheduled: bool,
    /// Kontakty widzą teraz utwór (trzeba go kiedyś wyczyścić).
    shown: bool,
}

impl TuneState {
    /// Za ile można publikować (zero – od razu).
    fn wait(&self, now: Instant) -> Duration {
        self.last
            .map(|t| TUNE_EVERY.saturating_sub(now.saturating_duration_since(t)))
            .unwrap_or_default()
    }
}

/// Utwór od wtyczki: zapamiętany do publikacji najwyżej raz na 10 s. Zwraca, czy trafi do
/// kontaktów (ustawienie „Pokazuj słuchany utwór” włączone).
fn tune_request(app: &AppHandle, id: &str, tune: Option<hejka_xmpp::Tune>) -> bool {
    let on = app.state::<AppState>().settings().statuses.publish_tune;
    let plugins = app.state::<Plugins>();
    {
        let mut t = lock(&plugins.tune);
        t.owner = tune.as_ref().map(|_| id.to_owned());
        if !on && !t.shown {
            t.pending = None;
            return false;
        }
        t.pending = Some(if on { tune } else { None });
    }
    tune_flush(app);
    on
}

/// Ustawienie „Pokazuj słuchany utwór” zmienione: wyłączone – kontakty dostają pusty utwór.
pub fn tune_setting_changed(app: &AppHandle, on: bool) {
    if on {
        return;
    }
    let plugins = app.state::<Plugins>();
    {
        let mut t = lock(&plugins.tune);
        if !t.shown {
            return;
        }
        t.pending = Some(None);
    }
    tune_flush(app);
}

/// Publikuje czekający utwór teraz albo po końcu okna [`TUNE_EVERY`] (jeden wątek naraz).
fn tune_flush(app: &AppHandle) {
    let plugins = app.state::<Plugins>();
    let wait = {
        let mut t = lock(&plugins.tune);
        if t.scheduled || t.pending.is_none() {
            return;
        }
        t.scheduled = true;
        t.wait(Instant::now())
    };
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(wait);
        let plugins = app.state::<Plugins>();
        let tune = {
            let mut t = lock(&plugins.tune);
            t.scheduled = false;
            let Some(tune) = t.pending.take() else {
                return;
            };
            t.last = Some(Instant::now());
            t.shown = tune.is_some();
            tune
        };
        crate::net::publish_tune(&app, tune);
    });
}

/// Automatyczne oddalenie (API 3, zdarzenie `auto-away`; wzór `AutoAway/On`, `Off`): `active` –
/// początek (stan `status`), koniec – powrót do stanu `status`.
pub fn auto_away(app: &AppHandle, active: bool, status: Availability) {
    dispatch(
        app,
        "auto-away",
        Some(Permission::StatusRead),
        json!({ "active": active, "status": status }),
        None,
    );
}

/// Opis stanu ustawiany przez użytkownika przez filtry wtyczek (API 3, `hejka.filter("status")`).
pub async fn filter_status(
    app: &AppHandle,
    account: Option<u32>,
    availability: Availability,
    description: String,
) -> String {
    let info = json!({ "account": account, "status": availability });
    match filter(app, Phase::Status, info, description.clone()).await {
        Filtered::Body(b) => b,
        Filtered::Cancelled(_) => description,
    }
}

/// Okno programu dla wtyczki (`open`, API 3).
async fn open_window(app: &AppHandle, id: &str, target: OpenTarget) -> Result<(), String> {
    match target {
        OpenTarget::Settings => crate::addons::open_plugin_page(app.clone(), id).await,
        OpenTarget::Archive { account, jid } => {
            crate::archive::open_archive(app.clone(), Some(account), Some(jid)).await
        }
        OpenTarget::VCard { account, jid } => {
            crate::net::open_vcard(app.clone(), account, Some(jid), None).await
        }
        OpenTarget::AddContact { account, jid } => {
            if let Some(a) = account {
                checked_account(app, a)?;
            }
            if let Some(w) = app.get_webview_window("main") {
                crate::platform::bring_to_front(&w);
            }
            let _ = app.emit_to(
                "main",
                "plugin-add-contact",
                json!({ "account": account, "jid": jid }),
            );
            Ok(())
        }
        OpenTarget::Chat { account, jid } => crate::net::chat_open(app.clone(), account, jid).await,
        OpenTarget::Room { account, room } => crate::rooms::open_joined(app, account, &room),
    }
}

/// Ikona znaczka musi być w `plugin.icons` wtyczki.
fn check_badge_icon(plugins: &Plugins, id: &str, badge: Option<&Badge>) -> Result<(), String> {
    if let Some(icon) = badge.and_then(|b| b.icon.as_deref()) {
        let (_, p, _) = plugins.lib.plugin(id).map_err(|e| e.to_string())?;
        if !p.icons.contains_key(icon) {
            return Err(format!("wtyczka nie ma ikony „{icon}” w „plugin.icons”"));
        }
    }
    Ok(())
}

/// Ikony wtyczki `id` jako adresy `data:` (wpisy źródeł powiadomień w widoku „Powiadomienia”).
pub fn plugin_icons(app: &AppHandle, id: &str) -> BTreeMap<String, String> {
    app.try_state::<Plugins>()
        .map(|p| icon_urls(app, &p, id))
        .unwrap_or_default()
}

/// Wszystkie ikony dodatku (stany sieci i własne), jak w oknach – szablon ikon dla autora skórki.
#[cfg(desktop)]
pub fn all_icons(app: &AppHandle, id: &str) -> BTreeMap<String, String> {
    let Some(plugins) = app.try_state::<Plugins>() else {
        return BTreeMap::new();
    };
    let mut all = icon_urls(app, &plugins, id);
    all.extend(plugins.protocol_icons(app, id));
    all
}

/// Ikony wtyczki (`plugin.icons`) jako adresy `data:` dla okien; ze skórki mają pierwszeństwo.
fn icon_urls(app: &AppHandle, plugins: &Plugins, id: &str) -> BTreeMap<String, String> {
    let mut icons = package_icons(plugins, id);
    crate::skin_icons::plugin_icons(app, id, &mut icons);
    icons
}

fn package_icons(plugins: &Plugins, id: &str) -> BTreeMap<String, String> {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD;
    plugins
        .lib
        .plugin_own_icons(id)
        .map(|i| {
            i.into_iter()
                .map(|(n, (mime, bytes))| (n, format!("data:{mime};base64,{}", b64.encode(bytes))))
                .collect()
        })
        .unwrap_or_default()
}

/// Znaczek wtyczki dla okna (karty albo kontaktu; tylko włączone wtyczki, ikony jako adresy `data:`).
#[derive(Serialize)]
pub struct TabBadgeView {
    pub account: u32,
    pub jid: String,
    pub plugin: String,
    pub text: Option<String>,
    pub icon: Option<String>,
}

fn badge_views(app: &AppHandle, plugins: &Plugins, map: &Mutex<BadgeMap>) -> Vec<TabBadgeView> {
    if plugins.safe_mode() {
        return Vec::new();
    }
    let all = lock(map).clone();
    let mut names: HashMap<String, (String, BTreeMap<String, String>)> = HashMap::new();
    let mut out = Vec::new();
    for ((account, jid), by) in all {
        for (id, b) in by {
            if !plugins.record(&id).is_some_and(|r| r.enabled) {
                continue;
            }
            let (name, icons) = names.entry(id.clone()).or_insert_with(|| {
                let name = plugins
                    .lib
                    .plugin(&id)
                    .map(|(m, _, _)| m.name)
                    .unwrap_or_else(|_| id.clone());
                (name, icon_urls(app, plugins, &id))
            });
            out.push(TabBadgeView {
                account,
                jid: jid.clone(),
                plugin: name.clone(),
                text: b.text,
                icon: b.icon.and_then(|i| icons.get(&i).cloned()),
            });
        }
    }
    out
}

/// Znaczki kart dla okna rozmów (`tab-badge`).
#[tauri::command]
pub fn plugin_tab_badges(app: AppHandle, plugins: State<'_, Plugins>) -> Vec<TabBadgeView> {
    badge_views(&app, &plugins, &plugins.badges)
}

/// Znaczki kontaktów dla okna listy (`contact-badge`, API 3).
#[tauri::command]
pub fn plugin_contact_badges(app: AppHandle, plugins: State<'_, Plugins>) -> Vec<TabBadgeView> {
    badge_views(&app, &plugins, &plugins.contact_badges)
}

/// Okno listy: zaznaczono kontakt (wzór `Buddy/Selected`).
#[tauri::command]
pub fn plugin_contact_selected(app: AppHandle, account: u32, jid: String) -> Result<(), String> {
    checked_account(&app, account)?;
    let jid = crate::net::bare_jid(&jid)?;
    dispatch(
        &app,
        "contact-selected",
        Some(Permission::ContactsRead),
        json!({ "account": account, "jid": jid }),
        None,
    );
    Ok(())
}

/// Okno rozmów: wybrano kartę. Tylko karta, która jest otwarta.
#[tauri::command]
pub fn plugin_tab_activated(app: AppHandle, account: u32, jid: String) -> Result<(), String> {
    let open = app
        .state::<Net>()
        .model()
        .chats
        .iter()
        .find(|c| c.account == account && c.jid == jid)
        .map(|c| c.room.is_some());
    let Some(room) = open else {
        return Err(tr!("Nie ma takiej karty"));
    };
    dispatch(
        &app,
        "tab-activated",
        Some(Permission::TabsRead),
        json!({ "account": account, "jid": jid, "room": room }),
        None,
    );
    Ok(())
}

// ---------------------------------------------------------------- komendy

/// Wtyczka do uruchomienia w oknie listy.
#[derive(Serialize)]
pub struct StartPlugin {
    id: String,
    name: String,
    version: String,
    /// Zmiana podpisu (wersja, uprawnienia, skrypt) – okno uruchamia wtyczkę ponownie.
    sig: String,
    /// Podgląd ruchu („Debugowanie”) włączony – Worker od początku przekazuje konsolę.
    debug: bool,
    source: String,
    permissions: Vec<Permission>,
    settings: serde_json::Map<String, Value>,
    /// Kontekst startu – tylko z uprawnieniami (`own` – z `status.read`).
    context: Value,
}

#[derive(Serialize)]
pub struct HostStart {
    api: u32,
    safe: Option<Safe>,
    plugins: Vec<StartPlugin>,
}

/// Wtyczki do uruchomienia (okno listy przy starcie i po „plugins-changed”).
#[tauri::command]
pub fn plugin_host_start(app: AppHandle) -> HostStart {
    let plugins = app.state::<Plugins>();
    let safe = lock(&plugins.safe).clone();
    if safe.is_some() {
        return HostStart {
            api: API,
            safe,
            plugins: Vec::new(),
        };
    }
    let own = app.state::<Net>().model().own.clone();
    let store = lock(&plugins.store).clone();
    let mut out = Vec::new();
    for (id, r) in store.plugins.iter().filter(|(_, r)| r.enabled) {
        let (m, p, source) = match plugins.lib.plugin(id) {
            Ok(x) => x,
            Err(e) => {
                lock(&plugins.runtime).insert(
                    id.clone(),
                    Runtime {
                        state: RunState::Error,
                        message: e.to_string(),
                    },
                );
                continue;
            }
        };
        // Wtyczki protokołowe (WASM) działają w rdzeniu, nie w oknie.
        if p.protocol.is_some() {
            continue;
        }
        let granted: Vec<Permission> = r
            .granted
            .iter()
            .copied()
            .filter(|g| p.permissions.contains(g))
            .collect();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut h);
        let mut context = json!({ "app": {
            "name": app.package_info().name,
            "version": app.package_info().version.to_string(),
            "language": hejka_core::i18n::language(),
            "platform": std::env::consts::OS,
            "api": API,
        } });
        if let Some(texts) = plugins.lib.plugin_texts(id) {
            context["texts"] = texts;
        }
        if granted.contains(&Permission::StatusRead) {
            context["own"] = json!({ "status": own.0, "description": own.1 });
        }
        out.push(StartPlugin {
            sig: format!("{}|{:?}|{:x}", m.version, granted, h.finish()),
            debug: plugin_trace::is_on(id),
            settings: Plugins::values(&p, r),
            id: id.clone(),
            name: m.name,
            version: m.version,
            source,
            permissions: granted,
            context,
        });
    }
    HostStart {
        api: API,
        safe: None,
        plugins: out,
    }
}

/// Okno zgłasza stan wtyczki. Zawieszenie i zalew wiadomości wyłączają wtyczkę na stałe
/// (do ponownego włączenia przez użytkownika).
#[tauri::command]
pub fn plugin_report(
    app: AppHandle,
    id: String,
    state: RunState,
    message: String,
) -> Result<(), String> {
    if !is_valid_addon_id(&id) {
        return Err(tr!("Nieprawidłowy identyfikator wtyczki"));
    }
    let plugins = app.state::<Plugins>();
    let message = contact::clean_text(&message, MAX_MESSAGE);
    {
        let mut marker = lock(&plugins.marker);
        let before = marker.clone();
        marker.starting.retain(|x| *x != id);
        if state == RunState::Starting && marker.starting.len() < 64 {
            marker.starting.push(id.clone());
        }
        if *marker != before {
            plugins.save_marker(&marker);
        }
    }
    if matches!(state, RunState::Hung | RunState::Flood) && plugins.record(&id).is_some() {
        let name = plugins
            .lib
            .plugin(&id)
            .map(|(m, _, _)| m.name)
            .unwrap_or_else(|_| id.clone());
        let why = if state == RunState::Hung { HUNG } else { FLOOD };
        // W pliku zostaje tekst polski ([`disabled_reason`] tłumaczy go przy pokazaniu).
        let text = why.replace("{name}", &name);
        plugins.edit(&id, |r| {
            r.enabled = false;
            r.error = text;
        })?;
        let _ = app.emit("notice", i18n::tr_with(why, &[("name", name)]));
        changed(&app);
    }
    if matches!(
        state,
        RunState::Starting
            | RunState::Failed
            | RunState::Hung
            | RunState::Flood
            | RunState::Stopped
    ) {
        close_windows(&app, &id);
        if plugins.clear_runtime_ui(&id) {
            ui_changed(&app);
        }
    }
    if matches!(state, RunState::Error | RunState::Failed) && !message.is_empty() {
        hejka_core::plugin_log::push(&id, &message);
    }
    plugin_trace::push(
        &id,
        plugin_trace::Kind::State,
        &serde_json::to_value(state)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default(),
        &json!({}),
        None,
        Some(message.as_str()).filter(|m| !m.is_empty()),
    );
    lock(&plugins.runtime).insert(id, Runtime { state, message });
    let _ = app.emit("plugins-state", ());
    Ok(())
}

/// Akcja wtyczki – sprawdzana tu, na granicy, i dopiero wtedy wykonywana.
#[tauri::command]
pub async fn plugin_action(app: AppHandle, id: String, request: Value) -> Result<Value, String> {
    if !is_valid_addon_id(&id) {
        return Err(tr!("Nieprawidłowy identyfikator wtyczki"));
    }
    let plugins = app.state::<Plugins>();
    if plugins.safe_mode() {
        return Err(tr!("Tryb awaryjny – wtyczki są wyłączone"));
    }
    let record = plugins
        .record(&id)
        .filter(|r| r.enabled)
        .ok_or_else(|| tr!("Wtyczka nie jest włączona"))?;
    if !lock(&plugins.buckets)
        .entry(id.clone())
        .or_insert_with(|| Bucket::new(Instant::now()))
        .take(Instant::now())
    {
        return Err(tr!("Za dużo akcji naraz – spróbuj za chwilę"));
    }
    if !plugin_trace::is_on(&id) {
        let action = parse_action(&record.granted, &request)?;
        return execute(&app, &id, action).await;
    }
    let started = Instant::now();
    let result = match parse_action(&record.granted, &request) {
        Ok(action) => execute(&app, &id, action).await,
        Err(e) => Err(e),
    };
    plugin_trace::push(
        &id,
        plugin_trace::Kind::Action,
        request.get("name").and_then(Value::as_str).unwrap_or("?"),
        &json!({ "args": request.get("args"), "result": result.as_ref().ok() }),
        Some(started.elapsed()),
        result.as_ref().err().map(String::as_str),
    );
    result
}

/// Nazwa wtyczki z opisu (do okien programu).
fn plugin_name(plugins: &Plugins, id: &str) -> String {
    plugins
        .lib
        .plugin(id)
        .map(|(m, _, _)| m.name)
        .unwrap_or_else(|_| id.to_owned())
}

/// Ikona PNG `name` z `plugin.icons` (ikona osobnego okna widoku).
#[cfg(desktop)]
pub fn own_icon_png(app: &AppHandle, id: &str, name: &str) -> Option<Vec<u8>> {
    if let Some(png) = crate::skin_icons::addon_png(app, id, name) {
        return Some(png);
    }
    let mut icons = app.try_state::<Plugins>()?.lib.plugin_own_icons(id).ok()?;
    icons
        .remove(name)
        .filter(|(mime, _)| *mime == "image/png")
        .map(|(_, bytes)| bytes)
}

/// Okna i widoki wtyczki JS (od 0.9.20): te same dane i granice co w sesji wtyczki sieci.
fn window_action(app: &AppHandle, id: &str, name: &str, args: &Value) -> Result<(), String> {
    let plugins = app.state::<Plugins>();
    let owner = Owner::Plugin(id.to_owned());
    let title = plugin_name(&plugins, id);
    let dropped = {
        let mut windows = lock(&plugins.windows);
        // Akcja w drodze przy wyłączaniu – okna wtyczki już zamknięte (`close_windows` po zapisie stanu).
        if !plugins.record(id).is_some_and(|r| r.enabled) {
            return Err(tr!("Wtyczka nie jest włączona"));
        }
        let w = windows
            .entry(id.to_owned())
            .or_insert_with(|| PluginWindows::new(&plugins.lib, id));
        match name {
            "dialog" => {
                let d = hejka_wasm::Dialog::parse(args)?;
                w.dialog_free(d.request)?;
                crate::protocols::dialog_set(app, &owner, &title, Some(&d.view))?;
                w.dialog = Some(d);
                w.kept = None;
                None
            }
            "dialog-close" => {
                let request = args["request"]
                    .as_u64()
                    .and_then(|r| u32::try_from(r).ok())
                    .ok_or("brak „request”")?;
                if w.has_dialog(request) {
                    w.dialog = None;
                    w.kept = None;
                    crate::protocols::dialog_set(app, &owner, &title, None)?;
                }
                None
            }
            _ => w.views.action(name, args, |view, content| {
                crate::protocols::view_set(app, &owner, id, &title, view, content)
            })?,
        }
    };
    view_dropped(app, id, dropped);
    Ok(())
}

/// Widok zamknięty z powodu limitu – wtyczka dostaje `view-closed`.
fn view_dropped(app: &AppHandle, id: &str, dropped: Option<String>) {
    if let Some(view) = dropped {
        hejka_core::plugin_log::push(id, &format!("za dużo widoków naraz – zamknięto „{view}”"));
        emit_event(
            app,
            vec![id.to_owned()],
            "view-closed",
            json!({ "view": view }),
        );
    }
}

/// Polecenie z `opens` (od 0.9.20): widok ze szkieletem od razu, zanim wtyczka odpowie na `command`.
fn open_placeholder(app: &AppHandle, id: &str, opens: &hejka_theme::plugin::Opens, title: &str) {
    let plugins = app.state::<Plugins>();
    if !plugins
        .recipients(Some(Permission::UiWindows), None)
        .iter()
        .any(|p| p == id)
    {
        return;
    }
    let owner = Owner::Plugin(id.to_owned());
    let name = plugin_name(&plugins, id);
    let r = lock(&plugins.windows)
        .entry(id.to_owned())
        .or_insert_with(|| PluginWindows::new(&plugins.lib, id))
        .views
        .placeholder(&opens.view, title, &json!(opens.window), |v, content| {
            crate::protocols::view_set(app, &owner, id, &name, v, content)
        });
    match r {
        Ok(dropped) => view_dropped(app, id, dropped),
        Err(e) => hejka_core::plugin_log::push(id, &format!("opens: {e}")),
    }
}

/// Zdarzenie okna wtyczki JS (`view-event`, `view-closed`, `dialog-reply`) – sprawdzone z treścią, którą
/// podała wtyczka; działanie spoza niej jest pomijane.
pub fn window_event(app: &AppHandle, id: &str, name: &str, data: &Value) {
    let plugins = app.state::<Plugins>();
    let mut wait = None;
    let (event, result) = {
        let mut windows = lock(&plugins.windows);
        let Some(w) = windows.get_mut(id) else {
            return;
        };
        match name {
            "dialog-reply" => (
                "dialog-reply",
                w.dialog_reply(data).map(|(reply, n)| {
                    wait = n;
                    reply
                }),
            ),
            "view-event" | "view-closed" => {
                let Some(r) = w.views.event(name, data) else {
                    return;
                };
                (
                    if name == "view-event" {
                        "view-event"
                    } else {
                        "view-closed"
                    },
                    r,
                )
            }
            _ => return,
        }
    };
    match result {
        Ok(ev) => {
            if event != "view-closed" {
                plugins.gesture(id, Instant::now());
            }
            emit_event(app, vec![id.to_owned()], event, ev);
        }
        Err(e) => hejka_core::plugin_log::push(id, &format!("{event}: {e}")),
    }
    // `keep`: okno czeka na następne najwyżej [`KEEP_WAIT`] – potem program je zamyka.
    if let Some(n) = wait {
        let (app, id) = (app.clone(), id.to_owned());
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(hejka_wasm::session::KEEP_WAIT).await;
            let plugins = app.state::<Plugins>();
            let mut windows = lock(&plugins.windows);
            if let Some(w) = windows.get_mut(&id)
                && w.kept.is_some_and(|(_, k)| k == n)
            {
                w.kept = None;
                let _ = crate::protocols::dialog_set(&app, &Owner::Plugin(id.clone()), "", None);
            }
        });
    }
}

/// Zatrzymana albo wyłączona wtyczka: jej okna i widoki się zamykają (bez zdarzeń).
fn close_windows(app: &AppHandle, id: &str) {
    let Some(mut w) = lock(&app.state::<Plugins>().windows).remove(id) else {
        return;
    };
    let owner = Owner::Plugin(id.to_owned());
    if w.dialog.is_some() || w.kept.is_some() {
        let _ = crate::protocols::dialog_set(app, &owner, "", None);
    }
    for view in w.views.clear() {
        let _ = crate::protocols::view_set(app, &owner, id, "", &view, None);
    }
}

async fn execute(app: &AppHandle, id: &str, action: Action) -> Result<Value, String> {
    let plugins = app.state::<Plugins>();
    match action {
        Action::Window { name, args } => {
            window_action(app, id, name, &args)?;
            Ok(Value::Null)
        }
        Action::SendMessage { account, to, body } => {
            let account = match account {
                Some(a) => a,
                None => {
                    crate::links::first_online(app)
                        .ok_or_else(|| tr!("Żadne konto nie jest połączone"))?
                        .0
                }
            };
            crate::net::send_from_plugin(app, id, account, &to, &body)?;
            Ok(Value::Null)
        }
        Action::Notify { title, text } => {
            let name = plugins
                .lib
                .plugin(id)
                .map(|(m, _, _)| m.name)
                .unwrap_or_else(|_| id.to_owned());
            crate::services::plugin_popup(app, &name, &title, &text);
            Ok(Value::Null)
        }
        Action::SetStatus {
            status,
            description,
            account: None,
            ..
        } => {
            let own = app.state::<Net>().model().own.clone();
            crate::net::presence_apply(app, status.unwrap_or(own.0), description.unwrap_or(own.1));
            Ok(Value::Null)
        }
        Action::SetStatus {
            status,
            description,
            account: Some(account),
            to,
        } => {
            let acc = checked_account(app, account)?;
            let net = app.state::<Net>();
            let own = {
                let m = net.model();
                m.own_by.get(&acc).cloned().unwrap_or_else(|| m.own.clone())
            };
            let availability = status.unwrap_or(own.0);
            let description = description.unwrap_or(own.1);
            match to {
                None => crate::net::account_presence_apply(app, account, availability, description),
                Some(to) => {
                    if is_protocol_account(app, acc) {
                        return Err(tr!("stan kierowany – tylko dla kont Jabber"));
                    }
                    app.state::<Net>().send(
                        acc,
                        hejka_xmpp::Command::DirectedPresence {
                            to,
                            availability,
                            status: description,
                        },
                    )
                }
            }?;
            Ok(Value::Null)
        }
        Action::InsertText { account, jid, text } => {
            crate::links::insert_text(app, account, &jid, &text)?;
            Ok(Value::Null)
        }
        Action::StorageGet { key } => Ok(plugins
            .record(id)
            .and_then(|r| r.data.get(&key).cloned())
            .map(Value::String)
            .unwrap_or(Value::Null)),
        Action::StorageSet { key, value } => {
            plugins.edit(id, |r| storage_set(&mut r.data, key, value))??;
            Ok(Value::Null)
        }
        Action::Open(target) => {
            open_window(app, id, target).await?;
            Ok(Value::Null)
        }
        Action::NowPlaying(tune) => Ok(Value::Bool(tune_request(app, id, tune))),
        Action::NewsSource { source, name, icon } => {
            if let Some(i) = &icon {
                let b = Badge {
                    text: None,
                    icon: Some(i.clone()),
                };
                check_badge_icon(&plugins, id, Some(&b))?;
            }
            {
                let mut news = lock(&plugins.news);
                let key = (id.to_owned(), source.clone());
                if !news.contains_key(&key)
                    && news.keys().filter(|(p, _)| p == id).count() >= MAX_NEWS_SOURCES
                {
                    return Err(format!("najwyżej {MAX_NEWS_SOURCES} źródeł jednej wtyczki"));
                }
                news.insert(key, (name, icon.unwrap_or_default()));
            }
            let _ = app.emit("plugins-state", ());
            Ok(Value::Null)
        }
        Action::NewsItem {
            source,
            title,
            text,
            time,
            url,
            open,
            notify,
            ..
        } => {
            let Some((name, icon)) = lock(&plugins.news)
                .get(&(id.to_owned(), source.clone()))
                .cloned()
            else {
                return Err(format!("nieznane źródło „{source}” – najpierw news-source"));
            };
            let off = plugins
                .record(id)
                .is_some_and(|r| r.news_off.contains(&source));
            let shown = app.state::<AppState>().settings().notify.events.news;
            if off || !shown {
                // Źródło wyłączone przez użytkownika – wpis nie trafia do widoku (bez błędu).
                return Ok(Value::Null);
            }
            let item = hejka_core::events::News {
                plugin: id.to_owned(),
                source,
                source_name: name,
                icon,
                title,
                url,
                open,
                notify,
            };
            let now = crate::net::now();
            let added = {
                let net = app.state::<Net>();
                let mut m = net.model();
                let mut added = None;
                m.edit_events(|e| {
                    let before = e.items().len();
                    added = e.add_news(&item, &text, time.unwrap_or(now), now);
                    e.items().len() != before
                });
                added
            };
            crate::recent::touch(app);
            Ok(added.map_or(Value::Null, |n| json!(n)))
        }
        Action::HookRegister { name } => {
            add_hook(&mut lock(&plugins.hooks), id, &name)?;
            Ok(Value::Null)
        }
        Action::HookSend { name, data } => Ok(json!(hook_deliver(app, id, &name, data))),
        Action::XmppIq {
            account,
            to,
            set,
            payload,
        } => xmpp_iq(app, id, account, to, set, payload).await,
        Action::XmppMessage {
            account,
            to,
            chat,
            body,
            payload,
        } => {
            let acc = checked_account(app, account)?;
            if is_protocol_account(app, acc) {
                return Err(tr!("rozszerzenia XMPP – tylko dla kont Jabber"));
            }
            payload.check(&plugins.xmpp_namespaces_of(id))?;
            app.state::<Net>().send(
                acc,
                hejka_xmpp::Command::PluginMessage {
                    to,
                    chat,
                    body,
                    payload,
                },
            )?;
            Ok(Value::Null)
        }
        Action::XmppIqReply {
            request,
            payload,
            error,
        } => {
            let (account, key) = {
                let mut w = lock(&plugins.xmpp_in);
                match w.get(&request) {
                    Some((owner, account, key)) if owner == id => {
                        let r = (*account, *key);
                        w.remove(&request);
                        r
                    }
                    _ => return Err(tr!("zapytanie już bez odpowiedzi (minęło 5 s)")),
                }
            };
            let checked = match &payload {
                Some(p) if !error => p.check(&plugins.xmpp_namespaces_of(id)).map(|_| ()),
                _ => Ok(()),
            };
            let reply = match (&checked, error) {
                (Ok(()), false) => Some(payload),
                _ => None,
            };
            if let Ok(acc) = checked_account(app, account) {
                let _ = app
                    .state::<Net>()
                    .send(acc, hejka_xmpp::Command::PluginIqReply { key, reply });
            }
            checked.map(|_| Value::Null)
        }
        Action::LocationGet => {
            if !plugins.take_gesture(id, Instant::now()) {
                return Err(tr!(
                    "o położenie wtyczka może prosić tylko w ciągu 5 s po działaniu użytkownika"
                ));
            }
            crate::location::ask_script(app, id).await
        }
        Action::OpenUrl { url } => {
            if !plugins.take_gesture(id, Instant::now()) {
                return Err(tr!(
                    "stronę można otworzyć tylko w ciągu 5 s po kliknięciu polecenia wtyczki"
                ));
            }
            crate::services::open_url(app.clone(), url)?;
            Ok(Value::Null)
        }
        Action::Log { text } => {
            hejka_core::plugin_log::push(id, &text);
            let mut rt = lock(&plugins.runtime);
            if let Some(r) = rt.get_mut(id) {
                r.message = text;
            }
            Ok(Value::Null)
        }
        Action::ContactsList { account } => {
            let ids: Vec<AccountId> = match account {
                Some(a) => vec![checked_account(app, a)?],
                None => app.state::<AppState>().account_ids(),
            };
            let net = app.state::<Net>();
            let model = net.model();
            let mut out = Vec::new();
            for acc in ids {
                for c in model.roster.contacts(acc) {
                    if out.len() >= MAX_CONTACTS {
                        break;
                    }
                    out.push(contact_json(&model, acc, &c));
                }
            }
            Ok(Value::Array(out))
        }
        Action::ContactGet { account, jid } => {
            let acc = checked_account(app, account)?;
            let net = app.state::<Net>();
            let model = net.model();
            Ok(model
                .roster
                .get(acc, &jid)
                .map(|c| contact_json(&model, acc, c))
                .unwrap_or(Value::Null))
        }
        Action::ContactVCard { account, jid } => {
            let acc = checked_account(app, account)?;
            if is_protocol_account(app, acc) {
                return Err(tr!("wizytówki – tylko dla kont Jabber"));
            }
            let rx = plugins.wait_vcard(account, &jid)?;
            app.state::<Net>().send(
                acc,
                hejka_xmpp::Command::RequestVCard {
                    jid: Some(jid.clone()),
                    room: None,
                },
            )?;
            let card = tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(VCARD_WAIT))
                .await
                .map_err(|e| e.to_string())?
                .map_err(|_| tr!("serwer nie przysłał wizytówki"))?;
            serde_json::to_value(card).map_err(|e| e.to_string())
        }
        Action::ContactAdd {
            account,
            jid,
            name,
            group,
        } => {
            let acc = checked_account(app, account)?;
            let groups = match group {
                Some(g) => vec![crate::net::group_name(&g)?],
                None => Vec::new(),
            }
            .into_iter()
            .filter(|g| g != hejka_core::roster::DEFAULT_GROUP)
            .collect();
            app.state::<Net>()
                .send(acc, hejka_xmpp::Command::AddContact { jid, name, groups })?;
            Ok(Value::Null)
        }
        Action::ContactRemove { account, jid } => {
            crate::net::contact_remove(app.state::<AppState>(), app.state::<Net>(), account, jid)?;
            Ok(Value::Null)
        }
        Action::ContactBlock {
            account,
            jid,
            block,
        } => {
            let acc = checked_account(app, account)?;
            if is_protocol_account(app, acc) {
                return Err(tr!("blokowanie – tylko dla kont Jabber"));
            }
            app.state::<Net>().send(
                acc,
                hejka_xmpp::Command::SetBlocked {
                    jids: vec![jid],
                    block,
                },
            )?;
            Ok(Value::Null)
        }
        Action::ContactTooltip { account, jid, text } => {
            checked_account(app, account)?;
            plugins.set_tip(id, account, jid, text)?;
            Ok(Value::Null)
        }
        Action::TabsList => {
            let net = app.state::<Net>();
            let model = net.model();
            Ok(Value::Array(
                model
                    .chats
                    .iter()
                    .map(|c| {
                        let own = None;
                        json!({
                            "account": c.account,
                            "jid": c.jid,
                            "room": c.room.is_some(),
                            "name": crate::net::peer_name(&model, AccountId(c.account), own, &c.jid),
                            "unread": c.unread,
                        })
                    })
                    .collect(),
            ))
        }
        Action::Tab { kind, account, jid } => {
            let acc = checked_account(app, account)?;
            match kind {
                TabAction::Open => crate::net::open_tab(app, acc, &jid, false)?,
                TabAction::Focus => crate::net::open_tab(app, acc, &jid, true)?,
                TabAction::Close => crate::net::close_tab(app, acc, &jid)?,
            }
            Ok(Value::Null)
        }
        Action::CommandUpdate {
            command,
            label,
            hidden,
        } => {
            let (_, p, _) = plugins.lib.plugin(id).map_err(|e| e.to_string())?;
            if !p.commands.iter().any(|c| c.id == command) {
                return Err("wtyczka nie ma takiego polecenia w opisie".into());
            }
            {
                let mut o = lock(&plugins.overrides);
                let e = o.entry((id.to_owned(), command)).or_default();
                if label.is_some() {
                    e.label = label;
                }
                if let Some(h) = hidden {
                    e.hidden = h;
                }
            }
            ui_changed(app);
            Ok(Value::Null)
        }
        Action::PlaySound { sound } => {
            crate::addons::play(app, sound);
            Ok(Value::Null)
        }
        Action::FilterRegister { phase } => {
            plugins.register_filter(id, phase);
            Ok(Value::Null)
        }
        Action::AccountsList => Ok(Value::Array(accounts_json(app))),
        Action::AttentionSend { account, jid } => {
            crate::net::attention_from_plugin(app, account, &jid)?;
            Ok(Value::Null)
        }
        Action::ChatInfo { account, jid, text } => {
            let name = plugins
                .lib
                .plugin(id)
                .map(|(m, _, _)| m.name)
                .unwrap_or_else(|_| id.to_owned());
            crate::net::info_from_plugin(
                app,
                account,
                &jid,
                &tr!("Wtyczka „{plugin}”: {text}", plugin = name, text = text),
            )?;
            Ok(Value::Null)
        }
        Action::TabBadge {
            account,
            jid,
            badge,
        } => {
            checked_account(app, account)?;
            check_badge_icon(&plugins, id, badge.as_ref())?;
            plugins.set_badge(id, account, jid, badge)?;
            ui_changed(app);
            Ok(Value::Null)
        }
        Action::ContactBadge {
            account,
            jid,
            badge,
        } => {
            checked_account(app, account)?;
            check_badge_icon(&plugins, id, badge.as_ref())?;
            plugins.set_contact_badge(id, account, jid, badge)?;
            let _ = app.emit("plugins-contact-badges", ());
            Ok(Value::Null)
        }
        Action::HttpGet { url, host, max } => {
            http_call(app, &plugins, id, &url, &host, max, None).await
        }
        Action::FileUploadSend {
            upload,
            url,
            host,
            form,
            max,
        } => {
            let (_, p, _) = plugins.lib.plugin(id).map_err(|e| e.to_string())?;
            if !p.http_allowed(&host) {
                return Err(format!(
                    "serwer „{}” nie jest na liście „http” wtyczki",
                    contact::clean_text(&host, 80)
                ));
            }
            let r = crate::files::plugin_upload_send(app, id, upload, &url, form, max).await?;
            Ok(json!({
                "status": r.status,
                "type": r.headers.iter().find(|(n, _)| n == "content-type")
                    .map(|(_, v)| v.chars().take(255).collect::<String>()),
                "body": String::from_utf8_lossy(&r.data),
            }))
        }
        Action::FileUploadDone { upload, url, text } => {
            crate::files::plugin_upload_done(app, id, upload, &url, text.as_deref())?;
            Ok(Value::Null)
        }
        Action::FileUploadError { upload, text } => {
            let name = plugins
                .lib
                .plugin(id)
                .map(|(m, _, _)| m.name)
                .unwrap_or_else(|_| id.to_owned());
            crate::files::plugin_upload_error(app, id, upload, &format!("{name}: {text}"))?;
            Ok(Value::Null)
        }
        Action::HttpPost {
            url,
            host,
            max,
            body,
            content_type,
        } => {
            let post = Some((body.as_str(), content_type.as_str()));
            http_call(app, &plugins, id, &url, &host, max, post).await
        }
        Action::HttpRequest {
            method,
            url,
            host,
            max,
            headers,
            body,
        } => {
            let opts = http_options(app, &plugins, id, &host)?;
            hejka_xmpp::http::request(&method, &url, &headers, body.as_bytes(), max, &opts)
                .await
                .map(|r| http_reply(&r))
        }
    }
}

/// Wynik `http-request`: kod, nagłówki z listy programu i treść.
fn http_reply(r: &hejka_xmpp::http::Response) -> Value {
    json!({
        "status": r.status,
        "headers": hejka_wasm::session::reply_headers(r),
        "body": String::from_utf8_lossy(&r.data),
    })
}

/// Klient HTTP wtyczki: host z listy `plugin.http`, proxy z ustawień, bez adresów lokalnych i przekierowań.
fn http_options(
    app: &AppHandle,
    plugins: &Plugins,
    id: &str,
    host: &str,
) -> Result<hejka_xmpp::http::Options, String> {
    let (_, p, _) = plugins.lib.plugin(id).map_err(|e| e.to_string())?;
    if !p.http_allowed(host) {
        return Err(format!(
            "serwer „{}” nie jest na liście „http” wtyczki",
            contact::clean_text(host, 80)
        ));
    }
    Ok(hejka_xmpp::http::Options {
        proxy: crate::services::network(app).proxy,
        allow_local: false,
        no_redirects: true,
        // Test okna (osobny katalog danych): serwer testowy zamiast hosta z adresu.
        connect_to: crate::protocols::test_plugin_http(),
    })
}

/// `http-get` i `http-post`; odpowiedź inna niż 2xx jest błędem.
async fn http_call(
    app: &AppHandle,
    plugins: &Plugins,
    id: &str,
    url: &str,
    host: &str,
    max: usize,
    post: Option<(&str, &str)>,
) -> Result<Value, String> {
    let opts = http_options(app, plugins, id, host)?;
    let (data, f) = match post {
        Some((body, kind)) => {
            hejka_xmpp::http::post(url, body.as_bytes(), kind, max, &opts).await?
        }
        None => hejka_xmpp::http::fetch(url, max, &opts).await?,
    };
    Ok(json!({
        "url": f.url,
        "type": f.content_type,
        "body": String::from_utf8_lossy(&data),
    }))
}

/// Numer konta z akcji wtyczki – musi istnieć w programie.
fn checked_account(app: &AppHandle, account: u32) -> Result<AccountId, String> {
    crate::net::account_id(&app.state::<AppState>(), account)
}

/// Konto sieci z wtyczki protokołowej (nie Jabber).
fn is_protocol_account(app: &AppHandle, account: AccountId) -> bool {
    app.state::<AppState>()
        .account_with_password(account)
        .is_some_and(|(a, _)| a.protocol.is_some())
}

/// Konta dla wtyczki (`accounts-list`): numer, adres, sieć, połączenie, wybrany stan i opis,
/// domyślny pseudonim (część adresu przed „@”, jak przy wejściu do pokoju) i gotowość listy.
fn accounts_json(app: &AppHandle) -> Vec<Value> {
    let accounts = app.state::<AppState>().accounts();
    let ready = lock(&app.state::<Plugins>().ready).clone();
    let net = app.state::<Net>();
    let model = net.model();
    accounts
        .into_iter()
        .map(|a| {
            let acc = AccountId(a.id);
            let conn = model.conn.get(&acc).cloned().unwrap_or_default();
            let online = matches!(conn, ConnState::Online { .. });
            let (status, description) = if online {
                model
                    .own_by
                    .get(&acc)
                    .cloned()
                    .unwrap_or_else(|| model.own.clone())
            } else {
                (Availability::Unavailable, String::new())
            };
            json!({
                "account": a.id,
                "jid": a.jid,
                "network": a.protocol.as_deref().unwrap_or(JABBER),
                "connection": connection_name(&conn),
                "status": status,
                "description": description,
                "nick": a.jid.split('@').next().unwrap_or_default(),
                "ready": online && ready.contains(&a.id),
            })
        })
        .collect()
}

/// Sieć kont Jabber w `accounts-list` (konta wtyczek protokołowych – identyfikator wtyczki).
const JABBER: &str = "jabber";

/// Stan połączenia konta dla wtyczki.
fn connection_name(c: &ConnState) -> &'static str {
    match c {
        ConnState::Offline => "offline",
        ConnState::Connecting => "connecting",
        ConnState::Retrying { .. } => "retrying",
        ConnState::Online { .. } => "online",
        ConnState::AuthFailed { .. } => "auth_failed",
    }
}

/// Kontakt dla wtyczki: adres, nazwa, grupy, stan, opis, autoryzacja.
fn contact_json(model: &crate::model::Model, account: AccountId, c: &contact::Contact) -> Value {
    let (status, description) = model.roster.presence(account, &c.jid);
    json!({
        "account": account.0,
        "jid": c.jid,
        "name": model.roster.display_name(account, &c.jid),
        "groups": c.groups,
        "status": status,
        "description": description,
        "subscription": c.subscription,
        "blocked": model.blocked.get(&account).is_some_and(|b| b.contains(&c.jid)),
    })
}

/// Kontakt w poleceniu miejsca `contacts` (API 3).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct ContactRef {
    pub account: u32,
    pub jid: String,
}

/// Dane polecenia z miejsc API 3: `contacts` – 1–100 kontaktów (adresy bez zasobu, bez
/// powtórzeń), `text` – tekst niepusty, przycięty do `MAX_COMMAND_TEXT` znaków.
fn command_extra(
    place: Place,
    contacts: Option<Vec<ContactRef>>,
    text: Option<String>,
) -> Result<Value, String> {
    match place {
        Place::Contacts => {
            let list = contacts.ok_or_else(|| tr!("Brak kontaktów dla polecenia"))?;
            if list.is_empty() || list.len() > MAX_COMMAND_CONTACTS {
                return Err(tr!(
                    "Polecenie dotyczy od 1 do {max} kontaktów",
                    max = MAX_COMMAND_CONTACTS
                ));
            }
            let mut out: Vec<ContactRef> = Vec::new();
            for c in list {
                let jid = crate::net::bare_jid(&c.jid)?;
                if !out.iter().any(|x| x.account == c.account && x.jid == jid) {
                    out.push(ContactRef {
                        account: c.account,
                        jid,
                    });
                }
            }
            Ok(json!({ "contacts": out }))
        }
        Place::Text => {
            let t = text.unwrap_or_default();
            // Wiersze zostają (zaznaczenie kilku wiadomości), inne znaki sterujące – nie.
            let t: String = t
                .chars()
                .filter(|c| *c == '\n' || !c.is_control())
                .take(MAX_COMMAND_TEXT)
                .collect();
            if t.trim().is_empty() {
                return Err(tr!("Brak tekstu dla polecenia"));
            }
            Ok(json!({ "text": t }))
        }
        _ => Ok(json!({})),
    }
}

/// Adres z okna dla polecenia wtyczki sieci `domain`: `("contact", login)` kontaktu albo – od
/// 0.9.6 – `("room", pokój)` konferencji (`<pokój>@rooms.<domena>`); inny adres – błąd.
fn network_target<'a>(
    domain: &str,
    name: &str,
    jid: &'a str,
) -> Result<(&'static str, &'a str), String> {
    if let Some(room) = jid.strip_suffix(&format!("@rooms.{domain}")) {
        return Ok(("room", room));
    }
    jid.strip_suffix(&format!("@{domain}"))
        .map(|c| ("contact", c))
        .ok_or_else(|| tr!("To polecenie dotyczy kontaktów sieci {name}", name = name))
}

/// Czy własna rola w konferencji pozwala na polecenie z `command_roles`; poza konferencją – nie.
fn role_allows(roles: &[String], own: Option<hejka_core::room::Affiliation>) -> bool {
    roles.is_empty() || own.is_some_and(|o| roles.iter().any(|r| r == o.as_str()))
}

/// Polecenie wtyczki kliknięte w menu albo na pasku okna rozmów; `contacts` – zaznaczone
/// kontakty (miejsce `contacts`), `text` – tekst pola pisania albo wiadomości (miejsce `text`).
/// Argumenty przychodzą z okna jako pola obiektu (komenda Tauri), stąd ich liczba.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn plugin_command(
    app: AppHandle,
    id: String,
    command: String,
    account: Option<u32>,
    jid: Option<String>,
    contacts: Option<Vec<ContactRef>>,
    text: Option<String>,
    line: Option<u64>,
    participant: Option<String>,
    space: Option<String>,
) -> Result<(), String> {
    if !is_valid_addon_id(&id) || !is_valid_addon_id(&command) {
        return Err(tr!("Nieprawidłowe polecenie wtyczki"));
    }
    let plugins = app.state::<Plugins>();
    if plugins.safe_mode() || !plugins.record(&id).is_some_and(|r| r.enabled) {
        return Err(tr!("Wtyczka nie jest włączona"));
    }
    let (_, p, _) = plugins.lib.plugin(&id).map_err(|e| e.to_string())?;
    let cmd = p
        .commands
        .iter()
        .find(|c| c.id == command)
        .ok_or_else(|| tr!("Wtyczka nie ma takiego polecenia"))?;
    if plugins.hidden(&id, &command) {
        return Err(tr!("To polecenie wtyczki jest teraz ukryte"));
    }
    let extra = command_extra(cmd.place, contacts, text)?;
    if let Some(list) = extra.get("contacts").and_then(Value::as_array) {
        let st = app.state::<AppState>();
        for c in list {
            let a = c["account"].as_u64().unwrap_or(0) as u32;
            crate::net::account_id(&st, a)?;
        }
    }
    let jid = match (cmd.place, jid) {
        (Place::Program | Place::Contacts | Place::Settings | Place::Space, _) => None,
        (_, Some(j)) => Some(crate::net::bare_jid(&j)?),
        (_, None) => return Err(tr!("Brak kontaktu dla polecenia")),
    };
    let account = if jid.is_some() || cmd.place == Place::Space {
        let a = account.ok_or_else(|| tr!("Brak konta dla polecenia"))?;
        crate::net::account_id(&app.state::<AppState>(), a)?;
        Some(a)
    } else {
        None
    };
    // Od 0.9.34: polecenie dla roli, np. tylko dla administratora grupy.
    if !cmd.roles.is_empty() {
        let own = jid.as_deref().zip(account).map(|(j, a)| {
            let net = app.state::<crate::net::Net>();
            net.model().own_affiliation(AccountId(a), j)
        });
        if !role_allows(&cmd.roles, own) {
            return Err(tr!("Twoja rola w konferencji nie pozwala na to polecenie"));
        }
    }
    // Wtyczka protokołowa (API 2): polecenie idzie do sesji jej kont w rdzeniu.
    if let Some(proto) = &p.protocol {
        let mut data = match (&jid, account) {
            (Some(j), Some(a)) => {
                let (key, local) = network_target(&proto.domain, &proto.name, j)?;
                json!({ "command": command, key: local, "account": a })
            }
            _ => json!({ "command": command }),
        };
        // Menu przestrzeni na szynie (od 0.9.24): tylko przestrzeń, którą sieć podała w drzewie.
        if cmd.place == Place::Space {
            let a = account.ok_or_else(|| tr!("Brak konta dla polecenia"))?;
            let s = space.ok_or_else(|| tr!("Brak przestrzeni dla polecenia"))?;
            if !app
                .state::<crate::net::Net>()
                .model()
                .is_space(AccountId(a), &s)
            {
                return Err(tr!("Tej przestrzeni nie ma już w drzewie sieci"));
            }
            data["account"] = json!(a);
            data["space"] = json!(s);
        }
        // Menu wiadomości (od 0.9.6): identyfikator wiadomości z sieci z wiersza okna.
        if cmd.place == Place::Message {
            let (Some(j), Some(a)) = (&jid, account) else {
                return Err(tr!("Brak rozmowy dla polecenia"));
            };
            let l = line
                .and_then(|n| {
                    app.state::<crate::net::Net>()
                        .model()
                        .line(AccountId(a), j, n)
                })
                .filter(|l| !l.system && !l.retracted && !l.ids.mid.is_empty())
                .ok_or_else(|| tr!("Ta wiadomość nie ma identyfikatora sieci"))?;
            data["message"] = json!(l.ids.mid);
            data["sent"] = json!(!l.incoming);
        }
        // Menu uczestnika konferencji (od 0.9.8): login uczestnika z listy pokoju.
        if cmd.place == Place::Participant {
            let (Some(j), Some(a)) = (&jid, account) else {
                return Err(tr!("Brak konferencji dla polecenia"));
            };
            if data.get("room").is_none() {
                return Err(tr!("To polecenie dotyczy uczestników konferencji"));
            }
            let nick = participant
                .filter(|n| !n.is_empty() && n.len() <= 256)
                .ok_or_else(|| tr!("Brak uczestnika dla polecenia"))?;
            let who = app
                .state::<crate::net::Net>()
                .model()
                .occupant_jid(AccountId(a), j, &nick)
                .ok_or_else(|| tr!("Tego uczestnika nie ma już w konferencji"))?;
            let ("contact", login) = network_target(&proto.domain, &proto.name, &who)? else {
                return Err(tr!("Ten uczestnik nie ma loginu sieci"));
            };
            data["participant"] = json!(login);
            data["nick"] = json!(nick);
        }
        // Od 0.9.20: widok polecenia (`opens`) pokazuje sesja – ona pilnuje widoków konta.
        if let Some(o) = &cmd.opens {
            let title = opens_title(&cmd.label);
            data["opens"] = json!({ "view": o.view, "title": title, "window": o.window });
        }
        let target = account.map(AccountId);
        if crate::net::protocol_send(
            &app,
            &id,
            target,
            &hejka_xmpp::Command::Plugin {
                name: "command".into(),
                data,
            },
        ) == 0
        {
            return Err(tr!(
                "Konto sieci {name} nie jest połączone",
                name = proto.name
            ));
        }
        return Ok(());
    }
    plugins.gesture(&id, Instant::now());
    if let Some(o) = &cmd.opens {
        open_placeholder(&app, &id, o, opens_title(&cmd.label));
    }
    let mut data = json!({ "command": command, "account": account, "jid": jid });
    if let (Some(d), Value::Object(e)) = (data.as_object_mut(), extra) {
        d.extend(e);
    }
    emit_event(&app, vec![id], "command", data);
    Ok(())
}

/// Tytuł widoku z nazwy polecenia („Notatki…” → „Notatki”).
fn opens_title(label: &str) -> &str {
    label.trim_end_matches(['…', '.', ' '])
}

/// Własny odnośnik włączonej wtyczki dla okien rozmowy (API 3, `plugin.links`).
#[derive(Serialize)]
pub struct LinkView {
    plugin: String,
    pattern: String,
    url: String,
}

/// Odnośniki włączonych wtyczek (`plugin.links`; wzorce i adresy sprawdzone przy wczytaniu paczki).
#[tauri::command]
pub fn plugin_links(plugins: State<'_, Plugins>) -> Vec<LinkView> {
    if plugins.safe_mode() {
        return Vec::new();
    }
    let enabled: Vec<String> = lock(&plugins.store)
        .plugins
        .iter()
        .filter(|(_, r)| r.enabled)
        .map(|(id, _)| id.clone())
        .collect();
    let mut out = Vec::new();
    for id in enabled {
        if let Ok((m, p, _)) = plugins.lib.plugin(&id) {
            out.extend(p.links.into_iter().map(|l| LinkView {
                plugin: m.name.clone(),
                pattern: l.pattern,
                url: l.url,
            }));
        }
    }
    out
}

/// Polecenie wtyczki w oknach.
#[derive(Serialize)]
pub struct UiCommand {
    plugin: String,
    plugin_name: String,
    id: String,
    label: String,
    place: Place,
    /// API 3: ikona polecenia (adres `data:` z `plugin.icons`).
    icon: Option<String>,
    /// API 3: podmenu.
    group: Option<String>,
    /// Od 0.9.6: ikona z zestawu programu (nazwa – okno rysuje ją jak ikony swoich menu).
    set_icon: Option<String>,
    /// Domena sieci wtyczki protokołowej – okno pokazuje jej polecenia `chat` i `message` tylko
    /// w rozmowach i konferencjach tej sieci.
    domain: Option<String>,
    /// Od 0.9.34: własna rola w konferencji, przy której polecenie widać (pusta – zawsze).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    roles: Vec<String>,
}

/// Polecenia włączonych wtyczek (menu Program, menu kontaktu, pasek okna rozmów).
#[tauri::command]
pub fn plugin_ui(app: AppHandle, plugins: State<'_, Plugins>) -> Vec<UiCommand> {
    if plugins.safe_mode() {
        return Vec::new();
    }
    let enabled: Vec<String> = lock(&plugins.store)
        .plugins
        .iter()
        .filter(|(_, r)| r.enabled)
        .map(|(id, _)| id.clone())
        .collect();
    let overrides = lock(&plugins.overrides).clone();
    let mut out = Vec::new();
    for id in enabled {
        if let Ok((m, p, _)) = plugins.lib.plugin(&id) {
            let icons = if p.commands.iter().any(|c| c.icon.is_some()) {
                icon_urls(&app, &plugins, &id)
            } else {
                BTreeMap::new()
            };
            for c in p.commands {
                let o = overrides.get(&(id.clone(), c.id.clone()));
                if o.is_some_and(|o| o.hidden) {
                    continue;
                }
                out.push(UiCommand {
                    plugin: id.clone(),
                    plugin_name: m.name.clone(),
                    label: o.and_then(|o| o.label.clone()).unwrap_or(c.label),
                    id: c.id,
                    place: c.place,
                    set_icon: c.icon.clone().filter(|i| !icons.contains_key(i)),
                    icon: c.icon.and_then(|i| icons.get(&i).cloned()),
                    group: c.group,
                    roles: c.roles,
                    domain: p.protocol.as_ref().map(|pr| pr.domain.clone()),
                });
            }
        }
    }
    out
}

#[derive(Serialize)]
pub struct PermissionView {
    id: &'static str,
    #[serde(serialize_with = "i18n::serialize_tr")]
    label: &'static str,
    granted: bool,
}

/// Powody wyłączenia przez program – w `plugins.json` zapisane po polsku, z nazwą wtyczki.
const HUNG: &str = tr_mark!("Wtyczka „{name}” przestała odpowiadać i została wyłączona.");
const FLOOD: &str = tr_mark!("Wtyczka „{name}” wysyłała za dużo wiadomości i została wyłączona.");
const FAILED_START: &str = tr_mark!("Wyłączona po nieudanym uruchomieniu programu.");

/// Zapisany powód wyłączenia w języku programu; nieznany tekst (np. po zmianie nazwy wtyczki) bez zmian.
fn disabled_reason(saved: &str, name: &str) -> String {
    [HUNG, FLOOD, FAILED_START]
        .into_iter()
        .find(|t| t.replace("{name}", name) == saved)
        .map_or_else(
            || saved.to_owned(),
            |t| i18n::tr_with(t, &[("name", name.to_owned())]),
        )
}

/// Wtyczka w menedżerze (Ustawienia → Dodatki → Wtyczki).
#[derive(Serialize)]
pub struct PluginView {
    info: AddonInfo,
    enabled: bool,
    permissions: Vec<PermissionView>,
    commands: Vec<hejka_theme::plugin::Command>,
    fields: Vec<hejka_theme::plugin::Field>,
    values: serde_json::Map<String, Value>,
    state: Option<RunState>,
    message: String,
    /// Powód wyłączenia przez program.
    disabled_reason: String,
    /// Wersja API z opisu (0 – opis nie dał się odczytać).
    api: u32,
    /// Wtyczka WASM w rdzeniu (wtyczka sieci), inaczej skrypt w Workerze.
    wasm: bool,
    /// API 3: źródła powiadomień (zgłoszone w tym uruchomieniu albo wyłączone przez użytkownika).
    news: Vec<NewsSourceView>,
    /// API 3: stan kont wtyczki sieci (`info`) – konto (adres) i wiersze.
    status: Vec<StatusView>,
    /// Stała zgoda na położenie (od 0.9.25).
    location: Option<crate::location::Consent>,
}

#[derive(Serialize)]
pub struct StatusView {
    account: String,
    rows: Vec<(String, String)>,
}

#[derive(Serialize)]
pub struct NewsSourceView {
    id: String,
    name: String,
    enabled: bool,
}

#[derive(Serialize)]
pub struct PluginsView {
    safe: Option<Safe>,
    plugins: Vec<PluginView>,
}

/// Dziennik wtyczki (ostatnie wpisy od startu programu) – strona dodatku.
#[tauri::command]
pub fn plugin_log(id: String) -> Result<Vec<hejka_core::plugin_log::Entry>, String> {
    if !is_valid_addon_id(&id) {
        return Err(tr!("Nieprawidłowy identyfikator wtyczki"));
    }
    Ok(hejka_core::plugin_log::entries(&id))
}

#[tauri::command]
pub fn plugin_log_clear(id: String) -> Result<(), String> {
    if !is_valid_addon_id(&id) {
        return Err(tr!("Nieprawidłowy identyfikator wtyczki"));
    }
    hejka_core::plugin_log::clear(&id);
    Ok(())
}

/// Podgląd ruchu wtyczki (karta „Debugowanie” strony dodatku).
#[derive(Debug, Serialize)]
pub struct TraceView {
    on: bool,
    entries: Vec<plugin_trace::Entry>,
}

fn addon_id(id: &str) -> Result<(), String> {
    if is_valid_addon_id(id) {
        Ok(())
    } else {
        Err(tr!("Nieprawidłowy identyfikator wtyczki"))
    }
}

/// Wpisy podglądu nowsze niż `after` (0 – wszystkie).
#[tauri::command]
pub fn plugin_trace_read(id: String, after: u64) -> Result<TraceView, String> {
    addon_id(&id)?;
    Ok(TraceView {
        on: plugin_trace::is_on(&id),
        entries: plugin_trace::entries(&id, after),
    })
}

/// Włącza albo wyłącza podgląd zainstalowanej wtyczki – do końca działania programu.
#[tauri::command]
pub fn plugin_trace_set(app: AppHandle, id: String, on: bool) -> Result<(), String> {
    addon_id(&id)?;
    if on {
        check_installed(&app.state::<Plugins>(), &id)?;
    }
    if !plugin_trace::set(&id, on) {
        return Err(tr!("Za dużo wtyczek debugowanych naraz"));
    }
    // Okno listy: Worker wtyczki zaczyna albo przestaje przekazywać `console.*`.
    let _ = app.emit_to("main", "plugin-debug", json!({ "id": id, "on": on }));
    Ok(())
}

#[tauri::command]
pub fn plugin_trace_clear(id: String) -> Result<(), String> {
    addon_id(&id)?;
    plugin_trace::clear(&id);
    Ok(())
}

/// Znaki jednego wpisu konsoli wtyczki JS (dłuższe Worker ucina sam).
const MAX_CONSOLE: usize = 4000;

/// Wpis konsoli z Workera; treść jest obca, więc poziom i długość sprawdza rdzeń.
fn console_entry(level: &str, text: &str) -> Result<(&'static str, Value), String> {
    let level = match level {
        "debug" => "debug",
        "log" => "log",
        "info" => "info",
        "warn" => "warn",
        "error" => "error",
        _ => return Err(tr!("Nieznany poziom wpisu konsoli")),
    };
    // Kawałki, bo podgląd skraca pojedyncze długie napisy, a ślad błędu ma być cały.
    let text: String = text.chars().take(MAX_CONSOLE).collect();
    Ok((level, text.lines().map(Value::from).collect()))
}

/// Okno listy: `console.*` i pełne błędy wtyczki JS w czasie podglądu.
#[tauri::command]
pub fn plugin_console(id: String, level: String, text: String) -> Result<(), String> {
    addon_id(&id)?;
    let (level, data) = console_entry(&level, &text)?;
    plugin_trace::push(&id, plugin_trace::Kind::Console, level, &data, None, None);
    Ok(())
}

/// Uruchamia wtyczkę od nowa: skrypt JS w nowym Workerze, a sieć – przez ponowne połączenie jej kont.
#[tauri::command]
pub fn plugin_restart(app: AppHandle, id: String) -> Result<(), String> {
    let plugins = app.state::<Plugins>();
    let p = check_installed(&plugins, &id)?;
    if plugins.safe_mode() || !plugins.record(&id).is_some_and(|r| r.enabled) {
        return Err(tr!("Wtyczka nie jest włączona"));
    }
    if p.protocol.is_some() {
        crate::net::reconnect_protocol(&app, &id);
    } else {
        let _ = app.emit_to("main", "plugin-restart", &id);
    }
    Ok(())
}

#[tauri::command]
pub fn plugin_list(plugins: State<'_, Plugins>, st: State<'_, AppState>) -> PluginsView {
    let store = lock(&plugins.store).clone();
    let accounts = st.accounts();
    let status = lock(&plugins.status).clone();
    let runtime = lock(&plugins.runtime).clone();
    let list = plugins
        .lib
        .list(Kind::Plugin)
        .into_iter()
        .map(|info| {
            let r = store.plugins.get(&info.id).cloned().unwrap_or_default();
            let loaded = plugins.lib.plugin(&info.id).ok();
            let (api, wasm) = loaded
                .as_ref()
                .map(|(_, p, _)| (p.api, p.module.is_some()))
                .unwrap_or_default();
            let (commands, fields, values) = match &loaded {
                Some((_, p, _)) => (
                    p.commands.clone(),
                    p.settings.clone(),
                    Plugins::values(p, &r),
                ),
                None => Default::default(),
            };
            let rt = runtime.get(&info.id);
            let mut news: Vec<NewsSourceView> = lock(&plugins.news)
                .iter()
                .filter(|((p, _), _)| *p == info.id)
                .map(|((_, s), (name, _))| NewsSourceView {
                    id: s.clone(),
                    name: name.clone(),
                    enabled: !r.news_off.contains(s),
                })
                .collect();
            for s in &r.news_off {
                if !news.iter().any(|n| n.id == *s) {
                    news.push(NewsSourceView {
                        id: s.clone(),
                        name: s.clone(),
                        enabled: false,
                    });
                }
            }
            let status = status
                .iter()
                .filter(|((p, _), _)| *p == info.id)
                .map(|((_, a), rows)| StatusView {
                    account: accounts
                        .iter()
                        .find(|x| x.id == *a)
                        .map_or_else(|| tr!("konto {id}", id = a), |x| x.jid.clone()),
                    rows: rows.clone(),
                })
                .collect();
            PluginView {
                location: r.location,
                status,
                news,
                permissions: info
                    .permissions
                    .iter()
                    .map(|p| PermissionView {
                        id: p.id(),
                        label: p.label(),
                        granted: r.granted.contains(p),
                    })
                    .collect(),
                enabled: r.enabled,
                commands,
                fields,
                values,
                state: rt.map(|x| x.state),
                message: rt.map(|x| x.message.clone()).unwrap_or_default(),
                disabled_reason: disabled_reason(&r.error, &info.name),
                api,
                wasm,
                info,
            }
        })
        .collect();
    PluginsView {
        safe: lock(&plugins.safe).clone(),
        plugins: list,
    }
}

/// Źródło powiadomień wtyczki włączone albo wyłączone w menedżerze; wyłączone – jego wpisy znikają.
#[tauri::command]
pub fn plugin_news_set(
    app: AppHandle,
    id: String,
    source: String,
    enabled: bool,
) -> Result<(), String> {
    let plugins = app.state::<Plugins>();
    check_installed(&plugins, &id)?;
    if !hejka_core::events::valid_news_source(&source) {
        return Err(tr!("Nieprawidłowe źródło"));
    }
    plugins.edit(&id, |r| {
        r.news_off.retain(|s| *s != source);
        if !enabled && r.news_off.len() < MAX_NEWS_SOURCES {
            r.news_off.push(source.clone());
        }
    })?;
    if !enabled {
        app.state::<Net>()
            .model()
            .edit_events(|e| e.remove_news(&id, Some(&source)));
        crate::recent::touch(&app);
    }
    let _ = app.emit("plugins-state", ());
    Ok(())
}

/// „Odśwież wpisy wtyczek” w widoku „Powiadomienia”: zdarzenie `news-fetch` do wtyczek ze źródłami.
#[tauri::command]
pub fn news_fetch(app: AppHandle) {
    let plugins = app.state::<Plugins>();
    let by: BTreeMap<String, Vec<String>> =
        lock(&plugins.news)
            .keys()
            .fold(BTreeMap::new(), |mut m, (p, s)| {
                m.entry(p.clone()).or_insert_with(Vec::new).push(s.clone());
                m
            });
    for (p, sources) in by {
        let off = plugins.record(&p).map(|r| r.news_off).unwrap_or_default();
        let sources: Vec<String> = sources.into_iter().filter(|s| !off.contains(s)).collect();
        if sources.is_empty()
            || !plugins
                .recipients(Some(Permission::News), None)
                .contains(&p)
        {
            continue;
        }
        emit_event(&app, vec![p], "news-fetch", json!({ "sources": sources }));
    }
}

pub(crate) fn check_installed(plugins: &Plugins, id: &str) -> Result<Plugin, String> {
    if !is_valid_addon_id(id) {
        return Err(tr!("Nieprawidłowy identyfikator wtyczki"));
    }
    plugins
        .lib
        .plugin(id)
        .map(|(_, p, _)| p)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn plugin_set_enabled(app: AppHandle, id: String, enabled: bool) -> Result<(), String> {
    let plugins = app.state::<Plugins>();
    if enabled {
        check_installed(&plugins, &id)?;
    } else if !is_valid_addon_id(&id) {
        return Err(tr!("Nieprawidłowy identyfikator wtyczki"));
    }
    plugins.edit(&id, |r| {
        r.enabled = enabled;
        r.error.clear();
    })?;
    if !enabled {
        lock(&plugins.runtime).remove(&id);
        plugins.clear_runtime_ui(&id);
        close_windows(&app, &id);
        crate::net::disconnect_protocol(&app, &id);
    }
    changed(&app);
    Ok(())
}

/// Uprawnienia zatwierdzone przez użytkownika (tylko spośród zadeklarowanych).
#[tauri::command]
pub fn plugin_grant(app: AppHandle, id: String, granted: Vec<String>) -> Result<(), String> {
    let plugins = app.state::<Plugins>();
    let p = check_installed(&plugins, &id)?;
    let mut list = Vec::new();
    for g in &granted {
        let perm = p
            .permissions
            .iter()
            .copied()
            .find(|x| x.id() == g)
            .ok_or_else(|| {
                tr!(
                    "Wtyczka nie deklaruje uprawnienia „{id}”",
                    id = contact::clean_text(g, 40)
                )
            })?;
        if !list.contains(&perm) {
            list.push(perm);
        }
    }
    list.sort();
    plugins.edit(&id, |r| r.granted = list)?;
    crate::net::disconnect_protocol(&app, &id);
    changed(&app);
    Ok(())
}

/// Ustawienia wtyczki z okna (pola z opisu); wtyczka dostaje zdarzenie `settings`.
#[tauri::command]
pub fn plugin_settings_set(
    app: AppHandle,
    id: String,
    values: serde_json::Map<String, Value>,
) -> Result<(), String> {
    let plugins = app.state::<Plugins>();
    let p = check_installed(&plugins, &id)?;
    let mut clean = BTreeMap::new();
    for (k, v) in &values {
        let f = p.field(k).ok_or_else(|| {
            tr!(
                "Wtyczka nie ma pola „{id}”",
                id = contact::clean_text(k, 40)
            )
        })?;
        let v = f
            .check(v)
            .ok_or_else(|| tr!("Nieprawidłowa wartość pola „{label}”", label = f.label))?;
        clean.insert(k.clone(), v);
    }
    let r = plugins.edit(&id, |r| {
        r.values.extend(clean);
        r.clone()
    })?;
    if r.enabled && !plugins.safe_mode() {
        let data = Value::Object(Plugins::values(&p, &r));
        if p.protocol.is_some() {
            if p.api >= 2 {
                crate::net::protocol_send(
                    &app,
                    &id,
                    None,
                    &hejka_xmpp::Command::Plugin {
                        name: "settings".into(),
                        data,
                    },
                );
            }
        } else {
            emit_event(&app, vec![id], "settings", data);
        }
    }
    let _ = app.emit("plugins-state", ());
    Ok(())
}

/// Wybór w oknie „Wykryto problem” (wzór `frmFix`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FixChoice {
    /// Wyłącz podejrzane wtyczki i kontynuuj [zalecane].
    Disable,
    /// Usuń podejrzane wtyczki i kontynuuj.
    Remove,
    /// Pozostaw wtyczki włączone i kontynuuj.
    Keep,
}

#[tauri::command]
pub fn plugin_fix(app: AppHandle, choice: FixChoice) -> Result<(), String> {
    let plugins = app.state::<Plugins>();
    let suspects = match lock(&plugins.safe).clone() {
        Some(Safe::Crash { suspects }) => suspects,
        _ => return Err(tr!("Nie ma problemu do rozwiązania")),
    };
    for s in &suspects {
        match choice {
            FixChoice::Disable => plugins.edit(&s.id, |r| {
                r.enabled = false;
                r.error = FAILED_START.into();
            })?,
            FixChoice::Remove => {
                match plugins.lib.remove(Kind::Plugin, &s.id) {
                    Ok(()) | Err(hejka_theme::Error::NotFound) => {}
                    Err(e) => return Err(e.to_string()),
                }
                plugins.removed(&s.id)?;
                crate::net::disconnect_protocol(&app, &s.id);
            }
            FixChoice::Keep => {}
        }
    }
    *lock(&plugins.safe) = None;
    let _ = std::fs::remove_file(&plugins.marker_path);
    let _ = app.emit("addons-changed", ());
    changed(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_and_sandbox_have_the_same_module_limit() {
        // Rozjazd: paczka instaluje się poprawnie, a wtyczka nie startuje.
        assert_eq!(
            hejka_wasm::sandbox::Limits::default().module,
            hejka_theme::plugin::MAX_MODULE
        );
    }

    #[test]
    fn disabled_reason_known_and_unknown() {
        for t in [HUNG, FLOOD, FAILED_START] {
            let saved = t.replace("{name}", "Radio");
            assert_eq!(disabled_reason(&saved, "Radio"), saved);
        }
        let old = HUNG.replace("{name}", "Stara nazwa");
        assert_eq!(disabled_reason(&old, "Radio"), old);
        assert_eq!(disabled_reason("", "Radio"), "");
    }
    use std::time::Duration;

    #[test]
    fn run_state_failed_from_window() {
        // Stan zgłaszany przez okno listy po przerwanym skrypcie wtyczki.
        let s: RunState = serde_json::from_value(json!("failed")).unwrap();
        assert_eq!(s, RunState::Failed);
        assert_eq!(serde_json::to_value(s).unwrap(), json!("failed"));
        assert!(serde_json::from_value::<RunState>(json!("Failed")).is_err());
    }

    fn req(name: &str, args: Value) -> Value {
        json!({ "api": 1, "name": name, "args": args })
    }

    /// Paczka wtyczki sieci „siec” o podanej nazwie sieci.
    fn network_package(name: &str) -> hejka_theme::library::Package {
        let manifest = format!(
            r#"{{"format":1,"kind":"plugin","id":"siec","name":"Siec",
            "plugin":{{"api":1,"module":"m.wasm","permissions":["network"],
            "protocol":{{"name":"{name}","domain":"siec","login":{{"label":"Numer"}},
            "network":[{{"host":"siec.example","port":443}}]}}}}}}"#
        );
        hejka_theme::library::Package::read(&hejka_theme::zip::write(
            &[
                ("addon.json", manifest.as_bytes()),
                ("m.wasm", b"\0asm\x01\0\0\0"),
            ],
            false,
        ))
        .unwrap()
    }

    #[test]
    fn protocol_descriptions_follow_the_plugin_set() {
        let dir = std::env::temp_dir().join(format!("hejka-protocols-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let plugins = Plugins::load(
            Library::new(dir.join("addons")),
            dir.join("plugins.json"),
            dir.join("plugins-start.json"),
            false,
        );
        let seen = || -> Vec<(String, bool, String)> {
            plugins
                .protocols()
                .into_iter()
                .map(|(id, on, p)| (id, on, p.name))
                .collect()
        };
        let one = |on: bool, name: &str| vec![("siec".to_owned(), on, name.to_owned())];
        assert!(seen().is_empty());

        let info = plugins.lib.install(&network_package("Pierwsza")).unwrap();
        plugins.installed(&info, true).unwrap();
        assert_eq!(seen(), one(true, "Pierwsza"));
        // Z pamięci – bez odczytu plików; wyłączenie widać od razu, bez unieważniania.
        let module = dir.join("addons/plugins/siec/m.wasm");
        std::fs::write(&module, b"(module)").unwrap();
        plugins.edit("siec", |r| r.enabled = false).unwrap();
        assert_eq!(seen(), one(false, "Pierwsza"));
        // Uszkodzona wtyczka: pomijana i niezapamiętana – po naprawie pliku wraca sama.
        plugins.forget_protocols();
        assert!(seen().is_empty());
        std::fs::write(&module, b"\0asm\x01\0\0\0").unwrap();
        assert_eq!(seen(), one(false, "Pierwsza"));

        // Aktualizacja: nowy opis.
        let info = plugins.lib.install(&network_package("Druga")).unwrap();
        plugins.installed(&info, false).unwrap();
        assert_eq!(seen(), one(false, "Druga"));
        // Usunięcie.
        plugins.lib.remove(Kind::Plugin, "siec").unwrap();
        plugins.removed("siec").unwrap();
        assert!(seen().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_upload_actions_are_checked() {
        let up = &[Permission::FilesUpload];
        let ok = req(
            "file-upload-send",
            json!({ "upload": 7, "url": "https://upload.gofile.io/uploadfile",
                "form": { "folderId": "abc" }, "headers": { "Authorization": "Bearer t" } }),
        );
        assert!(parse_action(&[], &ok).unwrap_err().contains("files.upload"));
        match parse_action(up, &ok).unwrap() {
            Action::FileUploadSend {
                upload,
                host,
                form,
                max,
                ..
            } => {
                assert_eq!(
                    (upload, host.as_str(), max),
                    (7, "upload.gofile.io", HTTP_DEFAULT)
                );
                assert_eq!(
                    (form.method.as_str(), form.field.as_str()),
                    ("POST", "file")
                );
                assert_eq!(form.fields, [("folderId".to_owned(), "abc".to_owned())]);
                assert_eq!(
                    form.headers,
                    [("Authorization".to_owned(), "Bearer t".to_owned())]
                );
            }
            a => panic!("{a:?}"),
        }
        for bad in [
            json!({ "url": "https://a.example/" }),
            json!({ "upload": 1, "url": "http://a.example/" }),
            json!({ "upload": 1, "url": "https://127.0.0.1/" }),
            json!({ "upload": 1, "url": "https://a.example/", "method": "GET" }),
            json!({ "upload": 1, "url": "https://a.example/", "field": "a b" }),
            json!({ "upload": 1, "url": "https://a.example/", "headers": { "Cookie": "a" } }),
            json!({ "upload": 1, "url": "https://a.example/", "headers": { "Host": "b" } }),
            json!({ "upload": 1, "url": "https://a.example/", "headers": { "X-Forwarded-For": "b" } }),
            json!({ "upload": 1, "url": "https://a.example/", "headers": { "X-A": "a\r\nB: c" } }),
            json!({ "upload": 1, "url": "https://a.example/", "form": { "a\"": "b" } }),
            json!({ "upload": 1, "url": "https://a.example/", "form": { "a": 1 } }),
            json!({ "upload": 1, "url": "https://a.example/", "max": 0 }),
        ] {
            assert!(
                parse_action(up, &req("file-upload-send", bad.clone())).is_err(),
                "{bad}"
            );
        }
        let many: serde_json::Map<String, Value> =
            (0..17).map(|i| (format!("p{i}"), json!("v"))).collect();
        assert!(
            parse_action(
                up,
                &req(
                    "file-upload-send",
                    json!({ "upload": 1, "url": "https://a.example/", "form": many })
                )
            )
            .is_err()
        );
        assert_eq!(
            parse_action(
                up,
                &req(
                    "file-upload-done",
                    json!({ "upload": 3, "url": "https://gofile.io/d/Ab1", "text": "  " })
                )
            )
            .unwrap(),
            Action::FileUploadDone {
                upload: 3,
                url: "https://gofile.io/d/Ab1".into(),
                text: None
            }
        );
        assert!(
            parse_action(
                up,
                &req(
                    "file-upload-done",
                    json!({ "upload": 3, "url": "javascript:alert(1)" })
                )
            )
            .is_err()
        );
        assert!(
            parse_action(
                up,
                &req(
                    "file-upload-done",
                    json!({ "upload": 3, "url": "https://a.example/", "text": "x".repeat(501) })
                )
            )
            .is_err()
        );
        assert_eq!(
            parse_action(
                up,
                &req("file-upload-error", json!({ "upload": 3, "text": "limit" }))
            )
            .unwrap(),
            Action::FileUploadError {
                upload: 3,
                text: "limit".into()
            }
        );
        assert!(parse_action(up, &req("file-upload-error", json!({ "upload": 3 }))).is_err());
    }

    #[test]
    fn actions_need_permissions() {
        let none: &[Permission] = &[];
        let send = req(
            "send-message",
            json!({ "to": "ola@hejka.test", "body": "Hej" }),
        );
        let e = parse_action(none, &send).unwrap_err();
        assert!(e.contains("messages.send"), "{e}");
        assert_eq!(
            parse_action(&[Permission::MessagesSend], &send).unwrap(),
            Action::SendMessage {
                account: None,
                to: "ola@hejka.test".into(),
                body: "Hej".into()
            }
        );
        for (name, args, perm) in [
            ("notify", json!({ "text": "x" }), Permission::Notify),
            (
                "set-status",
                json!({ "status": "away" }),
                Permission::StatusWrite,
            ),
            (
                "insert-text",
                json!({ "account": 1, "jid": "a@b", "text": "x" }),
                Permission::ChatInsert,
            ),
            (
                "storage-get",
                json!({ "key": "licznik" }),
                Permission::Storage,
            ),
            (
                "storage-set",
                json!({ "key": "licznik", "value": "1" }),
                Permission::Storage,
            ),
        ] {
            assert!(
                parse_action(none, &req(name, args.clone())).is_err(),
                "{name}"
            );
            assert!(parse_action(&[perm], &req(name, args)).is_ok(), "{name}");
        }
        // „log” bez uprawnień.
        assert!(parse_action(none, &req("log", json!({ "text": "a\u{7}b" }))).is_ok());
    }

    /// Od 0.9.20: okna i widoki wtyczki JS – uprawnienie, większy limit akcji, okno z `keep`.
    #[test]
    fn api3_views_for_scripts() {
        let ui = &[Permission::UiWindows];
        let req = |name: &str, args: Value| json!({ "api": 3, "name": name, "args": args });
        let big = "y".repeat(MAX_ACTION_BYTES);
        for name in WINDOW_ACTIONS {
            let r = req(name, json!({ "view": "v", "pad": big }));
            assert!(parse_action(&[], &r).unwrap_err().contains("ui.windows"));
            assert!(
                matches!(parse_action(ui, &r), Ok(Action::Window { name: n, .. }) if n == name)
            );
        }
        let huge = "y".repeat(MAX_WINDOW_ACTION_BYTES);
        assert!(parse_action(ui, &req("view-open", json!({ "pad": huge }))).is_err());

        let mut w = PluginWindows::default();
        let open = |request: u32| {
            hejka_wasm::Dialog::parse(&json!({ "request": request, "title": "T", "text": "x",
                "buttons": ["ok", "cancel"], "keep": ["ok"] }))
            .unwrap()
        };
        w.dialog = Some(open(1));
        assert!(w.dialog_free(1).is_ok() && w.dialog_free(2).is_err());
        let reply = |b: &str| json!({ "request": 1, "button": b, "values": {} });
        let (r, wait) = w.dialog_reply(&reply("ok")).unwrap();
        assert_eq!((r["button"].as_str(), wait), (Some("ok"), Some(1)));
        // Czeka na następne okno: tylko „Anuluj”, potem nic.
        assert!(w.has_dialog(1) && w.dialog_free(2).is_ok());
        assert!(w.dialog_reply(&reply("ok")).is_err());
        assert_eq!(
            w.dialog_reply(&reply("cancel")).unwrap().0["button"],
            "cancel"
        );
        assert!(!w.has_dialog(1) && w.dialog_reply(&reply("cancel")).is_err());
        assert_eq!(opens_title("Notatki…"), "Notatki");
    }

    #[test]
    fn bad_actions_are_rejected() {
        let all = &Permission::ALL;
        for bad in [
            json!({ "api": 4, "name": "log", "args": { "text": "x" } }),
            json!({ "api": 0, "name": "log", "args": { "text": "x" } }),
            json!({ "api": 1, "name": "eval", "args": {} }),
            json!({ "api": 1, "name": "log", "args": { "text": "x" }, "extra": 1 }),
            json!({ "api": 1, "name": "log", "args": [1] }),
            json!({ "name": "log" }),
            req("notify", json!({ "text": 5 })),
            req("notify", json!({ "text": "x".repeat(401) })),
            req("send-message", json!({ "to": "a@b" })),
            req(
                "send-message",
                json!({ "to": "a@b", "body": "x", "account": -1 }),
            ),
            req("set-status", json!({ "status": "drzemka" })),
            req("set-status", json!({})),
            req("insert-text", json!({ "jid": "a@b", "text": "x" })),
            req("storage-get", json!({ "key": "../x" })),
            req("storage-set", json!({ "key": "k", "value": 7 })),
            req(
                "storage-set",
                json!({ "key": "k", "value": "x".repeat(MAX_VALUE + 1) }),
            ),
        ] {
            assert!(parse_action(all, &bad).is_err(), "{bad}");
        }
        let huge = req(
            "log",
            json!({ "text": "x", "pad": "y".repeat(MAX_ACTION_BYTES) }),
        );
        assert!(parse_action(all, &huge).unwrap_err().contains("za duża"));
    }

    #[test]
    fn api2_actions_need_permissions() {
        let none: &[Permission] = &[];
        for (name, args, perm) in [
            ("contacts-list", json!({}), Permission::ContactsRead),
            (
                "contact-get",
                json!({ "account": 1, "jid": "Ola@Hejka.test" }),
                Permission::ContactsRead,
            ),
            (
                "contact-vcard",
                json!({ "account": 1, "jid": "ola@hejka.test" }),
                Permission::ContactsRead,
            ),
            (
                "contact-tooltip",
                json!({ "account": 1, "jid": "ola@hejka.test", "text": "x" }),
                Permission::ContactsRead,
            ),
            (
                "contact-add",
                json!({ "account": 1, "jid": "ola@hejka.test", "name": "Ola", "group": "Praca" }),
                Permission::ContactsWrite,
            ),
            (
                "contact-remove",
                json!({ "account": 1, "jid": "ola@hejka.test" }),
                Permission::ContactsWrite,
            ),
            (
                "contact-block",
                json!({ "account": 1, "jid": "spam@x.pl", "block": false }),
                Permission::ContactsWrite,
            ),
            ("tabs-list", json!({}), Permission::TabsRead),
            (
                "tab-open",
                json!({ "account": 1, "jid": "ola@hejka.test" }),
                Permission::TabsWrite,
            ),
            (
                "tab-close",
                json!({ "account": 1, "jid": "pokoj@muc.hejka.test/Ola" }),
                Permission::TabsWrite,
            ),
            (
                "play-sound",
                json!({ "sound": "attention" }),
                Permission::Sound,
            ),
            (
                "http-get",
                json!({ "url": "https://api.example.com/v1?q=1" }),
                Permission::Http,
            ),
            (
                "http-post",
                json!({ "url": "https://api.example.com/v1", "body": "{}", "type": "application/json" }),
                Permission::Http,
            ),
            (
                "http-request",
                json!({ "url": "https://api.example.com/v1", "method": "DELETE" }),
                Permission::Http,
            ),
            (
                "filter-register",
                json!({ "phase": "display" }),
                Permission::MessagesFilter,
            ),
        ] {
            let r = req(name, args.clone());
            let e = parse_action(none, &r).unwrap_err();
            assert!(e.contains(perm.id()), "{name}: {e}");
            assert!(parse_action(&[perm], &r).is_ok(), "{name}");
            // API 1 też może wołać nowe akcje (uprawnienia nowej wersji ma tylko wtyczka API 2).
            let mut r1 = r.clone();
            r1["api"] = json!(1);
            assert!(parse_action(&[perm], &r1).is_ok(), "{name} (api 1)");
        }
        assert_eq!(
            parse_action(
                &[Permission::Http],
                &req("http-post", json!({ "url": "https://api.example.com/a" }))
            )
            .unwrap(),
            Action::HttpPost {
                url: "https://api.example.com/a".into(),
                host: "api.example.com".into(),
                max: HTTP_DEFAULT,
                body: String::new(),
                content_type: POST_TYPE.into(),
            }
        );
        // Bez uprawnień: zmiana polecenia.
        assert_eq!(
            parse_action(
                none,
                &req(
                    "command-update",
                    json!({ "command": "licznik", "label": " Licznik\u{7}: 3 ", "hidden": false })
                )
            )
            .unwrap(),
            Action::CommandUpdate {
                command: "licznik".into(),
                label: Some("Licznik : 3".into()),
                hidden: Some(false),
            }
        );
        // Adres kontaktu sprawdzony jak w oknach (domena małymi literami).
        assert_eq!(
            parse_action(
                &[Permission::ContactsRead],
                &req(
                    "contact-get",
                    json!({ "account": 2, "jid": "Ola@Hejka.Test" })
                )
            )
            .unwrap(),
            Action::ContactGet {
                account: 2,
                jid: "Ola@hejka.test".into()
            }
        );
        // Stan jednego konta i stan kierowany.
        assert_eq!(
            parse_action(
                &[Permission::StatusWrite],
                &req(
                    "set-status",
                    json!({ "status": "busy", "account": 1, "to": "ola@hejka.test" })
                )
            )
            .unwrap(),
            Action::SetStatus {
                status: Some(Availability::Busy),
                description: None,
                account: Some(1),
                to: Some("ola@hejka.test".into()),
            }
        );
    }

    #[test]
    fn api3_account_actions() {
        let none: &[Permission] = &[];
        // Konta – uprawnienie status.read; wersja 3 protokołu przyjęta, 4 – nie.
        let mut list = req("accounts-list", json!({}));
        list["api"] = json!(3);
        assert!(
            parse_action(none, &list)
                .unwrap_err()
                .contains("status.read")
        );
        assert_eq!(
            parse_action(&[Permission::StatusRead], &list).unwrap(),
            Action::AccountsList
        );
        list["api"] = json!(4);
        assert!(parse_action(&[Permission::StatusRead], &list).is_err());
        // Prośba o uwagę – messages.send, adres kontaktu bez zasobu, numer konta wymagany.
        let att = req(
            "attention-send",
            json!({ "account": 1, "jid": "Ola@Hejka.Test" }),
        );
        assert!(
            parse_action(none, &att)
                .unwrap_err()
                .contains("messages.send")
        );
        assert_eq!(
            parse_action(&[Permission::MessagesSend], &att).unwrap(),
            Action::AttentionSend {
                account: 1,
                jid: "Ola@hejka.test".into()
            }
        );
        let all = &Permission::ALL;
        for bad in [
            req("attention-send", json!({ "jid": "ola@hejka.test" })),
            req("attention-send", json!({ "account": 1 })),
            req(
                "attention-send",
                json!({ "account": 1, "jid": "zły adres" }),
            ),
            req("attention-send", json!({ "account": -1, "jid": "a@b" })),
            req("attention-send", json!({ "account": 1, "jid": 5 })),
        ] {
            assert!(parse_action(all, &bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn api3_chat_window_actions() {
        let none: &[Permission] = &[];
        let info = req(
            "chat-info",
            json!({ "account": 1, "jid": "pokoj@muc.hejka.test", "text": " Zgłoszenie\u{7} #12 " }),
        );
        assert!(parse_action(none, &info).unwrap_err().contains("chat.info"));
        assert_eq!(
            parse_action(&[Permission::ChatInfo], &info).unwrap(),
            Action::ChatInfo {
                account: 1,
                jid: "pokoj@muc.hejka.test".into(),
                text: "Zgłoszenie  #12".into(),
            }
        );
        let badge = req(
            "tab-badge",
            json!({ "account": 1, "jid": "ola@hejka.test", "text": "3" }),
        );
        assert!(
            parse_action(none, &badge)
                .unwrap_err()
                .contains("tabs.write")
        );
        assert_eq!(
            parse_action(&[Permission::TabsWrite], &badge).unwrap(),
            Action::TabBadge {
                account: 1,
                jid: "ola@hejka.test".into(),
                badge: Some(Badge {
                    text: Some("3".into()),
                    icon: None
                }),
            }
        );
        // Bez tekstu i ikony – usunięcie znaczka.
        assert_eq!(
            parse_action(
                &[Permission::TabsWrite],
                &req(
                    "tab-badge",
                    json!({ "account": 1, "jid": "ola@hejka.test", "icon": null })
                )
            )
            .unwrap(),
            Action::TabBadge {
                account: 1,
                jid: "ola@hejka.test".into(),
                badge: None,
            }
        );
        let all = &Permission::ALL;
        for bad in [
            req("chat-info", json!({ "account": 1, "jid": "a@b" })),
            req(
                "chat-info",
                json!({ "account": 1, "jid": "a@b", "text": "  " }),
            ),
            req(
                "chat-info",
                json!({ "account": 1, "jid": "a@b", "text": "x".repeat(MAX_INFO + 1) }),
            ),
            req("chat-info", json!({ "jid": "a@b", "text": "x" })),
            req(
                "tab-badge",
                json!({ "account": 1, "jid": "a@b", "text": "123456789" }),
            ),
            req(
                "tab-badge",
                json!({ "account": 1, "jid": "a@b", "text": " " }),
            ),
            req(
                "tab-badge",
                json!({ "account": 1, "jid": "a@b", "icon": "../x.svg" }),
            ),
            req(
                "tab-badge",
                json!({ "account": 1, "jid": "a@b", "icon": 3 }),
            ),
            req("tab-badge", json!({ "account": 1, "text": "1" })),
        ] {
            assert!(parse_action(all, &bad).is_err(), "{bad}");
        }
        assert!(draft_ok("niewysłane"));
        assert!(!draft_ok("  \n "));
        assert!(!draft_ok(&"x".repeat(MAX_DRAFT + 1)));
    }

    #[test]
    fn api3_command_places_and_contact_badge() {
        let c = |account, jid: &str| ContactRef {
            account,
            jid: jid.into(),
        };
        // Miejsce `contacts`: adresy bez zasobu, bez powtórzeń, 1–100.
        assert_eq!(
            command_extra(
                Place::Contacts,
                Some(vec![
                    c(1, "ola@Hejka.test"),
                    c(1, "ola@hejka.test"),
                    c(2, "jan@x.pl")
                ]),
                None
            )
            .unwrap(),
            json!({ "contacts": [
                { "account": 1, "jid": "ola@hejka.test" },
                { "account": 2, "jid": "jan@x.pl" }
            ] })
        );
        assert_eq!(network_target("n", "N", "ola@n"), Ok(("contact", "ola")));
        assert_eq!(network_target("n", "N", "c2@rooms.n"), Ok(("room", "c2")));
        assert!(network_target("n", "N", "ola@x.pl").is_err());
        assert!(network_target("n", "N", "c2@rooms.x.pl").is_err());
        assert!(command_extra(Place::Contacts, None, None).is_err());
        assert!(command_extra(Place::Contacts, Some(vec![]), None).is_err());
        assert!(command_extra(Place::Contacts, Some(vec![c(1, "ola@x.pl/dom")]), None).is_err());
        let many: Vec<ContactRef> = (0..=MAX_COMMAND_CONTACTS)
            .map(|i| c(1, &format!("u{i}@x.pl")))
            .collect();
        assert!(command_extra(Place::Contacts, Some(many), None).is_err());
        // Miejsce `text`: tekst niepusty, bez znaków sterujących, przycięty.
        assert_eq!(
            command_extra(Place::Text, None, Some("a\nb\u{7}c".into())).unwrap(),
            json!({ "text": "a\nbc" })
        );
        assert!(command_extra(Place::Text, None, Some(" \n".into())).is_err());
        assert!(command_extra(Place::Text, None, None).is_err());
        let long =
            command_extra(Place::Text, None, Some("x".repeat(MAX_COMMAND_TEXT + 50))).unwrap();
        assert_eq!(
            long["text"].as_str().unwrap().chars().count(),
            MAX_COMMAND_TEXT
        );
        assert_eq!(
            command_extra(Place::Chat, None, Some("x".into())).unwrap(),
            json!({})
        );
        // Znaczek kontaktu: do 2 znaków albo ikona, `contacts.read`.
        let b = req(
            "contact-badge",
            json!({ "account": 1, "jid": "ola@hejka.test", "text": "★" }),
        );
        assert!(parse_action(&[], &b).unwrap_err().contains("contacts.read"));
        assert_eq!(
            parse_action(&[Permission::ContactsRead], &b).unwrap(),
            Action::ContactBadge {
                account: 1,
                jid: "ola@hejka.test".into(),
                badge: Some(Badge {
                    text: Some("★".into()),
                    icon: None
                }),
            }
        );
        let all = &Permission::ALL;
        for bad in [
            req(
                "contact-badge",
                json!({ "account": 1, "jid": "a@b", "text": "abc" }),
            ),
            req(
                "contact-badge",
                json!({ "account": 1, "jid": "a@b/zasób", "text": "a" }),
            ),
            req(
                "contact-badge",
                json!({ "account": 1, "jid": "a@b", "icon": "Zła" }),
            ),
            req("contact-badge", json!({ "jid": "a@b", "text": "a" })),
        ] {
            assert!(parse_action(all, &bad).is_err(), "{bad}");
        }
        // Limit znaczków jednej wtyczki; usunięcie zwalnia miejsce.
        let mut map = BadgeMap::new();
        let one = || {
            Some(Badge {
                text: Some("1".into()),
                icon: None,
            })
        };
        for i in 0..3 {
            put_badge(&mut map, "a", (1, format!("u{i}@x.pl")), one(), 3).unwrap();
        }
        assert!(put_badge(&mut map, "a", (1, "u9@x.pl".into()), one(), 3).is_err());
        put_badge(&mut map, "a", (1, "u0@x.pl".into()), one(), 3).unwrap();
        put_badge(&mut map, "b", (1, "u9@x.pl".into()), one(), 3).unwrap();
        put_badge(&mut map, "a", (1, "u0@x.pl".into()), None, 3).unwrap();
        put_badge(&mut map, "a", (1, "u9@x.pl".into()), one(), 3).unwrap();
        assert_eq!(map[&(1, "u9@x.pl".to_owned())].len(), 2);
    }

    #[test]
    fn api3_open_windows_and_pages() {
        let none: &[Permission] = &[];
        let open = |args: Value| parse_action(none, &req("open", args));
        assert_eq!(
            open(json!({ "window": "settings" })).unwrap(),
            Action::Open(OpenTarget::Settings)
        );
        assert_eq!(
            open(json!({ "window": "archive", "account": 1, "jid": "pokoj@muc.x/Ola" })).unwrap(),
            Action::Open(OpenTarget::Archive {
                account: 1,
                jid: "pokoj@muc.x/Ola".into()
            })
        );
        assert_eq!(
            open(json!({ "window": "add-contact", "jid": "ewa@x.pl" })).unwrap(),
            Action::Open(OpenTarget::AddContact {
                account: None,
                jid: "ewa@x.pl".into()
            })
        );
        // Rozmowa na wierzchu – jak otwarcie karty, z uprawnieniem tabs.write.
        let chat = req(
            "open",
            json!({ "window": "chat", "account": 1, "jid": "ola@x.pl" }),
        );
        assert!(
            parse_action(none, &chat)
                .unwrap_err()
                .contains("tabs.write")
        );
        assert!(parse_action(&[Permission::TabsWrite], &chat).is_ok());
        for bad in [
            json!({ "window": "console" }),
            json!({}),
            json!({ "window": "vcard", "account": 1 }),
            json!({ "window": "vcard", "account": 1, "jid": "a@b/zasób" }),
            json!({ "window": "archive", "jid": "a@b" }),
            json!({ "window": "add-contact", "jid": "zły" }),
        ] {
            assert!(open(bad.clone()).is_err(), "{bad}");
        }
        let url = |u: &str| parse_action(none, &req("open-url", json!({ "url": u })));
        assert_eq!(
            url(" https://hejka.example/a?b=1 ").unwrap(),
            Action::OpenUrl {
                url: "https://hejka.example/a?b=1".into()
            }
        );
        for bad in [
            "http://hejka.example/",
            "javascript:alert(1)",
            "https://",
            "https://a b",
            "file:///etc/passwd",
        ] {
            assert!(url(bad).is_err(), "{bad}");
        }
        // Strona – raz, najwyżej 5 s po kliknięciu polecenia.
        let dir = temp("gest");
        let p = Plugins::load(
            Library::new(dir.join("addons")),
            dir.join("plugins.json"),
            dir.join("m.json"),
            false,
        );
        let t = Instant::now();
        assert!(!p.take_gesture("a", t));
        p.gesture("a", t);
        assert!(p.take_gesture("a", t + Duration::from_secs(4)));
        assert!(!p.take_gesture("a", t + Duration::from_secs(4)));
        p.gesture("a", t);
        assert!(!p.take_gesture("a", t + Duration::from_secs(6)));
        p.gesture("a", t);
        assert!(!p.take_gesture("b", t));
    }

    #[test]
    fn connection_names_for_plugins() {
        assert_eq!(connection_name(&ConnState::Offline), "offline");
        assert_eq!(connection_name(&ConnState::Connecting), "connecting");
        assert_eq!(
            connection_name(&ConnState::Online {
                jid: "a@b/c".into()
            }),
            "online"
        );
        assert_eq!(
            connection_name(&ConnState::Retrying {
                reason: String::new(),
                seconds: 5
            }),
            "retrying"
        );
        assert_eq!(
            connection_name(&ConnState::AuthFailed {
                reason: String::new()
            }),
            "auth_failed"
        );
    }

    #[test]
    fn bad_api2_actions_are_rejected() {
        let all = &Permission::ALL;
        for bad in [
            req("contact-get", json!({ "jid": "ola@hejka.test" })),
            req("contact-get", json!({ "account": 1, "jid": "zły adres" })),
            req("contact-get", json!({ "account": 1 })),
            req(
                "contact-add",
                json!({ "account": 1, "jid": "a@b", "name": "x".repeat(300) }),
            ),
            req(
                "contact-block",
                json!({ "account": 1, "jid": "a@b", "block": "tak" }),
            ),
            req(
                "contact-tooltip",
                json!({ "account": 1, "jid": "a@b", "text": "x".repeat(MAX_TIP + 1) }),
            ),
            req("tab-open", json!({ "account": 1 })),
            req(
                "set-status",
                json!({ "status": "away", "to": "ola@hejka.test" }),
            ),
            req(
                "set-status",
                json!({ "status": "away", "account": 1, "to": "" }),
            ),
            req("command-update", json!({ "command": "../x", "label": "A" })),
            req("command-update", json!({ "command": "a" })),
            req("command-update", json!({ "command": "a", "label": "  " })),
            req("command-update", json!({ "command": "a", "hidden": 1 })),
            req("play-sound", json!({ "sound": "../../dzwiek.ogg" })),
            req("play-sound", json!({})),
            req("http-get", json!({ "url": "http://api.example.com/" })),
            req("http-get", json!({ "url": "https://127.0.0.1/" })),
            req("http-get", json!({ "url": "https://[::1]/" })),
            req(
                "http-get",
                json!({ "url": "https://user:pass@api.example.com/" }),
            ),
            req("http-get", json!({ "url": "file:///etc/passwd" })),
            req(
                "http-get",
                json!({ "url": "https://api.example.com/", "max": 0 }),
            ),
            req(
                "http-get",
                json!({ "url": "https://api.example.com/", "max": HTTP_MAX + 1 }),
            ),
            req("http-post", json!({ "url": "http://api.example.com/" })),
            req("filter-register", json!({ "phase": "receive" })),
            req("filter-register", json!({})),
            req(
                "http-post",
                json!({ "url": "https://api.example.com/", "body": 1 }),
            ),
            req(
                "http-post",
                json!({ "url": "https://api.example.com/", "body": "x".repeat(HTTP_POST_MAX + 1) }),
            ),
            req(
                "http-post",
                json!({ "url": "https://api.example.com/", "type": "text/plain\r\nCookie: a" }),
            ),
        ] {
            assert!(parse_action(all, &bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn http_request_action_is_checked() {
        let granted = &[Permission::Http];
        let url = "https://api.example.com/contents";
        assert_eq!(
            parse_action(
                granted,
                &req(
                    "http-request",
                    json!({ "url": url, "method": "PUT", "body": "{}", "max": 100,
                        "headers": { "Authorization": "Bearer t", "Content-Type": "application/json" } })
                )
            )
            .unwrap(),
            Action::HttpRequest {
                method: "PUT".into(),
                url: url.into(),
                host: "api.example.com".into(),
                max: 100,
                headers: vec![
                    ("Authorization".into(), "Bearer t".into()),
                    ("Content-Type".into(), "application/json".into()),
                ],
                body: "{}".into(),
            }
        );
        // Bez metody – GET bez treści.
        assert!(matches!(
            parse_action(granted, &req("http-request", json!({ "url": url }))).unwrap(),
            Action::HttpRequest { method, body, .. } if method == "GET" && body.is_empty()
        ));
        let secret = "tajny-token";
        for bad in [
            json!({ "url": "http://api.example.com/" }),
            json!({ "url": "https://127.0.0.1/" }),
            json!({ "url": url, "method": "TRACE" }),
            json!({ "url": url, "method": "delete" }),
            json!({ "url": url, "body": "x" }),
            json!({ "url": url, "method": "POST", "body": 1 }),
            json!({ "url": url, "method": "POST", "body": "x".repeat(HTTP_POST_MAX + 1) }),
            json!({ "url": url, "max": HTTP_MAX + 1 }),
            json!({ "url": url, "headers": "Accept: a" }),
            json!({ "url": url, "headers": { "Cookie": secret } }),
            json!({ "url": url, "headers": { "Host": secret } }),
            json!({ "url": url, "headers": { "X-Forwarded-For": secret } }),
            json!({ "url": url, "headers": { "Authorization": format!("{secret}\r\nCookie: a") } }),
            json!({ "url": url, "headers": { "Content-Type": secret } }),
            json!({ "url": url, "headers": { "Range": secret } }),
            json!({ "url": url, "headers": { "X-A": 1 } }),
        ] {
            let e = parse_action(granted, &req("http-request", bad.clone())).unwrap_err();
            assert!(!e.contains(secret), "{bad}: {e}");
        }
    }

    #[test]
    fn http_request_reply_has_any_status_and_listed_headers() {
        let r = hejka_xmpp::http::Response {
            status: 404,
            headers: vec![
                ("content-type".into(), "application/json".into()),
                ("set-cookie".into(), "a=b".into()),
                ("retry-after".into(), "5".into()),
            ],
            data: b"{\"status\":\"error-notFound\"}".to_vec(),
        };
        assert_eq!(
            http_reply(&r),
            json!({ "status": 404, "body": "{\"status\":\"error-notFound\"}",
                "headers": { "content-type": "application/json", "retry-after": "5" } })
        );
    }

    #[test]
    fn command_overrides_and_tips_live_with_the_plugin() {
        let dir = temp("ui");
        let p = Plugins::load(
            Library::new(dir.join("addons")),
            dir.join("plugins.json"),
            dir.join("m.json"),
            false,
        );
        p.edit("a", |r| r.enabled = true).unwrap();
        lock(&p.overrides).insert(
            ("a".into(), "licznik".into()),
            CommandOverride {
                label: Some("Licznik: 3".into()),
                hidden: false,
            },
        );
        p.set_tip(
            "a",
            1,
            "ola@hejka.test".into(),
            Some("Wiadomości: 3".into()),
        )
        .unwrap();
        p.set_tip(
            "b",
            1,
            "ola@hejka.test".into(),
            Some("od wyłączonej".into()),
        )
        .unwrap();
        // Tylko dopiski włączonych wtyczek.
        let tips = p.tips_for(1, "ola@hejka.test");
        assert_eq!(tips.len(), 1);
        assert_eq!(tips[0].text, "Wiadomości: 3");
        assert!(p.tips_for(2, "ola@hejka.test").is_empty());
        // Usunięcie dopisku i limit liczby dopisków jednej wtyczki.
        p.set_tip("a", 1, "ola@hejka.test".into(), None).unwrap();
        assert!(p.tips_for(1, "ola@hejka.test").is_empty());
        for i in 0..MAX_TIPS {
            p.set_tip("a", 1, format!("u{i}@x.pl"), Some("x".into()))
                .unwrap();
        }
        assert!(
            p.set_tip("a", 1, "nowy@x.pl".into(), Some("x".into()))
                .is_err()
        );
        assert!(
            p.set_tip("a", 1, "u0@x.pl".into(), Some("y".into()))
                .is_ok()
        );
        // Nowy start wtyczki – zmiany poleceń i dopiski znikają.
        assert!(p.clear_runtime_ui("a"));
        assert!(lock(&p.overrides).is_empty());
        assert!(p.tips_for(1, "u0@x.pl").is_empty());
        assert!(!p.clear_runtime_ui("a"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn message_filters_chain_answers_and_misses() {
        let dir = temp("filter");
        let p = Plugins::load(
            Library::new(dir.join("addons")),
            dir.join("plugins.json"),
            dir.join("m.json"),
            false,
        );
        for id in ["b", "a", "c"] {
            p.edit(id, |r| {
                r.enabled = true;
                r.granted = vec![Permission::MessagesFilter];
            })
            .unwrap();
        }
        // „c” bez uprawnienia (odebrane), „d” wyłączona – ich filtrów nie ma w łańcuchu.
        p.edit("c", |r| r.granted.clear()).unwrap();
        assert!(p.filter_chain(Phase::Send).is_empty());
        p.register_filter("b", Phase::Send);
        p.register_filter("a", Phase::Send);
        p.register_filter("a", Phase::Display);
        p.register_filter("c", Phase::Send);
        p.register_filter("d", Phase::Send);
        assert_eq!(p.filter_chain(Phase::Send), ["a", "b"]);
        assert_eq!(p.filter_chain(Phase::Display), ["a"]);
        // Odpowiedź tylko od wtyczki, do której poszło zapytanie, i tylko raz.
        let (n, rx) = p.filter_wait("a").unwrap();
        let reply = FilterReply {
            body: Some("x".into()),
            cancel: false,
        };
        assert!(!p.filter_answer("b", n, reply.clone()));
        assert!(p.filter_answer("a", n, reply.clone()));
        assert!(!p.filter_answer("a", n, reply.clone()));
        assert_eq!(rx.recv().unwrap(), reply);
        assert!(!p.filter_result("a", n, false));
        // Trzy spóźnienia z rzędu wyłączają filtr wtyczki; odpowiedź w czasie zeruje licznik.
        assert!(!p.filter_result("b", 0, true));
        assert!(!p.filter_result("b", 0, false));
        assert!(!p.filter_result("b", 0, true));
        assert!(!p.filter_result("b", 0, true));
        assert!(p.filter_result("b", 0, true));
        assert_eq!(p.filter_chain(Phase::Send), ["a"]);
        // Limit czekających.
        let waits: Vec<_> = (0..MAX_FILTER_WAITERS)
            .map(|_| p.filter_wait("a").unwrap())
            .collect();
        assert!(p.filter_wait("a").is_none());
        // Nowy start wtyczki – filtry i jej czekające zapytania znikają.
        p.clear_runtime_ui("a");
        assert!(p.filter_chain(Phase::Send).is_empty());
        assert!(lock(&p.filter_waiters).is_empty());
        assert!(waits[0].1.recv().is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn filter_reply_is_checked_like_typed_text() {
        let r = |body: Option<&str>, cancel| FilterReply {
            body: body.map(str::to_owned),
            cancel,
        };
        assert_eq!(
            apply_filter(Phase::Send, "a", &r(None, false)),
            Some("a".into())
        );
        assert_eq!(
            apply_filter(Phase::Send, "a", &r(Some("b\u{7}c"), false)),
            Some("bc".into())
        );
        assert_eq!(apply_filter(Phase::Send, "a", &r(None, true)), None);
        // Przed wyświetleniem nie da się zatrzymać wiadomości ani jej wyczyścić.
        assert_eq!(
            apply_filter(Phase::Display, "a", &r(Some("b"), true)),
            Some("b".into())
        );
        assert_eq!(
            apply_filter(Phase::Display, "a", &r(Some("  "), false)),
            Some("a".into())
        );
        let long = "x".repeat(contact::MAX_MESSAGE + 1);
        assert_eq!(
            apply_filter(Phase::Send, "a", &r(Some(&long), false)),
            Some("a".into())
        );
    }

    #[test]
    fn api3_status_filter_and_now_playing() {
        // Filtr opisu stanu – uprawnienie status.write, nie messages.filter.
        let reg = req("filter-register", json!({ "phase": "status" }));
        assert!(
            parse_action(&[Permission::MessagesFilter], &reg)
                .unwrap_err()
                .contains("status.write")
        );
        assert_eq!(
            parse_action(&[Permission::StatusWrite], &reg).unwrap(),
            Action::FilterRegister {
                phase: Phase::Status
            }
        );
        let r = |body: &str| FilterReply {
            body: Some(body.to_owned()),
            cancel: true,
        };
        // Pusty opis wolno, wiersze jak w oknie; za długi – opis bez zmian; zatrzymać się nie da.
        assert_eq!(
            apply_filter(Phase::Status, "a", &r("")),
            Some(String::new())
        );
        assert_eq!(
            apply_filter(Phase::Status, "a", &r("b\u{7}c")),
            Some("bc".into())
        );
        let long = "x".repeat(contact::MAX_STATUS + 1);
        assert_eq!(
            apply_filter(Phase::Status, "a", &r(&long)),
            Some("a".into())
        );

        // Słuchany utwór – uprawnienie tune; pusty – koniec słuchania.
        let tune = |args: Value| parse_action(&[Permission::Tune], &req("now-playing", args));
        assert!(
            parse_action(&[], &req("now-playing", json!({})))
                .unwrap_err()
                .contains("tune")
        );
        assert_eq!(tune(json!({})).unwrap(), Action::NowPlaying(None));
        assert_eq!(
            tune(
                json!({ "artist": " Kult\u{7} ", "title": "Arahja", "length": 240,
                         "uri": "https://x.pl/a" })
            )
            .unwrap(),
            Action::NowPlaying(Some(hejka_xmpp::Tune {
                artist: "Kult".into(),
                title: "Arahja".into(),
                source: String::new(),
                length: Some(240),
                uri: "https://x.pl/a".into(),
            }))
        );
        assert!(tune(json!({ "title": "a", "uri": "javascript:x" })).is_err());
        assert!(tune(json!({ "title": "a", "length": -1 })).is_err());
        assert!(tune(json!({ "title": "a", "length": 70000 })).is_err());
        assert!(tune(json!({ "title": 5 })).is_err());

        // Najwyżej jedna publikacja na 10 s.
        let now = Instant::now();
        let mut t = TuneState::default();
        assert_eq!(t.wait(now), Duration::ZERO);
        t.last = Some(now);
        assert_eq!(t.wait(now), TUNE_EVERY);
        assert_eq!(t.wait(now + Duration::from_secs(4)), Duration::from_secs(6));
        assert_eq!(t.wait(now + Duration::from_secs(30)), Duration::ZERO);
    }

    #[test]
    fn api3_news_sources_and_items() {
        let n = &[Permission::News];
        assert!(
            parse_action(
                &[],
                &req("news-source", json!({ "source": "rss", "name": "Kanał" }))
            )
            .unwrap_err()
            .contains("news")
        );
        assert_eq!(
            parse_action(
                n,
                &req(
                    "news-source",
                    json!({ "source": "rss", "name": " Kanał\u{7} " })
                )
            )
            .unwrap(),
            Action::NewsSource {
                source: "rss".into(),
                name: "Kanał".into(),
                icon: None
            }
        );
        for bad in [
            json!({ "source": "RSS", "name": "K" }),
            json!({ "source": "rss", "name": "  " }),
            json!({ "source": "", "name": "K" }),
        ] {
            assert!(
                parse_action(n, &req("news-source", bad.clone())).is_err(),
                "{bad}"
            );
        }
        let Action::NewsItem {
            title, time, url, ..
        } = parse_action(
            n,
            &req(
                "news-item",
                json!({ "source": "rss", "title": "Wersja 1.0", "time": 1_800_000_000,
                                      "url": "https://hejka.example/1" }),
            ),
        )
        .unwrap()
        else {
            panic!()
        };
        assert_eq!(
            (title.as_str(), time, url.as_str()),
            ("Wersja 1.0", Some(1_800_000_000), "https://hejka.example/1")
        );
        // Cel w programie – tylko od sesji wtyczki sieci (`ProtocolHost::news`), nie z argumentów.
        let Action::NewsItem { open, .. } = parse_action(
            n,
            &req(
                "news-item",
                json!({ "source": "rss", "title": "a", "room": "70",
                        "target": { "jid": "70@rooms.discord", "room": true } }),
            ),
        )
        .unwrap() else {
            panic!()
        };
        assert_eq!(open, None);
        // Klucz wpisu (od 0.9.14) – konto ustala sesja wtyczki sieci, nie argumenty.
        let Action::NewsItem { key, notify, .. } = parse_action(
            n,
            &req(
                "news-item",
                json!({ "source": "rss", "title": "a", "key": "1234:5678" }),
            ),
        )
        .unwrap() else {
            panic!()
        };
        assert_eq!((key.as_deref(), notify), (Some("1234:5678"), None));
        for bad in [
            json!({ "source": "rss", "title": "a", "key": "" }),
            json!({ "source": "rss", "title": "a", "key": "a b" }),
            json!({ "source": "rss", "title": "a", "key": 5 }),
            json!({ "source": "rss", "title": "" }),
            json!({ "source": "rss", "title": "a", "url": "http://x.pl" }),
            json!({ "source": "rss", "title": "a", "url": "javascript:alert(1)" }),
            json!({ "source": "rss", "title": "a", "time": -5 }),
        ] {
            assert!(
                parse_action(n, &req("news-item", bad.clone())).is_err(),
                "{bad}"
            );
        }
        // Wyłączone źródła z pliku – tylko poprawne, bez powtórzeń, do limitu.
        let mut st: Store = serde_json::from_value(json!({ "plugins": { "kanal": {
            "news_off": ["rss", "rss", "ZŁE", "a", "b", "c", "d", "e", "f", "g", "h"] } } }))
        .unwrap();
        st.sanitize();
        assert_eq!(st.plugins["kanal"].news_off.len(), MAX_NEWS_SOURCES);
        assert!(!st.plugins["kanal"].news_off.contains(&"ZŁE".to_owned()));
    }

    #[test]
    fn api3_hooks_between_plugins() {
        let none: &[Permission] = &[];
        assert_eq!(
            parse_action(
                none,
                &req("hook-register", json!({ "name": "gra/ruch-1.0" }))
            )
            .unwrap(),
            Action::HookRegister {
                name: "gra/ruch-1.0".into()
            }
        );
        for bad in ["", "a b", "zażółć", &"x".repeat(MAX_HOOK_NAME + 1)] {
            assert!(
                parse_action(none, &req("hook-register", json!({ "name": bad }))).is_err(),
                "{bad}"
            );
        }
        assert_eq!(
            parse_action(
                none,
                &req("hook-send", json!({ "name": "a", "data": { "n": 1 } }))
            )
            .unwrap(),
            Action::HookSend {
                name: "a".into(),
                data: json!({ "n": 1 })
            }
        );
        let big = "x".repeat(MAX_VALUE);
        assert!(
            parse_action(none, &req("hook-send", json!({ "name": "a", "data": big }))).is_err()
        );
        // Kolejność rejestracji, bez nadawcy i bez powtórzeń; limit na wtyczkę.
        let mut h = Vec::new();
        add_hook(&mut h, "b", "gra").unwrap();
        add_hook(&mut h, "a", "gra").unwrap();
        add_hook(&mut h, "c", "inne").unwrap();
        add_hook(&mut h, "b", "gra").unwrap();
        assert_eq!(hook_recipients(&h, "c", "gra"), ["b", "a"]);
        assert_eq!(hook_recipients(&h, "b", "gra"), ["a"]);
        assert!(hook_recipients(&h, "a", "brak").is_empty());
        for i in 1..MAX_HOOKS {
            add_hook(&mut h, "a", &format!("n{i}")).unwrap();
        }
        assert!(
            add_hook(&mut h, "a", "jeszcze")
                .unwrap_err()
                .contains("zaczepów")
        );
    }

    #[test]
    fn api3_xmpp_actions() {
        let x = &[Permission::Xmpp];
        let el =
            json!({ "name": "puk", "ns": "urn:hejka:przyklad:puk:0", "attrs": { "ile": "2" } });
        // Bez uprawnienia xmpp – odmowa.
        assert!(
            parse_action(
                &[],
                &req(
                    "xmpp-iq",
                    json!({ "account": 1, "to": "ola@x.pl/Dom", "type": "get", "payload": el })
                )
            )
            .unwrap_err()
            .contains("xmpp")
        );
        let Action::XmppIq {
            to, set, payload, ..
        } = parse_action(
            x,
            &req(
                "xmpp-iq",
                json!({ "account": 1, "to": " Ola@X.pl/Dom ", "type": "set", "payload": el }),
            ),
        )
        .unwrap()
        else {
            panic!()
        };
        assert_eq!((to.as_str(), set), ("Ola@x.pl/Dom", true));
        assert_eq!(payload.attrs["ile"], "2");
        // Adres serwera albo usługi też wolno.
        assert!(
            parse_action(
                x,
                &req(
                    "xmpp-iq",
                    json!({ "account": 1, "to": "x.pl", "type": "get", "payload": el })
                )
            )
            .is_ok()
        );
        for (args, why) in [
            (
                json!({ "account": 1, "to": "ola@x.pl", "type": "result", "payload": el }),
                "type",
            ),
            (
                json!({ "account": 1, "to": "a b@x.pl", "type": "get", "payload": el }),
                "to",
            ),
            (
                json!({ "account": 1, "to": "ola@x.pl", "type": "get" }),
                "payload",
            ),
            (
                json!({ "account": 1, "to": "ola@x.pl", "type": "get", "payload": "<iq/>" }),
                "payload",
            ),
            (
                json!({ "account": 1, "to": "ola@x.pl", "type": "get",
                     "payload": { "name": "query", "ns": "jabber:iq:roster" } }),
                "programu",
            ),
            (
                json!({ "account": 1, "to": "ola@x.pl", "type": "get",
                     "payload": { "name": "q", "ns": "urn:a:b", "id": "x" } }),
                "payload",
            ),
        ] {
            let e = parse_action(x, &req("xmpp-iq", args.clone())).unwrap_err();
            assert!(e.contains(why), "{args}: {e}");
        }
        let Action::XmppMessage { chat, body, .. } = parse_action(
            x,
            &req(
                "xmpp-message",
                json!({ "account": 1, "to": "ola@x.pl", "payload": el, "body": "a\u{7}b" }),
            ),
        )
        .unwrap() else {
            panic!()
        };
        assert_eq!((chat, body.as_str()), (true, "ab"));
        assert!(
            parse_action(
                x,
                &req(
                    "xmpp-message",
                    json!({ "account": 1, "to": "ola@x.pl", "payload": el, "type": "headline" })
                )
            )
            .is_err()
        );
        assert_eq!(
            parse_action(
                x,
                &req("xmpp-iq-reply", json!({ "request": 5, "error": true }))
            )
            .unwrap(),
            Action::XmppIqReply {
                request: 5,
                payload: None,
                error: true
            }
        );
        assert!(parse_action(x, &req("xmpp-iq-reply", json!({ "request": -1 }))).is_err());
    }

    #[test]
    fn vcard_waiters_get_the_card_and_are_limited() {
        let dir = temp("vcard");
        let p = Plugins::load(
            Library::new(dir.join("addons")),
            dir.join("plugins.json"),
            dir.join("m.json"),
            false,
        );
        let rx = p.wait_vcard(1, "ola@hejka.test").unwrap();
        let card = hejka_core::vcard::VCard {
            full_name: "Ola".into(),
            ..Default::default()
        };
        p.vcard_arrived(1, "ola@hejka.test", &card);
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(1)).unwrap().full_name,
            "Ola"
        );
        let _keep: Vec<_> = (0..MAX_VCARD_WAITERS)
            .map(|i| p.wait_vcard(1, &format!("u{i}@x.pl")).unwrap())
            .collect();
        assert!(p.wait_vcard(1, "nowy@x.pl").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rate_limit() {
        let t = Instant::now();
        let mut b = Bucket::new(t);
        let ok = (0..30).filter(|_| b.take(t)).count();
        assert_eq!(ok, BURST as usize);
        assert!(!b.take(t));
        // Po sekundzie – kolejne akcje (PER_SECOND na sekundę).
        let later = t + Duration::from_secs(1);
        let ok = (0..30).filter(|_| b.take(later)).count();
        assert_eq!(ok, PER_SECOND as usize);
    }

    #[test]
    fn storage_limits() {
        let mut data = BTreeMap::new();
        storage_set(&mut data, "a".into(), Some("1".into())).unwrap();
        assert_eq!(data.get("a").map(String::as_str), Some("1"));
        storage_set(&mut data, "a".into(), None).unwrap();
        assert!(data.is_empty());
        for i in 0..4 {
            storage_set(&mut data, format!("k{i}"), Some("x".repeat(MAX_VALUE - 10))).unwrap();
        }
        assert!(storage_set(&mut data, "k9".into(), Some("x".repeat(100))).is_err());
        assert!(!data.contains_key("k9"));
    }

    #[test]
    fn store_from_disk_is_sanitized() {
        let mut s: Store = serde_json::from_str(
            r#"{"plugins":{"../zla":{"enabled":true},"dobra":{"enabled":true,
            "granted":["notify","notify"],"data":{"zly klucz":"x","ok":"y"},"values":{"../a":1}}}}"#,
        )
        .unwrap();
        s.sanitize();
        assert_eq!(s.plugins.len(), 1);
        let r = &s.plugins["dobra"];
        assert_eq!(r.granted, vec![Permission::Notify]);
        assert_eq!(r.data.len(), 1);
        assert!(r.values.is_empty());
        // Nieznane uprawnienie w pliku – plik nieczytelny (odłożony na bok przy wczytaniu).
        assert!(
            serde_json::from_str::<Store>(r#"{"plugins":{"a":{"granted":["root"]}}}"#).is_err()
        );
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hejka-plugins-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn safe_mode_from_marker_and_argument() {
        let dir = temp("safe");
        let lib = Library::new(dir.join("addons"));
        let path = dir.join("plugins.json");
        let marker = dir.join("plugins-start.json");
        std::fs::write(
            &path,
            r#"{"plugins":{"petla":{"enabled":true},"wylaczona":{"enabled":false}}}"#,
        )
        .unwrap();
        // Bez znacznika – zwykły start.
        let p = Plugins::load(lib.clone(), path.clone(), marker.clone(), false);
        assert!(!p.safe_mode());
        assert_eq!(p.recipients(None, None), vec!["petla".to_owned()]);
        // Znacznik po przerwanym starcie: podejrzane tylko włączone wtyczki.
        std::fs::write(&marker, r#"{"starting":["petla","wylaczona"]}"#).unwrap();
        let p = Plugins::load(lib.clone(), path.clone(), marker.clone(), false);
        match lock(&p.safe).clone() {
            Some(Safe::Crash { suspects }) => {
                assert_eq!(suspects.len(), 1);
                assert_eq!(suspects[0].id, "petla");
            }
            other => panic!("{other:?}"),
        }
        assert!(p.recipients(None, None).is_empty());
        assert!(marker.exists());
        // Argument wymusza tryb awaryjny.
        let _ = std::fs::remove_file(&marker);
        let p = Plugins::load(lib, path, marker, true);
        assert_eq!(*lock(&p.safe), Some(Safe::Argument));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_store_is_quarantined() {
        let dir = temp("corrupt");
        let path = dir.join("plugins.json");
        std::fs::write(&path, b"{").unwrap();
        let p = Plugins::load(
            Library::new(dir.join("addons")),
            path.clone(),
            dir.join("m.json"),
            false,
        );
        assert!(lock(&p.store).plugins.is_empty());
        // Uszkodzony plik odłożony, nowy zapis możliwy.
        p.edit("a", |r| r.enabled = true).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("\"a\""));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn command_roles_need_a_matching_own_role() {
        use hejka_core::room::Affiliation;
        let admins = ["owner".to_owned(), "admin".to_owned()];
        assert!(role_allows(&[], None));
        assert!(role_allows(&admins, Some(Affiliation::Admin)));
        assert!(!role_allows(&admins, Some(Affiliation::Member)));
        assert!(!role_allows(&admins, Some(Affiliation::None)));
        assert!(!role_allows(&admins, None), "poza konferencją");
    }

    #[test]
    fn trace_commands_check_their_input() {
        assert!(plugin_trace_read("../zle".into(), 0).is_err());
        assert!(plugin_trace_clear(String::new()).is_err());
        assert!(plugin_console("../zle".into(), "log".into(), "x".into()).is_err());
        assert!(plugin_console("test-konsola".into(), "zly".into(), "x".into()).is_err());
        let (level, data) =
            console_entry("error", &format!("a\nb{}", "x".repeat(MAX_CONSOLE * 2))).unwrap();
        assert_eq!(level, "error");
        assert_eq!(data[0], "a");
        assert_eq!(data[1].as_str().unwrap().len(), MAX_CONSOLE - 2);
        // Bez włączonego podglądu wpis konsoli przepada.
        plugin_console("test-konsola".into(), "log".into(), "x".into()).unwrap();
        let v = plugin_trace_read("test-konsola".into(), 0).unwrap();
        assert!(!v.on && v.entries.is_empty());
    }
}
