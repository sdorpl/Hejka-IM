//! Podgląd ruchu wtyczki dla jej twórcy: zdarzenia programu, akcje wtyczki, jej konsola i zmiany stanu. Domyślnie
//! wyłączony, włączany osobno dla wtyczki na stronie dodatku. Tylko w pamięci – bez zapisu na dysk i standardowego
//! wyjścia. Hasła, tokeny, treść połączeń i pól okien zastępuje ich długość ([`redact`]).

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::contact::clean_text;

/// Wpisy pamiętane dla jednej wtyczki; starsze wypadają.
pub const MAX_ENTRIES: usize = 500;
/// Wtyczki podglądane naraz (zabezpieczenie pamięci).
pub const MAX_PLUGINS: usize = 16;
/// Bajty danych jednego wpisu (JSON); dłuższe są ucinane.
const MAX_DATA: usize = 8 * 1024;
/// Znaki jednego napisu w danych; dłuższe (np. obrazki w base64) zastępuje początek i długość.
const MAX_STRING: usize = 400;
/// Pozycje jednej listy albo obiektu w danych.
const MAX_ITEMS: usize = 50;
/// Zagnieżdżenie danych.
const MAX_DEPTH: usize = 12;
/// Znaki nazwy i błędu.
const MAX_NAME: usize = 64;
const MAX_ERROR: usize = 500;

/// Rodzaj wpisu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Program → wtyczka.
    Event,
    /// Wtyczka → program.
    Action,
    /// `console.*` i pełne błędy wtyczki JS.
    Console,
    /// Zmiana stanu wtyczki.
    State,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// Numer wpisu – rośnie w całym programie (klucz listy w oknie).
    pub id: u64,
    /// Milisekundy od 1970.
    pub time: i64,
    pub kind: Kind,
    pub name: String,
    /// Dane w JSON po [`redact`].
    pub data: String,
    /// Czas obsługi: zdarzenia przez moduł WASM albo akcji przez program.
    pub took_us: Option<u64>,
    pub error: Option<String>,
}

#[derive(Default)]
struct Trace {
    next: u64,
    plugins: BTreeMap<String, Plugin>,
}

#[derive(Default)]
struct Plugin {
    on: bool,
    list: VecDeque<Entry>,
}

static TRACE: LazyLock<Mutex<Trace>> = LazyLock::new(Mutex::default);
/// Czy podgląd ma jakakolwiek wtyczka – bez niego droga wiadomości kosztuje jeden odczyt.
static ANY: AtomicBool = AtomicBool::new(false);

fn trace() -> MutexGuard<'static, Trace> {
    TRACE.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Trace {
    fn set(&mut self, plugin: &str, on: bool) -> bool {
        if let Some(p) = self.plugins.get_mut(plugin) {
            p.on = on;
        } else if on {
            if self.plugins.len() >= MAX_PLUGINS {
                return false;
            }
            self.plugins.insert(
                plugin.to_owned(),
                Plugin {
                    on: true,
                    ..Plugin::default()
                },
            );
        }
        ANY.store(self.plugins.values().any(|p| p.on), Ordering::Relaxed);
        true
    }

    fn push(&mut self, plugin: &str, mut entry: Entry) {
        let Some(p) = self.plugins.get_mut(plugin).filter(|p| p.on) else {
            return;
        };
        self.next += 1;
        entry.id = self.next;
        if p.list.len() >= MAX_ENTRIES {
            p.list.pop_front();
        }
        p.list.push_back(entry);
    }
}

/// Włącza albo wyłącza podgląd wtyczki; zebrane wpisy zostają. `false` – za dużo podglądanych wtyczek.
pub fn set(plugin: &str, on: bool) -> bool {
    trace().set(plugin, on)
}

pub fn is_on(plugin: &str) -> bool {
    ANY.load(Ordering::Relaxed) && trace().plugins.get(plugin).is_some_and(|p| p.on)
}

