//! Zestawy dźwięków: plik OGG/MP3/WAV dla zdarzenia programu. Zestaw wbudowany nie ma plików –
//! okno główne gra krótkie tony syntezowane (Web Audio).

use hejka_core::{tr, tr_mark};
use std::collections::BTreeMap;

use serde::Serialize;

use crate::{Error, Files, Manifest, data_uri, mime, zip::clean_path};

/// Identyfikator zestawu wbudowanego.
pub const BUILTIN: &str = "standard";
/// Największy plik dźwięku.
pub const MAX_SOUND: usize = 2 * 1024 * 1024;

/// Zdarzenie dźwiękowe: identyfikator (klucz w opisie dodatku i w ustawieniach) i nazwa.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Event {
    pub id: &'static str,
    #[serde(serialize_with = "hejka_core::i18n::serialize_tr")]
    pub label: &'static str,
}

/// Zdarzenia dźwiękowe programu (kolejność listy w ustawieniach).
pub const EVENTS: &[Event] = &[
    Event {
        id: "message_first",
        label: tr_mark!("Pierwsza wiadomość w rozmowie"),
    },
    Event {
        id: "message_in",
        label: tr_mark!("Przychodząca wiadomość"),
    },
    Event {
        id: "message_out",
        label: tr_mark!("Wysłana wiadomość"),
    },
    Event {
        id: "room_in",
        label: tr_mark!("Przychodząca wiadomość w pokoju rozmów"),
    },
    Event {
        id: "room_out",
        label: tr_mark!("Wysłana wiadomość w pokoju rozmów"),
    },
    Event {
        id: "attention",
        label: tr_mark!("Rozmówca prosi o uwagę"),
    },
    Event {
        id: "contact_online",
        label: tr_mark!("Kontakt jest dostępny"),
    },
    Event {
        id: "auth_request",
        label: tr_mark!("Prośba o autoryzację"),
    },
    Event {
        id: "notification",
        label: tr_mark!("Okno powiadomienia"),
    },
    Event {
        id: "transfer",
        label: tr_mark!("Nowy transfer pliku"),
    },
    Event {
        id: "transfer_end",
        label: tr_mark!("Zakończony transfer pliku"),
    },
    Event {
        id: "call_in",
        label: tr_mark!("Przychodząca rozmowa głosowa"),
    },
    Event {
        id: "call_end",
        label: tr_mark!("Zakończona rozmowa głosowa"),
    },
];

/// Czy `id` to znane zdarzenie.
pub fn is_event(id: &str) -> bool {
    EVENTS.iter().any(|e| e.id == id)
}

/// Wczytuje zestaw: zdarzenie → adres `data:` dźwięku. Zestaw nie musi mieć wszystkich
/// zdarzeń; brakujące gra zestaw wbudowany.
pub(crate) fn load(m: &Manifest, files: &dyn Files) -> Result<BTreeMap<String, String>, Error> {
    let section = m
        .section("sounds")
        .cloned()
        .ok_or_else(|| Error::Package(tr!("zestaw bez części „sounds”")))?;
    // Katalog z plikami nazwanymi jak zdarzenia (jak `skin.sound_set`).
    if let Some(dir) = section.as_str() {
        return load_dir(files, dir);
    }
    let raw: BTreeMap<String, String> = serde_json::from_value(section)
        .map_err(|e| Error::Package(tr!("część „sounds”: {error}", error = e)))?;
    if raw.is_empty() {
        return Err(Error::Package(tr!("zestaw nie ma żadnego dźwięku")));
    }
    let mut out = BTreeMap::new();
    for (event, path) in raw {
        if !is_event(&event) {
            return Err(Error::Package(tr!(
                "nieznane zdarzenie „{event}”",
                event = event
            )));
        }
        let path = clean_path(&path).ok_or_else(|| {
            Error::Package(tr!("niedozwolona ścieżka dźwięku {path}", path = path))
        })?;
        let mime = mime(&path)
            .filter(|m| m.starts_with("audio/"))
            .ok_or_else(|| {
                Error::Package(tr!("{path} nie jest plikiem OGG, MP3 ani WAV", path = path))
            })?;
        let data = files.read(&path, MAX_SOUND).ok_or_else(|| {
            Error::Package(tr!("brak dźwięku {path} albo jest za duży", path = path))
        })?;
        out.insert(event, data_uri(mime, &data));
    }
    Ok(out)
}

