//! Sesja konta obsługiwana przez wtyczkę protokołową. Działa jak połączenie z `hejka-xmpp`:
//! aplikacja dostaje [`Handle`] na polecenia i kanał [`Event`]ów, więc lista, rozmowy,
//! archiwum i powiadomienia działają bez osobnego kodu. Tu – tłumaczenie poleceń na zdarzenia
//! wtyczki, akcji wtyczki na zdarzenia konta oraz gniazda i zegary, które wtyczka zamawia.
//!
//! Granica danych: akcje wtyczki są obce. Gniazda – tylko do hostów i portów z opisu wtyczki
//! (`network` w `addon.json`) albo do serwera wpisanego przez użytkownika w koncie; bez
//! szyfrowania – tylko tam, gdzie opis na to pozwala, albo do serwera na tym komputerze.
//! Identyfikatory kontaktów, nazwy, opisy i treści są sprawdzane i przycinane.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use hejka_core::account::Secret;
use hejka_core::contact::{
    self, Availability, ChatState, Contact, MAX_CONTACTS, Subscription, clean_message, clean_status,
};
use hejka_xmpp::stream::{self, OpenError};
use hejka_xmpp::{Command, Event, Handle, Network};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::sandbox::{API, Instance, Limits, PluginError};

/// Najwięcej gniazd jednej sesji naraz.
pub const MAX_SOCKETS: usize = 4;
/// Najwięcej zegarów jednej sesji.
pub const MAX_TIMERS: usize = 16;
/// Kawałek danych z gniazda przekazywany wtyczce.
const READ_CHUNK: usize = 64 * 1024;
/// Najdłuższy tekst komunikatu wtyczki (błąd, powód rozłączenia).
const MAX_REASON: usize = 300;

/// Dozwolony cel połączenia: host (dokładnie albo `*.domena` – poddomeny) i port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allow {
    pub host: String,
    pub port: u16,
    /// Połączenie bez szyfrowania dozwolone (np. zapytanie HTTP do katalogu serwerów).
    pub plain: bool,
}

impl Allow {
    fn matches(&self, host: &str, port: u16) -> bool {
        if port != self.port {
            return false;
        }
        match self.host.strip_prefix("*.") {
            Some(suffix) => host
                .strip_suffix(suffix)
                .is_some_and(|rest| rest.ends_with('.') && rest.len() > 1),
            None => host == self.host,
        }
    }
}

/// Dane sesji.
#[derive(Clone)]
pub struct Config {
    /// Identyfikator, nazwa i wersja wtyczki (dla wtyczki i komunikatów).
    pub plugin: String,
    pub name: String,
    pub version: String,
    pub module: Arc<Vec<u8>>,
    /// Domena adresów sieci (np. `gg` – kontakt `12345@gg`).
    pub domain: String,
    /// Identyfikator konta w sieci (część przed `@`).
    pub login: String,
    pub password: Secret,
    /// Serwer wpisany przez użytkownika (zamiast domyślnego wtyczki).
    pub server: Option<(String, u16)>,
    pub allow: Vec<Allow>,
    pub network: Network,
    /// Wartości pól ustawień wtyczki.
    pub settings: Value,
    pub limits: Limits,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("plugin", &self.plugin)
            .field("login", &self.login)
            .field("server", &self.server)
            .finish_non_exhaustive()
    }
}

