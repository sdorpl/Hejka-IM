//! Wtyczki (`"kind": "plugin"`): skrypt JavaScript, uprawnienia, polecenia i pola ustawień
//! opisane w `addon.json`. Opis i skrypt pochodzą z paczki, więc przechodzą walidację z limitami;
//! okna rysują polecenia i pola same (tylko tekst), wtyczka nie dostarcza HTML.
//!
//! Format dla autorów – `Hejka-IM-SDK/Hejka-IM-SDK/docs/WTYCZKI.md`. Wykonanie (Web Worker okna listy) i sprawdzanie akcji
//! są w aplikacji (`app/src/plugins.rs`); ten moduł nie zależy od sposobu wykonania, żeby ten
//! sam opis posłużył później wykonawcy WASM.

use hejka_core::{tr, tr_mark};
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Error, Files, Manifest, clean_text, is_valid_id, zip::clean_path};

/// Wersja API wtyczek (zdarzenia, akcje, wiadomości), którą program rozumie.
pub const API: u32 = 3;
/// Najstarsza obsługiwana wersja API: wtyczki dla niej działają bez zmian (API 2 i 3 tylko dodają
/// zdarzenia, akcje i uprawnienia).
pub const MIN_API: u32 = 1;
/// Wersja API wtyczek protokołowych (WASM) – protokół wiadomości modułu. API 1 – połączenie,
/// cała lista, stany, wiadomości i pisanie; API 2 dodaje edycję listy, prośby o dodanie,
/// blokowanie, „Niewidoczny”, wiadomości z innych urządzeń, awatary, polecenia, powiadomienia,
/// dane wtyczki i klienta HTTP; API 3 – okna dialogowe wtyczki (`Hejka-IM-SDK/Hejka-IM-SDK/docs/WTYCZKI.md`,
/// „Wtyczki protokołowe (WASM)”).
pub const PROTOCOL_API: u32 = 3;
/// Uprawnienia, o które może prosić wtyczka protokołowa API 2 (API 1 – tylko `network`; API 3 – także
/// `news`).
pub const PROTOCOL_PERMISSIONS: [Permission; 4] = [
    Permission::Network,
    Permission::Notify,
    Permission::Storage,
    Permission::Http,
];
/// Najwięcej hostów klienta HTTP wtyczki (`plugin.http`).
pub const MAX_HTTP_HOSTS: usize = 16;
/// Największe `http.max_response` (bajty) – jak `HTTP_LIMIT` piaskownicy (`hejka-wasm`).
pub const MAX_HTTP_RESPONSE: u32 = 16 * 1024 * 1024;
/// Największy skrypt wtyczki.
pub const MAX_SCRIPT: usize = 512 * 1024;
/// Najwięcej ikon wtyczki (`plugin.icons`, API 3).
pub const MAX_PLUGIN_ICONS: usize = 32;
/// Własne odnośniki w treści (`plugin.links`, API 3): najwięcej wzorców, długość wzorca i adresu.
pub const MAX_LINKS: usize = 16;
pub const MAX_LINK_PATTERN: usize = 200;
pub const MAX_LINK_URL: usize = 500;
/// Pola wzorca odnośnika: `{liczba}` – cyfry (do 20), `{slowo}` – litery, cyfry i `_` (do 64).
pub const LINK_FIELDS: [&str; 2] = ["liczba", "slowo"];
/// Najwięcej pól w jednym wzorcu.
pub const MAX_LINK_FIELDS: usize = 3;
/// Najwięcej poleceń i pól ustawień jednej wtyczki.
pub const MAX_COMMANDS: usize = 16;
/// Najwięcej poleceń wtyczki API 3 – z podmenu (`group`) mieszczą się w menu bez zalewania go
/// (do 0.9.13 – 32; od 0.9.14 – 96, wtyczki sieci z wieloma poleceniami miejsc, np. Discord).
pub const MAX_COMMANDS_API3: usize = 96;
/// Najwięcej poleceń menu przestrzeni (`space_commands`, od 0.9.24).
pub const MAX_SPACE_COMMANDS: usize = 16;
/// Najwięcej działań na stronie wtyczki (`place: "settings"`, API 3, od 0.9.9) – liczone osobno,
/// bo nie trafiają do menu.
pub const MAX_SETTINGS_COMMANDS: usize = 16;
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
    /// Wtyczka protokołowa: połączenia z adresami z opisu (`protocol.network`).
    #[serde(rename = "network")]
    Network,
    /// API 2: akcje `contact-add`, `contact-remove`, `contact-block` (lista na serwerze).
    #[serde(rename = "contacts.write")]
    ContactsWrite,
    /// API 2: zdarzenia pokojów (`room-message-in`, `room-message-out`, `room-presence`).
    #[serde(rename = "rooms.read")]
    RoomsRead,
    /// API 2: zdarzenia kart okna rozmów i akcja `tabs-list`.
    #[serde(rename = "tabs.read")]
    TabsRead,
    /// API 2: akcje `tab-open`, `tab-close`, `tab-focus`.
    #[serde(rename = "tabs.write")]
    TabsWrite,
    /// API 2: akcja `play-sound` (dźwięki zdarzeń programu).
    #[serde(rename = "sound")]
    Sound,
    /// API 2: akcje `http-get` i `http-post` – tylko adresy `https://` z hostów `plugin.http`.
    #[serde(rename = "http")]
    Http,
    /// API 2: filtry treści wiadomości przed wysłaniem i przed wyświetleniem (`hejka.filter`).
    #[serde(rename = "messages.filter")]
    MessagesFilter,
    /// API 3: akcja `chat-info` (wiersz informacji wtyczki w oknie rozmowy).
    #[serde(rename = "chat.info")]
    ChatInfo,
    /// API 3: akcja `now-playing` (słuchany utwór pokazywany kontaktom, XEP-0118).
    #[serde(rename = "tune")]
    Tune,
    /// API 3: rozszerzenia XMPP w przestrzeniach `plugin.xmpp.namespaces` (zapytania IQ,
    /// elementy wiadomości i obecności).
    #[serde(rename = "xmpp")]
    Xmpp,
    /// API 3: źródła powiadomień – wpisy w widoku „Powiadomienia” (`news-source`, `news-item`).
    #[serde(rename = "news")]
    News,
    /// API 3 (od 0.9.10): własna forma doręczenia plików (`plugin.upload`) – program wysyła plik
    /// na host z listy `http` (`file-upload-send`), wtyczka podaje odnośnik dla rozmówcy.
    #[serde(rename = "files.upload")]
    FilesUpload,
    /// API 3 (od 0.9.20): własne okna wtyczki JS – `dialog` i widoki (`view-open`). Wtyczki sieci mają je
    /// bez uprawnienia.
    #[serde(rename = "ui.windows")]
    UiWindows,
}

impl Permission {
    pub const ALL: [Permission; 22] = [
        Permission::MessagesRead,
        Permission::MessagesSend,
        Permission::ContactsRead,
        Permission::StatusRead,
        Permission::StatusWrite,
        Permission::Notify,
        Permission::ChatInsert,
        Permission::Storage,
        Permission::Network,
        Permission::ContactsWrite,
        Permission::RoomsRead,
        Permission::TabsRead,
        Permission::TabsWrite,
        Permission::Sound,
        Permission::Http,
        Permission::MessagesFilter,
        Permission::ChatInfo,
        Permission::Tune,
        Permission::Xmpp,
        Permission::News,
        Permission::FilesUpload,
        Permission::UiWindows,
    ];

    /// Najniższa wersja API, w której wtyczka może prosić o to uprawnienie.
    pub fn since(self) -> u32 {
        match self {
            Permission::ContactsWrite
            | Permission::RoomsRead
            | Permission::TabsRead
            | Permission::TabsWrite
            | Permission::Sound
            | Permission::Http
            | Permission::MessagesFilter => 2,
            Permission::ChatInfo
            | Permission::Tune
            | Permission::Xmpp
            | Permission::News
            | Permission::FilesUpload
            | Permission::UiWindows => 3,
            _ => 1,
        }
    }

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
            Permission::Network => "network",
            Permission::ContactsWrite => "contacts.write",
            Permission::RoomsRead => "rooms.read",
            Permission::TabsRead => "tabs.read",
            Permission::TabsWrite => "tabs.write",
            Permission::Sound => "sound",
            Permission::Http => "http",
            Permission::MessagesFilter => "messages.filter",
            Permission::ChatInfo => "chat.info",
            Permission::Tune => "tune",
            Permission::Xmpp => "xmpp",
            Permission::News => "news",
            Permission::FilesUpload => "files.upload",
            Permission::UiWindows => "ui.windows",
        }
    }

    /// Opis dla użytkownika (instalator, menedżer wtyczek).
    pub fn label(self) -> &'static str {
        match self {
            Permission::MessagesRead => tr_mark!("Czytanie wiadomości przychodzących i wysyłanych"),
            Permission::MessagesSend => tr_mark!("Wysyłanie wiadomości w twoim imieniu"),
            Permission::ContactsRead => tr_mark!("Stany i opisy kontaktów"),
            Permission::StatusRead => tr_mark!("Twój stan i połączenia kont"),
            Permission::StatusWrite => tr_mark!("Zmiana twojego stanu i opisu"),
            Permission::Notify => tr_mark!("Pokazywanie powiadomień"),
            Permission::ChatInsert => tr_mark!("Wpisywanie tekstu w pole rozmowy"),
            Permission::Storage => tr_mark!("Zapisywanie własnych danych"),
            Permission::Network => tr_mark!("Połączenia z serwerami sieci (adresy niżej)"),
            Permission::ContactsWrite => tr_mark!("Dodawanie, usuwanie i blokowanie kontaktów"),
            Permission::RoomsRead => tr_mark!("Czytanie wiadomości i uczestników pokojów rozmów"),
            Permission::TabsRead => tr_mark!("Otwarte rozmowy (karty okna rozmów)"),
            Permission::TabsWrite => tr_mark!("Otwieranie, zamykanie i wybieranie kart rozmów"),
            Permission::Sound => tr_mark!("Odtwarzanie dźwięków programu"),
            Permission::Http => {
                tr_mark!("Pobieranie i wysyłanie danych na wybrane serwery (adresy niżej)")
            }
            Permission::MessagesFilter => {
                tr_mark!("Zmienianie treści wiadomości przed wysłaniem i wyświetleniem")
            }
            Permission::ChatInfo => tr_mark!("Dopisywanie informacji w oknie rozmowy"),
            Permission::Tune => tr_mark!("Pokazywanie kontaktom słuchanego utworu"),
            Permission::News => tr_mark!("Wpisy w widoku „Powiadomienia” (np. nowości z kanałów)"),
            Permission::FilesUpload => {
                tr_mark!(
                    "Wysyłanie plików, które wybierzesz, na serwery z listy niżej (forma doręczenia)"
                )
            }
            Permission::UiWindows => tr_mark!("Własne okna i pytania (treść podaje wtyczka)"),
            Permission::Xmpp => {
                tr_mark!(
                    "Własne rozszerzenia XMPP: zapytania i dane w wiadomościach (przestrzenie niżej)"
                )
            }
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
    /// API 3: menu kilku zaznaczonych kontaktów (i menu jednego kontaktu) – lista kontaktów
    /// w zdarzeniu `command` (wzór `MultiPopup`).
    Contacts,
    /// API 3: menu pola pisania i wiadomości w oknie rozmowy – tekst w zdarzeniu `command`
    /// (wzór `OnMsgContent/Popup`).
    Text,
    /// API 3 (program 0.8.5): przycisk na stronie wtyczki w Ustawieniach → Dodatki – działania
    /// konfiguracyjne, które nie zaśmiecają menu programu (`group` – nagłówek grupy przycisków).
    Settings,
    /// API 3 (program 0.9.6), tylko wtyczki sieci: menu wiadomości w rozmowie albo konferencji
    /// tej sieci – identyfikator wiadomości z sieci w zdarzeniu `command` (np. „Przypnij”).
    Message,
    /// API 3 (program 0.9.8), tylko wtyczki sieci: menu uczestnika na liście konferencji tej
    /// sieci – `room` i login uczestnika (`participant`) w zdarzeniu `command` (np. „Wyrzuć”).
    Participant,
    /// API 3 (program 0.9.24), tylko wtyczki sieci: menu przestrzeni (serwera) na szynie okna
    /// rozmowy – `space` (identyfikator z drzewa `channels`) w zdarzeniu `command`. Opisane w sekcji
    /// `space_commands` poza `plugin`: starszy program odrzuciłby nieznane miejsce polecenia.
    #[serde(skip_deserializing)]
    Space,
}

/// Polecenie wtyczki (pozycja menu albo przycisk). Kliknięcie daje wtyczce zdarzenie `command`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Command {
    pub id: String,
    pub label: String,
    pub place: Place,
    /// API 3: ikona – nazwa z `plugin.icons`, a od 0.9.6 także ikona z zestawu programu.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// API 3: podmenu (przycisk z menu na pasku okna rozmów) – napis wspólny dla poleceń grupy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// API 3 (od 0.9.20): widok pokazywany od razu po kliknięciu (`opens` w opisie dodatku).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opens: Option<Opens>,
    /// Własna rola w konferencji, przy której polecenie widać ([`ROLES`], sekcja `command_roles` opisu, od
    /// 0.9.34); pusta lista – zawsze.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<String>,
}

/// Role uczestnika konferencji sieci (`room-participant`, `command_roles`, od 0.9.34).
pub use hejka_core::room::NET_ROLES as ROLES;

/// Widok polecenia (`opens`, od 0.9.20): `"widok"` albo `{ "view", "window" }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "RawOpens")]
pub struct Opens {
    pub view: String,
    /// Jak `window` akcji `view-open` – okno pokazuje się od razu tam, gdzie będzie treść wtyczki.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<OpensWindow>,
}

/// Osobne okno albo zakładka; granice rozmiaru pilnuje `hejka-wasm` (ta sama ścieżka co `view-open`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpensWindow {
    pub mode: OpensMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpensMode {
    Tab,
    Own,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawOpens {
    View(String),
    Full {
        view: String,
        #[serde(default)]
        window: Option<OpensWindow>,
    },
}

impl From<RawOpens> for Opens {
    fn from(r: RawOpens) -> Self {
        let (view, window) = match r {
            RawOpens::View(view) => (view, None),
            RawOpens::Full { view, window } => (view, window),
        };
        Self { view, window }
    }
}

/// Rodzaj pola ustawień.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldType {
    Text,
    Bool,
    Number,
}

/// Pole ustawień wtyczki – program rysuje je na stronie wtyczki w Ustawieniach → Dodatki.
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
    /// API 3 (program 0.8.5): nagłówek grupy pól na stronie wtyczki.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// API 3 (program 0.8.5): krótki opis pod polem.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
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

/// Najwięcej adresów sieci wtyczki protokołowej.
pub const MAX_NETWORK: usize = 16;
/// Największy moduł WASM wtyczki (do programu 0.9.30 – 8 MiB); ten sam limit ma piaskownica (`hejka-wasm`).
pub const MAX_MODULE: usize = 16 * 1024 * 1024;
/// Początek każdego modułu WASM.
const WASM_MAGIC: &[u8] = b"\0asm";
/// Największa ikona stanu sieci (SVG albo PNG).
pub const MAX_ICON: usize = 64 * 1024;
/// Najdłuższy adres strony sieci (`protocol.links`).
pub const MAX_LINK: usize = 300;
/// Stany, dla których sieć może mieć własną ikonę (nazwy stanów programu i „connecting”).
pub const ICON_STATES: [&str; 8] = [
    "available",
    "chatty",
    "away",
    "extended_away",
    "busy",
    "invisible",
    "unavailable",
    "connecting",
];
/// Stany, które sieć może wymienić w `protocol.states` (API 3) – stany programu bez „Rozłączony”
/// (ten ma każda sieć).
pub const NETWORK_STATES: [&str; 6] = [
    "available",
    "chatty",
    "away",
    "extended_away",
    "busy",
    "invisible",
];
/// Najwięcej ustawień wtyczki w menu ikony sieci (`protocol.menu`, API 3).
pub const MAX_PROTOCOL_MENU: usize = 4;
/// Strony sieci, które program umie otworzyć: rejestracja, przypomnienie hasła, konto.
pub const LINK_KINDS: [&str; 3] = ["register", "password", "account"];
/// Funkcje sieci wtyczki (`protocol.features`, API 3): `rooms` – konferencje (pokoje sieci),
/// `images` – obrazki w wiadomościach, `files` – przesyłanie plików, `vcard` – wizytówki (kontaktów
/// i zapis własnej), `avatar` – zapis własnego awatara (od 0.8.3), `typing` – powiadomienia
/// o pisaniu, `blocking` – blokowanie kontaktów, `invite` – zaproszenie rozmówcy spoza listy
/// (od 0.8.5: plakietka w oknie rozmowy dodaje go i wysyła zaproszenie siecią zamiast okna
/// dodawania). `vcard`, `typing` i `blocking` sieć API 3 bez wpisu nie ma (program wyszarza ich
/// polecenia); API 1–2 – jak dotąd. Od 0.9.3 `room-list` – lista pokoi sieci (z folderami)
/// w widoku „Czaty” i wejście do pokoju z listy (wymaga `rooms`). Od 0.9.4: `corrections`,
/// `retraction`, `reactions`, `replies` – poprawki, wycofania, reakcje i odpowiedzi w rozmowach
/// w obie strony; `history` – zaległe wiadomości z serwera sieci do archiwum po połączeniu;
/// `store` – większy magazyn danych sesji konta (`store-*`); `calls` – rozmowy głosowe i wideo
/// (wtyczka przenosi sygnalizację `call-*`, media prowadzi program). Od 0.9.5 `channels` – drzewo
/// kanałów sieci w oknie rozmowy (akcja `channels`, wymaga `room-list`; zdolności –
/// `protocol.conversation`). Od 0.9.6 `subject` – temat konferencji zmieniany z okna pokoju
/// (zdarzenie `room-subject`; wymaga `rooms`). Od 0.9.10 `image-album` – kilka obrazków wysłanych
/// naraz idzie do wtyczki jednym zdarzeniem `send-images` (wymaga `images`).
pub const PROTOCOL_FEATURES: [&str; 20] = [
    "rooms",
    "images",
    "files",
    "vcard",
    "avatar",
    "typing",
    "blocking",
    "invite",
    "room-list",
    "corrections",
    "retraction",
    "reactions",
    "replies",
    "history",
    "store",
    "calls",
    "channels",
    "subject",
    "formatting",
    "image-album",
];
pub use hejka_core::contact::SUGGEST_TRIGGERS;
/// Zdolności rozmów sieci (`protocol.conversation`, API 3, od 0.9.5) – wymagają funkcji `channels`.
pub const CONVERSATION_CAPS: [&str; 5] = ["spaces", "threads", "voice", "mentions", "mute"];
/// Najwięcej własnych nagłówków żądań (`plugin.headers`, API 3, od 0.9.4).
pub const MAX_PLUGIN_HEADERS: usize = 8;