/// Dopisuje wpis, gdy podgląd wtyczki jest włączony; bez niego nie robi nic (także kopii danych).
pub fn push(
    plugin: &str,
    kind: Kind,
    name: &str,
    data: &Value,
    took: Option<Duration>,
    error: Option<&str>,
) {
    if !is_on(plugin) {
        return;
    }
    let mut text = redact(name, data).to_string();
    if text.len() > MAX_DATA {
        let end = (0..=MAX_DATA)
            .rev()
            .find(|&i| text.is_char_boundary(i))
            .unwrap_or(0);
        text.truncate(end);
        text.push('…');
    }
    let entry = Entry {
        id: 0,
        time: chrono::Utc::now().timestamp_millis(),
        kind,
        name: clean_text(name, MAX_NAME),
        data: text,
        took_us: took.map(|t| u64::try_from(t.as_micros()).unwrap_or(u64::MAX)),
        error: error.map(|e| clean_text(e, MAX_ERROR)),
    };
    trace().push(plugin, entry);
}

/// Wpisy nowsze niż `after` (0 – wszystkie), od najstarszego.
pub fn entries(plugin: &str, after: u64) -> Vec<Entry> {
    trace()
        .plugins
        .get(plugin)
        .map(|p| p.list.iter().filter(|e| e.id > after).cloned().collect())
        .unwrap_or_default()
}

pub fn clear(plugin: &str) {
    if let Some(p) = trace().plugins.get_mut(plugin) {
        p.list.clear();
    }
}

/// Usunięta wtyczka: wpisy i włączony podgląd znikają.
pub fn forget(plugin: &str) {
    let mut t = trace();
    t.plugins.remove(plugin);
    ANY.store(t.plugins.values().any(|p| p.on), Ordering::Relaxed);
}

/// Pole poufne niezależnie od zdarzenia.
fn secret_key(key: &str) -> bool {
    let k = key.to_lowercase();
    [
        "pass",
        "haslo",
        "hasło",
        "secret",
        "token",
        "cookie",
        "auth",
        "credential",
        "entropy",
        "private",
        "headers",
        "login",
    ]
    .iter()
    .any(|s| k.contains(s))
        || k.ends_with("_key")
        || k == "pin"
        || k == "code"
        || k == "sdp"
}

/// Zdarzenia i akcje, w których wtyczka przesyła surowe dane, magazyn albo to, co wpisał użytkownik: zostają
/// tylko pola sterujące, reszta to długości.
fn opaque(name: &str) -> bool {
    [
        "socket-",
        "ws-",
        "http-",
        "udp-",
        "tcp-",
        "storage",
        "store",
        "keypair",
        "random",
        "dialog-reply",
        "view-event",
        "account-",
        "settings",
        "start",
        "message-encrypted",
    ]
    .iter()
    .any(|p| name.starts_with(p))
}

/// Pola, które w [`opaque`] zostają widoczne. `result` i `code` – tylko gdy nie są samym napisem (treść z magazynu,
/// kod logowania), `key` – tylko nazwa pozycji magazynu, nie np. klucz API.
fn control_field(name: &str, key: &str, value: &Value) -> bool {
    match key {
        "request" | "socket" | "id" | "ok" | "status" | "error" | "host" | "port" | "tls"
        | "method" | "type" | "api" | "name" | "version" | "platform" | "language" | "view"
        | "action" | "button" | "max" | "part" | "last" | "size" | "reason" | "args"
        | "account" | "window" | "permissions" => true,
        "url" => value.is_string(),
        "result" => value.is_object(),
        "code" => value.is_number(),
        "key" => name.starts_with("stor"),
        _ => false,
    }
}

fn hidden(v: &Value) -> Value {
    match v {
        Value::Null | Value::Bool(_) => v.clone(),
        Value::String(s) => json!(format!("«ukryte: {} znaków»", s.chars().count())),
        Value::Number(_) => json!("«ukryte: liczba»"),
        Value::Array(a) => json!(format!("«ukryte: {} pozycji»", a.len())),
        Value::Object(o) => json!(format!("«ukryte: {} pól»", o.len())),
    }
}

