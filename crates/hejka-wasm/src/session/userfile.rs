//! Pliki użytkownika dla wtyczki protokołowej (API 3): akcje `save-file` (zapis tekstu w miejscu
//! wybranym przez użytkownika, np. eksport listy kontaktów) i `open-file` (wybór pliku przez
//! użytkownika, np. import), odpowiedzi – zdarzenia `save-file-reply` i `open-file-reply`.
//!
//! Wtyczka nie dostaje ścieżek ani dostępu do plików: okno wyboru otwiera program, a prośba jest
//! dozwolona tylko po poleceniu użytkownika (zdarzenie `command`, do [`GRANT`] po nim – wtyczka
//! może najpierw pobrać dane z sieci) – jedna na polecenie i jedna naraz. Treść pliku i odpowiedź okna to dane z zewnątrz – sprawdzane tutaj.

use hejka_core::tr;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use hejka_core::{contact, media};
use serde_json::{Value, json};

use super::{MAX_NOTIFY_TITLE, MAX_REASON, Session, str_id, u32_arg};

/// Czas po poleceniu użytkownika, w którym wtyczka może poprosić o okno pliku.
pub const GRANT: Duration = Duration::from_secs(60);
/// Największy plik użytkownika (zapisywany i wczytywany), bajty.
pub const MAX_USER_FILE: usize = 4 * 1024 * 1024;
/// Najdłuższa nazwa proponowanego pliku (znaki).
const MAX_NAME: usize = 128;

/// Prośba o plik czekająca na okno programu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UserFile {
    Save(u32),
    Open(u32),
    /// `open-file` z `transfer` – wybór pliku do wysłania.
    Pick(u32),
}

impl Session {
    /// `save-file` i `open-file`: tylko podczas obsługi polecenia użytkownika, jedna naraz.
    pub(super) fn user_file_action(&mut self, name: &str, args: &Value) -> Result<(), String> {
        let host = self
            .cfg
            .host
            .clone()
            .ok_or_else(|| tr!("pliki użytkownika niedostępne"))?;
        if !self.file_grant.is_some_and(|t| t.elapsed() < GRANT) {
            return Err(tr!(
                "okno pliku tylko po poleceniu użytkownika (zdarzenie „command”)"
            ));
        }
        if self.user_file.is_some() {
            return Err(tr!("okno pliku już jest otwarte"));
        }
        let request = u32_arg(args, "request").ok_or_else(|| tr!("brak „request”"))?;
        if name == "save-file" {
            let file = args
                .get("name")
                .and_then(Value::as_str)
                .map(|n| media::safe_file_name(&n.chars().take(MAX_NAME).collect::<String>()))
                .filter(|n| !n.is_empty())
                .ok_or_else(|| tr!("brak „name”"))?;
            let text = args
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| tr!("brak „text”"))?;
            if text.len() > MAX_USER_FILE {
                return Err(tr!(
                    "„text”: najwyżej {max} MiB",
                    max = MAX_USER_FILE / 1024 / 1024
                ));
            }
            host.save_file(request, &file, text)?;
            self.user_file = Some(UserFile::Save(request));
        } else {
            let title = args
                .get("title")
                .and_then(Value::as_str)
                .map(|t| contact::clean_text(t, MAX_NOTIFY_TITLE))
                .unwrap_or_default();
            // Od 0.9.26: `transfer` – plik do wysłania zostaje w programie, wtyczka dostaje jego numer.
            if args.get("transfer").and_then(Value::as_bool) == Some(true) {
                if !self.files_on() {
                    return Err(tr!("„transfer” tylko w sieci z funkcją „files”"));
                }
                let peer = match args.get("room") {
                    None | Some(Value::Null) => self.jid(str_id(args, "to")?),
                    Some(_) => self.room_jid(str_id(args, "room")?),
                };
                self.send_target(&peer)
                    .ok_or_else(|| tr!("Nieprawidłowy adres odbiorcy pliku"))?;
                host.pick_file(request, &title, &peer)?;
                self.user_file = Some(UserFile::Pick(request));
            } else {
                host.open_file(request, &title)?;
                self.user_file = Some(UserFile::Open(request));
            }
        }
        self.file_grant = None;
        Ok(())
    }

    /// Odpowiedź okna programu (`save-file-reply`, `open-file-reply`) → zdarzenie dla wtyczki;
    /// `None` – odpowiedź na nieznaną prośbę albo zła.
    pub(super) fn user_file_reply(&mut self, name: &str, data: &Value) -> Option<Value> {
        let request = u32_arg(data, "request")?;
        let error = data
            .get("error")
            .and_then(Value::as_str)
            .map(|e| contact::clean_text(e, MAX_REASON));
        match (name, self.user_file?) {
            ("save-file-reply", UserFile::Save(r)) if r == request => {
                self.user_file = None;
                let saved = data.get("saved").and_then(Value::as_bool).unwrap_or(false);
                Some(match error {
                    Some(e) => self.event(
                        "save-file-reply",
                        json!({ "request": request, "saved": false, "error": e }),
                    ),
                    None => self.event(
                        "save-file-reply",
                        json!({ "request": request, "saved": saved }),
                    ),
                })
            }
            ("open-file-reply", UserFile::Open(r)) if r == request => {
                self.user_file = None;
                let reply = match (error, data.get("data").and_then(Value::as_str)) {
                    (Some(e), _) => json!({ "request": request, "error": e }),
                    (None, None) => json!({ "request": request }),
                    (None, Some(b64)) => self.opened(request, data, b64),
                };
                Some(self.event("open-file-reply", reply))
            }
            ("open-file-reply", UserFile::Pick(r)) if r == request => {
                self.user_file = None;
                let reply = match (error, u32_arg(data, "transfer")) {
                    (Some(e), _) => json!({ "request": request, "error": e }),
                    (None, None) => json!({ "request": request }),
                    (None, Some(id)) => match self.picked(id, data) {
                        Ok((name, size)) => {
                            json!({ "request": request, "transfer": id, "name": name, "size": size })
                        }
                        Err(e) => json!({ "request": request, "error": e }),
                    },
                };
                Some(self.event("open-file-reply", reply))
            }
            _ => None,
        }
    }

    /// Treść wybranego pliku: `text` (UTF-8) albo `data` (base64 – inne kodowanie), w limicie
    /// pliku i wiadomości dla wtyczki.
    fn opened(&self, request: u32, data: &Value, b64: &str) -> Value {
        let too_big = || {
            json!({ "request": request,
                    "error": tr!("plik jest za duży (najwięcej {max} MiB)", max = MAX_USER_FILE / 1024 / 1024) })
        };
        if b64.len() > MAX_USER_FILE / 3 * 4 + 8 {
            return too_big();
        }
        let Ok(bytes) = B64.decode(b64) else {
            return json!({ "request": request, "error": tr!("nieczytelny plik") });
        };
        if bytes.len() > MAX_USER_FILE {
            return too_big();
        }
        let name = data
            .get("name")
            .and_then(Value::as_str)
            .map(|n| media::safe_file_name(&n.chars().take(MAX_NAME).collect::<String>()))
            .unwrap_or_default();
        let reply = match String::from_utf8(bytes) {
            Ok(text) => json!({ "request": request, "name": name,
                                "text": text.trim_start_matches('\u{feff}') }),
            Err(e) => {
                json!({ "request": request, "name": name, "data": B64.encode(e.into_bytes()) })
            }
        };
        // Zapas na kopertę wiadomości; za duża wiadomość zakończyłaby sesję.
        if reply.to_string().len() + 256 > self.cfg.limits.message_size {
            return too_big();
        }
        reply
    }
}