/// Nagłówki, których wtyczka nie może zadeklarować w `plugin.headers`: ustawia je program
/// (połączenie, długość, powitanie WebSocket, ciasteczka ze słoika sesji) albo zdradzają adresy.
fn header_reserved(lower: &str) -> bool {
    matches!(
        lower,
        "host"
            | "content-length"
            | "connection"
            | "transfer-encoding"
            | "accept-encoding"
            | "upgrade"
            | "te"
            | "trailer"
            | "keep-alive"
            | "cookie"
            | "cookie2"
            | "set-cookie"
            | "x-real-ip"
            | "forwarded"
            | "via"
    ) || lower.starts_with("proxy-")
        || lower.starts_with("sec-")
        || lower.starts_with("x-forwarded-")
}

/// Wpis `plugin.headers`: nazwa nagłówka (token: litery, cyfry, `-`, do 64 znaków) spoza
/// zastrzeżonych – małymi literami; inaczej `None`.
pub fn declared_header(name: &str) -> Option<String> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let lower = name.to_ascii_lowercase();
    (ok && !header_reserved(&lower)).then_some(lower)
}
/// Schematy adresów zajęte przez program i system – nie dla `protocol.uri`.
pub const RESERVED_SCHEMES: [&str; 16] = [
    "xmpp",
    "http",
    "https",
    "ftp",
    "file",
    "data",
    "javascript",
    "mailto",
    "about",
    "blob",
    "tel",
    "sms",
    "tauri",
    "ipc",
    "asset",
    "hejka",
];

/// Identyfikator konta w sieci wtyczki (pole „login” w oknie konta).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Login {
    /// Podpis pola, np. „Numer GG”.
    pub label: String,
    /// Tylko cyfry (numer).
    pub digits: bool,
    /// Najdłuższy identyfikator (znaki).
    pub max: usize,
    /// Login jak e-mail albo numer telefonu (dopuszcza `@` i `+`); `@` w identyfikatorze konta
    /// zapisany jako `\40` (XEP-0106), bo konto to `login@domena`.
    pub email: bool,
}

/// Login konta z części lokalnej identyfikatora (`\40` → `@`, zob. [`Login::email`]).
pub fn account_login(local: &str) -> String {
    local.replace("\\40", "@")
}

/// Adres, z którym wtyczka może się łączyć: host (albo `*.domena` – poddomeny) i port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    pub host: String,
    pub port: u16,
    /// Dozwolone połączenie bez szyfrowania.
    pub plain: bool,
}

impl Target {
    /// Opis dla użytkownika (instalator, menedżer wtyczek).
    pub fn label(&self) -> String {
        let host = match self.host.strip_prefix("*.") {
            Some(d) => tr!("serwery *.{domain}", domain = d),
            None => self.host.clone(),
        };
        if self.plain {
            tr!(
                "{host}, port {port} (bez szyfrowania)",
                host = host,
                port = self.port
            )
        } else {
            tr!("{host}, port {port}", host = host, port = self.port)
        }
    }
}

/// Sieć obsługiwana przez wtyczkę protokołową (moduł WASM).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Protocol {
    /// Nazwa sieci w oknach, np. „GG”.
    pub name: String,
    /// Domena adresów: kontakt `12345@gg`. Bez kropki – nie myli się z serwerami XMPP.
    pub domain: String,
    pub login: Login,
    pub network: Vec<Target>,
    /// Ikony stanów: stan ([`ICON_STATES`]) → plik w paczce (`.svg` / `.png`).
    pub icons: BTreeMap<String, String>,
    /// Strony sieci: rodzaj ([`LINK_KINDS`]) → adres `https://`.
    pub links: BTreeMap<String, String>,
    /// Sieć ma stan „Niewidoczny” (API 2) – program proponuje go w menu konta tej sieci.
    pub invisible: bool,
    /// Sieć ma katalog osób (API 2) – okno „Wyszukiwanie kontaktów” szuka w nim przez wtyczkę.
    pub directory: bool,
    /// Limity sieci (API 3): najdłuższa wiadomość i opis stanu (znaki).
    pub limits: ProtocolLimits,
    /// Funkcje sieci (API 3, [`PROTOCOL_FEATURES`]) – bez nich program nie proponuje tych
    /// funkcji dla kont sieci, a sesja odrzuca ich akcje.
    pub features: Vec<String>,
    /// Schemat adresów sieci (API 3, np. `gg` – odnośniki `gg:12345`); `None` – bez adresów.
    pub uri: Option<String>,
    /// „Kopiuj → Identyfikator” kopiuje sam login bez domeny (API 3, `copy: "login"`).
    pub copy_login: bool,
    /// Stany sieci (API 3, [`NETWORK_STATES`]) – menu stanów konta tej sieci pokazuje tylko je
    /// (i „Rozłączony”); pusta lista – wszystkie stany programu (z „Niewidoczny”, gdy `invisible`).
    pub states: Vec<String>,
    /// Ustawienia wtyczki (pola typu `bool`) zaznaczane w menu ikony sieci (API 3; wzór: „Tylko
    /// dla znajomych” w menu stanów GG).
    pub menu: Vec<String>,
    /// Wersja API wtyczki (z `plugin.api`) – funkcje z [`PROTOCOL_FEATURES`] obowiązują od 3.
    pub api: u32,
    /// Porty sieci lokalnej (`protocol.lan`, API 3, od programu 0.9.2): wtyczka może na nich
    /// nasłuchiwać (UDP z rozgłaszaniem, TCP) i łączyć się bez szyfrowania z adresami IPv4 sieci
    /// lokalnej (np. czat w sieci domowej bez serwera); pusta lista – bez sieci lokalnej.
    pub lan: Vec<u16>,
    /// Zdolności rozmów (`protocol.conversation`, API 3, od 0.9.5; [`CONVERSATION_CAPS`]) – co
    /// okno rozmowy pokazuje z drzewa kanałów (przestrzenie, wątki, głosowe, wzmianki, wyciszenia).
    pub conversation: Vec<String>,
    /// Znaki podpowiedzi w polu pisania (`protocol.suggest`, API 3, od 0.9.8;
    /// [`SUGGEST_TRIGGERS`]): wpisany po nim fragment trafia do wtyczki (zdarzenie `suggest`).
    pub suggest: Vec<String>,
    /// Nagrania głosowe sieci (`voice` na najwyższym poziomie opisu, od 0.9.22); `None` – nagranie idzie
    /// bez przeróbki.
    pub voice: Option<Voice>,
    /// Rozmowy grupowe w konferencjach: najwięcej osób (sekcja `group_calls`, od 0.9.29); 0 – sieć ich nie ma.
    pub group_calls: u8,
    /// Polecenia sieci w oknie „Import / Eksport kontaktów” (`impexp`, od 0.9.22).
    pub impexp: ImpExp,
    /// Okna konta, które wtyczka pokazuje sama (`account.windows` na najwyższym poziomie opisu, od 0.9.30;
    /// [`ACCOUNT_WINDOWS`]); pusta lista – okna programu.
    pub account_windows: Vec<String>,
    /// Stany rozmów wspólne z siecią (sekcja `chat_state` opisu, od 0.9.34; [`CHAT_STATES`]); pusta lista –
    /// wtyczka ich nie zna, a okna nie pokazują „Usuń u mnie”, „Wycisz” i „Ukryj”.
    pub chat_state: Vec<String>,
    /// Hasło konta (`password` na najwyższym poziomie opisu, od 0.9.36).
    pub password: PasswordUse,
}

/// Czy konto sieci potrzebuje hasła. Bez hasła program łączy konto tylko wtedy, gdy opis na to pozwala.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PasswordUse {
    #[default]
    Required,
    /// Pole hasła może zostać puste (np. IRC bez zarejestrowanego nicku).
    Optional,
    /// Sieć nie zna haseł – okna konta nie pokazują pola.
    None,
}

/// Stany rozmów, które wtyczka uzgadnia z siecią: usunięcie wiadomości u siebie, wyciszenie, przypięcie,
/// ukrycie na liście.
pub use hejka_core::chat_state::NAMES as CHAT_STATES;

/// Okna konta, które wtyczka może zastąpić: dodanie, rejestracja, edycja, zmiana hasła, usunięcie.
pub const ACCOUNT_WINDOWS: &[&str] = &["add", "register", "edit", "password", "remove"];

/// Format nagrania głosowego przyjmowany przez sieć (`voice.formats`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VoiceFormat {
    /// AAC w zwykłym MP4 z długością w nagłówku – program przerabia nagranie zapisane w kawałkach.
    Mp4Flat,
    /// AAC w MP4 tak, jak nagrał system.
    Mp4,
    OggOpus,
    WebmOpus,
}

/// Nagrania głosowe sieci (`voice`, od 0.9.22).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    /// Przyjmowane formaty od najlepszego (1–4, bez powtórzeń).
    pub formats: Vec<VoiceFormat>,
    /// Najdłuższe nagranie (sekundy, 1–[`MAX_VOICE_SECONDS`]) – dłuższe program kończy sam.
    #[serde(default)]
    pub max_seconds: Option<u32>,
    /// Największe nagranie (bajty, zakres jak `send_limits.file`).
    #[serde(default)]
    pub max_bytes: Option<u64>,
}

/// Najdłuższe nagranie głosowe w programie (sekundy).
pub const MAX_VOICE_SECONDS: u32 = 600;

/// Polecenia wtyczki w oknie „Import / Eksport kontaktów” (`impexp`, od 0.9.22): identyfikatory
/// poleceń z `plugin.commands` miejsca `settings`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImpExp {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export: Option<String>,
}

/// Najwięcej portów sieci lokalnej (`protocol.lan`).
pub const MAX_LAN_PORTS: usize = 4;

/// Opis portów sieci lokalnej dla użytkownika (instalator, menedżer wtyczek).
pub fn lan_label(ports: &[u16]) -> Option<String> {
    let list: Vec<String> = ports.iter().map(u16::to_string).collect();
    (!list.is_empty()).then(|| {
        tr!(
            "sieć lokalna (UDP i TCP bez szyfrowania), port {ports}",
            ports = list.join(", ")
        )
    })
}

impl Protocol {
    /// Sieć ma funkcję `feature` (`protocol.features`).
    pub fn has(&self, feature: &str) -> bool {
        self.features.iter().any(|f| f == feature)
    }

    /// Sieć nie ma funkcji, którą wtyczki API 1–2 miały bez wpisu (`typing`, `blocking` – od API 2):
    /// tylko API 3 bez wpisu w `features`.
    pub fn lacks(&self, feature: &str) -> bool {
        self.api >= 3 && !self.has(feature)
    }
}

/// Limity sieci wtyczki (`protocol.limits`, API 3); `None` – limit programu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct ProtocolLimits {
    /// Najdłuższa wiadomość (znaki, 1–65536) – dłuższej program nie wysyła.
    pub message: Option<usize>,
    /// Najdłuższy opis stanu (znaki, 1–1024) – dłuższy program przycina.
    pub description: Option<usize>,
    /// Największy wysyłany obrazek (`send_limits.image`, bajty, [`MIN_LIMIT_IMAGE`]–[`MAX_LIMIT_IMAGE`]; od 0.9.12) –
    /// większy program zmniejsza przed wysłaniem (`hejka_core::shrink`). `None` – limit programu.
    pub image: Option<u64>,
    /// Największy wysyłany plik (`send_limits.file`, bajty, [`MIN_LIMIT_FILE`]–[`MAX_LIMIT_FILE`]; od 0.9.12) – większego
    /// program nie proponuje formą „Plik”. `None` – limit programu.
    pub file: Option<u64>,
}

/// Zakres `send_limits.image` (bajty): limit programu dla obrazków sieci wtyczek to 1 MiB.
pub const MIN_LIMIT_IMAGE: u64 = 16 * 1024;
pub const MAX_LIMIT_IMAGE: u64 = 1024 * 1024;
/// Zakres `send_limits.file` (bajty): limit programu dla wysyłanych plików to 100 MiB.
pub const MIN_LIMIT_FILE: u64 = 1024;
pub const MAX_LIMIT_FILE: u64 = 100 * 1024 * 1024;

impl Protocol {
    /// Sprawdza identyfikator konta wpisany przez użytkownika; zwraca go oczyszczonego.
    pub fn check_login(&self, login: &str) -> Result<String, String> {
        let unescaped = account_login(login.trim());
        let l = if self.login.email {
            unescaped.as_str()
        } else {
            login.trim()
        };
        if l.is_empty() {
            return Err(tr!("Podaj: {field}", field = self.login.label));
        }
        if l.chars().count() > self.login.max {
            return Err(tr!(
                "{field}: najwyżej {max} znaków",
                field = self.login.label,
                max = self.login.max
            ));
        }
        let ok = if self.login.digits {
            l.bytes().all(|b| b.is_ascii_digit()) && l.bytes().any(|b| b != b'0')
        } else if self.login.email {
            l.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+' | b'@'))
                && l.bytes().filter(|&b| b == b'@').count() <= 1
                && !l.starts_with('@')
                && !l.ends_with('@')
        } else {
            l.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        };
        if !ok {
            return Err(if self.login.digits {
                tr!("{field}: tylko cyfry", field = self.login.label)
            } else if self.login.email {
                tr!(
                    "{field}: adres e-mail albo numer telefonu",
                    field = self.login.label
                )
            } else {
                tr!(
                    "{field}: tylko litery, cyfry i znaki . _ -",
                    field = self.login.label
                )
            });
        }
        if self.login.email {
            return Ok(l.replace('@', "\\40"));
        }
        Ok(l.trim_start_matches(|c| self.login.digits && c == '0')
            .to_owned())
    }
}

/// Część opisu wtyczki po walidacji.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Plugin {
    pub api: u32,
    /// Skrypt JS (wtyczka w Workerze); pusty dla wtyczki WASM.
    pub script: String,
    /// Moduł WASM (wtyczka protokołowa, wykonawca w rdzeniu).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<Protocol>,
    pub permissions: Vec<Permission>,
    pub commands: Vec<Command>,
    pub settings: Vec<Field>,
    /// Hosty klienta HTTP (`plugin.http`, API 2): nazwa dokładna albo `*.domena`; tylko `https`.
    pub http: Vec<String>,
    /// Hosty z [`Plugin::http`], z których wtyczka protokołowa może pobierać także bez
    /// szyfrowania (`http://`, wpis `{"host": …, "plain": true}`) – instalator to pokazuje.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub http_plain: Vec<String>,
    /// Największa odpowiedź `http-request` (sekcja `http` opisu, `max_response`, od 0.9.21);
    /// `None` – limit programu (1 MiB).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_max: Option<u32>,
    /// Własne nagłówki żądań wtyczki protokołowej ponad listę programu (`plugin.headers`, API 3,
    /// od 0.9.4; małymi literami) – np. `authentication` usługi sieci; instalator je pokazuje.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<String>,
    /// Ikony wtyczki (`plugin.icons`, API 3): nazwa → plik `.svg`/`.png` w paczce, sprawdzany
    /// jak `protocol.icons`. Używa ich znaczek karty (`tab-badge`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub icons: BTreeMap<String, String>,
    /// Własne odnośniki w treści wiadomości (`plugin.links`, API 3).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    /// Przestrzenie nazw rozszerzeń XMPP (`plugin.xmpp.namespaces`, API 3) – spoza rdzenia
    /// ([`hejka_core::xmpp_ns`]); razem z uprawnieniem `xmpp`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub xmpp: Vec<String>,
    /// Własna forma doręczenia plików (`plugin.upload`, API 3, od 0.9.10) – razem z `files.upload`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upload: Option<UploadForm>,
    /// Położenie użytkownika (sekcja `location` na najwyższym poziomie opisu, API 3, od 0.9.25): powód
    /// pokazywany w instalatorze i w oknie zgody; `None` – wtyczka o położenie nie poprosi.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

/// Najdłuższy powód prośby o położenie (`location.reason`).
pub const MAX_LOCATION_REASON: usize = 160;

/// Najwięcej osób w rozmowie grupowej: każdy łączy się z każdym, więc łącze i procesor rosną z ich liczbą.
pub const MAX_GROUP_CALL: u8 = 4;

/// `group_calls` `{ "max": 3–4 }` (od 0.9.29).
fn group_calls(v: &serde_json::Value) -> Result<u8, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Raw {
        max: u8,
    }
    let raw: Raw =
        serde_json::from_value(v.clone()).map_err(|e| bad(format!("group_calls: {e}")))?;
    if !(3..=MAX_GROUP_CALL).contains(&raw.max) {
        return Err(bad(tr!(
            "group_calls.max: od 3 do {max} osób",
            max = MAX_GROUP_CALL
        )));
    }
    Ok(raw.max)
}

/// Sprawdza `location` z opisu dodatku (od 0.9.25).
fn location(v: &serde_json::Value) -> Result<String, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Raw {
        reason: String,
    }
    let raw: Raw = serde_json::from_value(v.clone()).map_err(|e| bad(format!("location: {e}")))?;
    let reason = clean_text(&raw.reason, MAX_LOCATION_REASON, false);
    if reason.is_empty() {
        return Err(bad(tr!("location: brak powodu („reason”)")));
    }
    Ok(reason)
}

/// Forma doręczenia wtyczki w oknie „Forma doręczenia”: napis przycisku i podpowiedź.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UploadForm {
    pub label: String,
    pub description: String,
}

/// Najdłuższy napis formy doręczenia wtyczki.
pub const MAX_UPLOAD_LABEL: usize = 32;
/// Najdłuższy opis formy doręczenia wtyczki.
pub const MAX_UPLOAD_DESCRIPTION: usize = 120;

/// Własny odnośnik (wzór `RegExp` wtyczek): słowo pasujące do `pattern` okno rozmowy pokazuje jako
/// odnośnik do `url` z wartościami pól wstawionymi w miejsca `{pole}`. Wzorzec to tekst dosłowny
/// z polami (`{liczba}`, `{slowo}`) – nie wyrażenie regularne, więc dopasowanie zawsze trwa krótko.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Link {
    pub pattern: String,
    pub url: String,
}

impl Link {
    /// Opis dla instalatora i menedżera: „#{liczba} → https://…”.
    pub fn label(&self) -> String {
        format!("{} → {}", self.pattern, self.url)
    }
}

/// Część wzorca odnośnika: tekst dosłowny albo pole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkPart {
    Text(String),
    Field(String),
}

