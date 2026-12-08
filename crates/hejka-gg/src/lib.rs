//! Protokół Gadu-Gadu (GG 11) dla wtyczki protokołowej Hejka IM – wzór: wtyczka sieci GG
//! wbudowana w AQQ 3.0 (`GGNet.dll`, klient „11.0.26.8983”). Skrzynka nie robi wejścia/wyjścia:
//! [`Client`] dostaje [`Input`] (polecenia programu, dane z gniazd, zegary) i oddaje
//! [`Output`] (gniazda do otwarcia, bajty do wysłania, zdarzenia dla programu). Gniazda
//! i zegary obsługuje wykonawca wtyczek w rdzeniu (`hejka-wasm`), a moduł `abi` tłumaczy to na
//! wiadomości JSON protokołu wtyczek. Dzięki temu cały protokół jest testowany natywnie.
//!
//! Zakres: logowanie GG 11 (skrót SHA-1, TLS), lista kontaktów z serwera (GG 10, tylko odczyt),
//! stany i opisy w obie strony, wiadomości, powiadomienie o pisaniu, ping i ponawianie.

pub mod abi;
pub mod contacts;
pub mod packet;
pub mod proto;
pub mod sha1;
#[cfg(feature = "testserver")]
pub mod testserver;
pub mod text;
#[cfg(target_arch = "wasm32")]
mod wasm;

use std::io::Read;

use packet::{Decoder, Packet, status as st};
use serde::{Deserialize, Serialize};

/// Serwer katalogu (hub) – podaje adres serwera GG dla numeru.
pub const HUB_HOST: &str = "appmsg.gadu-gadu.pl";
pub const HUB_PORT: u16 = 80;
/// Najdłużej czekamy na zalogowanie (hub, połączenie, logowanie).
pub const CONNECT_TIMEOUT_MS: u64 = 30_000;
/// Co ile wysyłamy ping (serwer rozłącza po kilku minutach ciszy).
pub const PING_MS: u64 = 60_000;
/// Kolejne przerwy przed ponowieniem połączenia (sekundy).
const RETRY_S: [u64; 6] = [5, 10, 30, 60, 120, 300];
/// Największa odpowiedź huba.
const MAX_HUB: usize = 16 * 1024;
/// Największa rozpakowana lista kontaktów.
const MAX_LIST: u64 = 4 * 1024 * 1024;

const TIMER_CONNECT: u32 = 1;
const TIMER_PING: u32 = 2;
const TIMER_RETRY: u32 = 3;

/// Stan (dostępność) w nazwach programu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Available,
    Chatty,
    Away,
    ExtendedAway,
    Busy,
    Unavailable,
}

impl Status {
    /// Kod GG; z opisem – odmiana „z opisem”. GG nie ma stanu „Nieobecny” – jest „Zaraz wracam”.
    pub fn code(self, described: bool) -> u32 {
        let (plain, descr) = match self {
            Status::Available => (st::AVAIL, st::AVAIL_DESCR),
            Status::Chatty => (st::FFC, st::FFC_DESCR),
            Status::Away | Status::ExtendedAway => (st::BUSY, st::BUSY_DESCR),
            Status::Busy => (st::DND, st::DND_DESCR),
            Status::Unavailable => (st::NOT_AVAIL, st::NOT_AVAIL_DESCR),
        };
        if described { descr } else { plain }
    }

    /// Stan kontaktu z kodu GG (niższy bajt; wyższe to flagi).
    pub fn from_code(code: u32) -> Status {
        match code & 0xff {
            st::AVAIL | st::AVAIL_DESCR => Status::Available,
            st::FFC | st::FFC_DESCR => Status::Chatty,
            st::BUSY | st::BUSY_DESCR => Status::Away,
            st::DND | st::DND_DESCR => Status::Busy,
            _ => Status::Unavailable,
        }
    }
}

/// Serwer podany ręcznie (zamiast huba) – np. serwer testowy na tym komputerze.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub host: String,
    pub port: u16,
}

impl Server {
    fn is_local(&self) -> bool {
        self.host == "localhost"
            || self
                .host
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    }
}

