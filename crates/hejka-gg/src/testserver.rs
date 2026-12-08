//! Mały serwer GG do testów i pokazów (bez TLS, tylko na tym komputerze): powitanie, logowanie
//! ze sprawdzeniem skrótu hasła, lista kontaktów, stany kontaktów, odpowiadanie na wiadomości
//! („echo”) i pisanie. Nie jest serwerem sieci GG – tylko tyle protokołu, ile używa wtyczka.

use std::io::Write;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::packet::{self, Decoder, encode, status as st};
use crate::proto::{Message, Writer};

/// Kontakt serwera testowego.
#[derive(Debug, Clone)]
pub struct TestContact {
    pub uin: u32,
    pub name: String,
    pub group: String,
    pub status: u32,
    pub description: String,
}

/// Ustawienia serwera.
#[derive(Debug, Clone)]
pub struct TestServer {
    pub uin: u32,
    pub password: String,
    pub contacts: Vec<TestContact>,
    /// Drobne pakiety wysyłane jednym zapisem po zalogowaniu (prawdziwy serwer wysyła ich
    /// dużo naraz – test wydajności dekodera).
    pub burst: usize,
}

impl Default for TestServer {
    fn default() -> Self {
        Self {
            uin: 1234,
            password: "tajne".into(),
            contacts: vec![
                TestContact {
                    uin: 555,
                    name: "Ala Testowa".into(),
                    group: "Znajomi".into(),
                    status: st::AVAIL_DESCR,
                    description: "Na GG!".into(),
                },
                TestContact {
                    uin: 777,
                    name: "Bot Echo".into(),
                    group: "Znajomi".into(),
                    status: st::BUSY,
                    description: String::new(),
                },
            ],
            burst: 0,
        }
    }
}

/// Co serwer dostał (do sprawdzenia w testach).
#[derive(Debug, Default)]
pub struct Seen {
    /// Wiadomości: (do kogo, treść).
    pub messages: Vec<(u32, String)>,
    /// Ostatni stan własny: (kod, opis).
    pub status: Option<(u32, String)>,
    pub logins: usize,
}

fn userlist(server: &TestServer) -> Vec<u8> {
    let mut xml = String::from("<ContactBook><Groups>");
    let mut groups: Vec<&str> = Vec::new();
    for c in &server.contacts {
        if !groups.contains(&c.group.as_str()) {
            groups.push(&c.group);
        }
    }
    for (i, g) in groups.iter().enumerate() {
        xml.push_str(&format!("<Group><Id>g{i}</Id><Name>{g}</Name></Group>"));
    }
    xml.push_str("</Groups><Contacts>");
    for c in &server.contacts {
        let gi = groups.iter().position(|g| *g == c.group).unwrap_or(0);
        xml.push_str(&format!(
            "<Contact><GGNumber>{}</GGNumber><ShowName>{}</ShowName><Groups><GroupId>g{gi}</GroupId></Groups></Contact>",
            c.uin, c.name
        ));
    }
    xml.push_str("</Contacts></ContactBook>");
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = z.write_all(xml.as_bytes());
    let mut body = vec![0x00, 1, 0, 0, 0, 0x02, 0x01];
    body.extend(z.finish().unwrap_or_default());
    encode(packet::USERLIST100_REPLY, &body)
}

fn status_record(c: &TestContact) -> Vec<u8> {
    let mut r = c.uin.to_le_bytes().to_vec();
    r.extend_from_slice(&c.status.to_le_bytes());
    r.extend_from_slice(&[0; 16]);
    r.extend_from_slice(&(c.description.len() as u32).to_le_bytes());
    r.extend_from_slice(c.description.as_bytes());
    r
}

fn message_from(uin: u32, seq: u32, text: &str) -> Vec<u8> {
    let mut w = Writer::default();
    w.bytes(1, &packet::proto_uin(uin))
        .varint(2, 0)
        .varint(3, u64::from(seq))
        .fixed32(4, 0)
        .string(5, text)
        .string(6, &crate::text::to_html(text));
    encode(packet::RECV_MSG110, &w.0)
}

