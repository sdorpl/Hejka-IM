//! Wiadomości pokojów ponad XEP-0045: możliwości pokoju (`disco#info`), stałe identyfikatory
//! (XEP-0359), odpowiedzi, poprawki, wycofania i reakcje (XEP-0461, 0308, 0424, 0444), historia
//! z archiwum pokoju (MAM, XEP-0313) oraz dane dla OMEMO: członkowie i prawdziwe adresy.
//!
//! Aplikacja zna jeden identyfikator wiadomości (`mid`) – ten nadany przez pokój. Poprawka wskazuje
//! w sieci identyfikator nadawcy, więc sesja pamięta ostatnie wiadomości ([`Log`]) i tłumaczy jeden na
//! drugi. Przy okazji sprawdza, czy zmienia wiadomość ten, kto ją wysłał.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use hejka_core::contact;
use hejka_core::room::{self, Affiliation, MAX_SUBJECT};
use hejka_core::tr;
use tokio_xmpp::jid::{BareJid, Jid};
use tokio_xmpp::minidom::Element;
use tokio_xmpp::minidom::rxml::xml_ncname;
use tokio_xmpp::parsers::data_forms::{DataForm, DataFormType};
use tokio_xmpp::parsers::iq::Iq;
use tokio_xmpp::parsers::mam::{Fin, Query, QueryId, Result_};
use tokio_xmpp::parsers::message::{Id, Lang, Message, MessageType};
use tokio_xmpp::parsers::rsm::SetQuery;
use tokio_xmpp::parsers::stanza_id::OriginId;

use super::extras::{self, Special, Tombstone};
use super::mam::{NS_MAM, NS_SID, ids_of, valid_stable_id};
use super::muc::NS_ADMIN;
use super::omemo::Opened;
use super::services::NS_DISCO_INFO;
use super::{Pending, Session};
use crate::{Event, HistoryLine, MessageIds, NoticeKind, Outgoing};

const NS_OCCUPANT: &str = "urn:xmpp:occupant-id:0";
/// Ile ostatnich wiadomości pokoju pamięta sesja (poprawki i reakcje na starsze są pomijane).
const MAX_LOG: usize = 500;
/// Najwięcej osób z reakcjami przy jednej wiadomości.
const MAX_REACTORS: usize = 200;
/// Własne zaszyfrowane wiadomości czekające na powrót z pokoju.
const MAX_SENT: usize = 64;
/// Najwięcej członków pokoju, dla których szyfrujemy.
pub(super) const MAX_MEMBERS: usize = 200;
/// Uzupełnianie po przerwie: strony po 100 i najdłuższe czekanie.
const CATCH_PAGES: u32 = 5;
const CATCH_TIMEOUT: Duration = Duration::from_secs(20);
/// Najwięcej bieżących wiadomości wstrzymanych na czas uzupełniania.
const MAX_HELD: usize = 500;
/// Strona historii na prośbę okna.
const HISTORY_PAGE: usize = 50;

/// Możliwości pokoju z `disco#info`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Features {
    nonanonymous: bool,
    members_only: bool,
    /// Archiwum pokoju (XEP-0313).
    mam: bool,
    /// Pokój nadaje `stanza-id` i usuwa podrobione (XEP-0359 §5).
    ids: bool,
    /// Pokój nadaje `occupant-id` (XEP-0421).
    occupant_id: bool,
    /// Moderator może usuwać cudze wiadomości (XEP-0425).
    moderation: bool,
}

impl Features {
    fn of(query: &Element) -> Self {
        let has = |v: &str| {
            query
                .children()
                .any(|c| c.is("feature", NS_DISCO_INFO) && c.attr("var") == Some(v))
        };
        let mam = has(NS_MAM);
        Features {
            nonanonymous: has("muc_nonanonymous"),
            members_only: has("muc_membersonly"),
            mam,
            // XEP-0313 wymaga `stanza-id` od pokoju z archiwum.
            ids: mam || has(NS_SID),
            occupant_id: has(NS_OCCUPANT),
            moderation: has(extras::NS_MODERATE),
        }
    }

    /// OMEMO wymaga znajomości wszystkich odbiorców: pokój nieanonimowy i tylko dla członków.
    pub(super) fn omemo(&self) -> bool {
        self.nonanonymous && self.members_only
    }
}

/// Zapamiętana wiadomość pokoju.
struct Entry {
    /// Nadawca: `occupant-id` albo pseudonim ([`who_of`]); pusty – pseudonim zwolniony.
    who: String,
    own: bool,
    nick: String,
    /// Identyfikator nadawcy (`id` strofy).
    id: String,
    /// Identyfikator nadany przez pokój.
    mid: String,
    /// Początek treści – cytat zastępczy odpowiedzi.
    body: String,
    /// Wycofana albo usunięta: późniejsze poprawki i reakcje są pomijane.
    gone: bool,
}

/// Reakcje jednej osoby: kto, czy to my, zestaw.
type Reactor = (String, bool, Vec<String>);

/// Ostatnie wiadomości pokoju i reakcje na nie.
#[derive(Default)]
pub(super) struct Log {
    entries: VecDeque<Entry>,
    reactions: HashMap<String, Vec<Reactor>>,
}

impl Log {
    fn push(&mut self, e: Entry) {
        if self.entries.len() >= MAX_LOG
            && let Some(old) = self.entries.pop_front()
        {
            self.reactions.remove(&old.mid);
        }
        self.entries.push_back(e);
    }

    fn by_mid(&self, mid: &str) -> Option<&Entry> {
        self.entries.iter().rev().find(|e| e.mid == mid)
    }

    /// Wiadomość `id` wysłana przez `who`.
    fn by_sender(&self, who: &str, id: &str) -> Option<&Entry> {
        self.entries
            .iter()
            .rev()
            .find(|e| !who.is_empty() && e.who == who && e.id == id)
    }

    /// Wiadomość wycofana albo usunięta: bez treści i reakcji.
    fn remove(&mut self, mid: &str) {
        self.reactions.remove(mid);
        if let Some(e) = self.entries.iter_mut().rev().find(|e| e.mid == mid) {
            e.body.clear();
            e.gone = true;
        }
    }