/// Wejście klienta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Connect {
        uin: u32,
        password: String,
        status: Status,
        description: String,
        server: Option<Server>,
    },
    SetStatus {
        status: Status,
        description: String,
    },
    SendMessage {
        to: u32,
        body: String,
    },
    Typing {
        to: u32,
        composing: bool,
    },
    Disconnect,
    SocketOpen(u32),
    SocketData(u32, Vec<u8>),
    SocketClosed(u32, Option<String>),
    Timer(u32),
}

/// Stan połączenia dla programu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Connection {
    Connecting,
    Online,
    Retrying { reason: String, retry_in_s: u64 },
    AuthFailed { reason: String },
    Closed,
}

/// Kontakt listy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterEntry {
    pub uin: u32,
    pub name: String,
    pub groups: Vec<String>,
}

/// Wyjście klienta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    Open {
        socket: u32,
        host: String,
        port: u16,
        tls: bool,
    },
    Send {
        socket: u32,
        data: Vec<u8>,
    },
    Close {
        socket: u32,
    },
    SetTimer {
        timer: u32,
        ms: u64,
    },
    ClearTimer {
        timer: u32,
    },
    Connection(Connection),
    Roster(Vec<RosterEntry>),
    Presence {
        uin: u32,
        status: Status,
        description: String,
    },
    Message {
        from: u32,
        body: String,
    },
    Typing {
        from: u32,
        composing: bool,
    },
    Error(String),
    Log(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Bez połączenia (przed startem, po rozłączeniu, po odrzuceniu hasła).
    Idle,
    /// Zapytanie do huba.
    Hub,
    /// Połączenie z serwerem GG: czekamy na ziarno.
    Welcome,
    /// Wysłane logowanie.
    Login,
    Online,
    /// Czekamy na ponowienie.
    Waiting,
}

#[derive(Debug, Clone)]
struct Account {
    uin: u32,
    password: String,
    server: Option<Server>,
}

/// Klient GG jednego konta.
pub struct Client {
    phase: Phase,
    account: Option<Account>,
    status: Status,
    description: String,
    socket: u32,
    next_socket: u32,
    hub: Vec<u8>,
    decoder: Decoder,
    seq: u32,
    attempt: usize,
    /// Kontakty z listy serwera: (numer, zablokowany).
    list: Vec<(u32, bool)>,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

impl Client {
    pub fn new() -> Self {
        Self {
            phase: Phase::Idle,
            account: None,
            status: Status::Available,
            description: String::new(),
            socket: 0,
            next_socket: 0,
            hub: Vec::new(),
            decoder: Decoder::default(),
            seq: 0,
            attempt: 0,
            list: Vec::new(),
        }
    }

    pub fn is_online(&self) -> bool {
        self.phase == Phase::Online
    }

    pub fn handle(&mut self, input: Input) -> Vec<Output> {
        let mut out = Vec::new();
        match input {
            Input::Connect {
                uin,
                password,
                status,
                description,
                server,
            } => {
                if self.phase != Phase::Idle && self.phase != Phase::Waiting {
                    return out;
                }
                self.account = Some(Account {
                    uin,
                    password,
                    server,
                });
                self.status = if status == Status::Unavailable {
                    Status::Available
                } else {
                    status
                };
                self.description = description;
                self.attempt = 0;
                self.start(&mut out);
            }
            Input::SetStatus {
                status,
                description,
            } => self.set_status(status, description, &mut out),
            Input::SendMessage { to, body } => {
                if self.phase != Phase::Online {
                    out.push(Output::Error("Brak połączenia z serwerem GG".into()));
                } else if to == 0 {
                    out.push(Output::Error("Nieprawidłowy numer GG".into()));
                } else {
                    self.seq = self.seq.wrapping_add(1);
                    out.push(self.send(packet::send_message(to, self.seq, &body)));
                }
            }
            Input::Typing { to, composing } => {
                if self.phase == Phase::Online && to != 0 {
                    out.push(self.send(packet::typing(to, u16::from(composing))));
                }
            }
            Input::Disconnect => self.disconnect(&mut out),
            Input::SocketOpen(s) if s == self.socket => self.on_open(&mut out),
            Input::SocketData(s, data) if s == self.socket => self.on_data(&data, &mut out),
            Input::SocketClosed(s, err) if s == self.socket => self.on_closed(err, &mut out),
            Input::Timer(t) => self.on_timer(t, &mut out),
            // Zdarzenia starych gniazd – po ponowieniu albo rozłączeniu.
            Input::SocketOpen(_) | Input::SocketData(..) | Input::SocketClosed(..) => {}
        }
        out
    }

