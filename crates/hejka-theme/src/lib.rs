//! Hejka IM – dodatki: skórki (zmienne CSS i arkusz), zestawy emotikon, zestawy dźwięków,
//! wtyczki (skrypt z uprawnieniami, `Hejka-IM-SDK/Hejka-IM-SDK/docs/WTYCZKI.md`) oraz paczki dodatków `.hjk` (archiwum ZIP z opisem `addon.json`). Format jest opisany
//! dla autorów w `docs/DODATKI.md`.
//!
//! Wszystko, co przychodzi z paczki albo z katalogu dodatków, jest obce: opis, ścieżki,
//! arkusze, obrazki i dźwięki przechodzą walidację z limitami, a do okien trafiają tylko
//! dane już sprawdzone (obrazki i dźwięki jako adresy `data:`, bez dostępu do sieci).

pub mod bundled;
pub mod contract;
pub mod emoticons;
pub mod icons;
pub mod lang;
pub mod library;
pub mod plugin;
pub mod plugin_css;
pub mod plugin_ui;
pub mod recolor;
pub mod skin;
pub mod skin_options;
pub mod sounds;
pub mod splash;
pub mod template;
pub mod zip;

use hejka_core::{tr, tr_mark};
use std::fmt;

use serde::{Deserialize, Serialize};

pub use library::{AddonInfo, Library};

/// Nazwa pliku z opisem dodatku w paczce i w katalogu dodatku.
pub const MANIFEST: &str = "addon.json";
/// Rozszerzenie paczki dodatku.
pub const PACKAGE_EXT: &str = "hjk";
/// Największa paczka (plik `.hjk`).
pub const MAX_PACKAGE_BYTES: usize = 32 * 1024 * 1024;
/// Największy opis dodatku.
pub const MAX_MANIFEST_BYTES: usize = 256 * 1024;
/// Wersja formatu opisu, którą program rozumie.
pub const FORMAT: u32 = 1;

/// Błąd dodatku – komunikat dla użytkownika (po polsku).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Paczka albo dodatek jest niepoprawny.
    Package(String),
    /// Błąd zapisu lub odczytu dysku.
    Io(String),
    /// Nie ma takiego dodatku.
    NotFound,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Package(m) => f.write_str(&tr!("Nieprawidłowy dodatek: {reason}", reason = m)),
            Error::Io(m) => f.write_str(&tr!("Błąd zapisu dodatku: {reason}", reason = m)),
            Error::NotFound => f.write_str(&tr!("Nie ma takiego dodatku")),
        }
    }
}

impl std::error::Error for Error {}

impl From<Error> for String {
    fn from(e: Error) -> String {
        e.to_string()
    }
}

/// Rodzaj dodatku; wyznacza katalog w `addons/` i część opisu, którą dodatek musi mieć.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Skin,
    Emoticons,
    Sounds,
    Plugin,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Skin, Kind::Emoticons, Kind::Sounds, Kind::Plugin];

    /// Katalog dodatków tego rodzaju w `addons/`.
    pub fn dir(self) -> &'static str {
        match self {
            Kind::Skin => "skins",
            Kind::Emoticons => "emoticons",
            Kind::Sounds => "sounds",
            Kind::Plugin => "plugins",
        }
    }

    /// Nazwa dla użytkownika.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Skin => tr_mark!("Skórka"),
            Kind::Emoticons => tr_mark!("Emotikony"),
            Kind::Sounds => tr_mark!("Dźwięki"),
            Kind::Plugin => tr_mark!("Wtyczka"),
        }
    }

    /// Czy rodzaj ma dodatek wbudowany („standard”) – wtyczki go nie mają.
    pub fn has_builtin(self) -> bool {
        self != Kind::Plugin
    }
}

/// Opis dodatku (`addon.json`) po walidacji. Część zależna od rodzaju zostaje surowa
/// i sprawdzają ją moduły [`skin`], [`emoticons`], [`sounds`], [`plugin`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Manifest {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub license: String,
    #[serde(skip)]
    pub(crate) body: serde_json::Value,
}

#[derive(Deserialize)]
struct RawManifest {
    format: u32,
    kind: Kind,
    id: String,
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    license: String,
}

/// Najdłuższy identyfikator dodatku.
pub const MAX_ID: usize = 64;

/// Identyfikator dodatku (nazwa katalogu): małe litery ASCII, cyfry, `-`, `_`; zaczyna się
/// literą lub cyfrą.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// Tekst z opisu: bez znaków sterujących (poza nowym wierszem w opisie), przycięty.
pub(crate) fn clean_text(s: &str, max: usize, multiline: bool) -> String {
    let t: String = s
        .chars()
        .filter(|c| !c.is_control() || (multiline && *c == '\n'))
        .take(max)
        .collect();
    t.trim().to_owned()
}

