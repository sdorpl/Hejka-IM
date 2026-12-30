//! Stan sieciowy aplikacji niezależny od Tauri: lista kontaktów wszystkich kont, stany połączeń,
//! otwarte rozmowy i prośby o autoryzację. [`Model::apply`] zamienia zdarzenie połączenia na
//! zmiany stanu i listę zdarzeń dla okien ([`Ui`]) – dzięki temu całość ma testy bez okna.
//!
//! Grupa „Spoza listy” dla nadawców spoza listy kontaktów – na podstawie AQQ-RS
//! (`app/src/net.rs`, `STRANGERS`), MIT.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use hejka_core::account::AccountId;
use hejka_core::chat_state::ChatStates;
use hejka_core::contact::{Availability, ChatState, Contact, Subscription};
use hejka_core::events::{EventKind, EventKinds, Events};
use hejka_core::media::MediaMark;
use hejka_core::recent::{Bump, Note, Recent, RecentKind};
use hejka_core::room::{Form, Occupant, Role};
use hejka_core::roster::{NowPlaying, RosterModel};
use hejka_xmpp::{Event, NoticeKind};
use serde::Serialize;

/// Grupa nadawców spoza listy kontaktów.
pub const STRANGERS: &str = "Spoza listy";
/// Najwięcej wiadomości trzymanych w pamięci jednej rozmowy (całość – w archiwum).
pub const MAX_LINES: usize = 500;
/// Jak [`MAX_LINES`] w rozmowie, w której kliknięto cytat wiadomości spoza okna (do zamknięcia karty).
pub const MAX_JUMP_LINES: usize = 1500;
/// Najwięcej otwartych rozmów.
///
/// 128 konferencji jednej sieci wtyczki i 64 rozmowy; mniej niż ostatnich rozmów konta (200), żeby wyparta
/// zakładka z nieprzeczytanymi została na ich liście.
pub const MAX_CHATS: usize = 192;
/// Najwięcej ostatnio zamkniętych zakładek (wzór: panel zasobnika AQQ, 10 pozycji).
pub const MAX_CLOSED_TABS: usize = 10;
/// Najwięcej czekających próśb o autoryzację.
pub const MAX_AUTH_REQUESTS: usize = 64;
/// Najmniejszy odstęp (s) między prośbami o uwagę z jednym rozmówcą – w każdą stronę.
pub const ATTENTION_INTERVAL: i64 = 10;
/// Najwięcej zapamiętanych kłódek rozmów sieci wtyczek (wszystkie konta).
const MAX_ENCRYPTION_MARKS: usize = 4096;
/// Komunikaty w rozmowie (wzór: tekst AQQ „Prosi o Twoją uwagę.”).
pub const ATTENTION_IN: &str = tr_mark!("Prosi o Twoją uwagę.");
pub const ATTENTION_OUT: &str = tr_mark!("Wysłano prośbę o uwagę.");

/// Stan połączenia konta.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ConnState {
    #[default]
    Offline,
    Connecting,
    Retrying {
        reason: String,
        seconds: u64,
    },
    Online {
        jid: String,
    },
    AuthFailed {
        reason: String,
    },
}

fn has_mid<S: serde::Serializer>(ids: &hejka_xmpp::MessageIds, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_bool(!ids.mid.is_empty())
}

/// Jeden wiersz rozmowy.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ChatLine {
    pub id: u64,
    /// Czas w sekundach od 1970 (UTC); okno pokazuje czas lokalny.
    pub time: i64,
    pub incoming: bool,
    pub body: String,
    pub resource: String,
    /// Wiersz z archiwum (pokazany przy otwarciu rozmowy), nie z bieżącej sesji.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub history: bool,
    /// Komunikat programu w rozmowie (temat, wyjście z pokoju…), nie wiadomość.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub system: bool,
    /// Identyfikator wysłanej strofy – do potwierdzenia doręczenia (XEP-0184).
    #[serde(skip)]
    pub stanza: Option<String>,
    /// Rozmówca potwierdził doręczenie (klasa `.delivered` wiersza).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub delivered: bool,
    /// Stałe identyfikatory wiadomości (XEP-0359) – do archiwum, rozpoznania kopii z MAM. Okno
    /// dostaje tylko `has_id` – czy wiersz ma identyfikator nadawcy (reakcje na wierszach historii).
    #[serde(rename = "has_id", serialize_with = "has_mid")]
    pub ids: hejka_xmpp::MessageIds,
    /// Rozmówca przeczytał (XEP-0333; klasa `.displayed`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub displayed: bool,
    /// Nadawca prosi o znacznik „przeczytane”.
    #[serde(skip)]
    pub markable: bool,
    /// Bez powiadomienia (sieć wtyczki, `silent: true` – np. wyciszona rozmowa): bez dźwięku,
    /// dymka i otwierania okna.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub silent: bool,
    /// Treść poprawiona przez nadawcę (XEP-0308; klasa `.edited`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub edited: bool,
    /// Wiadomość wycofana przez nadawcę (XEP-0424; klasa `.retracted`, bez treści).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub retracted: bool,
    /// Usunął ją moderator pokoju (XEP-0425) – powód, może być pusty.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moderated: Option<String>,
    /// Odpowiedź na inną wiadomość (XEP-0461).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<Quote>,
    /// Reakcje rozmówcy i własne (XEP-0444).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub their_reactions: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub my_reactions: Vec<String>,
    /// Zakresy stylów treści (sieć wtyczki z `formatting`, od 0.9.8) – okno je pokazuje;
    /// archiwum trzyma sam tekst.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<hejka_core::format::Span>,
    /// Rodzaj wiersza sieci wtyczki (od 0.9.21): wiadomość `sms`/`system`, a wiersz informacji
    /// konferencji – `info`/`join`/`leave`/`error`; pusty – zwykły.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub kind: &'static str,
    /// Na tę wiadomość nie można odpowiedzieć.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_reply: bool,
    /// Wiadomość szyfrowana OMEMO (kłódka; klasa `.encrypted`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub encrypted: bool,
    /// Zaszyfrowana z niezaufanego urządzenia (klasa `.untrusted`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub untrusted: bool,
    /// Własna wiadomość niewysłana (sieć wtyczki, od 0.9.26) – powód, może być pusty (klasa `.failed`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
    /// Ankieta (sieć wtyczki, od 0.9.26) – okno rysuje ją zamiast treści.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poll: Option<Box<hejka_core::poll::Poll>>,
    /// Kiedy wiadomość znika (sekundy od 1970; sieć wtyczki, od 0.9.34) – [`Model::expire`].
    #[serde(skip)]
    pub expires: Option<i64>,
}

/// Wiersz z archiwum programu do pokazania w rozmowie.
#[derive(Clone, Debug, Default)]
pub struct OldLine {
    pub time: i64,
    pub incoming: bool,
    /// Pseudonim nadawcy w pokoju; w rozmowie – pusty.
    pub sender: String,
    pub body: String,
    /// Identyfikatory z archiwum – granica strony historii z sieci i zmiany wiadomości.
    pub ids: hejka_xmpp::MessageIds,
    /// Szyfrowana OMEMO (kłódka).
    pub encrypted: bool,
    /// Odpowiedź; pusty identyfikator – zwykła wiadomość.
    pub reply: hejka_xmpp::ReplyTo,
    /// Wzmianki konferencji (innych stylów archiwum nie trzyma).
    pub styles: Vec<hejka_core::format::Span>,
    /// Jak w [`ChatLine`].
    pub expires: Option<i64>,
}

impl From<(i64, bool, String)> for OldLine {
    fn from((time, incoming, body): (i64, bool, String)) -> Self {
        Self {
            time,
            incoming,
            body,
            ..Self::default()
        }
    }
}

impl From<OldLine> for ChatLine {
    fn from(l: OldLine) -> Self {
        Self {
            reply: Quote::of_reply(&l.reply, &l.body),
            time: l.time,
            incoming: l.incoming,
            body: l.body,
            resource: l.sender,
            ids: l.ids,
            encrypted: l.encrypted,
            styles: l.styles,
            expires: l.expires,
            history: true,
            ..Self::default()
        }
    }
}

/// Najstarszy wiersz i strona historii: wiadomość bez znanego identyfikatora sieci to ta sama, gdy ma
/// ten sam kierunek, nadawcę i treść, a czas różni się najwyżej o tyle sekund (zegary sieci i programu).
const SAME_LINE_WINDOW: i64 = 120;
/// Jak [`SAME_LINE_WINDOW`] dla własnego obrazka bez treści: samego obrazka nie ma z czym porównać,
/// więc okno jest krótkie, żeby nie zgubić drugiego wysłanego zaraz po nim.
const SAME_IMAGE_WINDOW: i64 = 10;

/// Czy wiadomość z historii sieci albo pokoju to pokazany wiersz `s`.
fn same_line(l: &hejka_xmpp::HistoryLine, s: &ChatLine) -> bool {
    if (!l.ids.mid.is_empty() && l.ids.mid == s.ids.mid)
        || (!l.ids.sid.is_empty() && l.ids.sid == s.ids.sid)
    {
        return true;
    }
    // Ślad po usuniętej wiadomości nie ma treści do porównania.
    if l.retracted {
        return false;
    }
    // Przychodząca z identyfikatorem sieci – tylko po nim; własna wysłana z programu ma
    // identyfikator programu, a starsze wiersze archiwum nie mają żadnego.
    let by_id = l.incoming && !l.ids.mid.is_empty() && !s.ids.mid.is_empty();
    let (same_body, window) = if l.body.trim().is_empty() {
        (picture_line(&s.body), SAME_IMAGE_WINDOW)
    } else {
        (l.body == s.body, SAME_LINE_WINDOW)
    };
    !by_id
        && !s.system
        && l.incoming == s.incoming
        && same_body
        && (s.resource.is_empty() || l.nick.is_empty() || l.nick == s.resource)
        && (l.time - s.time).abs() <= window
}

/// Zmiana wiadomości zauważona w historii sieci (zrobiona, gdy programu nie było) – do archiwum.
#[derive(Debug, PartialEq, Eq)]
pub struct PageChange {
    pub incoming: bool,
    pub mid: String,
    /// Nowa treść; `None` – wycofana.
    pub body: Option<String>,
}

/// Wynik dołączenia najnowszej strony historii ([`Model::merge_latest`]).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Merged {
    pub added: usize,
    pub changed: Vec<PageChange>,
}

/// Wiersz z samym obrazkiem albo nagraniem: znacznik pliku albo obrazki `{image:…}`.
fn picture_line(body: &str) -> bool {
    let image = |part: &str| {
        part.trim_start()
            .strip_prefix("{image:")
            .is_some_and(hejka_core::media::is_chat_image_name)
    };
    let body = body.trim();
    MediaMark::parse(body).is_some()
        || body
            .strip_suffix('}')
            .is_some_and(|b| b.split('}').all(image))
}

/// Wiersze pozycji strony historii: wiadomość i pod nią jej pliki.
pub(crate) fn page_lines(l: hejka_xmpp::HistoryLine) -> Vec<ChatLine> {
    let mut media = l.media.into_iter();
    let line = ChatLine {
        reply: Quote::of_reply(&l.reply, &l.body),
        time: l.time,
        incoming: l.incoming,
        body: line_body(l.body, &mut media),
        resource: l.nick,
        history: true,
        ids: l.ids,
        styles: l.styles,
        their_reactions: l.their_reactions,
        my_reactions: l.my_reactions,
        retracted: l.retracted,
        moderated: l.moderated,
        encrypted: l.encrypted,
        poll: l.poll,
        expires: l.expires,
        ..Default::default()
    };
    let files: Vec<ChatLine> = media.map(|m| media_line(&line, m)).collect();
    std::iter::once(line).chain(files).collect()
}

/// Pokazany wiersz historii `s` dostaje bieżący stan z sieci; wynik – zmiana treści dla archiwum.
fn refresh_line(s: &mut ChatLine, l: hejka_xmpp::HistoryLine) -> Option<PageChange> {
    // Bieżące wiersze zmieniają zdarzenia sieci, a własna pod identyfikatorem programu jest tylko podobna.
    if !s.history || l.ids.mid.is_empty() || l.ids.mid != s.ids.mid {
        return None;
    }
    let change = |body| {
        Some(PageChange {
            incoming: l.incoming,
            mid: l.ids.mid.clone(),
            body,
        })
    };
    if l.retracted {
        let gone = (!s.retracted).then(|| change(None)).flatten();
        s.retracted = true;
        s.moderated = l.moderated;
        s.body.clear();
        s.styles.clear();
        return gone;
    }
    s.their_reactions = l.their_reactions;
    s.my_reactions = l.my_reactions;
    // Plik i obrazek w treści program zapisał już u siebie – znacznik z sieci byłby krokiem wstecz.
    if l.body.trim().is_empty() || l.body.contains("{image:") || s.body.contains("{image:") {
        return None;
    }
    let text = hejka_core::format::with_links(&l.body, &l.styles);
    let edited = (text != s.body && l.body != s.body)
        .then(|| change(Some(text.to_string())))
        .flatten();
    s.body = l.body;
    s.styles = l.styles;
    s.poll = l.poll;
    edited
}

/// Treść wiersza wiadomości z plikami: bez treści – pierwszy plik.
fn line_body(body: String, media: &mut impl Iterator<Item = String>) -> String {
    if body.trim().is_empty() {
        media.next().unwrap_or(body)
    } else {
        body
    }
}

/// Wiersz pliku wiadomości `of`: ten sam nadawca, kierunek i czas, bez własnego identyfikatora
/// i bez powiadomienia.
fn media_line(of: &ChatLine, body: String) -> ChatLine {
    ChatLine {
        time: of.time,
        incoming: of.incoming,
        body,
        resource: of.resource.clone(),
        history: of.history,
        silent: true,
        expires: of.expires,
        ..Default::default()
    }
}

/// Wiersze plików wiadomości `of` – tuż pod nią, bez własnego identyfikatora.
fn files_under<'a>(
    lines: impl Iterator<Item = &'a ChatLine>,
    of: &'a ChatLine,
) -> impl Iterator<Item = &'a ChatLine> {
    lines
        .skip_while(|l| l.id != of.id)
        .skip(1)
        .take_while(move |l| {
            l.ids.mid.is_empty()
                && (l.time, l.incoming) == (of.time, of.incoming)
                && l.resource == of.resource
                && MediaMark::parse(&l.body).is_some()
        })
}

/// Cytat odpowiedzi: wiadomość, na którą odpowiedziano.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Quote {
    /// Identyfikator cytowanej wiadomości – szukanie jej w archiwum i w starszych wierszach.
    #[serde(skip)]
    pub mid: String,
    /// Wiersz w rozmowie (0 – spoza okna, np. starsza niż historia).
    pub line: u64,
    /// Treść i autor z rozmowy albo archiwum; `false` – najwyżej to, co podał nadawca odpowiedzi
    /// (niesprawdzone, więc bez autora).
    pub known: bool,
    pub incoming: bool,
    /// Autor w pokoju (pseudonim; od 0.9.14) – okno pokazuje go zamiast nazwy rozmowy.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub who: String,
    /// Początek treści (do [`QUOTE_LEN`] znaków); pusty – nieznana.
    pub text: String,
    /// Cytat zastępczy od nadawcy odpowiedzi – do archiwum programu.
    #[serde(skip)]
    pub given: String,
}

impl Quote {
    /// Cytat wiadomości spoza rozmowy: początek według nadawcy odpowiedzi – cytat zastępczy XMPP
    /// (`text`) albo pierwszy wiersz treści od wtyczki (`↪ kto: początek`).
    fn unknown(mid: &str, given: &str, body: &str) -> Self {
        Self {
            mid: mid.to_owned(),
            text: Self::sender_text(given, body),
            given: given.to_owned(),
            ..Self::default()
        }
    }

    /// Cytat wiersza z archiwum albo z historii sieci – [`Model::find_quotes`] szuka go potem w rozmowie.
    fn of_reply(reply: &hejka_xmpp::ReplyTo, body: &str) -> Option<Self> {
        (!reply.id.is_empty()).then(|| Self::unknown(&reply.id, &reply.text, body))
    }

    /// Początek cytowanej wiadomości według nadawcy odpowiedzi.
    pub fn sender_text(text: &str, body: &str) -> String {
        let text = if text.is_empty() {
            body.strip_prefix("↪ ")
                .and_then(|b| b.lines().next())
                .unwrap_or_default()
        } else {
            text
        };
        text.chars().take(QUOTE_LEN).collect()
    }
}

fn message_kind(k: hejka_xmpp::MessageKind) -> &'static str {
    match k {
        hejka_xmpp::MessageKind::Normal => "",
        hejka_xmpp::MessageKind::Sms => "sms",
        hejka_xmpp::MessageKind::System => "system",
    }
}

/// Najdłuższy pokazywany cytat odpowiedzi (znaki).
pub const QUOTE_LEN: usize = 120;

/// Najwięcej wierszy przeglądanych przy znaczniku „przeczytane”.
const MAX_DISPLAYED_SCAN: usize = 500;

/// Stan pokoju rozmów (zakładka pokoju w oknie rozmów).
#[derive(Clone, Debug, Default, Serialize)]
pub struct RoomState {
    /// Własny pseudonim.
    pub nick: String,
    pub subject: String,
    /// Jesteśmy w pokoju (po wyjściu albo rozłączeniu zakładka zostaje).
    pub joined: bool,
    pub occupants: BTreeMap<String, Occupant>,
    /// Czas wejścia – lista obecnych, którą serwer wysyła zaraz po nim, to nie są wejścia (etap 12c).
    #[serde(skip)]
    pub joined_at: i64,
    /// Nowe pseudonimy po zmianie – ich obecność to nie wejście do pokoju.
    #[serde(skip)]
    pub renamed: Vec<String>,
    /// Konferencja sieci wtyczki tylko do odczytu (od 0.9.8): powód (może być pusty); `None` –
    /// można pisać. Okno wyłącza pole pisania, wysyłka jest odrzucana.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readonly: Option<String>,
    /// Pokój Jabbera: można szyfrować OMEMO, ma archiwum na serwerze, nadaje stałe identyfikatory
    /// (odpowiedzi, poprawki, wycofania, reakcje) – [`Event::RoomFeatures`].
    pub omemo: bool,
    pub history: bool,
    pub changes: bool,
    /// Moderator może usuwać cudze wiadomości (XEP-0425).
    pub moderation: bool,
    /// Sieć wtyczki przyjmuje własny stan pisania w tej konferencji (od 0.9.26).
    pub typing: bool,
}

/// Ile sekund po własnym wejściu obecności uczestników to lista obecnych, nie wejścia.
const ROOM_LISTING_SECS: i64 = 2;

/// Otwarta rozmowa (zakładka okna rozmów).
#[derive(Clone, Debug, Serialize)]
pub struct Conversation {
    pub account: u32,
    pub jid: String,
    pub lines: VecDeque<ChatLine>,
    pub unread: usize,
    pub typing: Option<ChatState>,
    /// Zakładka pokoju; `None` – rozmowa z kontaktem.
    pub room: Option<RoomState>,
    /// Ostatnia wiadomość rozmówcy była bez możliwości odpowiedzi (`reply: false`).
    pub no_reply: bool,
    /// Ostatnia wiadomość, dla której wysłaliśmy „przeczytane” (XEP-0333).
    #[serde(skip)]
    pub displayed_sent: String,
    /// Zakładka była choć raz oglądana – jej zamknięcie oznacza rozmowę jako przeczytaną.
    #[serde(skip)]
    pub viewed: bool,
    /// Pierwszy nieprzeczytany wiersz (kreska „Nowe wiadomości”); 0 – brak.
    pub first_unread: u64,
    /// Najwięcej wierszy tej karty ([`MAX_LINES`] albo [`MAX_JUMP_LINES`]).
    pub max_lines: usize,
}

/// Ostatnio zamknięta zakładka (menu zasobnika i okna rozmów).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ClosedTab {
    pub account: u32,
    pub jid: String,
    /// Pokój – ponowne wejście z zapamiętanym pseudonimem.
    pub room: bool,
    pub nick: String,
}

/// Najdłuższy komunikat przyjmowany z okna (przycinany do `events::MAX_NOTICE` znaków).
const MAX_NOTICE_BYTES: usize = 8 * 1024;

/// Zdarzenia dla okien.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ui {
    RosterChanged,
    /// Kontakt stał się dostępny (dźwięk, dymek).
    ContactOnline {
        account: u32,
        jid: String,
    },
    /// Zdarzenie awatarów i wysyłania plików – obsługuje `files.rs`.
    Files {
        account: u32,
        event: Box<Event>,
    },
    /// Zdarzenie rozmów głosowych i wideo – obsługuje `calls.rs`.
    Calls {
        account: u32,
        event: Box<Event>,
    },
    /// Zdarzenie usług (certyfikat, zmiana hasła, zapytania usług) – obsługuje `services.rs`.
    Service {
        account: u32,
        event: Box<Event>,
    },
    AccountsChanged,
    /// Nowy wiersz w rozmowie; `open` – okno rozmów trzeba otworzyć.
    ChatLine {
        account: u32,
        jid: String,
        line: ChatLine,
        open: bool,
    },
    ChatState {
        account: u32,
        jid: String,
        state: ChatState,
    },
    /// Uczestnik konferencji sieci wtyczki pisze albo przestał (od 0.9.26).
    RoomTyping {
        account: u32,
        room: String,
        nick: String,
        typing: bool,
    },
    /// Rozmówca potwierdził doręczenie wiersza `line` (XEP-0184).
    Delivered {
        account: u32,
        jid: String,
        line: u64,
    },
    /// Rozmówca przeczytał wiersze (XEP-0333) – jedno zdarzenie na znacznik.
    Displayed {
        account: u32,
        jid: String,
        lines: Vec<u64>,
    },
    /// Zmieniony wiersz rozmowy (poprawiony, wycofany, reakcje).
    LineChanged {
        account: u32,
        jid: String,
        line: ChatLine,
    },
    /// Wiersze historii wstawione między pokazane (starsze niż ostatni wiersz zakładki).
    LinesMerged {
        account: u32,
        jid: String,
        lines: Vec<ChatLine>,
    },
    /// Wiersze usunięte bez śladu: u siebie albo po terminie (sieć wtyczki, od 0.9.34).
    LinesRemoved {
        account: u32,
        jid: String,
        lines: Vec<u64>,
    },
    /// Rozmówca prosi o uwagę (dźwięk, dymek, trzęsienie okna rozmów).
    Attention {
        account: u32,
        jid: String,
    },
    AuthRequest {
        account: u32,
        jid: String,
        nick: Option<String>,
    },
    Notice(String),
    /// Wizytówka (`jid` `None` – własna konta).
    VCard {
        account: u32,
        jid: Option<String>,
        card: Box<hejka_core::vcard::VCard>,
    },
    /// Zdjęcie z galerii profilu do okna wizytówki.
    VCardPhoto {
        account: u32,
        jid: Option<String>,
        index: usize,
        label: String,
        data: Vec<u8>,
    },
    VCardSaved {
        account: u32,
    },
    /// Zmieniła się lista zablokowanych konta.
    BlocklistChanged {
        account: u32,
    },
    /// Nowe drzewo kanałów konta sieci z wtyczki.
    ChannelsChanged {
        account: u32,
    },
    /// Weszliśmy do pokoju (`created` – nowy, czeka na konfigurację).
    RoomJoined {
        account: u32,
        room: String,
        created: bool,
    },
    /// Zmienili się uczestnicy, temat albo stan pokoju.
    RoomChanged {
        account: u32,
        room: String,
    },
    RoomConfig {
        account: u32,
        room: String,
        form: Box<Form>,
    },
    RoomConfigSaved {
        account: u32,
        room: String,
    },
    /// Podpowiedzi pola pisania od wtyczki sieci (od 0.9.8).
    Suggestions {
        account: u32,
        request: u32,
        items: Vec<hejka_xmpp::Suggestion>,
    },
    RoomAffiliations {
        account: u32,
        room: String,
        affiliation: hejka_core::room::Affiliation,
        jids: Vec<String>,
    },
    RoomInvitation {
        account: u32,
        room: String,
        from: String,
        reason: String,
        password: Option<String>,
    },
    /// Pokój chce hasła (brak albo złe) – okno dołączania z pokojem i pseudonimem.
    RoomPassword {
        account: u32,
        room: String,
        nick: String,
        text: String,
    },
    /// Rozmowę przeczytano w innym programie – karty bez znacznika nieprzeczytanych.
    ReadElsewhere {
        account: u32,
        jid: String,
    },
    /// Zmieniona kłódka rozmowy sieci wtyczki – okno rozmów pobiera ją komendą `chat_encryption`.
    ChatEncryption {
        account: u32,
        jid: String,
    },
    /// Strofa dla konsoli XML (hasła zamaskowane przez `hejka-xmpp`).
    Xml {
        account: u32,
        incoming: bool,
        xml: String,
    },
}