    fn send(&self, data: Vec<u8>) -> Output {
        Output::Send {
            socket: self.socket,
            data,
        }
    }

    fn open(&mut self, host: &str, port: u16, tls: bool, out: &mut Vec<Output>) {
        self.next_socket = self.next_socket.wrapping_add(1).max(1);
        self.socket = self.next_socket;
        self.decoder.clear();
        out.push(Output::Open {
            socket: self.socket,
            host: host.to_owned(),
            port,
            tls,
        });
    }

    fn close_socket(&mut self, out: &mut Vec<Output>) {
        if self.socket != 0 {
            out.push(Output::Close {
                socket: self.socket,
            });
            self.socket = 0;
        }
    }

    fn start(&mut self, out: &mut Vec<Output>) {
        let Some(acc) = self.account.clone() else {
            return;
        };
        out.push(Output::Connection(Connection::Connecting));
        out.push(Output::SetTimer {
            timer: TIMER_CONNECT,
            ms: CONNECT_TIMEOUT_MS,
        });
        match &acc.server {
            Some(server) => {
                self.phase = Phase::Welcome;
                self.open(&server.host, server.port, !server.is_local(), out);
            }
            None => {
                self.phase = Phase::Hub;
                self.hub.clear();
                self.open(HUB_HOST, HUB_PORT, false, out);
            }
        }
    }

    /// Połączenie przerwane bez naszej woli: ponowienie po przerwie.
    fn retry(&mut self, reason: String, out: &mut Vec<Output>) {
        self.close_socket(out);
        out.push(Output::ClearTimer {
            timer: TIMER_CONNECT,
        });
        out.push(Output::ClearTimer { timer: TIMER_PING });
        let delay = RETRY_S[self.attempt.min(RETRY_S.len() - 1)];
        self.attempt += 1;
        self.phase = Phase::Waiting;
        out.push(Output::Connection(Connection::Retrying {
            reason,
            retry_in_s: delay,
        }));
        out.push(Output::SetTimer {
            timer: TIMER_RETRY,
            ms: delay * 1000,
        });
    }

    /// Koniec bez ponawiania.
    fn stop(&mut self, out: &mut Vec<Output>, conn: Connection) {
        self.close_socket(out);
        for timer in [TIMER_CONNECT, TIMER_PING, TIMER_RETRY] {
            out.push(Output::ClearTimer { timer });
        }
        self.phase = Phase::Idle;
        self.account = None;
        out.push(Output::Connection(conn));
        if !matches!(out.last(), Some(Output::Connection(Connection::Closed))) {
            out.push(Output::Connection(Connection::Closed));
        }
    }

    fn disconnect(&mut self, out: &mut Vec<Output>) {
        if self.phase == Phase::Idle {
            return;
        }
        if self.phase == Phase::Online {
            let d = self.description.clone();
            out.push(self.send(packet::new_status(
                Status::Unavailable.code(!d.is_empty()),
                &d,
            )));
        }
        self.stop(out, Connection::Closed);
    }

    fn set_status(&mut self, status: Status, description: String, out: &mut Vec<Output>) {
        self.description = description;
        if status == Status::Unavailable {
            self.disconnect(out);
            return;
        }
        self.status = status;
        if self.phase == Phase::Online {
            let d = self.description.clone();
            out.push(self.send(packet::new_status(status.code(!d.is_empty()), &d)));
        }
    }

    fn on_open(&mut self, out: &mut Vec<Output>) {
        if self.phase != Phase::Hub {
            return;
        }
        let Some(acc) = &self.account else { return };
        let req = format!(
            "GET /appsvc/appmsg_ver11.asp?tls=1&fmnumber={}&fmt=2&lastmsg=0&version={}&age=2&gender=1 HTTP/1.0\r\n\
             Connection: close\r\nHost: {HUB_HOST}\r\n\r\n",
            acc.uin,
            packet::CLIENT_VERSION
        );
        out.push(self.send(req.into_bytes()));
    }

