//! Sesja z prawdziwym modułem wtyczki GG (budowanym do WASM na potrzeby testu) i serwerem
//! testowym GG z `hejka-gg`.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use hejka_gg::packet::status as st;
use hejka_gg::testserver::{TestServer, start};
use tokio::sync::mpsc::UnboundedReceiver;

use super::*;

/// Moduł `hejka_gg.wasm` – budowany raz, w osobnym katalogu (bez blokady głównego `target`).
fn gg_module() -> Arc<Vec<u8>> {
    static MODULE: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
    MODULE
        .get_or_init(|| {
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
            let target = root.join("target/wasm-test");
            let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
            let status = std::process::Command::new(cargo)
                .current_dir(&root)
                .args(["build", "-q", "-p", "hejka-gg", "--release"])
                .args(["--target", "wasm32-unknown-unknown", "--target-dir"])
                .arg(&target)
                .status()
                .expect("cargo");
            assert!(
                status.success(),
                "budowa hejka-gg do WASM (potrzebny cel: rustup target add wasm32-unknown-unknown)"
            );
            let path = target.join("wasm32-unknown-unknown/release/hejka_gg.wasm");
            Arc::new(std::fs::read(path).expect("hejka_gg.wasm"))
        })
        .clone()
}

fn config(server: Option<(String, u16)>, password: &str) -> Config {
    Config {
        plugin: "gg".into(),
        name: "GG".into(),
        version: "1.0".into(),
        module: gg_module(),
        domain: "gg".into(),
        login: "1234".into(),
        password: Secret::new(password.into()).unwrap(),
        server,
        allow: Vec::new(),
        network: Network::default(),
        settings: json!({}),
        limits: Limits::default(),
    }
}

async fn next(rx: &mut UnboundedReceiver<Event>) -> Event {
    tokio::time::timeout(Duration::from_secs(10), rx.recv())
        .await
        .expect("zdarzenie w 10 s")
        .expect("kanał otwarty")
}

/// Czeka na zdarzenie spełniające warunek (inne pomija).
async fn until(rx: &mut UnboundedReceiver<Event>, f: impl Fn(&Event) -> bool) -> Event {
    loop {
        let e = next(rx).await;
        if f(&e) {
            return e;
        }
    }
}

/// Serwer dostaje pakiety niezależnie od zdarzeń sesji – czekamy na stan (do 5 s).
async fn wait_status(seen: &std::sync::Mutex<hejka_gg::testserver::Seen>, want: (u32, String)) {
    for _ in 0..100 {
        if seen.lock().unwrap().status.as_ref() == Some(&want) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!(
        "serwer nie dostał stanu {want:?}: {:?}",
        seen.lock().unwrap().status
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn gg_session_end_to_end() {
    let (port, seen) = start("127.0.0.1:0", TestServer::default()).await.unwrap();
    let (handle, mut rx) = spawn(config(Some(("127.0.0.1".into(), port)), "tajne")).unwrap();
    handle.send(Command::SetPresence {
        availability: Availability::Busy,
        status: "na zebraniu".into(),
    });
    assert_eq!(next(&mut rx).await, Event::Connecting);
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::Online { .. })).await,
        Event::Online {
            jid: "1234@gg".into()
        }
    );
    let Event::Roster(list) = until(&mut rx, |e| matches!(e, Event::Roster(_))).await else {
        unreachable!()
    };
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].jid, "555@gg");
    assert_eq!(list[0].name.as_deref(), Some("Ala Testowa"));
    assert_eq!(list[0].groups, vec!["Znajomi".to_owned()]);
    let p = until(
        &mut rx,
        |e| matches!(e, Event::Presence { jid, .. } if jid == "555@gg"),
    )
    .await;
    assert!(matches!(
        p,
        Event::Presence { availability: Availability::Available, ref status, .. } if status == "Na GG!"
    ));

    // Wiadomość: serwer odpisuje „echo” i pokazuje pisanie.
    handle.send(Command::SendMessage {
        to: "777@gg".into(),
        body: "Hej <3".into(),
        id: None,
    });
    let typing = until(&mut rx, |e| matches!(e, Event::ChatState { .. })).await;
    assert!(
        matches!(typing, Event::ChatState { ref from, state: ChatState::Composing, .. } if from == "777@gg")
    );
    let msg = until(&mut rx, |e| matches!(e, Event::Message { .. })).await;
    assert!(
        matches!(msg, Event::Message { ref from, ref body, .. } if from == "777@gg" && body == "Echo: Hej <3")
    );
    {
        let s = seen.lock().unwrap();
        assert_eq!(s.messages, vec![(777, "Hej <3".to_owned())]);
        // Stan z logowania (zajęty z opisem) – w pakiecie logowania; zmiana stanu potem:
        assert_eq!(s.logins, 1);
    }
    handle.send(Command::SetPresence {
        availability: Availability::Away,
        status: String::new(),
    });
    // Adres spoza sieci – błąd, sesja trwa.
    handle.send(Command::SendMessage {
        to: "ktos@example.org".into(),
        body: "x".into(),
        id: None,
    });
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Error(_))).await,
        Event::Error(t) if t.contains("example.org")
    ));
    wait_status(&seen, (st::BUSY, String::new())).await;
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
    wait_status(&seen, (st::NOT_AVAIL, String::new())).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_password_ends_session() {
    let (port, _) = start("127.0.0.1:0", TestServer::default()).await.unwrap();
    let (_handle, mut rx) = spawn(config(Some(("127.0.0.1".into(), port)), "złe")).unwrap();
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::AuthFailed { .. })).await,
        Event::AuthFailed { .. }
    ));
    assert_eq!(next(&mut rx).await, Event::Closed);
}

