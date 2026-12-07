//! Wtyczki (`"kind": "plugin"`): skrypt JavaScript, uprawnienia, polecenia i pola ustawień
//! opisane w `addon.json`. Opis i skrypt pochodzą z paczki, więc przechodzą walidację z limitami;
//! okna rysują polecenia i pola same (tylko tekst), wtyczka nie dostarcza HTML.
//!
//! Format dla autorów – `docs/WTYCZKI.md`. Wykonanie (Web Worker okna listy) i sprawdzanie akcji
//! są w aplikacji (`app/src/plugins.rs`); ten moduł nie zależy od sposobu wykonania, żeby ten
//! sam opis posłużył później wykonawcy WASM.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Error, Files, Manifest, clean_text, is_valid_id, zip::clean_path};

/// Wersja API wtyczek (zdarzenia, akcje, wiadomości), którą program rozumie.
pub const API: u32 = 1;
/// Największy skrypt wtyczki.
pub const MAX_SCRIPT: usize = 512 * 1024;
/// Najwięcej poleceń i pól ustawień jednej wtyczki.
pub const MAX_COMMANDS: usize = 16;
pub const MAX_FIELDS: usize = 32;
/// Najdłuższa wartość tekstowego pola ustawień (znaki).
pub const MAX_TEXT_VALUE: usize = 2000;

/// Uprawnienie wtyczki. Każda akcja i każde zdarzenie z treścią wymaga swojego uprawnienia,
/// zadeklarowanego w opisie i zatwierdzonego przy instalacji.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Permission {
    /// Zdarzenia `message-in` i `message-out` (treść rozmów).
    #[serde(rename = "messages.read")]
    MessagesRead,
    /// Akcja `send-message`.
    #[serde(rename = "messages.send")]
    MessagesSend,
    /// Zdarzenie `contact-status` (stany i opisy kontaktów).
    #[serde(rename = "contacts.read")]
    ContactsRead,
    /// Zdarzenia `own-status` i `account-connected`.
    #[serde(rename = "status.read")]
    StatusRead,
    /// Akcja `set-status`.
    #[serde(rename = "status.write")]
    StatusWrite,
    /// Akcja `notify` (dymek, na Androidzie powiadomienie systemu).
    #[serde(rename = "notify")]
    Notify,
    /// Akcja `insert-text` (tekst do pola wpisywania rozmowy; nie wysyła).
    #[serde(rename = "chat.insert")]
    ChatInsert,
    /// Akcje `storage-get` i `storage-set` (własne dane wtyczki).
    #[serde(rename = "storage")]
    Storage,
}

impl Permission {
    pub const ALL: [Permission; 8] = [
        Permission::MessagesRead,
        Permission::MessagesSend,
        Permission::ContactsRead,
        Permission::StatusRead,
        Permission::StatusWrite,
        Permission::Notify,
        Permission::ChatInsert,
        Permission::Storage,
    ];

    /// Nazwa w opisie (`addon.json`).
    pub fn id(self) -> &'static str {
        match self {
            Permission::MessagesRead => "messages.read",
            Permission::MessagesSend => "messages.send",
            Permission::ContactsRead => "contacts.read",
            Permission::StatusRead => "status.read",
            Permission::StatusWrite => "status.write",
            Permission::Notify => "notify",
            Permission::ChatInsert => "chat.insert",
            Permission::Storage => "storage",
        }
    }

    /// Opis dla użytkownika (instalator, menedżer wtyczek).
    pub fn label(self) -> &'static str {
        match self {
            Permission::MessagesRead => "Czytanie wiadomości przychodzących i wysyłanych",
            Permission::MessagesSend => "Wysyłanie wiadomości w twoim imieniu",
            Permission::ContactsRead => "Stany i opisy kontaktów",
            Permission::StatusRead => "Twój stan i połączenia kont",
            Permission::StatusWrite => "Zmiana twojego stanu i opisu",
            Permission::Notify => "Pokazywanie powiadomień",
            Permission::ChatInsert => "Wpisywanie tekstu w pole rozmowy",
            Permission::Storage => "Zapisywanie własnych danych",
        }
    }
}

