//! Połączenie Jabber/XMPP jednego konta. Działa jako zadanie tokio sterowane kanałami:
//! aplikacja wysyła [`Command`], odbiera [`Event`]; nie zależy od interfejsu.
//!
//! Łączenie i ponawianie jest własne (`connect.rs`), nie domyślne z `tokio-xmpp`: tamto ponawia
//! w nieskończoność bez informacji o przyczynie. Tu użytkownik widzi „łączę”, „ponawiam za N s
//! (powód)”, a złe hasło kończy próby, żeby serwer nie zablokował konta.

mod connect;
pub mod console;
mod session;
#[cfg(feature = "testserver")]
pub mod testserver;
mod vcard;

use std::fmt;
use std::net::IpAddr;
use std::time::Duration;

use hejka_core::account::Secret;
use hejka_core::contact::{Availability, ChatState, Contact};
use hejka_core::jid;
use hejka_core::room::{Affiliation, Form, Occupant};
use hejka_core::vcard::VCard;
use tokio::sync::mpsc;

/// Domyślny port XMPP klient–serwer.
pub const DEFAULT_PORT: u16 = 5222;

/// Gdzie szukać serwera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Server {
    /// Z rekordów DNS SRV domeny konta (z zapasowym portem 5222).
    Auto,
    /// Podany ręcznie.
    Host { host: String, port: u16 },
}

/// Sposób zabezpieczenia połączenia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Security {
    /// STARTTLS na zwykłym porcie (domyślnie).
    StartTls,
    /// TLS od początku połączenia (XEP-0368, zwykle port 5223).
    DirectTls,
    /// Bez szyfrowania – wyłącznie z serwerem na tym komputerze (testy).
    PlainLocal,
}

/// Dane połączenia jednego konta.
#[derive(Debug, Clone)]
pub struct Config {
    /// Adres konta bez zasobu, np. `jan@example.org`.
    pub jid: String,
    pub password: Secret,
    pub resource: String,
    /// Priorytet obecności (−128…127).
    pub priority: i8,
    pub server: Server,
    pub security: Security,
}

/// Błąd danych połączenia – tekst do pokazania użytkownikowi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Sprawdza dane i zwraca je znormalizowane. Wołane przez [`spawn`].
    pub fn validate(mut self) -> Result<Self, ConfigError> {
        let err = |e: jid::JidError| ConfigError(e.to_string());
        self.jid = jid::normalize_bare(&self.jid).map_err(err)?;
        jid::check_resource(&self.resource).map_err(err)?;
        if self.password.is_empty() {
            return Err(ConfigError("Podaj hasło konta".into()));
        }
        if let Server::Host { host, port } = &mut self.server {
            if *port == 0 {
                return Err(ConfigError("Port musi być liczbą od 1 do 65535".into()));
            }
            *host = match host.trim().trim_matches(['[', ']']).parse::<IpAddr>() {
                Ok(ip) => ip.to_string(),
                Err(_) => jid::normalize_domain(host.trim()).map_err(err)?,
            };
        }
        if self.security == Security::PlainLocal && !self.is_local_server() {
            return Err(ConfigError(
                "Połączenie bez szyfrowania jest dozwolone tylko z serwerem na tym komputerze"
                    .into(),
            ));
        }
        Ok(self)
    }

    fn is_local_server(&self) -> bool {
        match &self.server {
            Server::Auto => false,
            Server::Host { host, .. } => {
                host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
            }
        }
    }
}