/// Dzieli wzorzec (albo adres) na tekst i pola `{nazwa}`; nieznane pole, niedomknięty nawias
/// albo pusty tekst – `None`.
pub fn link_parts(raw: &str) -> Option<Vec<LinkPart>> {
    let mut out = Vec::new();
    let mut rest = raw;
    while !rest.is_empty() {
        match rest.find(['{', '}']) {
            Some(0) => {
                let end = rest.find('}')?;
                let name = rest.get(1..end)?;
                if !LINK_FIELDS.contains(&name) {
                    return None;
                }
                out.push(LinkPart::Field(name.to_owned()));
                rest = &rest[end + 1..];
            }
            Some(i) if rest.as_bytes()[i] == b'{' => {
                out.push(LinkPart::Text(rest[..i].to_owned()));
                rest = &rest[i..];
            }
            Some(_) => return None,
            None => {
                out.push(LinkPart::Text(rest.to_owned()));
                rest = "";
            }
        }
    }
    Some(out)
}

/// Sprawdza wpis `plugin.links`: wzorzec bez odstępów z 1–3 różnymi polami, nie obok siebie,
/// z tekstem dosłownym; adres `https://` do hosta z `plugin.http`, z polami tylko ze wzorca.
fn content_link(raw: &RawLink, http: &[String]) -> Result<Link, Error> {
    let what = format!("plugin.links „{}”", clean_text(&raw.pattern, 40, false));
    let bad_char = |c: char| c.is_whitespace() || c.is_control();
    if raw.pattern.is_empty()
        || raw.pattern.chars().count() > MAX_LINK_PATTERN
        || raw.pattern.chars().any(bad_char)
    {
        return Err(bad(tr!(
            "{what}: wzorzec bez odstępów, do {max} znaków",
            what = what,
            max = MAX_LINK_PATTERN
        )));
    }
    let parts = link_parts(&raw.pattern).ok_or_else(|| {
        bad(tr!(
            "{what}: pola tylko {number} albo {word}, bez innych nawiasów klamrowych",
            what = what,
            number = "{liczba}",
            word = "{slowo}"
        ))
    })?;
    let fields: Vec<&str> = parts
        .iter()
        .filter_map(|p| match p {
            LinkPart::Field(f) => Some(f.as_str()),
            LinkPart::Text(_) => None,
        })
        .collect();
    let distinct: BTreeSet<&str> = fields.iter().copied().collect();
    if fields.is_empty() || fields.len() > MAX_LINK_FIELDS || distinct.len() != fields.len() {
        return Err(bad(tr!(
            "{what}: od 1 do {max} różnych pól",
            what = what,
            max = MAX_LINK_FIELDS
        )));
    }
    if parts
        .windows(2)
        .any(|w| matches!(w, [LinkPart::Field(_), LinkPart::Field(_)]))
        || !parts.iter().any(|p| matches!(p, LinkPart::Text(_)))
    {
        return Err(bad(tr!(
            "{what}: pola rozdzielone tekstem, wzorzec z tekstem dosłownym (np. „#{number}”)",
            what = what,
            number = "{liczba}"
        )));
    }
    let url = raw.url.trim();
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| bad(tr!("{what}: adres tylko https://", what = what)))?;
    if url.chars().count() > MAX_LINK_URL
        || url
            .chars()
            .any(|c| bad_char(c) || matches!(c, '"' | '\'' | '<' | '>' | '\\' | '`'))
    {
        return Err(bad(tr!(
            "{what}: zły adres (do {max} znaków)",
            what = what,
            max = MAX_LINK_URL
        )));
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty()
        || host.contains(['@', ':', '{', '}'])
        || !http.iter().any(|h| host_matches(h, host))
    {
        return Err(bad(tr!(
            "{what}: host adresu musi być na liście „plugin.http”",
            what = what
        )));
    }
    let url_parts = link_parts(url)
        .ok_or_else(|| bad(tr!("{what}: zły adres – nieznane pole", what = what)))?;
    if url_parts
        .iter()
        .any(|p| matches!(p, LinkPart::Field(f) if !distinct.contains(f.as_str())))
    {
        return Err(bad(tr!(
            "{what}: pole adresu, którego nie ma we wzorcu",
            what = what
        )));
    }
    Ok(Link {
        pattern: raw.pattern.clone(),
        url: url.to_owned(),
    })
}

/// Host pasuje do wzorca z opisu: dokładny albo `*.domena` (poddomeny, nie sama domena).
pub fn host_matches(pattern: &str, host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    match pattern.strip_prefix("*.") {
        Some(d) => {
            host.len() > d.len() + 1
                && host.ends_with(d)
                && host[..host.len() - d.len()].ends_with('.')
        }
        None => host == pattern,
    }
}

impl Plugin {
    /// Czy klient HTTP wtyczki może pobrać z tego hosta.
    pub fn http_allowed(&self, host: &str) -> bool {
        self.permissions.contains(&Permission::Http)
            && self.http.iter().any(|p| host_matches(p, host))
    }

