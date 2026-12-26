//! Konferencje (pokoje) sieci wtyczki – API 3, funkcja `rooms` w `protocol.features`.
//!
//! Pokój wtyczki to dla programu zwykły pokój pod adresem `<pokój>@rooms.<domena>`: sesja
//! tłumaczy akcje wtyczki (`room-joined`, `room-participant`, `room-message`, `room-left`,
//! `room-invitation`) na zdarzenia pokojów połączenia XMPP, a polecenia okien pokoju (wiadomość,
//! zaproszenie, wyjście) – na zdarzenia wtyczki. Uczestnik to login w sieci (pseudonim
//! w pokoju), własny – login konta. Sieci zwykle nie odsyłają własnej wiadomości do pokoju,
//! więc wysłaną wiadomość sesja od razu pokazuje jako własną.
//!
//! Pseudonim uczestnika (API 3, od 0.9.2): `nick` w `room-joined` (własny), `room-participant`
//! i `room-message` – nazwa wyświetlana zamiast loginu (np. nazwa na serwerze Discorda); powtórzony
//! u innej osoby – z loginem w nawiasie. Bez `nick` – login.
//!
//! Granica danych: identyfikatory pokojów i uczestników jak loginy ([`valid_id`]), do
//! [`MAX_ROOMS`] pokojów i [`MAX_INVITES`] zaproszeń naraz, do [`MAX_PARTICIPANTS`] osób w akcji;
//! zdarzenia z pokojów, w których sesja nie jest – odrzucane.

use hejka_core::contact::{self, Availability, clean_message};
use hejka_core::room::{Affiliation, Occupant, Role};
use hejka_core::tr;
use hejka_xmpp::{Command, Event, NoticeKind};
use serde_json::{Value, json};

use super::{Session, reason, sent_time, str_id, valid_id};

/// Najwięcej pokojów sesji naraz (do 0.9.25 – 32).
pub const MAX_ROOMS: usize = 128;
/// Najwięcej zaproszeń czekających na odpowiedź.
pub const MAX_INVITES: usize = 32;
/// Najwięcej uczestników w `room-joined` i w `room-create`.
pub const MAX_PARTICIPANTS: usize = 100;
/// Najdłuższy tytuł pokoju (znaki).
const MAX_TITLE: usize = 200;
/// Najdłuższy wiersz informacji (`room-notice`, znaki).
const MAX_NOTICE: usize = 300;
/// Najdłuższy temat konferencji (`room-subject`, od 0.9.6) – jak temat pokoju w oknie.
pub const MAX_SUBJECT: usize = 1024;
/// Najdłuższy pseudonim uczestnika (znaki).
const MAX_NICK: usize = 64;

/// Pseudonim z akcji (`nick`, przycięty); brak albo pusty – `None`.
pub(super) fn nick_arg(args: &Value) -> Option<String> {
    let n = contact::clean_text(args.get("nick")?.as_str()?, MAX_NICK);
    let n = n.trim();
    (!n.is_empty()).then(|| n.to_owned())
}

impl Session {
    pub(super) fn rooms_on(&self) -> bool {
        self.v3() && self.cfg.features.iter().any(|f| f == "rooms")
    }

    /// Odpowiedzi w konferencjach (od 0.9.14): sieć z `rooms` i `replies`, odpowiedzi włączone.
    pub(super) fn room_replies(&self) -> bool {
        self.rooms_on() && self.has("replies") && self.extras.replies
    }

    pub(super) fn room_jid(&self, id: &str) -> String {
        format!("{id}@rooms.{}", self.cfg.domain)
    }

