//! Przebieg sesji z udawanym serwerem: hub, logowanie, lista, stany, wiadomości, ponawianie.

use std::io::Write;

use super::*;
use crate::packet::{encode, status as st};
use crate::proto::{Message, Writer};

fn connect(client: &mut Client, server: Option<Server>) -> Vec<Output> {
    client.handle(Input::Connect {
        uin: 1234,
        password: "tajne".into(),
        status: Status::Available,
        description: "opis".into(),
        server,
    })
}

fn opened(out: &[Output]) -> Option<(u32, String, u16, bool)> {
    out.iter().find_map(|o| match o {
        Output::Open {
            socket,
            host,
            port,
            tls,
        } => Some((*socket, host.clone(), *port, *tls)),
        _ => None,
    })
}

fn sent(out: &[Output]) -> Vec<Packet> {
    let mut d = Decoder::default();
    for o in out {
        if let Output::Send { data, .. } = o {
            d.push(data);
        }
    }
    let mut v = Vec::new();
    while let Ok(Some(p)) = d.next_packet() {
        v.push(p);
    }
    v
}

fn conn(out: &[Output]) -> Vec<Connection> {
    out.iter()
        .filter_map(|o| match o {
            Output::Connection(c) => Some(c.clone()),
            _ => None,
        })
        .collect()
}

/// Logowanie przez serwer podany ręcznie; zwraca numer gniazda.
fn login(client: &mut Client) -> u32 {
    let out = connect(
        client,
        Some(Server {
            host: "127.0.0.1".into(),
            port: 18074,
        }),
    );
    let (sock, _, _, tls) = opened(&out).unwrap();
    assert!(!tls, "serwer lokalny – bez TLS");
    client.handle(Input::SocketOpen(sock));
    let out = client.handle(Input::SocketData(
        sock,
        encode(packet::WELCOME, &0x1122_3344u32.to_le_bytes()),
    ));
    let p = &sent(&out)[0];
    assert_eq!(p.kind, packet::LOGIN105);
    let m = Message::parse(&p.body).unwrap();
    assert_eq!(
        m.bytes(3),
        Some(&sha1::login_hash("tajne", 0x1122_3344)[..])
    );
    assert_eq!(m.int(8), Some(u64::from(st::AVAIL_DESCR)));
    let out = client.handle(Input::SocketData(sock, encode(packet::LOGIN110_OK, &[])));
    assert_eq!(conn(&out), vec![Connection::Online]);
    assert_eq!(sent(&out)[0].kind, packet::USERLIST100_REQUEST);
    assert!(client.is_online());
    sock
}

fn userlist(xml: &str) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(xml.as_bytes()).unwrap();
    let mut body = vec![0x00, 7, 0, 0, 0, 0x02, 0x01];
    body.extend(z.finish().unwrap());
    encode(packet::USERLIST100_REPLY, &body)
}

#[test]
fn hub_then_tls_server() {
    let mut c = Client::new();
    let out = connect(&mut c, None);
    assert_eq!(conn(&out), vec![Connection::Connecting]);
    let (hub, host, port, tls) = opened(&out).unwrap();
    assert_eq!((host.as_str(), port, tls), (HUB_HOST, 80, false));
    let out = c.handle(Input::SocketOpen(hub));
    let Output::Send { data, .. } = &out[0] else {
        panic!()
    };
    let req = String::from_utf8(data.clone()).unwrap();
    assert!(req.starts_with("GET /appsvc/appmsg_ver11.asp?tls=1&fmnumber=1234&"));
    c.handle(Input::SocketData(
        hub,
        b"HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\n0 0 91.214.237.10:443 ggproxy-27.gadu-gadu.pl\r\n".to_vec(),
    ));
    let out = c.handle(Input::SocketClosed(hub, None));
    let (sock, host, port, tls) = opened(&out).unwrap();
    assert_ne!(sock, hub);
    assert_eq!(
        (host.as_str(), port, tls),
        ("ggproxy-27.gadu-gadu.pl", 443, true)
    );
}

