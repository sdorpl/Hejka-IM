//! Szyfrowanie OMEMO 0.3 między dwoma klientami Hejka IM na serwerze testowym: publikacja kluczy,
//! szyfrowana wymiana w obie strony, zachowanie stanu między połączeniami, zaufanie i odmowa
//! wysłania bez kluczy rozmówcy.

use std::time::Duration;

use hejka_core::account::Secret;
use hejka_xmpp::testserver::TestServer;
use hejka_xmpp::{Command, Config, Event, Handle, OmemoTrust, Security, Server, spawn};
use tokio::sync::mpsc::UnboundedReceiver;

const WAIT: Duration = Duration::from_secs(10);

async fn server() -> TestServer {
    let s = TestServer::start("hejka.test").await.unwrap();
    for u in ["jan", "ola", "ewa"] {
        s.add_user(u, "tajne");
    }
    s.add_contact("jan", "ola@hejka.test", None, &[]);
    s.add_contact("ola", "jan@hejka.test", None, &[]);
    s.add_contact("jan", "ewa@hejka.test", None, &[]);
    s
}

fn config(server: &TestServer, local: &str, omemo: Option<Vec<u8>>) -> Config {
    Config {
        jid: format!("{local}@hejka.test"),
        password: Secret::new("tajne".into()).unwrap(),
        resource: "Test".into(),
        priority: 0,
        server: Server::Host {
            host: "127.0.0.1".into(),
            port: server.addr().port(),
        },
        security: Security::PlainLocal,
        network: Default::default(),
        roster: None,
        omemo,
        login: None,
    }
}

async fn wait_for(
    rx: &mut UnboundedReceiver<Event>,
    what: &str,
    mut f: impl FnMut(&Event) -> bool,
) -> Event {
    let fut = async {
        while let Some(ev) = rx.recv().await {
            if f(&ev) {
                return ev;
            }
        }
        panic!("kanał zamknięty, brak: {what}");
    };
    tokio::time::timeout(WAIT, fut)
        .await
        .unwrap_or_else(|_| panic!("brak zdarzenia: {what}"))
}

/// Logowanie i czekanie, aż własne klucze trafią na serwer (lista urządzeń z tym urządzeniem).
async fn login(
    server: &TestServer,
    local: &str,
    omemo: Option<Vec<u8>>,
) -> (Handle, UnboundedReceiver<Event>, Vec<u8>) {
    let (h, mut rx) = spawn(config(server, local, omemo.clone())).unwrap();
    // Bez zapisanego stanu program wysyła go (nowe klucze) – czasem dopiero po `Online`.
    let mut state = omemo.unwrap_or_default();
    wait_for(&mut rx, "Online", |e| {
        if let Event::OmemoState(s) = e {
            state = s.0.clone();
        }
        matches!(e, Event::Online { .. })
    })
    .await;
    let me = format!("{local}@hejka.test");
    h.send(Command::OmemoDevices { jid: me.clone() });
    let mut listed = false;
    wait_for(&mut rx, "własne urządzenia i stan kluczy", |e| {
        if let Event::OmemoState(s) = e {
            state = s.0.clone();
        }
        listed |= matches!(e, Event::OmemoDevices { jid, devices } if *jid == me
            && devices.iter().any(|d| d.own && d.active));
        listed && !state.is_empty()
    })
    .await;
    (h, rx, state)
}