async fn client(mut sock: TcpStream, server: Arc<TestServer>, seen: Arc<Mutex<Seen>>) {
    let seed: u32 = 0x5eed_1234;
    if sock
        .write_all(&encode(packet::WELCOME, &seed.to_le_bytes()))
        .await
        .is_err()
    {
        return;
    }
    let mut dec = Decoder::default();
    let mut buf = vec![0u8; 16 * 1024];
    let mut seq = 100u32;
    loop {
        let n = match sock.read(&mut buf).await {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        dec.push(&buf[..n]);
        while let Ok(Some(p)) = dec.next_packet() {
            let mut reply: Vec<u8> = Vec::new();
            match p.kind {
                packet::LOGIN105 => {
                    let Some(m) = Message::parse(&p.body) else {
                        return;
                    };
                    let uin = m.bytes(2).and_then(packet::read_proto_uin);
                    let good = crate::sha1::login_hash(&server.password, seed);
                    if uin == Some(server.uin) && m.bytes(3) == Some(&good[..]) {
                        seen.lock().unwrap_or_else(|e| e.into_inner()).logins += 1;
                        println!("zalogowano {}", server.uin);
                        reply = encode(packet::LOGIN110_OK, &[]);
                        for _ in 0..server.burst {
                            reply.extend(encode(packet::PONG, &[]));
                        }
                    } else {
                        let _ = sock.write_all(&encode(packet::LOGIN_FAILED, &[])).await;
                        return;
                    }
                }
                packet::USERLIST100_REQUEST => reply = userlist(&server),
                packet::NOTIFY105_LAST | packet::NOTIFY105_LIST_EMPTY => {
                    // Stany porcjami po 400 – jak serwer GG (cała lista w jednym pakiecie
                    // przekroczyłaby jego największy rozmiar).
                    for part in server.contacts.chunks(400) {
                        let body: Vec<u8> = part.iter().flat_map(status_record).collect();
                        reply.extend(encode(packet::NOTIFY_REPLY80, &body));
                    }
                }
                packet::NEW_STATUS80 => {
                    if p.body.len() >= 12 {
                        let code = u32::from_le_bytes([p.body[0], p.body[1], p.body[2], p.body[3]]);
                        let len = u32::from_le_bytes([p.body[8], p.body[9], p.body[10], p.body[11]])
                            as usize;
                        let d = p.body.get(12..12 + len).unwrap_or_default();
                        seen.lock().unwrap_or_else(|e| e.into_inner()).status =
                            Some((code, String::from_utf8_lossy(d).into_owned()));
                    }
                }
                packet::SEND_MSG110 => {
                    let Some(m) = Message::parse(&p.body) else {
                        continue;
                    };
                    let to = m.bytes(1).and_then(packet::read_proto_uin).unwrap_or(0);
                    let text = m.string(5).unwrap_or_default();
                    seen.lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .messages
                        .push((to, text.clone()));
                    // Pisanie i odpowiedź „echo” od adresata.
                    let mut typing = 3u16.to_le_bytes().to_vec();
                    typing.extend_from_slice(&to.to_le_bytes());
                    reply.extend(encode(packet::TYPING_NOTIFICATION, &typing));
                    seq += 1;
                    reply.extend(message_from(to, seq, &format!("Echo: {text}")));
                }
                packet::PING => reply = encode(packet::PONG, &[]),
                _ => {}
            }
            if !reply.is_empty() && sock.write_all(&reply).await.is_err() {
                return;
            }
        }
    }
}

/// Uruchamia serwer na `addr` (np. `127.0.0.1:0`); zwraca port i podgląd odebranych danych.
pub async fn start(addr: &str, server: TestServer) -> std::io::Result<(u16, Arc<Mutex<Seen>>)> {
    let listener = TcpListener::bind(addr).await?;
    let port = listener.local_addr()?.port();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let server = Arc::new(server);
    let s2 = seen.clone();
    tokio::spawn(async move {
        while let Ok((sock, _)) = listener.accept().await {
            tokio::spawn(client(sock, server.clone(), s2.clone()));
        }
    });
    Ok((port, seen))
}