#[test]
fn hub_replies_are_checked() {
    assert!(parse_hub(b"HTTP/1.1 503 Busy\r\n\r\n0 0 1.2.3.4:443 a.b").is_err());
    assert!(parse_hub(b"HTTP/1.0 200 OK\r\n\r\n0 0 1.2.3.4:443").is_err());
    assert!(parse_hub(b"HTTP/1.0 200 OK\r\n\r\n0 0 1.2.3.4:0 a.b").is_err());
    assert!(parse_hub(b"HTTP/1.0 200 OK\r\n\r\n0 0 1.2.3.4:443 a/b.pl").is_err());
    assert_eq!(
        parse_hub(b"HTTP/1.0 200 OK\r\n\r\n0 0 1.2.3.4:8074 GG.Example.PL"),
        Ok(("gg.example.pl".into(), 8074))
    );
    // Błędna odpowiedź huba → ponowienie.
    let mut c = Client::new();
    let (hub, ..) = opened(&connect(&mut c, None)).unwrap();
    c.handle(Input::SocketData(hub, b"bzdura".to_vec()));
    let out = c.handle(Input::SocketClosed(hub, None));
    assert!(matches!(
        conn(&out)[0],
        Connection::Retrying { retry_in_s: 5, .. }
    ));
}

#[test]
fn roster_statuses_and_messages() {
    let mut c = Client::new();
    let sock = login(&mut c);
    let out = c.handle(Input::SocketData(
        sock,
        userlist(
            "<ContactBook><Groups><Group><Id>g</Id><Name>Znajomi</Name></Group></Groups><Contacts>\
             <Contact><GGNumber>555</GGNumber><ShowName>Ala</ShowName><Groups><GroupId>g</GroupId></Groups></Contact>\
             <Contact><GGNumber>666</GGNumber><ShowName>Spam</ShowName><FlagIgnored>true</FlagIgnored></Contact>\
             </Contacts></ContactBook>",
        ),
    ));
    let roster = out.iter().find_map(|o| match o {
        Output::Roster(r) => Some(r.clone()),
        _ => None,
    });
    assert_eq!(
        roster,
        Some(vec![RosterEntry {
            uin: 555,
            name: "Ala".into(),
            groups: vec!["Znajomi".into()]
        }])
    );
    let notify = sent(&out);
    assert_eq!(notify[0].kind, packet::NOTIFY105_LAST);
    assert!(
        notify[0]
            .body
            .ends_with(&[b'6', b'6', b'6', packet::USER_BLOCKED])
    );

    // Stan kontaktu.
    let mut rec = 555u32.to_le_bytes().to_vec();
    rec.extend_from_slice(&st::BUSY_DESCR.to_le_bytes());
    rec.extend_from_slice(&[0; 16]);
    rec.extend_from_slice(&3u32.to_le_bytes());
    rec.extend_from_slice(b"zw.");
    let out = c.handle(Input::SocketData(sock, encode(packet::STATUS80, &rec)));
    assert_eq!(
        out,
        vec![Output::Presence {
            uin: 555,
            status: Status::Away,
            description: "zw.".into()
        }]
    );

    // Wiadomość przychodząca – potwierdzenie i zdarzenie.
    let mut w = Writer::default();
    w.bytes(1, &[0, 3, b'5', b'5', b'5'])
        .varint(2, 0)
        .varint(3, 42)
        .fixed32(4, 0)
        .string(5, "Cześć");
    let out = c.handle(Input::SocketData(sock, encode(packet::RECV_MSG110, &w.0)));
    let ack = &sent(&out)[0];
    assert_eq!(ack.kind, packet::ACK110);
    assert_eq!(Message::parse(&ack.body).unwrap().int(2), Some(42));
    assert!(out.contains(&Output::Message {
        from: 555,
        body: "Cześć".into()
    }));

    // Pisanie.
    let mut t = 4u16.to_le_bytes().to_vec();
    t.extend_from_slice(&555u32.to_le_bytes());
    let out = c.handle(Input::SocketData(
        sock,
        encode(packet::TYPING_NOTIFICATION, &t),
    ));
    assert_eq!(
        out,
        vec![Output::Typing {
            from: 555,
            composing: true
        }]
    );

    // Wysyłanie wiadomości, pisania i stanu.
    let out = c.handle(Input::SendMessage {
        to: 555,
        body: "Hej".into(),
    });
    let p = &sent(&out)[0];
    assert_eq!(p.kind, packet::SEND_MSG110);
    assert_eq!(
        Message::parse(&p.body).unwrap().string(5).as_deref(),
        Some("Hej")
    );
    let out = c.handle(Input::Typing {
        to: 555,
        composing: false,
    });
    assert_eq!(packet::read_typing(&sent(&out)[0].body), Some((555, 0)));
    let out = c.handle(Input::SetStatus {
        status: Status::Busy,
        description: String::new(),
    });
    let p = &sent(&out)[0];
    assert_eq!(p.kind, packet::NEW_STATUS80);
    assert_eq!(p.body[..4], st::DND.to_le_bytes());

    // Ping z zegara.
    let out = c.handle(Input::Timer(TIMER_PING));
    assert_eq!(sent(&out)[0].kind, packet::PING);

    // Rozłączenie: stan „niedostępny” i zamknięcie gniazda.
    let out = c.handle(Input::Disconnect);
    assert_eq!(sent(&out)[0].kind, packet::NEW_STATUS80);
    assert!(out.contains(&Output::Close { socket: sock }));
    assert_eq!(conn(&out), vec![Connection::Closed]);
    assert!(!c.is_online());
}