    /// Ostatni identyfikator nadany przez pokój – od niego uzupełniamy po przerwie.
    fn last_mid(&self) -> Option<String> {
        self.entries.back().map(|e| e.mid.clone())
    }

    /// Zestaw reakcji osoby; wynik – co pokazać: własne albo wszystkie cudze (powtórzenia to licznik).
    fn react(&mut self, mid: &str, who: &str, own: bool, set: Vec<String>) -> Option<Vec<String>> {
        self.by_mid(mid).filter(|e| !e.gone)?;
        let all = self.reactions.entry(mid.to_owned()).or_default();
        all.retain(|(w, o, _)| w != who && !(own && *o));
        if !set.is_empty() && all.len() < MAX_REACTORS {
            all.push((who.to_owned(), own, set.clone()));
        }
        Some(if own {
            set
        } else {
            all.iter()
                .filter(|(_, o, _)| !o)
                .flat_map(|(_, _, s)| s.iter().cloned())
                .collect()
        })
    }

    /// Pseudonim zmieniony (`Some`) albo zwolniony: następna osoba o nim nie zmieni cudzych wiadomości.
    fn nick_gone(&mut self, nick: &str, new: Option<&str>) {
        let old = nick_key(nick);
        let new = new.map(nick_key).unwrap_or_default();
        for e in self.entries.iter_mut().filter(|e| e.who == old) {
            e.who.clone_from(&new);
        }
        for r in self.reactions.values_mut().flatten() {
            if r.0 == old && !new.is_empty() {
                r.0.clone_from(&new);
            }
        }
    }
}

fn nick_key(nick: &str) -> String {
    format!("n:{nick}")
}

/// Uzupełnianie wiadomości po przerwie w połączeniu; bieżące czekają, żeby zachować kolejność.
struct Catch {
    queryid: String,
    got: Vec<(String, i64, Message)>,
    held: Vec<Message>,
    pages: u32,
    since: Instant,
}

/// Prośba okna o stronę historii z archiwum pokoju.
pub(super) struct Page {
    room: BareJid,
    request: u32,
    queryid: String,
    got: Vec<(String, i64, Message)>,
}

/// Dane pokoju dla wiadomości i OMEMO (część [`super::muc::Room`]).
#[derive(Default)]
pub(super) struct Extra {
    pub(super) features: Option<Features>,
    log: Log,
    /// Prawdziwe adresy obecnych (pseudonim → adres), gdy pokój je podaje.
    people: HashMap<String, BareJid>,
    /// Członkowie, administratorzy i właściciele, także nieobecni.
    members: HashSet<BareJid>,
    /// Listy członków, na które jeszcze czekamy.
    lists_left: u8,
    /// Pokój nie podał którejś listy – nieobecnych możemy nie znać.
    lists_partial: bool,
    /// Członków jest więcej, niż przyjmujemy – szyfrowanie pominęłoby część osób.
    too_many: bool,
    /// Własne zaszyfrowane wiadomości (identyfikator, treść): kopii od pokoju to urządzenie nie odszyfruje.
    sent: VecDeque<(String, String)>,
    /// Osoby bez kluczy, o których już powiedzieliśmy.
    pub(super) warned: HashSet<BareJid>,
    catch: Option<Catch>,
    /// Po ponownym wejściu: uzupełnij od tej wiadomości.
    catch_after: Option<String>,
    /// Czas ostatniej wiadomości przed przerwą: nowsze z historii to zaległe, nie stare.
    missing_since: Option<i64>,
    last_live: Option<i64>,
}

/// Jaką historię ma przysłać pokój przy wejściu.
pub(super) enum JoinHistory {
    Last(u32),
    Since(i64),
}

impl Extra {
    /// Przed ponownym wejściem: skąd uzupełnić wiadomości z czasu przerwy.
    pub(super) fn before_rejoin(&mut self) -> JoinHistory {
        self.people.clear();
        self.missing_since = self.last_live;
        self.catch_after = self
            .log
            .last_mid()
            .filter(|_| self.features.is_some_and(|f| f.mam));
        match (self.catch_after.is_some(), self.missing_since) {
            (false, Some(t)) => JoinHistory::Since(t + 1),
            _ => JoinHistory::Last(0),
        }
    }

    /// Obecność uczestnika: adres i członkostwo. `new_nick` – zmiana pseudonimu.
    pub(super) fn occupant(
        &mut self,
        nick: &str,
        jid: Option<&str>,
        affiliation: Affiliation,
        removed: bool,
        new_nick: Option<&str>,
    ) -> Option<BareJid> {
        let jid = jid.and_then(|j| j.parse::<Jid>().ok()).map(|j| j.to_bare());
        if removed {
            let known = self.people.remove(nick);
            if let (Some(n), Some(j)) = (new_nick, known.or(jid.clone())) {
                self.people.insert(n.to_owned(), j);
            }
            self.log.nick_gone(nick, new_nick);
        } else if let Some(j) = &jid
            && self.people.len() < room::MAX_OCCUPANTS
        {
            self.people.insert(nick.to_owned(), j.clone());
        }
        if let Some(j) = &jid
            && new_nick.is_none()
        {
            self.member(j.clone(), affiliation, removed);
        }
        jid
    }

    fn member(&mut self, jid: BareJid, affiliation: Affiliation, removed: bool) {
        let gone = match affiliation {
            // Obecny bez przynależności (np. tuż po zaproszeniu) też czyta pokój.
            Affiliation::None => removed,
            Affiliation::Outcast => true,
            _ => false,
        };
        if gone {
            self.members.remove(&jid);
        } else if self.members.contains(&jid) || self.members.len() < MAX_MEMBERS {
            self.members.insert(jid);
        } else {
            self.too_many = true;
        }
    }

    /// Odbiorcy zaszyfrowanej wiadomości poza `me`; `None` – listy członków jeszcze nie przyszły.
    pub(super) fn recipients(&self, me: &BareJid) -> Option<Vec<BareJid>> {
        (self.features.is_some() && self.lists_left == 0).then(|| {
            let mut v: Vec<BareJid> = self.members.iter().filter(|j| *j != me).cloned().collect();
            v.sort();
            v
        })
    }