#[tokio::test(flavor = "multi_thread")]
async fn sockets_outside_allow_list_are_refused() {
    // Bez serwera w koncie wtyczka pyta hub GG – a ten nie jest na (pustej) liście.
    let (handle, mut rx) = spawn(config(None, "tajne")).unwrap();
    let e = until(&mut rx, |e| matches!(e, Event::Retrying { .. })).await;
    assert!(
        matches!(&e, Event::Retrying { reason, .. } if reason.contains("spoza listy")),
        "{e:?}"
    );
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

#[test]
fn allow_list_rules() {
    let mut c = config(Some(("localhost".into(), 1)), "x");
    c.allow = vec![
        Allow {
            host: "appmsg.gadu-gadu.pl".into(),
            port: 80,
            plain: true,
        },
        Allow {
            host: "*.gadu-gadu.pl".into(),
            port: 443,
            plain: false,
        },
    ];
    assert!(c.check_target("appmsg.gadu-gadu.pl", 80, false).is_ok());
    assert!(c.check_target("ggproxy-27.gadu-gadu.pl", 443, true).is_ok());
    assert!(
        c.check_target("ggproxy-27.gadu-gadu.pl", 443, false)
            .is_err()
    );
    assert!(c.check_target("gadu-gadu.pl", 443, true).is_err());
    assert!(c.check_target("evilgadu-gadu.pl", 443, true).is_err());
    assert!(
        c.check_target("x.gadu-gadu.pl.evil.com", 443, true)
            .is_err()
    );
    assert!(
        c.check_target("ggproxy-27.gadu-gadu.pl", 8080, true)
            .is_err()
    );
    // Serwer z konta: lokalny bez TLS; zdalny tylko z TLS.
    assert!(c.check_target("localhost", 1, false).is_ok());
    c.server = Some(("gg.example.org".into(), 8074));
    assert!(c.check_target("gg.example.org", 8074, false).is_err());
    assert!(c.check_target("gg.example.org", 8074, true).is_ok());
}

#[test]
fn ids_and_bad_modules() {
    assert!(valid_id("12345") && valid_id("a.b-c_d"));
    assert!(!valid_id("") && !valid_id("a@b") && !valid_id("a/b") && !valid_id(&"1".repeat(65)));
    let mut c = config(None, "x");
    c.module = Arc::new(b"\0asm\x01\0\0\0".to_vec());
    assert!(matches!(spawn(c), Err(PluginError::Load(_))));
}

/// Duże konto jak na prawdziwym serwerze: tysiące kontaktów z opisami i wiele drobnych
/// pakietów jednym zapisem – wtyczka mieści się w limicie pracy i liczbie akcji na zdarzenie
/// (6000 stanów naraz – więcej niż dawny limit 4096 akcji).
#[tokio::test(flavor = "multi_thread")]
async fn large_account_fits_the_fuel_limit() {
    use hejka_gg::testserver::TestContact;
    let contacts = (0..6000)
        .map(|i| TestContact {
            uin: 100_000 + i,
            name: format!("Kontakt numer {i} – Zażółć gęślą jaźń"),
            group: format!("Grupa {}", i % 20),
            status: 0x02,
            description: "Opis stanu, trochę dłuższy, żeby było co czytać ".repeat(4),
        })
        .collect();
    let server = TestServer {
        contacts,
        burst: 5000,
        ..TestServer::default()
    };
    let (port, _) = start("127.0.0.1:0", server).await.unwrap();
    let (_handle, mut rx) = spawn(config(Some(("127.0.0.1".into(), port)), "tajne")).unwrap();
    let mut roster = 0;
    let mut presences = 0;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    while presences < 6000 {
        let ev = tokio::time::timeout_at(deadline, rx.recv())
            .await
            .expect("lista i stany w 60 s")
            .expect("kanał otwarty");
        match ev {
            Event::Roster(list) => roster = list.len(),
            Event::Presence { .. } => presences += 1,
            Event::Error(e)
            | Event::Retrying { reason: e, .. }
            | Event::AuthFailed { reason: e } => {
                panic!("błąd sesji: {e}")
            }
            _ => {}
        }
    }
    assert_eq!(roster, 6000);
}