fn is_local(host: &str) -> bool {
    host == "localhost"
        || host
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

impl Config {
    /// Czy wolno otworzyć gniazdo; `Err` – powód odmowy.
    pub fn check_target(&self, host: &str, port: u16, tls: bool) -> Result<(), String> {
        if let Some((h, p)) = &self.server
            && h.eq_ignore_ascii_case(host)
            && *p == port
        {
            return if tls || is_local(host) {
                Ok(())
            } else {
                Err("bez szyfrowania tylko z serwerem na tym komputerze".into())
            };
        }
        match self.allow.iter().find(|a| a.matches(host, port)) {
            Some(a) if tls || a.plain => Ok(()),
            Some(_) => Err(format!("{host}:{port} – tylko połączenie szyfrowane")),
            None => Err(format!(
                "{host}:{port} spoza listy dozwolonych adresów wtyczki"
            )),
        }
    }
}

/// Identyfikator kontaktu w sieci wtyczki (część adresu przed `@`).
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

enum SocketEvent {
    Open(u32),
    Data(u32, Vec<u8>),
    Closed(u32, Option<String>),
    Untrusted(u32, Box<hejka_xmpp::CertInfo>),
}

struct Socket {
    tx: mpsc::UnboundedSender<Vec<u8>>,
    task: tokio::task::JoinHandle<()>,
}

struct Session {
    cfg: Config,
    instance: Instance,
    events: mpsc::UnboundedSender<Event>,
    sockets: HashMap<u32, Socket>,
    sock_tx: mpsc::Sender<SocketEvent>,
    timers: HashMap<u32, Instant>,
    closed: bool,
}

/// Kanał zdarzeń sesji (jak z `hejka_xmpp::spawn`).
pub type Events = mpsc::UnboundedReceiver<Event>;

/// Uruchamia sesję na bieżącym środowisku tokio. Błąd – moduł się nie wczytał.
pub fn spawn(cfg: Config) -> Result<(Handle, Events), PluginError> {
    let instance = Instance::new(&cfg.module, cfg.limits)?;
    let (handle, cmd_rx) = Handle::channel();
    let (ev_tx, ev_rx) = mpsc::unbounded_channel();
    tokio::spawn(run(cfg, instance, cmd_rx, ev_tx));
    Ok((handle, ev_rx))
}

fn event(name: &str, data: Value) -> Value {
    json!({ "api": API, "type": "event", "name": name, "data": data })
}

async fn run(
    cfg: Config,
    instance: Instance,
    mut cmd_rx: mpsc::UnboundedReceiver<Command>,
    events: mpsc::UnboundedSender<Event>,
) {
    let (sock_tx, mut sock_rx) = mpsc::channel(64);
    let mut s = Session {
        cfg,
        instance,
        events,
        sockets: HashMap::new(),
        sock_tx,
        timers: HashMap::new(),
        closed: false,
    };
    let start = json!({
        "api": API, "type": "start",
        "plugin": { "id": s.cfg.plugin, "name": s.cfg.name, "version": s.cfg.version },
        "settings": s.cfg.settings,
    });
    s.deliver(start);
    let connect = event(
        "connect",
        json!({
            "login": s.cfg.login,
            "password": s.cfg.password.expose(),
            "status": "available",
            "description": "",
            "server": s.cfg.server.as_ref().map(|(h, p)| json!({ "host": h, "port": p })),
        }),
    );
    s.deliver(connect);
    while !s.closed {
        let next_timer = s
            .timers
            .iter()
            .min_by_key(|(_, t)| **t)
            .map(|(id, t)| (*id, *t));
        let sleep = async {
            match next_timer {
                Some((_, at)) => tokio::time::sleep_until(at).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            cmd = cmd_rx.recv() => match cmd {
                Some(cmd) => s.command(cmd),
                // Aplikacja porzuciła uchwyt – koniec sesji.
                None => s.command(Command::Disconnect),
            },
            Some(ev) = sock_rx.recv() => s.socket_event(ev),
            () = sleep => {
                if let Some((id, _)) = next_timer {
                    s.timers.remove(&id);
                    s.deliver(event("timer", json!({ "timer": id })));
                }
            }
        }
    }
    for (_, sock) in s.sockets.drain() {
        sock.task.abort();
    }
}

impl Session {
    fn emit(&self, ev: Event) {
        let _ = self.events.send(ev);
    }

    fn jid(&self, id: &str) -> String {
        format!("{id}@{}", self.cfg.domain)
    }

    /// Część adresu przed `@` – tylko dla adresów tej sieci.
    fn local<'a>(&self, jid: &'a str) -> Option<&'a str> {
        let bare = jid.split('/').next().unwrap_or(jid);
        let (local, domain) = bare.split_once('@')?;
        (domain.eq_ignore_ascii_case(&self.cfg.domain) && valid_id(local)).then_some(local)
    }

    fn finish(&mut self) {
        if !self.closed {
            self.closed = true;
            self.emit(Event::Closed);
        }
    }

    fn deliver(&mut self, msg: Value) {
        if self.closed {
            return;
        }
        match self.instance.deliver(&msg) {
            Ok(actions) => {
                for a in actions {
                    self.action(a);
                    if self.closed {
                        return;
                    }
                }
            }
            Err(e) => {
                self.emit(Event::Error(format!("Wtyczka „{}”: {e}", self.cfg.name)));
                self.finish();
            }
        }
    }

    fn command(&mut self, cmd: Command) {
        let msg = match cmd {
            Command::SetPresence {
                availability,
                status,
            } => event(
                "set-status",
                json!({ "status": availability, "description": status }),
            ),
            Command::SendMessage { to, body, .. } => {
                let Some(id) = self.local(&to) else {
                    return self.emit(Event::Error(format!("Nieprawidłowy adres: {to}")));
                };
                event("send-message", json!({ "to": id, "body": body }))
            }
            Command::SendChatState { to, state } => {
                let Some(id) = self.local(&to) else { return };
                let state = if state == ChatState::Composing {
                    "composing"
                } else {
                    "paused"
                };
                event("chat-state", json!({ "to": id, "state": state }))
            }
            Command::Disconnect => {
                self.deliver(event("disconnect", json!({})));
                // Wtyczka powinna odpowiedzieć „closed”; jeśli nie – kończymy sami.
                return self.finish();
            }
            Command::AddContact { .. }
            | Command::UpdateContact { .. }
            | Command::RemoveContact { .. }
            | Command::RequestAuthorization { .. }
            | Command::Authorize { .. }
            | Command::JoinRoom { .. }
            | Command::PublishVCard(_)
            | Command::ChangePassword { .. }
            | Command::SetBlocked { .. }
            | Command::PublishAvatar(_)
            | Command::RequestUploadSlot { .. }
            | Command::SendAttachment { .. } => {
                if let Command::RequestUploadSlot { id, .. } = &cmd {
                    self.emit(Event::UploadFailed {
                        id: id.clone(),
                        reason: "Ta sieć nie obsługuje wysyłania plików".into(),
                    });
                }
                return self.emit(Event::Error(format!(
                    "Konto sieci {}: ta funkcja nie jest jeszcze dostępna",
                    self.cfg.name
                )));
            }
            // Zapytania i funkcje XMPP, o które program prosi sam (konsola, wizytówki, usługi) –
            // w tej sieci ich nie ma.
            _ => return,
        };
        self.deliver(msg);
    }

    fn socket_event(&mut self, ev: SocketEvent) {
        let msg = match ev {
            SocketEvent::Open(id) => event("socket-open", json!({ "socket": id })),
            SocketEvent::Data(id, data) => event(
                "socket-data",
                json!({ "socket": id, "data": B64.encode(data) }),
            ),
            SocketEvent::Closed(id, err) => {
                self.sockets.remove(&id);
                event("socket-closed", json!({ "socket": id, "error": err }))
            }
            SocketEvent::Untrusted(id, info) => {
                // Jak przy koncie XMPP: okno certyfikatu, połączenie kończy się bez ponawiania;
                // po zaufaniu użytkownik łączy się ponownie.
                self.sockets.remove(&id);
                self.emit(Event::CertificateUntrusted(info));
                self.deliver(event("disconnect", json!({})));
                return self.finish();
            }
        };
        self.deliver(msg);
    }

    fn open_socket(&mut self, args: &Value) -> Result<(), String> {
        let id = u32_arg(args, "socket").ok_or("socket-open: brak „socket”")?;
        let host = args
            .get("host")
            .and_then(Value::as_str)
            .map(|h| h.trim().trim_end_matches('.').to_ascii_lowercase())
            .filter(|h| !h.is_empty() && h.len() <= 253)
            .ok_or("socket-open: zły „host”")?;
        let port = args
            .get("port")
            .and_then(Value::as_u64)
            .and_then(|p| u16::try_from(p).ok())
            .filter(|p| *p != 0)
            .ok_or("socket-open: zły „port”")?;
        let tls = args.get("tls").and_then(Value::as_bool).unwrap_or(true);
        if self.sockets.contains_key(&id) {
            return Err(format!("gniazdo {id} jest już otwarte"));
        }
        if self.sockets.len() >= MAX_SOCKETS {
            return Err(format!("najwięcej {MAX_SOCKETS} połączeń naraz"));
        }
        self.cfg.check_target(&host, port, tls)?;
        let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();
        let events = self.sock_tx.clone();
        let network = self.cfg.network.clone();
        let task = tokio::spawn(async move {
            let stream = match stream::open(&host, port, tls, &network).await {
                Ok(s) => s,
                Err(OpenError::Untrusted(info)) => {
                    let _ = events.send(SocketEvent::Untrusted(id, info)).await;
                    return;
                }
                Err(OpenError::Failed(e)) => {
                    let _ = events.send(SocketEvent::Closed(id, Some(e))).await;
                    return;
                }
            };
            if events.send(SocketEvent::Open(id)).await.is_err() {
                return;
            }
            let (mut rd, mut wr) = tokio::io::split(stream);
            let mut buf = vec![0u8; READ_CHUNK];
            let result = loop {
                tokio::select! {
                    n = rd.read(&mut buf) => match n {
                        Ok(0) => break None,
                        Ok(n) => {
                            if events.send(SocketEvent::Data(id, buf[..n].to_vec())).await.is_err() {
                                return;
                            }
                        }
                        Err(e) => break Some(e.to_string()),
                    },
                    data = rx.recv() => match data {
                        Some(d) => {
                            if let Err(e) = wr.write_all(&d).await {
                                break Some(e.to_string());
                            }
                        }
                        // Wtyczka zamknęła gniazdo.
                        None => {
                            let _ = wr.shutdown().await;
                            return;
                        }
                    },
                }
            };
            let _ = events.send(SocketEvent::Closed(id, result)).await;
        });
        self.sockets.insert(id, Socket { tx, task });
        Ok(())
    }

    fn action(&mut self, a: Value) {
        if a.get("api").and_then(Value::as_u64) != Some(API)
            || a.get("type").and_then(Value::as_str) != Some("action")
        {
            return;
        }
        let name = a.get("name").and_then(Value::as_str).unwrap_or("");
        let empty = Value::Null;
        let args = a.get("args").unwrap_or(&empty);
        if let Err(e) = self.run_action(name, args) {
            // Zła akcja nie zatrzymuje sesji – trafia do dziennika.
            eprintln!("wtyczka {}: akcja {name}: {e}", self.cfg.plugin);
        }
    }

    fn run_action(&mut self, name: &str, args: &Value) -> Result<(), String> {
        match name {
            "socket-open" => {
                if let Err(e) = self.open_socket(args) {
                    // Odmowa – wtyczka dostaje zamknięcie gniazda z powodem.
                    if let Some(id) = u32_arg(args, "socket")
                        && !self.sockets.contains_key(&id)
                    {
                        let tx = self.sock_tx.clone();
                        let err = e.clone();
                        tokio::spawn(async move {
                            let _ = tx.send(SocketEvent::Closed(id, Some(err))).await;
                        });
                    }
                    return Err(e);
                }
            }
            "socket-send" => {
                let id = u32_arg(args, "socket").ok_or("brak „socket”")?;
                let data = args
                    .get("data")
                    .and_then(Value::as_str)
                    .and_then(|d| B64.decode(d).ok())
                    .ok_or("zły „data”")?;
                let sock = self.sockets.get(&id).ok_or("gniazdo nie jest otwarte")?;
                let _ = sock.tx.send(data);
            }
            "socket-close" => {
                let id = u32_arg(args, "socket").ok_or("brak „socket”")?;
                // Zamknięcie kanału kończy zadanie po wysłaniu zaległych danych.
                self.sockets.remove(&id);
            }
            "timer-set" => {
                let id = u32_arg(args, "timer").ok_or("brak „timer”")?;
                let ms = args
                    .get("ms")
                    .and_then(Value::as_u64)
                    .ok_or("brak „ms”")?
                    .clamp(10, 24 * 3600 * 1000);
                if !self.timers.contains_key(&id) && self.timers.len() >= MAX_TIMERS {
                    return Err(format!("najwięcej {MAX_TIMERS} zegarów"));
                }
                self.timers
                    .insert(id, Instant::now() + Duration::from_millis(ms));
            }
            "timer-clear" => {
                let id = u32_arg(args, "timer").ok_or("brak „timer”")?;
                self.timers.remove(&id);
            }
            "connection" => self.connection(args)?,
            "roster" => {
                let list = args
                    .get("contacts")
                    .and_then(Value::as_array)
                    .ok_or("brak „contacts”")?;
                let mut contacts: Vec<Contact> = Vec::new();
                for c in list.iter().take(MAX_CONTACTS) {
                    let Some(id) = c.get("id").and_then(Value::as_str).filter(|i| valid_id(i))
                    else {
                        continue;
                    };
                    let jid = self.jid(id);
                    if contacts.iter().any(|x| x.jid == jid) {
                        continue;
                    }
                    let groups = c
                        .get("groups")
                        .and_then(Value::as_array)
                        .map(|g| {
                            g.iter()
                                .filter_map(Value::as_str)
                                .map(str::to_owned)
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    let name = c.get("name").and_then(Value::as_str);
                    contacts.push(Contact::new(jid, name, groups, Subscription::Both, false));
                }
                self.emit(Event::Roster(contacts));
            }
            "presence" => {
                let id = str_id(args, "id")?;
                let availability = availability(args)?;
                let status = args
                    .get("description")
                    .and_then(Value::as_str)
                    .map(clean_status)
                    .unwrap_or_default();
                self.emit(Event::Presence {
                    jid: self.jid(id),
                    resource: self.cfg.plugin.clone(),
                    availability,
                    status,
                });
            }
            "message" => {
                let id = str_id(args, "from")?;
                let body = args
                    .get("body")
                    .and_then(Value::as_str)
                    .ok_or("brak „body”")?;
                let (body, truncated) = clean_message(body);
                if body.trim().is_empty() {
                    return Ok(());
                }
                self.emit(Event::Message {
                    from: self.jid(id),
                    resource: self.cfg.plugin.clone(),
                    body,
                    truncated,
                    sent: None,
                    ids: Default::default(),
                    extra: Default::default(),
                });
            }
            "chat-state" => {
                let id = str_id(args, "from")?;
                let state = match args.get("state").and_then(Value::as_str) {
                    Some("composing") => ChatState::Composing,
                    Some("paused") => ChatState::Paused,
                    _ => return Err("zły „state”".into()),
                };
                self.emit(Event::ChatState {
                    from: self.jid(id),
                    resource: self.cfg.plugin.clone(),
                    state,
                });
            }
            "error" => {
                let text = reason(args, "text");
                if !text.is_empty() {
                    self.emit(Event::Error(text));
                }
            }
            "log" => eprintln!("wtyczka {}: {}", self.cfg.plugin, reason(args, "text")),
            other => return Err(format!("nieznana akcja „{other}”")),
        }
        Ok(())
    }

    fn connection(&mut self, args: &Value) -> Result<(), String> {
        match args.get("state").and_then(Value::as_str) {
            Some("connecting") => self.emit(Event::Connecting),
            Some("online") => self.emit(Event::Online {
                jid: self.jid(&self.cfg.login),
            }),
            Some("retrying") => {
                let secs = args
                    .get("retry_in")
                    .and_then(Value::as_u64)
                    .unwrap_or(30)
                    .clamp(1, 3600);
                self.emit(Event::Retrying {
                    reason: reason(args, "reason"),
                    retry_in: Duration::from_secs(secs),
                });
            }
            Some("auth-failed") => self.emit(Event::AuthFailed {
                reason: reason(args, "reason"),
            }),
            Some("closed") => self.finish(),
            _ => return Err("zły „state”".into()),
        }
        Ok(())
    }
}

fn u32_arg(d: &Value, key: &str) -> Option<u32> {
    d.get(key)
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
}

fn str_id<'a>(d: &'a Value, key: &str) -> Result<&'a str, String> {
    d.get(key)
        .and_then(Value::as_str)
        .filter(|i| valid_id(i))
        .ok_or_else(|| format!("zły „{key}”"))
}

fn availability(d: &Value) -> Result<Availability, String> {
    d.get("status")
        .cloned()
        .and_then(|s| serde_json::from_value(s).ok())
        .ok_or_else(|| "zły „status”".into())
}

fn reason(d: &Value, key: &str) -> String {
    d.get(key)
        .and_then(Value::as_str)
        .map(|t| contact::clean_text(t, MAX_REASON))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
