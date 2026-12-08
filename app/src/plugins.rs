//! Host wtyczek (etap 8; wzór zachowania – host wtyczek programu-wzoru, `frmFix`). Format
//! wtyczki – `docs/WTYCZKI.md`, opis w `addon.json` sprawdza `hejka_theme::plugin`.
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

use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use hejka_core::contact::{self, Availability};
use hejka_core::settings::is_valid_addon_id;
use hejka_core::store::{self, StoreError};
use hejka_theme::plugin::{API, Permission, Place, Plugin, Protocol};
use hejka_theme::{AddonInfo, Kind, Library};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::net::{Net, lock};
use crate::state::AppState;

/// Argument uruchomienia: start bez wtyczek (tryb awaryjny).
pub const SAFE_MODE_ARG: &str = "--bez-wtyczek";
/// Największa akcja wtyczki (JSON) i najdłuższy tekst w akcji.
pub const MAX_ACTION_BYTES: usize = 16 * 1024;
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
}

/// Wtyczki w programie.
pub struct Plugins {
    lib: Library,
    path: PathBuf,
    marker_path: PathBuf,
    store: Mutex<Store>,
    /// `plugins.json` nieczytelny (błąd systemu plików) – nie zapisujemy na ślepo.
    locked: bool,
    safe: Mutex<Option<Safe>>,
    runtime: Mutex<BTreeMap<String, Runtime>>,
    buckets: Mutex<HashMap<String, Bucket>>,
    marker: Mutex<Marker>,
}