    pub(super) fn has_member(&self, jid: &BareJid) -> bool {
        self.members.contains(jid)
    }

    pub(super) fn omemo(&self) -> bool {
        self.features.is_some_and(|f| f.omemo())
    }

    /// Nie wszystkich nieobecnych członków znamy: pokój nie podał list.
    pub(super) fn partial(&self) -> bool {
        self.lists_partial
    }

    pub(super) fn too_many(&self) -> bool {
        self.too_many
    }
}

fn attr<'a>(m: &'a Message, name: &str, ns: &str) -> Option<&'a str> {
    m.payloads
        .iter()
        .find(|p| p.is(name, ns))
        .and_then(|p| p.attr("id"))
        .filter(|i| valid_stable_id(i))
}

/// Klucz nadawcy wiadomości: `occupant-id`, gdy nadaje go pokój, inaczej pseudonim.
fn who_of(m: &Message, nick: &str, f: &Features) -> String {
    match attr(m, "occupant-id", NS_OCCUPANT).filter(|_| f.occupant_id) {
        Some(id) => format!("o:{id}"),
        None => nick_key(nick),
    }
}

/// Losowy identyfikator wiadomości (poprawki i odpowiedzi wskazują go także po ponownym uruchomieniu).
fn message_id() -> String {
    use ring::rand::SecureRandom;
    let mut b = [0u8; 12];
    if ring::rand::SystemRandom::new().fill(&mut b).is_err() {
        return format!("hk-{:?}", Instant::now()).replace(|c: char| !c.is_ascii_graphic(), "");
    }
    b.iter()
        .fold("hk-".to_owned(), |s, x| s + &format!("{x:02x}"))
}

impl Session {
    // ---------------------------------------------------------------- możliwości i członkowie

    pub(super) async fn room_query_info(&mut self, room: &BareJid) {
        let to = Jid::from(room.clone());
        let id = self.track(Pending::RoomInfo(room.clone()), Some(to.clone()));
        self.send(Iq::Get {
            from: None,
            to: Some(to),
            id,
            payload: Element::builder("query", NS_DISCO_INFO).build(),
        })
        .await;
    }

    /// Odpowiedź `disco#info` pokoju; `None` – odmowa (zostają poprzednie dane albo żadne możliwości).
    pub(super) async fn room_info(&mut self, room: BareJid, payload: Option<Element>) {
        let Some(r) = self.rooms.get_mut(&room) else {
            return;
        };
        let new = payload
            .filter(|p| p.is("query", NS_DISCO_INFO))
            .map(|p| Features::of(&p))
            .or(r.extra.features)
            .unwrap_or_default();
        r.extra.features = Some(new);
        if r.joined {
            self.room_features_ready(&room).await;
        }
    }

    /// Jesteśmy w pokoju i znamy jego możliwości: zgłoszenie aplikacji i listy członków dla OMEMO.
    pub(super) async fn room_features_ready(&mut self, room: &BareJid) {
        let Some(f) = self.rooms.get(room).and_then(|r| r.extra.features) else {
            return;
        };
        self.emit(Event::RoomFeatures {
            room: room.to_string(),
            omemo: f.omemo(),
            history: f.mam,
            changes: f.ids,
            moderation: f.moderation && f.ids,
        });
        if f.omemo() {
            self.room_query_members(room).await;
        } else if let Some(r) = self.rooms.get_mut(room) {
            r.extra.lists_left = 0;
        }
        self.omemo_progress().await;
    }

    async fn room_query_members(&mut self, room: &BareJid) {
        let Some(r) = self.rooms.get_mut(room) else {
            return;
        };
        let wanted = [Affiliation::Owner, Affiliation::Admin, Affiliation::Member];
        r.extra.lists_left = wanted.len() as u8;
        r.extra.lists_partial = false;
        r.extra.too_many = false;
        let to = Jid::from(room.clone());
        for a in wanted {
            let id = self.track(Pending::RoomMembers(room.clone(), a), Some(to.clone()));
            let item = Element::builder("item", NS_ADMIN)
                .attr(xml_ncname!("affiliation").into(), a.as_str())
                .build();
            self.send(Iq::Get {
                from: None,
                to: Some(to.clone()),
                id,
                payload: Element::builder("query", NS_ADMIN).append(item).build(),
            })
            .await;
        }
    }

    /// Lista osób z przynależnością; `None` – pokój jej nie podał (zostają obecni).
    pub(super) async fn room_members(
        &mut self,
        room: BareJid,
        a: Affiliation,
        payload: Option<Element>,
    ) {
        let Some(r) = self.rooms.get_mut(&room) else {
            return;
        };
        r.extra.lists_left = r.extra.lists_left.saturating_sub(1);
        match payload.filter(|p| p.is("query", NS_ADMIN)) {
            Some(q) => {
                for item in q.children().filter(|c| c.is("item", NS_ADMIN)) {
                    if let Some(j) = item.attr("jid").and_then(|j| j.parse::<Jid>().ok()) {
                        r.extra.member(j.to_bare(), a, false);
                    }
                }
            }
            None => r.extra.lists_partial = true,
        }
        self.omemo_progress().await;
    }

    /// Wiadomość od samego pokoju: zmiana ustawień (kody XEP-0045 §15.6) albo członkostwa nieobecnego.
    async fn room_service_message(&mut self, room: &BareJid, m: &Message) {
        let Some(user) = m.payloads.iter().find_map(super::muc::muc_user) else {
            return;
        };
        if let (Some(jid), Some(r)) = (
            user.jid.as_deref().and_then(|j| j.parse::<Jid>().ok()),
            self.rooms.get_mut(room),
        ) {
            r.extra.member(jid.to_bare(), user.affiliation, true);
        }
        if user
            .codes
            .iter()
            .any(|c| matches!(c, 104 | 172 | 173 | 174))
        {
            self.room_query_info(room).await;
        }
    }

    // ---------------------------------------------------------------- odbiór