/// Miejsce polecenia wtyczki w oknach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// Menu Program → Wtyczki.
    Program,
    /// Menu kontaktu na liście.
    Contact,
    /// Przycisk na pasku narzędzi okna rozmów.
    Chat,
}

/// Polecenie wtyczki (pozycja menu albo przycisk). Kliknięcie daje wtyczce zdarzenie `command`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Command {
    pub id: String,
    pub label: String,
    pub place: Place,
}

/// Rodzaj pola ustawień.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldType {
    Text,
    Bool,
    Number,
}

/// Pole ustawień wtyczki – program rysuje je na stronie wtyczki w oknie „Dodatki”.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Field {
    pub id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: FieldType,
    pub default: Value,
    /// Tekst: najdłuższa wartość (znaki); liczba: zakres.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
}

impl Field {
    /// Wartość pola po sprawdzeniu (z okna ustawień albo z pliku); `None` – nie pasuje do pola.
    pub fn check(&self, v: &Value) -> Option<Value> {
        match self.kind {
            FieldType::Bool => v.as_bool().map(Value::Bool),
            FieldType::Number => {
                let n = v.as_i64()?;
                let lo = self.min.unwrap_or(i64::from(i32::MIN));
                let hi = self.max.unwrap_or(i64::from(i32::MAX));
                (lo..=hi).contains(&n).then_some(Value::from(n))
            }
            FieldType::Text => {
                let s = v.as_str()?;
                let max = self.max.unwrap_or(200) as usize;
                if s.chars().count() > max {
                    return None;
                }
                Some(Value::String(
                    s.chars()
                        .filter(|c| !c.is_control() || *c == '\n')
                        .collect(),
                ))
            }
        }
    }
}

/// Część opisu wtyczki po walidacji.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Plugin {
    pub api: u32,
    pub script: String,
    pub permissions: Vec<Permission>,
    pub commands: Vec<Command>,
    pub settings: Vec<Field>,
}

