//! Rozmówca z OMEMO do scenariusza zrzutów `omemo` (tools/screenshots.sh): loguje się na serwer
//! testowy, włącza szyfrowanie do `peer`, po `delay` s wysyła zaszyfrowaną wiadomość, a na każdą
//! odebraną odpowiada zaszyfrowanym „Dostałam: …”. Odebrane treści wypisuje (`ODEBRANO …`,
//! z `[zaszyfrowana]`), żeby scenariusz sprawdził przejście w obie strony.
//!
//! `cargo run -p hejka-xmpp --example omemo-peer -- PORT LOGIN HASŁO DOMENA ROZMÓWCA TREŚĆ DELAY STAY [POKÓJ]`
//!
//! Z `POKÓJ` pisze i odpowiada w tym pokoju (wchodzi jako LOGIN) zamiast do rozmówcy.

use std::time::Duration;

use hejka_core::account::Secret;
use hejka_xmpp::{Command, Config, Event, Security, Server, spawn};

#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 8 {
        eprintln!("użycie: omemo-peer PORT LOGIN HASŁO DOMENA ROZMÓWCA TREŚĆ DELAY STAY");
        std::process::exit(2);
    }
    let port: u16 = a[0].parse().expect("port");
    let (delay, stay): (u64, u64) = (a[6].parse().expect("delay"), a[7].parse().expect("stay"));
    let cfg = Config {
        jid: format!("{}@{}", a[1], a[3]),
        password: Secret::new(a[2].clone()).expect("hasło"),
        resource: "Peer".into(),
        priority: 0,
        server: Server::Host {
            host: "127.0.0.1".into(),
            port,
        },
        security: Security::PlainLocal,
        network: Default::default(),
        roster: None,
        omemo: None,
        login: None,
    };
    let peer = a[4].clone();
    let (h, mut rx) = spawn(cfg).expect("konfiguracja");
    let room = a.get(8).cloned();
    h.send(Command::SetOmemo(vec![
        room.clone().unwrap_or_else(|| peer.clone()),
    ]));
    let say = |body: String| match &room {
        Some(r) => Command::SendRoomMessage {
            room: r.clone(),
            body,
            reply_to: String::new(),
        },
        None => Command::SendMessage {
            to: peer.clone(),
            body,
            id: None,
        },
    };
    let end = tokio::time::Instant::now() + Duration::from_secs(stay);
    let send_at = tokio::time::sleep(Duration::from_secs(delay));
    tokio::pin!(send_at);
    let mut sent = false;
    // Do pokoju pisze dopiero po wejściu.
    let mut ready = room.is_none();
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(end) => break,
            _ = &mut send_at, if !sent && ready => {
                sent = true;
                h.send(say(a[5].clone()));
                println!("WYSŁANO {}", a[5]);
            }
            ev = rx.recv() => match ev {
                None => break,
                Some(Event::Online { .. }) => {
                    println!("POŁĄCZONO");
                    if let Some(r) = &room {
                        h.send(Command::JoinRoom {
                            room: r.clone(),
                            nick: a[1].clone(),
                            password: None,
                            history: false,
                        });
                    }
                }
                Some(Event::RoomFeatures { .. }) => ready = true,
                Some(Event::RoomError { text, .. }) => println!("POKÓJ {text}"),
                Some(Event::RoomMessage { nick, body, extra, .. }) if nick != a[1] => {
                    println!("ODEBRANO {nick}: {body}{}", if extra.encrypted { " [zaszyfrowana]" } else { "" });
                    if extra.encrypted {
                        h.send(say(format!("Dostałam: {body}")));
                    }
                }
                Some(Event::Message { from, body, extra, .. }) => {
                    println!("ODEBRANO {from}: {body}{}", if extra.encrypted { " [zaszyfrowana]" } else { "" });
                    if extra.encrypted {
                        h.send(say(format!("Dostałam: {body}")));
                    }
                }
                Some(Event::Error(e)) => println!("BŁĄD {e}"),
                Some(_) => {}
            },
        }
    }
    h.send(Command::Disconnect);
    tokio::time::sleep(Duration::from_millis(300)).await;
}