    /// Wiadomość `groupchat` z pokoju, w którym jesteśmy.
    pub(super) async fn groupchat_in(&mut self, room: BareJid, m: Message) {
        if m.from.as_ref().is_some_and(|f| f.resource().is_none()) {
            self.room_service_message(&room, &m).await;
        }
        if let Some(c) = self
            .rooms
            .get_mut(&room)
            .and_then(|r| r.extra.catch.as_mut())
            && c.held.len() < MAX_HELD
        {
            c.held.push(m);
            return;
        }
        self.groupchat_apply(&room, m, None);
    }

    /// Odszyfrowanie wiadomości pokoju. Własna z tego urządzenia ma treść w [`Extra::sent`].
    fn room_open(&mut self, room: &BareJid, nick: &str, m: &mut Message, old: bool) -> Opened {
        let Some(enc) = super::omemo::encrypted_of(m) else {
            let me = self.me.clone();
            return self.omemo_open(m, &me, old); // zwykła albo uszkodzona
        };
        let Some(r) = self.rooms.get(room) else {
            return Opened::Drop;
        };
        let own = r.nick == nick;
        if own && self.omemo.is_mine(enc.sid) {
            let id = ids_of(m, room).mid;
            let Some((_, body)) = r
                .extra
                .sent
                .iter()
                .find(|(i, _)| !id.is_empty() && *i == id)
            else {
                return Opened::Drop;
            };
            let body = body.clone();
            super::omemo::set_body(m, body);
            return Opened::Decrypted { trusted: true };
        }
        let sender = if own {
            Some(self.me.clone())
        } else {
            r.extra
                .people
                .get(nick)
                .cloned()
                // Nadawcy już nie ma w pokoju: członek z takim urządzeniem. Klucz sesji i tak sprawdza,
                // czy to on – pomyłka skończy się błędem, nie cudzą treścią.
                .or_else(|| self.omemo.owner_of(enc.sid, &r.extra.members))
        };
        match sender {
            Some(s) => {
                let opened = self.omemo_open(m, &s, old);
                if matches!(opened, Opened::Decrypted { .. }) {
                    self.omemo.seen_device(&s, enc.sid);
                }
                opened
            }
            None if old => Opened::Drop,
            None => {
                super::omemo::set_body(
                    m,
                    tr!("🔒 Nie udało się odszyfrować wiadomości OMEMO: nieznany nadawca"),
                );
                Opened::Failed
            }
        }
    }

    /// Wiadomość bieżąca albo z archiwum pokoju (`archived`: identyfikator i czas) – zdarzenia aplikacji.
    fn groupchat_apply(&mut self, room: &BareJid, mut m: Message, archived: Option<(String, i64)>) {
        let nick = m
            .from
            .as_ref()
            .and_then(|f| f.resource())
            .map(|r| contact::clean_text(r.as_str(), room::MAX_NICK))
            .unwrap_or_default();
        let Some(r) = self.rooms.get(room) else {
            return;
        };
        let f = r.extra.features.unwrap_or_default();
        let own = !nick.is_empty() && r.nick == nick;
        let time = archived
            .as_ref()
            .map(|(_, t)| *t)
            .or_else(|| super::muc::delay_time(&m));
        let missed = archived.is_some()
            || time
                .zip(r.extra.missing_since)
                .is_some_and(|(t, since)| t > since);
        let mut ids = ids_of(&m, room);
        if !f.ids {
            ids.sid.clear();
        }
        if let Some((id, _)) = &archived {
            ids.sid.clone_from(id);
        }
        let who = who_of(&m, &nick, &f);
        if self.extras.retraction {
            // Usunięcie przez moderatora – wyłącznie od samego pokoju. Pusty `nick` to za mało: tak samo
            // wygląda uczestnik z pseudonimem z samych znaków sterujących.
            if m.from.as_ref().is_some_and(|f| f.resource().is_none())
                && let Some((id, reason)) = extras::moderation(&m)
            {
                return self.room_removed(room, id, Some(reason), None);
            }
            // Ślad po usuniętej wiadomości – tylko z archiwum pokoju.
            if let Some((sid, time)) = &archived
                && !nick.is_empty()
                && let Some(t) = extras::tombstone(&m)
            {
                let entry = Entry {
                    who,
                    own,
                    nick,
                    id: ids.mid,
                    mid: sid.clone(),
                    body: String::new(),
                    gone: true,
                };
                return self.room_tombstone(room, entry, *time, t);
            }
        }
        // Ta sama wiadomość drugi raz (historia przy wejściu i archiwum pokoju).
        if !ids.sid.is_empty() && r.extra.log.by_mid(&ids.sid).is_some() {
            return;
        }
        let opened = self.room_open(room, &nick, &mut m, time.is_some());
        if matches!(opened, Opened::Drop) {
            return;
        }
        if let Some(r) = self.rooms.get_mut(room) {
            let t = time.unwrap_or_else(|| chrono::Utc::now().timestamp());
            r.extra.last_live = r.extra.last_live.max(Some(t));
        }
        let room_s = room.to_string();
        if !nick.is_empty()
            && let Some(sp) = extras::special(&m, &self.extras)
            && self.room_special(room, sp, &who, own)
        {
            return;
        }
        let (mut extra, body) = extras::extra_of(&m, &self.extras);
        let Some((body, truncated)) = body else {
            if let Some((_, subject)) = m.get_best_subject(vec!["pl", ""])
                && archived.is_none()
            {
                let subject = contact::clean_status(subject)
                    .chars()
                    .take(MAX_SUBJECT)
                    .collect();
                self.emit(Event::RoomSubject {
                    room: room_s,
                    nick,
                    subject,
                });
            }
            return;
        };
        extra.markable = false;
        extra.missed = missed;
        (extra.encrypted, extra.untrusted) = opened.marks();
        // Pokój bez stałych identyfikatorów: aplikacja nie dostaje żadnego, więc nie proponuje zmian.
        let mid = ids.sid.clone();
        if !mid.is_empty()
            && !nick.is_empty()
            && let Some(r) = self.rooms.get_mut(room)
        {
            r.extra.log.push(Entry {
                who,
                own,
                nick: nick.clone(),
                id: ids.mid,
                mid: mid.clone(),
                body: body.chars().take(200).collect(),
                gone: false,
            });
        }
        let read = !own && self.mds_note(&room_s, &mid) && time.is_some();
        // Zaległa, ale przeczytana już na innym urządzeniu – jak historia.
        extra.missed &= !read;
        self.emit(Event::RoomMessage {
            room: room_s,
            nick,
            body,
            time,
            truncated,
            ids: MessageIds {
                sid: mid.clone(),
                mid,
            },
            extra,
        });
    }