/// Polecenia dla połączenia.
#[derive(Debug, Clone)]
pub enum Command {
    /// Zmiana własnego stanu i opisu. `Unavailable` rozłącza (jak wyjście z sieci).
    SetPresence {
        availability: Availability,
        status: String,
    },
    /// Wiadomość do kontaktu (adres bez zasobu albo pełny), ze stanem rozmowy „aktywny”.
    SendMessage { to: String, body: String },
    /// Stan pisania dla rozmówcy (XEP-0085).
    SendChatState { to: String, state: ChatState },
    /// Dodanie kontaktu do listy na serwerze i prośba o autoryzację.
    AddContact {
        jid: String,
        name: Option<String>,
        groups: Vec<String>,
    },
    /// Zmiana nazwy albo grup kontaktu na serwerze.
    UpdateContact {
        jid: String,
        name: Option<String>,
        groups: Vec<String>,
    },
    /// Usunięcie kontaktu z listy na serwerze (razem z autoryzacjami).
    RemoveContact { jid: String },
    /// Ponowna prośba o autoryzację (zgodę na widzenie stanu kontaktu).
    RequestAuthorization { jid: String },
    /// Odpowiedź na prośbę kontaktu albo cofnięcie autoryzacji: `grant` – kontakt widzi nasz stan.
    Authorize { jid: String, grant: bool },
    /// Konsola XML otwarta albo zamknięta (strofy jako [`Event::Xml`]).
    SetConsole(bool),
    /// Strofa wpisana w konsoli (sprawdzana: [`console::parse_raw`]).
    SendRaw(String),
    /// Pobranie wizytówki; `None` – własnej.
    RequestVCard { jid: Option<String> },
    /// Zapis własnej wizytówki (pola są oczyszczane przed wysłaniem).
    PublishVCard(Box<VCard>),
    /// Pobranie listy zablokowanych (XEP-0191).
    RequestBlocklist,
    /// Zablokowanie (`block`) albo odblokowanie adresów.
    SetBlocked { jids: Vec<String>, block: bool },
    /// Wejście do pokoju (albo utworzenie nowego). `history` – ostatnie wiadomości z serwera.
    JoinRoom {
        room: String,
        nick: String,
        password: Option<Secret>,
        history: bool,
    },
    /// Wyjście z pokoju.
    LeaveRoom { room: String },
    /// Wiadomość do wszystkich w pokoju.
    SendRoomMessage { room: String, body: String },
    /// Zmiana tematu pokoju.
    SetRoomSubject { room: String, subject: String },
    /// Pobranie formularza konfiguracji pokoju (właściciel).
    RequestRoomConfig { room: String },
    /// Zapis konfiguracji: pary `(pole, wartości)` sprawdzane z pobranym formularzem. Bez
    /// pobranego formularza wysyłany jest pusty – pokój z ustawieniami domyślnymi.
    SubmitRoomConfig {
        room: String,
        answer: Vec<(String, Vec<String>)>,
    },
    /// Lista osób z daną przynależnością (zakładka „Powiązania”).
    RequestAffiliations { room: String },
    /// Nadanie przynależności (`None` – odebranie).
    SetAffiliation {
        room: String,
        jid: String,
        affiliation: Affiliation,
    },
    /// Zniszczenie pokoju (właściciel).
    DestroyRoom { room: String, reason: String },
    /// Zaproszenie do pokoju (przez pokój, XEP-0045 §7.8.2).
    InviteToRoom {
        room: String,
        jid: String,
        reason: String,
    },
    /// Zakończenie połączenia.
    Disconnect,
}

/// Zdarzenia połączenia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Trwa próba połączenia (także po utracie połączenia).
    Connecting,
    /// Próba się nie udała; kolejna za `retry_in`.
    Retrying { reason: String, retry_in: Duration },
    /// Serwer odrzucił hasło albo nazwę – połączenie zakończone, bez ponawiania.
    AuthFailed { reason: String },
    /// Zalogowano; `jid` – pełny adres nadany przez serwer.
    Online { jid: String },
    /// Pełna lista kontaktów (po zalogowaniu).
    Roster(Vec<Contact>),
    /// Zmiana jednego wpisu listy przysłana przez serwer; `None` – kontakt usunięty.
    RosterChanged {
        jid: String,
        contact: Option<Contact>,
    },
    /// Stan kontaktu (jednego zasobu).
    Presence {
        jid: String,
        resource: String,
        availability: Availability,
        status: String,
    },
    /// Wiadomość od kontaktu. `truncated` – treść przycięto do limitu.
    Message {
        from: String,
        resource: String,
        body: String,
        truncated: bool,
    },
    /// Rozmówca pisze, przerwał pisanie, zamknął rozmowę…
    ChatState {
        from: String,
        resource: String,
        state: ChatState,
    },
    /// Kontakt prosi o autoryzację (zgodę na widzenie naszego stanu).
    AuthorizationRequest { from: String },
    /// Kontakt cofnął albo odrzucił naszą autoryzację.
    AuthorizationRevoked { from: String },
    /// Strofa wysłana albo odebrana – tylko przy otwartej konsoli, hasła zamaskowane.
    Xml { incoming: bool, xml: String },
    /// Wizytówka (`jid` `None` – własna); pusta, gdy kontakt jej nie ma.
    VCard {
        jid: Option<String>,
        card: Box<VCard>,
    },
    /// Serwer zapisał własną wizytówkę.
    VCardSaved,
    /// Lista zablokowanych.
    Blocklist(Vec<String>),
    /// Zmiana listy zablokowanych przysłana przez serwer; `all` – odblokowano wszystkich.
    BlocklistChanged {
        blocked: Vec<String>,
        unblocked: Vec<String>,
        all: bool,
    },
    /// Weszliśmy do pokoju jako `nick`; `created` – pokój właśnie powstał (czeka na konfigurację).
    RoomJoined {
        room: String,
        nick: String,
        created: bool,
    },
    /// Uczestnik wszedł, zmienił stan albo wyszedł (`removed`); `new_nick` – zmiana pseudonimu.
    Occupant {
        room: String,
        occupant: Occupant,
        removed: bool,
        new_nick: Option<String>,
    },
    /// Nie jesteśmy już w pokoju (wyjście, wyrzucenie, zakaz, zniszczenie); `reason` – dla okna.
    RoomLeft { room: String, reason: String },
    /// Pokój odmówił (wejścia, wiadomości, zmiany) – tekst dla okna.
    RoomError { room: String, text: String },
    /// Wiadomość w pokoju; `nick` pusty – od samego pokoju; `time` – z serwera (historia).
    RoomMessage {
        room: String,
        nick: String,
        body: String,
        time: Option<i64>,
        truncated: bool,
    },
    /// Temat pokoju (`nick` – kto zmienił; pusty – pokój).
    RoomSubject {
        room: String,
        nick: String,
        subject: String,
    },
    /// Formularz konfiguracji pokoju.
    RoomConfig { room: String, form: Box<Form> },
    /// Serwer przyjął konfigurację.
    RoomConfigSaved { room: String },
    /// Lista przynależności jednego rodzaju.
    RoomAffiliations {
        room: String,
        affiliation: Affiliation,
        jids: Vec<String>,
    },
    /// Zaproszenie do pokoju.
    RoomInvitation {
        room: String,
        from: String,
        reason: String,
        password: Option<String>,
    },
    /// Błąd, który nie kończy połączenia.
    Error(String),
    /// Połączenie zakończone (na polecenie albo po [`Event::AuthFailed`]).
    Closed,
}