    /// Identyfikator pokoju z adresu `<pokój>@rooms.<domena>`.
    pub(super) fn room_local<'a>(&self, jid: &'a str) -> Option<&'a str> {
        let bare = jid.split('/').next().unwrap_or(jid);
        let (local, domain) = bare.split_once('@')?;
        let rest = domain.strip_prefix("rooms.")?;
        (rest.eq_ignore_ascii_case(&self.cfg.domain) && valid_id(local)).then_some(local)
    }

    /// Odbiorca pliku albo obrazka z okna rozmowy: `("to", login)` kontaktu sieci albo – od 0.9.4 –
    /// `("room", pokój)` konferencji, w której sesja jest (funkcja `rooms`).
    pub(super) fn send_target(&self, jid: &str) -> Option<(&'static str, String)> {
        if let Some(room) = self.room_local(jid) {
            return (self.rooms_on() && self.rooms.contains(room))
                .then(|| ("room", room.to_owned()));
        }
        self.local(jid).map(|id| ("to", id.to_owned()))
    }

    /// Pseudonim uczestnika `id` w pokoju `room` (własny – klucz pusty).
    pub(super) fn nick_of(&self, room: &str, id: &str) -> String {
        let key = if id == self.cfg.login { "" } else { id };
        self.room_nicks
            .get(room)
            .and_then(|m| m.get(key))
            .cloned()
            .unwrap_or_else(|| id.to_owned())
    }

    /// Zapamiętuje pseudonim; zwraca poprzedni, gdy się zmienił. Powtórzony u innej osoby –
    /// z loginem w nawiasie.
    fn set_nick(&mut self, room: &str, id: &str, nick: String) -> Option<String> {
        let own = id == self.cfg.login;
        let old = self.nick_of(room, id);
        let map = self.room_nicks.entry(room.to_owned()).or_default();
        let key = if own { String::new() } else { id.to_owned() };
        let taken = map.iter().any(|(k, v)| *k != key && *v == nick);
        let nick = if taken {
            format!("{nick} ({id})")
        } else {
            nick
        };
        if map.len() >= 5000 && !map.contains_key(&key) {
            return None;
        }
        map.insert(key, nick.clone());
        (old != nick).then_some(old)
    }

    fn occupant(&self, room: &str, id: &str) -> Occupant {
        Occupant {
            nick: self.nick_of(room, id),
            jid: Some(self.jid(id)),
            affiliation: self
                .room_roles
                .get(room)
                .and_then(|m| m.get(id))
                .copied()
                .unwrap_or_default(),
            role: Role::Participant,
            availability: Availability::Available,
            status: String::new(),
        }
    }

    /// Konferencja pliku z `file-offer`: jej adres i pseudonim nadawcy (`nick` – jak w `room-message`).
    pub(super) fn offer_room(&mut self, args: &Value) -> Result<(String, String), String> {
        let id = str_id(args, "room")?.to_owned();
        if !(self.rooms_on() && self.rooms.contains(&id)) {
            return Err(format!("sesja nie jest w konferencji „{id}”"));
        }
        let from = str_id(args, "from")?.to_owned();
        let room = self.room_jid(&id);
        self.rename(&id, &room, &from, nick_arg(args));
        let nick = self.nick_of(&id, &from);
        Ok((room, nick))
    }

    /// Rola uczestnika z `room-participant` (od 0.9.34; bez pola – bez zmian). Zwraca, czy się zmieniła.
    fn set_role(&mut self, room: &str, who: &str, args: &Value) -> Result<bool, String> {
        let role = match args.get("role") {
            None => return Ok(false),
            Some(Value::Null) => Affiliation::None,
            Some(v) => match v.as_str() {
                Some(r) if hejka_core::room::NET_ROLES.contains(&r) => Affiliation::parse(r),
                _ => return Err("zła „role” (owner, admin, member)".into()),
            },
        };
        let map = self.room_roles.entry(room.to_owned()).or_default();
        if role == Affiliation::None {
            return Ok(map.remove(who).is_some());
        }
        if map.len() >= hejka_core::room::MAX_OCCUPANTS && !map.contains_key(who) {
            return Ok(false);
        }
        Ok(map.insert(who.to_owned(), role) != Some(role))
    }

    /// Nowy pseudonim uczestnika: stary wpis znika z listy, nowy się pojawia.
    /// Zwraca, czy wpis się zmienił (nowy już wysłany).
    fn rename(&mut self, id: &str, room: &str, who: &str, nick: Option<String>) -> bool {
        let Some(nick) = nick else { return false };
        if who == self.cfg.login {
            return false;
        }
        if let Some(old) = self.set_nick(id, who, nick) {
            // Poprzedni wpis (pod loginem albo starym pseudonimem) – usunięcie nieznanego nic nie robi.
            let mut gone = self.occupant(id, who);
            gone.nick = old;
            self.emit(Event::Occupant {
                room: room.to_owned(),
                occupant: gone,
                removed: true,
                new_nick: None,
            });
            self.emit(Event::Occupant {
                room: room.to_owned(),
                occupant: self.occupant(id, who),
                removed: false,
                new_nick: None,
            });
            return true;
        }
        false
    }

    /// `chat-state` z `room` (od 0.9.26): uczestnik `who` pisze albo przestał; `nick` jak w
    /// `room-message`. Własny stan z innego programu jest pomijany.
    pub(super) fn room_typing(
        &mut self,
        args: &Value,
        who: &str,
        typing: bool,
    ) -> Result<(), String> {
        let id = str_id(args, "room")?.to_owned();
        if !(self.rooms_on() && self.rooms.contains(&id)) {
            return Err(format!("sesja nie jest w konferencji „{id}”"));
        }
        if who == self.cfg.login {
            return Ok(());
        }
        let room = self.room_jid(&id);
        self.rename(&id, &room, who, nick_arg(args));
        self.emit(Event::RoomTyping {
            nick: self.nick_of(&id, who),
            room,
            typing,
        });
        Ok(())
    }

    fn room_error(&self, room: &str, text: &str) {
        self.emit(Event::RoomError {
            room: room.to_owned(),
            text: text.to_owned(),
        });
    }

    /// Polecenia okien pokoju dla pokoju sieci wtyczki; `None` – polecenie nie dotyczy pokoju
    /// wtyczki (obsługuje je reszta sesji), `Some(None)` – obsłużone bez zdarzenia dla wtyczki.
    pub(super) fn room_command(&mut self, cmd: &Command) -> Option<Option<Value>> {
        let room = match cmd {
            Command::JoinRoom { room, .. }
            | Command::LeaveRoom { room }
            | Command::SendRoomMessage { room, .. }
            | Command::SetRoomSubject { room, .. }
            | Command::RequestRoomConfig { room }
            | Command::SubmitRoomConfig { room, .. }
            | Command::RequestAffiliations { room }
            | Command::SetAffiliation { room, .. }
            | Command::DestroyRoom { room, .. }
            | Command::InviteToRoom { room, .. } => room.clone(),
            _ => return None,
        };
        let id = self.room_local(&room)?.to_owned();
        if !self.rooms_on() {
            self.room_error(
                &room,
                &tr!("Sieć {net} nie ma konferencji", net = self.cfg.name),
            );
            return Some(None);
        }
        let joined = self.rooms.contains(&id);
        Some(match cmd {
            Command::JoinRoom { .. } if joined => None,
            // Do konferencji sieci wtyczki wchodzi się z zaproszenia albo tworząc nową.
            Command::JoinRoom { .. } if self.invites.remove(&id) => {
                Some(self.event("room-invite-reply", json!({ "room": id, "accept": true })))
            }
            // Pokój z listy w widoku „Czaty” (API 3 `room-list`, od 0.9.3).
            Command::JoinRoom { .. } if self.room_list_on() => {
                Some(self.event("room-join", json!({ "room": id })))
            }
            Command::JoinRoom { .. } => {
                self.room_error(
                    &room,
                    &tr!("Do tej konferencji można wrócić tylko z zaproszenia"),
                );
                None
            }
            _ if !joined => {
                self.room_error(&room, &tr!("Nie jesteś w tej konferencji"));
                None
            }
            Command::LeaveRoom { .. } => {
                self.rooms.remove(&id);
                self.typing_rooms.remove(&id);
                self.group_room_left(&id);
                self.emit(Event::RoomLeft {
                    room: room.clone(),
                    reason: String::new(),
                });
                Some(self.event("room-leave", json!({ "room": id })))
            }
            Command::SendRoomMessage { body, reply_to, .. } => {
                // Identyfikator własnej wiadomości (API 3): wtyczka wiąże go z numerem z sieci,
                // a poprawki, wycofania i reakcje z okna pokoju go podają.
                let mid = super::changes::new_message_id();
                // Sieć z `formatting` (od 0.9.8): znaczniki pola pisania → tekst i zakresy.
                let sticker = self.sticker_out(body);
                let (body, styles) = match &sticker {
                    Some(_) => (body.clone(), Vec::new()),
                    None => self.outgoing_styles(body),
                };
                let mut ev = json!({ "room": id, "body": body, "id": mid });
                super::stickers::put(&mut ev, sticker);
                if !styles.is_empty() {
                    ev["styles"] = hejka_core::format::to_json(&styles);
                }
                // Odpowiedź z okna pokoju (od 0.9.14) – sieć z `replies`, identyfikator z sieci.
                let reply_to = if self.room_replies() && super::changes::id_ok(reply_to) {
                    ev["reply_to"] = json!(reply_to);
                    reply_to.clone()
                } else {
                    String::new()
                };
                self.emit(Event::RoomMessage {
                    room: room.clone(),
                    nick: self.nick_of(&id, &self.cfg.login),
                    body,
                    time: None,
                    truncated: false,
                    ids: hejka_xmpp::MessageIds {
                        sid: mid.clone(),
                        mid: mid.clone(),
                    },
                    extra: hejka_xmpp::MessageExtra {
                        styles,
                        reply_to,
                        ..Default::default()
                    },
                });
                Some(self.event("room-send", ev))
            }
            // Temat z okna pokoju (od 0.9.6) – sieć z funkcją `subject`; zmianę potwierdza
            // akcja `room-subject` sieci.
            Command::SetRoomSubject { subject, .. } if self.has("subject") => Some(self.event(
                "room-subject",
                json!({ "room": id, "subject": contact::clean_text(subject, MAX_SUBJECT) }),
            )),
            Command::InviteToRoom { jid, .. } => {
                let Some(who) = self.target(jid) else {
                    return Some(None);
                };
                Some(self.event("room-invite", json!({ "room": id, "id": who })))
            }
            _ => {
                self.room_error(
                    &room,
                    &tr!(
                        "W konferencjach sieci {net} tej funkcji nie ma",
                        net = self.cfg.name
                    ),
                );
                None
            }
        })
    }

    /// `room-create` z okna programu: `participants` – adresy kontaktów tej sieci.
    pub(super) fn room_create(&self, data: &Value) -> Result<Value, String> {
        if !self.rooms_on() {
            return Err(tr!("Sieć {net} nie ma konferencji", net = self.cfg.name));
        }
        let list = data
            .get("participants")
            .and_then(Value::as_array)
            .ok_or_else(|| tr!("brak „participants”"))?;
        if list.is_empty() || list.len() > MAX_PARTICIPANTS {
            return Err(tr!("od 1 do {max} uczestników", max = MAX_PARTICIPANTS));
        }
        let mut ids: Vec<&str> = Vec::new();
        for p in list {
            let id = p
                .as_str()
                .and_then(|j| self.local(j))
                .ok_or_else(|| tr!("uczestnik spoza sieci konta"))?;
            if id != self.cfg.login && !ids.contains(&id) {
                ids.push(id);
            }
        }
        if ids.is_empty() {
            return Err(tr!("brak uczestników"));
        }
        Ok(self.event("room-create", json!({ "participants": ids })))
    }

    /// Odmowa zaproszenia z okna programu (zgoda idzie jak wejście do pokoju – `JoinRoom`).
    pub(super) fn room_decline(&mut self, data: &Value) -> Option<Value> {
        let room = data.get("room").and_then(Value::as_str)?;
        let id = self.room_local(room)?.to_owned();
        self.invites
            .remove(&id)
            .then(|| self.event("room-invite-reply", json!({ "room": id, "accept": false })))
    }

    /// Akcje konferencji (API 3).
    pub(super) fn room_action(&mut self, name: &str, args: &Value) -> Result<(), String> {
        if !self.rooms_on() {
            return Err("sieć bez funkcji „rooms” w protocol.features".into());
        }
        let id = str_id(args, "room")?.to_owned();
        let room = self.room_jid(&id);
        match name {
            "room-joined" => {
                let fresh = !self.rooms.contains(&id);
                if fresh && self.rooms.len() >= MAX_ROOMS {
                    return Err(format!("najwięcej {MAX_ROOMS} konferencji naraz"));
                }
                let participants = match args.get("participants") {
                    None | Some(Value::Null) => Vec::new(),
                    Some(Value::Array(a)) if a.len() <= MAX_PARTICIPANTS => a.clone(),
                    Some(_) => {
                        return Err(format!(
                            "„participants”: lista do {MAX_PARTICIPANTS} loginów"
                        ));
                    }
                };
                // Tylko do odczytu (od 0.9.8): `readonly` – true albo powód (napis), false – znów
                // z pisaniem; bez pola – bez zmian.
                let readonly = match args.get("readonly") {
                    None | Some(Value::Null) => None,
                    Some(Value::Bool(false)) => Some(None),
                    Some(Value::Bool(true)) => Some(Some(String::new())),
                    Some(Value::String(_)) => Some(Some(reason(args, "readonly"))),
                    Some(_) => return Err("„readonly”: true, false albo powód".into()),
                };
                // Od 0.9.26: `typing` – sieć przyjmuje własny stan pisania; bez pola – bez zmian.
                let typing = match args.get("typing") {
                    None | Some(Value::Null) => None,
                    Some(v) => Some(v.as_bool().ok_or("„typing”: true albo false")?),
                };
                self.invites.remove(&id);
                self.rooms.insert(id.clone());
                if fresh {
                    if let Some(n) = nick_arg(args) {
                        let login = self.cfg.login.clone();
                        self.set_nick(&id, &login, n);
                    }
                    self.emit(Event::RoomJoined {
                        room: room.clone(),
                        nick: self.nick_of(&id, &self.cfg.login),
                        created: false,
                    });
                    self.emit(Event::Occupant {
                        room: room.clone(),
                        occupant: self.occupant(&id, &self.cfg.login),
                        removed: false,
                        new_nick: None,
                    });
                }
                for p in participants.iter().filter_map(Value::as_str) {
                    if valid_id(p) && p != self.cfg.login {
                        self.emit(Event::Occupant {
                            room: room.clone(),
                            occupant: self.occupant(&id, p),
                            removed: false,
                            new_nick: None,
                        });
                    }
                }
                if let Some(on) = typing {
                    if on {
                        self.typing_rooms.insert(id.clone());
                    } else {
                        self.typing_rooms.remove(&id);
                    }
                    self.emit(Event::RoomSendTyping {
                        room: room.clone(),
                        on,
                    });
                }
                if let Some(reason) = readonly {
                    self.emit(Event::RoomReadOnly {
                        room: room.clone(),
                        reason,
                    });
                }
                let title = args
                    .get("title")
                    .and_then(Value::as_str)
                    .map(|t| contact::clean_text(t, MAX_TITLE))
                    .unwrap_or_default();
                if !title.is_empty() {
                    self.emit(Event::RoomTitle { room, title });
                }
            }
            _ if !self.rooms.contains(&id) && name != "room-invitation" => {
                return Err(format!("sesja nie jest w konferencji „{id}”"));
            }
            "room-participant" => {
                let who = str_id(args, "id")?;
                if who == self.cfg.login {
                    // Własna rola (od 0.9.34) – od niej zależą polecenia z `command_roles`.
                    if self.set_role(&id, who, args)? {
                        self.emit(Event::Occupant {
                            room,
                            occupant: self.occupant(&id, who),
                            removed: false,
                            new_nick: None,
                        });
                    }
                    return Ok(());
                }
                let present = args
                    .get("present")
                    .and_then(Value::as_bool)
                    .ok_or("brak „present”")?;
                let who = who.to_owned();
                if present {
                    self.set_role(&id, &who, args)?;
                } else if let Some(m) = self.room_roles.get_mut(&id) {
                    m.remove(&who);
                }
                if present && self.rename(&id, &room, &who, nick_arg(args)) {
                    return Ok(());
                }
                self.emit(Event::Occupant {
                    room,
                    occupant: self.occupant(&id, &who),
                    removed: !present,
                    new_nick: None,
                });
            }
            "room-message" => {
                let expires = super::chat_state::expires_arg(args)?;
                if expires == super::chat_state::Expires::Past {
                    return Ok(());
                }
                let body = args
                    .get("body")
                    .and_then(Value::as_str)
                    .ok_or("brak „body”")?;
                let (clean, truncated) = clean_message(body);
                let clean = super::stickers::defuse(hejka_core::media::plain_media_mark(&clean));
                let body = self.with_images(args, &super::emoji::listed(args, &clean)?)?;
                let body = self.with_stickers(args, body)?;
                let empty = body.trim().is_empty();
                if empty && args.get("media").is_none_or(Value::is_null) {
                    return Ok(());
                }
                let ids = self.message_ids(args)?;
                // Od 0.9.8: formatowanie (`styles`) i `silent` – bez dźwięku i otwierania okna.
                let styles = self.styles(args, &clean, &body)?;
                let mut extra = hejka_xmpp::MessageExtra {
                    styles,
                    silent: self.v3() && args.get("silent").and_then(Value::as_bool) == Some(true),
                    encrypted: args.get("encrypted").and_then(Value::as_bool) == Some(true),
                    poll: super::changes::message_poll(&self.cfg.plugin, args),
                    expires: expires.at(),
                    ..Default::default()
                };
                // Od 0.9.14: odpowiedź (`reply_to`) w konferencji sieci z `replies`.
                if self.room_replies()
                    && let Ok(to) = super::changes::message_id(args, "reply_to")
                {
                    extra.reply_to = to;
                }
                // `sent: true` – własna wiadomość wysłana z innego programu na tym koncie.
                let nick = if args.get("sent").and_then(Value::as_bool) == Some(true) {
                    self.nick_of(&id, &self.cfg.login)
                } else {
                    let from = str_id(args, "from")?.to_owned();
                    self.rename(&id, &room, &from, nick_arg(args));
                    self.nick_of(&id, &from)
                };
                // Od 0.9.24: obrazki i nagrania z odnośników (`media`) – bieżące pobierane od razu.
                let time = sent_time(args)?;
                extra.media = self.media_marks(args, empty);
                if empty && extra.media.is_empty() {
                    return Ok(());
                }
                let now = time.is_none().then(|| (room.clone(), extra.media.clone()));
                self.emit(Event::RoomMessage {
                    room,
                    nick,
                    body,
                    time,
                    truncated,
                    ids,
                    extra,
                });
                if let Some((room, marks)) = now {
                    self.media_now(&room, &marks);
                }
            }
            // Temat konferencji z sieci (od 0.9.6): `subject` (pusty – bez tematu), `from` – kto
            // zmienił (bez – sama sieć).
            "room-subject" => {
                let subject = args
                    .get("subject")
                    .and_then(Value::as_str)
                    .ok_or("brak „subject”")?;
                let nick = match args.get("from") {
                    None | Some(Value::Null) => String::new(),
                    Some(_) => self.nick_of(&id, str_id(args, "from")?),
                };
                self.emit(Event::RoomSubject {
                    room,
                    nick,
                    subject: contact::clean_text(subject, MAX_SUBJECT),
                });
            }
            // Wiersz informacji w oknie konferencji (od 0.9.21): `text`, `kind` i – przy wejściu
            // albo wyjściu – `id` uczestnika.
            "room-notice" => {
                let text = args.get("text").and_then(Value::as_str).unwrap_or_default();
                let text = contact::clean_text(text, MAX_NOTICE);
                if text.is_empty() {
                    return Err("brak „text”".into());
                }
                let kind = match args.get("kind").and_then(Value::as_str) {
                    None | Some("info") => NoticeKind::Info,
                    Some("join") => NoticeKind::Join,
                    Some("leave") => NoticeKind::Leave,
                    Some("error") => NoticeKind::Error,
                    Some(_) => return Err("zły „kind” (info, join, leave, error)".into()),
                };
                let nick = match args.get("id") {
                    None | Some(Value::Null) => None,
                    Some(_) if !matches!(kind, NoticeKind::Join | NoticeKind::Leave) => {
                        return Err("„id” tylko z „kind” join albo leave".into());
                    }
                    Some(_) => Some(self.nick_of(&id, str_id(args, "id")?)),
                };
                self.emit(Event::RoomNotice {
                    room,
                    text,
                    kind,
                    nick,
                });
            }
            "room-left" => {
                self.rooms.remove(&id);
                self.typing_rooms.remove(&id);
                self.group_room_left(&id);
                self.room_nicks.remove(&id);
                self.room_roles.remove(&id);
                self.emit(Event::RoomLeft {
                    room,
                    reason: reason(args, "reason"),
                });
            }
            "room-invitation" => {
                let from = str_id(args, "from")?;
                if self.rooms.contains(&id) {
                    return Ok(());
                }
                if !self.invites.contains(&id) && self.invites.len() >= MAX_INVITES {
                    return Err(format!("najwięcej {MAX_INVITES} zaproszeń naraz"));
                }
                self.invites.insert(id);
                self.emit(Event::RoomInvitation {
                    room,
                    from: self.jid(from),
                    reason: reason(args, "text"),
                    password: None,
                });
            }
            other => return Err(format!("nieznana akcja „{other}”")),
        }
        Ok(())
    }
}