    /// Wiadomość `id` usunięta z pokoju. Nieznanej sesji nie pomijamy tutaj: może być w archiwum programu.
    fn room_removed(
        &mut self,
        room: &BareJid,
        id: String,
        moderated: Option<String>,
        line: Option<Box<HistoryLine>>,
    ) {
        if let Some(r) = self.rooms.get_mut(room) {
            r.extra.log.remove(&id);
        }
        self.emit(Event::RoomMessageRemoved {
            room: room.to_string(),
            id,
            moderated,
            line,
        });
    }

    /// Ślad po usuniętej wiadomości przy uzupełnianiu po przerwie.
    fn room_tombstone(&mut self, room: &BareJid, e: Entry, time: i64, t: Tombstone) {
        let Some(r) = self.rooms.get_mut(room) else {
            return;
        };
        let log = &mut r.extra.log;
        // Ślad po poprawce to ta sama wiadomość co pierwotna – bez osobnego wiersza.
        if let Some(first) = &t.replaces {
            let id = log
                .by_sender(&e.who, first)
                .map_or(e.mid, |first| first.mid.clone());
            return self.room_removed(room, id, t.moderated, None);
        }
        let line = tombstone_line(&e, time, &t);
        let id = e.mid.clone();
        if log.by_mid(&id).is_none() {
            log.push(e);
        }
        self.room_removed(room, id, t.moderated, Some(Box::new(line)));
    }

    /// Prośba moderatora o usunięcie cudzej wiadomości ([`crate::Command::ModerateMessage`]). Wiadomość
    /// znika dopiero, gdy pokój to ogłosi wszystkim.
    pub(super) async fn room_moderate(&mut self, room: &str, id: &str, reason: &str) {
        let Some(room) = self.joined_room(room) else {
            return;
        };
        let able = self.rooms[&room]
            .extra
            .features
            .is_some_and(|f| f.moderation && f.ids);
        if !able || !valid_stable_id(id) {
            return self.emit(Event::RoomError {
                room: room.to_string(),
                text: tr!("Ten pokój nie pozwala usuwać wiadomości"),
            });
        }
        let reason = contact::clean_text(reason, extras::MAX_MODERATION_REASON);
        let payload = extras::moderate(id, &reason);
        let to = Jid::from(room.clone());
        let id = self.track(Pending::Moderate(room), Some(to.clone()));
        self.send(Iq::Set {
            from: None,
            to: Some(to),
            id,
            payload,
        })
        .await;
    }

    /// Zmiana wcześniejszej wiadomości; `false` – nie znamy jej (poprawka jest wtedy zwykłą wiadomością).
    fn room_special(&mut self, room: &BareJid, sp: Special, who: &str, own: bool) -> bool {
        let Some(r) = self.rooms.get_mut(room) else {
            return true;
        };
        let log = &mut r.extra.log;
        let peer = room.to_string();
        let ev = match sp {
            Special::Displayed(_) => return true,
            // Uczestnik podszywa się pod pokój.
            Special::Moderated => return true,
            Special::Corrected {
                replaces,
                body,
                styles,
            } => {
                let Some(e) = log.by_sender(who, &replaces) else {
                    return false;
                };
                if e.gone {
                    return true;
                }
                Event::Corrected {
                    peer,
                    incoming: !own,
                    replaces: e.mid.clone(),
                    body,
                    styles,
                }
            }
            Special::Retracted(id) => {
                // Wycofać może tylko nadawca.
                if !log.by_mid(&id).is_some_and(|e| e.who == who) {
                    return true;
                }
                log.remove(&id);
                Event::Retracted {
                    peer,
                    incoming: !own,
                    id,
                }
            }
            Special::Reacted { id, reactions } => {
                let Some(reactions) = log.react(&id, who, own, reactions) else {
                    return true;
                };
                Event::Reacted {
                    peer,
                    incoming: !own,
                    id,
                    reactions,
                }
            }
        };
        self.emit(ev);
        true
    }

    // ---------------------------------------------------------------- wysyłanie

    /// Wiadomość do pokoju: z szyfrowaniem przez kolejkę OMEMO, inaczej od razu.
    pub(super) async fn room_send(&mut self, room: &BareJid, mut msg: Message) {
        let id = msg.id.get_or_insert_with(|| Id(message_id())).0.clone();
        if !msg.payloads.iter().any(|p| p.is("origin-id", NS_SID)) {
            msg.payloads.push(OriginId { id: id.clone() }.into());
        }
        if self.omemo.enabled_for(room)
            && let Some(body) = msg.bodies.values().next().cloned()
            && let Some(r) = self.rooms.get_mut(room)
        {
            if r.extra.sent.len() >= MAX_SENT {
                r.extra.sent.pop_front();
            }
            r.extra.sent.push_back((id, body));
        }
        if !self.omemo_send(&msg).await {
            self.send(msg).await;
        }
    }

    /// Zmiana albo odpowiedź w pokoju: identyfikatory aplikacji na sieciowe. `None` – nie da się (komunikat
    /// już poszedł). Drugi element – adres autora wiadomości, na którą odpowiadamy.
    pub(super) fn room_outgoing(&self, room: &BareJid, kind: Outgoing) -> Option<(Outgoing, Jid)> {
        let to = Jid::from(room.clone());
        let r = self.rooms.get(room)?;
        let target = match &kind {
            Outgoing::Reply { reply_to, .. } => reply_to,
            Outgoing::Correction { replaces, .. } => replaces,
            Outgoing::Retraction { target } | Outgoing::Reactions { target, .. } => target,
            Outgoing::Displayed { .. } => return None, // w pokoju nie wysyłamy
        };
        let Some(e) = r.extra.log.by_mid(target) else {
            self.emit(Event::Error(tr!(
                "Tej wiadomości pokoju nie można już zmienić"
            )));
            return None;
        };
        let own_only = matches!(
            kind,
            Outgoing::Correction { .. } | Outgoing::Retraction { .. }
        );
        if own_only && !e.own {
            self.emit(Event::Error(tr!("To nie jest Twoja wiadomość")));
            return None;
        }
        Some(match kind {
            Outgoing::Reply { body, reply_to, .. } => (
                Outgoing::Reply {
                    body,
                    reply_to,
                    quote: e.body.clone(),
                },
                format!("{room}/{}", e.nick).parse().unwrap_or(to),
            ),
            Outgoing::Correction { body, .. } => (
                Outgoing::Correction {
                    body,
                    replaces: e.id.clone(),
                },
                to,
            ),
            other => (other, to),
        })
    }