/// Rozszerzenia plików dźwięku w katalogu zestawu (pierwsze znalezione wygrywa).
const EXTENSIONS: [&str; 3] = ["ogg", "mp3", "wav"];

/// Zestaw z katalogu paczki: pliki `<zdarzenie>.ogg|mp3|wav` (zdarzenia z [`EVENTS`], inne pliki
/// pomijane). Katalog bez żadnego dźwięku albo plik za duży – błąd.
pub(crate) fn load_dir(files: &dyn Files, dir: &str) -> Result<BTreeMap<String, String>, Error> {
    let dir = clean_path(dir.trim_end_matches('/'))
        .ok_or_else(|| Error::Package(tr!("niedozwolony katalog dźwięków {dir}", dir = dir)))?;
    let mut out = BTreeMap::new();
    for event in EVENTS {
        for ext in EXTENSIONS {
            let path = format!("{dir}/{}.{ext}", event.id);
            let Some(data) = files.read(&path, MAX_SOUND + 1) else {
                continue;
            };
            if data.len() > MAX_SOUND {
                return Err(Error::Package(tr!(
                    "dźwięk {path} jest za duży",
                    path = path
                )));
            }
            let mime = mime(&path).unwrap_or("audio/ogg");
            out.insert(event.id.to_owned(), data_uri(mime, &data));
            break;
        }
    }
    if out.is_empty() {
        return Err(Error::Package(tr!(
            "katalog dźwięków {dir} nie ma żadnego pliku <zdarzenie>.ogg, .mp3 ani .wav",
            dir = dir
        )));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct One;
    impl Files for One {
        fn read(&self, path: &str, _max: usize) -> Option<Vec<u8>> {
            (path == "a.ogg").then(|| b"OggS".to_vec())
        }
    }

    fn set(s: &str) -> Result<BTreeMap<String, String>, Error> {
        let json = format!(r#"{{"format":1,"kind":"sounds","id":"s","name":"S","sounds":{s}}}"#);
        load(&Manifest::parse(json.as_bytes()).unwrap(), &One)
    }

    #[test]
    fn sounds_are_checked() {
        assert!(
            set(r#"{"message_in":"a.ogg"}"#).unwrap()["message_in"].starts_with("data:audio/ogg")
        );
        assert!(set(r#"{"inne":"a.ogg"}"#).is_err());
        assert!(set(r#"{"message_in":"a.png"}"#).is_err());
        assert!(set(r#"{"message_in":"b.ogg"}"#).is_err());
        assert!(set("{}").is_err());
    }

    struct Dir;
    impl Files for Dir {
        fn read(&self, path: &str, max: usize) -> Option<Vec<u8>> {
            let data = match path {
                "dzwieki/message_in.ogg" | "dzwieki/message_in.wav" => b"OggS".to_vec(),
                "dzwieki/attention.wav" => b"RIFF".to_vec(),
                "dzwieki/inne.ogg" => b"OggS".to_vec(),
                "duze/attention.mp3" => vec![0; MAX_SOUND + 1],
                "pusty/czytaj.txt" => b"nic".to_vec(),
                _ => return None,
            };
            (data.len() <= max).then_some(data)
        }
    }

    #[test]
    fn sound_folder_by_event_names() {
        let s = load_dir(&Dir, "dzwieki/").unwrap();
        assert_eq!(s.len(), 2);
        assert!(s["message_in"].starts_with("data:audio/ogg"));
        assert!(s["attention"].starts_with("data:audio/wav"));
        for bad in ["../dzwieki", "/dzwieki", "pusty", "brak", "duze"] {
            assert!(load_dir(&Dir, bad).is_err(), "{bad}");
        }
        // Zestaw-dodatek z katalogiem zamiast spisu.
        let json = r#"{"format":1,"kind":"sounds","id":"s","name":"S","sounds":"dzwieki"}"#;
        let m = Manifest::parse(json.as_bytes()).unwrap();
        assert_eq!(load(&m, &Dir).unwrap().len(), 2);
    }
}
