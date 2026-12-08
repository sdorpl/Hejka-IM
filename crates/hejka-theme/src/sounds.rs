//! Zestawy dźwięków: plik OGG/MP3/WAV dla zdarzenia programu. Zestaw wbudowany nie ma plików –
//! okno główne gra krótkie tony syntezowane (Web Audio).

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
    pub label: &'static str,
}

/// Zdarzenia dźwiękowe programu (kolejność listy w ustawieniach).
pub const EVENTS: &[Event] = &[
    Event {
        id: "message_first",
        label: "Pierwsza wiadomość w rozmowie",
    },
    Event {
        id: "message_in",
        label: "Przychodząca wiadomość",
    },
    Event {
        id: "message_out",
        label: "Wysłana wiadomość",
    },
    Event {
        id: "room_in",
        label: "Przychodząca wiadomość w pokoju rozmów",
    },
    Event {
        id: "room_out",
        label: "Wysłana wiadomość w pokoju rozmów",
    },
    Event {
        id: "attention",
        label: "Rozmówca prosi o uwagę",
    },
    Event {
        id: "contact_online",
        label: "Kontakt jest dostępny",
    },
    Event {
        id: "auth_request",
        label: "Prośba o autoryzację",
    },
    Event {
        id: "notification",
        label: "Okno powiadomienia",
    },
    Event {
        id: "transfer",
        label: "Nowy transfer pliku",
    },
    Event {
        id: "transfer_end",
        label: "Zakończony transfer pliku",
    },
];

/// Czy `id` to znane zdarzenie.
pub fn is_event(id: &str) -> bool {
    EVENTS.iter().any(|e| e.id == id)
}

/// Wczytuje zestaw: zdarzenie → adres `data:` dźwięku. Zestaw nie musi mieć wszystkich
/// zdarzeń; brakujące gra zestaw wbudowany.
pub(crate) fn load(m: &Manifest, files: &dyn Files) -> Result<BTreeMap<String, String>, Error> {
    let raw: BTreeMap<String, String> = serde_json::from_value(
        m.section("sounds")
            .cloned()
            .ok_or_else(|| Error::Package("zestaw bez części „sounds”".into()))?,
    )
    .map_err(|e| Error::Package(format!("część „sounds”: {e}")))?;
    if raw.is_empty() {
        return Err(Error::Package("zestaw nie ma żadnego dźwięku".into()));
    }
    let mut out = BTreeMap::new();
    for (event, path) in raw {
        if !is_event(&event) {
            return Err(Error::Package(format!("nieznane zdarzenie „{event}”")));
        }
        let path = clean_path(&path)
            .ok_or_else(|| Error::Package(format!("niedozwolona ścieżka dźwięku {path}")))?;
        let mime = mime(&path)
            .filter(|m| m.starts_with("audio/"))
            .ok_or_else(|| Error::Package(format!("{path} nie jest plikiem OGG, MP3 ani WAV")))?;
        let data = files
            .read(&path, MAX_SOUND)
            .ok_or_else(|| Error::Package(format!("brak dźwięku {path} albo jest za duży")))?;
        out.insert(event, data_uri(mime, &data));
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
}