    // ---------------------------------------------------------------- archiwum pokoju (MAM)

    async fn room_mam_query(
        &mut self,
        room: &BareJid,
        kind: Pending,
        queryid: &str,
        set: SetQuery,
    ) {
        let to = Jid::from(room.clone());
        let id = self.track(kind, Some(to.clone()));
        let query = Query {
            queryid: Some(QueryId(queryid.to_owned())),
            node: None,
            form: Some(DataForm::new(DataFormType::Submit, NS_MAM, Vec::new())),
            set: Some(set),
            flip_page: false,
        };
        self.send(Iq::from_set(id, query).with_to(to)).await;
    }

    /// Po ponownym wejściu: wiadomości z czasu przerwy.
    pub(super) async fn room_catch_up(&mut self, room: &BareJid) {
        let queryid = self.new_id();
        let Some(r) = self.rooms.get_mut(room) else {
            return;
        };
        let Some(after) = r.extra.catch_after.take() else {
            return;
        };
        r.extra.catch = Some(Catch {
            queryid,
            got: Vec::new(),
            held: Vec::new(),
            pages: 0,
            since: Instant::now(),
        });
        self.room_catch_page(room, after).await;
    }

    async fn room_catch_page(&mut self, room: &BareJid, after: String) {
        let Some(c) = self
            .rooms
            .get_mut(room)
            .and_then(|r| r.extra.catch.as_mut())
        else {
            return;
        };
        c.pages += 1;
        let queryid = c.queryid.clone();
        let set = SetQuery {
            max: Some(super::mam::PAGE),
            after: Some(after),
            before: None,
            index: None,
        };
        self.room_mam_query(room, Pending::RoomCatch(room.clone()), &queryid, set)
            .await;
    }

    /// Strona uzupełniania; `None` – błąd (zostaje to, co przyszło).
    pub(super) async fn room_catch_result(&mut self, room: BareJid, payload: Option<Element>) {
        let fin = payload.and_then(|p| Fin::try_from(p).ok());
        let next = fin
            .filter(|f| !f.complete)
            .and_then(|f| f.set.last)
            .filter(|l| valid_stable_id(l));
        let more = self
            .rooms
            .get(&room)
            .and_then(|r| r.extra.catch.as_ref())
            .is_some_and(|c| c.pages < CATCH_PAGES);
        match next {
            Some(after) if more => self.room_catch_page(&room, after).await,
            _ => self.room_catch_end(&room),
        }
    }

    /// Koniec uzupełniania: zaległe wiadomości, potem wstrzymane bieżące.
    pub(super) fn room_catch_end(&mut self, room: &BareJid) {
        let Some(c) = self.rooms.get_mut(room).and_then(|r| r.extra.catch.take()) else {
            return;
        };
        for (id, time, m) in c.got {
            self.groupchat_apply(room, m, Some((id, time)));
        }
        for m in c.held {
            self.groupchat_apply(room, m, None);
        }
    }

    /// Co okres: pokój, który nie odpowiada na pytanie o archiwum, nie może wstrzymać rozmowy.
    pub(super) fn room_catch_tick(&mut self) {
        let late: Vec<BareJid> = self
            .rooms
            .iter()
            .filter(|(_, r)| {
                r.extra
                    .catch
                    .as_ref()
                    .is_some_and(|c| c.since.elapsed() >= CATCH_TIMEOUT)
            })
            .map(|(j, _)| j.clone())
            .collect();
        for room in late {
            self.room_catch_end(&room);
        }
    }

    /// Prośba okna o starsze wiadomości ([`crate::Command::RequestHistory`]).
    pub(super) async fn room_history(&mut self, request: u32, jid: &str, before: &str) {
        let fail = |s: &Self, text: String| {
            s.emit(Event::HistoryPage {
                request,
                result: Err(text),
            });
        };
        let room = jid
            .parse::<BareJid>()
            .ok()
            .filter(|r| self.rooms.get(r).is_some_and(|r| r.joined));
        let Some(room) = room else {
            return fail(self, tr!("Nie jesteś w tym pokoju"));
        };
        if !self.rooms[&room].extra.features.is_some_and(|f| f.mam) {
            return fail(self, tr!("Ten pokój nie ma archiwum na serwerze"));
        }
        if let Some(old) = self.room_page.take() {
            let request = old.request;
            self.emit(Event::HistoryPage {
                request,
                result: Err(tr!("Prośbę zastąpiła następna")),
            });
        }
        let queryid = self.new_id();
        self.room_page = Some(Page {
            room: room.clone(),
            request,
            queryid: queryid.clone(),
            got: Vec::new(),
        });
        // Pusty `before` – ostatnia strona archiwum.
        let before = Some(before).filter(|b| valid_stable_id(b)).unwrap_or("");
        let set = SetQuery {
            max: Some(HISTORY_PAGE),
            after: None,
            before: Some(before.to_owned()),
            index: None,
        };
        self.room_mam_query(&room, Pending::RoomHistory(request), &queryid, set)
            .await;
    }

    pub(super) fn room_history_result(&mut self, request: u32, result: Result<Element, String>) {
        let Some(page) = self.room_page.take_if(|p| p.request == request) else {
            return;
        };
        let result = result.map(|p| {
            let more = Fin::try_from(p).is_ok_and(|f| !f.complete);
            let lines = self.room_page_lines(&page);
            // Strona z samymi zaszyfrowanymi: dalej okno sięga do archiwum programu.
            let more = more && !lines.is_empty();
            (lines, more)
        });
        self.emit(Event::HistoryPage { request, result });
    }