#[tokio::test]
async fn encrypted_messages_both_ways_and_after_reconnect() {
    let server = server().await;
    let (jan, mut jan_rx, _) = login(&server, "jan", None).await;
    let (ola, mut ola_rx, _) = login(&server, "ola", None).await;
    jan.send(Command::SetOmemo(vec!["ola@hejka.test".into()]));
    ola.send(Command::SetOmemo(vec!["jan@hejka.test".into()]));

    jan.send(Command::SendMessage {
        to: "ola@hejka.test".into(),
        body: "Tajna wiadomość 🔒".into(),
        id: Some("m1".into()),
    });
    let ev = wait_for(
        &mut ola_rx,
        "wiadomość od Jana",
        |e| matches!(e, Event::Message { from, .. } if from == "jan@hejka.test"),
    )
    .await;
    let Event::Message { body, extra, .. } = ev else {
        unreachable!()
    };
    assert_eq!(body, "Tajna wiadomość 🔒");
    assert!(extra.encrypted && !extra.untrusted);
    // Serwer widział tylko treść zastępczą i `<encrypted>`.
    let seen = server.archived_xml("ola");
    assert!(
        seen.iter()
            .any(|x| x.contains("eu.siacs.conversations.axolotl")),
        "{seen:?}"
    );
    assert!(!seen.iter().any(|x| x.contains("Tajna")));

    ola.send(Command::SendMessage {
        to: "jan@hejka.test".into(),
        body: "Odpowiedź".into(),
        id: None,
    });
    let mut jan_state = Vec::new();
    let ev = wait_for(&mut jan_rx, "odpowiedź Oli", |e| {
        if let Event::OmemoState(s) = e {
            jan_state = s.0.clone();
        }
        matches!(e, Event::Message { from, .. } if from == "ola@hejka.test")
    })
    .await;
    let Event::Message { body, extra, .. } = ev else {
        unreachable!()
    };
    assert_eq!(body, "Odpowiedź");
    assert!(extra.encrypted);
    // Jan zapisuje stan także po wysłaniu – bierzemy najnowszy z kolejnych zdarzeń.
    while let Ok(ev) = jan_rx.try_recv() {
        if let Event::OmemoState(s) = ev {
            jan_state = s.0;
        }
    }
    assert!(!jan_state.is_empty());

    // Jan łączy się ponownie z zapisanym stanem – sesja trwa (ten sam numer urządzenia).
    jan.send(Command::Disconnect);
    wait_for(&mut jan_rx, "koniec", |e| matches!(e, Event::Closed)).await;
    let (jan, _jan_rx, _) = login(&server, "jan", Some(jan_state)).await;
    jan.send(Command::SetOmemo(vec!["ola@hejka.test".into()]));
    jan.send(Command::SendMessage {
        to: "ola@hejka.test".into(),
        body: "Po ponownym połączeniu".into(),
        id: None,
    });
    let ev = wait_for(
        &mut ola_rx,
        "druga wiadomość",
        |e| matches!(e, Event::Message { from, .. } if from == "jan@hejka.test"),
    )
    .await;
    let Event::Message { body, extra, .. } = ev else {
        unreachable!()
    };
    assert_eq!(body, "Po ponownym połączeniu");
    assert!(extra.encrypted);

    // Archiwum serwera powtarza już odszyfrowane wiadomości – bez błędów i bez powtórek.
    ola.send(Command::SyncArchive { after: None });
    let mut replayed = Vec::new();
    wait_for(&mut ola_rx, "koniec archiwum", |e| {
        if let Event::ArchivedMessage { body, .. } = e {
            replayed.push(body.clone());
        }
        matches!(e, Event::ArchiveSynced { .. })
    })
    .await;
    assert!(replayed.is_empty(), "{replayed:?}");

    // Ola widzi jedno urządzenie Jana z odciskiem; oznacza je jako sprawdzone.
    ola.send(Command::OmemoDevices {
        jid: "jan@hejka.test".into(),
    });
    let ev = wait_for(
        &mut ola_rx,
        "urządzenia Jana",
        |e| matches!(e, Event::OmemoDevices { jid, .. } if jid == "jan@hejka.test"),
    )
    .await;
    let Event::OmemoDevices { devices, .. } = ev else {
        unreachable!()
    };
    assert_eq!(devices.len(), 1);
    let d = &devices[0];
    assert!(d.active && d.trusted && !d.own && d.fingerprint.len() == 71);
    ola.send(Command::OmemoTrust {
        jid: "jan@hejka.test".into(),
        device: d.device,
        trust: OmemoTrust::Verified,
    });
    let ev = wait_for(
        &mut ola_rx,
        "zaufanie",
        |e| matches!(e, Event::OmemoDevices { jid, .. } if jid == "jan@hejka.test"),
    )
    .await;
    let Event::OmemoDevices { devices, .. } = ev else {
        unreachable!()
    };
    assert_eq!(devices[0].trust, OmemoTrust::Verified);
}

#[tokio::test]
async fn no_plaintext_without_recipient_keys() {
    let server = server().await;
    let (jan, mut jan_rx, _) = login(&server, "jan", None).await;
    // Ewa nie ma OMEMO (nigdy się nie zalogowała) – wiadomość nie wychodzi.
    jan.send(Command::SetOmemo(vec!["ewa@hejka.test".into()]));
    jan.send(Command::SendMessage {
        to: "ewa@hejka.test".into(),
        body: "Nie może wyjść jawnie".into(),
        id: None,
    });
    let ev = wait_for(&mut jan_rx, "błąd", |e| matches!(e, Event::Error(_))).await;
    let Event::Error(text) = ev else {
        unreachable!()
    };
    assert!(text.contains("nie została wysłana"), "{text}");
    assert!(server.archived_xml("ewa").is_empty());
    assert!(server.archived_xml("jan").is_empty());
}