#[test]
fn wrong_password_stops_without_retry() {
    let mut c = Client::new();
    let (sock, ..) = opened(&connect(
        &mut c,
        Some(Server {
            host: "localhost".into(),
            port: 1,
        }),
    ))
    .unwrap();
    c.handle(Input::SocketData(
        sock,
        encode(packet::WELCOME, &[1, 2, 3, 4]),
    ));
    let out = c.handle(Input::SocketData(sock, encode(packet::LOGIN_FAILED, &[])));
    let states = conn(&out);
    assert!(matches!(states[0], Connection::AuthFailed { .. }));
    assert_eq!(states[1], Connection::Closed);
    // Zegar ponawiania po zakończeniu nic nie robi.
    assert!(c.handle(Input::Timer(TIMER_RETRY)).is_empty());
}

#[test]
fn lost_connection_is_retried_with_backoff() {
    let mut c = Client::new();
    let sock = login(&mut c);
    let out = c.handle(Input::SocketClosed(sock, Some("reset".into())));
    assert!(matches!(
        &conn(&out)[0],
        Connection::Retrying { retry_in_s: 5, reason } if reason.contains("reset")
    ));
    // Zdarzenie starego gniazda – pomijane.
    assert!(c.handle(Input::SocketData(sock, vec![1, 2, 3])).is_empty());
    let out = c.handle(Input::Timer(TIMER_RETRY));
    let (sock2, ..) = opened(&out).unwrap();
    assert_ne!(sock2, sock);
    // Brak odpowiedzi – limit czasu i dłuższa przerwa.
    let out = c.handle(Input::Timer(TIMER_CONNECT));
    assert!(matches!(
        conn(&out)[0],
        Connection::Retrying { retry_in_s: 10, .. }
    ));
    // Rozłączenie w czasie przerwy kończy ponawianie.
    let out = c.handle(Input::Disconnect);
    assert_eq!(conn(&out), vec![Connection::Closed]);
}

#[test]
fn server_kick_and_oversized_packets() {
    let mut c = Client::new();
    let sock = login(&mut c);
    let out = c.handle(Input::SocketData(sock, encode(packet::DISCONNECTING, &[])));
    assert!(out.iter().any(|o| matches!(o, Output::Error(_))));
    assert_eq!(conn(&out), vec![Connection::Closed]);

    let mut c = Client::new();
    let sock = login(&mut c);
    let out = c.handle(Input::SocketData(
        sock,
        [0x7e, 0, 0, 0, 0xff, 0xff, 0xff, 0x0f].to_vec(),
    ));
    assert!(matches!(conn(&out)[0], Connection::Retrying { .. }));
}

#[test]
fn not_online_commands_are_refused() {
    let mut c = Client::new();
    let out = c.handle(Input::SendMessage {
        to: 1,
        body: "x".into(),
    });
    assert!(matches!(out[0], Output::Error(_)));
    assert!(
        c.handle(Input::Typing {
            to: 1,
            composing: true
        })
        .is_empty()
    );
    assert!(c.handle(Input::Disconnect).is_empty());
    // Broken zlib list – error and empty notify, session continues.
    let sock = login(&mut c);
    let mut body = vec![0x00, 1, 0, 0, 0, 0x02, 0x01];
    body.extend_from_slice(b"not zlib");
    let out = c.handle(Input::SocketData(
        sock,
        encode(packet::USERLIST100_REPLY, &body),
    ));
    assert!(out.iter().any(|o| matches!(o, Output::Error(_))));
    assert_eq!(sent(&out)[0].kind, packet::NOTIFY105_LIST_EMPTY);
    assert!(c.is_online());
}

#[test]
fn status_codes() {
    assert_eq!(Status::Away.code(false), st::BUSY);
    assert_eq!(Status::ExtendedAway.code(true), st::BUSY_DESCR);
    assert_eq!(Status::from_code(st::FFC_DESCR | 0x4000), Status::Chatty);
    assert_eq!(Status::from_code(st::INVISIBLE), Status::Unavailable);
    assert_eq!(Status::from_code(st::DND), Status::Busy);
}