    /// Wiersze strony historii ze zmianami zapisanymi na tej stronie.
    fn room_page_lines(&self, page: &Page) -> Vec<HistoryLine> {
        let Some(r) = self.rooms.get(&page.room) else {
            return Vec::new();
        };
        let f = r.extra.features.unwrap_or_default();
        // Wiersze i dziennik mają te same pozycje: `log` wyszukuje, `lines` zbiera wynik.
        let mut log = Log::default();
        let mut lines: Vec<HistoryLine> = Vec::new();
        for (sid, time, m) in &page.got {
            // Zaszyfrowane: klucz działa raz, więc przeczytane są już w archiwum programu, a nieprzeczytane
            // przepadłyby tutaj przed zapisaniem.
            if super::omemo::encrypted_of(m).is_some() {
                continue;
            }
            if self.extras.retraction
                && m.from.as_ref().is_some_and(|f| f.resource().is_none())
                && let Some((id, reason)) = extras::moderation(m)
            {
                log.remove(&id);
                if let Some(l) = lines.iter_mut().find(|l| l.ids.mid == id) {
                    remove_line(l, Some(reason.clone()));
                }
                self.emit(Event::RoomMessageRemoved {
                    room: page.room.to_string(),
                    id,
                    moderated: Some(reason),
                    line: None,
                });
                continue;
            }
            let Some(nick) = m
                .from
                .as_ref()
                .and_then(|f| f.resource())
                .map(|n| contact::clean_text(n.as_str(), room::MAX_NICK))
                .filter(|n| !n.is_empty())
            else {
                continue;
            };
            let own = r.nick == nick;
            let who = who_of(m, &nick, &f);
            let find = |lines: &mut Vec<HistoryLine>, mid: &str| {
                lines.iter().position(|l| l.ids.mid == mid)
            };
            if self.extras.retraction
                && let Some(t) = extras::tombstone(m)
            {
                let e = Entry {
                    who,
                    own,
                    nick,
                    id: ids_of(m, &page.room).mid,
                    mid: sid.clone(),
                    body: String::new(),
                    gone: true,
                };
                let first = t.replaces.as_ref().map(|first| {
                    log.by_sender(&e.who, first)
                        .map_or(e.mid.clone(), |x| x.mid.clone())
                });
                let id = first.clone().unwrap_or_else(|| e.mid.clone());
                if first.is_none() {
                    lines.push(tombstone_line(&e, *time, &t));
                    log.push(e);
                } else if let Some(i) = find(&mut lines, &id) {
                    remove_line(&mut lines[i], t.moderated.clone());
                    log.remove(&id);
                }
                // Treść może być już w oknie albo w archiwum programu.
                self.emit(Event::RoomMessageRemoved {
                    room: page.room.to_string(),
                    id,
                    moderated: t.moderated,
                    line: None,
                });
                continue;
            }
            match extras::special(m, &self.extras) {
                Some(Special::Displayed(_) | Special::Moderated) => continue,
                Some(Special::Corrected {
                    replaces,
                    body,
                    styles,
                }) => {
                    if let Some(i) = log
                        .by_sender(&who, &replaces)
                        .and_then(|e| find(&mut lines, &e.mid))
                    {
                        if !lines[i].retracted {
                            lines[i].body = body;
                            lines[i].styles = styles;
                        }
                        continue;
                    }
                }
                Some(Special::Retracted(id)) => {
                    if log.by_mid(&id).is_some_and(|e| e.who == who)
                        && let Some(i) = find(&mut lines, &id)
                    {
                        lines.remove(i);
                    }
                    continue;
                }
                Some(Special::Reacted { id, reactions }) => {
                    if let Some(all) = log.react(&id, &who, own, reactions)
                        && let Some(i) = find(&mut lines, &id)
                    {
                        if own {
                            lines[i].my_reactions = all;
                        } else {
                            lines[i].their_reactions = all;
                        }
                    }
                    continue;
                }
                None => {}
            }
            let (extra, body) = extras::extra_of(m, &self.extras);
            let Some((body, _)) = body else {
                continue;
            };
            log.push(Entry {
                who,
                own,
                nick: nick.clone(),
                id: ids_of(m, &page.room).mid,
                mid: sid.clone(),
                body: String::new(),
                gone: false,
            });
            lines.push(HistoryLine {
                incoming: !own,
                nick,
                body,
                time: *time,
                ids: MessageIds {
                    sid: sid.clone(),
                    mid: sid.clone(),
                },
                styles: extra.styles,
                reply: crate::ReplyTo {
                    id: extra.reply_to,
                    text: extra.reply_text,
                },
                ..Default::default()
            });
        }
        lines
    }

    /// Wynik z archiwum pokoju. `true` – obsłużony (tylko od pokoju, o który pytaliśmy).
    pub(super) fn room_mam_in(&mut self, m: &Message) -> bool {
        let Some(from) = m.from.as_ref().filter(|f| f.resource().is_none()) else {
            return false;
        };
        let room = from.to_bare();
        let Some(r) = self.rooms.get_mut(&room) else {
            return false;
        };
        let Some(el) = m.payloads.iter().find(|p| p.is("result", NS_MAM)) else {
            return false;
        };
        let Ok(res) = Result_::try_from(el.clone()) else {
            return true;
        };
        let now = chrono::Utc::now().timestamp();
        let time = res.forwarded.delay.as_ref().map(|d| d.stamp.0.timestamp());
        let Some(time) = time.filter(|t| *t <= now + super::MAX_CLOCK_SKEW) else {
            return true;
        };
        let inner = res.forwarded.message;
        // Archiwum pokoju mówi tylko za siebie.
        if !valid_stable_id(&res.id)
            || inner.type_ != MessageType::Groupchat
            || inner.from.as_ref().map(|f| f.to_bare()) != Some(room.clone())
        {
            return true;
        }
        let queryid = res.queryid.map(|q| q.0);
        let item = (res.id, time.min(now), inner);
        if let Some(c) = r.extra.catch.as_mut()
            && queryid.as_deref() == Some(&c.queryid)
        {
            if c.got.len() < CATCH_PAGES as usize * super::mam::PAGE {
                c.got.push(item);
            }
        } else if let Some(p) = self.room_page.as_mut()
            && p.room == room
            && queryid.as_deref() == Some(&p.queryid)
            && p.got.len() < HISTORY_PAGE * 2
        {
            p.got.push(item);
        }
        true
    }