impl Plugin {
    /// Pole ustawień o identyfikatorze.
    pub fn field(&self, id: &str) -> Option<&Field> {
        self.settings.iter().find(|f| f.id == id)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPlugin {
    api: u32,
    script: String,
    #[serde(default)]
    permissions: Vec<String>,
    #[serde(default)]
    commands: Vec<RawCommand>,
    #[serde(default)]
    settings: Vec<RawField>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCommand {
    id: String,
    label: String,
    place: Place,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawField {
    id: String,
    label: String,
    #[serde(rename = "type")]
    kind: FieldType,
    #[serde(default)]
    default: Option<Value>,
    #[serde(default)]
    min: Option<i64>,
    #[serde(default)]
    max: Option<i64>,
}

fn bad(m: impl Into<String>) -> Error {
    Error::Package(m.into())
}

fn label(raw: &str, what: &str) -> Result<String, Error> {
    let l = clean_text(raw, 64, false);
    if l.is_empty() {
        return Err(bad(format!("{what}: brak nazwy")));
    }
    Ok(l)
}

fn field(raw: RawField) -> Result<Field, Error> {
    if !is_valid_id(&raw.id) {
        return Err(bad(format!(
            "pole ustawień „{}”: zły identyfikator",
            raw.id
        )));
    }
    let label = label(&raw.label, &format!("pole ustawień „{}”", raw.id))?;
    let (min, max) = match raw.kind {
        FieldType::Bool => (None, None),
        FieldType::Text => {
            let max = raw.max.unwrap_or(200);
            if !(1..=MAX_TEXT_VALUE as i64).contains(&max) || raw.min.is_some() {
                return Err(bad(format!(
                    "pole „{}”: długość tekstu 1–{MAX_TEXT_VALUE}, bez „min”",
                    raw.id
                )));
            }
            (None, Some(max))
        }
        FieldType::Number => {
            let lo = raw.min.unwrap_or(0);
            let hi = raw.max.unwrap_or(1_000_000);
            let range = i64::from(i32::MIN)..=i64::from(i32::MAX);
            if lo > hi || !range.contains(&lo) || !range.contains(&hi) {
                return Err(bad(format!("pole „{}”: zły zakres liczby", raw.id)));
            }
            (Some(lo), Some(hi))
        }
    };
    let mut f = Field {
        id: raw.id,
        label,
        kind: raw.kind,
        default: Value::Null,
        min,
        max,
    };
    let default = raw.default.unwrap_or(match f.kind {
        FieldType::Bool => Value::Bool(false),
        FieldType::Text => Value::String(String::new()),
        FieldType::Number => Value::from(f.min.unwrap_or(0)),
    });
    f.default = f.check(&default).ok_or_else(|| {
        bad(format!(
            "pole „{}”: wartość domyślna nie pasuje do pola",
            f.id
        ))
    })?;
    Ok(f)
}

/// Sprawdza opis wtyczki i wczytuje jej skrypt (UTF-8, do [`MAX_SCRIPT`]).
pub(crate) fn load(m: &Manifest, files: &dyn Files) -> Result<(Plugin, String), Error> {
    let section = m
        .section("plugin")
        .ok_or_else(|| bad("brak części „plugin” w opisie"))?;
    let raw: RawPlugin =
        serde_json::from_value(section.clone()).map_err(|e| bad(format!("plugin: {e}")))?;
    if raw.api != API {
        return Err(bad(format!(
            "wtyczka wymaga API w wersji {}, program zna wersję {API}",
            raw.api
        )));
    }
    let script = clean_path(&raw.script)
        .filter(|p| p.to_ascii_lowercase().ends_with(".js"))
        .ok_or_else(|| bad("skrypt wtyczki musi być plikiem .js w paczce"))?;
    let mut permissions = Vec::new();
    for p in &raw.permissions {
        let perm = Permission::ALL
            .into_iter()
            .find(|x| x.id() == p)
            .ok_or_else(|| bad(format!("nieznane uprawnienie „{p}”")))?;
        if !permissions.contains(&perm) {
            permissions.push(perm);
        }
    }
    permissions.sort();
    if raw.commands.len() > MAX_COMMANDS {
        return Err(bad(format!("najwięcej {MAX_COMMANDS} poleceń")));
    }
    let mut commands: Vec<Command> = Vec::new();
    for c in raw.commands {
        if !is_valid_id(&c.id) || commands.iter().any(|x| x.id == c.id) {
            return Err(bad(format!(
                "polecenie „{}”: zły albo powtórzony identyfikator",
                c.id
            )));
        }
        commands.push(Command {
            label: label(&c.label, &format!("polecenie „{}”", c.id))?,
            id: c.id,
            place: c.place,
        });
    }
    if raw.settings.len() > MAX_FIELDS {
        return Err(bad(format!("najwięcej {MAX_FIELDS} pól ustawień")));
    }
    let mut settings: Vec<Field> = Vec::new();
    for f in raw.settings {
        let f = field(f)?;
        if settings.iter().any(|x| x.id == f.id) {
            return Err(bad(format!("pole ustawień „{}” powtórzone", f.id)));
        }
        settings.push(f);
    }
    let bytes = files.read(&script, MAX_SCRIPT).ok_or_else(|| {
        bad(format!(
            "brak skryptu {script} albo jest większy niż 512 KiB"
        ))
    })?;
    let source =
        String::from_utf8(bytes).map_err(|_| bad(format!("skrypt {script} nie jest w UTF-8")))?;
    if source.contains('\0') {
        return Err(bad(format!("skrypt {script} zawiera znak NUL")));
    }
    Ok((
        Plugin {
            api: raw.api,
            script,
            permissions,
            commands,
            settings,
        },
        source,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct Mem(BTreeMap<String, Vec<u8>>);
    impl Files for Mem {
        fn read(&self, path: &str, max: usize) -> Option<Vec<u8>> {
            self.0
                .get(&clean_path(path)?)
                .filter(|d| d.len() <= max)
                .cloned()
        }
    }

    fn manifest(plugin: &str) -> Manifest {
        Manifest::parse(
            format!(r#"{{"format":1,"kind":"plugin","id":"p","name":"P","plugin":{plugin}}}"#)
                .as_bytes(),
        )
        .unwrap()
    }

    fn files(script: &[u8]) -> Mem {
        Mem(BTreeMap::from([("plugin.js".to_owned(), script.to_vec())]))
    }

    #[test]
    fn valid_plugin() {
        let m = manifest(
            r#"{"api":1,"script":"plugin.js","permissions":["notify","messages.read","notify"],
            "commands":[{"id":"pokaz","label":" Pokaż ","place":"program"}],
            "settings":[{"id":"tekst","label":"Tekst","type":"text","default":"Hej","max":10},
                        {"id":"ile","label":"Ile","type":"number","min":1,"max":5,"default":2},
                        {"id":"wl","label":"Włącz","type":"bool"}]}"#,
        );
        let (p, src) = load(&m, &files(b"hejka.on('start', () => {});")).unwrap();
        assert_eq!(
            p.permissions,
            vec![Permission::MessagesRead, Permission::Notify]
        );
        assert_eq!(p.commands[0].label, "Pokaż");
        assert!(src.starts_with("hejka.on"));
        let ile = p.field("ile").unwrap();
        assert_eq!(ile.check(&Value::from(5)), Some(Value::from(5)));
        assert_eq!(ile.check(&Value::from(6)), None);
        assert_eq!(ile.check(&Value::from("2")), None);
        let tekst = p.field("tekst").unwrap();
        assert_eq!(
            tekst.check(&Value::from("a\u{7}b")),
            Some(Value::from("ab"))
        );
        assert_eq!(tekst.check(&Value::from("x".repeat(11))), None);
        assert_eq!(p.field("wl").unwrap().default, Value::Bool(false));
    }

    #[test]
    fn broken_plugins_are_rejected() {
        let ok_files = files(b"1;");
        for (plugin, why) in [
            (r#"{"api":2,"script":"plugin.js"}"#, "API"),
            (r#"{"api":1,"script":"../plugin.js"}"#, "skrypt"),
            (r#"{"api":1,"script":"plugin.txt"}"#, "skrypt"),
            (r#"{"api":1,"script":"brak.js"}"#, "brak"),
            (
                r#"{"api":1,"script":"plugin.js","permissions":["network"]}"#,
                "nieznane",
            ),
            (
                r#"{"api":1,"script":"plugin.js","html":"<b>"}"#,
                "unknown field",
            ),
            (
                r#"{"api":1,"script":"plugin.js","commands":[{"id":"a","label":"A","place":"okno"}]}"#,
                "okno",
            ),
            (
                r#"{"api":1,"script":"plugin.js","commands":[{"id":"a","label":"A","place":"chat"},{"id":"a","label":"B","place":"chat"}]}"#,
                "powtórzony",
            ),
            (
                r#"{"api":1,"script":"plugin.js","settings":[{"id":"n","label":"N","type":"number","min":5,"max":1}]}"#,
                "zakres",
            ),
            (
                r#"{"api":1,"script":"plugin.js","settings":[{"id":"t","label":"T","type":"text","default":7}]}"#,
                "domyślna",
            ),
        ] {
            let e = load(&manifest(plugin), &ok_files).unwrap_err().to_string();
            assert!(e.contains(why), "{plugin}: {e}");
        }
        let m = manifest(r#"{"api":1,"script":"plugin.js"}"#);
        assert!(load(&m, &files(b"\xff\xfe")).is_err());
        assert!(load(&m, &files(b"a\0b")).is_err());
        assert!(load(&m, &files(&vec![b' '; MAX_SCRIPT + 1])).is_err());
        let none = Manifest::parse(br#"{"format":1,"kind":"plugin","id":"p","name":"P"}"#).unwrap();
        assert!(load(&none, &ok_files).is_err());
    }
}