#[derive(Debug, Default)]
pub struct Model {
    pub roster: RosterModel,
    pub conn: BTreeMap<AccountId, ConnState>,
    /// Wybrany stan własny (dla wszystkich kont) i opis.
    pub own: (Availability, String),
    /// Stan i opis wybrane dla jednego konta (menu konta na pasku stanu); bez wpisu – `own`.
    pub own_by: BTreeMap<AccountId, (Availability, String)>,
    /// Inne połączenia (zasoby) własnych kont: zasób → stan i opis.
    pub own_resources: BTreeMap<AccountId, BTreeMap<String, (Availability, String)>>,
    pub chats: Vec<Conversation>,
    /// Prośby o autoryzację: konto, adres, pseudonim podany w prośbie (XEP-0172).
    pub auth_requests: VecDeque<(AccountId, String, Option<String>)>,
    /// Lista zablokowanych każdego konta (XEP-0191).
    pub blocked: BTreeMap<AccountId, BTreeSet<String>>,
    /// Czas ostatniej prośby o uwagę (przyjętej albo wysłanej) z rozmówcą – limit częstotliwości.
    attention_at: BTreeMap<(AccountId, String, bool), i64>,
    /// Kłódki rozmów sieci wtyczek (akcja `chat-encryption`), do rozłączenia konta.
    encryption: BTreeMap<(AccountId, String), hejka_xmpp::EncryptionMark>,
    /// Identyfikatory wysyłanych wiadomości: przedrostek tego uruchomienia i licznik.
    stanza_prefix: String,
    stanza_seq: u64,
    next_line: u64,
    /// Konta z zerwanym połączeniem, których sesja czeka na wznowienie (XEP-0198): lista
    /// kontaktów zostaje, wiadomości idą do kolejki.
    pub suspended: BTreeSet<AccountId>,
    /// Stan powiadomień push kont (XEP-0357; Android): włączone – usługa w tle niepotrzebna.
    pub push: BTreeMap<AccountId, hejka_xmpp::PushState>,
    /// Ostatnie rozmowy i trwałe nieprzeczytane (etap 11); zapis – `net.rs`, gdy `recent_dirty`.
    pub recent: Recent,
    pub recent_dirty: bool,
    /// Wersja listy (rośnie przy każdej zmianie) – do odświeżania okien.
    recent_gen: u64,
    /// Początki wiadomości na liście ostatnich rozmów (wyłączony zapis rozmów – sam adres i czas).
    pub recent_bodies: bool,
    /// Ostatnio zamknięte zakładki, od najnowszej.
    pub closed_tabs: VecDeque<ClosedTab>,
    /// Inne zdarzenia widoku „Powiadomienia” (etap 11); zapis – `recent.rs`, gdy `events_dirty`.
    pub events: Events,
    pub events_dirty: bool,
    /// Rodzaje zdarzeń, które trafiają do widoku i licznika (Ustawienia → Powiadomienia).
    pub event_kinds: EventKinds,
    /// Wejścia i wyjścia uczestników jako wpisy w pokoju (etap 12c, `chat.room_notices`).
    pub room_notices: bool,
    /// Drzewo kanałów kont sieci z wtyczek (funkcja `channels`, etap 12c) – do rozłączenia.
    pub channels: BTreeMap<AccountId, Vec<hejka_core::channels::Node>>,
    /// Wyciszenie i ukrycie rozmów wspólne z sieciami wtyczek (od 0.9.34); zapis – `recent.rs`, gdy
    /// `chat_state_dirty`.
    pub chat_state: ChatStates,
    pub chat_state_dirty: bool,
    /// Wersja stanów (rośnie przy każdej zmianie) – do odświeżania okien.
    chat_state_gen: u64,
}

impl Model {
    fn chat_index(&self, account: AccountId, jid: &str) -> Option<usize> {
        self.chats
            .iter()
            .position(|c| c.account == account.0 && c.jid == jid)
    }

    /// Otwiera rozmowę (albo zwraca istniejącą). Ponad limit zamyka najstarszą bez nieprzeczytanych.
    pub fn open_chat(&mut self, account: AccountId, jid: &str) -> usize {
        if let Some(i) = self.chat_index(account, jid) {
            return i;
        }
        if self.chats.len() >= MAX_CHATS {
            // Wyparta zakładka nie zeruje licznika – zostaje on na liście ostatnich rozmów.
            // Pokój wypada dopiero, gdy nie ma rozmów – wciąż w nim jesteśmy.
            let victim = self
                .chats
                .iter()
                .position(|c| c.unread == 0 && c.room.is_none())
                .or_else(|| self.chats.iter().position(|c| c.unread == 0))
                .unwrap_or(0);
            self.chats.remove(victim);
        }
        self.closed_tabs
            .retain(|t| !(t.account == account.0 && t.jid == jid));
        self.chats.push(Conversation {
            account: account.0,
            jid: jid.to_owned(),
            lines: VecDeque::new(),
            unread: self.recent.unread(account, jid) as usize,
            typing: None,
            room: None,
            no_reply: false,
            displayed_sent: String::new(),
            viewed: false,
            first_unread: 0,
            max_lines: MAX_LINES,
        });
        self.chats.len() - 1
    }

    /// Stan pokoju otwartej zakładki.
    pub fn room_mut(&mut self, account: AccountId, room: &str) -> Option<&mut RoomState> {
        let i = self.chat_index(account, room)?;
        self.chats[i].room.as_mut()
    }

    /// Możliwości pokoju Jabbera: (szyfrowanie OMEMO, archiwum na serwerze, zmiany wiadomości).
    pub fn room_features(&self, account: AccountId, room: &str) -> Option<(bool, bool, bool)> {
        let r = self.chats[self.chat_index(account, room)?].room.as_ref()?;
        Some((r.omemo, r.history, r.changes))
    }

    /// Identyfikator wiadomości z wiersza `line`, którą moderator może usunąć z pokoju Jabbera (XEP-0425).
    pub fn moderation_target(
        &self,
        account: AccountId,
        room: &str,
        line: u64,
    ) -> Result<String, String> {
        let chat = self.chat_index(account, room).map(|i| &self.chats[i]);
        let state = chat
            .and_then(|c| c.room.as_ref())
            .filter(|r| r.joined)
            .ok_or_else(|| tr!("Nie jesteś w tym pokoju"))?;
        if !state.moderation {
            return Err(tr!("Ten pokój nie pozwala usuwać wiadomości"));
        }
        if state.occupants.get(&state.nick).map(|o| o.role) != Some(Role::Moderator) {
            return Err(tr!("Usuwać cudze wiadomości może tylko moderator pokoju"));
        }
        chat.and_then(|c| c.lines.iter().find(|l| l.id == line))
            .filter(|l| !l.system && !l.retracted && !l.ids.mid.is_empty())
            .map(|l| l.ids.mid.clone())
            .ok_or_else(|| tr!("Nie można usunąć tej wiadomości"))
    }

    /// Adres uczestnika `nick` pokoju `room` (konferencja sieci wtyczki – login@domena).
    pub fn occupant_jid(&self, account: AccountId, room: &str, nick: &str) -> Option<String> {
        let i = self.chat_index(account, room)?;
        self.chats[i]
            .room
            .as_ref()?
            .occupants
            .get(nick)?
            .jid
            .clone()
    }

    /// Powód, dla którego w konferencji nie można pisać (`Some`, może być pusty), albo `None`.
    pub fn room_readonly(&self, account: AccountId, jid: &str) -> Option<String> {
        let i = self.chat_index(account, jid)?;
        self.chats[i].room.as_ref()?.readonly.clone()
    }

    pub fn is_room(&self, account: AccountId, jid: &str) -> bool {
        self.chat_index(account, jid)
            .is_some_and(|i| self.chats[i].room.is_some())
    }

    /// Dopisuje wiersz do istniejącej rozmowy.
    fn append(&mut self, i: usize, mut line: ChatLine) -> ChatLine {
        self.next_line += 1;
        line.id = self.next_line;
        let chat = &mut self.chats[i];
        if chat.lines.len() >= chat.max_lines {
            chat.lines.pop_front();
        }
        chat.lines.push_back(line.clone());
        line
    }

    /// Pliki `media` wiadomości `of` rozmowy prywatnej – osobne wiersze pod nią.
    fn media_lines(
        &mut self,
        account: AccountId,
        jid: &str,
        of: &ChatLine,
        media: impl Iterator<Item = String>,
    ) -> Vec<Ui> {
        let Some(i) = self.chat_index(account, jid) else {
            return Vec::new();
        };
        media
            .map(|m| Ui::ChatLine {
                account: account.0,
                jid: jid.to_owned(),
                line: self.append(i, media_line(of, m)),
                open: false,
            })
            .collect()
    }

    /// Wiadomość bez treści (sam obrazek) z identyfikatorem, który rozmowa już ma – np. ze strony
    /// historii albo z archiwum.
    fn picture_shown(
        &self,
        account: AccountId,
        jid: &str,
        incoming: bool,
        body: &str,
        ids: &hejka_xmpp::MessageIds,
    ) -> bool {
        body.trim().is_empty()
            && !ids.mid.is_empty()
            && self.chat_index(account, jid).is_some_and(|i| {
                let mut lines = self.chats[i].lines.iter();
                lines.any(|l| l.incoming == incoming && l.ids.mid == ids.mid)
            })
    }

    /// Komunikat programu w otwartej rozmowie (pokoju); `None`, gdy zakładki nie ma.
    pub fn system_line(
        &mut self,
        account: AccountId,
        jid: &str,
        text: String,
        now: i64,
    ) -> Option<Ui> {
        self.info_line(account, jid, text, "", now)
    }

    /// Jak [`Self::system_line`], z rodzajem wiersza (klasa `notice-<rodzaj>` w oknie).
    fn info_line(
        &mut self,
        account: AccountId,
        jid: &str,
        text: String,
        kind: &'static str,
        now: i64,
    ) -> Option<Ui> {
        let i = self.chat_index(account, jid)?;
        let line = self.append(
            i,
            ChatLine {
                id: 0,
                time: now,
                incoming: true,
                body: text,
                resource: String::new(),
                history: false,
                system: true,
                kind,
                ..Default::default()
            },
        );
        Some(Ui::ChatLine {
            account: account.0,
            jid: jid.to_owned(),
            line,
            open: false,
        })
    }

    /// Zamknięcie zakładki przez użytkownika: oglądana choć raz – rozmowa przeczytana (jak AQQ),
    /// zamknięta bez oglądania – licznik zostaje. Trafia na listę ostatnio zamkniętych.
    pub fn close_chat(&mut self, account: AccountId, jid: &str) {
        let Some(i) = self.chat_index(account, jid) else {
            return;
        };
        let c = self.chats.remove(i);
        if c.viewed {
            self.read_recent(account, jid);
        }
        self.remember_closed(&c);
    }

    /// Zamknięcie zakładki bez oglądania jej (okno rozmów zamknięte, „Zamknij wszystkie”):
    /// licznik zostaje.
    pub fn drop_chat(&mut self, account: AccountId, jid: &str) {
        if let Some(i) = self.chat_index(account, jid) {
            let c = self.chats.remove(i);
            self.remember_closed(&c);
        }
    }

    /// Pokój zostaje otwarty mimo zamkniętego widoku rozmów (telefon); obejrzany do końca nie ma już
    /// kreski „Nowe wiadomości” – następna stanie przed pierwszą nową. `false` – to nie pokój.
    pub fn keep_room(&mut self, account: AccountId, jid: &str) -> bool {
        let unread = self.recent.get(account, jid).is_some_and(|e| e.is_unread());
        match self.chat_index(account, jid) {
            Some(i) if self.chats[i].room.is_some() => {
                if !unread {
                    self.chats[i].first_unread = 0;
                }
                true
            }
            _ => false,
        }
    }

    /// Treść wspomina mój pseudonim w tym pokoju.
    pub fn mentions_me(&self, account: AccountId, room: &str, body: &str) -> bool {
        self.chat_index(account, room)
            .and_then(|i| self.chats[i].room.as_ref())
            .is_some_and(|r| mentions(body, &r.nick))
    }

    /// Rozmowa na koniec listy – okno rozmów otwierane od nowa pokazuje ostatnią.
    pub fn raise_chat(&mut self, account: AccountId, jid: &str) {
        if let Some(i) = self.chat_index(account, jid) {
            let c = self.chats.remove(i);
            self.chats.push(c);
        }
    }

    fn remember_closed(&mut self, c: &Conversation) {
        self.closed_tabs
            .retain(|t| !(t.account == c.account && t.jid == c.jid));
        self.closed_tabs.push_front(ClosedTab {
            account: c.account,
            jid: c.jid.clone(),
            room: c.room.is_some(),
            nick: c.room.as_ref().map(|r| r.nick.clone()).unwrap_or_default(),
        });
        self.closed_tabs.truncate(MAX_CLOSED_TABS);
    }

    /// Wpis listy ostatnich rozmów (nowa wiadomość).
    #[allow(clippy::too_many_arguments)]
    fn note_recent(
        &mut self,
        account: AccountId,
        jid: &str,
        kind: RecentKind,
        time: i64,
        outgoing: bool,
        body: &str,
        sender: &str,
        bump: Bump,
    ) {
        let bodies = self.recent_bodies;
        let changed = self.recent.note(
            account,
            jid,
            Note {
                kind,
                time,
                outgoing,
                body: bodies.then_some(body),
                sender,
                bump,
            },
        );
        self.recent_changed(changed);
    }

    fn recent_changed(&mut self, changed: bool) {
        if changed {
            self.recent_dirty = true;
            self.recent_gen += 1;
        }
    }

    /// Lista zmieniona z zewnątrz (odbudowa z archiwum).
    pub fn touch_recent(&mut self) {
        self.recent_changed(true);
    }

    pub fn recent_generation(&self) -> u64 {
        self.recent_gen
    }

    fn events_changed(&mut self, changed: bool) {
        if changed {
            self.events_dirty = true;
            self.recent_gen += 1;
        }
    }

    /// Nowe zdarzenie widoku „Powiadomienia” (zły adres – pominięte).
    pub fn add_event(
        &mut self,
        account: AccountId,
        kind: EventKind,
        jid: &str,
        text: &str,
        password: Option<&str>,
        now: i64,
    ) {
        if !self.event_kinds.allows(kind) {
            return;
        }
        let added = self
            .events
            .add(account, kind, jid, text, password, now)
            .is_some();
        self.events_changed(added);
    }

    /// Nieodczytane zdarzenia widoku „Powiadomienia”: rozmowy z nowymi wiadomościami (każda – jedno)
    /// i inne zdarzenia rodzajów, które widać.
    pub fn unread_events(&self) -> usize {
        let chats = self.shown_recent().filter(|(_, e)| e.is_unread()).count();
        chats + self.events.unread_shown(&self.event_kinds)
    }

    /// Nieprzeczytane wiadomości wszystkich rozmów, bez ukrytych.
    pub fn total_unread(&self) -> u32 {
        self.shown_recent()
            .fold(0u32, |s, (_, e)| s.saturating_add(e.unread))
    }

    /// Ostatnie rozmowy bez ukrytych na liście, od najnowszej.
    pub fn shown_recent(
        &self,
    ) -> impl Iterator<Item = (AccountId, &hejka_core::recent::RecentEntry)> {
        self.recent
            .all()
            .into_iter()
            .filter(|(a, e)| !self.chat_state.get(*a, &e.jid).archived)
    }

    fn chat_state_changed(&mut self, changed: bool) -> bool {
        if changed {
            self.chat_state_dirty = true;
            self.chat_state_gen += 1;
            // Lista ostatnich rozmów i liczniki pomijają ukryte.
            self.recent_gen += 1;
        }
        changed
    }

    pub fn chat_state_generation(&self) -> u64 {
        self.chat_state_gen
    }

    /// Wyciszenie rozmowy: 0 – wyłączone, -1 – na stałe, inaczej do tej chwili.
    pub fn set_muted(&mut self, account: AccountId, jid: &str, until: i64, now: i64) -> bool {
        let changed = self.chat_state.set_muted(account, jid, until, now);
        self.chat_state_changed(changed)
    }

    /// Ukrycie rozmowy na liście do następnej wiadomości.
    pub fn set_archived(&mut self, account: AccountId, jid: &str, on: bool) -> bool {
        let changed = self.chat_state.set_archived(account, jid, on);
        self.chat_state_changed(changed)
    }

    /// Adres rozmowy z wielkością liter sieci (stany rozmów i przypięte trzymają małe litery).
    pub fn known_jid(&self, account: AccountId, jid: &str) -> String {
        let same = |j: &str| j.eq_ignore_ascii_case(jid);
        let chat = self
            .chats
            .iter()
            .find(|c| c.account == account.0 && same(&c.jid))
            .map(|c| c.jid.clone());
        chat.or_else(|| {
            let all = self.recent.all().into_iter();
            all.filter(|(a, _)| *a == account)
                .find(|(_, e)| same(&e.jid))
                .map(|(_, e)| e.jid.clone())
        })
        .unwrap_or_else(|| jid.to_owned())
    }

    /// Własna przynależność w pokoju (sieć wtyczki: `role` własnego uczestnika).
    pub fn own_affiliation(&self, account: AccountId, room: &str) -> hejka_core::room::Affiliation {
        self.chat_index(account, room)
            .and_then(|i| self.chats[i].room.as_ref())
            .and_then(|r| r.occupants.get(&r.nick))
            .map(|o| o.affiliation)
            .unwrap_or_default()
    }

    /// Wiersz z plikiem, który przyszedł do konferencji (`nick` – nadawca). Bez otwartej zakładki – tylko
    /// lista ostatnich i archiwum (numer wiersza 0).
    pub fn room_file(
        &mut self,
        account: AccountId,
        room: &str,
        nick: &str,
        body: String,
        now: i64,
    ) -> ChatLine {
        self.set_archived(account, room, false);
        self.note_recent(
            account,
            room,
            RecentKind::Room,
            now,
            false,
            &body,
            nick,
            Bump::Mark,
        );
        let line = ChatLine {
            time: now,
            incoming: true,
            body,
            resource: nick.to_owned(),
            silent: true,
            ..Default::default()
        };
        let Some(i) = self.chat_index(account, room) else {
            return line;
        };
        let line = self.append(i, line);
        if self.chats[i].first_unread == 0 {
            self.chats[i].first_unread = line.id;
        }
        line
    }

    pub fn muted(&self, account: AccountId, jid: &str, now: i64) -> bool {
        self.chat_state.get(account, jid).is_muted(now)
    }

    /// Usuwa z rozmowy wiersze `ids` bez śladu: także z cytatów odpowiedzi i z listy ostatnich rozmów.
    fn drop_lines(&mut self, i: usize, ids: &BTreeSet<u64>) -> Vec<Ui> {
        let chat = &mut self.chats[i];
        let (account, jid) = (AccountId(chat.account), chat.jid.clone());
        let mut gone = Vec::new();
        // Kreska „Nowe wiadomości” przechodzi na następną wiadomość, która zostaje.
        let mut mark = chat.first_unread;
        for l in &chat.lines {
            if mark == 0 && !gone.is_empty() && !ids.contains(&l.id) && !l.system {
                mark = l.id;
            }
            if ids.contains(&l.id) {
                if l.id == mark {
                    mark = 0;
                }
                gone.push((l.id, l.time, l.ids.mid.clone()));
            }
        }
        if gone.is_empty() {
            return Vec::new();
        }
        if chat.first_unread != 0 {
            chat.first_unread = mark;
        }
        chat.lines.retain(|l| !ids.contains(&l.id));
        let mut ui = vec![Ui::LinesRemoved {
            account: account.0,
            jid: jid.clone(),
            lines: gone.iter().map(|(id, ..)| *id).collect(),
        }];
        let mids: BTreeSet<&str> = gone
            .iter()
            .map(|(.., mid)| mid.as_str())
            .filter(|m| !m.is_empty())
            .collect();
        for l in &mut chat.lines {
            if let Some(q) = l.reply.as_mut().filter(|q| mids.contains(q.mid.as_str())) {
                *q = Quote {
                    mid: q.mid.clone(),
                    ..Quote::default()
                };
                ui.push(Ui::LineChanged {
                    account: account.0,
                    jid: jid.clone(),
                    line: l.clone(),
                });
            }
        }
        for (_, time, _) in &gone {
            self.forget_preview(account, &jid, *time);
        }
        ui
    }

    /// Początek usuniętej wiadomości znika z listy ostatnich rozmów.
    pub fn forget_preview(&mut self, account: AccountId, jid: &str, time: i64) {
        let changed = self.recent.forget_preview(account, jid, time);
        self.recent_changed(changed);
    }

    /// Wiadomość usunięta tylko u siebie, razem z wierszami jej plików.
    pub fn hide_message(
        &mut self,
        account: AccountId,
        peer: &str,
        incoming: bool,
        id: &str,
    ) -> Vec<Ui> {
        let Some(i) = self.chat_index(account, peer).filter(|_| !id.is_empty()) else {
            return Vec::new();
        };
        match self.with_files(i, incoming, id) {
            Some(ids) => self.drop_lines(i, &ids),
            None => Vec::new(),
        }
    }

    /// Wiadomość `id` i wiersze jej plików.
    fn with_files(&self, i: usize, incoming: bool, id: &str) -> Option<BTreeSet<u64>> {
        let lines = &self.chats[i].lines;
        let found = lines.iter().rev().find(|l| {
            !l.system
                && l.incoming == incoming
                && (l.ids.mid == id || l.stanza.as_deref() == Some(id))
        });
        let of = found?;
        let mut ids: BTreeSet<u64> = files_under(lines.iter(), of).map(|l| l.id).collect();
        ids.insert(of.id);
        Some(ids)
    }

    /// Termin zniknięcia wiadomości, która już jest w rozmowie, i wierszy jej plików.
    fn set_expires(&mut self, account: AccountId, peer: &str, incoming: bool, id: &str, at: i64) {
        let Some(i) = self.chat_index(account, peer).filter(|_| !id.is_empty()) else {
            return;
        };
        let ids = self.with_files(i, incoming, id).unwrap_or_default();
        for l in &mut self.chats[i].lines {
            if ids.contains(&l.id) {
                l.expires = Some(at);
            }
        }
    }

    /// Wiadomości, których termin minął, znikają z otwartych rozmów; kończą się też wyciszenia na czas.
    pub fn expire(&mut self, now: i64) -> Vec<Ui> {
        let ended = self.chat_state.end_mutes(now);
        self.chat_state_changed(ended);
        let mut ui = Vec::new();
        for i in 0..self.chats.len() {
            let due = |l: &&ChatLine| l.expires.is_some_and(|t| t <= now);
            let ids: BTreeSet<u64> = self.chats[i]
                .lines
                .iter()
                .filter(due)
                .map(|l| l.id)
                .collect();
            if !ids.is_empty() {
                ui.extend(self.drop_lines(i, &ids));
            }
        }
        ui
    }

    /// Zdarzenie obsłużone gdzie indziej (autoryzacja z paska, połączone konto).
    pub fn event_handled(&mut self, account: AccountId, kind: EventKind, jid: &str) {
        let changed = self.events.mark_read_where(account, kind, jid);
        self.events_changed(changed);
    }

    /// Zmiana rodzajów zdarzeń w widoku – okna i liczniki odświeżają się (lista bez zmian).
    pub fn set_event_kinds(&mut self, kinds: EventKinds) {
        if self.event_kinds != kinds {
            self.event_kinds = kinds;
            self.recent_gen += 1;
        }
    }

    /// Zmiana listy zdarzeń z komendy okna (przeczytane, usunięte).
    /// Komunikat okna głównego do widoku „Powiadomienia” (zamiast paska). `Ok(false)` – rodzaj
    /// wyłączony w ustawieniach (okno pokazuje wtedy pasek jak dawniej).
    pub fn add_notice(&mut self, text: &str, now: i64) -> Result<bool, String> {
        if text.len() > MAX_NOTICE_BYTES {
            return Err(tr!("Komunikat jest za długi"));
        }
        if !self.event_kinds.allows(EventKind::Notice) {
            return Ok(false);
        }
        Ok(self.edit_events(|e| e.add_notice(text, now).is_some()))
    }

    pub fn edit_events(&mut self, f: impl FnOnce(&mut Events) -> bool) -> bool {
        let changed = f(&mut self.events);
        self.events_changed(changed);
        changed
    }

    /// „Usuń z widoku” albo rozmowa usunięta z Historii.
    pub fn remove_recent(&mut self, account: AccountId, jid: &str) {
        let changed = self.recent.remove(account, jid);
        self.recent_changed(changed);
    }

    /// „Usuń wszystko z widoku” (nieprzeczytane zostają).
    pub fn clear_recent(&mut self) {
        let changed = self.recent.clear_read();
        self.recent_changed(changed);
    }

    fn read_recent(&mut self, account: AccountId, jid: &str) {
        let changed = self.recent.mark_read(account, jid);
        self.recent_changed(changed);
    }

    /// Rodzaj rozmowy z adresem `jid` (z zasobem przy pokoju – wiadomość prywatna).
    fn recent_kind(&self, account: AccountId, jid: &str) -> RecentKind {
        match jid.split_once('/') {
            _ if self.is_room(account, jid) => RecentKind::Room,
            Some((bare, _)) if self.is_room(account, bare) => RecentKind::Private,
            _ => RecentKind::Chat,
        }
    }

    /// Rozmowa przeczytana na życzenie (menu „Oznacz jako przeczytane”) – także bez zakładki.
    pub fn mark_read_everywhere(&mut self, account: AccountId, jid: &str) {
        if let Some(i) = self.chat_index(account, jid) {
            self.chats[i].unread = 0;
            self.chats[i].first_unread = 0;
        }
        self.read_recent(account, jid);
    }

    /// Rozmowa oznaczona jako nieprzeczytana (menu „Oznacz jako nieprzeczytane”).
    pub fn mark_unread(&mut self, account: AccountId, jid: &str) {
        let changed = self.recent.mark_unread(account, jid);
        self.recent_changed(changed);
    }

    /// Wszystkie rozmowy przeczytane (`account` – tylko jednego konta).
    /// Zwraca rozmowy, które miały nieprzeczytane (do zdarzeń `chat-read` sieci wtyczek).
    pub fn mark_all_read(&mut self, account: Option<AccountId>) -> Vec<(AccountId, String)> {
        let mut read: Vec<(AccountId, String)> = self
            .recent
            .all()
            .into_iter()
            .filter(|(a, e)| e.is_unread() && account.is_none_or(|x| x == *a))
            .map(|(a, e)| (a, e.jid.clone()))
            .collect();
        for c in &mut self.chats {
            if account.is_none_or(|a| a.0 == c.account) {
                let key = (AccountId(c.account), c.jid.clone());
                if c.unread > 0 && !read.contains(&key) {
                    read.push(key);
                }
                c.unread = 0;
                c.first_unread = 0;
            }
        }
        let changed = self.recent.mark_all_read(account);
        self.recent_changed(changed);
        let changed = self.events.mark_all_read(account);
        self.events_changed(changed);
        read
    }