    fn on_data(&mut self, data: &[u8], out: &mut Vec<Output>) {
        if self.phase == Phase::Hub {
            if self.hub.len() + data.len() > MAX_HUB {
                return self.retry("Zbyt długa odpowiedź serwera katalogu GG".into(), out);
            }
            self.hub.extend_from_slice(data);
            return;
        }
        self.decoder.push(data);
        loop {
            match self.decoder.next_packet() {
                Ok(Some(p)) => {
                    self.on_packet(p, out);
                    if self.phase == Phase::Idle || self.phase == Phase::Waiting {
                        return;
                    }
                }
                Ok(None) => return,
                Err(_) => {
                    return self.retry("Serwer GG przysłał za duży pakiet".into(), out);
                }
            }
        }
    }

    fn on_closed(&mut self, err: Option<String>, out: &mut Vec<Output>) {
        self.socket = 0;
        if self.phase == Phase::Hub && err.is_none() {
            return self.hub_reply(out);
        }
        let reason = match err {
            Some(e) => format!("Połączenie z serwerem GG przerwane: {e}"),
            None => "Serwer GG zamknął połączenie".into(),
        };
        if matches!(self.phase, Phase::Idle | Phase::Waiting) {
            return;
        }
        self.retry(reason, out);
    }

    fn hub_reply(&mut self, out: &mut Vec<Output>) {
        match parse_hub(&self.hub) {
            Ok((host, port)) => {
                self.phase = Phase::Welcome;
                self.open(&host, port, true, out);
            }
            Err(e) => self.retry(e, out),
        }
    }

    fn on_timer(&mut self, timer: u32, out: &mut Vec<Output>) {
        match timer {
            TIMER_CONNECT if matches!(self.phase, Phase::Hub | Phase::Welcome | Phase::Login) => {
                self.retry("Serwer GG nie odpowiada".into(), out);
            }
            TIMER_PING if self.phase == Phase::Online => {
                out.push(self.send(packet::ping()));
                out.push(Output::SetTimer {
                    timer: TIMER_PING,
                    ms: PING_MS,
                });
            }
            TIMER_RETRY if self.phase == Phase::Waiting => self.start(out),
            _ => {}
        }
    }

    fn on_packet(&mut self, p: Packet, out: &mut Vec<Output>) {
        match (self.phase, p.kind) {
            (Phase::Welcome, packet::WELCOME) => {
                let (Some(seed), Some(acc)) = (packet::read_welcome(&p.body), &self.account) else {
                    return self.retry("Błędne powitanie serwera GG".into(), out);
                };
                let hash = sha1::login_hash(&acc.password, seed);
                let d = self.description.clone();
                let login = packet::login105(acc.uin, &hash, self.status.code(!d.is_empty()), &d);
                out.push(self.send(login));
                self.phase = Phase::Login;
            }
            (Phase::Login, packet::LOGIN110_OK) => {
                self.phase = Phase::Online;
                self.attempt = 0;
                out.push(Output::ClearTimer {
                    timer: TIMER_CONNECT,
                });
                out.push(Output::Connection(Connection::Online));
                out.push(Output::SetTimer {
                    timer: TIMER_PING,
                    ms: PING_MS,
                });
                out.push(self.send(packet::userlist_get()));
            }
            (Phase::Login, packet::LOGIN_FAILED | packet::LOGIN_HASH_TYPE_INVALID) => {
                self.stop(
                    out,
                    Connection::AuthFailed {
                        reason: "Serwer GG odrzucił numer albo hasło".into(),
                    },
                );
            }
            (_, packet::DISCONNECTING) => {
                out.push(Output::Error(
                    "Serwer GG zakończył połączenie. Możliwe przyczyny: zalogowanie tym numerem \
                     w innym miejscu albo zbyt wiele prób z błędnym hasłem."
                        .into(),
                ));
                self.stop(out, Connection::Closed);
            }
            (Phase::Online, packet::USERLIST100_REPLY) => self.on_userlist(&p.body, out),
            (Phase::Online, packet::STATUS80 | packet::NOTIFY_REPLY80) => {
                for s in packet::read_statuses(&p.body) {
                    out.push(Output::Presence {
                        uin: s.uin,
                        status: Status::from_code(s.status),
                        description: s.description,
                    });
                }
            }
            (Phase::Online, packet::RECV_MSG110 | packet::RECV_OWN_MSG110) => {
                let Some(m) = packet::read_message(&p.body) else {
                    return out.push(Output::Log("Nieczytelna wiadomość GG".into()));
                };
                out.push(self.send(packet::ack_message(m.seq)));
                // Wiadomości wysłane z innego miejsca (własne) – na razie tylko potwierdzane.
                if p.kind == packet::RECV_MSG110
                    && let Some(from) = m.sender
                {
                    out.push(Output::Message { from, body: m.text });
                }
            }
            (Phase::Online, packet::TYPING_NOTIFICATION) => {
                if let Some((from, len)) = packet::read_typing(&p.body) {
                    out.push(Output::Typing {
                        from,
                        composing: len > 0,
                    });
                }
            }
            // Pozostałe pakiety (opcje, informacje o koncie, ping, potwierdzenia) – bez reakcji.
            _ => {}
        }
    }