    /// Osoby bez kluczy OMEMO w pokoju – raz na osobę, wierszem w rozmowie.
    pub(super) fn room_omemo_warn(&mut self, room: &BareJid, without: &[BareJid]) {
        let Some(r) = self.rooms.get_mut(room) else {
            return;
        };
        let mut notes = Vec::new();
        if r.extra.partial() && r.extra.warned.insert(room.clone()) {
            notes.push(tr!(
                "Pokój nie podał listy członków – nieobecni mogą nie odczytać zaszyfrowanych wiadomości"
            ));
        }
        let new: Vec<String> = without
            .iter()
            .filter(|j| r.extra.warned.insert((*j).clone()))
            .map(|j| j.to_string())
            .collect();
        if !new.is_empty() {
            notes.push(tr!(
                "Zaszyfrowanych wiadomości nie odczytają (brak kluczy OMEMO): {list}",
                list = new.join(", ")
            ));
        }
        for text in notes {
            self.emit(Event::RoomNotice {
                room: room.to_string(),
                text,
                kind: NoticeKind::Info,
                nick: None,
            });
        }
    }
}

/// Wiersz historii bez treści: wiadomość wycofana albo usunięta przez moderatora.
fn remove_line(l: &mut HistoryLine, moderated: Option<String>) {
    l.body.clear();
    l.styles.clear();
    l.their_reactions.clear();
    l.my_reactions.clear();
    l.retracted = true;
    l.moderated = moderated;
}

fn tombstone_line(e: &Entry, time: i64, t: &Tombstone) -> HistoryLine {
    HistoryLine {
        incoming: !e.own,
        nick: e.nick.clone(),
        time,
        ids: MessageIds {
            sid: e.mid.clone(),
            mid: e.mid.clone(),
        },
        retracted: true,
        moderated: t.moderated.clone(),
        ..Default::default()
    }
}

/// Wiadomość `groupchat` z treścią i losowym identyfikatorem.
pub(super) fn groupchat(room: &BareJid, body: String) -> Message {
    let mut m = Message::new_with_type(MessageType::Groupchat, Some(Jid::from(room.clone())));
    m.id = Some(Id(message_id()));
    m.bodies.insert(Lang(String::new()), body);
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(nick: &str, id: &str, mid: &str) -> Entry {
        Entry {
            who: nick_key(nick),
            own: false,
            nick: nick.into(),
            id: id.into(),
            mid: mid.into(),
            body: String::new(),
            gone: false,
        }
    }

    #[test]
    fn features_need_both_conditions_for_omemo() {
        let info = |vars: &[&str]| {
            let f: String = vars
                .iter()
                .map(|v| format!("<feature var='{v}'/>"))
                .collect();
            Features::of(
                &format!("<query xmlns='{NS_DISCO_INFO}'>{f}</query>")
                    .parse()
                    .unwrap(),
            )
        };
        assert!(info(&["muc_nonanonymous", "muc_membersonly"]).omemo());
        assert!(!info(&["muc_nonanonymous", "muc_open"]).omemo());
        assert!(!info(&["muc_semianonymous", "muc_membersonly"]).omemo());
        assert!(info(&[NS_MAM]).ids && !info(&["muc_open"]).ids);
    }

    #[test]
    fn reactions_are_counted_per_person() {
        let mut log = Log::default();
        log.push(entry("Ola", "a", "s1"));
        let r = |s: &str| vec![s.to_owned()];
        assert_eq!(log.react("s1", "n:Ewa", false, r("👍")), Some(r("👍")));
        assert_eq!(log.react("s1", "n:Jan", true, r("👍")), Some(r("👍")));
        let two = Some(vec!["👍".to_owned(), "👍".to_owned()]);
        assert_eq!(log.react("s1", "n:Adam", false, r("👍")), two);
        // Nowy zestaw tej samej osoby zastępuje poprzedni; pusty – wycofuje.
        assert_eq!(log.react("s1", "n:Ewa", false, Vec::new()), Some(r("👍")));
        assert_eq!(log.react("obca", "n:Ewa", false, r("👍")), None);
        log.remove("s1");
        assert_eq!(log.react("s1", "n:Ewa", false, r("👍")), None);
    }

    #[test]
    fn freed_nick_does_not_inherit_messages() {
        let mut log = Log::default();
        log.push(entry("Ola", "a", "s1"));
        assert!(log.by_sender("n:Ola", "a").is_some() && log.by_sender("n:Ewa", "a").is_none());
        log.nick_gone("Ola", Some("Olka"));
        assert!(log.by_sender("n:Ola", "a").is_none() && log.by_sender("n:Olka", "a").is_some());
        log.nick_gone("Olka", None);
        assert!(log.by_sender("n:Olka", "a").is_none() && log.by_sender("", "a").is_none());
        // Reakcja i odpowiedź nadal znajdują wiadomość po identyfikatorze pokoju.
        assert!(log.by_mid("s1").is_some());
    }

    #[test]
    fn member_list_follows_affiliations() {
        let mut x = Extra {
            features: Some(Features::default()),
            ..Default::default()
        };
        let me: BareJid = "jan@x".parse().unwrap();
        x.occupant("Ola", Some("ola@x/Dom"), Affiliation::Member, false, None);
        x.occupant("Jan", Some("jan@x/Dom"), Affiliation::Owner, false, None);
        assert_eq!(
            x.recipients(&me).unwrap(),
            ["ola@x".parse::<BareJid>().unwrap()]
        );
        // Wyjście członka nie odbiera mu wiadomości, wyrzucenie z członków – tak.
        x.occupant("Ola", Some("ola@x/Dom"), Affiliation::Member, true, None);
        assert!(x.has_member(&"ola@x".parse().unwrap()));
        x.occupant("Ola", Some("ola@x/Dom"), Affiliation::None, true, None);
        assert!(x.recipients(&me).unwrap().is_empty());
        x.lists_left = 1;
        assert!(x.recipients(&me).is_none());
    }
}