/// Uchwyt do wysyłania poleceń. Zamknięcie wszystkich uchwytów kończy połączenie.
#[derive(Debug, Clone)]
pub struct Handle {
    tx: mpsc::UnboundedSender<Command>,
}

impl Handle {
    /// Wysyła polecenie; `false`, gdy połączenie już się zakończyło.
    pub fn send(&self, cmd: Command) -> bool {
        self.tx.send(cmd).is_ok()
    }
}

/// Uruchamia połączenie na bieżącym środowisku tokio.
pub fn spawn(cfg: Config) -> Result<(Handle, mpsc::UnboundedReceiver<Event>), ConfigError> {
    let cfg = cfg.validate()?;
    connect::install_crypto_provider();
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
    let (ev_tx, ev_rx) = mpsc::unbounded_channel();
    let stream = connect::stanza_stream(&cfg)?;
    tokio::spawn(session::run(stream, cfg, cmd_rx, ev_tx));
    Ok((Handle { tx: cmd_tx }, ev_rx))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(server: Server, security: Security) -> Config {
        Config {
            jid: "Jan@Example.org".into(),
            password: Secret::new("x".into()).unwrap(),
            resource: "Hejka".into(),
            priority: 0,
            server,
            security,
        }
    }

    #[test]
    fn validate_normalizes() {
        let host = Server::Host {
            host: "XMPP.Example.org".into(),
            port: 5222,
        };
        let c = cfg(host, Security::StartTls).validate().unwrap();
        assert_eq!(c.jid, "Jan@example.org");
        assert_eq!(
            c.server,
            Server::Host {
                host: "xmpp.example.org".into(),
                port: 5222
            }
        );
        let v6 = Server::Host {
            host: "[::1]".into(),
            port: 5222,
        };
        assert!(cfg(v6, Security::PlainLocal).validate().is_ok());
    }

    #[test]
    fn plaintext_only_to_local_server() {
        assert!(cfg(Server::Auto, Security::PlainLocal).validate().is_err());
        let remote = Server::Host {
            host: "example.org".into(),
            port: 5222,
        };
        assert!(cfg(remote, Security::PlainLocal).validate().is_err());
        let local = Server::Host {
            host: "127.0.0.1".into(),
            port: 15222,
        };
        assert!(cfg(local, Security::PlainLocal).validate().is_ok());
    }

    #[test]
    fn rejects_bad_config() {
        let mut c = cfg(Server::Auto, Security::StartTls);
        c.password = Secret::default();
        assert!(c.validate().is_err());
        let zero = Server::Host {
            host: "example.org".into(),
            port: 0,
        };
        assert!(cfg(zero, Security::StartTls).validate().is_err());
        let mut c = cfg(Server::Auto, Security::StartTls);
        c.resource = String::new();
        assert!(c.validate().is_err());
    }
}