/// Adres bez zapytania, fragmentu i danych logowania (bywają w nich tokeny).
fn bare_url(s: &str) -> Option<String> {
    let (scheme, rest) = s.split_once("://")?;
    if !matches!(scheme, "http" | "https" | "ws" | "wss") {
        return None;
    }
    let end = rest.find(['?', '#']).unwrap_or(rest.len());
    let (base, cut) = (&rest[..end], end < rest.len());
    let host_end = base.find('/').unwrap_or(base.len());
    let from = base[..host_end].rfind('@').map_or(0, |i| i + 1);
    Some(format!(
        "{scheme}://{}{}",
        &base[from..],
        if cut { "?…" } else { "" }
    ))
}

/// Kopia danych do pokazania: bez haseł, tokenów i treści połączeń, z uciętymi długimi napisami i listami.
pub fn redact(name: &str, data: &Value) -> Value {
    // Ustawienia wtyczki: nazwy pól wybiera jej autor, więc wszystkie wartości są ukryte.
    if name == "settings" {
        return match data {
            Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), hidden(v))).collect(),
            v => hidden(v),
        };
    }
    clean(name, data, opaque(name), 0)
}

fn clean(name: &str, v: &Value, opaque: bool, depth: usize) -> Value {
    if depth > MAX_DEPTH {
        return hidden(v);
    }
    match v {
        Value::String(s) => {
            let s = bare_url(s).unwrap_or_else(|| s.clone());
            let n = s.chars().count();
            if n > MAX_STRING {
                let head: String = s.chars().take(80).collect();
                json!(format!("{head}… «{n} znaków»"))
            } else {
                json!(s)
            }
        }
        Value::Array(a) => {
            let mut out: Vec<Value> = a
                .iter()
                .take(MAX_ITEMS)
                .map(|x| clean(name, x, opaque, depth + 1))
                .collect();
            if a.len() > MAX_ITEMS {
                out.push(json!(format!("… «{} pozycji»", a.len())));
            }
            Value::Array(out)
        }
        Value::Object(o) => {
            // Pole okna z maskowaną treścią (`password: true`) – jego wartość też jest hasłem.
            let masked = o.get("password").and_then(Value::as_bool) == Some(true);
            let mut out = Map::new();
            for (k, x) in o.iter().take(MAX_ITEMS) {
                let flag = x.is_boolean() || x.is_null();
                let control = opaque && control_field(name, k, x);
                let hide = !flag && !control && (opaque || secret_key(k) || masked && k == "value");
                out.insert(
                    k.clone(),
                    if hide {
                        hidden(x)
                    } else {
                        clean(name, x, opaque, depth + 1)
                    },
                );
            }
            if o.len() > MAX_ITEMS {
                out.insert("…".into(), json!(format!("«{} pól»", o.len())));
            }
            Value::Object(out)
        }
        _ => v.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(name: &str, v: Value) -> String {
        redact(name, &v).to_string()
    }

    #[test]
    fn secrets_and_raw_traffic_are_hidden() {
        for (name, v) in [
            ("connect", json!({ "login": "TAJNE", "password": "TAJNE" })),
            (
                "anything",
                json!({ "a": [{ "accessToken": "TAJNE" }], "Authorization": ["TAJNE"] }),
            ),
            ("socket-data", json!({ "socket": 1, "data": "TAJNE" })),
            ("ws-message", json!({ "socket": 1, "text": "TAJNE" })),
            (
                "http-request",
                json!({ "url": "https://u:TAJNE@x.pl/a?t=TAJNE#TAJNE", "body": "TAJNE", "headers": { "X": "TAJNE" } }),
            ),
            (
                "http-get",
                json!({ "args": { "url": "https://x.pl/?k=TAJNE" }, "result": "TAJNE" }),
            ),
            (
                "storage-get",
                json!({ "args": { "key": "k" }, "result": { "value": "TAJNE" } }),
            ),
            ("storage-set", json!({ "key": "k", "value": "TAJNE" })),
            (
                "dialog-reply",
                json!({ "button": "ok", "values": { "x": "TAJNE" } }),
            ),
            (
                "view-open",
                json!({ "blocks": [{ "type": "text", "password": true, "value": "TAJNE" }] }),
            ),
            (
                "settings",
                json!({ "klucz": "TAJNE", "key": "TAJNE", "name": "TAJNE" }),
            ),
            (
                "account-save",
                json!({ "login": "TAJNE", "password": "TAJNE", "code": "TAJNE" }),
            ),
            (
                "start",
                json!({ "settings": { "a": "TAJNE" }, "storage": { "a": "TAJNE" } }),
            ),
        ] {
            let s = shown(name, v);
            assert!(!s.contains("TAJNE"), "{name}: {s}");
        }
        let s = shown(
            "http-request",
            json!({ "url": "https://x.pl/a?t=1", "method": "GET", "request": 7 }),
        );
        assert!(
            s.contains("https://x.pl/a?…") && s.contains("GET") && s.contains('7'),
            "{s}"
        );
        assert!(shown("message-in", json!({ "body": "cześć" })).contains("cześć"));
    }

    #[test]
    fn plain_results_of_opaque_actions_are_hidden() {
        for name in ["storage-get", "http-get", "random-get"] {
            let s = shown(name, json!({ "args": {}, "result": "TAJNE" }));
            assert!(!s.contains("TAJNE"), "{name}: {s}");
        }
    }

    #[test]
    fn long_data_is_shortened() {
        let s = shown(
            "vcard",
            json!({ "photo": "ą".repeat(5000), "l": vec![1; 500] }),
        );
        assert!(
            s.len() < 1000 && s.contains("5000 znaków") && s.contains("500 pozycji"),
            "{s}"
        );
        // Ucięcie całego wpisu nie trafia w środek znaku.
        let id = "test-podglad-dlugi";
        set(id, true);
        for pad in ["", "x"] {
            let v = json!([pad, vec!["ą".repeat(390); 40]]);
            push(id, Kind::Event, "e", &v, None, None);
        }
        let list = entries(id, 0);
        forget(id);
        assert_eq!(list.len(), 2);
        assert!(
            list.iter()
                .all(|e| e.data.ends_with('…') && e.data.len() <= MAX_DATA + 3)
        );
        let mut deep = json!("TAJNE");
        for _ in 0..40 {
            deep = json!([deep]);
        }
        assert!(!shown("x", deep).contains("TAJNE"));
    }

    #[test]
    fn records_only_when_switched_on() {
        let id = "test-podglad-a";
        let add = |i: usize| push(id, Kind::Event, "e", &json!({ "i": i }), None, None);
        add(0);
        assert!(entries(id, 0).is_empty());
        assert!(set(id, true) && is_on(id) && !is_on("test-podglad-b"));
        for i in 0..MAX_ENTRIES + 3 {
            add(i);
        }
        let list = entries(id, 0);
        assert_eq!(list.len(), MAX_ENTRIES);
        assert_eq!(list[0].data, r#"{"i":3}"#);
        let last = list.last().unwrap().id;
        assert!(entries(id, last).is_empty());
        assert_eq!(entries(id, last - 2).len(), 2);
        set(id, false);
        add(1);
        assert_eq!(
            entries(id, 0).len(),
            MAX_ENTRIES,
            "wpisy zostają po wyłączeniu"
        );
        clear(id);
        assert!(entries(id, 0).is_empty());
        push(
            id,
            Kind::Action,
            "a",
            &json!("ą".repeat(300)),
            Some(Duration::from_millis(2)),
            Some("zły\nargument"),
        );
        assert!(entries(id, 0).is_empty());
        forget(id);
        assert!(!is_on(id));
    }

    #[test]
    fn number_of_traced_plugins_is_limited() {
        let mut t = Trace::default();
        for i in 0..MAX_PLUGINS {
            assert!(t.set(&format!("w{i}"), true));
        }
        assert!(!t.set("nadmiar", true));
        assert!(t.set("nadmiar", false));
        assert_eq!(t.plugins.len(), MAX_PLUGINS);
    }
}