impl Plugins {
    /// Wczytuje stan; `safe_arg` – uruchomienie z `--bez-wtyczek`.
    pub fn load(lib: Library, path: PathBuf, marker_path: PathBuf, safe_arg: bool) -> Self {
        let (mut store, locked, mut notice) = match store::load_or_default::<Store>(&path) {
            Ok(l) => (
                l.value,
                false,
                l.quarantined.map(|p| {
                    format!(
                        "Plik wtyczek był uszkodzony – odłożono go jako {}",
                        p.display()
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
        }
    }

    fn save(&self, store: &Store) -> Result<(), String> {
        if self.locked {
            return Err("Plik wtyczek jest nieczytelny – zmiany nie zostaną zapisane".into());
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

    /// Po instalacji: uprawnienia zadeklarowane zatwierdzone, `enable` – włączona.
    pub fn installed(&self, info: &AddonInfo, enable: bool) -> Result<(), String> {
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
        let mut store = lock(&self.store);
        let mut next = store.clone();
        next.plugins.remove(id);
        self.save(&next)?;
        *store = next;
        lock(&self.runtime).remove(id);
        Ok(())
    }

    /// Wtyczki protokołowe: (identyfikator, włączona, opis sieci). Uszkodzone – pomijane.
    pub fn protocols(&self) -> Vec<(String, bool, Protocol)> {
        let store = lock(&self.store);
        self.lib
            .list(Kind::Plugin)
            .into_iter()
            .filter(|i| i.protocol.is_some() && i.error.is_none())
            .filter_map(|i| {
                let (_, p, _) = self.lib.plugin(&i.id).ok()?;
                let enabled = store.plugins.get(&i.id).is_some_and(|r| r.enabled);
                Some((i.id, enabled, p.protocol?))
            })
            .collect()
    }

    /// Ikony stanów sieci wtyczki jako adresy `data:` (stan → adres); uszkodzone – brak ikon.
    pub fn protocol_icons(&self, id: &str) -> BTreeMap<String, String> {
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

    /// Dane do uruchomienia sesji konta sieci z wtyczki (sprawdzone przy każdym połączeniu).
    pub fn protocol_start(&self, id: &str) -> Result<ProtocolStart, String> {
        if self.safe_mode() {
            return Err("Program działa bez wtyczek (tryb awaryjny)".into());
        }
        let r = self
            .record(id)
            .filter(|r| r.enabled)
            .ok_or("Wtyczka tej sieci jest wyłączona albo nie jest zainstalowana")?;
        let (m, p, module) = self.lib.plugin_module(id).map_err(|e| e.to_string())?;
        let settings = Self::values(&p, &r);
        let protocol = p.protocol.ok_or("To nie jest wtyczka protokołowa")?;
        Ok(ProtocolStart {
            protocol,
            granted: r.granted,
            version: m.version,
            module,
            settings,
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

/// Akcja wtyczki po sprawdzeniu.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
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
}

impl Action {
    /// Uprawnienie wymagane przez akcję (`log` – żadne).
    pub fn permission(&self) -> Option<Permission> {
        Some(match self {
            Action::SendMessage { .. } => Permission::MessagesSend,
            Action::Notify { .. } => Permission::Notify,
            Action::SetStatus { .. } => Permission::StatusWrite,
            Action::InsertText { .. } => Permission::ChatInsert,
            Action::StorageGet { .. } | Action::StorageSet { .. } => Permission::Storage,
            Action::Log { .. } => return None,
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

/// Sprawdza akcję wtyczki: wersja API, rozmiar, nazwa, argumenty i uprawnienie.
pub fn parse_action(granted: &[Permission], request: &Value) -> Result<Action, String> {
    let size = serde_json::to_vec(request)
        .map(|v| v.len())
        .unwrap_or(usize::MAX);
    if size > MAX_ACTION_BYTES {
        return Err(format!(
            "akcja jest za duża (najwięcej {} KiB)",
            MAX_ACTION_BYTES / 1024
        ));
    }
    let req: Request =
        serde_json::from_value(request.clone()).map_err(|e| format!("zła akcja: {e}"))?;
    if req.api != API {
        return Err(format!(
            "nieobsługiwana wersja API {} (program zna wersję {API})",
            req.api
        ));
    }
    let a = &req.args;
    if !(a.is_object() || a.is_null()) {
        return Err("argumenty akcji muszą być obiektem".into());
    }
    let action = match req.name.as_str() {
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
            Action::SetStatus {
                status,
                description,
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
        return Err(format!(
            "brak uprawnienia „{}” ({})",
            p.id(),
            p.label().to_lowercase()
        ));
    }
    Ok(action)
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
    let recipients = plugins.recipients(perm, except);
    if recipients.is_empty() {
        return;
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

fn changed(app: &AppHandle) {
    let _ = app.emit("plugins-changed", ());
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
        let context = if granted.contains(&Permission::StatusRead) {
            json!({ "own": { "status": own.0, "description": own.1 } })
        } else {
            json!({})
        };
        out.push(StartPlugin {
            sig: format!("{}|{:?}|{:x}", m.version, granted, h.finish()),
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
        return Err("Nieprawidłowy identyfikator wtyczki".into());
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
        let why = if state == RunState::Hung {
            "przestała odpowiadać"
        } else {
            "wysyłała za dużo wiadomości"
        };
        let text = format!("Wtyczka „{name}” {why} i została wyłączona.");
        plugins.edit(&id, |r| {
            r.enabled = false;
            r.error = text.clone();
        })?;
        let _ = app.emit("notice", &text);
        changed(&app);
    }
    if state == RunState::Error && !message.is_empty() {
        eprintln!("Hejka IM: wtyczka {id}: {message}");
    }
    lock(&plugins.runtime).insert(id, Runtime { state, message });
    let _ = app.emit("plugins-state", ());
    Ok(())
}

/// Akcja wtyczki – sprawdzana tu, na granicy, i dopiero wtedy wykonywana.
#[tauri::command]
pub async fn plugin_action(app: AppHandle, id: String, request: Value) -> Result<Value, String> {
    if !is_valid_addon_id(&id) {
        return Err("Nieprawidłowy identyfikator wtyczki".into());
    }
    let plugins = app.state::<Plugins>();
    if plugins.safe_mode() {
        return Err("Tryb awaryjny – wtyczki są wyłączone".into());
    }
    let record = plugins
        .record(&id)
        .filter(|r| r.enabled)
        .ok_or("Wtyczka nie jest włączona")?;
    if !lock(&plugins.buckets)
        .entry(id.clone())
        .or_insert_with(|| Bucket::new(Instant::now()))
        .take(Instant::now())
    {
        return Err("Za dużo akcji naraz – spróbuj za chwilę".into());
    }
    let action = parse_action(&record.granted, &request)?;
    execute(&app, &id, action).await
}

async fn execute(app: &AppHandle, id: &str, action: Action) -> Result<Value, String> {
    let plugins = app.state::<Plugins>();
    match action {
        Action::SendMessage { account, to, body } => {
            let account = match account {
                Some(a) => a,
                None => {
                    crate::links::first_online(app)
                        .ok_or("Żadne konto nie jest połączone")?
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
            let text = if title.trim().is_empty() {
                text
            } else {
                format!("{title}\n{text}")
            };
            crate::services::popup(app, &format!("Wtyczka „{name}”"), &text, None);
            Ok(Value::Null)
        }
        Action::SetStatus {
            status,
            description,
        } => {
            let own = app.state::<Net>().model().own.clone();
            crate::net::presence_set(
                app.clone(),
                status.unwrap_or(own.0),
                description.unwrap_or(own.1),
            );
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
        Action::Log { text } => {
            eprintln!("Hejka IM: wtyczka {id}: {text}");
            let mut rt = lock(&plugins.runtime);
            if let Some(r) = rt.get_mut(id) {
                r.message = text;
            }
            Ok(Value::Null)
        }
    }
}

/// Polecenie wtyczki kliknięte w menu albo na pasku okna rozmów.
#[tauri::command]
pub fn plugin_command(
    app: AppHandle,
    id: String,
    command: String,
    account: Option<u32>,
    jid: Option<String>,
) -> Result<(), String> {
    if !is_valid_addon_id(&id) || !is_valid_addon_id(&command) {
        return Err("Nieprawidłowe polecenie wtyczki".into());
    }
    let plugins = app.state::<Plugins>();
    if plugins.safe_mode() || !plugins.record(&id).is_some_and(|r| r.enabled) {
        return Err("Wtyczka nie jest włączona".into());
    }
    let (_, p, _) = plugins.lib.plugin(&id).map_err(|e| e.to_string())?;
    let cmd = p
        .commands
        .iter()
        .find(|c| c.id == command)
        .ok_or("Wtyczka nie ma takiego polecenia")?;
    let jid = match (cmd.place, jid) {
        (Place::Program, _) => None,
        (_, Some(j)) => Some(crate::net::bare_jid(&j)?),
        (_, None) => return Err("Brak kontaktu dla polecenia".into()),
    };
    let account = if jid.is_some() {
        let a = account.ok_or("Brak konta dla polecenia")?;
        crate::net::account_id(&app.state::<AppState>(), a)?;
        Some(a)
    } else {
        None
    };
    let _ = app.emit_to(
        "main",
        "plugin-event",
        EventPayload {
            plugins: vec![id],
            name: "command",
            data: json!({ "command": command, "account": account, "jid": jid }),
        },
    );
    Ok(())
}

/// Polecenie wtyczki w oknach.
#[derive(Serialize)]
pub struct UiCommand {
    plugin: String,
    plugin_name: String,
    id: String,
    label: String,
    place: Place,
}

/// Polecenia włączonych wtyczek (menu Program, menu kontaktu, pasek okna rozmów).
#[tauri::command]
pub fn plugin_ui(plugins: State<'_, Plugins>) -> Vec<UiCommand> {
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
            out.extend(p.commands.into_iter().map(|c| UiCommand {
                plugin: id.clone(),
                plugin_name: m.name.clone(),
                id: c.id,
                label: c.label,
                place: c.place,
            }));
        }
    }
    out
}

#[derive(Serialize)]
pub struct PermissionView {
    id: &'static str,
    label: &'static str,
    granted: bool,
}

/// Wtyczka w menedżerze (okno „Dodatki” → Wtyczki).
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
}

#[derive(Serialize)]
pub struct PluginsView {
    safe: Option<Safe>,
    plugins: Vec<PluginView>,
}

#[tauri::command]
pub fn plugin_list(plugins: State<'_, Plugins>) -> PluginsView {
    let store = lock(&plugins.store).clone();
    let runtime = lock(&plugins.runtime).clone();
    let list = plugins
        .lib
        .list(Kind::Plugin)
        .into_iter()
        .map(|info| {
            let r = store.plugins.get(&info.id).cloned().unwrap_or_default();
            let loaded = plugins.lib.plugin(&info.id).ok();
            let (commands, fields, values) = match &loaded {
                Some((_, p, _)) => (
                    p.commands.clone(),
                    p.settings.clone(),
                    Plugins::values(p, &r),
                ),
                None => Default::default(),
            };
            let rt = runtime.get(&info.id);
            PluginView {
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
                disabled_reason: r.error.clone(),
                info,
            }
        })
        .collect();
    PluginsView {
        safe: lock(&plugins.safe).clone(),
        plugins: list,
    }
}

fn check_installed(plugins: &Plugins, id: &str) -> Result<Plugin, String> {
    if !is_valid_addon_id(id) {
        return Err("Nieprawidłowy identyfikator wtyczki".into());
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
        return Err("Nieprawidłowy identyfikator wtyczki".into());
    }
    plugins.edit(&id, |r| {
        r.enabled = enabled;
        r.error.clear();
    })?;
    if !enabled {
        lock(&plugins.runtime).remove(&id);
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
                format!(
                    "Wtyczka nie deklaruje uprawnienia „{}”",
                    contact::clean_text(g, 40)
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
        let f = p
            .field(k)
            .ok_or_else(|| format!("Wtyczka nie ma pola „{}”", contact::clean_text(k, 40)))?;
        let v = f
            .check(v)
            .ok_or_else(|| format!("Nieprawidłowa wartość pola „{}”", f.label))?;
        clean.insert(k.clone(), v);
    }
    let r = plugins.edit(&id, |r| {
        r.values.extend(clean);
        r.clone()
    })?;
    if r.enabled && !plugins.safe_mode() {
        let _ = app.emit_to(
            "main",
            "plugin-event",
            EventPayload {
                plugins: vec![id],
                name: "settings",
                data: Value::Object(Plugins::values(&p, &r)),
            },
        );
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
        _ => return Err("Nie ma problemu do rozwiązania".into()),
    };
    for s in &suspects {
        match choice {
            FixChoice::Disable => plugins.edit(&s.id, |r| {
                r.enabled = false;
                r.error = "Wyłączona po nieudanym uruchomieniu programu.".into();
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
    use std::time::Duration;

    fn req(name: &str, args: Value) -> Value {
        json!({ "api": 1, "name": name, "args": args })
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

    #[test]
    fn bad_actions_are_rejected() {
        let all = &Permission::ALL;
        for bad in [
            json!({ "api": 2, "name": "log", "args": { "text": "x" } }),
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
}