    /// Limit próśb o uwagę: `true` i zapamiętany czas, gdy od poprzedniej w tę samą stronę
    /// (`incoming`) minęło co najmniej [`ATTENTION_INTERVAL`].
    pub fn attention_allowed(
        &mut self,
        account: AccountId,
        jid: &str,
        incoming: bool,
        now: i64,
    ) -> bool {
        self.attention_at
            .retain(|_, t| now.saturating_sub(*t) < ATTENTION_INTERVAL);
        let key = (account, jid.to_owned(), incoming);
        if self.attention_at.contains_key(&key) {
            return false;
        }
        self.attention_at.insert(key, now);
        true
    }

    /// Komunikat o prośbie o uwagę w rozmowie (otwiera ją w razie potrzeby).
    pub fn attention_line(
        &mut self,
        account: AccountId,
        jid: &str,
        incoming: bool,
        now: i64,
    ) -> Ui {
        let was_open = self.chat_index(account, jid).is_some();
        let i = self.open_chat(account, jid);
        let text = if incoming {
            hejka_core::i18n::tr(ATTENTION_IN)
        } else {
            hejka_core::i18n::tr(ATTENTION_OUT)
        };
        let line = self.append(
            i,
            ChatLine {
                id: 0,
                time: now,
                incoming: true,
                body: text,
                resource: String::new(),
                history: false,
                system: true,
                ..Default::default()
            },
        );
        Ui::ChatLine {
            account: account.0,
            jid: jid.to_owned(),
            line,
            open: incoming && !was_open,
        }
    }

    /// Nowy identyfikator wysyłanej wiadomości (do potwierdzenia doręczenia, XEP-0184).
    pub fn new_stanza_id(&mut self) -> String {
        if self.stanza_prefix.is_empty() {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default();
            self.stanza_prefix = format!("hk{:x}", nanos & 0xffff_ffff_ffff);
        }
        self.stanza_seq += 1;
        format!("{}-{}", self.stanza_prefix, self.stanza_seq)
    }

    /// Zapamiętuje identyfikator strofy wysłanego wiersza `line`.
    pub fn set_stanza(&mut self, account: AccountId, jid: &str, line: u64, stanza: String) {
        if let Some(i) = self.chat_index(account, jid)
            && let Some(l) = self.chats[i].lines.iter_mut().rev().find(|l| l.id == line)
        {
            // Identyfikator strofy jest też stałym identyfikatorem nadawcy (`origin-id`).
            l.ids.mid.clone_from(&stanza);
            l.stanza = Some(stanza);
        }
    }

    /// Stałe identyfikatory wiadomości w wierszu rozmowy i w jego kopii dla okna.
    fn set_ids(
        &mut self,
        account: AccountId,
        jid: &str,
        line: &mut ChatLine,
        ids: hejka_xmpp::MessageIds,
    ) {
        if let Some(i) = self.chat_index(account, jid)
            && let Some(l) = self.chats[i]
                .lines
                .iter_mut()
                .rev()
                .find(|l| l.id == line.id)
        {
            l.ids.clone_from(&ids);
        }
        line.ids = ids;
    }

    /// Cytat i prośba o znacznik w nowym wierszu (i w jego kopii dla okna).
    fn set_extra(
        &mut self,
        account: AccountId,
        jid: &str,
        line: &mut ChatLine,
        extra: &hejka_xmpp::MessageExtra,
    ) {
        let reply = self.reply_quote(account, jid, extra, &line.body);
        if let Some(i) = self.chat_index(account, jid)
            && let Some(l) = self.chats[i]
                .lines
                .iter_mut()
                .rev()
                .find(|l| l.id == line.id)
        {
            l.markable = extra.markable;
            l.silent = extra.silent;
            l.reply.clone_from(&reply);
            l.styles.clone_from(&extra.styles);
            l.kind = message_kind(extra.kind);
            l.no_reply = extra.no_reply;
            l.encrypted = extra.encrypted;
            l.untrusted = extra.untrusted;
            l.poll.clone_from(&extra.poll);
            l.expires = extra.expires;
        }
        line.expires = extra.expires;
        line.poll.clone_from(&extra.poll);
        line.encrypted = extra.encrypted;
        line.untrusted = extra.untrusted;
        line.markable = extra.markable;
        line.silent = extra.silent;
        line.reply = reply;
        line.styles.clone_from(&extra.styles);
        line.kind = message_kind(extra.kind);
        line.no_reply = extra.no_reply;
        if line.incoming
            && let Some(i) = self.chat_index(account, jid)
        {
            self.chats[i].no_reply = extra.no_reply;
        }
    }

    /// Rozmówcy nie można odpisać (sieć wtyczki, `reply: false`).
    pub fn no_reply(&self, account: AccountId, jid: &str) -> bool {
        self.chat_index(account, jid)
            .is_some_and(|i| self.chats[i].no_reply)
    }

    /// Pokój jest kanałem albo wątkiem z drzewa kanałów konta (sieć wtyczki).
    fn in_tree(&self, account: AccountId, room: &str) -> bool {
        let id = room.split('@').next().unwrap_or(room);
        self.channels
            .get(&account)
            .is_some_and(|nodes| nodes.iter().any(|n| n.id.eq_ignore_ascii_case(id)))
    }

    /// Przestrzeń (serwer) z drzewa kanałów konta.
    pub fn is_space(&self, account: AccountId, id: &str) -> bool {
        self.channels.get(&account).is_some_and(|nodes| {
            nodes
                .iter()
                .any(|n| n.id == id && n.kind == hejka_core::channels::Kind::Space)
        })
    }

    /// Cytat w nowym wierszu z treścią `body`; bez wiadomości w rozmowie – dane nadawcy odpowiedzi
    /// (okno pyta potem o archiwum: `net::chat_quote`).
    fn reply_quote(
        &self,
        account: AccountId,
        jid: &str,
        extra: &hejka_xmpp::MessageExtra,
        body: &str,
    ) -> Option<Quote> {
        (!extra.reply_to.is_empty()).then(|| {
            let given = Quote::unknown(&extra.reply_to, &extra.reply_text, body);
            match self.quote(account, jid, &extra.reply_to) {
                Some(q) => Quote {
                    given: given.given,
                    ..q
                },
                None => given,
            }
        })
    }

    /// Cytat wiadomości o identyfikatorze `mid`, jeśli jest w wierszach rozmowy.
    pub fn quote(&self, account: AccountId, jid: &str, mid: &str) -> Option<Quote> {
        let chat = &self.chats[self.chat_index(account, jid)?];
        chat.lines
            .iter()
            .rev()
            .find(|l| !l.system && l.ids.mid == mid)
            .map(|l| Quote {
                mid: mid.to_owned(),
                line: l.id,
                known: true,
                given: String::new(),
                incoming: l.incoming,
                who: if chat.room.is_some() {
                    l.resource.clone()
                } else {
                    String::new()
                },
                text: hejka_core::sticker::as_text(&hejka_core::format::hidden(&l.body, &l.styles))
                    .chars()
                    .take(QUOTE_LEN)
                    .collect(),
            })
    }

    /// Cytaty wierszy z archiwum i historii sieci, których wiadomości są w rozmowie.
    fn find_quotes(&mut self, account: AccountId, jid: &str) {
        let Some(i) = self.chat_index(account, jid) else {
            return;
        };
        let found: Vec<(u64, Quote)> = self.chats[i]
            .lines
            .iter()
            .filter_map(|l| Some((l.id, l.reply.as_ref().filter(|q| !q.known)?)))
            .filter_map(|(id, old)| {
                let q = self.quote(account, jid, &old.mid)?;
                let given = old.given.clone();
                Some((id, Quote { given, ..q }))
            })
            .collect();
        for (id, q) in found {
            if let Some(l) = self.chats[i].lines.iter_mut().find(|l| l.id == id) {
                l.reply = Some(q);
            }
        }
    }

    /// Miejsce na wiersze do cytowanej wiadomości: karta trzyma ich do [`MAX_JUMP_LINES`].
    pub fn widen(&mut self, account: AccountId, jid: &str) {
        if let Some(i) = self.chat_index(account, jid) {
            self.chats[i].max_lines = MAX_JUMP_LINES;
        }
    }

    /// Wiersz rozmowy (kopia).
    pub fn line(&self, account: AccountId, jid: &str, id: u64) -> Option<ChatLine> {
        let i = self.chat_index(account, jid)?;
        self.chats[i].lines.iter().find(|l| l.id == id).cloned()
    }

    /// Ostatni własny wiersz rozmowy (do poprawki).
    pub fn last_outgoing(&self, account: AccountId, jid: &str) -> Option<ChatLine> {
        let i = self.chat_index(account, jid)?;
        self.chats[i]
            .lines
            .iter()
            .rev()
            .find(|l| !l.incoming && !l.system && !l.history)
            .cloned()
    }

    /// Zmiana wiersza o identyfikatorze nadawcy `mid` (albo – własnego – identyfikatorze strofy)
    /// w kierunku `incoming`; zdarzenie dla okna.
    pub fn change_line(
        &mut self,
        account: AccountId,
        jid: &str,
        incoming: bool,
        mid: &str,
        f: impl FnOnce(&mut ChatLine),
    ) -> Option<Ui> {
        if mid.is_empty() {
            return None;
        }
        let i = self.chat_index(account, jid)?;
        let l = self.chats[i].lines.iter_mut().rev().find(|l| {
            !l.system
                && !l.retracted
                && l.incoming == incoming
                && (l.ids.mid == mid || l.stanza.as_deref() == Some(mid))
        })?;
        f(l);
        Some(Ui::LineChanged {
            account: account.0,
            jid: jid.to_owned(),
            line: l.clone(),
        })
    }

    /// Wiadomość wycofana albo usunięta przez moderatora (`moderated` – powód): bez treści i reakcji,
    /// razem z jej plikami.
    fn remove_message(
        &mut self,
        account: AccountId,
        peer: &str,
        incoming: bool,
        id: &str,
        moderated: Option<&String>,
    ) -> Vec<Ui> {
        let mut of = None;
        let changed = self.change_line(account, peer, incoming, id, |l| {
            l.body.clear();
            l.styles.clear();
            l.retracted = true;
            l.moderated = moderated.cloned();
            l.their_reactions.clear();
            l.my_reactions.clear();
            l.poll = None;
            of = Some(l.clone());
        });
        let mut ui: Vec<Ui> = changed.into_iter().collect();
        // Pliki wycofanej wiadomości konferencji – wiersze tuż pod nią, bez identyfikatora.
        if let (Some(of), Some(i)) = (of, self.chat_index(account, peer)) {
            let files = self.chats[i]
                .lines
                .iter_mut()
                .skip_while(|l| l.id != of.id)
                .skip(1)
                .take_while(|l| {
                    l.ids.mid.is_empty()
                        && (l.time, l.incoming) == (of.time, of.incoming)
                        && l.resource == of.resource
                        && MediaMark::parse(&l.body).is_some()
                });
            for l in files {
                l.body.clear();
                l.retracted = true;
                l.moderated = moderated.cloned();
                ui.push(Ui::LineChanged {
                    account: account.0,
                    jid: peer.to_owned(),
                    line: l.clone(),
                });
            }
        }
        ui
    }

    /// Wiersz o identyfikatorze `line` zmieniony w programie (własna poprawka, reakcja…).
    pub fn change_line_by_id(
        &mut self,
        account: AccountId,
        jid: &str,
        line: u64,
        f: impl FnOnce(&mut ChatLine),
    ) -> Option<Ui> {
        let i = self.chat_index(account, jid)?;
        let l = self.chats[i].lines.iter_mut().find(|l| l.id == line)?;
        f(l);
        Some(Ui::LineChanged {
            account: account.0,
            jid: jid.to_owned(),
            line: l.clone(),
        })
    }

    /// Rozmówca przeczytał wiadomość `id` – ona i wcześniejsze własne są przeczytane.
    fn mark_displayed(&mut self, account: AccountId, jid: &str, id: &str) -> Option<Ui> {
        let i = self.chat_index(account, jid)?;
        let lines = &mut self.chats[i].lines;
        let p = lines
            .iter()
            .rposition(|l| !l.incoming && (l.ids.mid == id || l.stanza.as_deref() == Some(id)))?;
        let mut read = Vec::new();
        for l in lines.range_mut(..=p).rev().take(MAX_DISPLAYED_SCAN) {
            if l.incoming || l.system {
                continue;
            }
            if l.displayed {
                break;
            }
            l.displayed = true;
            read.push(l.id);
        }
        (!read.is_empty()).then(|| Ui::Displayed {
            account: account.0,
            jid: jid.to_owned(),
            lines: read,
        })
    }

    /// Identyfikator ostatniej przeczytanej wiadomości z prośbą o znacznik, jeśli jeszcze nie
    /// wysłaliśmy dla niej „przeczytane”.
    pub fn displayed_target(&mut self, account: AccountId, jid: &str) -> Option<String> {
        let i = self.chat_index(account, jid)?;
        let c = &mut self.chats[i];
        let mid = c
            .lines
            .iter()
            .rev()
            .find(|l| l.incoming && !l.history && !l.system)
            .filter(|l| l.markable && !l.ids.mid.is_empty())
            .map(|l| l.ids.mid.clone())?;
        if c.displayed_sent == mid {
            return None;
        }
        c.displayed_sent.clone_from(&mid);
        Some(mid)
    }

    /// Stany kont, dla których program musi trzymać połączenie w tle (Android: usługa
    /// pierwszoplanowa) – bez kont z włączonymi powiadomieniami push (XEP-0357).
    pub fn background_states(&self) -> Vec<&ConnState> {
        self.conn
            .iter()
            .filter(|(a, _)| self.push.get(a) != Some(&hejka_xmpp::PushState::Enabled))
            .map(|(_, s)| s)
            .collect()
    }

    /// Konta, które łączą się, są połączone albo czekają na ponowienie.
    pub fn active_accounts(&self) -> Vec<AccountId> {
        self.conn
            .iter()
            .filter(|(_, s)| !matches!(s, ConnState::Offline | ConnState::AuthFailed { .. }))
            .map(|(a, _)| *a)
            .collect()
    }

    /// Usuwa wszystko, co dotyczy usuniętego konta.
    pub fn forget_account(&mut self, account: AccountId) {
        self.roster.remove_account(account);
        self.conn.remove(&account);
        self.push.remove(&account);
        self.encryption.retain(|(a, _), _| *a != account);
        self.chats.retain(|c| c.account != account.0);
        self.auth_requests.retain(|(a, ..)| *a != account);
        self.blocked.remove(&account);
        self.closed_tabs.retain(|t| t.account != account.0);
        let changed = self.recent.remove_account(account);
        self.recent_changed(changed);
        let changed = self.events.remove_account(account);
        self.events_changed(changed);
        let changed = self.chat_state.remove_account(account);
        self.chat_state_changed(changed);
    }

    /// Kłódka rozmowy sieci wtyczki.
    pub fn encryption(&self, account: AccountId, jid: &str) -> Option<&hejka_xmpp::EncryptionMark> {
        self.encryption.get(&(account, jid.to_owned()))
    }

    /// Koniec sesji konta – jego kłódki znikają (wtyczka poda je od nowa po połączeniu).
    fn drop_encryption(&mut self, account: AccountId) -> Vec<Ui> {
        let mut gone = Vec::new();
        self.encryption.retain(|(a, jid), _| {
            if *a == account {
                gone.push(Ui::ChatEncryption {
                    account: account.0,
                    jid: jid.clone(),
                });
            }
            *a != account
        });
        gone
    }

    /// Zakładka oglądana (aktywna w aktywnym oknie): rozmowa przeczytana.
    pub fn mark_read(&mut self, account: AccountId, jid: &str) {
        if let Some(i) = self.chat_index(account, jid) {
            self.chats[i].unread = 0;
            self.chats[i].viewed = true;
        }
        self.read_recent(account, jid);
    }

    /// Dopisuje wiersz do rozmowy (otwiera ją w razie potrzeby).
    pub fn push_line(
        &mut self,
        account: AccountId,
        jid: &str,
        incoming: bool,
        body: String,
        resource: String,
        time: i64,
    ) -> (ChatLine, bool) {
        let preview = body.clone();
        self.push_previewed(account, jid, incoming, (body, &preview), resource, time)
    }

    /// Jak [`Self::push_line`]; `body` – treść i jej podgląd na liście ostatnich (bez spoilerów).
    fn push_previewed(
        &mut self,
        account: AccountId,
        jid: &str,
        incoming: bool,
        (body, preview): (String, &str),
        resource: String,
        time: i64,
    ) -> (ChatLine, bool) {
        let was_open = self.chat_index(account, jid).is_some();
        let i = self.open_chat(account, jid);
        let kind = self.recent_kind(account, jid);
        // Nowa wiadomość przywraca ukrytą rozmowę na listę.
        self.set_archived(account, jid, false);
        if incoming {
            self.note_recent(account, jid, kind, time, false, preview, "", Bump::Count);
        } else {
            // Odpowiedź (także z innego urządzenia – kopia) = rozmowa przeczytana.
            self.note_recent(account, jid, kind, time, true, preview, "", Bump::None);
            self.read_recent(account, jid);
        }
        self.next_line += 1;
        let line = ChatLine {
            id: self.next_line,
            time,
            incoming,
            body,
            resource,
            history: false,
            system: false,
            ..Default::default()
        };
        let chat = &mut self.chats[i];
        if chat.lines.len() >= chat.max_lines {
            chat.lines.pop_front();
        }
        chat.lines.push_back(line.clone());
        if incoming {
            chat.unread += 1;
            chat.typing = None;
            if chat.first_unread == 0 {
                chat.first_unread = line.id;
            }
        } else {
            chat.unread = 0;
            chat.first_unread = 0;
        }
        (line, !was_open)
    }

    /// Wiadomość z czasu bez połączenia, dopisana już do archiwum: w otwartej karcie – wiersz, bez karty –
    /// sam licznik (treść wczyta się z archiwum przy otwarciu).
    #[allow(clippy::too_many_arguments)]
    pub fn missed(
        &mut self,
        account: AccountId,
        peer: &str,
        resource: String,
        body: String,
        time: i64,
        ids: hejka_xmpp::MessageIds,
        encrypted: bool,
        reply: hejka_xmpp::ReplyTo,
        now: i64,
    ) -> Vec<Ui> {
        if self.chat_index(account, peer).is_none() {
            let kind = self.recent_kind(account, peer);
            self.note_recent(
                account,
                peer,
                kind,
                time,
                false,
                &body,
                &resource,
                Bump::Count,
            );
            return Vec::new();
        }
        let ev = Event::Message {
            from: peer.to_owned(),
            resource,
            body,
            truncated: false,
            sent: Some(time),
            ids,
            extra: hejka_xmpp::MessageExtra {
                encrypted,
                reply_to: reply.id,
                reply_text: reply.text,
                silent: true,
                ..Default::default()
            },
        };
        self.apply(account, ev, now)
    }

    /// Wstawia na początek pustej rozmowy wiersze z archiwum `(czas, przychodzący, treść)`.
    /// Rozmowa, która ma już wiersze, zostaje bez zmian.
    pub fn add_history<L: Into<OldLine>>(&mut self, account: AccountId, jid: &str, lines: Vec<L>) {
        let Some(i) = self.chat_index(account, jid) else {
            return;
        };
        if !self.chats[i].lines.is_empty() {
            return;
        }
        for l in lines.into_iter().take(MAX_LINES) {
            let mut line = ChatLine::from(l.into());
            self.next_line += 1;
            line.id = self.next_line;
            self.chats[i].lines.push_back(line);
        }
        self.find_quotes(account, jid);
        // Kreska „Nowe wiadomości” przed pierwszą nieprzeczytaną (ostatnie przychodzące z archiwum).
        // Licznik pokoju to same wzmianki, więc nie wskazuje miejsca.
        let unread = self.recent.unread(account, jid) as usize;
        let chat = &mut self.chats[i];
        if unread > 0 && chat.first_unread == 0 && chat.room.is_none() {
            let mut left = unread;
            for l in chat.lines.iter().rev() {
                if l.incoming {
                    chat.first_unread = l.id;
                    left -= 1;
                    if left == 0 {
                        break;
                    }
                }
            }
        }
    }

    /// Czas najstarszego wiersza zakładki rozmowy (nie pokoju) – granica dla „Wczytaj ostatnią
    /// rozmowę”; `Some(None)` – zakładka bez wierszy, `None` – brak zakładki albo pokój.
    pub fn oldest_line_time(&self, account: AccountId, jid: &str) -> Option<Option<i64>> {
        let c = &self.chats[self.chat_index(account, jid)?];
        if c.room.is_some() {
            return None;
        }
        Some(c.lines.iter().filter(|l| !l.system).map(|l| l.time).min())
    }

    /// „Wczytaj ostatnią rozmowę”: wiersze z archiwum (od najstarszego) przed bieżącymi, do
    /// [`MAX_LINES`] w zakładce. Wynik – liczba dołożonych.
    pub fn prepend_history<L: Into<OldLine>>(
        &mut self,
        account: AccountId,
        jid: &str,
        lines: Vec<L>,
    ) -> usize {
        let Some(i) = self.chat_index(account, jid) else {
            return 0;
        };
        let room = self.chats[i]
            .max_lines
            .saturating_sub(self.chats[i].lines.len());
        let skip = lines.len().saturating_sub(room);
        let mut added = 0;
        for l in lines.into_iter().skip(skip).rev() {
            let mut line = ChatLine::from(l.into());
            self.next_line += 1;
            line.id = self.next_line;
            self.chats[i].lines.push_front(line);
            added += 1;
        }
        self.find_quotes(account, jid);
        added
    }

    /// [`Model::prepend_history`] dla wierszy przeczytanych z archiwum sprzed `before`
    /// ([`Model::oldest_line_time`]). `None` – w czasie odczytu najstarszy wiersz się zmienił (inne wczytanie
    /// starszych, zamknięta zakładka): te wiersze byłyby powtórzone albo nie na miejscu, trzeba czytać od nowa.
    pub fn prepend_before(
        &mut self,
        account: AccountId,
        jid: &str,
        before: Option<i64>,
        lines: Vec<OldLine>,
    ) -> Option<usize> {
        (self.oldest_line_time(account, jid) == Some(before))
            .then(|| self.prepend_history(account, jid, lines))
    }

    /// Najstarszy wiersz zakładki (rozmowy albo konferencji) – granica strony historii z sieci;
    /// `Some(None)` – zakładka bez wiadomości, `None` – bez zakładki.
    pub fn oldest_line(
        &self,
        account: AccountId,
        jid: &str,
    ) -> Option<Option<hejka_xmpp::HistoryBefore>> {
        let c = &self.chats[self.chat_index(account, jid)?];
        Some(
            c.lines
                .iter()
                .find(|l| !l.system)
                .map(|l| hejka_xmpp::HistoryBefore {
                    time: l.time,
                    id: l.ids.mid.clone(),
                }),
        )
    }

    /// Najstarszy wiersz zakładki jako granica strony archiwum; `Some(None)` – zakładka bez
    /// wiadomości, `None` – bez zakładki.
    pub fn archive_edge(
        &self,
        account: AccountId,
        jid: &str,
    ) -> Option<Option<hejka_core::archive::Edge>> {
        let c = &self.chats[self.chat_index(account, jid)?];
        let mut lines = c.lines.iter().filter(|l| !l.system);
        Some(lines.next().map(|l| hejka_core::archive::Edge {
            time: l.time,
            incoming: l.incoming,
            sid: l.ids.sid.clone(),
            mid: l.ids.mid.clone(),
            same_time: 1 + lines.filter(|x| x.time == l.time).count(),
        }))
    }

    /// Wolne miejsce na starsze wiersze w zakładce (do [`MAX_LINES`]).
    pub fn history_room(&self, account: AccountId, jid: &str) -> usize {
        self.chat_index(account, jid)
            .map(|i| &self.chats[i])
            .map_or(0, |c| c.max_lines.saturating_sub(c.lines.len()))
    }

    /// Strona historii z sieci (od najstarszej) nad wierszami zakładki, bez wiadomości już
    /// pokazanych; przy braku miejsca – najnowsze ze strony. Wynik – liczba dołożonych. Pliki
    /// wiadomości (`media`) to osobne wiersze pod nią; bez treści pierwszy plik jest jej wierszem.
    pub fn prepend_page(
        &mut self,
        account: AccountId,
        jid: &str,
        lines: Vec<hejka_xmpp::HistoryLine>,
    ) -> usize {
        let Some(i) = self.chat_index(account, jid) else {
            return 0;
        };
        let shown = &self.chats[i].lines;
        let fresh: Vec<ChatLine> = lines
            .into_iter()
            .filter(|l| !shown.iter().any(|s| same_line(l, s)))
            .flat_map(page_lines)
            .collect();
        let room = self.chats[i].max_lines.saturating_sub(shown.len());
        let skip = fresh.len().saturating_sub(room);
        let added = fresh.len() - skip;
        for mut l in fresh.into_iter().skip(skip).rev() {
            self.next_line += 1;
            l.id = self.next_line;
            self.chats[i].lines.push_front(l);
        }
        self.find_quotes(account, jid);
        added
    }

    /// Najnowsza strona historii sieci (od najstarszej) do zakładki pokazującej już wiersze z archiwum programu:
    /// brakujące wiadomości trafiają na swoje miejsce w czasie, znane dostają bieżącą treść i reakcje. `more` – sieć
    /// ma jeszcze starsze: gdy strona nie styka się z wierszami z archiwum, te znikają z zakładki (w archiwum
    /// zostają), bo między nimi a stroną jest luka, którą wczyta przewinięcie w górę.
    pub fn merge_latest(
        &mut self,
        account: AccountId,
        jid: &str,
        lines: Vec<hejka_xmpp::HistoryLine>,
        more: bool,
    ) -> Merged {
        let mut out = Merged::default();
        let (Some(i), Some(oldest)) = (
            self.chat_index(account, jid),
            lines.iter().map(|l| l.time).min(),
        ) else {
            return out;
        };
        let shown = &mut self.chats[i].lines;
        if more && !lines.iter().any(|l| shown.iter().any(|s| same_line(l, s))) {
            shown.retain(|s| s.system || !s.history || s.time >= oldest);
        }
        for l in lines {
            if let Some(s) = self.chats[i].lines.iter_mut().find(|s| same_line(&l, s)) {
                out.changed.extend(refresh_line(s, l));
                continue;
            }
            for line in page_lines(l) {
                self.insert_by_time(i, line);
                out.added += 1;
            }
        }
        self.find_quotes(account, jid);
        out
    }