impl Manifest {
    /// Opis z bajtów `addon.json`.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err(Error::Package(tr!("{file} jest za duży", file = MANIFEST)));
        }
        let body: serde_json::Value = serde_json::from_slice(bytes)
            .map_err(|e| Error::Package(format!("{MANIFEST}: {e}")))?;
        let raw: RawManifest = serde_json::from_value(body.clone())
            .map_err(|e| Error::Package(format!("{MANIFEST}: {e}")))?;
        if raw.format != FORMAT {
            return Err(Error::Package(tr!(
                "nieznana wersja formatu {format} (program zna wersję {known})",
                format = raw.format,
                known = FORMAT
            )));
        }
        if !is_valid_id(&raw.id) {
            return Err(Error::Package(tr!(
                "identyfikator może mieć tylko małe litery, cyfry, „-” i „_” (do 64 znaków)"
            )));
        }
        let name = clean_text(&raw.name, 64, false);
        if name.is_empty() {
            return Err(Error::Package(tr!("brak nazwy dodatku")));
        }
        Ok(Self {
            kind: raw.kind,
            id: raw.id,
            name,
            version: clean_text(&raw.version, 32, false),
            author: clean_text(&raw.author, 128, false),
            description: clean_text(&raw.description, 1024, true),
            license: clean_text(&raw.license, 64, false),
            body,
        })
    }

    /// Część opisu zależna od rodzaju (`skin`, `emoticons`, `sounds`, `plugin`).
    pub(crate) fn section(&self, name: &str) -> Option<&serde_json::Value> {
        self.body.get(name)
    }
}

/// Typ MIME pliku według rozszerzenia – tylko typy, które dodatek może zawierać.
pub(crate) fn mime(path: &str) -> Option<&'static str> {
    let ext = path.rsplit('.').next()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "gif" => "image/gif",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "ogg" | "oga" => "audio/ogg",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        _ => return None,
    })
}

/// Adres `data:` z treścią w Base64 (także obrazki programu: awatary, podglądy).
pub fn data_uri(mime: &str, data: &[u8]) -> String {
    use base64::Engine;
    format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(data)
    )
}

/// Dostęp do plików dodatku – z paczki w pamięci albo z katalogu na dysku. Zwraca `None`
/// dla ścieżki niedozwolonej, brakującego pliku albo pliku ponad `max` bajtów.
pub(crate) trait Files {
    fn read(&self, path: &str, max: usize) -> Option<Vec<u8>>;

    /// Czy plik (do `max` bajtów) zaczyna się od `head` – bez wczytywania całego, gdy się da.
    fn starts_with(&self, path: &str, max: usize, head: &[u8]) -> bool {
        self.read(path, max).is_some_and(|b| b.starts_with(head))
    }

    /// Pliki w katalogu `dir` (oczyszczona ścieżka) i w jego podkatalogach – bez głębszych – jako ścieżki
    /// względem `dir`, posortowane. Dowiązania są pomijane; najwyżej [`zip::MAX_ENTRIES`] nazw.
    fn list(&self, _dir: &str) -> Vec<String> {
        Vec::new()
    }
}

/// [`Files::list`] dla plików znanych z nazw (paczka, skórka wbudowana).
pub(crate) fn list_names<'a>(names: impl Iterator<Item = &'a str>, dir: &str) -> Vec<String> {
    let mut out: Vec<String> = names
        .filter_map(|n| n.strip_prefix(dir)?.strip_prefix('/'))
        .filter(|rest| rest.split('/').count() <= 2)
        .take(zip::MAX_ENTRIES)
        .map(str::to_owned)
        .collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_is_validated() {
        let ok = br#"{"format":1,"kind":"skin","id":"nocny-granat","name":" Nocny\u0007 granat ","author":"Ola"}"#;
        let m = Manifest::parse(ok).unwrap();
        assert_eq!(m.name, "Nocny granat");
        assert_eq!(m.kind, Kind::Skin);
        for bad in [
            br#"{"format":2,"kind":"skin","id":"a","name":"A"}"#.as_slice(),
            br#"{"format":1,"kind":"wtyczka","id":"a","name":"A"}"#,
            br#"{"format":1,"kind":"skin","id":"../a","name":"A"}"#,
            br#"{"format":1,"kind":"skin","id":"Duze","name":"A"}"#,
            br#"{"format":1,"kind":"skin","id":"a","name":"  "}"#,
            b"nie json",
        ] {
            assert!(Manifest::parse(bad).is_err());
        }
    }

    #[test]
    fn ids() {
        assert!(is_valid_id("emoty_2"));
        assert!(!is_valid_id("-a"));
        assert!(!is_valid_id(""));
        assert!(!is_valid_id(&"a".repeat(65)));
    }
}
