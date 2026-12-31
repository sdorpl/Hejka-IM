//! Strony i okna programu na prośbę wtyczki protokołowej (API 3): akcje `open-url` (strona
//! `https://` w przeglądarce – np. zalogowana strona konta sieci) i `open` (okno rozmowy,
//! wizytówki albo „Dodaj kontakt” dla kontaktu tej sieci – np. osoba wylosowana w sieci – albo okno
//! konferencji, w której sesja jest).
//!
//! Wtyczka nie otworzy niczego sama z siebie: tylko do [`GRANT`] po poleceniu użytkownika albo
//! jego odpowiedzi w oknie wtyczki (wtyczka może najpierw zapytać sieć o adres) i raz na takie
//! działanie. Adres i identyfikator kontaktu są sprawdzane tutaj.

use hejka_core::tr;
use std::time::Duration;

use serde_json::Value;

use super::{Session, str_id};

/// Czas po działaniu użytkownika, w którym wtyczka może otworzyć stronę albo okno.
pub const GRANT: Duration = Duration::from_secs(60);

/// Co otworzyć (sprawdzone).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    /// Strona `https://` w przeglądarce systemu.
    Url(String),
    /// Rozmowa z kontaktem sieci (adres `id@domena`), także spoza listy.
    Chat(String),
    /// Konferencja, w której sesja jest (od 0.9.36), np. kanał wybrany poleceniem wtyczki – adres pokoju.
    Room(String),
    /// Wiadomość `id` w rozmowie albo konferencji (od 0.9.26): karta na wierzchu, przewinięta do niej;
    /// `time` – czas wiadomości, gdy sieć go zna (okno wie wtedy, że trzeba wczytać starsze).
    Message {
        jid: String,
        id: String,
        time: Option<i64>,
    },
    /// Wizytówka kontaktu.
    VCard(String),
    /// Okno „Dodaj kontakt” z wpisanym adresem – użytkownik zatwierdza sam.
    AddContact(String),
}

impl Session {
    pub(super) fn open_action(&mut self, name: &str, args: &Value) -> Result<(), String> {
        let host = self
            .cfg
            .host
            .clone()
            .ok_or_else(|| tr!("okna programu niedostępne"))?;
        let target = if name == "open-url" {
            let url = args
                .get("url")
                .and_then(Value::as_str)
                .ok_or_else(|| tr!("brak „url”"))?;
            let ok = hejka_xmpp::http::Url::parse(url).is_ok_and(|u| u.https)
                && !url.chars().any(char::is_whitespace);
            if !ok {
                return Err(tr!(
                    "„url”: tylko adres https:// (do 2048 znaków, bez odstępów)"
                ));
            }
            Open::Url(url.to_owned())
        } else if args.get("window").and_then(Value::as_str) == Some("message") {
            let jid = match args.get("room") {
                None | Some(Value::Null) => self.jid(str_id(args, "id")?),
                Some(_) => self.joined_room(args)?,
            };
            Open::Message {
                jid,
                id: super::changes::message_id(args, "message")?,
                time: super::sent_time(args)?,
            }
        } else if args.get("window").and_then(Value::as_str) == Some("chat")
            && args.get("room").is_some_and(|r| !r.is_null())
        {
            if args.get("id").is_some_and(|i| !i.is_null()) {
                return Err(tr!("„open”: podaj „id” albo „room”, nie oba"));
            }
            Open::Room(self.joined_room(args)?)
        } else {
            let jid = self.jid(str_id(args, "id")?);
            match args.get("window").and_then(Value::as_str) {
                Some("chat") => Open::Chat(jid),
                Some("vcard") => Open::VCard(jid),
                Some("add-contact") => Open::AddContact(jid),
                _ => return Err(tr!("„window”: chat, message, vcard albo add-contact")),
            }
        };
        if !self.gesture.take().is_some_and(|t| t.elapsed() < GRANT) {
            return Err(tr!(
                "stronę albo okno – tylko po poleceniu użytkownika albo odpowiedzi w oknie wtyczki"
            ));
        }
        host.open(&target)
    }

    /// Adres konferencji `room`, w której sesja jest.
    fn joined_room(&self, args: &Value) -> Result<String, String> {
        let room = str_id(args, "room")?;
        if !(self.rooms_on() && self.rooms.contains(room)) {
            return Err(tr!("sesja nie jest w konferencji „{room}”", room = room));
        }
        Ok(self.room_jid(room))
    }
}