    fn on_userlist(&mut self, body: &[u8], out: &mut Vec<Output>) {
        let Some(reply) = packet::read_userlist_reply(body) else {
            return;
        };
        // 0x00 – lista w odpowiedzi; inne (aktualna, przyjęta, odrzucona) – bez treści.
        if reply.kind == 0x00 {
            let mut xml = String::new();
            let ok = reply.format == 0x02
                && flate2::read::ZlibDecoder::new(reply.data)
                    .take(MAX_LIST)
                    .read_to_string(&mut xml)
                    .is_ok();
            if !ok {
                out.push(Output::Error(
                    "Nie udało się odczytać listy kontaktów GG z serwera".into(),
                ));
            }
            let entries = contacts::parse(&xml);
            self.list = entries.iter().map(|e| (e.uin, e.ignored)).collect();
            out.push(Output::Roster(
                entries
                    .into_iter()
                    .filter(|e| !e.ignored)
                    .map(|e| RosterEntry {
                        uin: e.uin,
                        name: e.name,
                        groups: e.groups,
                    })
                    .collect(),
            ));
        }
        let list: Vec<(u32, u8)> = self
            .list
            .iter()
            .map(|(uin, ignored)| {
                (
                    *uin,
                    if *ignored {
                        packet::USER_BLOCKED
                    } else {
                        packet::USER_NORMAL
                    },
                )
            })
            .collect();
        for p in packet::notify(&list) {
            out.push(self.send(p));
        }
    }
}

/// Odpowiedź huba: `HTTP/1.x 200`, a w treści `0 0 adres:port nazwa`.
pub fn parse_hub(raw: &[u8]) -> Result<(String, u16), String> {
    let text = String::from_utf8_lossy(raw);
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or("Niepełna odpowiedź serwera katalogu GG")?;
    let ok = head
        .lines()
        .next()
        .is_some_and(|l| l.starts_with("HTTP/1.") && l.split_whitespace().nth(1) == Some("200"));
    if !ok {
        return Err("Serwer katalogu GG odpowiedział błędem".into());
    }
    let tokens: Vec<&str> = body
        .lines()
        .next()
        .unwrap_or("")
        .split_whitespace()
        .collect();
    let port = tokens
        .get(2)
        .and_then(|a| a.rsplit_once(':'))
        .and_then(|(_, p)| p.parse::<u16>().ok())
        .filter(|p| *p != 0);
    let host = tokens.get(3).filter(|h| {
        h.len() <= 253
            && h.contains('.')
            && h.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    });
    match (port, host) {
        (Some(port), Some(host)) => Ok((host.to_ascii_lowercase(), port)),
        _ => Err("Serwer katalogu GG nie podał adresu serwera".into()),
    }
}

#[cfg(test)]
mod tests;