/// Wiadomość od `from` u odbiorcy `rx`.
async fn message(rx: &mut UnboundedReceiver<Event>, from: &str) -> (String, bool) {
    let ev = wait_for(
        rx,
        "wiadomość",
        |e| matches!(e, Event::Message { from: f, .. } if f == from),
    )
    .await;
    let Event::Message { body, extra, .. } = ev else {
        unreachable!()
    };
    (body, extra.encrypted)
}

fn send(h: &Handle, to: &str, body: &str) {
    h.send(Command::SendMessage {
        to: to.into(),
        body: body.into(),
        id: None,
    });
}

/// Czeka, aż na serwerze będzie tyle zaszyfrowanych wiadomości bez treści w archiwum `user`.
async fn key_transports(server: &TestServer, user: &str, at_least: usize) {
    let ends = tokio::time::Instant::now() + WAIT;
    loop {
        let n = server
            .routed_xml(user)
            .iter()
            .filter(|x| {
                x.contains("axolotl") && x.contains("<encrypted") && !x.contains("<payload")
            })
            .count();
        if n >= at_least {
            return;
        }
        assert!(tokio::time::Instant::now() < ends, "brak odpowiedzi: {n}");
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}

#[tokio::test]
async fn new_session_is_answered_and_broken_one_repaired() {
    let server = server().await;
    let (jan, _jan_rx, _) = login(&server, "jan", None).await;
    let (ola, mut ola_rx, old_state) = login(&server, "ola", None).await;
    jan.send(Command::SetOmemo(vec!["ola@hejka.test".into()]));
    ola.send(Command::SetOmemo(vec!["jan@hejka.test".into()]));
    send(&jan, "ola@hejka.test", "pierwsza");
    assert_eq!(
        message(&mut ola_rx, "jan@hejka.test").await,
        ("pierwsza".into(), true)
    );
    // Ola nic nie pisze, a jej program i tak domyka sesję pustą wiadomością.
    key_transports(&server, "jan", 1).await;
    send(&jan, "ola@hejka.test", "druga");
    assert_eq!(
        message(&mut ola_rx, "jan@hejka.test").await,
        ("druga".into(), true)
    );

    // Ola wraca z kopią sprzed rozmowy – nie ma sesji z Janem. Pierwsza wiadomość przepada (z komunikatem),
    // program Oli zakłada nową sesję i następna jest już czytelna.
    ola.send(Command::Disconnect);
    wait_for(&mut ola_rx, "koniec", |e| matches!(e, Event::Closed)).await;
    let (ola, mut ola_rx, _) = login(&server, "ola", Some(old_state)).await;
    ola.send(Command::SetOmemo(vec!["jan@hejka.test".into()]));
    send(&jan, "ola@hejka.test", "stracona");
    let (body, encrypted) = message(&mut ola_rx, "jan@hejka.test").await;
    assert!(!encrypted && body.starts_with('🔒'), "{body}");
    key_transports(&server, "jan", 2).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    send(&jan, "ola@hejka.test", "naprawiona");
    assert_eq!(
        message(&mut ola_rx, "jan@hejka.test").await,
        ("naprawiona".into(), true)
    );
}

#[tokio::test]
async fn file_key_never_leaves_without_encryption() {
    let server = server().await;
    let (jan, mut jan_rx, _) = login(&server, "jan", None).await;
    let (_ola, mut ola_rx, _) = login(&server, "ola", None).await;
    let link = format!("aesgcm://pliki.hejka.test/a/b.jpg#{}", "0a".repeat(44));
    let attach = || Command::SendAttachment {
        to: "ola@hejka.test".into(),
        url: link.clone(),
        room: false,
    };
    jan.send(attach());
    let Event::Error(text) =
        wait_for(&mut jan_rx, "odmowa", |e| matches!(e, Event::Error(_))).await
    else {
        unreachable!()
    };
    assert!(text.contains("nie został wysłany"), "{text}");
    jan.send(Command::SetOmemo(vec!["ola@hejka.test".into()]));
    jan.send(attach());
    assert_eq!(
        message(&mut ola_rx, "jan@hejka.test").await,
        (link.clone(), true)
    );
    assert!(
        !server
            .routed_xml("ola")
            .iter()
            .any(|x| x.contains("aesgcm"))
    );
}