    /// Wiersz historii na swoim miejscu w czasie; w pełnej zakładce wypada najstarszy.
    fn insert_by_time(&mut self, i: usize, mut line: ChatLine) -> u64 {
        self.next_line += 1;
        line.id = self.next_line;
        let id = line.id;
        let chat = &mut self.chats[i];
        let at = chat
            .lines
            .iter()
            .rposition(|s| s.time <= line.time)
            .map_or(0, |p| p + 1);
        chat.lines.insert(at, line);
        if chat.lines.len() > chat.max_lines {
            chat.lines.pop_front();
        }
        id
    }

    /// Konto bez połączenia: pokoje bez uczestników (zakładki zostają).
    fn rooms_offline(&mut self, account: AccountId) {
        self.channels.remove(&account);
        for c in self.chats.iter_mut().filter(|c| c.account == account.0) {
            if let Some(r) = c.room.as_mut() {
                r.joined = false;
                r.occupants.clear();
            }
        }
    }

    /// Stan i opis konta: wybrany dla niego albo wspólny.
    /// Własny pełny JID (`konto/zasób`) połączonego konta.
    /// Adres rozmowy w archiwum: rozmowa z jednym zasobem kontaktu z listy („kontakt/zasób”)
    /// trafia do wspólnej historii kontaktu; pozostałe adresy (pokoje, rozmowy prywatne z pokoju,
    /// inne połączenia własnego konta) – bez zmian.
    pub fn archive_peer(&self, account: AccountId, jid: &str) -> String {
        if let Some((bare, _)) = jid.split_once('/')
            && self.roster.get(account, bare).is_some()
            && self.own_full(account).and_then(|j| j.split('/').next()) != Some(bare)
            && !self.is_room(account, bare)
        {
            return bare.to_owned();
        }
        jid.to_owned()
    }

    fn own_full(&self, account: AccountId) -> Option<&str> {
        match self.conn.get(&account) {
            Some(ConnState::Online { jid }) => Some(jid.as_str()),
            _ => None,
        }
    }

    /// `resource` to zasób bieżącego połączenia konta.
    fn is_own_full(&self, account: AccountId, resource: &str) -> bool {
        self.own_full(account)
            .and_then(|j| j.split_once('/'))
            .is_some_and(|(_, r)| r == resource)
    }

    pub fn own_of(&self, account: AccountId) -> (Availability, String) {
        self.own_by
            .get(&account)
            .cloned()
            .unwrap_or_else(|| self.own.clone())
    }

    /// Stan zbiorczy (karta „Ja”, zasobnik): najbardziej dostępny stan połączonych kont,
    /// „Rozłączony”, gdy żadne nie jest połączone.
    pub fn combined_own(&self) -> Availability {
        self.conn
            .iter()
            .filter(|(_, c)| matches!(c, ConnState::Online { .. }))
            .map(|(id, _)| self.own_of(*id).0)
            .min_by_key(|a| availability_rank(*a))
            .unwrap_or(Availability::Unavailable)
    }

    /// Czy któreś konto jest połączone.
    pub fn any_online(&self) -> bool {
        self.conn
            .values()
            .any(|c| matches!(c, ConnState::Online { .. }))
    }

    /// Lista z pamięci (wersjonowana lista z poprzedniego połączenia) przed odpowiedzią serwera: kontakty
    /// widoczne od razu jako rozłączone – jak po rozłączeniu konta. Tylko gdy konto nie ma jeszcze listy;
    /// `true` – lista się zmieniła. Pełna lista od serwera zastępuje ją potem jak zwykle.
    pub fn preload_roster(&mut self, account: AccountId, contacts: Vec<Contact>) -> bool {
        if contacts.is_empty() || !self.roster.contacts(account).is_empty() {
            return false;
        }
        self.roster.replace(account, contacts);
        true
    }

    /// Zdarzenie połączenia konta → zmiany stanu i zdarzenia dla okien.
    pub fn apply(&mut self, account: AccountId, ev: Event, now: i64) -> Vec<Ui> {
        let mut ui = Vec::new();
        match ev {
            Event::Connecting => {
                self.suspended.remove(&account);
                self.own_resources.remove(&account);
                self.rooms_offline(account);
                ui.extend(self.drop_encryption(account));
                self.conn.insert(account, ConnState::Connecting);
                self.roster.account_offline(account);
                ui.extend([Ui::AccountsChanged, Ui::RosterChanged]);
            }
            Event::Retrying { reason, retry_in } => {
                self.conn.insert(
                    account,
                    ConnState::Retrying {
                        reason,
                        seconds: retry_in.as_secs(),
                    },
                );
                ui.push(Ui::AccountsChanged);
            }
            Event::AuthFailed { reason } => {
                self.conn.insert(
                    account,
                    ConnState::AuthFailed {
                        reason: reason.clone(),
                    },
                );
                self.add_event(account, EventKind::Error, "", &reason, None, now);
                ui.extend([Ui::AccountsChanged, Ui::Notice(reason)]);
            }
            // Konflikt zasobów (wzór: AQQ) – konto rozłączone bez ponawiania; komunikat o utracie
            // połączenia tylko, gdy serwer podał powód.
            Event::ResourceConflict { reason } => {
                let server = self
                    .own_full(account)
                    .and_then(|j| j.split('@').nth(1))
                    .map(|d| d.split('/').next().unwrap_or(d).to_owned())
                    .unwrap_or_default();
                self.conn.insert(account, ConnState::Offline);
                ui.push(Ui::AccountsChanged);
                if !reason.is_empty() {
                    let text = tr!(
                        "Utracono połączenie z serwerem Jabbera.\nNazwa serwera: {server}\nPowód: {reason}",
                        server = server,
                        reason = reason
                    );
                    self.add_event(account, EventKind::Error, "", &text, None, now);
                    ui.push(Ui::Notice(text));
                }
            }
            Event::Online { jid } => {
                self.event_handled(account, EventKind::Error, "");
                self.conn.insert(account, ConnState::Online { jid });
                ui.push(Ui::AccountsChanged);
            }
            // Zerwane łącze z sesją do wznowienia: tylko „łączenie” – lista i pokoje zostają.
            // Archiwum serwera trafia wprost do archiwum programu (`net`), nie do okien.
            // Zakładki pokojów – do ustawień (`bookmarks`), nie do okien. Rozszerzenia XMPP
            // wtyczek – tylko do wtyczek (`plugins`).
            // Strona historii – odpowiedź na polecenie okna (`net::chat_history_older`).
            Event::ArchivedMessage { .. }
            | Event::ArchiveSynced { .. }
            | Event::HistoryPage { .. }
            | Event::EmojiSet { .. }
            | Event::EmojiImage { .. }
            | Event::StickerSet { .. }
            | Event::GifSupport { .. }
            | Event::GifResults { .. }
            | Event::GifFile { .. }
            | Event::StickerFile { .. }
            | Event::Bookmarks { .. }
            | Event::PluginIq { .. }
            | Event::PluginIqResult { .. }
            | Event::PluginExtension { .. }
            | Event::OmemoState(_)
            | Event::LoginState(_)
            | Event::OmemoDevices { .. }
            | Event::RosterCache(_) => {}
            Event::Push(state) => {
                self.push.insert(account, state);
                ui.push(Ui::AccountsChanged);
            }
            Event::Suspended => {
                self.suspended.insert(account);
                self.conn.insert(account, ConnState::Connecting);
                ui.push(Ui::AccountsChanged);
            }
            Event::Resumed { jid } => {
                self.suspended.remove(&account);
                self.conn.insert(account, ConnState::Online { jid });
                ui.push(Ui::AccountsChanged);
            }
            Event::Closed => {
                self.suspended.remove(&account);
                // Odrzucone hasło zostaje widoczne do następnej próby.
                if !matches!(self.conn.get(&account), Some(ConnState::AuthFailed { .. })) {
                    self.conn.insert(account, ConnState::Offline);
                }
                self.roster.account_offline(account);
                self.rooms_offline(account);
                ui.extend(self.drop_encryption(account));
                self.own_resources.remove(&account);
                ui.extend([Ui::AccountsChanged, Ui::RosterChanged]);
            }
            // Stan konta zmieniony w innym programie (sieć wtyczki): jak stan wybrany dla tego
            // konta – bez wysyłania do sieci (sesja go już ma).
            Event::OwnStatus {
                availability,
                status,
            } => {
                self.own_by.insert(account, (availability, status));
                ui.push(Ui::AccountsChanged);
            }
            Event::OwnResource {
                resource,
                availability,
                status,
            } => {
                // Bieżące połączenie nie jest „innym połączeniem” (drugi bezpiecznik obok sesji).
                let current = self.is_own_full(account, &resource);
                let list = self.own_resources.entry(account).or_default();
                if availability == Availability::Unavailable || current {
                    list.remove(&resource);
                } else if list.len() < MAX_OWN_RESOURCES || list.contains_key(&resource) {
                    list.insert(resource, (availability, status));
                }
                ui.push(Ui::AccountsChanged);
            }
            Event::Roster(list) => {
                // Nadawcy spoza listy zostają w swojej grupie, dopóki nie trafią na listę.
                let strangers: Vec<Contact> = self
                    .roster
                    .members(STRANGERS)
                    .into_iter()
                    .filter(|(a, c)| *a == account && !list.iter().any(|l| l.jid == c.jid))
                    .map(|(_, c)| c)
                    .collect();
                let mut all = list;
                all.extend(strangers);
                self.roster.replace(account, all);
                ui.push(Ui::RosterChanged);
            }
            Event::RosterChanged { jid, contact } => {
                match contact {
                    Some(c) => self.roster.upsert(account, c),
                    None => {
                        self.roster.remove(account, &jid);
                    }
                }
                ui.push(Ui::RosterChanged);
            }
            Event::Presence {
                jid,
                resource,
                availability,
                status,
                priority,
            } => {
                let was = self.roster.presence(account, &jid).0;
                if self.roster.set_presence(
                    account,
                    &jid,
                    &resource,
                    availability,
                    &status,
                    priority,
                ) {
                    ui.push(Ui::RosterChanged);
                    if was == Availability::Unavailable
                        && self.roster.presence(account, &jid).0 != Availability::Unavailable
                    {
                        ui.push(Ui::ContactOnline {
                            account: account.0,
                            jid: jid.clone(),
                        });
                    }
                }
            }
            Event::Message {
                from,
                resource,
                body,
                truncated,
                sent,
                ids,
                mut extra,
            } => {
                // Wiadomość wysłana do własnego, bieżącego połączenia wraca od niego samego – jest już
                // w rozmowie jako wysłana, drugi raz (jako przychodząca) jej nie pokazujemy.
                if self.own_full(account) == Some(from.as_str())
                    || self.picture_shown(account, &from, true, &body, &ids)
                {
                    return ui;
                }
                if !from.contains('/') && self.roster.get(account, &from).is_none() {
                    let c = Contact::new(
                        from.clone(),
                        None,
                        [STRANGERS.to_owned()],
                        Subscription::None,
                        false,
                    );
                    self.roster.upsert(account, c);
                    ui.push(Ui::RosterChanged);
                }
                // Nazwa od sieci tylko dla rozmówcy spoza listy – nie podszyje się pod kontakt z listy.
                let stranger = self
                    .roster
                    .get(account, &from)
                    .is_some_and(|c| c.groups.iter().any(|g| g == STRANGERS));
                if stranger
                    && extra.nick.is_some()
                    && self.roster.set_nick(account, &from, extra.nick.clone())
                {
                    ui.push(Ui::RosterChanged);
                }
                // Wiadomość doręczona z opóźnieniem (XEP-0203) – z czasem wysłania, nie odbioru.
                let time = sent.map_or(now, |t| t.min(now));
                // Sam obrazek (sieć wtyczki, `media`) – pierwszy plik jest wierszem wiadomości;
                // zaległy bez dźwięku i powiadomienia.
                let mut media = std::mem::take(&mut extra.media).into_iter();
                extra.silent |= sent.is_some() && body.trim().is_empty();
                extra.silent |= self.muted(account, &from, now);
                let body = line_body(body, &mut media);
                let preview = hejka_core::format::hidden(&body, &extra.styles);
                let body = (body, preview.as_str());
                let (mut line, open) =
                    self.push_previewed(account, &from, true, body, resource, time);
                self.set_ids(account, &from, &mut line, ids);
                self.set_extra(account, &from, &mut line, &extra);
                let files = self.media_lines(account, &from, &line, media);
                ui.push(Ui::ChatLine {
                    account: account.0,
                    jid: from,
                    line,
                    open,
                });
                ui.extend(files);
                if truncated {
                    ui.push(Ui::Notice(tr!(
                        "Otrzymana wiadomość była za długa i została skrócona"
                    )));
                }
            }
            Event::MessageSent {
                to,
                body,
                ids,
                mut extra,
            } => {
                // Kopia z innego połączenia: wiersz wysłany, bez otwierania okna rozmów.
                if self.own_full(account) == Some(to.as_str())
                    || self.picture_shown(account, &to, false, &body, &ids)
                {
                    return ui;
                }
                let mut media = std::mem::take(&mut extra.media).into_iter();
                let body = line_body(body, &mut media);
                let preview = hejka_core::format::hidden(&body, &extra.styles);
                let body = (body, preview.as_str());
                let (mut line, _) =
                    self.push_previewed(account, &to, false, body, String::new(), now);
                self.set_ids(account, &to, &mut line, ids);
                self.set_extra(account, &to, &mut line, &extra);
                let files = self.media_lines(account, &to, &line, media);
                ui.push(Ui::ChatLine {
                    account: account.0,
                    jid: to,
                    line,
                    open: false,
                });
                ui.extend(files);
            }
            Event::Delivered { from, id } => {
                // Potwierdzenie tylko dla naszej, wysłanej i jeszcze niepotwierdzonej wiadomości.
                if let Some(i) = self.chat_index(account, &from)
                    && let Some(l) = self.chats[i].lines.iter_mut().rev().find(|l| {
                        !l.incoming && (l.stanza.as_deref() == Some(id.as_str()) || l.ids.mid == id)
                    })
                    && !l.delivered
                {
                    l.delivered = true;
                    ui.push(Ui::Delivered {
                        account: account.0,
                        jid: from,
                        line: l.id,
                    });
                }
            }
            Event::Displayed { from, id } => {
                ui.extend(self.mark_displayed(account, &from, &id));
            }
            Event::ReadElsewhere { peer } => {
                if self
                    .chat_index(account, &peer)
                    .is_some_and(|i| self.chats[i].unread > 0)
                    // Pokój bez wzmianki ma sam znak „nowe”, bez licznika.
                    || self
                        .recent
                        .get(account, &peer)
                        .is_some_and(|e| e.is_unread())
                {
                    self.mark_read_everywhere(account, &peer);
                    ui.push(Ui::ReadElsewhere {
                        account: account.0,
                        jid: peer,
                    });
                }
            }
            Event::ChatEncryption { peer, mark } => {
                let key = (account, peer);
                let changed = match mark {
                    Some(mark) => {
                        // Limit na wypadek wtyczki, która zgłasza coraz to nowe adresy.
                        if self.encryption.len() >= MAX_ENCRYPTION_MARKS
                            && !self.encryption.contains_key(&key)
                        {
                            return ui;
                        }
                        self.encryption.insert(key.clone(), mark.clone()) != Some(mark)
                    }
                    None => self.encryption.remove(&key).is_some(),
                };
                if changed {
                    ui.push(Ui::ChatEncryption {
                        account: account.0,
                        jid: key.1,
                    });
                }
            }
            Event::Corrected {
                peer,
                incoming,
                replaces,
                body,
                styles,
            } => {
                let changed = self.change_line(account, &peer, incoming, &replaces, |l| {
                    l.body = body;
                    l.styles = styles;
                    l.edited = true;
                });
                ui.extend(changed);
            }
            Event::ImagesFilled { peer, id, images } => {
                // Obrazki doładowane przez sieć wtyczki (od 0.9.11) – nie poprawka, bez „edited”.
                let changed = self.change_line(account, &peer, true, &id, |l| {
                    l.body = hejka_core::media::fill_waiting(&l.body, &images);
                });
                ui.extend(changed);
            }
            Event::MediaFilled {
                peer,
                incoming,
                id,
                mark,
            } => {
                // Obrazek odnośnika dosłany przez sieć – nie poprawka; treść poprawiona albo wycofana
                // w międzyczasie zostaje.
                let changed = self.change_line(account, &peer, incoming, &id, |l| {
                    if !l.edited && !l.retracted {
                        l.body = mark;
                        l.styles.clear();
                    }
                });
                ui.extend(changed);
            }
            Event::MediaReady { peer, mark, body } => {
                // Ten sam plik może być w kilku wierszach rozmowy.
                let Some(i) = self.chat_index(account, &peer) else {
                    return ui;
                };
                for l in self.chats[i].lines.iter_mut().filter(|l| l.body == mark) {
                    l.body.clone_from(&body);
                    ui.push(Ui::LineChanged {
                        account: account.0,
                        jid: peer.clone(),
                        line: l.clone(),
                    });
                }
            }
            Event::MessageHidden { peer, incoming, id } => {
                ui.extend(self.hide_message(account, &peer, incoming, &id));
            }
            Event::MessageExpires {
                peer,
                incoming,
                id,
                at,
            } => self.set_expires(account, &peer, incoming, &id, at),
            Event::ChatFlag { peer, flag } => match flag {
                hejka_xmpp::ChatFlag::Muted(until) => {
                    self.set_muted(account, &peer, until, now);
                }
                hejka_xmpp::ChatFlag::Archived(on) => {
                    self.set_archived(account, &peer, on);
                }
                // Przypięte są w ustawieniach (`net`).
                hejka_xmpp::ChatFlag::Pinned(_) => {}
            },
            Event::Retracted { peer, incoming, id } => {
                ui.extend(self.remove_message(account, &peer, incoming, &id, None));
            }
            Event::RoomMessageRemoved {
                room,
                id,
                moderated,
                line,
            } => {
                let known = self.chat_index(account, &room).is_some_and(|i| {
                    let mut lines = self.chats[i].lines.iter();
                    lines.any(|l| !l.system && l.ids.mid == id)
                });
                for incoming in [true, false] {
                    ui.extend(self.remove_message(
                        account,
                        &room,
                        incoming,
                        &id,
                        moderated.as_ref(),
                    ));
                }
                // Usunięta, zanim ją zobaczyliśmy: ślad na swoim miejscu, jak historia – bez licznika,
                // powiadomienia i wpisu w archiwum.
                if let (false, Some(l), Some(i)) = (known, line, self.chat_index(account, &room)) {
                    for line in page_lines(*l) {
                        let line = self.append(i, line);
                        ui.push(Ui::ChatLine {
                            account: account.0,
                            jid: room.clone(),
                            line,
                            open: false,
                        });
                    }
                }
            }
            Event::Reacted {
                peer,
                incoming,
                id,
                reactions,
            } => {
                // Reakcja może dotyczyć wiadomości w obu kierunkach.
                let changed = [true, false].into_iter().find_map(|dir| {
                    self.change_line(account, &peer, dir, &id, |l| {
                        if incoming {
                            l.their_reactions.clone_from(&reactions);
                        } else {
                            l.my_reactions.clone_from(&reactions);
                        }
                    })
                });
                ui.extend(changed);
            }
            Event::Attention { from } => {
                // Tylko od kontaktów z listy (nie od obcych i nie z pokojów) i nie częściej niż
                // co ATTENTION_INTERVAL – prośba trzęsie oknem i gra dźwięk.
                let known = self
                    .roster
                    .get(account, &from)
                    .is_some_and(|c| !c.groups.iter().any(|g| g == STRANGERS));
                if known && self.attention_allowed(account, &from, true, now) {
                    // Wyciszona rozmowa: sam wpis, bez dźwięku, trzęsienia i otwierania okna.
                    let muted = self.muted(account, &from, now);
                    let mut line = self.attention_line(account, &from, true, now);
                    if let (true, Ui::ChatLine { open, .. }) = (muted, &mut line) {
                        *open = false;
                    }
                    ui.push(line);
                    if !muted {
                        ui.push(Ui::Attention {
                            account: account.0,
                            jid: from,
                        });
                    }
                }
            }
            Event::ChatState { from, state, .. } => {
                if let Some(i) = self.chat_index(account, &from) {
                    self.chats[i].typing = Some(state);
                    ui.push(Ui::ChatState {
                        account: account.0,
                        jid: from,
                        state,
                    });
                }
            }
            Event::RoomTyping { room, nick, typing } => {
                if self.chat_index(account, &room).is_some() {
                    ui.push(Ui::RoomTyping {
                        account: account.0,
                        room,
                        nick,
                        typing,
                    });
                }
            }
            Event::RoomSendTyping { room, on } => {
                if let Some(state) = self.room_mut(account, &room)
                    && state.typing != on
                {
                    state.typing = on;
                    ui.push(Ui::RoomChanged {
                        account: account.0,
                        room,
                    });
                }
            }
            Event::NotSent { peer, id, text } => {
                match self.change_line(account, &peer, false, &id, |l| {
                    l.failed = Some(text.clone());
                }) {
                    Some(line) => ui.push(line),
                    // Wiersza już nie ma (rozmowa zamknięta) – komunikat programu.
                    None => ui.push(Ui::Notice(if text.is_empty() {
                        tr!("Wiadomość nie została wysłana")
                    } else {
                        tr!("Wiadomość nie została wysłana: {reason}", reason = text)
                    })),
                }
            }
            Event::SentEncrypted { peer, id } => {
                ui.extend(self.change_line(account, &peer, false, &id, |l| l.encrypted = true));
            }
            Event::PollChanged {
                peer,
                incoming,
                id,
                poll,
            } => {
                // Tylko wiersz, który już jest ankietą – zmiana nie zakłada jej w cudzej wiadomości.
                ui.extend(self.change_line(account, &peer, incoming, &id, |l| {
                    if l.poll.is_some() {
                        l.poll = Some(poll);
                    }
                }));
            }
            Event::AuthorizationRequest { from, nick } => {
                if !self
                    .auth_requests
                    .iter()
                    .any(|(a, j, _)| *a == account && *j == from)
                {
                    if self.auth_requests.len() >= MAX_AUTH_REQUESTS {
                        self.auth_requests.pop_front();
                    }
                    self.auth_requests
                        .push_back((account, from.clone(), nick.clone()));
                    let who = nick.as_deref().unwrap_or("");
                    let text = if who.is_empty() {
                        tr!("Prośba o autoryzację")
                    } else {
                        tr!("Prośba o autoryzację – {who}", who = who)
                    };
                    self.add_event(account, EventKind::Auth, &from, &text, None, now);
                    ui.push(Ui::AuthRequest {
                        account: account.0,
                        jid: from,
                        nick,
                    });
                }
            }
            Event::Nick { jid, nick } => {
                if self.roster.set_nick(account, &jid, nick) {
                    ui.push(Ui::RosterChanged);
                }
            }
            Event::Tune { jid, tune } => {
                let tune = tune.map(|t| NowPlaying::new(&t.artist, &t.title, &t.source, t.length));
                if self.roster.set_tune(account, &jid, tune) {
                    ui.push(Ui::RosterChanged);
                }
            }
            Event::AuthorizationRevoked { from } => {
                self.add_event(
                    account,
                    EventKind::AuthRevoked,
                    &from,
                    &tr!("Odrzucono albo cofnięto autoryzację"),
                    None,
                    now,
                );
                let name = self.roster.display_name(account, &from);
                ui.push(Ui::Notice(tr!(
                    "{name} odrzucił(a) albo cofnął(-ęła) autoryzację",
                    name = name
                )));
            }
            Event::Error(text) => ui.push(Ui::Notice(text)),
            Event::VCard { jid, card } => ui.push(Ui::VCard {
                account: account.0,
                jid,
                card,
            }),
            Event::VCardPhoto {
                jid,
                index,
                label,
                data,
            } => ui.push(Ui::VCardPhoto {
                account: account.0,
                jid,
                index,
                label,
                data,
            }),
            Event::VCardSaved => ui.push(Ui::VCardSaved { account: account.0 }),
            Event::Blocklist(list) => {
                self.blocked.insert(account, list.into_iter().collect());
                ui.push(Ui::BlocklistChanged { account: account.0 });
            }
            Event::BlocklistChanged {
                blocked,
                unblocked,
                all,
            } => {
                let set = self.blocked.entry(account).or_default();
                if all {
                    set.clear();
                }
                for j in unblocked {
                    set.remove(&j);
                }
                set.extend(blocked);
                ui.push(Ui::BlocklistChanged { account: account.0 });
            }
            Event::Channels { nodes } => {
                self.channels.insert(account, nodes);
                ui.push(Ui::ChannelsChanged { account: account.0 });
            }
            Event::RoomJoined {
                room,
                nick,
                created,
            } => {
                let i = self.open_chat(account, &room);
                self.chats[i].room = Some(RoomState {
                    nick,
                    joined: true,
                    joined_at: now,
                    ..Default::default()
                });
                ui.push(Ui::RoomJoined {
                    account: account.0,
                    room,
                    created,
                });
            }
            Event::Occupant {
                room,
                occupant,
                removed,
                new_nick,
            } => {
                // Kanał z drzewa sieci (serwer): uczestnicy to lista obecnych, nie wejścia do pokoju.
                let notices = self.room_notices && !self.in_tree(account, &room);
                let Some(state) = self.room_mut(account, &room) else {
                    return ui;
                };
                let mut note = None;
                if let Some(n) = &new_nick {
                    if state.nick == occupant.nick {
                        state.nick = n.clone();
                    }
                    note = Some(tr!(
                        "{nick} zmienia pseudonim na {new}",
                        nick = occupant.nick,
                        new = n
                    ));
                    if state.renamed.len() < 16 {
                        state.renamed.push(n.clone());
                    }
                } else if let Some(i) = state.renamed.iter().position(|n| *n == occupant.nick) {
                    state.renamed.remove(i);
                } else if notices && state.joined && occupant.nick != state.nick {
                    // Etap 12c: wejście i wyjście – bez listy obecnych zaraz po własnym wejściu
                    // i bez zmian samego stanu obecnego uczestnika.
                    let known = state.occupants.contains_key(&occupant.nick);
                    let listing = now - state.joined_at <= ROOM_LISTING_SECS;
                    note = match (removed, known) {
                        (false, false) if !listing => {
                            Some(tr!("{nick} wchodzi do pokoju", nick = occupant.nick))
                        }
                        (true, true) if occupant.status.is_empty() => {
                            Some(tr!("{nick} wychodzi z pokoju", nick = occupant.nick))
                        }
                        (true, true) => Some(tr!(
                            "{nick} wychodzi z pokoju ({status})",
                            nick = occupant.nick,
                            status = occupant.status
                        )),
                        _ => None,
                    };
                }
                if removed {
                    state.occupants.remove(&occupant.nick);
                } else {
                    state.occupants.insert(occupant.nick.clone(), occupant);
                }
                if let Some(text) = note {
                    ui.extend(self.system_line(account, &room, text, now));
                }
                ui.push(Ui::RoomChanged {
                    account: account.0,
                    room,
                });
            }
            Event::RoomLeft { room, reason } => {
                let Some(state) = self.room_mut(account, &room) else {
                    if !reason.is_empty() {
                        ui.push(Ui::Notice(format!("{room}: {reason}")));
                    }
                    return ui;
                };
                state.joined = false;
                state.occupants.clear();
                let text = if reason.is_empty() {
                    tr!("Opuszczono pokój")
                } else {
                    reason
                };
                ui.extend(self.system_line(account, &room, text, now));
                ui.push(Ui::RoomChanged {
                    account: account.0,
                    room,
                });
            }
            Event::RoomPasswordRequired { room, nick, text } => {
                if self.is_room(account, &room) {
                    ui.extend(self.system_line(account, &room, text.clone(), now));
                }
                ui.push(Ui::RoomPassword {
                    account: account.0,
                    room,
                    nick,
                    text,
                });
            }
            Event::RoomError { room, text } => {
                if self.is_room(account, &room) {
                    ui.extend(self.system_line(account, &room, text, now));
                } else {
                    ui.push(Ui::Notice(tr!(
                        "Pokój {room}: {text}",
                        room = room,
                        text = text
                    )));
                }
            }
            Event::RoomMessage {
                room,
                nick,
                body,
                time,
                truncated,
                ids,
                extra,
            } => {
                let Some(i) = self.chat_index(account, &room) else {
                    return ui;
                };
                let own = self.chats[i].room.as_ref().map(|r| r.nick.as_str()) == Some(&nick);
                // Odpowiedź w konferencji sieci wtyczki (od 0.9.14) – cytat z autorem.
                let reply = self.reply_quote(account, &room, &extra, &body);
                let mut media = extra.media.into_iter();
                let body = line_body(body, &mut media);
                // Zaległy obrazek bez treści – tylko do obejrzenia, bez otwierania okna.
                let old_file = time.is_some() && MediaMark::parse(&body).is_some();
                let silent = extra.silent || old_file || self.muted(account, &room, now);
                // Z czasu przerwy w połączeniu: nowa mimo czasu z serwera, ale bez serii dźwięków.
                let fresh = time.is_none() || extra.missed;
                // Historia przysłana przy wejściu: część wierszy jest już z archiwum programu.
                if !fresh {
                    let probe = hejka_xmpp::HistoryLine {
                        incoming: !own,
                        nick: nick.clone(),
                        body: body.clone(),
                        time: time.unwrap_or(now),
                        ids: ids.clone(),
                        ..Default::default()
                    };
                    if self.chats[i].lines.iter().any(|s| same_line(&probe, s)) {
                        return ui;
                    }
                }
                let when = time.unwrap_or(now);
                let late = !fresh
                    && self.chats[i]
                        .lines
                        .iter()
                        .rfind(|s| !s.system)
                        .is_some_and(|s| s.time > when);
                let line = ChatLine {
                    id: 0,
                    time: when,
                    incoming: !own,
                    body,
                    resource: nick,
                    history: !fresh,
                    system: false,
                    ids,
                    silent: silent || extra.missed,
                    encrypted: extra.encrypted,
                    untrusted: extra.untrusted,
                    styles: extra.styles,
                    poll: extra.poll,
                    expires: extra.expires,
                    reply,
                    ..Default::default()
                };
                if late {
                    let mut lines: Vec<ChatLine> = std::iter::once(line.clone())
                        .chain(media.map(|m| media_line(&line, m)))
                        .collect();
                    for l in &mut lines {
                        l.id = self.insert_by_time(i, l.clone());
                    }
                    ui.push(Ui::LinesMerged {
                        account: account.0,
                        jid: room,
                        lines,
                    });
                    return ui;
                }
                let line = self.append(i, line);
                let room_nick = self.chats[i]
                    .room
                    .as_ref()
                    .map(|r| r.nick.clone())
                    .unwrap_or_default();
                if fresh {
                    self.set_archived(account, &room, false);
                    let body = hejka_core::format::hidden(&line.body, &line.styles);
                    let sender = line.resource.clone();
                    if own {
                        self.note_recent(
                            account,
                            &room,
                            RecentKind::Room,
                            line.time,
                            true,
                            &body,
                            "",
                            Bump::None,
                        );
                        self.read_recent(account, &room);
                        self.chats[i].unread = 0;
                        self.chats[i].first_unread = 0;
                    } else {
                        // Licznik tylko ze wzmianką pseudonimu; reszta – sam znak „nowe”.
                        // Wiadomość `silent` (wyciszony kanał sieci wtyczki) – bez licznika.
                        let mention = !silent && mentions(&line.body, &room_nick);
                        let bump = if mention { Bump::Count } else { Bump::Mark };
                        self.note_recent(
                            account,
                            &room,
                            RecentKind::Room,
                            line.time,
                            false,
                            &body,
                            &sender,
                            bump,
                        );
                        let chat = &mut self.chats[i];
                        if mention {
                            chat.unread += 1;
                        }
                        if chat.first_unread == 0 {
                            chat.first_unread = line.id;
                        }
                    }
                }
                let files: Vec<ChatLine> = media
                    .map(|m| self.append(i, media_line(&line, m)))
                    .collect();
                for line in std::iter::once(line).chain(files) {
                    ui.push(Ui::ChatLine {
                        account: account.0,
                        jid: room.clone(),
                        line,
                        open: false,
                    });
                }
                if truncated {
                    ui.push(Ui::Notice(tr!(
                        "Otrzymana wiadomość była za długa i została skrócona"
                    )));
                }
            }
            Event::RoomNotice {
                room,
                text,
                kind,
                nick,
            } => {
                let notices = self.room_notices;
                let Some(state) = self.room_mut(account, &room) else {
                    return ui;
                };
                // Wejście albo wyjście tej osoby jest już opisane – bez drugiego wiersza programu.
                if let Some(n) = nick
                    && state.renamed.len() < 16
                    && !state.renamed.contains(&n)
                {
                    state.renamed.push(n);
                }
                let (kind, always) = match kind {
                    NoticeKind::Info => ("info", true),
                    NoticeKind::Error => ("error", true),
                    NoticeKind::Join => ("join", false),
                    NoticeKind::Leave => ("leave", false),
                };
                // Wejścia i wyjścia – jak własne wiersze programu, według `chat.room_notices`.
                if always || notices {
                    ui.extend(self.info_line(account, &room, text, kind, now));
                }
            }
            Event::RoomTitle { room, title } => {
                let Some(state) = self.room_mut(account, &room) else {
                    return ui;
                };
                // Tytuł przy wejściu widać w nagłówku – wiersz dopiero przy zmianie nazwy.
                let renamed = !state.subject.is_empty() && state.subject != title;
                state.subject.clone_from(&title);
                if renamed {
                    let text = tr!("Temat: {subject}", subject = title);
                    ui.extend(self.system_line(account, &room, text, now));
                }
                ui.push(Ui::RoomChanged {
                    account: account.0,
                    room,
                });
            }
            Event::RoomSubject {
                room,
                nick,
                subject,
            } => {
                let Some(state) = self.room_mut(account, &room) else {
                    return ui;
                };
                let changed = state.subject != subject;
                state.subject = subject.clone();
                if changed || !subject.is_empty() {
                    let text = match (nick.is_empty(), subject.is_empty()) {
                        (_, true) => tr!("Temat pokoju usunięto"),
                        (true, false) => tr!("Temat: {subject}", subject = subject),
                        (false, false) => tr!(
                            "{nick} zmienia temat na: {subject}",
                            nick = nick,
                            subject = subject
                        ),
                    };
                    ui.extend(self.system_line(account, &room, text, now));
                }
                ui.push(Ui::RoomChanged {
                    account: account.0,
                    room,
                });
            }
            Event::Suggestions { request, items } => ui.push(Ui::Suggestions {
                account: account.0,
                request,
                items,
            }),
            Event::RoomReadOnly { room, reason } => {
                let Some(state) = self.room_mut(account, &room) else {
                    return ui;
                };
                if state.readonly != reason {
                    state.readonly = reason;
                    ui.push(Ui::RoomChanged {
                        account: account.0,
                        room,
                    });
                }
            }
            Event::RoomFeatures {
                room,
                omemo,
                history,
                changes,
                moderation,
            } => {
                let Some(state) = self.room_mut(account, &room) else {
                    return ui;
                };
                (state.omemo, state.history, state.changes) = (omemo, history, changes);
                state.moderation = moderation;
                ui.push(Ui::RoomChanged {
                    account: account.0,
                    room,
                });
            }
            Event::RoomConfig { room, form } => ui.push(Ui::RoomConfig {
                account: account.0,
                room,
                form,
            }),
            Event::RoomConfigSaved { room } => ui.push(Ui::RoomConfigSaved {
                account: account.0,
                room,
            }),
            Event::RoomAffiliations {
                room,
                affiliation,
                jids,
            } => ui.push(Ui::RoomAffiliations {
                account: account.0,
                room,
                affiliation,
                jids,
            }),
            Event::RoomInvitation {
                room,
                from,
                reason,
                password,
            } => {
                let who = self.roster.display_name(account, &from);
                let text = if reason.is_empty() {
                    tr!("Zaproszenie od {who}", who = who)
                } else {
                    tr!("Zaproszenie od {who}: {reason}", who = who, reason = reason)
                };
                self.add_event(
                    account,
                    EventKind::Invite,
                    &room,
                    &text,
                    password.as_deref(),
                    now,
                );
                ui.push(Ui::RoomInvitation {
                    account: account.0,
                    room,
                    from,
                    reason,
                    password,
                })
            }
            Event::Xml { incoming, xml } => ui.push(Ui::Xml {
                account: account.0,
                incoming,
                xml,
            }),
            Event::CertificateUntrusted(info) => {
                // Powód zostaje widoczny przy koncie do następnej próby (jak odrzucone hasło).
                self.conn.insert(
                    account,
                    ConnState::AuthFailed {
                        reason: tr!(
                            "Certyfikat serwera nie jest zaufany: {reason}",
                            reason = info.reason
                        ),
                    },
                );
                ui.extend([
                    Ui::AccountsChanged,
                    Ui::Service {
                        account: account.0,
                        event: Box::new(Event::CertificateUntrusted(info)),
                    },
                ]);
            }
            ev @ (Event::PasswordChanged
            | Event::SoftwareVersion { .. }
            | Event::LastActivity { .. }
            | Event::EntityTime { .. }
            | Event::DiscoInfo { .. }
            | Event::DiscoItems { .. }
            | Event::SearchForm { .. }
            | Event::SearchResults { .. }
            | Event::RegistrationForm { .. }
            | Event::Registered { .. }
            | Event::Unregistered { .. }
            | Event::AdHoc { .. }
            | Event::AdHocFailed { .. }
            | Event::QueryFailed { .. }) => ui.push(Ui::Service {
                account: account.0,
                event: Box::new(ev),
            }),
            // Awatary i wysyłanie plików – `files.rs`.
            ev @ (Event::AvatarHint { .. }
            | Event::Avatar { .. }
            | Event::AvatarPublished
            | Event::UploadService { .. }
            | Event::UploadSlot { .. }
            | Event::UploadFailed { .. }
            | Event::FileOffer { .. }
            | Event::FileData { .. }
            | Event::FileNext { .. }
            | Event::FileEnd { .. }) => ui.push(Ui::Files {
                account: account.0,
                event: Box::new(ev),
            }),
            // Rozmowy głosowe i wideo – `calls.rs`.
            ev @ (Event::CallIncoming { .. }
            | Event::CallProceed { .. }
            | Event::CallRemoteSdp { .. }
            | Event::CallCandidate { .. }
            | Event::CallServers { .. }
            | Event::CallEnded { .. }
            | Event::GroupCall { .. }
            | Event::GroupCallPeer { .. }
            | Event::GroupCallEnded { .. }) => ui.push(Ui::Calls {
                account: account.0,
                event: Box::new(ev),
            }),
        }
        ui
    }