    /// Pole ustawień o identyfikatorze.
    pub fn field(&self, id: &str) -> Option<&Field> {
        self.settings.iter().find(|f| f.id == id)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLogin {
    label: String,
    #[serde(default)]
    digits: bool,
    #[serde(default)]
    max: Option<usize>,
    #[serde(default)]
    email: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTarget {
    host: String,
    port: u16,
    #[serde(default)]
    plain: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProtocol {
    name: String,
    domain: String,
    login: RawLogin,
    #[serde(default)]
    network: Vec<RawTarget>,
    #[serde(default)]
    icons: BTreeMap<String, String>,
    #[serde(default)]
    links: BTreeMap<String, String>,
    #[serde(default)]
    invisible: bool,
    #[serde(default)]
    directory: bool,
    #[serde(default)]
    limits: Option<RawLimits>,
    #[serde(default)]
    features: Vec<String>,
    #[serde(default)]
    uri: Option<String>,
    #[serde(default)]
    copy: Option<String>,
    #[serde(default)]
    states: Vec<String>,
    #[serde(default)]
    menu: Vec<String>,
    #[serde(default)]
    lan: Vec<u16>,
    #[serde(default)]
    conversation: Vec<String>,
    #[serde(default)]
    suggest: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLimits {
    #[serde(default)]
    message: Option<usize>,
    #[serde(default)]
    description: Option<usize>,
}

/// Limity wysyłki (`send_limits` na najwyższym poziomie opisu, od 0.9.12) – poza `plugin.protocol`,
/// bo starszy program odrzuca nieznane pola w `protocol`, a nieznane części opisu pomija: ten sam
/// dodatek działa wtedy także ze starszym programem (z limitami programu).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSendLimits {
    #[serde(default)]
    image: Option<u64>,
    #[serde(default)]
    file: Option<u64>,
}

/// `opens` z opisu dodatku (od 0.9.20): polecenie → widok, który program pokazuje od razu po kliknięciu.
fn opens(v: &serde_json::Value, api: u32, commands: &mut [Command]) -> Result<(), Error> {
    let map: BTreeMap<String, Opens> =
        serde_json::from_value(v.clone()).map_err(|e| bad(format!("opens: {e}")))?;
    if api < 3 {
        return Err(bad(tr!("„opens” wymaga API w wersji 3")));
    }
    for (command, target) in map {
        let what = clean_text(&command, 40, false);
        let c = commands
            .iter_mut()
            .find(|c| c.id == command)
            .ok_or_else(|| bad(tr!("opens: nie ma polecenia „{command}”", command = what)))?;
        c.opens = Some(opened_view(target, &what)?);
    }
    Ok(())
}

/// Widok otwierany przez polecenie `what` – sprawdzony identyfikator.
fn opened_view(target: Opens, what: &str) -> Result<Opens, Error> {
    let view = target.view.as_bytes();
    let ok = (1..=32).contains(&view.len())
        && view
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'));
    if ok {
        Ok(target)
    } else {
        Err(bad(tr!(
            "opens: „{view}” – zły identyfikator widoku",
            view = what
        )))
    }
}

/// Polecenie menu przestrzeni (`space_commands`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSpaceCommand {
    id: String,
    label: String,
    #[serde(default)]
    icon: Option<String>,
    /// Jak `opens` innych poleceń; tu w opisie polecenia, bo starszy program odrzuca `opens` z poleceniem,
    /// którego nie zna.
    #[serde(default)]
    opens: Option<Opens>,
}

/// Dokłada polecenia z `space_commands` (od 0.9.24) do poleceń wtyczki; `icon` – czy ikona istnieje.
fn space_commands(
    v: &serde_json::Value,
    icon: impl Fn(&str) -> bool,
    commands: &mut Vec<Command>,
) -> Result<(), Error> {
    let list: Vec<RawSpaceCommand> =
        serde_json::from_value(v.clone()).map_err(|e| bad(format!("space_commands: {e}")))?;
    if list.len() > MAX_SPACE_COMMANDS {
        return Err(bad(tr!(
            "space_commands: najwięcej {max} poleceń",
            max = MAX_SPACE_COMMANDS
        )));
    }
    for c in list {
        if !is_valid_id(&c.id) || commands.iter().any(|x| x.id == c.id) {
            return Err(bad(tr!(
                "polecenie „{id}”: zły albo powtórzony identyfikator",
                id = clean_text(&c.id, 40, false)
            )));
        }
        let what = tr!("polecenie „{id}”", id = c.id);
        if let Some(i) = c.icon.as_deref().filter(|i| !icon(i)) {
            return Err(bad(tr!(
                "{what}: ikona „{icon}” nie występuje w „plugin.icons” ani w zestawie programu",
                what = what,
                icon = clean_text(i, 40, false)
            )));
        }
        commands.push(Command {
            label: label(&c.label, &what)?,
            id: c.id,
            place: Place::Space,
            icon: c.icon,
            group: None,
            opens: c.opens.map(|o| opened_view(o, &what)).transpose()?,
            roles: Vec::new(),
        });
    }
    Ok(())
}

/// Sprawdza `voice` z opisu dodatku (od 0.9.22).
fn voice(v: &serde_json::Value) -> Result<Voice, Error> {
    let l: Voice = serde_json::from_value(v.clone()).map_err(|e| bad(format!("voice: {e}")))?;
    let repeated = (l.formats.iter().enumerate()).any(|(i, f)| l.formats[..i].contains(f));
    if l.formats.is_empty() || repeated {
        return Err(bad(tr!(
            "voice.formats: co najmniej jeden format, bez powtórzeń"
        )));
    }
    if (l.max_seconds).is_some_and(|n| !(1..=MAX_VOICE_SECONDS).contains(&n)) {
        return Err(bad(tr!(
            "voice.max_seconds: od 1 do {max}",
            max = MAX_VOICE_SECONDS
        )));
    }
    if (l.max_bytes).is_some_and(|n| !(MIN_LIMIT_FILE..=MAX_LIMIT_FILE).contains(&n)) {
        return Err(bad(tr!(
            "voice.max_bytes: od {min} do {max} bajtów",
            min = MIN_LIMIT_FILE,
            max = MAX_LIMIT_FILE
        )));
    }
    Ok(l)
}

/// Sprawdza `impexp` z opisu dodatku (od 0.9.22): wskazane polecenia istnieją i nie wymagają kontaktu.
fn impexp(v: &serde_json::Value, commands: &[Command]) -> Result<ImpExp, Error> {
    let l: ImpExp = serde_json::from_value(v.clone()).map_err(|e| bad(format!("impexp: {e}")))?;
    for id in l.import.iter().chain(&l.export) {
        if !commands
            .iter()
            .any(|c| c.id == *id && c.place == Place::Settings)
        {
            let what = clean_text(id, 40, false);
            return Err(bad(tr!(
                "impexp: nie ma polecenia „{command}” miejsca „settings”",
                command = what
            )));
        }
    }
    Ok(l)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAccount {
    windows: Vec<String>,
}

/// Sprawdza `account` z opisu dodatku (od 0.9.30): znane okna, co najmniej jedno, bez powtórzeń.
fn account_windows(v: &serde_json::Value) -> Result<Vec<String>, Error> {
    let l: RawAccount =
        serde_json::from_value(v.clone()).map_err(|e| bad(format!("account: {e}")))?;
    let repeated = (l.windows.iter().enumerate()).any(|(i, w)| l.windows[..i].contains(w));
    let known = (l.windows.iter()).all(|w| ACCOUNT_WINDOWS.contains(&w.as_str()));
    if l.windows.is_empty() || repeated || !known {
        return Err(bad(tr!(
            "account.windows: co najmniej jedno z {list}, bez powtórzeń",
            list = ACCOUNT_WINDOWS.join(", ")
        )));
    }
    Ok(l.windows)
}

/// Lista nazw z opisu: co najmniej jedna, tylko z `known`, bez powtórzeń.
fn names(v: &serde_json::Value, what: &str, known: &[&str]) -> Result<Vec<String>, Error> {
    let l: Vec<String> =
        serde_json::from_value(v.clone()).map_err(|e| bad(format!("{what}: {e}")))?;
    let repeated = (l.iter().enumerate()).any(|(i, w)| l[..i].contains(w));
    if l.is_empty() || repeated || !l.iter().all(|w| known.contains(&w.as_str())) {
        return Err(bad(tr!(
            "{what}: co najmniej jedno z {list}, bez powtórzeń",
            what = what,
            list = known.join(", ")
        )));
    }
    Ok(l)
}

/// `command_roles` z opisu dodatku (od 0.9.34): polecenie → role, przy których je widać. Tylko polecenia
/// konferencji, więc miejsca z rozmową.
fn command_roles(v: &serde_json::Value, commands: &mut [Command]) -> Result<(), Error> {
    let map: BTreeMap<String, serde_json::Value> =
        serde_json::from_value(v.clone()).map_err(|e| bad(format!("command_roles: {e}")))?;
    for (id, roles) in &map {
        let what = format!("command_roles.{id}");
        let c = commands
            .iter_mut()
            .find(|c| c.id == *id)
            .ok_or_else(|| bad(tr!("{what}: nie ma takiego polecenia", what = what)))?;
        if !matches!(c.place, Place::Participant | Place::Message | Place::Chat) {
            return Err(bad(tr!(
                "{what}: tylko polecenie miejsca participant, message albo chat",
                what = what
            )));
        }
        c.roles = names(roles, &what, ROLES)?;
    }
    Ok(())
}

/// Sprawdza `send_limits` z opisu dodatku: (obrazek, plik) w bajtach.
fn send_limits(v: &serde_json::Value) -> Result<(Option<u64>, Option<u64>), Error> {
    let l: RawSendLimits =
        serde_json::from_value(v.clone()).map_err(|e| bad(format!("send_limits: {e}")))?;
    if l.image
        .is_some_and(|n| !(MIN_LIMIT_IMAGE..=MAX_LIMIT_IMAGE).contains(&n))
    {
        return Err(bad(tr!(
            "send_limits.image: od {min} do {max} bajtów",
            min = MIN_LIMIT_IMAGE,
            max = MAX_LIMIT_IMAGE
        )));
    }
    if l.file
        .is_some_and(|n| !(MIN_LIMIT_FILE..=MAX_LIMIT_FILE).contains(&n))
    {
        return Err(bad(tr!(
            "send_limits.file: od {min} do {max} bajtów",
            min = MIN_LIMIT_FILE,
            max = MAX_LIMIT_FILE
        )));
    }
    Ok((l.image, l.file))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPlugin {
    api: u32,
    #[serde(default)]
    script: Option<String>,
    #[serde(default)]
    module: Option<String>,
    #[serde(default)]
    protocol: Option<RawProtocol>,
    #[serde(default)]
    permissions: Vec<String>,
    #[serde(default)]
    commands: Vec<RawCommand>,
    #[serde(default)]
    settings: Vec<RawField>,
    #[serde(default)]
    http: Vec<RawHttp>,
    #[serde(default)]
    headers: Vec<String>,
    #[serde(default)]
    icons: BTreeMap<String, String>,
    #[serde(default)]
    links: Vec<RawLink>,
    #[serde(default)]
    xmpp: Option<RawXmpp>,
    #[serde(default)]
    upload: Option<RawUpload>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawUpload {
    label: String,
    #[serde(default)]
    description: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawXmpp {
    namespaces: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLink {
    pattern: String,
    url: String,
}

/// Wpis `plugin.http`: sam host albo host z `plain` (także `http://`).
#[derive(Deserialize)]
#[serde(untagged)]
enum RawHttp {
    Host(String),
    Entry(RawHttpEntry),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHttpEntry {
    host: String,
    #[serde(default)]
    plain: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCommand {
    id: String,
    label: String,
    place: Place,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    group: Option<String>,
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
    #[serde(default)]
    group: Option<String>,
    #[serde(default)]
    help: Option<String>,
}

/// Najdłuższy opis pola ustawień (`help`).
pub const MAX_HELP: usize = 300;

fn bad(m: impl Into<String>) -> Error {
    Error::Package(m.into())
}

fn label(raw: &str, what: &str) -> Result<String, Error> {
    let l = clean_text(raw, 64, false);
    if l.is_empty() {
        return Err(bad(tr!("{what}: brak nazwy", what = what)));
    }
    Ok(l)
}

fn field(raw: RawField) -> Result<Field, Error> {
    if !is_valid_id(&raw.id) {
        return Err(bad(tr!(
            "pole ustawień „{id}”: zły identyfikator",
            id = raw.id
        )));
    }
    let label = label(&raw.label, &tr!("pole ustawień „{id}”", id = raw.id))?;
    let (min, max) = match raw.kind {
        FieldType::Bool => (None, None),
        FieldType::Text => {
            let max = raw.max.unwrap_or(200);
            if !(1..=MAX_TEXT_VALUE as i64).contains(&max) || raw.min.is_some() {
                return Err(bad(tr!(
                    "pole „{id}”: długość tekstu 1–{max}, bez „min”",
                    id = raw.id,
                    max = MAX_TEXT_VALUE
                )));
            }
            (None, Some(max))
        }
        FieldType::Number => {
            let lo = raw.min.unwrap_or(0);
            let hi = raw.max.unwrap_or(1_000_000);
            let range = i64::from(i32::MIN)..=i64::from(i32::MAX);
            if lo > hi || !range.contains(&lo) || !range.contains(&hi) {
                return Err(bad(tr!("pole „{id}”: zły zakres liczby", id = raw.id)));
            }
            (Some(lo), Some(hi))
        }
    };
    let group = match &raw.group {
        Some(g) => Some(self::label(g, &tr!("pole „{id}”, „group”", id = raw.id))?),
        None => None,
    };
    let help = match &raw.help {
        Some(h) => {
            let h = clean_text(h, MAX_HELP, false);
            if h.is_empty() {
                return Err(bad(tr!("pole „{id}”: pusty opis „help”", id = raw.id)));
            }
            Some(h)
        }
        None => None,
    };
    let mut f = Field {
        id: raw.id,
        label,
        kind: raw.kind,
        default: Value::Null,
        min,
        max,
        group,
        help,
    };
    let default = raw.default.unwrap_or(match f.kind {
        FieldType::Bool => Value::Bool(false),
        FieldType::Text => Value::String(String::new()),
        FieldType::Number => Value::from(f.min.unwrap_or(0)),
    });
    f.default = f.check(&default).ok_or_else(|| {
        bad(tr!(
            "pole „{id}”: wartość domyślna nie pasuje do pola",
            id = f.id
        ))
    })?;
    Ok(f)
}

/// Sprawdza opis wtyczki i wczytuje jej skrypt (UTF-8, do [`MAX_SCRIPT`]).
pub(crate) fn load(m: &Manifest, files: &dyn Files) -> Result<(Plugin, String), Error> {
    let section = m
        .section("plugin")
        .ok_or_else(|| bad(tr!("brak części „plugin” w opisie")))?;
    let raw: RawPlugin =
        serde_json::from_value(section.clone()).map_err(|e| bad(format!("plugin: {e}")))?;
    if !(MIN_API..=API).contains(&raw.api) {
        return Err(bad(tr!(
            "wtyczka wymaga API w wersji {version}, program zna wersje {min}–{max}",
            version = raw.api,
            min = MIN_API,
            max = API
        )));
    }
    let wasm = match (&raw.script, &raw.module) {
        (Some(_), None) => false,
        (None, Some(_)) => true,
        _ => {
            return Err(bad(tr!(
                "wtyczka ma albo skrypt „script” (.js), albo moduł „module” (.wasm)"
            )));
        }
    };
    let script = match &raw.script {
        Some(s) => clean_path(s)
            .filter(|p| p.to_ascii_lowercase().ends_with(".js"))
            .ok_or_else(|| bad(tr!("skrypt wtyczki musi być plikiem .js w paczce")))?,
        None => String::new(),
    };
    let module = match &raw.module {
        Some(m) => Some(
            clean_path(m)
                .filter(|p| p.to_ascii_lowercase().ends_with(".wasm"))
                .ok_or_else(|| bad(tr!("moduł wtyczki musi być plikiem .wasm w paczce")))?,
        ),
        None => None,
    };
    let mut protocol = match (wasm, raw.protocol) {
        (true, Some(p)) => Some(Protocol {
            api: raw.api,
            ..protocol(p)?
        }),
        (true, None) => return Err(bad(tr!("wtyczka WASM musi opisać sieć („protocol”)"))),
        (false, Some(_)) => return Err(bad(tr!("„protocol” – tylko dla wtyczki WASM („module”)"))),
        (false, None) => None,
    };
    if let Some(v) = m.section("send_limits") {
        let (image, file) = send_limits(v)?;
        match protocol.as_mut() {
            Some(p) if raw.api >= 3 => {
                p.limits.image = image;
                p.limits.file = file;
            }
            _ => {
                return Err(bad(tr!(
                    "send_limits – tylko dla wtyczki protokołowej API w wersji 3"
                )));
            }
        }
    }
    if let Some(v) = m.section("voice") {
        match protocol.as_mut() {
            Some(p) if p.has("files") => p.voice = Some(voice(v)?),
            _ => return Err(bad(tr!("voice – tylko dla sieci z funkcją „files”"))),
        }
    }
    if let Some(v) = m.section("group_calls") {
        match protocol.as_mut() {
            Some(p) if raw.api >= 3 && p.has("calls") && p.has("rooms") => {
                p.group_calls = group_calls(v)?;
            }
            _ => {
                return Err(bad(tr!(
                    "group_calls – tylko dla sieci z funkcjami „calls” i „rooms”"
                )));
            }
        }
    }
    if let Some(v) = m.section("account") {
        match protocol.as_mut() {
            Some(p) if raw.api >= 3 => p.account_windows = account_windows(v)?,
            _ => {
                return Err(bad(tr!(
                    "account – tylko dla wtyczki protokołowej API w wersji 3"
                )));
            }
        }
    }
    if let Some(v) = m.section("chat_state") {
        match protocol.as_mut() {
            Some(p) if raw.api >= 3 => p.chat_state = names(v, "chat_state", CHAT_STATES)?,
            _ => {
                return Err(bad(tr!(
                    "chat_state – tylko dla wtyczki protokołowej API w wersji 3"
                )));
            }
        }
    }
    if let Some(v) = m.section("password") {
        match (protocol.as_mut(), v.as_str()) {
            (Some(p), Some("optional")) if raw.api >= 3 => p.password = PasswordUse::Optional,
            (Some(p), Some("none")) if raw.api >= 3 => p.password = PasswordUse::None,
            (Some(_), _) if raw.api >= 3 => {
                return Err(bad(tr!("password: „optional” albo „none”")));
            }
            _ => {
                return Err(bad(tr!(
                    "password – tylko dla wtyczki protokołowej API w wersji 3"
                )));
            }
        }
    }
    let location = m.section("location").map(location).transpose()?;
    if location.is_some() && raw.api < 3 {
        return Err(bad(tr!("location wymaga API w wersji 3")));
    }
    let mut permissions = Vec::new();
    for p in &raw.permissions {
        let perm = Permission::ALL
            .into_iter()
            .find(|x| x.id() == p)
            .ok_or_else(|| bad(tr!("nieznane uprawnienie „{permission}”", permission = p)))?;
        if perm.since() > raw.api {
            return Err(bad(tr!(
                "uprawnienie „{permission}” wymaga API w wersji {needed} (opis podaje {given})",
                permission = p,
                needed = perm.since(),
                given = raw.api
            )));
        }
        if !permissions.contains(&perm) {
            permissions.push(perm);
        }
    }
    permissions.sort();
    if protocol.is_some() && !(MIN_API..=PROTOCOL_API).contains(&raw.api) {
        return Err(bad(tr!(
            "wtyczka protokołowa (WASM) używa API w wersji {min}–{max}",
            min = MIN_API,
            max = PROTOCOL_API
        )));
    }
    if raw.http.len() > MAX_HTTP_HOSTS {
        return Err(bad(tr!(
            "http: najwięcej {max} hostów",
            max = MAX_HTTP_HOSTS
        )));
    }
    let mut http = Vec::new();
    let mut http_plain = Vec::new();
    for entry in &raw.http {
        let (h, plain) = match entry {
            RawHttp::Host(h) => (h, false),
            RawHttp::Entry(e) => (&e.host, e.plain),
        };
        let host = dns_pattern(h).ok_or_else(|| {
            bad(tr!(
                "http: zły host „{host}” (nazwa domeny albo *.domena, bez adresów IP i portu)",
                host = h
            ))
        })?;
        if plain {
            if protocol.is_none() {
                return Err(bad(tr!(
                    "http: „plain” (pobieranie bez szyfrowania) – tylko wtyczki protokołowe; host „{host}”",
                    host = h
                )));
            }
            if !http_plain.contains(&host) {
                http_plain.push(host.clone());
            }
        }
        if !http.contains(&host) {
            http.push(host);
        }
    }
    // Sekcja `http` na najwyższym poziomie opisu: starszy program jej nie czyta, więc paczka
    // instaluje się w nim z limitem 1 MiB.
    let http_max = match m.section("http").and_then(|h| h.get("max_response")) {
        None => None,
        Some(_) if protocol.is_none() || raw.api < 3 => {
            return Err(bad(tr!(
                "http.max_response: tylko wtyczki protokołowe API w wersji 3"
            )));
        }
        Some(v) => Some(
            v.as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .filter(|n| (1..=MAX_HTTP_RESPONSE).contains(n))
                .ok_or_else(|| {
                    bad(tr!(
                        "http.max_response: od 1 do {max}",
                        max = MAX_HTTP_RESPONSE
                    ))
                })?,
        ),
    };
    let mut headers = Vec::new();
    if !raw.headers.is_empty() {
        if protocol.is_none() || raw.api < 3 {
            return Err(bad(tr!(
                "headers: tylko wtyczki protokołowe API w wersji 3"
            )));
        }
        if raw.headers.len() > MAX_PLUGIN_HEADERS {
            return Err(bad(tr!(
                "headers: najwięcej {max} nagłówków",
                max = MAX_PLUGIN_HEADERS
            )));
        }
        for h in &raw.headers {
            let name = declared_header(h).ok_or_else(|| {
                bad(tr!(
                    "headers: niedozwolona nazwa nagłówka „{name}”",
                    name = clean_text(h, 64, false)
                ))
            })?;
            if !headers.contains(&name) {
                headers.push(name);
            }
        }
    }
    if http.is_empty() != !permissions.contains(&Permission::Http) {
        return Err(bad(tr!(
            "uprawnienie „http” i lista hostów „http” muszą występować razem"
        )));
    }
    if let Some(p) = &protocol {
        if raw.api < 2 && permissions.iter().any(|x| *x != Permission::Network) {
            return Err(bad(tr!(
                "wtyczka protokołowa API 1 może prosić tylko o uprawnienie „network”"
            )));
        }
        // API 3 (od 0.9.3) – także wpisy w widoku „Powiadomienia”.
        if let Some(x) = permissions.iter().find(|x| {
            !(PROTOCOL_PERMISSIONS.contains(x) || (raw.api >= 3 && **x == Permission::News))
        }) {
            return Err(bad(tr!(
                "wtyczka protokołowa nie może prosić o uprawnienie „{permission}”",
                permission = x.id()
            )));
        }
        if p.invisible && raw.api < 2 {
            return Err(bad(tr!("protocol.invisible wymaga API w wersji 2")));
        }
        if p.directory && raw.api < 2 {
            return Err(bad(tr!("protocol.directory wymaga API w wersji 2")));
        }
        if p.limits != ProtocolLimits::default() && raw.api < 3 {
            return Err(bad(tr!("protocol.limits wymaga API w wersji 3")));
        }
        if !p.features.is_empty() && raw.api < 3 {
            return Err(bad(tr!("protocol.features wymaga API w wersji 3")));
        }
        if (p.uri.is_some() || p.copy_login) && raw.api < 3 {
            return Err(bad(tr!(
                "protocol.uri i protocol.copy wymagają API w wersji 3"
            )));
        }
        if !p.lan.is_empty() && raw.api < 3 {
            return Err(bad(tr!("protocol.lan wymaga API w wersji 3")));
        }
        if !p.suggest.is_empty() && raw.api < 3 {
            return Err(bad(tr!("protocol.suggest wymaga API w wersji 3")));
        }
        if !p.lan.is_empty() && !permissions.contains(&Permission::Network) {
            return Err(bad(tr!("protocol.lan wymaga uprawnienia „network”")));
        }
        if (!p.states.is_empty() || !p.menu.is_empty()) && raw.api < 3 {
            return Err(bad(tr!(
                "protocol.states i protocol.menu wymagają API w wersji 3"
            )));
        }
        if (p.network.is_empty() && p.lan.is_empty()) != !permissions.contains(&Permission::Network)
        {
            return Err(bad(tr!(
                "uprawnienie „network” i adresy „protocol.network” muszą występować razem"
            )));
        }
        if raw.api < 2 && !raw.commands.is_empty() {
            return Err(bad(tr!(
                "polecenia („commands”) wtyczki protokołowej wymagają API 2"
            )));
        }
    } else if permissions.contains(&Permission::Network) {
        return Err(bad(tr!(
            "uprawnienie „network” – tylko dla wtyczki protokołowej"
        )));
    }
    let max_commands = if raw.api >= 3 {
        MAX_COMMANDS_API3
    } else {
        MAX_COMMANDS
    };
    let on_page = raw
        .commands
        .iter()
        .filter(|c| raw.api >= 3 && c.place == Place::Settings)
        .count();
    if raw.commands.len() - on_page > max_commands {
        return Err(bad(tr!("najwięcej {max} poleceń", max = max_commands)));
    }
    if on_page > MAX_SETTINGS_COMMANDS {
        return Err(bad(tr!(
            "najwięcej {max} działań na stronie wtyczki („settings”)",
            max = MAX_SETTINGS_COMMANDS
        )));
    }
    let mut commands: Vec<Command> = Vec::new();
    for c in raw.commands {
        if !is_valid_id(&c.id) || commands.iter().any(|x| x.id == c.id) {
            return Err(bad(tr!(
                "polecenie „{id}”: zły albo powtórzony identyfikator",
                id = c.id
            )));
        }
        let what = tr!("polecenie „{id}”", id = c.id);
        let api3 = matches!(
            c.place,
            Place::Contacts | Place::Text | Place::Settings | Place::Message | Place::Participant
        ) || c.icon.is_some()
            || c.group.is_some();
        if api3 && raw.api < 3 {
            return Err(bad(tr!(
                "{what}: miejsca „contacts”, „text”, „settings”, „message” i „participant”, „icon” i „group” wymagają API w wersji 3",
                what = what
            )));
        }
        if protocol.is_some() && matches!(c.place, Place::Contacts | Place::Text) {
            return Err(bad(tr!(
                "{what}: miejsca „contacts” i „text” – tylko wtyczki JS",
                what = what
            )));
        }
        if protocol.is_none() && matches!(c.place, Place::Message | Place::Participant) {
            return Err(bad(tr!(
                "{what}: miejsca „message” i „participant” – tylko wtyczki sieci",
                what = what
            )));
        }
        // Ikona z paczki (`plugin.icons`) albo – od 0.9.6 – z zestawu programu (nazwa z kontraktu
        // skórek, np. `contact-add`): w barwach skórki, jak ikony menu programu.
        if let Some(i) = c.icon.as_ref().filter(|i| {
            !raw.icons.contains_key(*i) && !crate::icons::builtin().iter().any(|b| b.name == **i)
        }) {
            return Err(bad(tr!(
                "{what}: ikona „{icon}” nie występuje w „plugin.icons” ani w zestawie programu",
                what = what,
                icon = clean_text(i, 40, false)
            )));
        }
        let group = match &c.group {
            Some(g) => Some(label(g, &tr!("{what}, „group”", what = what))?),
            None => None,
        };
        commands.push(Command {
            label: label(&c.label, &what)?,
            id: c.id,
            place: c.place,
            icon: c.icon,
            group,
            opens: None,
            roles: Vec::new(),
        });
    }
    // `opens` (od 0.9.20) – poza `plugin`, żeby starszy program dodatek nadal przyjął (nieznane sekcje
    // pomija, a nieznane pole polecenia byłoby błędem).
    // Kontrakt okien i wygląd domyślny (od 0.9.20) – błąd odrzuca paczkę; używa ich `Library::plugin_ui`.
    if crate::plugin_ui::load(m, files)?.is_some() && raw.api < 3 {
        return Err(bad(tr!("„ui” wymaga API w wersji 3")));
    }
    if let Some(v) = m.section("space_commands") {
        let tree = |p: &Protocol| p.features.iter().any(|f| f == "channels");
        if raw.api < 3 || !protocol.as_ref().is_some_and(tree) {
            return Err(bad(tr!(
                "space_commands – tylko dla wtyczki sieci z funkcją „channels”"
            )));
        }
        let icon = |i: &str| {
            raw.icons.contains_key(i) || crate::icons::builtin().iter().any(|b| b.name == i)
        };
        space_commands(v, icon, &mut commands)?;
    }
    if let Some(v) = m.section("command_roles") {
        if !protocol.as_ref().is_some_and(|p| p.has("rooms")) {
            return Err(bad(tr!(
                "command_roles – tylko dla wtyczki sieci z funkcją „rooms”"
            )));
        }
        command_roles(v, &mut commands)?;
    }
    if let Some(v) = m.section("opens") {
        opens(v, raw.api, &mut commands)?;
        if protocol.is_none() && !permissions.contains(&Permission::UiWindows) {
            return Err(bad(tr!("„opens” wymaga uprawnienia „ui.windows”")));
        }
    }
    if let Some(v) = m.section("impexp") {
        match protocol.as_mut() {
            Some(p) if raw.api >= 3 => p.impexp = impexp(v, &commands)?,
            _ => {
                return Err(bad(tr!(
                    "impexp – tylko dla wtyczki protokołowej API w wersji 3"
                )));
            }
        }
    }
    if raw.settings.len() > MAX_FIELDS {
        return Err(bad(tr!("najwięcej {max} pól ustawień", max = MAX_FIELDS)));
    }
    let mut settings: Vec<Field> = Vec::new();
    for f in raw.settings {
        let f = field(f)?;
        if settings.iter().any(|x| x.id == f.id) {
            return Err(bad(tr!("pole ustawień „{id}” powtórzone", id = f.id)));
        }
        if (f.group.is_some() || f.help.is_some()) && raw.api < 3 {
            return Err(bad(tr!(
                "pole „{id}”: „group” i „help” wymagają API w wersji 3",
                id = f.id
            )));
        }
        settings.push(f);
    }
    // `protocol.menu` – tylko pola ustawień tak/nie tej wtyczki.
    if let Some(m) = protocol.as_ref().map(|p| &p.menu) {
        for id in m {
            if !settings
                .iter()
                .any(|f| f.id == *id && f.kind == FieldType::Bool)
            {
                return Err(bad(tr!(
                    "protocol.menu: „{id}” nie jest polem ustawień typu „bool”",
                    id = clean_text(id, 40, false)
                )));
            }
        }
    }
    if !raw.icons.is_empty() && raw.api < 3 {
        return Err(bad(tr!("plugin.icons wymaga API w wersji 3")));
    }
    if raw.icons.len() > MAX_PLUGIN_ICONS {
        return Err(bad(tr!(
            "najwięcej {max} ikon wtyczki",
            max = MAX_PLUGIN_ICONS
        )));
    }
    let mut icons = BTreeMap::new();
    for (name, path) in raw.icons {
        if !is_valid_id(&name) {
            return Err(bad(tr!(
                "plugin.icons: zła nazwa ikony „{name}”",
                name = clean_text(&name, 40, false)
            )));
        }
        let path = clean_path(&path)
            .filter(|p| p.ends_with(".svg") || p.ends_with(".png"))
            .ok_or_else(|| {
                bad(tr!(
                    "plugin.icons.{name}: plik .svg albo .png w paczce",
                    name = name
                ))
            })?;
        icons.insert(name, path);
    }
    if !raw.links.is_empty() && raw.api < 3 {
        return Err(bad(tr!("plugin.links wymaga API w wersji 3")));
    }
    if !raw.links.is_empty() && protocol.is_some() {
        return Err(bad(tr!("plugin.links – tylko wtyczki JS")));
    }
    if raw.links.len() > MAX_LINKS {
        return Err(bad(tr!(
            "najwięcej {max} odnośników („plugin.links”)",
            max = MAX_LINKS
        )));
    }
    let mut links: Vec<Link> = Vec::new();
    for l in &raw.links {
        let l = content_link(l, &http)?;
        if links.iter().any(|x| x.pattern == l.pattern) {
            return Err(bad(tr!(
                "plugin.links: powtórzony wzorzec „{pattern}”",
                pattern = l.pattern
            )));
        }
        links.push(l);
    }
    let xmpp = raw.xmpp.map(|x| x.namespaces).unwrap_or_default();
    if !xmpp.is_empty() && raw.api < 3 {
        return Err(bad(tr!("plugin.xmpp wymaga API w wersji 3")));
    }
    if !xmpp.is_empty() && protocol.is_some() {
        return Err(bad(tr!("plugin.xmpp – tylko wtyczki JS")));
    }
    if xmpp.len() > hejka_core::xmpp_ns::MAX_PLUGIN_NAMESPACES {
        return Err(bad(tr!(
            "najwięcej {max} przestrzeni nazw („plugin.xmpp.namespaces”)",
            max = hejka_core::xmpp_ns::MAX_PLUGIN_NAMESPACES
        )));
    }
    for (i, ns) in xmpp.iter().enumerate() {
        hejka_core::xmpp_ns::check_plugin_namespace(ns).map_err(|e| {
            bad(format!(
                "plugin.xmpp.namespaces: {}",
                clean_text(&e, 300, false)
            ))
        })?;
        if xmpp[..i].contains(ns) {
            return Err(bad(tr!(
                "plugin.xmpp.namespaces: powtórzona przestrzeń nazw"
            )));
        }
    }
    if xmpp.is_empty() != !permissions.contains(&Permission::Xmpp) {
        return Err(bad(tr!(
            "uprawnienie „xmpp” i lista „xmpp.namespaces” muszą występować razem"
        )));
    }
    let upload = match raw.upload {
        None => None,
        Some(_) if raw.api < 3 => return Err(bad(tr!("plugin.upload wymaga API w wersji 3"))),
        Some(_) if protocol.is_some() => return Err(bad(tr!("plugin.upload – tylko wtyczki JS"))),
        Some(u) => {
            let label = clean_text(&u.label, MAX_UPLOAD_LABEL, false);
            if label.is_empty() {
                return Err(bad(tr!("plugin.upload: brak napisu („label”)")));
            }
            if http.is_empty() {
                return Err(bad(tr!(
                    "plugin.upload wymaga listy hostów „http” (pliki idą tylko na te hosty)"
                )));
            }
            let description = clean_text(
                u.description.as_deref().unwrap_or_default(),
                MAX_UPLOAD_DESCRIPTION,
                false,
            );
            Some(UploadForm { label, description })
        }
    };
    if upload.is_none() != !permissions.contains(&Permission::FilesUpload) {
        return Err(bad(tr!(
            "uprawnienie „files.upload” i pole „upload” muszą występować razem"
        )));
    }
    let plugin = Plugin {
        upload,
        location,
        xmpp,
        links,
        icons,
        api: raw.api,
        script: script.clone(),
        module,
        protocol,
        permissions,
        commands,
        settings,
        http,
        http_plain,
        http_max,
        headers,
    };
    if let Some(p) = &plugin.protocol {
        for path in p.icons.values() {
            icon(files, path)?;
        }
    }
    for path in plugin.icons.values() {
        icon(files, path)?;
    }
    if let Some(module) = &plugin.module {
        // Sam moduł wczytuje `load_module`; tu tylko sprawdzenie, że jest w paczce (rozmiar i nagłówek).
        if !files.starts_with(module, MAX_MODULE, WASM_MAGIC) {
            return Err(bad(tr!(
                "brak modułu {module}, nie jest WASM albo ma ponad {max} MiB",
                module = module,
                max = MAX_MODULE / (1024 * 1024)
            )));
        }
        return Ok((plugin, String::new()));
    }
    let bytes = files.read(&script, MAX_SCRIPT).ok_or_else(|| {
        bad(tr!(
            "brak skryptu {script} albo jest większy niż 512 KiB",
            script = script
        ))
    })?;
    let source = String::from_utf8(bytes)
        .map_err(|_| bad(tr!("skrypt {script} nie jest w UTF-8", script = script)))?;
    if source.contains('\0') {
        return Err(bad(tr!(
            "skrypt {script} zawiera znak NUL",
            script = script
        )));
    }
    Ok((plugin, source))
}

/// Wtyczka WASM: opis i bajty modułu.
pub(crate) fn load_module(m: &Manifest, files: &dyn Files) -> Result<(Plugin, Vec<u8>), Error> {
    let (p, _) = load(m, files)?;
    let module = p
        .module
        .clone()
        .ok_or_else(|| bad(tr!("to nie jest wtyczka WASM")))?;
    let bytes = files
        .read(&module, MAX_MODULE)
        .filter(|b| b.starts_with(WASM_MAGIC))
        .ok_or_else(|| bad(tr!("brak modułu {module}", module = module)))?;
    Ok((p, bytes))
}

/// Ikona stanu sieci z paczki: typ MIME i bajty (PNG albo SVG w UTF-8, do [`MAX_ICON`]).
fn icon(files: &dyn Files, path: &str) -> Result<(&'static str, Vec<u8>), Error> {
    let bytes = files
        .read(path, MAX_ICON)
        .ok_or_else(|| bad(tr!("brak ikony {path} albo ma ponad 64 KiB", path = path)))?;
    if path.ends_with(".png") && bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Ok(("image/png", bytes));
    }
    if path.ends_with(".svg") {
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| bad(tr!("ikona {path} nie jest w UTF-8", path = path)))?;
        if is_safe_svg(text) {
            return Ok(("image/svg+xml", bytes));
        }
    }
    Err(bad(tr!(
        "ikona {path}: tylko PNG albo SVG bez skryptów i odwołań do innych plików",
        path = path
    )))
}

/// SVG ikony dodatku (z jego paczki albo ze skórki). Trafia do okien tylko jako obrazek (adres `data:`)
/// – skrypty w nim się nie wykonują; mimo to plik ze skryptem albo odwołaniem na zewnątrz jest odrzucany.
pub(crate) fn is_safe_svg(text: &str) -> bool {
    // Przestrzenie nazw SVG to adresy, ale nic z nich nie jest pobierane.
    let lower = text
        .to_ascii_lowercase()
        .replace("http://www.w3.org/2000/svg", "")
        .replace("http://www.w3.org/1999/xlink", "");
    lower.contains("<svg")
        && ![
            "<script",
            "javascript:",
            "<foreignobject",
            "http:",
            "https:",
            "<!entity",
        ]
        .iter()
        .any(|x| lower.contains(x))
        && local_refs_only(&lower)
}

/// Wszystkie odwołania `href` w SVG wskazują na elementy tego samego pliku (`#id`).
fn local_refs_only(svg: &str) -> bool {
    svg.match_indices("href").all(|(i, _)| {
        let rest = svg[i + 4..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            return true; // słowo „href” poza atrybutem
        };
        let rest = rest.trim_start();
        let rest = rest.strip_prefix(['"', '\'']).unwrap_or(rest);
        rest.starts_with('#')
    })
}

/// Ikony stanów sieci wtyczki: stan → (typ MIME, bajty).
pub(crate) fn load_icons(
    m: &Manifest,
    files: &dyn Files,
) -> Result<BTreeMap<String, (&'static str, Vec<u8>)>, Error> {
    let (p, _) = load(m, files)?;
    let mut out = BTreeMap::new();
    if let Some(proto) = p.protocol {
        for (state, path) in proto.icons {
            out.insert(state, icon(files, &path)?);
        }
    }
    Ok(out)
}

/// Ikony wtyczki (`plugin.icons`): nazwa → (typ MIME, bajty).
pub(crate) fn load_own_icons(
    m: &Manifest,
    files: &dyn Files,
) -> Result<BTreeMap<String, (&'static str, Vec<u8>)>, Error> {
    let (p, _) = load(m, files)?;
    let mut out = BTreeMap::new();
    for (name, path) in p.icons {
        out.insert(name, icon(files, &path)?);
    }
    Ok(out)
}

/// Adres strony sieci: tylko `https://` z nazwą domeny, bez danych logowania i znaków,
/// które mogłyby wyjść poza adres.
fn link(raw: &str) -> Option<String> {
    let url = raw.trim();
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let labels: Vec<&str> = host.split('.').collect();
    let ok = url.len() <= MAX_LINK
        && labels.len() >= 2
        && labels.iter().all(|l| is_dns_label(l))
        && !labels
            .last()
            .is_some_and(|l| l.bytes().all(|b| b.is_ascii_digit()))
        && url.bytes().all(|b| {
            b.is_ascii_graphic() && !matches!(b, b'"' | b'\'' | b'<' | b'>' | b'\\' | b'`')
        });
    ok.then(|| url.to_owned())
}

fn is_dns_label(l: &str) -> bool {
    !l.is_empty()
        && l.len() <= 63
        && !l.starts_with('-')
        && !l.ends_with('-')
        && l.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Nazwa hosta z opisu: dokładna albo `*.domena` (co najmniej dwie etykiety po `*.`), małymi
/// literami, bez adresów IP i portu.
fn dns_pattern(raw: &str) -> Option<String> {
    let host = raw.trim().to_ascii_lowercase();
    let name = host.strip_prefix("*.").unwrap_or(&host);
    let labels: Vec<&str> = name.split('.').collect();
    let ok = host.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|l| is_dns_label(l))
        && !labels
            .last()
            .is_some_and(|l| l.bytes().all(|b| b.is_ascii_digit()));
    ok.then_some(host)
}

fn protocol(raw: RawProtocol) -> Result<Protocol, Error> {
    let name = clean_text(&raw.name, 32, false);
    if name.is_empty() {
        return Err(bad(tr!("protocol: brak nazwy sieci")));
    }
    if !is_dns_label(&raw.domain) || raw.domain.len() > 32 || raw.domain == "localhost" {
        return Err(bad(tr!(
            "protocol.domain: małe litery, cyfry i „-”, bez kropki, do 32 znaków (nie „localhost”)"
        )));
    }
    let max = raw.login.max.unwrap_or(64);
    if !(1..=64).contains(&max) {
        return Err(bad(tr!("protocol.login.max: od 1 do 64")));
    }
    let login = Login {
        label: label(&raw.login.label, "protocol.login")?,
        digits: raw.login.digits,
        max,
        email: raw.login.email && !raw.login.digits,
    };
    if raw.network.len() > MAX_NETWORK {
        return Err(bad(tr!(
            "protocol.network: najwięcej {max} adresów",
            max = MAX_NETWORK
        )));
    }
    let mut network = Vec::new();
    for t in raw.network {
        let host = match dns_pattern(&t.host) {
            Some(h) if t.port != 0 => h,
            _ => {
                return Err(bad(tr!(
                    "protocol.network: zły adres „{host}:{port}” (nazwa domeny, bez adresów IP)",
                    host = t.host,
                    port = t.port
                )));
            }
        };
        network.push(Target {
            host,
            port: t.port,
            plain: t.plain,
        });
    }
    let mut icons = BTreeMap::new();
    for (state, path) in raw.icons {
        if !ICON_STATES.contains(&state.as_str()) {
            return Err(bad(tr!(
                "protocol.icons: nieznany stan „{state}”",
                state = state
            )));
        }
        let path = clean_path(&path)
            .filter(|p| p.ends_with(".svg") || p.ends_with(".png"))
            .ok_or_else(|| {
                bad(tr!(
                    "protocol.icons.{state}: plik .svg albo .png w paczce",
                    state = state
                ))
            })?;
        icons.insert(state, path);
    }
    let mut links = BTreeMap::new();
    for (kind, url) in raw.links {
        if !LINK_KINDS.contains(&kind.as_str()) {
            return Err(bad(tr!(
                "protocol.links: nieznana strona „{kind}”",
                kind = kind
            )));
        }
        let url = link(&url).ok_or_else(|| {
            bad(tr!(
                "protocol.links.{kind}: adres https:// z nazwą domeny, do {max} znaków",
                kind = kind,
                max = MAX_LINK
            ))
        })?;
        links.insert(kind, url);
    }
    let limits = match raw.limits {
        None => ProtocolLimits::default(),
        Some(l) => {
            if l.message.is_some_and(|n| !(1..=65_536).contains(&n)) {
                return Err(bad(tr!("protocol.limits.message: od 1 do 65536 znaków")));
            }
            if l.description.is_some_and(|n| !(1..=1024).contains(&n)) {
                return Err(bad(tr!("protocol.limits.description: od 1 do 1024 znaków")));
            }
            ProtocolLimits {
                message: l.message,
                description: l.description,
                image: None,
                file: None,
            }
        }
    };
    let mut features: Vec<String> = Vec::new();
    for f in raw.features {
        if !PROTOCOL_FEATURES.contains(&f.as_str()) {
            return Err(bad(tr!(
                "protocol.features: nieznana funkcja „{feature}”",
                feature = f
            )));
        }
        if !features.contains(&f) {
            features.push(f);
        }
    }
    if features.iter().any(|f| f == "room-list") && !features.iter().any(|f| f == "rooms") {
        return Err(bad(tr!("protocol.features: „room-list” wymaga „rooms”")));
    }
    if features.iter().any(|f| f == "subject") && !features.iter().any(|f| f == "rooms") {
        return Err(bad(tr!("protocol.features: „subject” wymaga „rooms”")));
    }
    if features.iter().any(|f| f == "image-album") && !features.iter().any(|f| f == "images") {
        return Err(bad(tr!("protocol.features: „image-album” wymaga „images”")));
    }
    if features.iter().any(|f| f == "channels") && !features.iter().any(|f| f == "room-list") {
        return Err(bad(tr!("protocol.features: „channels” wymaga „room-list”")));
    }
    let mut conversation: Vec<String> = Vec::new();
    for c in raw.conversation {
        if !CONVERSATION_CAPS.contains(&c.as_str()) || conversation.contains(&c) {
            return Err(bad(tr!(
                "protocol.conversation: nieznana albo powtórzona zdolność „{capability}”",
                capability = clean_text(&c, 40, false)
            )));
        }
        conversation.push(c);
    }
    if !conversation.is_empty() && !features.iter().any(|f| f == "channels") {
        return Err(bad(tr!("protocol.conversation: wymaga funkcji „channels”")));
    }
    let mut suggest: Vec<String> = Vec::new();
    for t in raw.suggest {
        if !SUGGEST_TRIGGERS.contains(&t.as_str()) || suggest.contains(&t) {
            return Err(bad(tr!(
                "protocol.suggest: znak spoza {allowed} albo powtórzony „{sign}”",
                allowed = SUGGEST_TRIGGERS.join(" "),
                sign = clean_text(&t, 8, false)
            )));
        }
        suggest.push(t);
    }
    let uri = match raw.uri {
        None => None,
        Some(u) => {
            let ok = (2..=32).contains(&u.len())
                && u.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
                && u.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.')
                })
                && !RESERVED_SCHEMES.contains(&u.as_str());
            if !ok {
                return Err(bad(tr!(
                    "protocol.uri: schemat adresów – małe litery, cyfry, + - . (2–32 znaki, nie xmpp, http…)"
                )));
            }
            Some(u)
        }
    };
    let copy_login = match raw.copy.as_deref() {
        None | Some("address") => false,
        Some("login") => true,
        Some(_) => return Err(bad(tr!("protocol.copy: „address” albo „login”"))),
    };
    let mut states: Vec<String> = Vec::new();
    for st in raw.states {
        if !NETWORK_STATES.contains(&st.as_str()) || states.contains(&st) {
            return Err(bad(tr!(
                "protocol.states: nieznany albo powtórzony stan „{state}”",
                state = clean_text(&st, 40, false)
            )));
        }
        if st == "invisible" && !raw.invisible {
            return Err(bad(tr!(
                "protocol.states: „invisible” wymaga protocol.invisible"
            )));
        }
        states.push(st);
    }
    if !states.is_empty() && !states.iter().any(|x| x == "available") {
        return Err(bad(tr!("protocol.states: lista musi mieć „available”")));
    }
    if raw.menu.len() > MAX_PROTOCOL_MENU {
        return Err(bad(tr!(
            "protocol.menu: najwięcej {max} ustawień",
            max = MAX_PROTOCOL_MENU
        )));
    }
    if raw.lan.len() > MAX_LAN_PORTS {
        return Err(bad(tr!(
            "protocol.lan: najwięcej {max} porty",
            max = MAX_LAN_PORTS
        )));
    }
    let mut lan: Vec<u16> = Vec::new();
    for port in raw.lan {
        // Porty uprzywilejowane (poniżej 1024) wymagają uprawnień systemu.
        if port < 1024 {
            return Err(bad(tr!(
                "protocol.lan: port {port} – od 1024 do 65535",
                port = port
            )));
        }
        if !lan.contains(&port) {
            lan.push(port);
        }
    }
    let mut menu: Vec<String> = Vec::new();
    for id in raw.menu {
        if menu.contains(&id) {
            return Err(bad(tr!("protocol.menu: powtórzone pole")));
        }
        menu.push(id);
    }
    Ok(Protocol {
        states,
        menu,
        limits,
        features,
        uri,
        copy_login,
        api: 0,
        name,
        domain: raw.domain,
        login,
        network,
        icons,
        links,
        invisible: raw.invisible,
        directory: raw.directory,
        lan,
        conversation,
        suggest,
        voice: None,
        group_calls: 0,
        impexp: ImpExp::default(),
        account_windows: Vec::new(),
        chat_state: Vec::new(),
        password: PasswordUse::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn api2_plugin_with_http_hosts() {
        let m = manifest(
            r#"{"api":2,"script":"plugin.js","permissions":["http","tabs.read","contacts.write","sound"],
            "http":["API.Example.com","*.example.org","api.example.com"]}"#,
        );
        let (p, _) = load(&m, &files(b"1;")).unwrap();
        assert_eq!(p.api, 2);
        assert_eq!(p.http, ["api.example.com", "*.example.org"]);
        assert!(p.http_allowed("api.example.com"));
        assert!(p.http_allowed("cdn.Example.org"));
        assert!(!p.http_allowed("example.org"));
        assert!(!p.http_allowed("evilexample.org"));
        assert!(!p.http_allowed("example.com"));
        // API 1 nadal działa (bez nowych uprawnień).
        let m = manifest(r#"{"api":1,"script":"plugin.js","permissions":["contacts.read"]}"#);
        assert_eq!(load(&m, &files(b"1;")).unwrap().0.api, 1);
        assert!(Permission::ALL.iter().all(|p| p.since() <= API));
    }

    #[test]
    fn broken_plugins_are_rejected() {
        let ok_files = files(b"1;");
        for (plugin, why) in [
            (r#"{"api":4,"script":"plugin.js"}"#, "API"),
            (r#"{"api":0,"script":"plugin.js"}"#, "API"),
            (
                r#"{"api":1,"script":"plugin.js","permissions":["tabs.read"]}"#,
                "wymaga API",
            ),
            (
                r#"{"api":2,"script":"plugin.js","permissions":["http"]}"#,
                "muszą występować razem",
            ),
            (
                r#"{"api":2,"script":"plugin.js","http":["api.example.com"]}"#,
                "muszą występować razem",
            ),
            (
                r#"{"api":2,"script":"plugin.js","permissions":["http"],"http":["10.0.0.1"]}"#,
                "zły host",
            ),
            (
                r#"{"api":2,"script":"plugin.js","permissions":["http"],"http":["*.pl"]}"#,
                "zły host",
            ),
            (
                r#"{"api":2,"script":"plugin.js","permissions":["http"],"http":["a.example.com:8080"]}"#,
                "zły host",
            ),
            (
                r#"{"api":2,"script":"plugin.js","permissions":["http"],"http":[{"host":"a.example.com","plain":true}]}"#,
                "tylko wtyczki protokołowe",
            ),
            (
                r#"{"api":2,"script":"plugin.js","permissions":["http"],"http":[{"host":"a.example.com","tls":false}]}"#,
                "",
            ),
            (r#"{"api":1,"script":"../plugin.js"}"#, "skrypt"),
            (r#"{"api":1,"script":"plugin.txt"}"#, "skrypt"),
            (r#"{"api":1,"script":"brak.js"}"#, "brak"),
            (
                r#"{"api":1,"script":"plugin.js","permissions":["files"]}"#,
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

    #[test]
    fn protocol_news_from_api3() {
        let m = |api: u32| {
            manifest(&format!(
                r#"{{"api":{api},"module":"gg.wasm","permissions":["network","news"],
                "protocol":{{"name":"N","domain":"n","login":{{"label":"L"}},"network":[{{"host":"n.example","port":443}}]}}}}"#
            ))
        };
        assert!(load(&m(3), &wasm_files()).is_ok());
        let e = load(&m(2), &wasm_files()).unwrap_err();
        assert!(e.to_string().contains("news"), "{e}");
    }

    #[test]
    fn lan_ports() {
        let (p, _) = load(
            &manifest(
                r#"{"api":3,"module":"gg.wasm","permissions":["network"],
                "protocol":{"name":"LAN","domain":"lan","login":{"label":"Nazwa"},"lan":[34074,34074]}}"#,
            ),
            &wasm_files(),
        )
        .unwrap();
        let proto = p.protocol.unwrap();
        assert_eq!(proto.lan, vec![34074]);
        assert!(proto.network.is_empty());
        assert_eq!(
            lan_label(&proto.lan).unwrap(),
            "sieć lokalna (UDP i TCP bez szyfrowania), port 34074"
        );
        assert_eq!(lan_label(&[]), None);
    }

    const GG: &str = r#"{"api":1,"module":"gg.wasm","permissions":["network"],
        "protocol":{"name":"GG","domain":"gg","login":{"label":"Numer GG","digits":true,"max":10},
        "network":[{"host":"appmsg.gadu-gadu.pl","port":80,"plain":true},
                   {"host":"*.Gadu-Gadu.pl","port":443}]}}"#;

    fn wasm_files() -> Mem {
        Mem(BTreeMap::from([(
            "gg.wasm".to_owned(),
            b"\0asm\x01\0\0\0".to_vec(),
        )]))
    }

    #[test]
    fn protocol_plugin() {
        let m = manifest(GG);
        let (p, src) = load(&m, &wasm_files()).unwrap();
        assert!(src.is_empty() && p.script.is_empty());
        assert_eq!(p.module.as_deref(), Some("gg.wasm"));
        let proto = p.protocol.as_ref().unwrap();
        assert_eq!((proto.name.as_str(), proto.domain.as_str()), ("GG", "gg"));
        assert_eq!(proto.network[1].host, "*.gadu-gadu.pl");
        assert!(proto.network[0].label().contains("bez szyfrowania"));
        assert_eq!(proto.check_login(" 0012345 "), Ok("12345".into()));
        assert!(proto.check_login("12a").is_err());
        assert!(proto.check_login("000").is_err());
        let mut mail = proto.clone();
        mail.login.digits = false;
        mail.login.email = true;
        mail.login.max = 64;
        assert_eq!(
            mail.check_login(" ola@example.org "),
            Ok("ola\\40example.org".into())
        );
        assert_eq!(
            mail.check_login("ola\\40example.org"),
            Ok("ola\\40example.org".into())
        );
        assert_eq!(mail.check_login("+48600100200"), Ok("+48600100200".into()));
        assert!(mail.check_login("a@b@c").is_err());
        assert!(mail.check_login("a b@c").is_err());
        assert_eq!(account_login("ola\\40example.org"), "ola@example.org");
        assert!(proto.check_login("12345678901").is_err());
        let (_, bytes) = load_module(&m, &wasm_files()).unwrap();
        assert!(bytes.starts_with(b"\0asm"));
        // Moduł nie-WASM albo brak modułu.
        let txt = Mem(BTreeMap::from([(
            "gg.wasm".to_owned(),
            b"(module)".to_vec(),
        )]));
        assert!(load(&m, &txt).is_err());
        assert!(load(&m, &files(b"1;")).is_err());
    }

    /// Wtyczka protokołowa API 2: polecenia, „Niewidoczny” i uprawnienia ponad `network`.
    #[test]
    fn protocol_plugin_api2() {
        let m = manifest(
            r#"{"api":2,"module":"gg.wasm","permissions":["network","notify","storage","http"],
            "http":["*.example.pl",{"host":"Avatars.Example.org","plain":true},{"host":"a.example.org"}],
            "commands":[{"id":"katalog","label":"Szukaj w katalogu…","place":"program"}],
            "settings":[{"id":"friends","label":"Stan tylko dla znajomych","type":"bool"}],
            "protocol":{"name":"N","domain":"n","login":{"label":"L"},"invisible":true,"directory":true,
                "network":[{"host":"*.example.pl","port":443}]}}"#,
        );
        let (p, _) = load(&m, &wasm_files()).unwrap();
        assert_eq!(p.api, 2);
        assert!(p.protocol.as_ref().unwrap().invisible);
        assert_eq!(p.commands.len(), 1);
        assert_eq!(p.permissions.len(), 4);
        assert!(p.http_allowed("avatars.example.pl"));
        assert_eq!(
            p.http,
            ["*.example.pl", "avatars.example.org", "a.example.org"]
        );
        assert_eq!(p.http_plain, ["avatars.example.org"]);
        assert!(p.protocol.as_ref().unwrap().directory);
        // API 1 – bez „Niewidocznego”.
        let old = manifest(
            r#"{"api":1,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"}}}"#,
        );
        assert!(
            !load(&old, &wasm_files())
                .unwrap()
                .0
                .protocol
                .unwrap()
                .invisible
        );
    }

    /// Limity wysyłki sieci (`send_limits` poza `plugin`, od 0.9.12): obrazek i plik w bajtach; zły zakres,
    /// nieznane pole, API 2 albo wtyczka bez sieci – odmowa. Starszy program tę część pomija (bez
    /// `deny_unknown_fields` na najwyższym poziomie opisu) – ten sam dodatek działa i tam.
    #[test]
    fn protocol_send_limits() {
        let proto = r#""protocol":{"name":"N","domain":"n","login":{"label":"L"}}"#;
        let with = |api: u32, limits: &str| {
            Manifest::parse(
                format!(
                    r#"{{"format":1,"kind":"plugin","id":"p","name":"P","send_limits":{limits},
                    "plugin":{{"api":{api},"module":"gg.wasm",{proto}}}}}"#
                )
                .as_bytes(),
            )
            .unwrap()
        };
        let (p, _) = load(
            &with(3, r#"{"image":1048576,"file":26214400}"#),
            &wasm_files(),
        )
        .unwrap();
        let l = p.protocol.unwrap().limits;
        assert_eq!((l.image, l.file), (Some(1_048_576), Some(26_214_400)));
        assert_eq!((l.message, l.description), (None, None));
        for (api, bad_limits) in [
            (3, r#"{"image":2097152}"#),
            (3, r#"{"image":100}"#),
            (3, r#"{"file":0}"#),
            (3, r#"{"file":209715200}"#),
            (3, r#"{"obrazki":1}"#),
            (2, r#"{"image":1048576}"#),
        ] {
            assert!(
                load(&with(api, bad_limits), &wasm_files()).is_err(),
                "{bad_limits}"
            );
        }
        let js = Manifest::parse(
            br#"{"format":1,"kind":"plugin","id":"p","name":"P","send_limits":{"image":1048576},
            "plugin":{"api":3,"script":"plugin.js"}}"#,
        )
        .unwrap();
        let files = Mem(BTreeMap::from([("plugin.js".to_owned(), b"1".to_vec())]));
        assert!(
            load(&js, &files)
                .unwrap_err()
                .to_string()
                .contains("send_limits")
        );
    }

    /// Od 0.9.30: `account` poza `plugin` – starszy program sekcję pomija i pokazuje swoje okna.
    #[test]
    fn account_section() {
        let load_with = |api: u32, section: &str| {
            let m = Manifest::parse(
                format!(
                    r#"{{"format":1,"kind":"plugin","id":"p","name":"P"{section},
                    "plugin":{{"api":{api},"module":"gg.wasm",
                      "protocol":{{"name":"N","domain":"n","login":{{"label":"L"}}}}}}}}"#
                )
                .as_bytes(),
            )
            .unwrap();
            load(&m, &wasm_files()).map(|(p, _)| p.protocol.unwrap().account_windows)
        };
        assert!(load_with(3, "").unwrap().is_empty());
        assert_eq!(
            load_with(3, r#","account":{"windows":["add","password"]}"#).unwrap(),
            ["add", "password"]
        );
        for (api, bad) in [
            (3, r#"{"windows":[]}"#),
            (3, r#"{"windows":["add","add"]}"#),
            (3, r#"{"windows":["inne"]}"#),
            (3, r#"{"windows":["add"],"x":1}"#),
            (3, r#"{}"#),
            (2, r#"{"windows":["add"]}"#),
        ] {
            assert!(
                load_with(api, &format!(r#","account":{bad}"#)).is_err(),
                "{bad}"
            );
        }
    }

    /// Od 0.9.36: `password` poza `plugin` – starszy program je pomija.
    #[test]
    fn password_section() {
        let load_with = |api: u32, extra: &str| {
            let m = Manifest::parse(
                format!(
                    r#"{{"format":1,"kind":"plugin","id":"p","name":"P","plugin":{{"api":{api},
                    "module":"gg.wasm","permissions":["network"],
                    "protocol":{{"name":"S","domain":"s","login":{{"label":"L"}},
                        "network":[{{"host":"s.example","port":443}}]}}}}{extra}}}"#
                )
                .as_bytes(),
            )
            .unwrap();
            load(&m, &wasm_files()).map(|(p, _)| p.protocol.unwrap().password)
        };
        assert_eq!(load_with(3, "").unwrap(), PasswordUse::Required);
        assert_eq!(
            load_with(3, r#","password":"optional""#).unwrap(),
            PasswordUse::Optional
        );
        assert_eq!(
            load_with(3, r#","password":"none""#).unwrap(),
            PasswordUse::None
        );
        for bad in [r#""required""#, r#""inne""#, "true", "[]", "{}"] {
            assert!(load_with(3, &format!(r#","password":{bad}"#)).is_err());
        }
        assert!(load_with(2, r#","password":"none""#).is_err());
    }

    /// Od 0.9.34: `chat_state` i `command_roles` poza `plugin` – starszy program je pomija.
    #[test]
    fn chat_state_and_command_roles_sections() {
        let load_with = |api: u32, extra: &str| {
            let m = Manifest::parse(
                format!(
                    r#"{{"format":1,"kind":"plugin","id":"p","name":"P","plugin":{{"api":{api},
                    "module":"gg.wasm","permissions":["network"],
                    "commands":[{{"id":"wyrzuc","label":"Wyrzuć","place":"participant"}},
                        {{"id":"prog","label":"Program","place":"program"}}],
                    "protocol":{{"name":"S","domain":"s","login":{{"label":"L"}},
                        "network":[{{"host":"s.example","port":443}}],"features":["rooms"]}}}}{extra}}}"#
                )
                .as_bytes(),
            )
            .unwrap();
            load(&m, &wasm_files()).map(|(p, _)| p)
        };
        let p = load_with(3, "").unwrap();
        assert!(p.protocol.unwrap().chat_state.is_empty() && p.commands[0].roles.is_empty());
        let p = load_with(
            3,
            r#","chat_state":["hide","mute","pin","archive"],"command_roles":{"wyrzuc":["owner","admin"]}"#,
        )
        .unwrap();
        assert_eq!(p.protocol.unwrap().chat_state, CHAT_STATES);
        assert_eq!(p.commands[0].roles, ["owner", "admin"]);
        assert!(p.commands[1].roles.is_empty());
        for bad in [
            r#""chat_state":[]"#,
            r#""chat_state":["mute","mute"]"#,
            r#""chat_state":["inne"]"#,
            r#""chat_state":{"mute":true}"#,
            r#""command_roles":{"brak":["admin"]}"#,
            r#""command_roles":{"prog":["admin"]}"#,
            r#""command_roles":{"wyrzuc":[]}"#,
            r#""command_roles":{"wyrzuc":["moderator"]}"#,
            r#""command_roles":["wyrzuc"]"#,
        ] {
            assert!(load_with(3, &format!(",{bad}")).is_err(), "{bad}");
        }
    }

    /// Od 0.9.29: `group_calls` poza `plugin` – starszy program sekcję pomija.
    #[test]
    fn group_calls_section() {
        let load_with = |features: &str, section: &str| {
            let m = Manifest::parse(
                format!(
                    r#"{{"format":1,"kind":"plugin","id":"p","name":"P"{section},
                    "plugin":{{"api":3,"module":"p.wasm","permissions":["network"],
                      "protocol":{{"name":"S","domain":"siec","login":{{"label":"L"}},
                        "network":[{{"host":"a.example.org","port":1}}],"features":{features}}}}}}}"#
                )
                .as_bytes(),
            )
            .unwrap();
            let files = Mem(BTreeMap::from([(
                "p.wasm".to_owned(),
                b"\0asm\x01\0\0\0".to_vec(),
            )]));
            load(&m, &files).map(|(p, _)| p.protocol.unwrap().group_calls)
        };
        let both = r#"["calls","rooms"]"#;
        assert_eq!(load_with(both, "").unwrap(), 0);
        assert_eq!(load_with(both, r#","group_calls":{"max":4}"#).unwrap(), 4);
        for (features, section) in [
            (r#"["calls"]"#, r#","group_calls":{"max":4}"#),
            (both, r#","group_calls":{"max":5}"#),
            (both, r#","group_calls":{"max":2}"#),
            (both, r#","group_calls":4"#),
        ] {
            assert!(
                load_with(features, section).is_err(),
                "{features} {section}"
            );
        }
    }

    /// Od 0.9.25: `location` poza `plugin` – starszy program sekcję pomija.
    #[test]
    fn location_section() {
        let load_with = |api: u32, section: &str| {
            let m = Manifest::parse(
                format!(
                    r#"{{"format":1,"kind":"plugin","id":"p","name":"P"{section},
                    "plugin":{{"api":{api},"script":"plugin.js"}}}}"#
                )
                .as_bytes(),
            )
            .unwrap();
            let files = Mem(BTreeMap::from([("plugin.js".to_owned(), b"1".to_vec())]));
            load(&m, &files)
        };
        assert_eq!(load_with(3, "").unwrap().0.location, None);
        let ok = r#","location":{"reason":" Osoby z okolicy "}"#;
        assert_eq!(
            load_with(3, ok).unwrap().0.location.as_deref(),
            Some("Osoby z okolicy")
        );
        for (api, section) in [
            (2, ok),
            (3, r#","location":{"reason":"  "}"#),
            (3, r#","location":{}"#),
            (3, r#","location":true"#),
            (3, r#","location":{"reason":"x","exact":true}"#),
        ] {
            assert!(load_with(api, section).is_err(), "{api} {section}");
        }
    }

    /// Od 0.9.22: `voice` i `impexp` poza `plugin` – starszy program je pomija.
    #[test]
    fn protocol_voice_and_impexp() {
        let with = |features: &str, extra: &str| {
            let m = Manifest::parse(
                format!(
                    r#"{{"format":1,"kind":"plugin","id":"p","name":"P",{extra},"plugin":{{"api":3,"module":"gg.wasm",
                    "commands":[{{"id":"wczytaj","label":"W","place":"settings"}},{{"id":"kontakt","label":"K","place":"contact"}}],
                    "protocol":{{"name":"N","domain":"n","login":{{"label":"L"}},"features":[{features}]}}}}}}"#
                )
                .as_bytes(),
            )
            .unwrap();
            load(&m, &wasm_files()).map(|(p, _)| p.protocol.unwrap())
        };
        let files = r#""files""#;
        let v = with(
            files,
            r#""voice":{"formats":["mp4-flat","ogg-opus"],"max_seconds":60,"max_bytes":1048576}"#,
        )
        .unwrap()
        .voice
        .unwrap();
        assert_eq!(v.formats, [VoiceFormat::Mp4Flat, VoiceFormat::OggOpus]);
        assert_eq!((v.max_seconds, v.max_bytes), (Some(60), Some(1_048_576)));
        let p = with(files, r#""impexp":{"import":"wczytaj"}"#).unwrap();
        assert_eq!(p.impexp.import.as_deref(), Some("wczytaj"));
        assert_eq!((p.impexp.export, p.voice), (None, None));
        for (features, extra) in [
            ("", r#""voice":{"formats":["mp4"]}"#),
            (files, r#""voice":{"formats":[]}"#),
            (files, r#""voice":{"formats":["mp4","mp4"]}"#),
            (files, r#""voice":{"formats":["wav"]}"#),
            (files, r#""voice":{}"#),
            (files, r#""voice":{"formats":["mp4"],"max_seconds":601}"#),
            (files, r#""voice":{"formats":["mp4"],"max_bytes":1}"#),
            (files, r#""voice":{"formats":["mp4"],"inne":1}"#),
            (files, r#""impexp":{"import":"brak"}"#),
            (files, r#""impexp":{"export":"kontakt"}"#),
            (files, r#""impexp":{"inne":"wczytaj"}"#),
        ] {
            assert!(with(features, extra).is_err(), "{extra}");
        }
    }

    /// Menu przestrzeni (`space_commands`, od 0.9.24) – sekcja poza `plugin`.
    #[test]
    fn space_commands_section() {
        let load_with = |features: &str, extra: &str| {
            let raw = format!(
                r#"{{"format":1,"kind":"plugin","id":"p","name":"P","plugin":{{"api":3,"module":"gg.wasm",
                "commands":[{{"id":"zwykle","label":"Zwykłe","place":"chat"}}],
                "protocol":{{"name":"N","domain":"n","login":{{"label":"L"}},"features":{features}}}}},{extra}}}"#
            );
            load(&Manifest::parse(raw.as_bytes()).unwrap(), &wasm_files())
        };
        let tree = r#"["rooms","room-list","channels"]"#;
        let (p, _) = load_with(
            tree,
            r#""space_commands":[{"id":"ustaw","label":"Ustawienia…","icon":"advanced","opens":{"view":"serwer"}}]"#,
        )
        .unwrap();
        assert_eq!(p.commands.len(), 2);
        assert_eq!(p.commands[1].place, Place::Space);
        assert_eq!(p.commands[1].opens.as_ref().unwrap().view, "serwer");
        for (features, bad) in [
            (
                r#"["rooms"]"#,
                r#""space_commands":[{"id":"a","label":"A"}]"#,
            ),
            (tree, r#""space_commands":[{"id":"zwykle","label":"A"}]"#),
            (tree, r#""space_commands":[{"id":"a","label":""}]"#),
            (
                tree,
                r#""space_commands":[{"id":"a","label":"A","icon":"brak"}]"#,
            ),
            (
                tree,
                r#""space_commands":[{"id":"a","label":"A","inne":1}]"#,
            ),
            (
                tree,
                r#""space_commands":[{"id":"a","label":"A","opens":{"view":"zły widok"}}]"#,
            ),
            (tree, r#""space_commands":{}"#),
        ] {
            assert!(load_with(features, bad).is_err(), "{bad}");
        }
        // Miejsce „space” wprost w poleceniach – błąd (starszy program też by je odrzucił).
        assert!(serde_json::from_str::<Place>("\"space\"").is_err());
    }

    /// Wtyczka protokołowa API 3 (od 0.9.4): własne nagłówki żądań i nowe funkcje sieci.
    #[test]
    fn protocol_plugin_headers_and_features() {
        let m = manifest(
            r#"{"api":3,"module":"gg.wasm","headers":["Authentication","X-Ms-Client","authentication"],
            "protocol":{"name":"N","domain":"n","login":{"label":"L"},
                "features":["corrections","retraction","reactions","replies","history","store"]}}"#,
        );
        let (p, _) = load(&m, &wasm_files()).unwrap();
        assert_eq!(p.headers, ["authentication", "x-ms-client"]);
        assert_eq!(p.protocol.unwrap().features.len(), 6);
        for bad in [
            // Zastrzeżone nazwy, zły znak, za dużo nagłówków, wtyczka JS, API 2.
            r#"{"api":3,"module":"gg.wasm","headers":["Cookie"],"protocol":{"name":"N","domain":"n","login":{"label":"L"}}}"#,
            r#"{"api":3,"module":"gg.wasm","headers":["Proxy-Authorization"],"protocol":{"name":"N","domain":"n","login":{"label":"L"}}}"#,
            r#"{"api":3,"module":"gg.wasm","headers":["Sec-WebSocket-Key"],"protocol":{"name":"N","domain":"n","login":{"label":"L"}}}"#,
            r#"{"api":3,"module":"gg.wasm","headers":["X Y"],"protocol":{"name":"N","domain":"n","login":{"label":"L"}}}"#,
            r#"{"api":3,"module":"gg.wasm","headers":["a","b","c","d","e","f","g","h","i"],"protocol":{"name":"N","domain":"n","login":{"label":"L"}}}"#,
            r#"{"api":3,"script":"plugin.js","headers":["a"]}"#,
            r#"{"api":2,"module":"gg.wasm","headers":["a"],"protocol":{"name":"N","domain":"n","login":{"label":"L"}}}"#,
        ] {
            let e = load(&manifest(bad), &wasm_files()).unwrap_err().to_string();
            assert!(e.contains("headers"), "{bad}: {e}");
        }
        assert_eq!(
            declared_header("X-Skypetoken").as_deref(),
            Some("x-skypetoken")
        );
        assert_eq!(declared_header("Host"), None);
        assert_eq!(declared_header("X-Forwarded-For"), None);
    }

    /// Wtyczka protokołowa API 3: limity i funkcje sieci.
    #[test]
    fn protocol_plugin_api3_limits() {
        let m = manifest(
            r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},
                "limits":{"message":1989,"description":255},"features":["rooms","images","rooms"],
                "uri":"gg","copy":"login"}}"#,
        );
        let (p, _) = load(&m, &wasm_files()).unwrap();
        let p = p.protocol.unwrap();
        assert_eq!(p.features, ["rooms", "images"]);
        let bad_list = load(
            &manifest(
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"features":["room-list"]}}"#,
            ),
            &wasm_files(),
        );
        assert!(bad_list.is_err(), "room-list bez rooms");
        let bad_subject = load(
            &manifest(
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"features":["subject"]}}"#,
            ),
            &wasm_files(),
        );
        assert!(bad_subject.is_err(), "subject bez rooms");
        let bad_album = load(
            &manifest(
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"features":["image-album"]}}"#,
            ),
            &wasm_files(),
        );
        assert!(bad_album.is_err(), "image-album bez images");
        let (album, _) = load(
            &manifest(
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"features":["images","image-album"]}}"#,
            ),
            &wasm_files(),
        )
        .unwrap();
        assert_eq!(album.protocol.unwrap().features, ["images", "image-album"]);
        // Ikona polecenia z zestawu programu (0.9.6); nieznana nazwa – błąd.
        let (with_set, _) = load(
            &manifest(
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"}},
                    "commands":[{"id":"add","label":"Dodaj","place":"program","icon":"contact-add"}]}"#,
            ),
            &wasm_files(),
        )
        .unwrap();
        assert_eq!(with_set.commands[0].icon.as_deref(), Some("contact-add"));
        assert!(
            load(
                &manifest(
                    r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"}},
                        "commands":[{"id":"add","label":"Dodaj","place":"program","icon":"nie-ma-takiej"}]}"#,
                ),
                &wasm_files(),
            )
            .is_err()
        );
        // Miejsce „message” (0.9.6) – tylko wtyczki sieci.
        let (net_msg, _) = load(
            &manifest(
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"}},
                    "commands":[{"id":"pin","label":"Przypnij","place":"message"}]}"#,
            ),
            &wasm_files(),
        )
        .unwrap();
        assert_eq!(net_msg.commands[0].place, Place::Message);
        let js_msg = load(
            &manifest(
                r#"{"api":3,"script":"plugin.js","commands":[{"id":"pin","label":"P","place":"message"}]}"#,
            ),
            &files(b"1;"),
        );
        assert!(
            js_msg.is_err_and(|e| e.to_string().contains("tylko wtyczki sieci")),
            "message we wtyczce JS"
        );
        // Miejsce „participant” (0.9.8) – też tylko wtyczki sieci.
        let (net_who, _) = load(
            &manifest(
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"}},
                    "commands":[{"id":"kick","label":"Wyrzuć","place":"participant"}]}"#,
            ),
            &wasm_files(),
        )
        .unwrap();
        assert_eq!(net_who.commands[0].place, Place::Participant);
        assert!(
            load(
                &manifest(
                    r#"{"api":3,"script":"plugin.js","commands":[{"id":"k","label":"K","place":"participant"}]}"#,
                ),
                &files(b"1;"),
            )
            .is_err_and(|e| e.to_string().contains("tylko wtyczki sieci")),
            "participant we wtyczce JS"
        );
        assert!(p.has("rooms") && !p.has("files"));
        assert!(p.lacks("typing") && p.api == 3);
        assert_eq!((p.uri.as_deref(), p.copy_login), (Some("gg"), true));
        assert_eq!(
            p.limits,
            ProtocolLimits {
                message: Some(1989),
                description: Some(255),
                image: None,
                file: None,
            }
        );
    }

    /// Wtyczka protokołowa API 3 (od 0.9.5): drzewo kanałów i zdolności rozmów.
    #[test]
    fn protocol_plugin_channels_and_conversation() {
        let load_p = |extra: &str| {
            load(
                &manifest(&format!(
                    r#"{{"api":3,"module":"gg.wasm","protocol":{{"name":"N","domain":"n","login":{{"label":"L"}}{extra}}}}}"#
                )),
                &wasm_files(),
            )
            .map(|(p, _)| p.protocol.unwrap())
        };
        let p = load_p(
            r#","features":["rooms","room-list","channels"],"conversation":["spaces","threads","mute"]"#,
        )
        .unwrap();
        assert!(p.has("channels"));
        assert_eq!(p.conversation, ["spaces", "threads", "mute"]);
        for bad in [
            r#","features":["rooms","channels"]"#,
            r#","features":["rooms","room-list"],"conversation":["spaces"]"#,
            r#","features":["rooms","room-list","channels"],"conversation":["pins"]"#,
            r#","features":["rooms","room-list","channels"],"conversation":["voice","voice"]"#,
        ] {
            assert!(load_p(bad).is_err(), "{bad}");
        }
        // Podpowiedzi w polu pisania (0.9.8): znaki z listy, bez powtórzeń.
        let with_suggest = |extra: &str| {
            load(
                &manifest(&format!(
                    r#"{{"api":3,"module":"gg.wasm","protocol":{{"name":"N","domain":"n","login":{{"label":"L"}}{extra}}}}}"#
                )),
                &wasm_files(),
            )
        };
        let (p, _) = with_suggest(r#","suggest":["@","/"]"#).unwrap();
        assert_eq!(p.protocol.unwrap().suggest, ["@", "/"]);
        for bad in [r#","suggest":["!"]"#, r#","suggest":["@","@"]"#] {
            assert!(with_suggest(bad).is_err(), "{bad}");
        }
    }

    /// Wtyczka protokołowa API 3: stany sieci i ustawienia w menu ikony sieci.
    #[test]
    fn protocol_plugin_api3_states_and_menu() {
        let ok = |protocol: &str, settings: &str| {
            load(
                &manifest(&format!(
                    r#"{{"api":3,"module":"gg.wasm","settings":[{settings}],"protocol":{{"name":"N","domain":"n",
                        "login":{{"label":"L"}},"invisible":true{protocol}}}}}"#
                )),
                &wasm_files(),
            )
            .map(|(p, _)| p.protocol.unwrap())
        };
        let bool_field = r#"{"id":"friends","label":"Tylko dla znajomych","type":"bool"}"#;
        let p = ok(
            r#","states":["available","chatty","away","busy","invisible"],"menu":["friends"]"#,
            bool_field,
        )
        .unwrap();
        assert_eq!(
            p.states,
            ["available", "chatty", "away", "busy", "invisible"]
        );
        assert_eq!(p.menu, ["friends"]);
        // Bez list – puste (wszystkie stany programu, bez menu).
        let p = ok("", "").unwrap();
        assert!(p.states.is_empty() && p.menu.is_empty());
        for (protocol, settings, why) in [
            (r#","states":["available","online"]"#, "", "nieznany"),
            (r#","states":["available","away","away"]"#, "", "powtórzony"),
            (r#","states":["away"]"#, "", "„available”"),
            (r#","states":["available","unavailable"]"#, "", "nieznany"),
            (r#","menu":["friends"]"#, "", "nie jest polem"),
            (
                r#","menu":["n"]"#,
                r#"{"id":"n","label":"Liczba","type":"number"}"#,
                "nie jest polem",
            ),
            (r#","menu":["friends","friends"]"#, bool_field, "powtórzone"),
            (r#","menu":["a","b","c","d","e"]"#, "", "najwięcej"),
        ] {
            let e = ok(protocol, settings).unwrap_err().to_string();
            assert!(e.contains(why), "{protocol}: {e}");
        }
        // „invisible” w stanach wymaga protocol.invisible; obie listy – od API 3.
        let raw = |api: u32, extra: &str| {
            load(
                &manifest(&format!(
                    r#"{{"api":{api},"module":"gg.wasm","protocol":{{"name":"N","domain":"n","login":{{"label":"L"}}{extra}}}}}"#
                )),
                &wasm_files(),
            )
            .map(|_| ())
            .unwrap_err()
            .to_string()
        };
        assert!(raw(3, r#","states":["available","invisible"]"#).contains("protocol.invisible"));
        assert!(raw(2, r#","states":["available"]"#).contains("wymagają API w wersji 3"));
    }

    /// Program 0.8.5: działania na stronie wtyczki (`settings`), grupy i opisy pól ustawień.
    #[test]
    fn api3_settings_place_groups_and_help() {
        let load3 = |plugin: &str| load(&manifest(plugin), &files(b"1;")).map(|(p, _)| p);
        let p = load3(
            r#"{"api":3,"script":"plugin.js","commands":[{"id":"x","label":"X","place":"settings","group":"Konto"}],
                "settings":[{"id":"a","label":"A","type":"bool","group":" Rozmowy ","help":"Opis\u0007 pola"}]}"#,
        )
        .unwrap();
        assert_eq!(p.commands[0].place, Place::Settings);
        assert_eq!(p.settings[0].group.as_deref(), Some("Rozmowy"));
        assert_eq!(p.settings[0].help.as_deref(), Some("Opis pola"));
        for (plugin, why) in [
            (
                r#"{"api":2,"script":"plugin.js","commands":[{"id":"x","label":"X","place":"settings"}]}"#,
                "API w wersji 3",
            ),
            (
                r#"{"api":2,"script":"plugin.js","settings":[{"id":"a","label":"A","type":"bool","group":"G"}]}"#,
                "API w wersji 3",
            ),
            (
                r#"{"api":3,"script":"plugin.js","settings":[{"id":"a","label":"A","type":"bool","help":"  "}]}"#,
                "pusty opis",
            ),
        ] {
            let e = load3(plugin).map(|_| ()).unwrap_err().to_string();
            assert!(e.contains(why), "{plugin}: {e}");
        }
    }

    #[test]
    fn api3_command_icons_groups_places() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#;
        let with = |plugin: &str| {
            let mut f = files(b"1;");
            f.0.insert("i.svg".into(), svg.to_vec());
            load(&manifest(plugin), &f).map(|(p, _)| p)
        };
        let p = with(
            r#"{"api":3,"script":"plugin.js","icons":{"a":"i.svg"},"commands":[
                {"id":"x","label":"X","place":"contacts","icon":"a","group":" Narzędzia "},
                {"id":"y","label":"Y","place":"text","group":"Narzędzia"}]}"#,
        )
        .unwrap();
        assert_eq!(p.commands[0].place, Place::Contacts);
        assert_eq!(p.commands[0].icon.as_deref(), Some("a"));
        assert_eq!(p.commands[0].group.as_deref(), Some("Narzędzia"));
        assert_eq!(p.commands[1].place, Place::Text);
        let many = |api: u32, n: usize| {
            let c: Vec<String> = (0..n)
                .map(|i| format!(r#"{{"id":"c{i}","label":"C","place":"program"}}"#))
                .collect();
            with(&format!(
                r#"{{"api":{api},"script":"plugin.js","commands":[{}]}}"#,
                c.join(",")
            ))
        };
        assert!(many(3, MAX_COMMANDS_API3).is_ok());
        assert!(many(3, MAX_COMMANDS_API3 + 1).is_err());
        // Działania strony wtyczki (od 0.9.9) – poza limitem menu, z własnym limitem.
        let mixed = |menu: usize, page: usize| {
            let c: Vec<String> = (0..menu)
                .map(|i| format!(r#"{{"id":"c{i}","label":"C","place":"program"}}"#))
                .chain(
                    (0..page).map(|i| format!(r#"{{"id":"s{i}","label":"S","place":"settings"}}"#)),
                )
                .collect();
            with(&format!(
                r#"{{"api":3,"script":"plugin.js","commands":[{}]}}"#,
                c.join(",")
            ))
        };
        assert!(mixed(MAX_COMMANDS_API3, MAX_SETTINGS_COMMANDS).is_ok());
        assert!(mixed(MAX_COMMANDS_API3 + 1, 0).is_err());
        assert!(mixed(0, MAX_SETTINGS_COMMANDS + 1).is_err());
        assert!(many(2, MAX_COMMANDS + 1).is_err());
        for (plugin, why) in [
            (
                r#"{"api":2,"script":"plugin.js","commands":[{"id":"x","label":"X","place":"contacts"}]}"#,
                "API w wersji 3",
            ),
            (
                r#"{"api":2,"script":"plugin.js","commands":[{"id":"x","label":"X","place":"program","group":"G"}]}"#,
                "API w wersji 3",
            ),
            (
                r#"{"api":3,"script":"plugin.js","commands":[{"id":"x","label":"X","place":"program","icon":"brak"}]}"#,
                "plugin.icons",
            ),
            (
                r#"{"api":3,"script":"plugin.js","commands":[{"id":"x","label":"X","place":"program","group":"  "}]}"#,
                "group",
            ),
            (
                r#"{"api":3,"script":"plugin.js","commands":[{"id":"x","label":"X","place":"okno"}]}"#,
                "",
            ),
        ] {
            let e = with(plugin).unwrap_err().to_string();
            assert!(e.contains(why), "{plugin}: {e}");
        }
    }

    #[test]
    fn api3_xmpp_namespaces() {
        let with = |api: u32, perms: &str, xmpp: &str| {
            load(
                &manifest(&format!(
                    r#"{{"api":{api},"script":"plugin.js","permissions":{perms}{xmpp}}}"#
                )),
                &files(b"1;"),
            )
            .map(|(p, _)| p)
        };
        let p = with(
            3,
            r#"["xmpp"]"#,
            r#","xmpp":{"namespaces":["urn:example:gra:1","https://hejka.example/ns"]}"#,
        )
        .unwrap();
        assert_eq!(p.xmpp, ["urn:example:gra:1", "https://hejka.example/ns"]);
        for (api, perms, xmpp, why) in [
            (
                2,
                r#"["xmpp"]"#,
                r#","xmpp":{"namespaces":["urn:a:b"]}"#,
                "uprawnienie",
            ),
            (3, r#"[]"#, r#","xmpp":{"namespaces":["urn:a:b"]}"#, "razem"),
            (3, r#"["xmpp"]"#, "", "razem"),
            (
                3,
                r#"["xmpp"]"#,
                r#","xmpp":{"namespaces":["jabber:iq:roster"]}"#,
                "programu",
            ),
            (
                3,
                r#"["xmpp"]"#,
                r#","xmpp":{"namespaces":["urn:a:b","urn:a:b"]}"#,
                "powtórzona",
            ),
            (3, r#"["xmpp"]"#, r#","xmpp":{"namespaces":["gra"]}"#, "zła"),
        ] {
            let e = with(api, perms, xmpp).unwrap_err().to_string();
            assert!(e.contains(why), "{xmpp}: {e}");
        }
        assert!(with(3, r#"["xmpp"]"#, r#","xmpp":{"ns":["urn:a:b"]}"#).is_err());
        let many: Vec<String> = (0..9).map(|i| format!("\"urn:a:{i}\"")).collect();
        assert!(
            with(
                3,
                r#"["xmpp"]"#,
                &format!(r#","xmpp":{{"namespaces":[{}]}}"#, many.join(","))
            )
            .unwrap_err()
            .to_string()
            .contains("najwięcej")
        );
    }

    /// `http.max_response` (od 0.9.21): sekcja na najwyższym poziomie opisu, tylko protokoły API 3.
    #[test]
    fn http_max_response() {
        let with = |api: u32, protocol: bool, http: &str| {
            let plugin = if protocol {
                format!(
                    r#"{{"api":{api},"module":"gg.wasm","protocol":{{"name":"N","domain":"n","login":{{"label":"L"}}}}}}"#
                )
            } else {
                r#"{"api":3,"script":"plugin.js"}"#.to_owned()
            };
            let m = Manifest::parse(
                format!(r#"{{"format":1,"kind":"plugin","id":"p","name":"P","http":{http},"plugin":{plugin}}}"#)
                    .as_bytes(),
            )
            .unwrap();
            let files = Mem(BTreeMap::from([
                ("gg.wasm".to_owned(), b"\0asm\x01\0\0\0".to_vec()),
                ("plugin.js".to_owned(), b"1;".to_vec()),
            ]));
            load(&m, &files).map(|(p, _)| p)
        };
        let ok = with(3, true, r#"{"max_response":8388608,"inne":1}"#).unwrap();
        assert_eq!(ok.http_max, Some(8_388_608));
        assert_eq!(with(3, true, "{}").unwrap().http_max, None);
        for (api, protocol, http) in [
            (3, true, r#"{"max_response":0}"#),
            (3, true, r#"{"max_response":16777217}"#),
            (3, true, r#"{"max_response":"8"}"#),
            (2, true, r#"{"max_response":1}"#),
            (3, false, r#"{"max_response":1}"#),
        ] {
            assert!(
                with(api, protocol, http).is_err(),
                "{api} {protocol} {http}"
            );
        }
    }

    #[test]
    fn api3_upload_form() {
        let with = |api: u32, perms: &str, rest: &str| {
            load(
                &manifest(&format!(
                    r#"{{"api":{api},"script":"plugin.js","permissions":{perms}{rest}}}"#
                )),
                &files(b"1;"),
            )
            .map(|(p, _)| p)
        };
        let ok = r#","http":["*.gofile.io"],"upload":{"label":"Gofile","description":"Plik na gofile.io"}"#;
        let p = with(3, r#"["files.upload","http"]"#, ok).unwrap();
        let u = p.upload.unwrap();
        assert_eq!(
            (u.label.as_str(), u.description.as_str()),
            ("Gofile", "Plik na gofile.io")
        );
        assert!(p.permissions.contains(&Permission::FilesUpload));
        // Sam napis wystarcza; za długi jest skracany.
        let long = format!(
            r#","http":["a.example"],"upload":{{"label":"{}"}}"#,
            "x".repeat(40)
        );
        let u = with(3, r#"["files.upload","http"]"#, &long)
            .unwrap()
            .upload
            .unwrap();
        assert_eq!(u.label.chars().count(), MAX_UPLOAD_LABEL);
        assert!(u.description.is_empty());
        for (api, perms, rest, why) in [
            (2, r#"["files.upload","http"]"#, ok, "uprawnienie"),
            (3, r#"["http"]"#, ok, "razem"),
            (
                3,
                r#"["files.upload","http"]"#,
                r#","http":["a.example"]"#,
                "razem",
            ),
            (
                3,
                r#"["files.upload"]"#,
                r#","upload":{"label":"X"}"#,
                "http",
            ),
            (
                3,
                r#"["files.upload","http"]"#,
                r#","http":["a.example"],"upload":{"label":" "}"#,
                "napisu",
            ),
        ] {
            let e = with(api, perms, rest).unwrap_err().to_string();
            assert!(e.contains(why), "{rest}: {e}");
        }
        assert!(
            with(
                3,
                r#"["files.upload","http"]"#,
                r#","http":["a.example"],"upload":{"label":"X","url":"y"}"#
            )
            .is_err()
        );
    }

    #[test]
    fn api3_content_links() {
        let with = |links: &str| {
            load(
                &manifest(&format!(
                    r##"{{"api":3,"script":"plugin.js","permissions":["http"],
                    "http":["bugs.example.org","*.wiki.example"],"links":{links}}}"##
                )),
                &files(b"1;"),
            )
            .map(|(p, _)| p)
        };
        let p = with(
            r##"[{"pattern":"#{liczba}","url":"https://bugs.example.org/show?id={liczba}"},
                {"pattern":"wiki:{slowo}/{liczba}","url":"https://pl.wiki.example/{slowo}#{liczba}"}]"##,
        )
        .unwrap();
        assert_eq!(p.links.len(), 2);
        assert_eq!(
            p.links[0].label(),
            "#{liczba} → https://bugs.example.org/show?id={liczba}"
        );
        assert_eq!(
            link_parts("a{liczba}-{slowo}").unwrap(),
            vec![
                LinkPart::Text("a".into()),
                LinkPart::Field("liczba".into()),
                LinkPart::Text("-".into()),
                LinkPart::Field("slowo".into())
            ]
        );
        for (links, why) in [
            (
                r##"[{"pattern":"{liczba}","url":"https://bugs.example.org/{liczba}"}]"##,
                "tekstem dosłownym",
            ),
            (
                r##"[{"pattern":"#{liczba}{slowo}","url":"https://bugs.example.org/"}]"##,
                "rozdzielone",
            ),
            (
                r##"[{"pattern":"#{liczba}-{liczba}","url":"https://bugs.example.org/"}]"##,
                "różnych pól",
            ),
            (
                r##"[{"pattern":"#{x}","url":"https://bugs.example.org/"}]"##,
                "pola tylko",
            ),
            (
                r##"[{"pattern":"#[0-9]+","url":"https://bugs.example.org/"}]"##,
                "różnych pól",
            ),
            (
                r##"[{"pattern":"# {liczba}","url":"https://bugs.example.org/"}]"##,
                "bez odstępów",
            ),
            (
                r##"[{"pattern":"#{liczba}","url":"http://bugs.example.org/{liczba}"}]"##,
                "https",
            ),
            (
                r##"[{"pattern":"#{liczba}","url":"https://zly.example/{liczba}"}]"##,
                "plugin.http",
            ),
            (
                r##"[{"pattern":"#{liczba}","url":"https://wiki.example/{liczba}"}]"##,
                "plugin.http",
            ),
            (
                r##"[{"pattern":"#{liczba}","url":"https://bugs.example.org@zly.example/"}]"##,
                "plugin.http",
            ),
            (
                r##"[{"pattern":"#{liczba}","url":"https://bugs.example.org/{slowo}"}]"##,
                "nie ma we wzorcu",
            ),
            (
                r##"[{"pattern":"#{liczba}","url":"https://bugs.example.org/<x>"}]"##,
                "zły adres",
            ),
            (
                r##"[{"pattern":"#{liczba}","url":"https://bugs.example.org/"},{"pattern":"#{liczba}","url":"https://bugs.example.org/"}]"##,
                "powtórzony",
            ),
        ] {
            let e = with(links).unwrap_err().to_string();
            assert!(e.contains(why), "{links}: {e}");
        }
        let long = format!(
            r##"[{{"pattern":"#{{liczba}}{}","url":"https://bugs.example.org/"}}]"##,
            "x".repeat(MAX_LINK_PATTERN)
        );
        assert!(with(&long).is_err());
        let many: Vec<String> = (0..=MAX_LINKS)
            .map(|i| {
                format!(r##"{{"pattern":"#{i}-{{liczba}}","url":"https://bugs.example.org/"}}"##)
            })
            .collect();
        assert!(with(&format!("[{}]", many.join(","))).is_err());
        // Tylko API 3 i tylko wtyczki JS.
        let e = load(
            &manifest(
                r##"{"api":2,"script":"plugin.js","permissions":["http"],"http":["bugs.example.org"],
                "links":[{"pattern":"#{liczba}","url":"https://bugs.example.org/"}]}"##,
            ),
            &files(b"1;"),
        )
        .unwrap_err();
        assert!(e.to_string().contains("API w wersji 3"));
    }

    #[test]
    fn api3_icons_and_permissions() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#;
        let with = |plugin: &str, icon: &[u8]| {
            let mut f = files(b"1;");
            f.0.insert("ikony/a.svg".into(), icon.to_vec());
            load(&manifest(plugin), &f).map(|(p, _)| p)
        };
        let p = with(
            r#"{"api":3,"script":"plugin.js","permissions":["chat.info"],"icons":{"nowe":"ikony/a.svg"}}"#,
            svg,
        )
        .unwrap();
        assert_eq!(p.icons["nowe"], "ikony/a.svg");
        assert_eq!(p.permissions, [Permission::ChatInfo]);
        for (plugin, icon, why) in [
            (
                r#"{"api":2,"script":"plugin.js","permissions":["chat.info"]}"#,
                &svg[..],
                "wymaga API",
            ),
            (
                r#"{"api":2,"script":"plugin.js","icons":{"a":"ikony/a.svg"}}"#,
                svg,
                "API w wersji 3",
            ),
            (
                r#"{"api":3,"script":"plugin.js","icons":{"Zła":"ikony/a.svg"}}"#,
                svg,
                "zła nazwa",
            ),
            (
                r#"{"api":3,"script":"plugin.js","icons":{"a":"ikony/a.gif"}}"#,
                svg,
                ".svg albo .png",
            ),
            (
                r#"{"api":3,"script":"plugin.js","icons":{"a":"../a.svg"}}"#,
                svg,
                ".svg albo .png",
            ),
            (
                r#"{"api":3,"script":"plugin.js","icons":{"a":"brak.svg"}}"#,
                svg,
                "brak ikony",
            ),
            (
                r#"{"api":3,"script":"plugin.js","icons":{"a":"ikony/a.svg"}}"#,
                br#"<svg><script>x</script></svg>"#,
                "ikon",
            ),
        ] {
            let e = with(plugin, icon).unwrap_err().to_string();
            assert!(e.contains(why), "{plugin}: {e}");
        }
        let many: Vec<String> = (0..=MAX_PLUGIN_ICONS)
            .map(|i| format!(r#""i{i}":"ikony/a.svg""#))
            .collect();
        let e = with(
            &format!(
                r#"{{"api":3,"script":"plugin.js","icons":{{{}}}}}"#,
                many.join(",")
            ),
            svg,
        )
        .unwrap_err();
        assert!(e.to_string().contains("najwięcej"));
    }

    #[test]
    fn protocol_icons_and_links_are_checked() {
        let with = |extra: &str, icon: &[u8]| {
            let m = manifest(&format!(
                r#"{{"api":1,"module":"gg.wasm","protocol":{{"name":"N","domain":"n",
                    "login":{{"label":"L"}}{extra}}}}}"#
            ));
            let mut files = wasm_files();
            files.0.insert("i.svg".into(), icon.to_vec());
            files.0.insert("i.png".into(), icon.to_vec());
            load(&m, &files).map(|(p, _)| p.protocol.unwrap())
        };
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg"><use href="#a"/></svg>"##;
        let p = with(
            r#","icons":{"available":"i.svg"},"links":{"register":"https://login.example.pl/r?x=1"}"#,
            svg,
        )
        .unwrap();
        assert_eq!(p.icons["available"], "i.svg");
        assert_eq!(p.links["register"], "https://login.example.pl/r?x=1");
        let png = b"\x89PNG\r\n\x1a\nreszta";
        assert!(with(r#","icons":{"busy":"i.png"}"#, png).is_ok());
        for (extra, icon) in [
            (r#","icons":{"zly":"i.svg"}"#, &svg[..]),
            (r#","icons":{"available":"i.gif"}"#, svg),
            (r#","icons":{"available":"brak.svg"}"#, svg),
            (r#","icons":{"available":"i.png"}"#, svg),
            (
                r#","icons":{"available":"i.svg"}"#,
                b"<svg><script>x()</script></svg>",
            ),
            (
                r#","icons":{"available":"i.svg"}"#,
                br#"<svg><image href="https://x.pl/a.png"/></svg>"#,
            ),
            (
                r#","icons":{"available":"i.svg"}"#,
                br#"<svg><use xlink:href='a.svg#b'/></svg>"#,
            ),
            (r#","icons":{"available":"i.svg"}"#, b"nie obrazek"),
            (r#","links":{"zly":"https://a.pl/"}"#, svg),
            (r#","links":{"register":"http://a.pl/"}"#, svg),
            (r#","links":{"register":"https://10.0.0.1/"}"#, svg),
            (r#","links":{"register":"https://localhost/"}"#, svg),
            (r#","links":{"register":"https://a.pl/x\"onclick"}"#, svg),
            (r#","links":{"register":"https://a.pl/ x"}"#, svg),
        ] {
            assert!(with(extra, icon).is_err(), "{extra}");
        }
        let localhost = manifest(
            r#"{"api":1,"module":"gg.wasm","protocol":{"name":"N","domain":"localhost","login":{"label":"L"}}}"#,
        );
        assert!(load(&localhost, &wasm_files()).is_err());
    }

    #[test]
    fn broken_protocol_plugins_are_rejected() {
        let wasm = wasm_files();
        let proto = r#""protocol":{"name":"N","domain":"n","login":{"label":"L"}}"#;
        for (plugin, why) in [
            (
                r#"{"api":1,"script":"plugin.js","module":"gg.wasm"}"#.to_owned(),
                "albo",
            ),
            (r#"{"api":1,"module":"gg.wasm"}"#.to_owned(), "protocol"),
            (
                format!(r#"{{"api":2,"module":"gg.wasm","permissions":["contacts.read"],{proto}}}"#),
                "nie może prosić",
            ),
            (
                r#"{"api":1,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"invisible":true}}"#.to_owned(),
                "invisible",
            ),
            (
                r#"{"api":1,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"directory":true}}"#.to_owned(),
                "directory",
            ),
            (
                r#"{"api":2,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"limits":{"message":10}}}"#.to_owned(),
                "limits",
            ),
            (
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"limits":{"message":0}}}"#.to_owned(),
                "limits.message",
            ),
            (
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"limits":{"description":2000}}}"#.to_owned(),
                "limits.description",
            ),
            (
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"limits":{"obrazki":1}}}"#.to_owned(),
                "",
            ),
            (
                r#"{"api":2,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"features":["rooms"]}}"#.to_owned(),
                "features wymaga",
            ),
            (
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"features":["teleport"]}}"#.to_owned(),
                "nieznana funkcja",
            ),
            (
                r#"{"api":2,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"uri":"gg"}}"#.to_owned(),
                "wymagają API",
            ),
            (
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"uri":"xmpp"}}"#.to_owned(),
                "protocol.uri",
            ),
            (
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"uri":"G G"}}"#.to_owned(),
                "protocol.uri",
            ),
            (
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"copy":"numer"}}"#.to_owned(),
                "protocol.copy",
            ),
            (format!(r#"{{"api":1,"script":"plugin.js",{proto}}}"#), "tylko dla wtyczki WASM"),
            (
                format!(r#"{{"api":1,"module":"gg.wasm","permissions":["notify"],{proto}}}"#),
                "tylko o uprawnienie",
            ),
            (
                format!(r#"{{"api":1,"module":"gg.wasm","permissions":["network"],{proto}}}"#),
                "razem",
            ),
            (
                format!(
                    r#"{{"api":1,"module":"gg.wasm","commands":[{{"id":"a","label":"A","place":"program"}}],{proto}}}"#
                ),
                "wymagają API 2",
            ),
            (
                r#"{"api":1,"module":"gg.wasm","protocol":{"name":"N","domain":"g.g","login":{"label":"L"}}}"#.to_owned(),
                "domain",
            ),
            (
                r#"{"api":1,"module":"gg.wasm","permissions":["network"],"protocol":{"name":"N","domain":"n","login":{"label":"L"},"network":[{"host":"10.0.0.1","port":80}]}}"#.to_owned(),
                "zły adres",
            ),
            (
                r#"{"api":1,"module":"gg.wasm","permissions":["network"],"protocol":{"name":"N","domain":"n","login":{"label":"L"},"network":[{"host":"*.pl","port":80}]}}"#.to_owned(),
                "zły adres",
            ),
            (
                r#"{"api":1,"module":"gg.exe",
                "protocol":{"name":"N","domain":"n","login":{"label":"L"}}}"#.to_owned(),
                ".wasm",
            ),
            (
                r#"{"api":1,"script":"plugin.js","permissions":["network"]}"#.to_owned(),
                "protokołowej",
            ),
            (
                r#"{"api":2,"module":"gg.wasm","permissions":["network"],"protocol":{"name":"N","domain":"n","login":{"label":"L"},"lan":[34074]}}"#.to_owned(),
                "protocol.lan wymaga API",
            ),
            (
                r#"{"api":3,"module":"gg.wasm","protocol":{"name":"N","domain":"n","login":{"label":"L"},"lan":[34074]}}"#.to_owned(),
                "protocol.lan wymaga uprawnienia",
            ),
            (
                r#"{"api":3,"module":"gg.wasm","permissions":["network"],"protocol":{"name":"N","domain":"n","login":{"label":"L"},"lan":[80]}}"#.to_owned(),
                "od 1024",
            ),
            (
                r#"{"api":3,"module":"gg.wasm","permissions":["network"],"protocol":{"name":"N","domain":"n","login":{"label":"L"},"lan":[2000,2001,2002,2003,2004]}}"#.to_owned(),
                "najwięcej 4",
            ),
        ] {
            let files: &dyn Files = if plugin.contains("plugin.js") && !plugin.contains("module") {
                &files(b"1;")
            } else {
                &wasm
            };
            let e = load(&manifest(&plugin), files).unwrap_err().to_string();
            assert!(e.contains(why), "{plugin}: {e}");
        }
    }

    /// Od 0.9.20: `ui.windows` (tylko wtyczki JS API 3) i `opens` – widok polecenia.
    #[test]
    fn api3_windows_and_opens() {
        let load = |opens: &str, plugin: &str| {
            let m = Manifest::parse(
                format!(
                    r#"{{"format":1,"kind":"plugin","id":"p","name":"P",{opens}"plugin":{plugin}}}"#
                )
                .as_bytes(),
            )
            .unwrap();
            super::load(&m, &files(b"1")).map(|(p, _)| p)
        };
        let js = |api: u32, perms: &str| {
            format!(
                r#"{{"api":{api},"script":"plugin.js","permissions":[{perms}],
                    "commands":[{{"id":"ust","label":"Ustawienia","place":"program"}}]}}"#
            )
        };
        let ok = load(r#""opens":{"ust":"glowny"},"#, &js(3, r#""ui.windows""#)).unwrap();
        assert_eq!(ok.permissions, [Permission::UiWindows]);
        assert_eq!(ok.commands[0].opens.as_ref().unwrap().view, "glowny");
        let own = load(
            r#""opens":{"ust":{"view":"glowny","window":{"mode":"own","width":700}}},"#,
            &js(3, r#""ui.windows""#),
        )
        .unwrap();
        let w = own.commands[0].opens.clone().unwrap().window.unwrap();
        assert_eq!(
            (w.mode, w.width, w.height),
            (OpensMode::Own, Some(700), None)
        );
        for (opens, plugin) in [
            ("", js(2, r#""ui.windows""#)),
            (r#""opens":{"ust":"glowny"},"#, js(3, "")),
            (r#""opens":{"inne":"glowny"},"#, js(3, r#""ui.windows""#)),
            (r#""opens":{"ust":"../x"},"#, js(3, r#""ui.windows""#)),
            (
                r#""opens":{"ust":{"view":"glowny","window":{"mode":"x"}}},"#,
                js(3, r#""ui.windows""#),
            ),
            (r#""opens":["ust"],"#, js(3, r#""ui.windows""#)),
        ] {
            assert!(load(opens, &plugin).is_err(), "{opens} {plugin}");
        }
    }
}