    /// Usuwa odpowiedzianą prośbę o autoryzację; zwraca pseudonim z prośby (`None` – bez
    /// pseudonimu albo prośby nie było).
    pub fn take_auth_request(&mut self, account: AccountId, jid: &str) -> Option<String> {
        self.event_handled(account, EventKind::Auth, jid);
        let i = self
            .auth_requests
            .iter()
            .position(|(a, j, _)| *a == account && j == jid)?;
        self.auth_requests.remove(i).and_then(|(.., nick)| nick)
    }
}

/// Wiadomość w pokoju wspomina pseudonim (cały wyraz, bez względu na wielkość liter).
pub fn mentions(body: &str, nick: &str) -> bool {
    let nick = nick.trim().to_lowercase();
    if nick.is_empty() {
        return false;
    }
    let body = body.to_lowercase();
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    body.match_indices(&nick).any(|(i, m)| {
        !word(body[..i].chars().next_back()) && !word(body[i + m.len()..].chars().next())
    })
}

/// Najwięcej innych połączeń jednego konta pamiętanych naraz (dane z sieci).
const MAX_OWN_RESOURCES: usize = 32;

/// Kolejność stanów od najbardziej dostępnego (stan zbiorczy wielu kont).
fn availability_rank(a: Availability) -> u8 {
    match a {
        Availability::Chatty => 0,
        Availability::Available => 1,
        Availability::Away => 2,
        Availability::ExtendedAway => 3,
        Availability::Busy => 4,
        Availability::Invisible => 5,
        Availability::Unavailable => 6,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn moderator_removes_room_message() {
        use hejka_core::room::Affiliation;
        use hejka_xmpp::{HistoryLine, MessageIds};
        let room = "kawa@muc.x";
        let ids = |id: &str| MessageIds {
            sid: id.into(),
            mid: id.into(),
        };
        let mut m = Model::default();
        m.apply(
            A,
            Event::RoomJoined {
                room: room.into(),
                nick: "Jan".into(),
                created: false,
            },
            1,
        );
        m.apply(
            A,
            Event::RoomMessage {
                room: room.into(),
                nick: "Ola".into(),
                body: "spam".into(),
                time: None,
                truncated: false,
                ids: ids("s1"),
                extra: Default::default(),
            },
            2,
        );
        let line = m.chats[0].lines.back().unwrap().id;
        // Pokój bez tej możliwości, potem zwykły uczestnik – odmowa; moderator – identyfikator pokoju.
        assert!(m.moderation_target(A, room, line).is_err());
        m.room_mut(A, room).unwrap().moderation = true;
        assert!(m.moderation_target(A, room, line).is_err());
        let me = Occupant {
            nick: "Jan".into(),
            jid: None,
            affiliation: Affiliation::Admin,
            role: Role::Moderator,
            availability: Availability::Available,
            status: String::new(),
        };
        m.room_mut(A, room)
            .unwrap()
            .occupants
            .insert("Jan".into(), me);
        assert_eq!(m.moderation_target(A, room, line).as_deref(), Ok("s1"));
        assert!(m.moderation_target(A, room, line + 100).is_err());
        assert!(m.moderation_target(A, "inny@muc.x", line).is_err());
        let gone = |id: &str, line| Event::RoomMessageRemoved {
            room: room.into(),
            id: id.into(),
            moderated: Some("reklama".into()),
            line,
        };
        let ui = m.apply(A, gone("s1", None), 3);
        assert!(
            matches!(&ui[..], [Ui::LineChanged { line, .. }] if line.retracted
                && line.body.is_empty() && line.moderated.as_deref() == Some("reklama"))
        );
        assert!(m.moderation_target(A, room, line).is_err());
        // Nieznana: bez wiersza – nic; z archiwum pokoju – ślad raz, bez licznika.
        assert!(m.apply(A, gone("s2", None), 4).is_empty());
        let trace = || {
            Some(Box::new(HistoryLine {
                incoming: true,
                nick: "Ola".into(),
                time: 3,
                ids: ids("s2"),
                retracted: true,
                moderated: Some("reklama".into()),
                ..Default::default()
            }))
        };
        let ui = m.apply(A, gone("s2", trace()), 5);
        assert!(
            matches!(&ui[..], [Ui::ChatLine { line, .. }] if line.history && line.moderated.is_some())
        );
        assert!(m.apply(A, gone("s2", trace()), 6).is_empty());
        assert_eq!(m.chats[0].unread, 0);
    }

    #[test]
    fn own_resources_are_tracked_and_limited() {
        let mut m = Model::default();
        let res = |r: &str, a| Event::OwnResource {
            resource: r.into(),
            availability: a,
            status: String::new(),
        };
        m.apply(A, res("Telefon", Availability::Away), 0);
        assert_eq!(m.own_resources[&A]["Telefon"].0, Availability::Away);
        for i in 0..100 {
            m.apply(A, res(&format!("r{i}"), Availability::Available), 0);
        }
        assert_eq!(m.own_resources[&A].len(), MAX_OWN_RESOURCES);
        m.apply(A, res("Telefon", Availability::Unavailable), 0);
        assert!(!m.own_resources[&A].contains_key("Telefon"));
        // Bieżące połączenie nie trafia do „innych połączeń”, a wiadomość do niego samego nie wraca
        // jako przychodząca.
        m.apply(
            A,
            Event::Online {
                jid: "ja@x/Win".into(),
            },
            0,
        );
        m.apply(A, res("Win", Availability::Available), 0);
        assert!(!m.own_resources[&A].contains_key("Win"));
        let echo = m.apply(
            A,
            Event::Message {
                extra: Default::default(),
                ids: Default::default(),
                from: "ja@x/Win".into(),
                resource: "Win".into(),
                body: "elo".into(),
                truncated: false,
                sent: None,
            },
            0,
        );
        assert!(echo.is_empty());
        m.apply(A, Event::Closed, 0);
        assert!(!m.own_resources.contains_key(&A));
    }

    #[test]
    fn per_account_state() {
        let mut m = Model {
            own: (Availability::Away, "wspólny".into()),
            ..Default::default()
        };
        let online = |j: &str| ConnState::Online { jid: j.into() };
        m.conn.insert(AccountId(1), online("a@x/r"));
        m.conn.insert(AccountId(2), online("b@x/r"));
        assert_eq!(m.combined_own(), Availability::Away);
        m.own_by
            .insert(AccountId(2), (Availability::Chatty, "drugie".into()));
        assert_eq!(m.own_of(AccountId(1)).1, "wspólny");
        assert_eq!(m.own_of(AccountId(2)).1, "drugie");
        assert_eq!(m.combined_own(), Availability::Chatty);
        m.conn.insert(AccountId(2), ConnState::Offline);
        assert_eq!(m.combined_own(), Availability::Away);
        m.conn.clear();
        assert_eq!(m.combined_own(), Availability::Unavailable);
    }

    const A: AccountId = AccountId(1);

    fn contact(jid: &str) -> Contact {
        Contact::new(
            jid.into(),
            None,
            Vec::<String>::new(),
            Subscription::Both,
            false,
        )
    }

    #[test]
    fn blocklist_is_tracked_per_account() {
        let mut m = Model::default();
        m.apply(
            A,
            Event::Blocklist(vec!["a@x.pl".into(), "b@x.pl".into()]),
            0,
        );
        m.apply(
            A,
            Event::BlocklistChanged {
                blocked: vec!["c@x.pl".into()],
                unblocked: vec!["a@x.pl".into()],
                all: false,
            },
            0,
        );
        let list: Vec<_> = m.blocked[&A].iter().cloned().collect();
        assert_eq!(list, ["b@x.pl", "c@x.pl"]);
        m.apply(
            A,
            Event::BlocklistChanged {
                blocked: vec![],
                unblocked: vec![],
                all: true,
            },
            0,
        );
        assert!(m.blocked[&A].is_empty());
        m.forget_account(A);
        assert!(!m.blocked.contains_key(&A));
    }

    #[test]
    fn resource_chat_shares_contact_archive() {
        let mut m = Model::default();
        m.roster
            .replace(A, vec![contact("ola@x.pl"), contact("ja@x.pl")]);
        m.conn.insert(
            A,
            ConnState::Online {
                jid: "ja@x.pl/Dom".into(),
            },
        );
        assert_eq!(m.archive_peer(A, "ola@x.pl/Praca"), "ola@x.pl");
        assert_eq!(m.archive_peer(A, "ola@x.pl"), "ola@x.pl");
        // Inne połączenie własnego konta i obcy z zasobem – osobno.
        assert_eq!(m.archive_peer(A, "ja@x.pl/Telefon"), "ja@x.pl/Telefon");
        assert_eq!(m.archive_peer(A, "obcy@x.pl/r"), "obcy@x.pl/r");
    }

    #[test]
    fn history_goes_only_into_empty_chat() {
        let mut m = Model::default();
        m.open_chat(A, "ola@x.pl");
        m.add_history(
            A,
            "ola@x.pl",
            vec![(1, true, "stara".into()), (2, false, "moja".into())],
        );
        let c = &m.chats[0];
        assert_eq!(c.lines.len(), 2);
        assert!(c.lines.iter().all(|l| l.history));
        assert_eq!(c.unread, 0);
        m.add_history(A, "ola@x.pl", vec![(3, true, "druga".into())]);
        assert_eq!(m.chats[0].lines.len(), 2);
        let (line, _) = m.push_line(A, "ola@x.pl", true, "nowa".into(), String::new(), 4);
        assert!(!line.history && line.id > 2);
        m.add_history(A, "nie@ma.pl", vec![(1, true, "x".into())]);
        assert_eq!(m.chats.len(), 1);
    }

    #[test]
    fn connection_states() {
        let mut m = Model::default();
        assert_eq!(
            m.apply(A, Event::Connecting, 0),
            [Ui::AccountsChanged, Ui::RosterChanged]
        );
        let retry = Event::Retrying {
            reason: "x".into(),
            retry_in: Duration::from_secs(4),
        };
        m.apply(A, retry, 0);
        assert_eq!(
            m.conn[&A],
            ConnState::Retrying {
                reason: "x".into(),
                seconds: 4
            }
        );
        m.apply(
            A,
            Event::Online {
                jid: "a@b/c".into(),
            },
            0,
        );
        assert!(m.any_online());
        m.apply(
            A,
            Event::AuthFailed {
                reason: "złe hasło".into(),
            },
            0,
        );
        m.apply(A, Event::Closed, 0);
        assert_eq!(
            m.conn[&A],
            ConnState::AuthFailed {
                reason: "złe hasło".into()
            }
        );
        assert!(!m.any_online());
    }

    #[test]
    fn resource_conflict_disconnects_with_server_reason() {
        let mut m = Model::default();
        let online = |m: &mut Model| {
            m.apply(
                A,
                Event::Online {
                    jid: "jan@hejka.test/Hejka".into(),
                },
                0,
            )
        };
        online(&mut m);
        let ui = m.apply(
            A,
            Event::ResourceConflict {
                reason: "Replaced by new connection".into(),
            },
            1,
        );
        m.apply(A, Event::Closed, 1);
        assert_eq!(m.conn[&A], ConnState::Offline);
        let text = "Utracono połączenie z serwerem Jabbera.\nNazwa serwera: hejka.test\n\
                    Powód: Replaced by new connection";
        assert!(ui.contains(&Ui::Notice(text.into())), "{ui:?}");
        assert_eq!(m.events.items()[0].kind, EventKind::Error);
        // Bez powodu od serwera – tylko rozłączenie, bez komunikatu.
        online(&mut m);
        let ui = m.apply(A, Event::ResourceConflict { reason: "".into() }, 2);
        assert!(!ui.iter().any(|u| matches!(u, Ui::Notice(_))), "{ui:?}");
        assert_eq!(m.conn[&A], ConnState::Offline);
    }

    #[test]
    fn suspended_session_keeps_roster_until_resumed_or_reset() {
        let mut m = Model::default();
        m.apply(
            A,
            Event::Online {
                jid: "a@b/c".into(),
            },
            0,
        );
        // Zerwane łącze z sesją do wznowienia: „łączenie”, ale bez czyszczenia listy.
        assert_eq!(m.apply(A, Event::Suspended, 0), [Ui::AccountsChanged]);
        assert_eq!(m.conn[&A], ConnState::Connecting);
        assert!(m.suspended.contains(&A));
        m.apply(
            A,
            Event::Resumed {
                jid: "a@b/c".into(),
            },
            0,
        );
        assert_eq!(
            m.conn[&A],
            ConnState::Online {
                jid: "a@b/c".into()
            }
        );
        assert!(m.suspended.is_empty());
        // Nieudane wznowienie – zwykłe łączenie od nowa.
        m.apply(A, Event::Suspended, 0);
        assert_eq!(
            m.apply(A, Event::Connecting, 0),
            [Ui::AccountsChanged, Ui::RosterChanged]
        );
        assert!(m.suspended.is_empty());
    }

    #[test]
    fn carbon_copies_are_outgoing_lines_without_opening_the_window() {
        let mut m = Model::default();
        m.apply(
            A,
            Event::Online {
                jid: "a@x/Dom".into(),
            },
            0,
        );
        let ui = m.apply(
            A,
            Event::MessageSent {
                extra: Default::default(),
                ids: hejka_xmpp::MessageIds {
                    sid: "arch-1".into(),
                    mid: "o-1".into(),
                },
                to: "ola@x".into(),
                body: "z telefonu".into(),
            },
            5,
        );
        let Ui::ChatLine { open, line, .. } = &ui[0] else {
            panic!("{ui:?}")
        };
        assert!(!*open && !line.incoming && line.body == "z telefonu");
        // Identyfikatory trafiają do wiersza dla okna (i archiwum) i do rozmowy.
        assert_eq!(
            (line.ids.sid.as_str(), line.ids.mid.as_str()),
            ("arch-1", "o-1")
        );
        assert_eq!(m.chats[0].lines[0].ids, line.ids);
        assert_eq!(m.chats[0].unread, 0);
        // Kopia do bieżącego połączenia – wiadomość jest już w rozmowie.
        let ui = m.apply(
            A,
            Event::MessageSent {
                extra: Default::default(),
                ids: Default::default(),
                to: "a@x/Dom".into(),
                body: "x".into(),
            },
            6,
        );
        assert!(ui.is_empty());
    }

    #[test]
    fn modern_message_events_change_lines() {
        let mut m = Model::default();
        let (a, _) = m.push_line(A, "ola@x", false, "pierwsza".into(), String::new(), 1);
        m.set_stanza(A, "ola@x", a.id, "s1".into());
        let (b, _) = m.push_line(A, "ola@x", false, "druga".into(), String::new(), 2);
        m.set_stanza(A, "ola@x", b.id, "s2".into());
        // Odpowiedź rozmówcy na pierwszą – z cytatem i prośbą o znacznik.
        let ui = m.apply(
            A,
            Event::Message {
                from: "ola@x".into(),
                resource: String::new(),
                body: "też".into(),
                truncated: false,
                sent: None,
                ids: hejka_xmpp::MessageIds {
                    sid: String::new(),
                    mid: "o1".into(),
                },
                extra: hejka_xmpp::MessageExtra {
                    markable: true,
                    reply_to: "s1".into(),
                    ..Default::default()
                },
            },
            3,
        );
        let Some(Ui::ChatLine { line: reply, .. }) =
            ui.iter().find(|u| matches!(u, Ui::ChatLine { .. }))
        else {
            panic!("{ui:?}")
        };
        let q = reply.reply.as_ref().unwrap();
        assert_eq!(
            (q.line, q.incoming, q.text.as_str()),
            (a.id, false, "pierwsza")
        );
        // Przeczytana druga – obie własne oznaczone, w jednym zdarzeniu.
        let ui = m.apply(
            A,
            Event::Displayed {
                from: "ola@x".into(),
                id: "s2".into(),
            },
            4,
        );
        assert!(
            matches!(&ui[..], [Ui::Displayed { lines, .. }] if lines.len() == 2 && lines.contains(&a.id)),
            "{ui:?}"
        );
        let again = m.apply(
            A,
            Event::Displayed {
                from: "ola@x".into(),
                id: "s1".into(),
            },
            4,
        );
        assert!(again.is_empty());
        // Znacznik do wysłania – raz dla ostatniej przychodzącej.
        assert_eq!(m.displayed_target(A, "ola@x").as_deref(), Some("o1"));
        assert_eq!(m.displayed_target(A, "ola@x"), None);
        // Poprawka i reakcja rozmówcy; poprawka w złym kierunku – nic.
        let ui = m.apply(
            A,
            Event::Corrected {
                peer: "ola@x".into(),
                incoming: true,
                replaces: "o1".into(),
                body: "też!".into(),
                styles: vec![hejka_core::format::Span {
                    end: 3,
                    bold: true,
                    ..Default::default()
                }],
            },
            5,
        );
        assert!(
            matches!(&ui[0], Ui::LineChanged { line, .. } if line.body == "też!" && line.edited && line.styles.len() == 1)
        );
        let none = m.apply(
            A,
            Event::Corrected {
                peer: "ola@x".into(),
                incoming: false,
                replaces: "o1".into(),
                body: "x".into(),
                styles: Vec::new(),
            },
            5,
        );
        assert!(none.is_empty());
        // Obrazek odnośnika: treści już poprawionej nie zastępuje, niepoprawioną – bez „edited”.
        let filled = || Event::MediaFilled {
            peer: "ola@x".into(),
            incoming: true,
            id: "o1".into(),
            mark: "{media:x}".into(),
        };
        let ui = m.apply(A, filled(), 5);
        assert!(matches!(&ui[0], Ui::LineChanged { line, .. } if line.body == "też!"));
        m.change_line(A, "ola@x", true, "o1", |l| l.edited = false);
        let ui = m.apply(A, filled(), 5);
        assert!(
            matches!(&ui[0], Ui::LineChanged { line, .. } if line.body == "{media:x}" && !line.edited)
        );
        // Obrazek doładowany (od 0.9.11): znacznik oczekujący zamieniony, bez „edited” na nowo.
        m.change_line(A, "ola@x", true, "o1", |l| {
            l.body = "{image-wait:k1}".into();
            l.edited = false;
        });
        let ui = m.apply(
            A,
            Event::ImagesFilled {
                peer: "ola@x".into(),
                id: "o1".into(),
                images: vec![("k1".into(), None)],
            },
            5,
        );
        assert!(matches!(&ui[0], Ui::LineChanged { line, .. }
            if line.body == "[obrazek niedostępny]" && !line.edited));
        let ui = m.apply(
            A,
            Event::Reacted {
                peer: "ola@x".into(),
                incoming: true,
                id: "s1".into(),
                reactions: vec!["👍".into()],
            },
            6,
        );
        assert!(
            matches!(&ui[0], Ui::LineChanged { line, .. } if line.id == a.id && line.their_reactions == ["👍"])
        );
        // Wycofanie: bez treści i reakcji.
        let ui = m.apply(
            A,
            Event::Retracted {
                peer: "ola@x".into(),
                incoming: false,
                id: "s1".into(),
            },
            7,
        );
        assert!(matches!(&ui[0], Ui::LineChanged { line, .. }
            if line.retracted && line.body.is_empty() && line.their_reactions.is_empty()));
        assert_eq!(m.last_outgoing(A, "ola@x").map(|l| l.id), Some(b.id));
    }

    #[test]
    fn delivery_marks_only_own_sent_lines() {
        let mut m = Model::default();
        let (line, _) = m.push_line(A, "ola@x", false, "hej".into(), String::new(), 1);
        let id = m.new_stanza_id();
        assert_ne!(id, m.new_stanza_id());
        assert!(hejka_xmpp::valid_message_id(&id));
        m.set_stanza(A, "ola@x", line.id, id.clone());
        assert_eq!(m.chats[0].lines[0].ids.mid, id);
        let delivered = |from: &str, id: &str| Event::Delivered {
            from: from.into(),
            id: id.into(),
        };
        // Nieznany identyfikator albo inny rozmówca – nic.
        assert!(m.apply(A, delivered("ola@x", "inny"), 2).is_empty());
        assert!(m.apply(A, delivered("obcy@x", &id), 2).is_empty());
        let ui = m.apply(A, delivered("ola@x", &id), 2);
        assert_eq!(
            ui,
            [Ui::Delivered {
                account: A.0,
                jid: "ola@x".into(),
                line: line.id
            }]
        );
        assert!(m.chats[0].lines[0].delivered);
        // Drugie potwierdzenie – bez zmian.
        assert!(m.apply(A, delivered("ola@x", &id), 3).is_empty());
    }

    /// Potwierdzenia w konferencji (od 0.9.29): tylko własna wiadomość pokoju o tym identyfikatorze.
    #[test]
    fn delivery_marks_in_a_room() {
        let mut m = Model::default();
        let room = "k1@rooms.whatsapp";
        m.apply(
            A,
            Event::RoomJoined {
                room: room.into(),
                nick: "ja".into(),
                created: false,
            },
            1,
        );
        let message = |nick: &str, id: &str| Event::RoomMessage {
            room: room.into(),
            nick: nick.into(),
            body: "hej".into(),
            time: None,
            truncated: false,
            ids: hejka_xmpp::MessageIds {
                mid: id.into(),
                ..Default::default()
            },
            extra: Default::default(),
        };
        m.apply(A, message("ola", "n-1"), 2);
        m.apply(A, message("ja", "m-1"), 2);
        let ack = |id: &str| Event::Delivered {
            from: room.into(),
            id: id.into(),
        };
        assert!(m.apply(A, ack("n-1"), 3).is_empty());
        assert!(
            matches!(&m.apply(A, ack("m-1"), 3)[..], [Ui::Delivered { jid, .. }] if jid == room)
        );
        let read = Event::Displayed {
            from: room.into(),
            id: "m-1".into(),
        };
        assert!(
            matches!(&m.apply(A, read, 4)[..], [Ui::Displayed { lines, .. }] if lines.len() == 1)
        );
    }

    #[test]
    fn preloaded_roster_only_before_the_first_list() {
        let mut m = Model::default();
        assert!(!m.preload_roster(A, Vec::new()));
        assert!(m.preload_roster(A, vec![contact("ola@x"), contact("jan@x")]));
        assert_eq!(m.roster.contacts(A).len(), 2);
        assert_eq!(m.roster.presence(A, "ola@x").0, Availability::Unavailable);
        // Konto ma już listę (z pamięci albo od serwera) – druga lista z pamięci jej nie zastępuje.
        assert!(!m.preload_roster(A, vec![contact("obcy@x")]));
        m.apply(A, Event::Roster(vec![contact("ola@x")]), 0);
        assert!(!m.preload_roster(A, vec![contact("obcy@x")]));
        assert_eq!(m.roster.contacts(A).len(), 1);
    }

    #[test]
    fn attention_only_from_contacts_and_rate_limited() {
        let mut m = Model::default();
        m.apply(A, Event::Roster(vec![contact("ola@x")]), 0);
        let att = |jid: &str| Event::Attention { from: jid.into() };
        // Obcy (spoza listy) – pomijany, rozmowa się nie otwiera.
        assert!(m.apply(A, att("obcy@x"), 0).is_empty());
        assert!(m.chats.is_empty());
        let ui = m.apply(A, att("ola@x"), 100);
        assert!(matches!(&ui[0], Ui::ChatLine { open: true, line, .. }
            if line.system && line.body == ATTENTION_IN));
        assert!(matches!(&ui[1], Ui::Attention { jid, .. } if jid == "ola@x"));
        // Druga prośba przed upływem limitu – pomijana; po nim – przyjęta.
        assert!(
            m.apply(A, att("ola@x"), 100 + ATTENTION_INTERVAL - 1)
                .is_empty()
        );
        assert_eq!(m.apply(A, att("ola@x"), 100 + ATTENTION_INTERVAL).len(), 2);
        // Limit wysyłania jest osobny od limitu odbierania.
        assert!(m.attention_allowed(A, "ola@x", false, 200));
        assert!(!m.attention_allowed(A, "ola@x", false, 201));
        let Ui::ChatLine { line, open, .. } = m.attention_line(A, "ola@x", false, 201) else {
            panic!()
        };
        assert!(line.system && line.body == ATTENTION_OUT && !open);
    }

    #[test]
    fn messages_open_chats_and_strangers() {
        let mut m = Model::default();
        m.apply(A, Event::Roster(vec![contact("ola@x")]), 0);
        let ev = Event::Message {
            extra: Default::default(),
            ids: Default::default(),
            from: "ola@x".into(),
            resource: "Dom".into(),
            body: "Hej".into(),
            truncated: false,
            sent: None,
        };
        let ui = m.apply(A, ev, 100);
        let Ui::ChatLine { open, line, .. } = &ui[0] else {
            panic!("{ui:?}")
        };
        assert!(*open && line.incoming && line.time == 100);
        assert_eq!(m.chats[0].unread, 1);
        m.mark_read(A, "ola@x");
        assert_eq!(m.chats[0].unread, 0);

        // Wiadomość z opóźnieniem – czas wysłania (nie późniejszy niż odbiór).
        let delayed = |sent| Event::Message {
            extra: Default::default(),
            ids: Default::default(),
            from: "ola@x".into(),
            resource: "Dom".into(),
            body: "stara".into(),
            truncated: false,
            sent: Some(sent),
        };
        let ui = m.apply(A, delayed(40), 100);
        assert!(matches!(&ui[0], Ui::ChatLine { line, .. } if line.time == 40));
        let ui = m.apply(A, delayed(500), 100);
        assert!(matches!(&ui[0], Ui::ChatLine { line, .. } if line.time == 100));

        // Nieznany nadawca: grupa „Spoza listy”, zostaje po odświeżeniu listy z serwera.
        let ev = Event::Message {
            extra: Default::default(),
            ids: Default::default(),
            from: "obcy@y".into(),
            resource: String::new(),
            body: "?".into(),
            truncated: true,
            sent: None,
        };
        let ui = m.apply(A, ev, 1);
        assert!(ui.contains(&Ui::RosterChanged));
        assert!(ui.iter().any(|u| matches!(u, Ui::Notice(_))));
        m.apply(A, Event::Roster(vec![contact("ola@x")]), 2);
        assert_eq!(m.roster.members(STRANGERS).len(), 1);
        // Gdy trafi na listę – znika z „Spoza listy”.
        m.apply(
            A,
            Event::Roster(vec![contact("ola@x"), contact("obcy@y")]),
            3,
        );
        assert!(m.roster.members(STRANGERS).is_empty());
    }

    #[test]
    fn quote_of_a_message_outside_the_window() {
        let mut m = Model::default();
        let reply = |id: &str, body: &str, text: &str| Event::Message {
            from: "ola@x".into(),
            resource: String::new(),
            body: body.into(),
            truncated: false,
            sent: None,
            ids: hejka_xmpp::MessageIds {
                sid: String::new(),
                mid: id.into(),
            },
            extra: hejka_xmpp::MessageExtra {
                reply_to: "dawna".into(),
                reply_text: text.into(),
                ..Default::default()
            },
        };
        m.apply(A, reply("a", "tak", "Kiedy?"), 10);
        m.apply(A, reply("b", "↪ Ewa: Kto idzie?\nja", ""), 11);
        m.apply(A, reply("c", "nie", ""), 12);
        let quotes: Vec<Quote> = m.chats[0]
            .lines
            .iter()
            .filter_map(|l| l.reply.clone())
            .collect();
        let texts: Vec<&str> = quotes.iter().map(|q| q.text.as_str()).collect();
        assert_eq!(texts, ["Kiedy?", "Ewa: Kto idzie?", ""]);
        assert!(
            quotes
                .iter()
                .all(|q| !q.known && q.line == 0 && q.mid == "dawna")
        );
        // Po dołożeniu starszych wierszy cytowana wiadomość jest w rozmowie.
        assert!(m.quote(A, "ola@x", "dawna").is_none());
        let old = OldLine {
            time: 1,
            incoming: true,
            body: "Kiedy?".into(),
            ids: hejka_xmpp::MessageIds {
                sid: String::new(),
                mid: "dawna".into(),
            },
            ..Default::default()
        };
        let before = OldLine {
            time: 2,
            body: "z archiwum".into(),
            reply: hejka_xmpp::ReplyTo {
                id: "dawna".into(),
                text: "Kiedy?".into(),
            },
            ..Default::default()
        };
        assert_eq!(m.prepend_history(A, "ola@x", vec![old, before]), 2);
        // Wiersz z archiwum i wcześniej pokazane odpowiedzi wskazują dołożoną wiadomość.
        let first = m.chats[0].lines[0].id;
        let quotes = || m.chats[0].lines.iter().filter_map(|l| l.reply.as_ref());
        assert_eq!(quotes().count(), 4);
        assert!(quotes().all(|q| q.known && q.line == first && q.text == "Kiedy?"));
        assert_eq!(m.chats[0].lines[1].reply.as_ref().unwrap().given, "Kiedy?");
        let q = m.quote(A, "ola@x", "dawna").unwrap();
        assert!(q.known && q.incoming && q.line == m.chats[0].lines[0].id);
    }

    #[test]
    fn jump_to_a_quote_widens_only_its_chat() {
        let mut m = Model::default();
        for i in 0..MAX_LINES {
            for jid in ["ola@x", "ewa@x"] {
                m.push_line(A, jid, true, format!("{i}"), String::new(), i as i64);
            }
        }
        assert_eq!(m.history_room(A, "ola@x"), 0);
        m.widen(A, "ola@x");
        assert_eq!(m.history_room(A, "ola@x"), MAX_JUMP_LINES - MAX_LINES);
        assert_eq!(m.history_room(A, "ewa@x"), 0);
        for i in 0..MAX_JUMP_LINES {
            m.push_line(A, "ola@x", true, format!("{i}"), String::new(), 9000);
        }
        assert_eq!(m.chats[0].lines.len(), MAX_JUMP_LINES);
    }

    #[test]
    fn chat_limits_and_states() {
        let mut m = Model::default();
        for i in 0..(MAX_LINES + 10) {
            m.push_line(A, "ola@x", false, format!("{i}"), String::new(), 0);
        }
        assert_eq!(m.chats[0].lines.len(), MAX_LINES);
        assert_eq!(m.chats[0].lines[0].body, "10");
        for i in 0..(MAX_CHATS + 5) {
            m.open_chat(A, &format!("u{i}@x"));
        }
        assert_eq!(m.chats.len(), MAX_CHATS);
        // Stan pisania tylko dla otwartej rozmowy.
        let st = |from: &str| Event::ChatState {
            from: from.into(),
            resource: String::new(),
            state: ChatState::Composing,
        };
        assert!(m.apply(A, st("nikt@x"), 0).is_empty());
        let jid = m.chats.last().unwrap().jid.clone();
        assert_eq!(m.apply(A, st(&jid), 0).len(), 1);
        m.close_chat(A, &jid);
        assert!(m.chat_index(A, &jid).is_none());
    }

    #[test]
    fn authorization_requests_are_deduplicated_and_limited() {
        let mut m = Model::default();
        let req = |j: &str| Event::AuthorizationRequest {
            from: j.into(),
            nick: Some("Ola".into()),
        };
        assert_eq!(m.apply(A, req("ola@x"), 0).len(), 1);
        assert!(m.apply(A, req("ola@x"), 0).is_empty());
        for i in 0..100 {
            m.apply(A, req(&format!("u{i}@x")), 0);
        }
        assert_eq!(m.auth_requests.len(), MAX_AUTH_REQUESTS);
        let (a, j, nick) = m.auth_requests.back().cloned().unwrap();
        assert_eq!(nick.as_deref(), Some("Ola"));
        assert_eq!(m.take_auth_request(a, &j).as_deref(), Some("Ola"));
        assert_eq!(m.take_auth_request(a, &j), None);
        assert!(!m.auth_requests.iter().any(|(_, x, _)| *x == j));
    }

    #[test]
    fn channels_tree_kept_until_disconnect() {
        let mut m = Model::default();
        let nodes = hejka_core::channels::parse(
            &serde_json::json!([{ "id": "c1", "kind": "channel", "name": "ogólny" }]),
            &[],
        )
        .unwrap();
        let ui = m.apply(A, Event::Channels { nodes }, 1);
        assert!(matches!(ui[..], [Ui::ChannelsChanged { account: 1 }]));
        assert_eq!(m.channels[&A][0].name, "ogólny");
        assert!(!m.is_space(A, &m.channels[&A][0].id) && !m.is_space(A, "brak"));
        m.apply(A, Event::Connecting, 2);
        assert!(!m.channels.contains_key(&A));
    }

    #[test]
    fn room_presence_notices_skip_listing_and_renames() {
        use hejka_core::room::{Affiliation, Occupant, Role};
        let occ = |nick: &str, status: &str| Occupant {
            nick: nick.into(),
            jid: None,
            affiliation: Affiliation::None,
            role: Role::Participant,
            availability: Availability::Available,
            status: status.into(),
        };
        let room = "kawa@muc.x";
        let mut m = Model {
            room_notices: true,
            ..Model::default()
        };
        let ev =
            |nick: &str, status: &str, removed: bool, new_nick: Option<&str>| Event::Occupant {
                room: room.into(),
                occupant: occ(nick, status),
                removed,
                new_nick: new_nick.map(Into::into),
            };
        m.apply(
            A,
            Event::RoomJoined {
                room: room.into(),
                nick: "Jan".into(),
                created: false,
            },
            100,
        );
        // Lista obecnych zaraz po wejściu i własna obecność – bez wpisów.
        m.apply(A, ev("Ola", "", false, None), 100);
        m.apply(A, ev("Jan", "", false, None), 101);
        // Wejście, zmiana samego stanu, zmiana pseudonimu z powrotem pod nowym, wyjście z opisem.
        m.apply(A, ev("Piotr", "", false, None), 110);
        m.apply(A, ev("Piotr", "zaraz wracam", false, None), 111);
        m.apply(A, ev("Ola", "", true, Some("Oleńka")), 112);
        m.apply(A, ev("Oleńka", "", false, None), 112);
        m.apply(A, ev("Piotr", "do jutra", true, None), 113);
        m.apply(A, ev("Nieznany", "", true, None), 114);
        let system: Vec<&str> = m.chats[0]
            .lines
            .iter()
            .filter(|l| l.system)
            .map(|l| l.body.as_str())
            .collect();
        assert_eq!(
            system,
            [
                "Piotr wchodzi do pokoju",
                "Ola zmienia pseudonim na Oleńka",
                "Piotr wychodzi z pokoju (do jutra)"
            ]
        );
        // Wiersze sieci wtyczki (`room-notice`): wejście opisane przez sieć nie daje drugiego wiersza.
        let notice = |text: &str, kind, nick: Option<&str>| Event::RoomNotice {
            room: room.into(),
            text: text.into(),
            kind,
            nick: nick.map(str::to_owned),
        };
        m.apply(
            A,
            notice("Ola dodaje: Ewa", NoticeKind::Join, Some("Ewa")),
            114,
        );
        m.apply(A, ev("Ewa", "", false, None), 114);
        let last = m.chats[0].lines.back().unwrap();
        assert_eq!((last.body.as_str(), last.kind), ("Ola dodaje: Ewa", "join"));
        m.apply(A, ev("Ewa", "", true, None), 115);
        assert_eq!(
            m.chats[0].lines.back().unwrap().body,
            "Ewa wychodzi z pokoju"
        );
        let shown = m.chats[0].lines.len();
        m.room_notices = false;
        m.apply(A, notice("Ola dodaje: Jurek", NoticeKind::Join, None), 115);
        assert_eq!(m.chats[0].lines.len(), shown);
        m.apply(A, notice("Odmowa", NoticeKind::Error, None), 115);
        assert_eq!(m.chats[0].lines.back().unwrap().kind, "error");
        m.chats[0].lines.truncate(shown - 2);
        m.room_notices = true;
        // Kanał z drzewa sieci (serwer) – bez wpisów o wejściu i wyjściu.
        let nodes = hejka_core::channels::parse(
            &serde_json::json!([{ "id": "kawa", "kind": "channel", "name": "kawa" }]),
            &[],
        )
        .unwrap();
        m.apply(A, Event::Channels { nodes }, 116);
        m.apply(A, ev("Ewa", "", false, None), 117);
        m.apply(A, ev("Ewa", "", true, None), 118);
        assert_eq!(m.chats[0].lines.len(), shown - 2);
        m.channels.clear();
        // Wyłączone w ustawieniach – tylko zmiana pseudonimu.
        m.room_notices = false;
        m.apply(A, ev("Ewa", "", false, None), 120);
        assert_eq!(m.chats[0].lines.iter().filter(|l| l.system).count(), 3);
    }

    #[test]
    fn rooms_track_occupants_messages_and_subject() {
        use hejka_core::room::{Affiliation, Occupant, Role};
        let occ = |nick: &str| Occupant {
            nick: nick.into(),
            jid: None,
            affiliation: Affiliation::None,
            role: Role::Participant,
            availability: Availability::Available,
            status: String::new(),
        };
        let room = "kawa@muc.x";
        let mut m = Model::default();
        // Zdarzenia pokoju, w którym nie jesteśmy, nie otwierają zakładki.
        let ui = m.apply(
            A,
            Event::RoomMessage {
                room: room.into(),
                nick: "Obcy".into(),
                body: "spam".into(),
                time: None,
                truncated: false,
                ids: Default::default(),
                extra: Default::default(),
            },
            1,
        );
        assert!(ui.is_empty() && m.chats.is_empty());
        let ui = m.apply(
            A,
            Event::RoomJoined {
                room: room.into(),
                nick: "Jan".into(),
                created: false,
            },
            1,
        );
        assert!(matches!(ui[0], Ui::RoomJoined { .. }));
        assert!(m.is_room(A, room));
        for n in ["Jan", "Ola"] {
            m.apply(
                A,
                Event::Occupant {
                    room: room.into(),
                    occupant: occ(n),
                    removed: false,
                    new_nick: None,
                },
                2,
            );
        }
        // Pokój Jabbera zgłasza możliwości; wiadomość z czasu przerwy jest nowa mimo czasu z serwera.
        m.apply(
            A,
            Event::RoomFeatures {
                room: room.into(),
                omemo: true,
                history: false,
                changes: true,
                moderation: true,
            },
            2,
        );
        assert_eq!(m.room_features(A, room), Some((true, false, true)));
        m.apply(
            A,
            Event::RoomMessage {
                room: room.into(),
                nick: "Ola".into(),
                body: "Jan: zaległa".into(),
                time: Some(2),
                truncated: false,
                ids: Default::default(),
                extra: hejka_xmpp::MessageExtra {
                    missed: true,
                    encrypted: true,
                    ..Default::default()
                },
            },
            3,
        );
        let l = m.chats[0].lines.pop_back().unwrap();
        assert!(!l.history && l.silent && l.encrypted && l.time == 2);
        assert_eq!(m.chats[0].unread, 1);
        m.mark_read_everywhere(A, room);
        // Historia z serwera: przyciemniona, bez nieprzeczytanych; własna wiadomość – wychodząca.
        m.apply(
            A,
            Event::RoomMessage {
                room: room.into(),
                nick: "Ola".into(),
                body: "stara".into(),
                time: Some(1),
                truncated: false,
                ids: Default::default(),
                extra: Default::default(),
            },
            3,
        );
        m.apply(
            A,
            Event::RoomMessage {
                room: room.into(),
                nick: "Jan".into(),
                body: "moja".into(),
                time: None,
                truncated: false,
                ids: Default::default(),
                extra: Default::default(),
            },
            3,
        );
        m.apply(
            A,
            Event::RoomMessage {
                room: room.into(),
                nick: "Ola".into(),
                body: "nowa".into(),
                time: None,
                truncated: false,
                ids: Default::default(),
                extra: Default::default(),
            },
            4,
        );
        let c = &m.chats[0];
        // Pokój: bez wzmianki – sam znak „nowe”, bez licznika (etap 11).
        assert_eq!(c.unread, 0);
        assert!(
            m.recent
                .get(A, room)
                .is_some_and(|e| e.fresh && e.unread == 0)
        );
        assert_eq!(c.first_unread, c.lines[2].id);
        assert!(c.lines[0].history && c.lines[0].incoming);
        assert!(!c.lines[1].incoming);
        assert_eq!(c.lines[2].resource, "Ola");

        // Zmiana pseudonimu (także własnego) i temat – komunikaty programu.
        m.apply(
            A,
            Event::Occupant {
                room: room.into(),
                occupant: occ("Jan"),
                removed: true,
                new_nick: Some("Janek".into()),
            },
            5,
        );
        m.apply(
            A,
            Event::RoomSubject {
                room: room.into(),
                nick: "Ola".into(),
                subject: "Kawa".into(),
            },
            6,
        );
        let c = &m.chats[0];
        let r = c.room.as_ref().unwrap();
        assert_eq!(r.nick, "Janek");
        assert_eq!(r.subject, "Kawa");
        assert_eq!(r.occupants.len(), 1);
        let system: Vec<&str> = c
            .lines
            .iter()
            .filter(|l| l.system)
            .map(|l| l.body.as_str())
            .collect();
        assert_eq!(
            system,
            [
                "Jan zmienia pseudonim na Janek",
                "Ola zmienia temat na: Kawa"
            ]
        );

        // Nazwa konferencji sieci wtyczki: przy wejściu bez wiersza, zmieniona – z wierszem.
        let title = |t: &str| Event::RoomTitle {
            room: room.into(),
            title: t.into(),
        };
        let lines = m.chats[0].lines.len();
        m.chats[0].room.as_mut().unwrap().subject.clear();
        m.apply(A, title("#ogolny"), 6);
        m.apply(A, title("#ogolny"), 6);
        assert_eq!(m.chats[0].lines.len(), lines);
        assert_eq!(m.chats[0].room.as_ref().unwrap().subject, "#ogolny");
        m.apply(A, title("#nowy"), 6);
        assert_eq!(m.chats[0].lines.back().unwrap().body, "Temat: #nowy");

        // Rozłączenie: zakładka zostaje, bez uczestników; wyjście z powodem – komunikat.
        m.apply(A, Event::Connecting, 7);
        let r = m.chats[0].room.as_ref().unwrap();
        assert!(!r.joined && r.occupants.is_empty());
        m.apply(
            A,
            Event::RoomLeft {
                room: room.into(),
                reason: "Wyrzucono cię z pokoju".into(),
            },
            8,
        );
        assert_eq!(
            m.chats[0].lines.back().unwrap().body,
            "Wyrzucono cię z pokoju"
        );
        // Błąd pokoju bez zakładki – komunikat okna.
        let ui = m.apply(
            A,
            Event::RoomError {
                room: "inny@muc.x".into(),
                text: "Pokój jest pełny".into(),
            },
            9,
        );
        assert!(matches!(&ui[0], Ui::Notice(t) if t.contains("inny@muc.x")));
        // Pokój chce hasła – okno dołączania z pokojem i pseudonimem, nie pasek błędu.
        let ui = m.apply(
            A,
            Event::RoomPasswordRequired {
                room: "tajny@muc.x".into(),
                nick: "Jan".into(),
                text: "Pokój wymaga hasła".into(),
            },
            9,
        );
        assert!(
            matches!(&ui[..], [Ui::RoomPassword { room, nick, .. }] if room == "tajny@muc.x" && nick == "Jan")
        );
        // Wiadomość prywatna z pokoju nie trafia do listy kontaktów.
        m.apply(
            A,
            Event::Message {
                extra: Default::default(),
                ids: Default::default(),
                from: format!("{room}/Ola"),
                resource: String::new(),
                body: "psst".into(),
                truncated: false,
                sent: None,
            },
            10,
        );
        assert!(m.roster.get(A, &format!("{room}/Ola")).is_none());
        assert!(m.chats.iter().any(|c| c.jid == format!("{room}/Ola")));
    }

    fn incoming(from: &str, body: &str) -> Event {
        Event::Message {
            extra: Default::default(),
            ids: Default::default(),
            from: from.into(),
            resource: String::new(),
            body: body.into(),
            truncated: false,
            sent: None,
        }
    }

    #[test]
    fn unread_survives_window_and_eviction_but_not_viewed_close() {
        let mut m = Model {
            recent_bodies: true,
            ..Default::default()
        };
        m.apply(A, incoming("ola@x", "raz"), 10);
        m.apply(A, incoming("ola@x", "dwa"), 11);
        assert_eq!(m.recent.unread(A, "ola@x"), 2);
        assert_eq!(m.chats[0].first_unread, m.chats[0].lines[0].id);
        assert!(m.recent_dirty);
        // Okno rozmów zamknięte – licznik zostaje, zakładka na liście zamkniętych.
        m.drop_chat(A, "ola@x");
        assert_eq!(m.recent.unread(A, "ola@x"), 2);
        assert_eq!(m.closed_tabs[0].jid, "ola@x");
        // Ponowne otwarcie: licznik z listy, zakładka znika z zamkniętych.
        m.open_chat(A, "ola@x");
        assert_eq!(m.chats[0].unread, 2);
        assert!(m.closed_tabs.is_empty());
        // Zamknięcie bez oglądania – licznik zostaje.
        m.close_chat(A, "ola@x");
        assert_eq!(m.recent.unread(A, "ola@x"), 2);
        // Oglądana, potem nowa wiadomość, potem zamknięcie – przeczytane (jak AQQ).
        m.open_chat(A, "ola@x");
        m.mark_read(A, "ola@x");
        assert_eq!(m.recent.unread(A, "ola@x"), 0);
        m.apply(A, incoming("ola@x", "trzy"), 12);
        m.close_chat(A, "ola@x");
        assert_eq!(m.recent.unread(A, "ola@x"), 0);
        // Wyparcie ponad limit zakładek nie zeruje licznika.
        m.apply(A, incoming("jan@x", "hej"), 13);
        // (wszystkie zakładki z nieprzeczytanymi – wypada najstarsza, „jan”)
        for i in 0..MAX_CHATS {
            m.apply(A, incoming(&format!("p{i}@x"), "x"), 14);
        }
        assert!(!m.chats.iter().any(|c| c.jid == "jan@x"));
        assert_eq!(m.recent.unread(A, "jan@x"), 1);
        assert_eq!(m.recent.get(A, "jan@x").unwrap().preview, "hej");
    }

    #[test]
    fn notices_go_to_events_unless_disabled() {
        let mut m = Model::default();
        assert_eq!(m.add_notice("Brak połączenia z serwerem", 5), Ok(true));
        assert_eq!(m.events.items()[0].kind, EventKind::Notice);
        assert_eq!(m.unread_events(), 1);
        assert!(m.add_notice(&"x".repeat(MAX_NOTICE_BYTES + 1), 6).is_err());
        assert_eq!(m.add_notice("   ", 6), Ok(false));
        m.set_event_kinds(EventKinds {
            notice: false,
            ..Default::default()
        });
        assert_eq!(m.add_notice("inny", 7), Ok(false));
        assert_eq!(m.events.items().len(), 1);
    }

    #[test]
    fn encryption_mark_changes_once_and_ends_with_the_session() {
        use hejka_xmpp::{EncryptionMark, EncryptionState};
        let mut m = Model::default();
        let mark = |state| Event::ChatEncryption {
            peer: "bob@emlan".into(),
            mark: Some(EncryptionMark {
                state,
                text: String::new(),
            }),
        };
        assert_eq!(m.apply(A, mark(EncryptionState::On), 1).len(), 1);
        assert!(m.apply(A, mark(EncryptionState::On), 2).is_empty());
        assert_eq!(m.apply(A, mark(EncryptionState::Untrusted), 3).len(), 1);
        assert_eq!(
            m.encryption(A, "bob@emlan").map(|e| e.state),
            Some(EncryptionState::Untrusted)
        );
        m.apply(A, Event::Closed, 4);
        assert!(m.encryption(A, "bob@emlan").is_none());
    }

    #[test]
    fn read_elsewhere_clears_unread_once() {
        let mut m = Model::default();
        m.apply(A, incoming("ola@x", "raz"), 1);
        m.drop_chat(A, "ola@x");
        m.apply(A, incoming("jan@x", "dwa"), 2);
        assert_eq!(m.recent.unread(A, "ola@x"), 1);
        // Karta zamknięta – licznik z listy ostatnich też znika.
        let peer = |p: &str| Event::ReadElsewhere { peer: p.into() };
        let ui = m.apply(A, peer("ola@x"), 3);
        assert!(matches!(&ui[..], [Ui::ReadElsewhere { jid, .. }] if jid == "ola@x"));
        assert_eq!(m.recent.unread(A, "ola@x"), 0);
        let ui = m.apply(A, peer("jan@x"), 4);
        assert_eq!(ui.len(), 1);
        assert_eq!((m.chats[0].unread, m.recent.unread(A, "jan@x")), (0, 0));
        // Już przeczytana albo nieznana – bez zmian i bez odświeżania okna.
        assert!(m.apply(A, peer("jan@x"), 5).is_empty());
        assert!(m.apply(A, peer("obcy@x"), 6).is_empty());
    }

    fn message(from: &str, body: &str, id: &str, expires: Option<i64>) -> Event {
        Event::Message {
            from: from.into(),
            resource: String::new(),
            body: body.into(),
            truncated: false,
            sent: None,
            ids: hejka_xmpp::MessageIds {
                mid: id.into(),
                ..Default::default()
            },
            extra: hejka_xmpp::MessageExtra {
                expires,
                ..Default::default()
            },
        }
    }

    fn joined_room(m: &mut Model, room: &str) {
        let ev = Event::RoomJoined {
            room: room.into(),
            nick: "Jan".into(),
            created: false,
        };
        m.apply(A, ev, 1);
    }

    fn room_message(room: &str, body: &str) -> Event {
        Event::RoomMessage {
            room: room.into(),
            nick: "Ola".into(),
            body: body.into(),
            time: None,
            truncated: false,
            ids: Default::default(),
            extra: Default::default(),
        }
    }

    /// Usunięcie u siebie: wiersz, jego pliki, cytaty i początek na liście znikają; kreska „nowe” idzie dalej.
    #[test]
    fn hidden_message_leaves_the_window() {
        let mut m = Model {
            recent_bodies: true,
            ..Default::default()
        };
        let mut first = message("ola@siec", "tajne", "m1", None);
        if let Event::Message { extra, .. } = &mut first {
            extra.media = vec!["{media:0123456789abcdef0123456789abcdef01234567.png}".to_owned()];
        }
        m.apply(A, first, 10);
        assert_eq!(m.chats[0].lines.len(), 2, "wiadomość i jej plik");
        let mut reply = message("ola@siec", "odpowiedź", "m2", None);
        if let Event::Message { extra, .. } = &mut reply {
            extra.reply_to = "m1".into();
        }
        m.apply(A, reply, 10);
        let hide = |incoming, id: &str| Event::MessageHidden {
            peer: "ola@siec".into(),
            incoming,
            id: id.into(),
        };
        assert!(
            m.apply(A, hide(false, "m1"), 11).is_empty(),
            "inny kierunek"
        );
        assert!(m.apply(A, hide(true, ""), 11).is_empty());
        let gone: Vec<u64> = m.chats[0].lines.iter().take(2).map(|l| l.id).collect();
        let ui = m.apply(A, hide(true, "m1"), 11);
        let [Ui::LinesRemoved { lines, .. }, Ui::LineChanged { line, .. }] = &ui[..] else {
            panic!("{ui:?}");
        };
        assert_eq!(*lines, gone);
        let quote = line.reply.as_ref().unwrap();
        assert!(!quote.known && quote.text.is_empty() && quote.line == 0);
        assert_eq!(m.chats[0].lines.len(), 1);
        assert_eq!(m.chats[0].first_unread, line.id);
        m.apply(A, hide(true, "m2"), 12);
        assert_eq!(m.chats[0].first_unread, 0);
        assert_eq!(m.recent.get(A, "ola@siec").unwrap().preview, "");
    }

    #[test]
    fn expired_lines_disappear() {
        let mut m = Model::default();
        m.apply(A, message("ola@siec", "krótka", "m1", Some(50)), 10);
        m.apply(A, message("ola@siec", "zwykła", "m2", None), 11);
        let old = OldLine {
            time: 5,
            incoming: true,
            body: "z archiwum".into(),
            expires: Some(60),
            ..Default::default()
        };
        m.prepend_history(A, "ola@siec", vec![old]);
        assert!(m.expire(49).is_empty());
        assert!(matches!(&m.expire(50)[..], [Ui::LinesRemoved { lines, .. }] if lines.len() == 1));
        assert_eq!(m.expire(60).len(), 1);
        let left: Vec<&str> = m.chats[0].lines.iter().map(|l| l.body.as_str()).collect();
        assert_eq!(left, ["zwykła"]);
        // Termin podany po pokazaniu wiadomości.
        let late = |id: &str, incoming| Event::MessageExpires {
            peer: "ola@siec".into(),
            incoming,
            id: id.into(),
            at: 70,
        };
        m.apply(A, late("m2", false), 61);
        assert!(m.expire(80).is_empty(), "inny kierunek");
        m.apply(A, late("m2", true), 61);
        assert!(m.expire(69).is_empty() && m.expire(70).len() == 1);
    }

    #[test]
    fn muted_chat_is_silent_until_the_end() {
        let room = "g1@rooms.siec";
        let mut m = Model::default();
        joined_room(&mut m, room);
        let mute = |peer: &str, until| Event::ChatFlag {
            peer: peer.into(),
            flag: hejka_xmpp::ChatFlag::Muted(until),
        };
        m.apply(A, mute(room, 100), 10);
        m.apply(A, mute("ola@siec", -1), 10);
        let silent = |ui: &[Ui]| {
            ui.iter()
                .any(|u| matches!(u, Ui::ChatLine { line, .. } if line.silent))
        };
        assert!(silent(&m.apply(A, room_message(room, "Jan: hej"), 20)));
        assert_eq!(m.recent.unread(A, room), 0, "bez licznika wzmianek");
        assert!(silent(&m.apply(A, incoming("ola@siec", "a"), 20)));
        assert_eq!(m.recent.unread(A, "ola@siec"), 1, "rozmowa liczy dalej");
        let generation = m.chat_state_generation();
        m.expire(100);
        assert_ne!(m.chat_state_generation(), generation);
        assert!(!silent(&m.apply(A, room_message(room, "Jan: hej"), 100)));
        assert_eq!(m.recent.unread(A, room), 1);
        // Prośba o uwagę w wyciszonej rozmowie – sam wpis.
        m.roster.upsert(A, contact("ola@siec"));
        let ui = m.apply(
            A,
            Event::Attention {
                from: "ola@siec".into(),
            },
            200,
        );
        assert!(
            matches!(&ui[..], [Ui::ChatLine { open: false, .. }]),
            "{ui:?}"
        );
    }

    #[test]
    fn archived_chat_returns_with_a_new_message() {
        let room = "g1@rooms.siec";
        let mut m = Model::default();
        joined_room(&mut m, room);
        let archive = |peer: &str| Event::ChatFlag {
            peer: peer.into(),
            flag: hejka_xmpp::ChatFlag::Archived(true),
        };
        m.apply(A, incoming("Ola@siec", "a"), 10);
        m.apply(A, room_message(room, "b"), 10);
        assert_eq!((m.total_unread(), m.unread_events()), (1, 2));
        m.apply(A, archive("ola@siec"), 11);
        m.apply(A, archive(room), 11);
        assert_eq!((m.total_unread(), m.unread_events()), (0, 0));
        assert_eq!(m.shown_recent().count(), 0);
        // Historia z sieci nie przywraca rozmowy, nowa wiadomość – tak.
        let mut old = room_message(room, "stara");
        if let Event::RoomMessage { time, .. } = &mut old {
            *time = Some(5);
        }
        m.apply(A, old, 12);
        assert_eq!(m.shown_recent().count(), 0);
        m.apply(A, room_message(room, "nowa"), 13);
        m.push_line(A, "Ola@siec", false, "moja".into(), String::new(), 14);
        assert_eq!(m.shown_recent().count(), 2);
        assert_eq!(m.known_jid(A, "ola@siec"), "Ola@siec");
        assert_eq!(m.known_jid(A, "nikt@siec"), "nikt@siec");
        m.set_archived(A, room, true);
        m.forget_account(A);
        assert_eq!(m.chat_state.all().count(), 0);
    }

    /// Plik z konferencji: wiersz z nadawcą; bez zakładki – tylko lista ostatnich.
    #[test]
    fn room_file_has_a_sender() {
        let room = "g1@rooms.siec";
        let mut m = Model::default();
        let line = m.room_file(A, room, "Ola", "{media:x}".into(), 5);
        assert_eq!((line.id, m.chats.len()), (0, 0), "zakładka się nie otwiera");
        assert!(m.recent.get(A, room).is_some_and(|e| e.is_unread()));
        joined_room(&mut m, room);
        let line = m.room_file(A, room, "Ola", "{media:x}".into(), 6);
        assert_eq!((line.resource.as_str(), line.incoming), ("Ola", true));
        assert_eq!(m.chats[0].first_unread, line.id);
    }

    /// Pokój bez wzmianki: znak „nowe” (bez licznika) też znika po przeczytaniu w innym programie.
    #[test]
    fn read_elsewhere_clears_room_mark() {
        let room = "k1@rooms.discord";
        let mut m = Model::default();
        let joined = Event::RoomJoined {
            room: room.into(),
            nick: "Jan".into(),
            created: false,
        };
        m.apply(A, joined, 1);
        let msg = Event::RoomMessage {
            room: room.into(),
            nick: "Ola".into(),
            body: "bez wzmianki".into(),
            time: None,
            truncated: false,
            ids: Default::default(),
            extra: Default::default(),
        };
        m.apply(A, msg, 2);
        let unread = |m: &Model| m.recent.get(A, room).is_some_and(|e| e.is_unread());
        assert!(unread(&m) && m.recent.unread(A, room) == 0);
        let read = || Event::ReadElsewhere { peer: room.into() };
        let ui = m.apply(A, read(), 3);
        assert!(matches!(&ui[..], [Ui::ReadElsewhere { jid, .. }] if jid == room));
        assert!(!unread(&m));
        assert!(m.apply(A, read(), 4).is_empty());
    }

    #[test]
    fn reply_and_carbon_copy_mark_read() {
        let mut m = Model::default();
        m.apply(A, incoming("ola@x", "pytanie"), 1);
        m.push_line(A, "ola@x", false, "odpowiedź".into(), String::new(), 2);
        assert_eq!(m.recent.unread(A, "ola@x"), 0);
        assert_eq!(m.chats[0].unread, 0);
        let e = m.recent.get(A, "ola@x").unwrap();
        assert!(
            e.outgoing && e.preview.is_empty(),
            "bez zapisu rozmów – bez treści"
        );
        m.apply(A, incoming("ola@x", "znowu"), 3);
        m.apply(
            A,
            Event::MessageSent {
                extra: Default::default(),
                ids: Default::default(),
                to: "ola@x".into(),
                body: "z telefonu".into(),
            },
            4,
        );
        assert_eq!(m.recent.unread(A, "ola@x"), 0);
        m.apply(A, incoming("ola@x", "a"), 5);
        m.apply(A, incoming("jan@x", "b"), 5);
        m.mark_all_read(None);
        assert_eq!(m.recent.total_unread(None), 0);
        assert!(m.chats.iter().all(|c| c.unread == 0));
    }

    #[test]
    fn room_mentions_count_and_others_only_mark() {
        let room = "kawa@muc.x";
        let mut m = Model::default();
        m.apply(
            A,
            Event::RoomJoined {
                room: room.into(),
                nick: "Jan".into(),
                created: false,
            },
            1,
        );
        let msg = |nick: &str, body: &str| Event::RoomMessage {
            room: room.into(),
            nick: nick.into(),
            body: body.into(),
            time: None,
            truncated: false,
            ids: Default::default(),
            extra: Default::default(),
        };
        m.apply(A, msg("Ola", "ruch"), 2);
        m.apply(A, msg("Ola", "Janek, kawa?"), 3);
        m.apply(A, msg("Ola", "jan: kawa?"), 4);
        let e = m.recent.get(A, room).unwrap();
        assert_eq!((e.unread, e.fresh), (1, true));
        assert_eq!(m.chats[0].unread, 1);
        // Własna wiadomość w pokoju – przeczytane.
        m.apply(A, msg("Jan", "idę"), 5);
        assert!(!m.recent.get(A, room).unwrap().is_unread());
        // Telefon: widok rozmów zamknięty, pokój zostaje; kreska „nowe” tylko przed nieprzeczytaną.
        m.apply(A, msg("Ola", "nowa"), 6);
        assert!(m.keep_room(A, room));
        assert_ne!(m.chats[0].first_unread, 0);
        m.mark_read(A, room);
        assert!(m.keep_room(A, room));
        assert_eq!(m.chats[0].first_unread, 0);
        assert!(m.is_room(A, room) && m.closed_tabs.is_empty());
        m.open_chat(A, "ola@x");
        assert!(!m.keep_room(A, "ola@x"));
        m.raise_chat(A, room);
        assert_eq!(m.chats[1].jid, room);
        // Ponad limit wypadają rozmowy, nie pokój.
        for n in 0..MAX_CHATS {
            m.open_chat(A, &format!("p{n}@x"));
        }
        assert!(m.is_room(A, room));
        // Zamknięcie pokoju – na liście zamkniętych z pseudonimem.
        m.drop_chat(A, room);
        assert!(m.closed_tabs[0].room && m.closed_tabs[0].nick == "Jan");
        assert!(mentions("Hej @Jan!", "jan"));
        assert!(!mentions("Janek", "Jan"));
        assert!(!mentions("cokolwiek", ""));
    }

    #[test]
    fn unread_persists_in_a_new_model_with_history_divider() {
        let mut m = Model::default();
        m.apply(A, incoming("ola@x", "a"), 1);
        m.apply(A, incoming("ola@x", "b"), 2);
        let saved = m.recent.clone();
        // „Ponowne uruchomienie”: nowy model z listą z pliku.
        let mut m = Model {
            recent: saved,
            ..Default::default()
        };
        m.open_chat(A, "ola@x");
        assert_eq!(m.chats[0].unread, 2);
        m.add_history(
            A,
            "ola@x",
            vec![
                (0, false, "moja".into()),
                (1, true, "a".into()),
                (2, true, "b".into()),
            ],
        );
        let c = &m.chats[0];
        assert_eq!(c.first_unread, c.lines[1].id);
    }

    #[test]
    fn closed_tabs_are_limited_and_forgotten_with_account() {
        let mut m = Model::default();
        for i in 0..(MAX_CLOSED_TABS + 3) {
            let j = format!("p{i}@x");
            m.open_chat(A, &j);
            m.close_chat(A, &j);
        }
        assert_eq!(m.closed_tabs.len(), MAX_CLOSED_TABS);
        assert_eq!(m.closed_tabs[0].jid, format!("p{}@x", MAX_CLOSED_TABS + 2));
        m.apply(A, incoming("ola@x", "a"), 1);
        m.forget_account(A);
        assert!(m.closed_tabs.is_empty() && m.recent.is_empty());
    }

    #[test]
    fn previous_conversation_goes_before_lines_within_limit() {
        let mut m = Model::default();
        m.open_chat(A, "ola@x");
        assert_eq!(m.oldest_line_time(A, "ola@x"), Some(None));
        m.apply(A, incoming("ola@x", "teraz"), 100);
        assert_eq!(m.oldest_line_time(A, "ola@x"), Some(Some(100)));
        let old = vec![(10, true, "a".to_owned()), (20, false, "b".to_owned())];
        assert_eq!(m.prepend_history(A, "ola@x", old), 2);
        let c = &m.chats[0];
        let bodies: Vec<&str> = c.lines.iter().map(|l| l.body.as_str()).collect();
        assert_eq!(bodies, ["a", "b", "teraz"]);
        assert!(c.lines[0].history && c.lines[0].id > c.lines[2].id);
        // Pełna zakładka – dokłada tylko do limitu (najnowsze z rozmowy).
        let many: Vec<_> = (0..MAX_LINES as i64)
            .map(|t| (t, true, t.to_string()))
            .collect();
        assert_eq!(m.prepend_history(A, "ola@x", many), MAX_LINES - 3);
        assert_eq!(m.chats[0].lines.len(), MAX_LINES);
        assert_eq!(m.chats[0].lines[0].body, "3");
        // Bez zakładki – bez polecenia.
        assert_eq!(m.oldest_line_time(A, "nie@x"), None);
        assert_eq!(m.archive_edge(A, "nie@x"), None);
        // Granica strony archiwum: najstarszy wiersz i liczba wierszy z jego sekundy.
        m.open_chat(A, "ewa@x");
        assert_eq!(m.archive_edge(A, "ewa@x"), Some(None));
        m.apply(A, incoming("ewa@x", "a"), 7);
        m.apply(A, incoming("ewa@x", "b"), 7);
        m.apply(A, incoming("ewa@x", "c"), 8);
        let edge = m.archive_edge(A, "ewa@x").unwrap().unwrap();
        assert_eq!((edge.time, edge.incoming, edge.same_time), (7, true, 2));
    }

    /// Dwa wczytania starszych wierszy naraz: drugie, przeczytane sprzed pierwszego, nie trafia do zakładki.
    #[test]
    fn concurrent_previous_conversation_is_not_repeated() {
        let mut m = Model::default();
        m.open_chat(A, "ola@x");
        let page = |t: i64| -> Vec<OldLine> { vec![(t, true, format!("w{t}")).into()] };
        m.prepend_history(A, "ola@x", page(100));
        // Oba czytały archiwum, gdy najstarszy był wiersz z czasu 100.
        assert_eq!(m.prepend_before(A, "ola@x", Some(100), page(50)), Some(1));
        assert_eq!(m.prepend_before(A, "ola@x", Some(100), page(50)), None);
        assert_eq!(m.prepend_before(A, "ola@x", Some(50), page(20)), Some(1));
        let times: Vec<i64> = m.chats[0].lines.iter().map(|l| l.time).collect();
        assert_eq!(times, [20, 50, 100]);
        // Nic starszego – to też wynik (0), nie powód do ponowienia; zamknięta zakładka – brak wyniku.
        assert_eq!(m.prepend_before(A, "ola@x", Some(20), vec![]), Some(0));
        assert_eq!(m.prepend_before(A, "nie@x", None, page(1)), None);
    }

    /// Sam obrazek w rozmowie prywatnej (od 0.9.24): wiersz wiadomości z identyfikatorem, licznikiem
    /// i napisem na liście; zaległy cicho, własny z innego klienta przeczytany, żaden dwa razy.
    #[test]
    fn private_picture_is_a_message() {
        use hejka_xmpp::{HistoryLine, MessageExtra, MessageIds};
        const H: &str = "16700108f5df2fcc2b77e748b2f7fe03aa11bb22";
        let wait = |n: u32| format!("{{media-wait:{}{n}.image}}", &H[..39]);
        let ids = |id: &str| MessageIds {
            sid: id.into(),
            mid: id.into(),
        };
        let extra = |media: Vec<String>| MessageExtra {
            media,
            ..Default::default()
        };
        let msg = |id: &str, sent: Option<i64>, media: Vec<String>| Event::Message {
            from: "ola@d".into(),
            resource: "discord".into(),
            body: String::new(),
            truncated: false,
            sent,
            ids: ids(id),
            extra: extra(media),
        };
        let own = |id: &str, body: &str, media: Vec<String>| Event::MessageSent {
            to: "ola@d".into(),
            body: body.into(),
            ids: ids(id),
            extra: extra(media),
        };
        let mut m = Model {
            recent_bodies: true,
            ..Default::default()
        };
        let lines = |ui: &[Ui]| -> Vec<ChatLine> {
            ui.iter()
                .filter_map(|u| match u {
                    Ui::ChatLine { line, .. } => Some(line.clone()),
                    _ => None,
                })
                .collect()
        };
        // Dwa obrazki jednej wiadomości: licznik 1, dźwięk tylko dla pierwszego wiersza.
        let l = lines(&m.apply(A, msg("1", None, vec![wait(1), wait(2)]), 10));
        assert_eq!(
            l.iter()
                .map(|l| (l.body.clone(), l.ids.mid.as_str(), l.silent, l.history))
                .collect::<Vec<_>>(),
            [(wait(1), "1", false, false), (wait(2), "", true, false)]
        );
        assert_eq!(m.chats[0].unread, 1);
        assert_eq!(m.recent.get(A, "ola@d").unwrap().preview, "[obrazek]");
        assert_eq!(
            hejka_core::format::hidden(&l[0].body, &l[0].styles),
            "[obrazek]"
        );
        // Zaległy: czas wysłania, cicho; ta sama wiadomość drugi raz – nic.
        let l = lines(&m.apply(A, msg("2", Some(5), vec![wait(3)]), 11));
        assert!(l[0].time == 5 && l[0].silent && !l[0].history);
        assert!(m.apply(A, msg("2", None, vec![wait(3)]), 12).is_empty());
        // Własny z innego klienta: sam obrazek i podpis z obrazkiem pod nim.
        let l = lines(&m.apply(A, own("3", "", vec![wait(4)]), 13));
        assert!(!l[0].incoming && l[0].body == wait(4) && l[0].ids.mid == "3");
        assert_eq!(m.chats[0].unread, 0);
        assert!(m.apply(A, own("3", "", vec![wait(4)]), 13).is_empty());
        let l = lines(&m.apply(A, own("4", "patrz", vec![wait(5)]), 14));
        assert_eq!((l[0].body.as_str(), &l[1].body), ("patrz", &wait(5)));
        assert!(!l[1].incoming && l[1].time == 14);
        // Strona historii z tymi samymi wiadomościami niczego nie dokłada.
        let page = [
            ("1", true, "", 1),
            ("3", false, "", 4),
            ("4", false, "patrz", 5),
        ]
        .map(|(id, incoming, body, n)| HistoryLine {
            time: 10,
            incoming,
            body: body.into(),
            ids: ids(id),
            media: vec![wait(n)],
            ..Default::default()
        });
        assert_eq!(m.prepend_page(A, "ola@d", page.into()), 0);
        // Reakcja i wycofanie trafiają w wiersz obrazka i jego pliki.
        m.apply(
            A,
            Event::Reacted {
                peer: "ola@d".into(),
                incoming: true,
                id: "1".into(),
                reactions: vec!["👍".into()],
            },
            15,
        );
        assert_eq!(m.chats[0].lines[0].their_reactions, ["👍"]);
        m.apply(
            A,
            Event::Retracted {
                peer: "ola@d".into(),
                incoming: true,
                id: "1".into(),
            },
            16,
        );
        let gone: Vec<bool> = m.chats[0].lines.iter().map(|l| l.retracted).collect();
        assert_eq!(gone, [true, true, false, false, false, false]);
    }

    /// Obrazki konferencji i strony historii: osobne wiersze pod wiadomością, od jej nadawcy i z jej
    /// czasem, bez licznika i powiadomienia; po pobraniu podmienia je `MediaReady`.
    #[test]
    fn media_lines_belong_to_their_message() {
        use hejka_xmpp::{HistoryLine, MessageExtra, MessageIds};
        const H: &str = "16700108f5df2fcc2b77e748b2f7fe03aa11bb22";
        let wait = |n: u32| format!("{{media-wait:{}{n}.image}}", &H[..39]);
        let file = format!("{{media:{H}.jpg}}");
        let ids = |id: &str| MessageIds {
            sid: id.into(),
            mid: id.into(),
        };
        let room = "k1@rooms.discord";
        let mut m = Model {
            recent_bodies: true,
            ..Default::default()
        };
        m.apply(
            A,
            Event::RoomJoined {
                room: room.into(),
                nick: "Jan".into(),
                created: false,
            },
            1,
        );
        let msg =
            |id: &str, body: &str, time: Option<i64>, media: Vec<String>| Event::RoomMessage {
                room: room.into(),
                nick: "Ola".into(),
                body: body.into(),
                time,
                truncated: false,
                ids: ids(id),
                extra: MessageExtra {
                    media,
                    ..Default::default()
                },
            };
        let start = m.chats[0].lines.len();
        // Zaległy obrazek: bez licznika, dźwięku i wpisu na liście ostatnich.
        let ui = m.apply(A, msg("n-1", "", Some(5), vec![wait(1)]), 10);
        assert!(
            matches!(&ui[..], [Ui::ChatLine { line, open: false, .. }] if line.history && line.silent)
        );
        assert!(m.recent.get(A, room).is_none_or(|e| !e.is_unread()));
        // Bieżąca z treścią i dwoma obrazkami, potem sam obrazek.
        let ui = m.apply(A, msg("n-2", "patrz", None, vec![wait(2), wait(3)]), 11);
        assert_eq!(ui.len(), 3);
        m.apply(A, msg("n-3", "", None, vec![wait(2)]), 12);
        let lines: Vec<_> = m.chats[0]
            .lines
            .iter()
            .skip(start)
            .map(|l| {
                let sender = l.resource.as_str();
                (l.time, sender, l.body.clone(), l.ids.mid.as_str(), l.silent)
            })
            .collect();
        assert_eq!(
            lines,
            [
                (5, "Ola", wait(1), "n-1", true),
                (11, "Ola", "patrz".into(), "n-2", false),
                (11, "Ola", wait(2), "", true),
                (11, "Ola", wait(3), "", true),
                (12, "Ola", wait(2), "n-3", false),
            ]
        );
        assert_eq!(m.recent.get(A, room).unwrap().preview, "Ola: [obrazek]");
        // Plik przyszedł – wszystkie wiersze tego adresu, bez nowych.
        let before = m.chats[0].lines.len();
        let ui = m.apply(
            A,
            Event::MediaReady {
                peer: room.into(),
                mark: wait(2),
                body: file.clone(),
            },
            13,
        );
        assert_eq!(ui.len(), 2);
        assert!(
            ui.iter()
                .all(|u| matches!(u, Ui::LineChanged { line, .. } if line.body == file))
        );
        assert_eq!(m.chats[0].lines.len(), before);
        // Wycofana wiadomość zabiera swoje obrazki, następna zostaje.
        let ui = m.apply(
            A,
            Event::Retracted {
                peer: room.into(),
                incoming: true,
                id: "n-2".into(),
            },
            14,
        );
        assert_eq!(ui.len(), 3);
        assert_eq!(m.chats[0].lines.back().unwrap().body, file);
        // Strona historii: nad wierszami, pokazana wiadomość (n-1) odpada razem z obrazkiem.
        let page = |id: &str, body: &str, time: i64, media: Vec<String>| HistoryLine {
            incoming: true,
            nick: "Ewa".into(),
            body: body.into(),
            time,
            ids: ids(id),
            media,
            ..Default::default()
        };
        let added = m.prepend_page(
            A,
            room,
            vec![
                page("h-1", "", 1, vec![wait(4)]),
                page("h-2", "dwa", 2, vec![wait(5), wait(6)]),
                page("n-1", "", 5, vec![wait(1)]),
            ],
        );
        assert_eq!(added, 4);
        let top: Vec<_> = m.chats[0]
            .lines
            .iter()
            .take(4)
            .map(|l| (l.time, l.resource.as_str(), l.body.clone(), l.history))
            .collect();
        assert_eq!(
            top,
            [
                (1, "Ewa", wait(4), true),
                (2, "Ewa", "dwa".into(), true),
                (2, "Ewa", wait(5), true),
                (2, "Ewa", wait(6), true),
            ]
        );
    }

    fn mid_only(mid: &str) -> hejka_xmpp::MessageIds {
        hejka_xmpp::MessageIds {
            mid: mid.into(),
            ..Default::default()
        }
    }

    /// Pokój pokazany z archiwum programu i najnowsza strona z serwera.
    #[test]
    fn latest_page_completes_lines_from_archive() {
        use hejka_xmpp::HistoryLine;
        let room = "k@rooms.siec";
        let old = |mid: &str, body: &str, time| OldLine {
            time,
            incoming: true,
            sender: "Ewa".into(),
            body: body.into(),
            ids: mid_only(mid),
            ..OldLine::default()
        };
        let page = |mid: &str, body: &str, time| HistoryLine {
            incoming: true,
            nick: "Ewa".into(),
            body: body.into(),
            time,
            ids: mid_only(mid),
            ..Default::default()
        };
        let shown = |m: &Model| -> Vec<String> {
            m.chats[0].lines.iter().map(|l| l.body.clone()).collect()
        };
        let start = || {
            let mut m = Model::default();
            let ui = m.apply(
                A,
                Event::RoomJoined {
                    room: room.into(),
                    nick: "ja".into(),
                    created: false,
                },
                100,
            );
            assert!(matches!(ui[..], [Ui::RoomJoined { .. }]));
            m.add_history(
                A,
                room,
                vec![old("1", "a", 10), old("2", "b", 20), old("4", "d", 40)],
            );
            m
        };
        let mut m = start();
        assert_eq!(m.chats[0].lines[0].resource, "Ewa");
        let kept = m.chats[0].lines[1].id;
        let gone = HistoryLine {
            retracted: true,
            ..page("4", "", 40)
        };
        let got = m.merge_latest(
            A,
            room,
            vec![
                page("2", "b!", 20),
                page("3", "c", 30),
                gone,
                page("5", "e", 50),
            ],
            true,
        );
        assert_eq!(got.added, 2);
        let change = |mid: &str, body: Option<&str>| PageChange {
            incoming: true,
            mid: mid.into(),
            body: body.map(str::to_owned),
        };
        assert_eq!(got.changed, [change("2", Some("b!")), change("4", None)]);
        assert_eq!(shown(&m), ["a", "b!", "c", "", "e"]);
        assert_eq!(m.chats[0].lines[1].id, kept);
        assert!(m.chats[0].lines[3].retracted);
        // Ta sama strona drugi raz – bez zmian; pusta też.
        let again = m.merge_latest(A, room, vec![page("2", "b!", 20), page("3", "c", 30)], true);
        assert_eq!(again, Merged::default());
        assert_eq!(m.merge_latest(A, room, vec![], false), Merged::default());
        // Strona nie styka się z archiwum: przy starszych na serwerze jest luka, bez nich – nie ma.
        let mut m = start();
        m.merge_latest(A, room, vec![page("9", "x", 90)], true);
        assert_eq!(shown(&m), ["x"]);
        let mut m = start();
        m.merge_latest(A, room, vec![page("9", "x", 90)], false);
        assert_eq!(shown(&m), ["a", "b", "d", "x"]);
    }

    /// Historia przysłana przez pokój przy wejściu, gdy część wierszy jest już z archiwum.
    #[test]
    fn room_history_does_not_repeat_archive() {
        let room = "k@rooms.siec";
        let mut m = Model::default();
        m.apply(
            A,
            Event::RoomJoined {
                room: room.into(),
                nick: "ja".into(),
                created: false,
            },
            100,
        );
        let old = |mid: &str, time| OldLine {
            time,
            incoming: true,
            sender: "Ewa".into(),
            body: mid.into(),
            ids: mid_only(mid),
            ..OldLine::default()
        };
        m.add_history(A, room, vec![old("a", 10), old("c", 30)]);
        let mut send = |mid: &str, time| {
            m.apply(
                A,
                Event::RoomMessage {
                    room: room.into(),
                    nick: "Ewa".into(),
                    body: mid.into(),
                    time: Some(time),
                    truncated: false,
                    ids: mid_only(mid),
                    extra: Default::default(),
                },
                100,
            )
        };
        assert!(send("c", 30).is_empty());
        assert!(matches!(&send("b", 20)[..], [Ui::LinesMerged { lines, .. }] if lines[0].id > 0));
        assert!(matches!(&send("d", 40)[..], [Ui::ChatLine { .. }]));
        let shown: Vec<_> = m.chats[0].lines.iter().map(|l| l.body.as_str()).collect();
        assert_eq!(shown, ["a", "b", "c", "d"]);
    }

    /// Własny obrazek z archiwum (identyfikator programu) i ten sam ze strony historii sieci.
    #[test]
    fn own_picture_from_history_is_not_repeated() {
        const H: &str = "16700108f5df2fcc2b77e748b2f7fe03aa11bb22";
        let mut m = Model::default();
        m.open_chat(A, "ola@x");
        m.add_history(
            A,
            "ola@x",
            vec![(100, false, format!("{{image:{H}.png}}{{image:{H}.jpg}}"))],
        );
        let own = |time: i64| hejka_xmpp::HistoryLine {
            time,
            media: vec![format!("{{media-wait:{H}.image}}")],
            ..Default::default()
        };
        assert_eq!(m.prepend_page(A, "ola@x", vec![own(50), own(98)]), 1);
        assert!(!picture_line("{image:kot.png}") && !picture_line("") && !picture_line("}"));
    }

    #[test]
    fn network_page_goes_before_lines_without_repeats() {
        use hejka_xmpp::{HistoryLine, MessageIds};
        let ids = |id: &str| MessageIds {
            sid: id.into(),
            mid: id.into(),
        };
        let page = |id: &str, incoming: bool, body: &str, time: i64| HistoryLine {
            incoming,
            nick: String::new(),
            body: body.into(),
            time,
            ids: ids(id),
            styles: Vec::new(),
            ..Default::default()
        };
        let mut m = Model::default();
        assert_eq!(m.oldest_line(A, "ola@x"), None);
        m.open_chat(A, "ola@x");
        assert_eq!(m.oldest_line(A, "ola@x"), Some(None));
        m.add_history(
            A,
            "ola@x",
            vec![
                // Własna z programu: identyfikator programu, nie sieci.
                OldLine {
                    sender: String::new(),
                    time: 100,
                    incoming: false,
                    body: "ja".into(),
                    ids: ids("program-1"),
                    encrypted: false,
                    reply: Default::default(),
                    styles: Vec::new(),
                    expires: None,
                },
                OldLine {
                    sender: String::new(),
                    time: 101,
                    incoming: true,
                    body: "ok".into(),
                    ids: ids("n-5"),
                    encrypted: false,
                    reply: Default::default(),
                    styles: Vec::new(),
                    expires: None,
                },
            ],
        );
        let first = m.oldest_line(A, "ola@x").unwrap().unwrap();
        assert_eq!((first.time, first.id.as_str()), (100, "program-1"));
        let added = m.prepend_page(
            A,
            "ola@x",
            vec![
                page("n-2", true, "ok", 90), // ta sama treść, inna wiadomość – zostaje
                page("n-3", false, "dawna", 95),
                page("n-4", false, "ja", 98), // własna już pokazana
                page("n-5", true, "ok", 101), // pokazana (po identyfikatorze)
            ],
        );
        assert_eq!(added, 2);
        let bodies: Vec<&str> = m.chats[0].lines.iter().map(|l| l.body.as_str()).collect();
        assert_eq!(bodies, ["ok", "dawna", "ja", "ok"]);
        assert!(m.chats[0].lines[0].history);
        // Pełna zakładka – najnowsze ze strony, potem brak miejsca.
        let many = (0..MAX_LINES as i64)
            .map(|t| page(&format!("s-{t}"), true, &format!("s{t}"), t - 1000))
            .collect();
        assert_eq!(m.prepend_page(A, "ola@x", many), MAX_LINES - 4);
        assert_eq!(m.history_room(A, "ola@x"), 0);
        assert_eq!(m.chats[0].lines[0].body, "s4");
        assert_eq!(m.prepend_page(A, "nie@x", vec![page("q", true, "q", 1)]), 0);
    }

    #[test]
    fn events_for_auth_invites_and_login_errors() {
        use hejka_core::events::EventKind;
        let mut m = Model::default();
        let ev = Event::AuthorizationRequest {
            from: "ola@x".into(),
            nick: Some("Olka".into()),
        };
        m.apply(A, ev.clone(), 10);
        // Druga taka sama prośba – bez nowego zdarzenia.
        m.apply(A, ev, 11);
        assert_eq!(m.events.unread(), 1);
        assert!(m.events.items()[0].text.contains("Olka"));
        assert!(m.events_dirty);
        // Odpowiedź z paska – zdarzenie przeczytane.
        m.take_auth_request(A, "ola@x");
        assert_eq!(m.events.unread(), 0);
        m.apply(
            A,
            Event::RoomInvitation {
                room: "kawa@conference.x".into(),
                from: "ewa@x".into(),
                reason: "chodź".into(),
                password: Some("tajne".into()),
            },
            12,
        );
        let e = &m.events.items()[0];
        assert_eq!(
            (e.kind, e.jid.as_str()),
            (EventKind::Invite, "kawa@conference.x")
        );
        assert_eq!(e.password.as_deref(), Some("tajne"));
        assert!(e.text.contains("chodź"));
        m.apply(
            A,
            Event::AuthFailed {
                reason: "Złe hasło".into(),
            },
            13,
        );
        assert_eq!(m.events.items()[0].kind, EventKind::Error);
        assert_eq!(m.events.unread(), 2);
        // Konto połączone – błąd przeczytany; „wszystkie przeczytane” obejmuje zdarzenia.
        m.apply(
            A,
            Event::Online {
                jid: "jan@x/a".into(),
            },
            14,
        );
        assert_eq!(m.events.unread(), 1);
        m.mark_all_read(None);
        assert_eq!(m.events.unread(), 0);
        m.forget_account(A);
        assert!(m.events.items().is_empty());
    }

    #[test]
    fn hidden_event_kinds_are_not_recorded_nor_counted() {
        let mut m = Model::default();
        let invite = |room: &str| Event::RoomInvitation {
            room: room.into(),
            from: "ewa@x".into(),
            reason: String::new(),
            password: None,
        };
        m.apply(A, invite("kawa@conference.x"), 10);
        assert_eq!(m.unread_events(), 1);
        let before = m.recent_generation();
        m.set_event_kinds(EventKinds {
            invite: false,
            ..EventKinds::default()
        });
        // Zapisane wcześniej – ukryte i bez licznika, okna dostają nową wersję listy.
        assert_eq!(m.unread_events(), 0);
        assert!(m.recent_generation() > before);
        // Nowe zaproszenie – niezapisane.
        m.apply(A, invite("herbata@conference.x"), 11);
        assert_eq!(m.events.items().len(), 1);
        m.set_event_kinds(EventKinds::default());
        assert_eq!(m.unread_events(), 1);
    }

    /// SMS z sieci wtyczki (`kind`, `reply: false`): znaczek w wierszu i blokada odpowiedzi do
    /// pierwszej zwykłej wiadomości.
    #[test]
    fn message_without_reply() {
        let mut m = Model::default();
        let msg = |extra| Event::Message {
            from: "sms-48600@gg".into(),
            resource: String::new(),
            body: "Hej".into(),
            truncated: false,
            sent: None,
            ids: Default::default(),
            extra,
        };
        m.apply(
            A,
            msg(hejka_xmpp::MessageExtra {
                kind: hejka_xmpp::MessageKind::Sms,
                no_reply: true,
                ..Default::default()
            }),
            1,
        );
        let line = m.chats[0].lines.back().unwrap();
        assert_eq!((line.kind, line.no_reply), ("sms", true));
        assert!(m.no_reply(A, "sms-48600@gg"));
        m.apply(A, msg(Default::default()), 2);
        assert!(!m.no_reply(A, "sms-48600@gg"));
        // Nazwa od sieci: rozmówca spoza listy ją dostaje i zachowuje, kontakt z listy – nie.
        let named = || hejka_xmpp::MessageExtra {
            nick: Some("SMS +48600".into()),
            ..Default::default()
        };
        m.apply(A, msg(named()), 3);
        m.apply(A, msg(Default::default()), 4);
        m.apply(A, Event::Roster(Vec::new()), 5);
        assert_eq!(m.roster.display_name(A, "sms-48600@gg"), "SMS +48600");
        let known = Contact::new(
            "sms-48600@gg".into(),
            None,
            ["Znajomi".to_owned()],
            Subscription::Both,
            false,
        );
        m.apply(A, Event::Roster(vec![known]), 6);
        let shown = m.roster.nick(A, "sms-48600@gg").map(str::to_owned);
        let mut other = named();
        other.nick = Some("Ktoś inny".into());
        m.apply(A, msg(other), 7);
        assert_eq!(m.roster.nick(A, "sms-48600@gg"), shown.as_deref());
    }

    /// Dodatki rozmów sieci wtyczek (od 0.9.26): powód i kłódka przy własnym wierszu, ankieta, pisanie.
    #[test]
    fn network_conversation_additions() {
        let mut m = Model::default();
        let room = "k1@rooms.demo";
        m.apply(
            A,
            Event::RoomJoined {
                room: room.into(),
                nick: "ja".into(),
                created: false,
            },
            1,
        );
        let poll = |votes| {
            Box::new(hejka_core::poll::Poll {
                question: "Kiedy?".into(),
                answers: vec![hejka_core::poll::Answer {
                    id: 1,
                    text: "Dziś".into(),
                    votes,
                    mine: false,
                }],
                ..Default::default()
            })
        };
        let message = |nick: &str, id: &str, poll| Event::RoomMessage {
            room: room.into(),
            nick: nick.into(),
            body: "x".into(),
            time: None,
            truncated: false,
            ids: hejka_xmpp::MessageIds {
                sid: id.into(),
                mid: id.into(),
            },
            extra: hejka_xmpp::MessageExtra {
                poll,
                ..Default::default()
            },
        };
        m.apply(A, message("ja", "o1", None), 2);
        m.apply(A, message("Ola", "p1", Some(poll(1))), 3);
        let not_sent = |id: &str| Event::NotSent {
            peer: room.into(),
            id: id.into(),
            text: "Brak uprawnień".into(),
        };
        let ui = m.apply(A, not_sent("o1"), 4);
        assert!(
            matches!(&ui[..], [Ui::LineChanged { line, .. }] if line.failed.as_deref() == Some("Brak uprawnień"))
        );
        // Nieznany wiersz (także cudza wiadomość) – komunikat programu.
        assert!(
            matches!(&m.apply(A, not_sent("p1"), 4)[..], [Ui::Notice(t)] if t.contains("Brak"))
        );
        let ui = m.apply(
            A,
            Event::SentEncrypted {
                peer: room.into(),
                id: "o1".into(),
            },
            4,
        );
        assert!(matches!(&ui[..], [Ui::LineChanged { line, .. }] if line.encrypted));
        let changed = |id: &str, incoming| Event::PollChanged {
            peer: room.into(),
            incoming,
            id: id.into(),
            poll: poll(7),
        };
        let ui = m.apply(A, changed("p1", true), 5);
        assert!(
            matches!(&ui[..], [Ui::LineChanged { line, .. }] if line.poll.as_ref().unwrap().answers[0].votes == 7)
        );
        // Zwykła wiadomość nie staje się ankietą.
        m.apply(A, changed("o1", false), 5);
        assert!(
            m.chats[0]
                .lines
                .iter()
                .all(|l| l.ids.mid != "o1" || l.poll.is_none())
        );
        let typing = |room: &str| Event::RoomTyping {
            room: room.into(),
            nick: "Ola".into(),
            typing: true,
        };
        assert!(matches!(
            &m.apply(A, typing(room), 6)[..],
            [Ui::RoomTyping { .. }]
        ));
        assert!(m.apply(A, typing("k2@rooms.demo"), 6).is_empty());
        let on = |on| Event::RoomSendTyping {
            room: room.into(),
            on,
        };
        assert_eq!(m.apply(A, on(true), 7).len(), 1);
        assert!(m.apply(A, on(true), 7).is_empty() && m.room_mut(A, room).unwrap().typing);
    }
}
