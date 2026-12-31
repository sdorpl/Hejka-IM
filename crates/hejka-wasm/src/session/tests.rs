//! Sesja z prawdziwym modułem WASM – przykładową wtyczką „Przekaźnik” (`crates/hejka-net-demo`,
//! budowana do WASM na potrzeby testu) – i serwerem testowym w tym pliku: serwer wysyła
//! wtyczce akcje wierszami JSON i widzi każde zdarzenie programu, więc testy sprawdzają
//! całe API 1 i 2 po stronie hosta bez kodu żadnej prawdziwej sieci.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::mpsc::UnboundedReceiver;

use super::*;

/// Moduł `hejka_net_demo.wasm` – budowany raz, w osobnym katalogu (bez blokady głównego `target`).
fn demo_module() -> Arc<Vec<u8>> {
    static MODULE: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
    MODULE
        .get_or_init(|| {
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
            let target = root.join("target/wasm-test");
            let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
            let status = std::process::Command::new(cargo)
                .current_dir(&root)
                .args(["build", "-q", "-p", "hejka-net-demo", "--release"])
                .args(["--target", "wasm32-unknown-unknown", "--target-dir"])
                .arg(&target)
                .status()
                .expect("cargo");
            assert!(
                status.success(),
                "budowa hejka-net-demo do WASM (potrzebny cel: rustup target add wasm32-unknown-unknown)"
            );
            let path = target.join("wasm32-unknown-unknown/release/hejka_net_demo.wasm");
            Arc::new(std::fs::read(path).expect("hejka_net_demo.wasm"))
        })
        .clone()
}

/// Usługi programu w teście: zapisane powiadomienia i dane wtyczki w pamięci.
#[derive(Default)]
struct TestHost {
    views: Mutex<Vec<(String, Option<Value>)>>,
    notes: Mutex<Vec<(String, String)>>,
    data: Mutex<HashMap<String, String>>,
    /// Okna wtyczki (`None` – zamknięcie).
    dialogs: Mutex<Vec<Option<Value>>>,
    /// Zaczepy: zgłoszone nazwy i wysłane wiadomości.
    hooks: Mutex<Vec<String>>,
    hook_sent: Mutex<Vec<(String, Value)>>,
    /// Hasła zapisane akcją `account-password`.
    passwords: Mutex<Vec<String>>,
    /// Okna konta: zapisy (login, hasło), prośby o usunięcie i końce okna (z powodem).
    saves_account: Mutex<Vec<(Option<String>, Option<String>)>>,
    deletes: Mutex<usize>,
    window_ends: Mutex<Vec<Option<String>>>,
    /// Obrazki z wiadomości: nazwa nadana przez rdzeń i rozmiar.
    images: Mutex<Vec<(String, usize)>>,
    /// Pliki: zgłoszone (numer, od kogo, nazwa, rozmiar), odebrane bajty, końce transferów.
    offers: Mutex<Vec<(u32, String, String, u64)>>,
    received: Mutex<HashMap<u32, Vec<u8>>>,
    ends: Mutex<Vec<(u32, Result<(), String>)>>,
    /// Pliki użytkownika: zapisy (prośba, nazwa, tekst) i okna wyboru (prośba, tytuł).
    saves: Mutex<Vec<(u32, String, String)>>,
    locations: Mutex<Vec<u32>>,
    opens: Mutex<Vec<(u32, String)>>,
    picks: Mutex<Vec<(u32, String)>>,
    /// Strony i okna programu otwarte przez wtyczkę.
    shown: Mutex<Vec<Open>>,
    /// Pliki z odnośników `media`: od kogo, nazwa, treść.
    media: Mutex<Vec<(String, String, Vec<u8>)>>,
    /// Pliki `media` konferencji i historii: skrót adresu → nazwa kopii.
    linked: Mutex<HashMap<String, String>>,
}

/// Treść wysyłanego pliku w teście (`file_read`).
const OUTGOING: &[u8] = b"zawartosc wysylanego pliku";

impl PluginHost for TestHost {
    fn news(&self, name: &str, args: &Value) -> Result<(), String> {
        self.notes
            .lock()
            .unwrap()
            .push((name.to_owned(), args.to_string()));
        Ok(())
    }

    fn notify(&self, title: &str, text: &str) -> Result<(), String> {
        self.notes
            .lock()
            .unwrap()
            .push((title.to_owned(), text.to_owned()));
        Ok(())
    }
    fn storage_get(&self, key: &str) -> Result<Option<String>, String> {
        Ok(self.data.lock().unwrap().get(key).cloned())
    }
    fn storage_set(&self, key: &str, value: Option<String>) -> Result<(), String> {
        let mut d = self.data.lock().unwrap();
        match value {
            Some(v) => d.insert(key.to_owned(), v),
            None => d.remove(key),
        };
        Ok(())
    }
    fn account_password(&self, password: Secret) -> Result<(), String> {
        self.passwords
            .lock()
            .unwrap()
            .push(password.expose().to_owned());
        Ok(())
    }
    fn account_save(&self, save: &AccountSave) -> Result<(), String> {
        if save.login.as_deref() == Some("zajety") {
            return Err("Takie konto już istnieje".into());
        }
        self.saves_account.lock().unwrap().push((
            save.login.clone(),
            save.password.as_ref().map(|p| p.expose().to_owned()),
        ));
        Ok(())
    }
    fn account_delete(&self) -> Result<(), String> {
        *self.deletes.lock().unwrap() += 1;
        Ok(())
    }
    fn account_window_end(&self, failed: Option<&str>) {
        self.window_ends
            .lock()
            .unwrap()
            .push(failed.map(str::to_owned));
    }
    fn save_image(&self, name: &str, data: &[u8]) -> Result<(), String> {
        assert!(hejka_core::media::is_chat_image_name(name), "{name}");
        self.images
            .lock()
            .unwrap()
            .push((name.to_owned(), data.len()));
        Ok(())
    }
    fn chat_media(&self, from: &str, name: &str, data: &[u8]) -> Result<(), String> {
        self.media
            .lock()
            .unwrap()
            .push((from.to_owned(), name.to_owned(), data.to_vec()));
        Ok(())
    }
    fn media_file(&self, key: &str) -> Option<String> {
        self.linked.lock().unwrap().get(key).cloned()
    }
    fn keep_media(&self, key: &str, name: &str, data: &[u8]) -> Result<String, String> {
        let kind = hejka_core::media::sniff_chat_media(data, name).ok_or("to nie jest obrazek")?;
        let file = format!("{}.{}", hejka_xmpp::sha1_hex(data), kind.ext());
        let old = self
            .linked
            .lock()
            .unwrap()
            .insert(key.to_owned(), file.clone());
        assert!(old.is_none(), "drugie pobranie tego samego adresu");
        Ok(file)
    }
    fn file_offer(
        &self,
        transfer: u32,
        from: &str,
        room: Option<(&str, &str)>,
        name: &str,
        size: u64,
    ) -> Result<(), String> {
        // Plik z konferencji: `<nadawca> w <konferencja> jako <pseudonim>`.
        let from = match room {
            Some((room, nick)) => &format!("{from} w {room} jako {nick}"),
            None => from,
        };
        self.offers
            .lock()
            .unwrap()
            .push((transfer, from.to_owned(), name.to_owned(), size));
        Ok(())
    }
    fn file_data(&self, transfer: u32, data: &[u8]) -> Result<(), String> {
        self.received
            .lock()
            .unwrap()
            .entry(transfer)
            .or_default()
            .extend_from_slice(data);
        Ok(())
    }
    fn open(&self, target: &Open) -> Result<(), String> {
        self.shown.lock().unwrap().push(target.clone());
        Ok(())
    }
    fn file_read(&self, _transfer: u32, offset: u64, max: usize) -> Result<Vec<u8>, String> {
        let start = (offset as usize).min(OUTGOING.len());
        Ok(OUTGOING[start..(start + max).min(OUTGOING.len())].to_vec())
    }
    fn file_end(&self, transfer: u32, result: Result<(), String>) {
        self.ends.lock().unwrap().push((transfer, result));
    }
    fn hook_register(&self, name: &str) -> Result<(), String> {
        self.hooks.lock().unwrap().push(name.to_owned());
        Ok(())
    }
    fn hook_send(&self, name: &str, data: Value) -> Result<usize, String> {
        self.hook_sent.lock().unwrap().push((name.to_owned(), data));
        Ok(1)
    }
    fn save_file(&self, request: u32, name: &str, text: &str) -> Result<(), String> {
        self.saves
            .lock()
            .unwrap()
            .push((request, name.into(), text.into()));
        Ok(())
    }
    fn location(&self, request: u32) -> Result<(), String> {
        self.locations.lock().unwrap().push(request);
        Ok(())
    }
    fn pick_file(&self, request: u32, _title: &str, peer: &str) -> Result<(), String> {
        self.picks.lock().unwrap().push((request, peer.into()));
        Ok(())
    }
    fn open_file(&self, request: u32, title: &str) -> Result<(), String> {
        self.opens.lock().unwrap().push((request, title.into()));
        Ok(())
    }
    fn dialog(&self, dialog: Option<&Dialog>) -> Result<(), String> {
        self.dialogs
            .lock()
            .unwrap()
            .push(dialog.map(|d| d.view.clone()));
        Ok(())
    }
    fn view(&self, id: &str, view: Option<&Value>) -> Result<(), String> {
        self.views
            .lock()
            .unwrap()
            .push((id.to_owned(), view.cloned()));
        Ok(())
    }
}

fn config(api: u64, server: Option<(String, u16)>) -> Config {
    Config {
        plugin: "demo".into(),
        name: "Przekaźnik".into(),
        version: "1.0".into(),
        module: demo_module(),
        domain: "demo".into(),
        login: "ja".into(),
        password: Secret::new("tajne".into()).unwrap(),
        server,
        allow: Vec::new(),
        network: Network::default(),
        settings: json!({}),
        limits: Limits::default(),
        api,
        http: Vec::new(),
        http_plain: Vec::new(),
        directory: None,
        host: None,
        description_limit: None,
        features: Vec::new(),
        lan: Vec::new(),
        conversation: Vec::new(),
        ui: None,
        http_test: None,
        headers: Vec::new(),
        group_calls: 0,
        chat_state: Vec::new(),
        texts: None,
        store: None,
        setup: None,
    }
}

/// Serwer testowy: wiersze od wtyczki (zdarzenia programu) i nadajnik wierszy do wtyczki.
struct Peer {
    lines: UnboundedReceiver<Value>,
    out: mpsc::UnboundedSender<Value>,
}

impl Peer {
    async fn start() -> (u16, tokio::sync::oneshot::Receiver<Peer>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (ready, peer) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let (rd, mut wr) = sock.into_split();
            let (in_tx, lines) = mpsc::unbounded_channel();
            let (out, mut out_rx) = mpsc::unbounded_channel::<Value>();
            let _ = ready.send(Peer { lines, out });
            tokio::spawn(async move {
                while let Some(v) = out_rx.recv().await {
                    let mut t = v.to_string();
                    t.push('\n');
                    if wr.write_all(t.as_bytes()).await.is_err() {
                        return;
                    }
                }
            });
            let mut rd = BufReader::new(rd).lines();
            while let Ok(Some(l)) = rd.next_line().await {
                if let Ok(v) = serde_json::from_str::<Value>(&l) {
                    let _ = in_tx.send(v);
                }
            }
        });
        (port, peer)
    }

    fn act(&self, name: &str, args: Value) {
        self.out
            .send(json!({ "action": name, "args": args }))
            .unwrap();
    }

    /// Następne zdarzenie programu o tej nazwie (inne pomija). Limit 60 s: klucz RSA-2048 w wydaniu
    /// debugowym przy równoległych testach (CI) potrafi powstawać kilkanaście sekund.
    async fn event(&mut self, name: &str) -> Value {
        loop {
            let v = tokio::time::timeout(Duration::from_secs(60), self.lines.recv())
                .await
                .unwrap_or_else(|_| panic!("zdarzenie „{name}” w 60 s"))
                .expect("połączenie");
            if v["event"] == name {
                return v["data"].clone();
            }
        }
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

/// Sesja połączona z serwerem testowym (po `connect` i „online”).
async fn online(mut cfg: Config) -> (Handle, UnboundedReceiver<Event>, Peer) {
    let (port, peer) = Peer::start().await;
    cfg.server = Some(("127.0.0.1".into(), port));
    let (handle, mut rx) = spawn(cfg).unwrap();
    assert_eq!(next(&mut rx).await, Event::Connecting);
    let mut peer = peer.await.unwrap();
    let c = peer.event("connect").await;
    assert_eq!(
        (c["login"].as_str(), c["password"].as_str()),
        (Some("ja"), Some("tajne"))
    );
    peer.act("connection", json!({ "state": "online" }));
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::Online { .. })).await,
        Event::Online {
            jid: "ja@demo".into()
        }
    );
    (handle, rx, peer)
}

#[tokio::test(flavor = "multi_thread")]
async fn api1_session_end_to_end() {
    let (handle, mut rx, mut peer) = online(config(1, None)).await;
    peer.act(
        "roster",
        json!({ "contacts": [
            { "id": "ala", "name": "Ala <b>", "groups": ["Znajomi", "Znajomi"] },
            { "id": "zły@adres" },
            { "id": "ala", "name": "powtórka" },
        ] }),
    );
    let Event::Roster(list) = until(&mut rx, |e| matches!(e, Event::Roster(_))).await else {
        unreachable!()
    };
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].jid, "ala@demo");
    assert_eq!(list[0].groups, vec!["Znajomi".to_owned()]);
    peer.act(
        "presence",
        json!({ "id": "ala", "status": "busy", "description": "na zebraniu" }),
    );
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Presence { .. })).await,
        Event::Presence { availability: Availability::Busy, ref status, .. } if status == "na zebraniu"
    ));
    handle.send(Command::SendMessage {
        to: "ala@demo/zasob".into(),
        body: "Hej".into(),
        id: None,
    });
    let m = peer.event("send-message").await;
    assert_eq!(
        (m["to"].as_str(), m["body"].as_str()),
        (Some("ala"), Some("Hej"))
    );
    // API 1: akcje API 2 (tu – zmiana jednego kontaktu) są pomijane, a funkcje list – komunikat.
    peer.act("roster-update", json!({ "id": "bob" }));
    peer.act(
        "message",
        json!({ "from": "ala", "body": "Odp", "time": 1_000_000_000 }),
    );
    let m = until(&mut rx, |e| {
        matches!(e, Event::Message { .. } | Event::RosterChanged { .. })
    })
    .await;
    assert!(
        matches!(m, Event::Message { ref body, sent: None, .. } if body == "Odp"),
        "{m:?}"
    );
    handle.send(Command::AddContact {
        jid: "bob@demo".into(),
        name: None,
        groups: Vec::new(),
    });
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Error(_))).await,
        Event::Error(t) if t.contains("nie jest jeszcze dostępna")
    ));
    handle.send(Command::SetPresence {
        availability: Availability::Invisible,
        status: String::new(),
    });
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Error(_))).await,
        Event::Error(t) if t.contains("Niewidoczny")
    ));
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
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
    peer.event("disconnect").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn api2_program_to_plugin() {
    let (handle, mut rx, mut peer) = online(config(2, None)).await;
    handle.send(Command::AddContact {
        jid: "bob@demo".into(),
        name: Some("Bob".into()),
        groups: vec!["Praca".into()],
    });
    let d = peer.event("contact-add").await;
    assert_eq!(
        (d["id"].as_str(), d["name"].as_str()),
        (Some("bob"), Some("Bob"))
    );
    assert_eq!(d["groups"], json!(["Praca"]));
    handle.send(Command::UpdateContact {
        jid: "bob@demo".into(),
        name: None,
        groups: Vec::new(),
    });
    assert_eq!(peer.event("contact-update").await["id"], "bob");
    handle.send(Command::SetBlocked {
        jids: vec!["bob@demo".into(), "x@example.org".into(), "eve@demo".into()],
        block: true,
    });
    assert_eq!(
        peer.event("contact-block").await,
        json!({ "id": "bob", "block": true })
    );
    assert_eq!(peer.event("contact-block").await["id"], "eve");
    handle.send(Command::RemoveContact {
        jid: "bob@demo".into(),
    });
    assert_eq!(peer.event("contact-remove").await["id"], "bob");
    handle.send(Command::Authorize {
        jid: "eve@demo".into(),
        grant: false,
    });
    assert_eq!(
        peer.event("auth-reply").await,
        json!({ "id": "eve", "grant": false })
    );
    handle.send(Command::RequestAuthorization {
        jid: "eve@demo".into(),
    });
    assert_eq!(peer.event("auth-request").await["id"], "eve");
    handle.send(Command::SetPresence {
        availability: Availability::Invisible,
        status: "cicho".into(),
    });
    assert_eq!(
        peer.event("set-status").await,
        json!({ "status": "invisible", "description": "cicho" })
    );
    handle.send(Command::FetchAvatar {
        jid: "eve@demo".into(),
        hash: "ab".repeat(20),
        pep: false,
    });
    assert_eq!(peer.event("avatar-get").await["id"], "eve");
    handle.send(Command::RequestBlocklist);
    peer.event("blocklist-get").await;
    // Polecenie i ustawienia – inne nazwy zdarzeń z programu nie przechodzą.
    handle.send(Command::Plugin {
        name: "socket-data".into(),
        data: json!({}),
    });
    handle.send(Command::Plugin {
        name: "command".into(),
        data: json!({ "command": "katalog" }),
    });
    assert_eq!(peer.event("command").await["command"], "katalog");
    // Zła nazwa nie dotarła przed poleceniem.
    assert!(peer.lines.try_recv().is_err());
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn api2_plugin_to_program() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(2, None);
    cfg.host = Some(host.clone());
    let (handle, mut rx, mut peer) = online(cfg).await;
    peer.act(
        "roster-update",
        json!({ "id": "ala", "name": "Ala", "groups": ["Rodzina"] }),
    );
    match until(&mut rx, |e| matches!(e, Event::RosterChanged { .. })).await {
        Event::RosterChanged {
            jid,
            contact: Some(c),
        } => assert_eq!(
            (jid.as_str(), c.groups),
            ("ala@demo", vec!["Rodzina".to_owned()])
        ),
        e => panic!("{e:?}"),
    }
    peer.act("roster-remove", json!({ "id": "ala" }));
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::RosterChanged { .. })).await,
        Event::RosterChanged {
            jid: "ala@demo".into(),
            contact: None
        }
    );
    peer.act(
        "auth-request",
        json!({ "from": "eve", "nick": "  Ewa\u{0} " }),
    );
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::AuthorizationRequest { .. })).await,
        Event::AuthorizationRequest {
            from: "eve@demo".into(),
            nick: Some("Ewa".into())
        }
    );
    // Wiadomość z innego urządzenia, zaległa z czasem i z czasem spoza zakresu.
    peer.act(
        "message",
        json!({ "sent": true, "to": "eve", "body": "Z telefonu" }),
    );
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::MessageSent { .. })).await,
        Event::MessageSent { ref to, ref body, .. } if to == "eve@demo" && body == "Z telefonu"
    ));
    peer.act(
        "message",
        json!({ "from": "eve", "body": "Zaległa", "time": 1_700_000_000 }),
    );
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Message { .. })).await,
        Event::Message {
            sent: Some(1_700_000_000),
            ..
        }
    ));
    peer.act(
        "message",
        json!({ "from": "eve", "body": "Z przyszłości", "time": 9_999_999_999i64 }),
    );
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Message { .. })).await,
        Event::Message { sent: None, .. }
    ));
    peer.act("blocklist", json!({ "ids": ["eve", "zły@x"] }));
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::Blocklist(_))).await,
        Event::Blocklist(vec!["eve@demo".into()])
    );
    // Awatar: obrazek sprawdzony, skrót liczony przez program; nie-obrazek – odrzucony.
    peer.act(
        "avatar",
        json!({ "id": "eve", "data": B64.encode("nie obrazek") }),
    );
    let png = b"\x89PNG\r\n\x1a\nreszta".to_vec();
    peer.act("avatar", json!({ "id": "eve", "data": B64.encode(&png) }));
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::Avatar { .. })).await,
        Event::Avatar {
            jid: "eve@demo".into(),
            hash: hejka_xmpp::sha1_hex(&png),
            data: png.clone()
        }
    );
    peer.act(
        "avatar-hint",
        json!({ "id": "eve", "hash": "AB".repeat(20) }),
    );
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::AvatarHint { .. })).await,
        Event::AvatarHint { hash: Some(h), .. } if h == "ab".repeat(20)
    ));
    // Wersja awatara (sieć bez skrótów obrazków): klucz z adresu i wersji, ten sam przy
    // obrazku – program pobiera tylko po zmianie wersji. Zła wersja – odrzucona.
    peer.act("avatar-hint", json!({ "id": "eve", "version": "z ła" }));
    peer.act(
        "avatar-hint",
        json!({ "id": "eve", "version": "1700000000" }),
    );
    let key = avatar_key("eve@demo", "1700000000");
    assert_ne!(key, avatar_key("eve@demo", "1700000001"));
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::AvatarHint { .. })).await,
        Event::AvatarHint {
            jid: "eve@demo".into(),
            hash: Some(key.clone()),
            pep: false
        }
    );
    handle.send(Command::FetchAvatar {
        jid: "eve@demo".into(),
        hash: key.clone(),
        pep: false,
    });
    assert_eq!(peer.event("avatar-get").await["version"], "1700000000");
    peer.act(
        "avatar",
        json!({ "id": "eve", "data": B64.encode(&png), "version": "1700000000" }),
    );
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::Avatar { .. })).await,
        Event::Avatar {
            jid: "eve@demo".into(),
            hash: key,
            data: png.clone()
        }
    );
    // Usługi programu: powiadomienie (drugie zaraz po pierwszym – czeka na swoją kolej) i dane
    // wtyczki.
    peer.act("notify", json!({ "title": "T", "text": "Treść" }));
    peer.act("notify", json!({ "text": "Za szybko" }));
    peer.act("storage-set", json!({ "key": "wersja", "value": "7" }));
    peer.act("storage-get", json!({ "key": "wersja" }));
    assert_eq!(
        peer.event("storage").await,
        json!({ "key": "wersja", "value": "7" })
    );
    assert_eq!(
        *host.notes.lock().unwrap(),
        vec![("T".to_owned(), "Treść".to_owned())]
    );
    for _ in 0..300 {
        if host.notes.lock().unwrap().len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(
        host.notes.lock().unwrap()[1],
        (String::new(), "Za szybko".into())
    );
    // HTTP: host spoza listy – odmowa z odpowiedzią (błąd), żeby wtyczka nie czekała bez końca.
    peer.act(
        "http-get",
        json!({ "request": 1, "url": "https://example.org/a" }),
    );
    let r = peer.event("http-response").await;
    assert_eq!((&r["request"], &r["ok"]), (&json!(1), &json!(false)));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Katalog sieci: okno wyszukiwania widzi jedną usługę pod domeną, formularz rdzenia, wyniki
/// wtyczki; zły formularz i nieaktualna odpowiedź nie trafiają do okna jako wyniki.
/// API 3: okno wtyczki – jedno naraz, odpowiedź tylko na otwarte okno, zamknięcie z końcem sesji.
#[tokio::test(flavor = "multi_thread")]
async fn api3_dialog() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    let (handle, mut rx, mut peer) = online(cfg).await;
    let dialogs = |n: usize| {
        let host = host.clone();
        async move {
            for _ in 0..500 {
                if host.dialogs.lock().unwrap().len() >= n {
                    return host.dialogs.lock().unwrap().clone();
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            panic!("{n} okien wtyczki");
        }
    };
    peer.act(
        "dialog",
        json!({ "request": 1, "title": "Kod", "buttons": ["ok", "cancel"],
                "fields": [{ "name": "kod", "max": 4 }] }),
    );
    assert_eq!(dialogs(1).await[0].as_ref().unwrap()["title"], "Kod");
    // Drugie okno, gdy pierwsze otwarte – odmowa; zły przycisk w odpowiedzi – bez zdarzenia.
    peer.act("dialog", json!({ "request": 2, "title": "Inne" }));
    // Punkt synchronizacji: akcje wtyczki do tej chwili są obsłużone.
    peer.act("storage-get", json!({ "key": "x" }));
    peer.event("storage").await;
    // Odmowa nie jest cicha – użytkownik dostaje komunikat (kliknął i nic by się nie otworzyło).
    let Event::Error(e) = until(&mut rx, |e| matches!(e, Event::Error(_))).await else {
        unreachable!()
    };
    assert!(e.contains("już jest otwarte"), "{e}");
    handle.send(Command::Plugin {
        name: "dialog-reply".into(),
        data: json!({ "request": 1, "button": "yes" }),
    });
    handle.send(Command::Plugin {
        name: "dialog-reply".into(),
        data: json!({ "request": 1, "button": "ok", "values": { "kod": "123456" } }),
    });
    assert_eq!(
        peer.event("dialog-reply").await,
        json!({ "request": 1, "button": "ok", "values": { "kod": "1234" } })
    );
    assert_eq!(host.dialogs.lock().unwrap().len(), 1);
    // Okno już odpowiedziało – druga odpowiedź nie przechodzi; nowe okno – tak.
    handle.send(Command::Plugin {
        name: "dialog-reply".into(),
        data: json!({ "request": 1, "button": "ok" }),
    });
    peer.act(
        "dialog",
        json!({ "request": 2, "text": "Sesje", "table": {
        "columns": ["Adres"], "rows": [["1.2.3.4"]] } }),
    );
    assert_eq!(dialogs(2).await[1].as_ref().unwrap()["request"], 2);
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
    assert_eq!(dialogs(3).await[2], None);
    // Po jedynej odpowiedzi wtyczka dostała już tylko rozłączenie.
    assert_eq!(peer.lines.recv().await.unwrap()["event"], "disconnect");
}

/// Powiadomienia wtyczki ponad jedno na sekundę czekają w kolejce, a ponad jej pojemność
/// dołączają się do ostatniego czekającego – żadne nie przepada (dawniej: odrzucane).
#[tokio::test(flavor = "multi_thread")]
async fn notify_queue_keeps_everything() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    let (handle, mut rx, peer) = online(cfg).await;
    let n = NOTIFY_QUEUE + 3;
    for i in 0..n {
        peer.act("notify", json!({ "title": "T", "text": format!("n{i}") }));
    }
    let want = NOTIFY_QUEUE + 1;
    for _ in 0..1500 {
        if host.notes.lock().unwrap().len() >= want {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let notes = host.notes.lock().unwrap().clone();
    assert_eq!(notes.len(), want);
    assert_eq!(notes[0].1, "n0");
    assert_eq!(notes[NOTIFY_QUEUE - 1].1, format!("n{}", NOTIFY_QUEUE - 1));
    // Ostatnie z kolejki niesie też te, które się nie zmieściły.
    let last = &notes[NOTIFY_QUEUE].1;
    for i in NOTIFY_QUEUE..n {
        assert!(last.contains(&format!("n{i}")), "{last}");
    }
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3 (od 0.9.3): wpisy w widoku „Powiadomienia” idą do programu (on sprawdza argumenty
/// i uprawnienie); API 2 – nieznana akcja.
#[tokio::test(flavor = "multi_thread")]
async fn api3_news_to_program() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.features = vec!["rooms".into()];
    cfg.host = Some(host.clone());
    let (handle, mut rx, peer) = online(cfg).await;
    peer.act(
        "news-source",
        json!({ "source": "wzmianki", "name": "Wzmianki" }),
    );
    peer.act(
        "news-item",
        json!({ "source": "wzmianki", "title": "#ogolny" }),
    );
    // Od 0.9.9: `room` – cel w programie (adres pokoju tej sieci); `target` wtyczki – precz.
    peer.act(
        "news-item",
        json!({ "source": "wzmianki", "title": "#inny", "room": "70",
                "target": { "jid": "obcy@x.pl" } }),
    );
    for _ in 0..500 {
        if host.notes.lock().unwrap().len() >= 3 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let notes = host.notes.lock().unwrap().clone();
    assert_eq!(notes[0].0, "news-source");
    assert_eq!(notes[1].0, "news-item");
    assert!(notes[1].1.contains("#ogolny"));
    assert!(!notes[1].1.contains("target"));
    let third: Value = serde_json::from_str(&notes[2].1).unwrap();
    assert!(third.get("room").is_none());
    assert_eq!(third["target"]["room"], true);
    let jid = third["target"]["jid"].as_str().unwrap();
    assert!(jid.starts_with("70@rooms."), "{jid}");
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;

    let host = Arc::new(TestHost::default());
    let mut cfg = config(2, None);
    cfg.host = Some(host.clone());
    let (handle, mut rx, peer) = online(cfg).await;
    peer.act("news-item", json!({ "source": "wzmianki", "title": "x" }));
    peer.act("notify", json!({ "text": "koniec" }));
    for _ in 0..500 {
        if !host.notes.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(host.notes.lock().unwrap()[0].1, "koniec");
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3 (od 0.8.4): okno zostaje otwarte po przycisku z `keep` – następne okno wtyczki
/// (np. animacja losowania) je podmienia; bez niego program zamyka okno po [`KEEP_WAIT`];
/// ✕ w czasie czekania to „cancel” dla wtyczki.
#[tokio::test(flavor = "multi_thread")]
async fn api3_dialog_keep() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    let (handle, mut rx, mut peer) = online(cfg).await;
    let dialogs = |n: usize| {
        let host = host.clone();
        async move {
            for _ in 0..1500 {
                if host.dialogs.lock().unwrap().len() >= n {
                    return host.dialogs.lock().unwrap().clone();
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            panic!("{n} okien wtyczki");
        }
    };
    let reply = |button: &str| Command::Plugin {
        name: "dialog-reply".into(),
        data: json!({ "request": 3, "button": button }),
    };
    peer.act(
        "dialog",
        json!({ "request": 3, "title": "Losowanie", "buttons": ["ok", "cancel"], "keep": ["ok"] }),
    );
    dialogs(1).await;
    handle.send(reply("ok"));
    assert_eq!(peer.event("dialog-reply").await["button"], "ok");
    // Okno czeka – wtyczka podaje okno z animacją (inny numer też wolno), bez zamknięcia.
    peer.act(
        "dialog",
        json!({ "request": 4, "title": "Losowanie", "busy": "draw" }),
    );
    let d = dialogs(2).await;
    assert_eq!(d[1].as_ref().unwrap()["busy"], "wait");
    // ✕ w oknie z animacją – zwykłe „cancel”.
    handle.send(Command::Plugin {
        name: "dialog-reply".into(),
        data: json!({ "request": 4, "button": "cancel" }),
    });
    assert_eq!(peer.event("dialog-reply").await["button"], "cancel");

    // Okno czekające zamknięte przez użytkownika – wtyczka dostaje „cancel” i może nie odpowiadać.
    peer.act(
        "dialog",
        json!({ "request": 3, "title": "Znowu", "buttons": ["ok", "cancel"], "keep": ["ok"] }),
    );
    dialogs(3).await;
    handle.send(reply("ok"));
    peer.event("dialog-reply").await;
    handle.send(reply("cancel"));
    assert_eq!(
        peer.event("dialog-reply").await,
        json!({ "request": 3, "button": "cancel", "values": {} })
    );
    // Druga odpowiedź na to okno już nie przechodzi.
    handle.send(reply("cancel"));

    // Wtyczka milczy po przycisku z `keep` – program zamyka okno po terminie.
    peer.act(
        "dialog",
        json!({ "request": 3, "title": "Cisza", "buttons": ["ok"], "keep": ["ok"] }),
    );
    let before = dialogs(4).await.len();
    handle.send(reply("ok"));
    peer.event("dialog-reply").await;
    let start = std::time::Instant::now();
    let d = dialogs(before + 1).await;
    assert_eq!(d[before], None);
    assert!(start.elapsed() >= KEEP_WAIT - Duration::from_millis(500));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
    // Wtyczka dostała tylko rozłączenie – bez drugiego „cancel”.
    assert_eq!(peer.lines.recv().await.unwrap()["event"], "disconnect");
}

/// API 3: nowe hasło konta – tylko wpisane przez użytkownika w polu hasła okna wtyczki.
#[tokio::test(flavor = "multi_thread")]
async fn api3_account_password() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    let (handle, mut rx, mut peer) = online(cfg).await;
    let sync = |peer: &Peer| peer.act("storage-get", json!({ "key": "x" }));
    // Bez okna – odmowa.
    peer.act("account-password", json!({ "password": "nowe-haslo" }));
    peer.act(
        "dialog",
        json!({ "request": 9, "title": "Zmiana hasła",
                "fields": [{ "name": "nowe", "kind": "password" }, { "name": "kod" }] }),
    );
    sync(&peer);
    peer.event("storage").await;
    handle.send(Command::Plugin {
        name: "dialog-reply".into(),
        data: json!({ "request": 9, "button": "ok", "values": { "nowe": "nowe-haslo", "kod": "ab" } }),
    });
    peer.event("dialog-reply").await;
    // Wartość pola tekstowego to nie hasło; inne hasło – odmowa; wpisane – zapisane raz.
    peer.act("account-password", json!({ "password": "ab" }));
    peer.act("account-password", json!({ "password": "inne" }));
    peer.act("account-password", json!({ "password": "nowe-haslo" }));
    peer.act("account-password", json!({ "password": "nowe-haslo" }));
    sync(&peer);
    peer.event("storage").await;
    assert_eq!(*host.passwords.lock().unwrap(), ["nowe-haslo"]);
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3: hasło z sieci (`source: "network"`) – tylko po potwierdzeniu w oknie wtyczki, raz,
/// bez znaków sterujących i do limitu długości.
#[tokio::test(flavor = "multi_thread")]
async fn api3_account_password_from_network() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    let (handle, mut rx, mut peer) = online(cfg).await;
    let sync = |peer: &Peer| peer.act("storage-get", json!({ "key": "x" }));
    // Bez okna – odmowa.
    peer.act(
        "account-password",
        json!({ "password": "tok-0", "source": "network" }),
    );
    peer.act(
        "dialog",
        json!({ "request": 4, "title": "Logowanie", "buttons": ["ok", "cancel"] }),
    );
    sync(&peer);
    peer.event("storage").await;
    // „Anuluj” nie upoważnia.
    handle.send(Command::Plugin {
        name: "dialog-reply".into(),
        data: json!({ "request": 4, "button": "cancel", "values": {} }),
    });
    peer.event("dialog-reply").await;
    peer.act(
        "account-password",
        json!({ "password": "tok-1", "source": "network" }),
    );
    peer.act(
        "dialog",
        json!({ "request": 5, "title": "Logowanie", "buttons": ["ok", "cancel"] }),
    );
    sync(&peer);
    peer.event("storage").await;
    handle.send(Command::Plugin {
        name: "dialog-reply".into(),
        data: json!({ "request": 5, "button": "ok", "values": {} }),
    });
    peer.event("dialog-reply").await;
    // Złe (sterujące, za długie) – odrzucone bez zużycia; dobre – raz.
    peer.act(
        "account-password",
        json!({ "password": "a\nb", "source": "network" }),
    );
    peer.act(
        "account-password",
        json!({ "password": "x".repeat(5000), "source": "network" }),
    );
    peer.act(
        "account-password",
        json!({ "password": "tok-2", "source": "network" }),
    );
    peer.act(
        "account-password",
        json!({ "password": "tok-3", "source": "network" }),
    );
    sync(&peer);
    peer.event("storage").await;
    assert_eq!(*host.passwords.lock().unwrap(), ["tok-2"]);
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3: para kluczy programu – klucz publiczny dla wtyczki, odszyfrowanie przez program,
/// limit kluczy, nieznany klucz, usunięcie.
#[tokio::test(flavor = "multi_thread")]
async fn api3_keypair() {
    use rsa::pkcs8::DecodePublicKey;
    let mut cfg = config(3, None);
    cfg.host = Some(Arc::new(TestHost::default()));
    let (handle, mut rx, mut peer) = online(cfg).await;
    let t = Instant::now();
    peer.act(
        "keypair-create",
        json!({ "request": 1, "kind": "rsa-oaep-2048" }),
    );
    let k = peer.event("keypair").await;
    eprintln!("klucz RSA-2048 programu: {:?}", t.elapsed());
    assert_eq!(k["request"], 1);
    let id = k["key"].as_u64().unwrap();
    let der = B64.decode(k["public_key"].as_str().unwrap()).unwrap();
    let public = rsa::RsaPublicKey::from_public_key_der(&der).unwrap();
    let enc = public
        .encrypt(
            &mut rand_core::OsRng,
            rsa::Oaep::new::<sha2::Sha256>(),
            b"tok.en",
        )
        .unwrap();
    peer.act(
        "keypair-decrypt",
        json!({ "request": 2, "key": id, "data": B64.encode(&enc) }),
    );
    let d = peer.event("keypair-decrypted").await;
    assert_eq!(d["request"], 2);
    assert_eq!(B64.decode(d["data"].as_str().unwrap()).unwrap(), b"tok.en");
    // Nieznany klucz i zły rodzaj – odrzucone (bez zdarzenia); po usunięciu klucza – też.
    peer.act(
        "keypair-decrypt",
        json!({ "request": 3, "key": 999, "data": B64.encode(&enc) }),
    );
    peer.act("keypair-create", json!({ "request": 4, "kind": "rsa-512" }));
    peer.act("keypair-drop", json!({ "key": id }));
    peer.act(
        "keypair-decrypt",
        json!({ "request": 5, "key": id, "data": B64.encode(&enc) }),
    );
    peer.act("storage-get", json!({ "key": "x" }));
    peer.event("storage").await;
    // Limit: 4 naraz – piąta prośba odrzucona.
    for r in 10..15 {
        peer.act(
            "keypair-create",
            json!({ "request": r, "kind": "rsa-oaep-2048" }),
        );
    }
    let mut got = Vec::new();
    for _ in 0..4 {
        got.push(peer.event("keypair").await["request"].as_u64().unwrap());
    }
    got.sort_unstable();
    assert_eq!(got, [10, 11, 12, 13]);
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3: opis stanu przycięty do limitu sieci.
#[tokio::test(flavor = "multi_thread")]
async fn api3_description_limit() {
    let mut cfg = config(3, None);
    cfg.description_limit = Some(5);
    let (handle, mut rx, mut peer) = online(cfg).await;
    handle.send(Command::SetPresence {
        availability: Availability::Away,
        status: "Zaraz wracam".into(),
    });
    assert_eq!(
        peer.event("set-status").await,
        json!({ "status": "away", "description": "Zaraz" })
    );
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3: wizytówka kontaktu i własna – pola sprawdzone i oczyszczone przez rdzeń.
#[tokio::test(flavor = "multi_thread")]
async fn api3_vcard() {
    let mut cfg = config(3, None);
    cfg.features = vec!["vcard".into()];
    let (handle, mut rx, mut peer) = online(cfg).await;
    handle.send(Command::RequestVCard {
        jid: Some("bob@demo".into()),
        room: None,
    });
    assert_eq!(peer.event("vcard-get").await, json!({ "id": "bob" }));
    handle.send(Command::RequestVCard {
        jid: None,
        room: None,
    });
    assert_eq!(peer.event("vcard-get").await, json!({ "id": "ja" }));
    peer.act("vcard", json!({ "id": "bob", "card": { "html": "<b>" } }));
    peer.act(
        "vcard",
        json!({ "id": "bob", "card": { "full_name": "Bob\u{7} Nowak", "home": { "locality": "Kraków" } } }),
    );
    let Event::VCard { jid, card } = until(&mut rx, |e| matches!(e, Event::VCard { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(jid.as_deref(), Some("bob@demo"));
    assert_eq!(
        (card.full_name.as_str(), card.home.locality.as_str()),
        ("Bob  Nowak", "Kraków")
    );
    peer.act("vcard", json!({ "id": "ja" }));
    assert_eq!(
        next(&mut rx).await,
        Event::VCard {
            jid: None,
            card: Box::default()
        }
    );
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3: identyfikator wiadomości, potwierdzenia, błąd wiadomości i prośba o uwagę.
#[tokio::test(flavor = "multi_thread")]
async fn api3_acks_and_attention() {
    let (handle, mut rx, mut peer) = online(config(3, None)).await;
    handle.send(Command::SendMessage {
        to: "bob@demo".into(),
        body: "Hej".into(),
        id: Some("m-1".into()),
    });
    assert_eq!(
        peer.event("send-message").await,
        json!({ "to": "bob", "body": "Hej", "id": "m-1" })
    );
    handle.send(Command::SendAttention {
        to: "bob@demo".into(),
    });
    assert_eq!(peer.event("attention").await, json!({ "to": "bob" }));
    // Przeczytana rozmowa (API 3); adres spoza sieci – pominięty bez zdarzenia.
    handle.send(Command::MarkRead {
        jid: "obcy@example.org".into(),
    });
    handle.send(Command::MarkRead {
        jid: "bob@demo/telefon".into(),
    });
    assert_eq!(peer.event("chat-read").await, json!({ "to": "bob" }));
    peer.act(
        "message-ack",
        json!({ "from": "bob", "id": "m 1", "state": "read" }),
    );
    peer.act(
        "message-ack",
        json!({ "from": "bob", "id": "m-1", "state": "delivered" }),
    );
    assert_eq!(
        until(&mut rx, |e| matches!(
            e,
            Event::Delivered { .. } | Event::Displayed { .. }
        ))
        .await,
        Event::Delivered {
            from: "bob@demo".into(),
            id: "m-1".into()
        }
    );
    peer.act(
        "message-ack",
        json!({ "from": "bob", "id": "m-1", "state": "read" }),
    );
    assert_eq!(
        next(&mut rx).await,
        Event::Displayed {
            from: "bob@demo".into(),
            id: "m-1".into()
        }
    );
    peer.act(
        "message-error",
        json!({ "to": "bob", "id": "m-1", "text": "brak\nkontaktu" }),
    );
    assert_eq!(
        next(&mut rx).await,
        Event::NotSent {
            peer: "bob@demo".into(),
            id: "m-1".into(),
            text: "brak kontaktu".into()
        }
    );
    peer.act("attention", json!({ "from": "bob" }));
    assert_eq!(
        next(&mut rx).await,
        Event::Attention {
            from: "bob@demo".into()
        }
    );
    // Przeczytana w innym programie: bez adresata – błąd akcji, nie zdarzenie.
    peer.act("read-elsewhere", json!({}));
    peer.act("read-elsewhere", json!({ "from": "bob" }));
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::ReadElsewhere { .. })).await,
        Event::ReadElsewhere {
            peer: "bob@demo".into()
        }
    );
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3: zaczepy – zgłoszenie i wysyłka przez program, wiadomość od innej wtyczki jako `hook`.
#[tokio::test(flavor = "multi_thread")]
async fn api3_hooks() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    let (handle, mut rx, mut peer) = online(cfg).await;
    peer.act("hook-register", json!({ "name": "gra/ruch" }));
    peer.act(
        "hook-send",
        json!({ "name": "gra/ruch", "data": { "n": 1 } }),
    );
    peer.act("hook-send", json!({ "data": 1 }));
    peer.act("storage-get", json!({ "key": "x" }));
    peer.event("storage").await;
    assert_eq!(*host.hooks.lock().unwrap(), ["gra/ruch"]);
    assert_eq!(
        *host.hook_sent.lock().unwrap(),
        [("gra/ruch".to_owned(), json!({ "n": 1 }))]
    );
    let msg = json!({ "name": "gra/ruch", "data": { "n": 2 }, "from": "inna" });
    handle.send(Command::Plugin {
        name: "hook".into(),
        data: msg.clone(),
    });
    assert_eq!(peer.event("hook").await, msg);
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 2: bez identyfikatora wiadomości i bez prośby o uwagę.
#[tokio::test(flavor = "multi_thread")]
async fn api2_without_acks() {
    let (handle, mut rx, mut peer) = online(config(2, None)).await;
    handle.send(Command::SendAttention {
        to: "bob@demo".into(),
    });
    handle.send(Command::SendMessage {
        to: "bob@demo".into(),
        body: "Hej".into(),
        id: Some("m-1".into()),
    });
    let v = peer.lines.recv().await.unwrap();
    assert_eq!(v["event"], "send-message");
    assert_eq!(v["data"], json!({ "to": "bob", "body": "Hej" }));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Moduł API 2 nie dostaje odpowiedzi okna (i nie może okna otworzyć).
#[tokio::test(flavor = "multi_thread")]
async fn api2_has_no_dialogs() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(2, None);
    cfg.host = Some(host.clone());
    let (handle, mut rx, mut peer) = online(cfg).await;
    peer.act("dialog", json!({ "request": 1, "title": "Kod" }));
    handle.send(Command::Plugin {
        name: "dialog-reply".into(),
        data: json!({ "request": 1, "button": "ok" }),
    });
    handle.send(Command::Plugin {
        name: "command".into(),
        data: json!({ "command": "x" }),
    });
    // Odpowiedź okna nie dotarła przed poleceniem.
    assert_eq!(peer.lines.recv().await.unwrap()["event"], "command");
    assert!(host.dialogs.lock().unwrap().is_empty());
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn api2_directory() {
    let mut cfg = config(2, None);
    cfg.directory = Some("Numer".into());
    let (handle, mut rx, mut peer) = online(cfg).await;
    let query = |query, jid: &str| Command::Query {
        query,
        jid: jid.into(),
        node: None,
    };
    handle.send(query(hejka_xmpp::Query::DiscoItems, "demo"));
    match until(&mut rx, |e| matches!(e, Event::DiscoItems { .. })).await {
        Event::DiscoItems { jid, items, .. } => {
            assert_eq!((jid.as_str(), items.len()), ("demo", 1));
            assert_eq!(items[0].jid, "demo");
        }
        e => panic!("{e:?}"),
    }
    handle.send(query(hejka_xmpp::Query::DiscoInfo, "demo"));
    match until(&mut rx, |e| matches!(e, Event::DiscoInfo { .. })).await {
        Event::DiscoInfo { features, .. } => assert_eq!(features, ["jabber:iq:search"]),
        e => panic!("{e:?}"),
    }
    handle.send(query(hejka_xmpp::Query::Search, "DEMO"));
    match until(&mut rx, |e| matches!(e, Event::SearchForm { .. })).await {
        Event::SearchForm { service, form, .. } => {
            assert_eq!(service, "demo");
            assert_eq!(form.fields[0].label, "Numer");
        }
        e => panic!("{e:?}"),
    }
    // Inna usługa w tej sieci – brak.
    handle.send(query(hejka_xmpp::Query::Search, "inny.example.org"));
    let submit = |answer: Vec<(&str, &str)>| Command::Submit {
        query: hejka_xmpp::Query::Search,
        jid: "demo".into(),
        answer: answer
            .into_iter()
            .map(|(k, v)| (k.to_owned(), vec![v.to_owned()]))
            .collect(),
        legacy: false,
    };
    // Bez kryteriów – komunikat i pusta tabela, wtyczka nic nie dostaje.
    handle.send(submit(vec![("active", "1")]));
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Error(_))).await,
        Event::Error(t) if t.contains("co najmniej")
    ));
    assert!(matches!(
        next(&mut rx).await,
        Event::SearchResults { results, .. } if results.rows.is_empty()
    ));
    handle.send(submit(vec![("city", "Wzdów"), ("gender", "female")]));
    let d = peer.event("directory-search").await;
    assert_eq!(
        (
            d["city"].as_str(),
            d["gender"].as_str(),
            d["active"].as_bool()
        ),
        (Some("Wzdów"), Some("female"), Some(false))
    );
    let req = d["request"].as_u64().unwrap();
    // Odpowiedź na inne wyszukiwanie – pominięta.
    peer.act(
        "directory-result",
        json!({ "request": req + 5, "items": [] }),
    );
    peer.act(
        "directory-result",
        json!({ "request": req, "items": [{ "id": "555", "nick": "Ala", "status": "busy" }] }),
    );
    match until(&mut rx, |e| matches!(e, Event::SearchResults { .. })).await {
        Event::SearchResults { service, results } => {
            assert_eq!(service, "demo");
            assert_eq!(results.rows.len(), 1, "{results:?}");
            assert_eq!(results.rows[0][0], "555@demo");
            assert_eq!(results.rows[0][6], "Nie przeszkadzać");
        }
        e => panic!("{e:?}"),
    }
    // Błąd katalogu – komunikat i pusta tabela.
    handle.send(submit(vec![("nick", "Ala")]));
    let req = peer.event("directory-search").await["request"].clone();
    peer.act(
        "directory-result",
        json!({ "request": req, "error": "katalog nie odpowiada" }),
    );
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Error(_))).await,
        Event::Error(t) if t.contains("nie odpowiada")
    ));
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::SearchResults { .. })).await,
        Event::SearchResults { results, .. } if results.rows.is_empty()
    ));
    handle.send(Command::Disconnect);
}

#[tokio::test(flavor = "multi_thread")]
async fn sockets_outside_allow_list_are_refused() {
    // Bez serwera w koncie wtyczka łączy się z domyślnym serwerem – spoza (pustej) listy.
    let (handle, mut rx) = spawn(config(2, None)).unwrap();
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
    let mut c = config(1, Some(("localhost".into(), 1)));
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
fn ids_versions_and_bad_modules() {
    assert!(valid_id("12345") && valid_id("a.b-c_d"));
    assert!(!valid_id("") && !valid_id("a@b") && !valid_id("a/b") && !valid_id(&"1".repeat(65)));
    let mut c = config(1, None);
    c.module = Arc::new(b"\0asm\x01\0\0\0".to_vec());
    assert!(matches!(spawn(c), Err(PluginError::Load(_))));
    for api in [0, 4] {
        assert!(matches!(spawn(config(api, None)), Err(PluginError::Load(e)) if e.contains("API")));
    }
}

#[test]
fn http_addresses() {
    assert_eq!(
        url_host("https://Avatars.GG.pl:443/a?b"),
        Ok(("avatars.gg.pl".into(), false))
    );
    assert_eq!(
        url_host("http://avatars.gg.pl/555/s,big"),
        Ok(("avatars.gg.pl".into(), true))
    );
    for bad in [
        "ftp://a.pl/",
        "http://a.pl:8080/",
        "https://user@a.pl/",
        "https://10.0.0.1/",
        "http://10.0.0.1/",
        "https://[::1]/",
        "https://localhost/",
        "https://a pl/",
    ] {
        assert!(url_host(bad).is_err(), "{bad}");
    }
    assert!(host_matches("*.gg.pl", "avatars.gg.pl"));
    assert!(!host_matches("*.gg.pl", "gg.pl") && !host_matches("*.gg.pl", "evilgg.pl"));
    assert!(host_matches("gg.pl", "gg.pl") && !host_matches("gg.pl", "a.gg.pl"));
}

#[test]
fn sent_times() {
    assert_eq!(sent_time(&json!({})), Ok(None));
    assert_eq!(
        sent_time(&json!({ "time": 1_700_000_000 })),
        Ok(Some(1_700_000_000))
    );
    assert_eq!(sent_time(&json!({ "time": 5 })), Ok(None));
    assert!(sent_time(&json!({ "time": "x" })).is_err());
}

/// `http-post`: treść tekstem do limitu, typ treści sprawdzany (bez dopisywania nagłówków).
#[test]
fn http_post_body() {
    assert_eq!(
        post_body(&json!({ "body": "a=1" })).unwrap(),
        ("a=1".to_owned(), "text/plain; charset=utf-8".to_owned())
    );
    assert_eq!(
        post_body(&json!({ "type": "application/json" })).unwrap().1,
        "application/json"
    );
    assert!(post_body(&json!({ "body": 5 })).is_err());
    assert!(post_body(&json!({ "body": "x".repeat(HTTP_POST_MAX + 1) })).is_err());
    assert!(post_body(&json!({ "type": "text/plain\r\nX-A: 1" })).is_err());
}

/// Lista pokoi sieci w widoku „Czaty” (API 3, `room-list`): usługa `rooms.<domena>`, foldery jako
/// węzły, opis pokoju z odpowiedzi, błąd wtyczki, wejście z listy.
#[tokio::test(flavor = "multi_thread")]
async fn api3_room_list() {
    let mut cfg = config(3, None);
    cfg.features = vec!["rooms".into(), "room-list".into()];
    let (handle, mut rx, mut peer) = online(cfg).await;
    let q = |query, jid: &str, node: Option<&str>| Command::Query {
        query,
        jid: jid.into(),
        node: node.map(Into::into),
    };
    handle.send(q(hejka_xmpp::Query::DiscoInfo, "rooms.demo", None));
    match next(&mut rx).await {
        Event::DiscoInfo {
            jid, identities, ..
        } => {
            assert_eq!(jid, "rooms.demo");
            assert_eq!(identities[0].category, "conference");
        }
        e => panic!("{e:?}"),
    }
    handle.send(q(hejka_xmpp::Query::DiscoItems, "rooms.demo", None));
    assert_eq!(
        peer.event("room-list").await,
        json!({ "request": 1, "folder": null })
    );
    // Odpowiedź na inne zapytanie – odrzucona.
    peer.act("room-list", json!({ "request": 7, "items": [] }));
    peer.act(
        "room-list",
        json!({ "request": 1, "items": [
            { "id": "g1", "name": "Serwer\u{7} Pierwszy", "folder": true, "count": 3 },
            { "id": "zły adres@x", "name": "pominięty" },
            { "id": "c1", "name": "#ogolny", "group": "Ogólne", "count": 5, "topic": "Witaj" }
        ] }),
    );
    match next(&mut rx).await {
        Event::DiscoItems { jid, node, items } => {
            assert_eq!(jid, "rooms.demo");
            assert_eq!(node, None);
            assert_eq!(items.len(), 2);
            assert_eq!(items[0].jid, "rooms.demo");
            assert_eq!(items[0].node.as_deref(), Some("g1"));
            assert_eq!(items[0].name, "Serwer  Pierwszy");
            assert_eq!(items[1].jid, "c1@rooms.demo");
        }
        e => panic!("{e:?}"),
    }
    handle.send(q(hejka_xmpp::Query::DiscoInfo, "c1@rooms.demo", None));
    match next(&mut rx).await {
        Event::DiscoInfo {
            identities,
            extended,
            ..
        } => {
            assert_eq!(identities[0].name, "#ogolny");
            assert!(extended.contains(&("muc#roominfo_occupants".into(), "5".into())));
            assert!(extended.contains(&("x-hejka#group".into(), "Ogólne".into())));
        }
        e => panic!("{e:?}"),
    }
    handle.send(q(hejka_xmpp::Query::DiscoInfo, "rooms.demo", Some("g1")));
    match next(&mut rx).await {
        Event::DiscoInfo { node, extended, .. } => {
            assert_eq!(node.as_deref(), Some("g1"));
            assert_eq!(extended, vec![("x-hejka#count".into(), "3".into())]);
        }
        e => panic!("{e:?}"),
    }
    handle.send(q(hejka_xmpp::Query::DiscoItems, "rooms.demo", Some("g1")));
    assert_eq!(
        peer.event("room-list").await,
        json!({ "request": 2, "folder": "g1" })
    );
    peer.act(
        "room-list",
        json!({ "request": 2, "error": "brak dostępu" }),
    );
    assert!(matches!(
        next(&mut rx).await,
        Event::QueryFailed { reason, .. } if reason == "brak dostępu"
    ));
    handle.send(Command::JoinRoom {
        room: "c1@rooms.demo".into(),
        nick: "ja".into(),
        password: None,
        history: false,
    });
    assert_eq!(peer.event("room-join").await, json!({ "room": "c1" }));
}

/// Drzewo kanałów (funkcja `channels`, od 0.9.5): przyjęte ze zdolnościami sieci, błędne – odrzucone
/// bez zdarzenia (poprzednie drzewo zostaje w programie).
#[tokio::test(flavor = "multi_thread")]
async fn api3_channels_tree() {
    let mut cfg = config(3, None);
    cfg.features = vec!["rooms".into(), "room-list".into(), "channels".into()];
    cfg.conversation = vec!["spaces".into(), "mentions".into()];
    let (_handle, mut rx, peer) = online(cfg).await;
    peer.act(
        "channels",
        json!({ "items": [
            { "id": "s1", "kind": "space", "name": "Hejka" },
            { "id": "c1", "kind": "channel", "parent": "s1", "name": "ogólny", "mentions": 2, "muted": true }
        ] }),
    );
    // Wątek bez zdolności „threads” – cała lista odrzucona; potem poprawna.
    peer.act(
        "channels",
        json!({ "items": [{ "id": "c1", "kind": "channel", "name": "a" }, { "id": "t", "kind": "thread", "parent": "c1", "name": "t" }] }),
    );
    peer.act("channels", json!({ "items": [] }));
    let mut trees = Vec::new();
    while trees.len() < 2 {
        if let Event::Channels { nodes } = next(&mut rx).await {
            trees.push(nodes);
        }
    }
    assert_eq!(trees[0].len(), 2);
    assert_eq!((trees[0][1].mentions, trees[0][1].muted), (2, false));
    assert!(trees[1].is_empty());
}

/// Konferencje sieci (API 3, `rooms`): tworzenie, wejście, uczestnicy, wiadomości w obie strony,
/// zaproszenie przyjęte i odrzucone, wyjście; bez funkcji `rooms` – odmowa.
#[tokio::test(flavor = "multi_thread")]
async fn api3_rooms() {
    let mut cfg = config(3, None);
    cfg.features = vec!["rooms".into()];
    let (handle, mut rx, mut peer) = online(cfg).await;
    handle.send(Command::Plugin {
        name: "room-create".into(),
        data: json!({ "participants": ["ala@demo", "bob@demo", "ala@demo", "obcy@example.org"] }),
    });
    // Uczestnik spoza sieci – cała prośba odrzucona.
    assert!(matches!(next(&mut rx).await, Event::Error(_)));
    handle.send(Command::Plugin {
        name: "room-create".into(),
        data: json!({ "participants": ["ala@demo", "bob@demo", "ala@demo", "ja@demo"] }),
    });
    assert_eq!(
        peer.event("room-create").await,
        json!({ "participants": ["ala", "bob"] })
    );
    // Wiadomość z pokoju, w którym sesji nie ma – odrzucona.
    peer.act(
        "room-message",
        json!({ "room": "k1", "from": "ala", "body": "x" }),
    );
    peer.act(
        "room-joined",
        json!({ "room": "k1", "title": "Nar\u{7}ada", "participants": ["ala", "bob", "zły@adres"] }),
    );
    assert_eq!(
        next(&mut rx).await,
        Event::RoomJoined {
            room: "k1@rooms.demo".into(),
            nick: "ja".into(),
            created: false
        }
    );
    let mut nicks = Vec::new();
    for _ in 0..3 {
        let Event::Occupant { occupant, .. } = next(&mut rx).await else {
            panic!("uczestnik")
        };
        nicks.push(occupant.nick);
    }
    assert_eq!(nicks, ["ja", "ala", "bob"]);
    assert!(matches!(next(&mut rx).await, Event::RoomTitle { title, .. } if title == "Nar ada"));
    peer.act(
        "room-message",
        json!({ "room": "k1", "from": "ala", "body": "Cześć wszystkim" }),
    );
    assert_eq!(
        next(&mut rx).await,
        Event::RoomMessage {
            room: "k1@rooms.demo".into(),
            nick: "ala".into(),
            body: "Cześć wszystkim".into(),
            time: None,
            truncated: false,
            ids: Default::default(),
            extra: Default::default()
        }
    );
    peer.act(
        "room-participant",
        json!({ "room": "k1", "id": "bob", "present": false }),
    );
    assert!(matches!(
        next(&mut rx).await,
        Event::Occupant { removed: true, occupant, .. } if occupant.nick == "bob"
    ));
    // Pseudonim (od 0.9.2): wpis pod loginem znika, pojawia się pseudonim; powtórzony – z loginem.
    peer.act(
        "room-message",
        json!({ "room": "k1", "from": "ala", "nick": "Ala\u{7} Nowak", "body": "Już z nazwą" }),
    );
    assert!(matches!(
        next(&mut rx).await,
        Event::Occupant { removed: true, occupant, .. } if occupant.nick == "ala"
    ));
    assert!(matches!(
        next(&mut rx).await,
        Event::Occupant { removed: false, occupant, .. }
            if occupant.nick == "Ala  Nowak" && occupant.jid.as_deref() == Some("ala@demo")
    ));
    assert!(matches!(
        next(&mut rx).await,
        Event::RoomMessage { nick, .. } if nick == "Ala  Nowak"
    ));
    peer.act(
        "room-participant",
        json!({ "room": "k1", "id": "ola", "nick": "Ala  Nowak", "present": true }),
    );
    next(&mut rx).await;
    assert!(matches!(
        next(&mut rx).await,
        Event::Occupant { removed: false, occupant, .. } if occupant.nick == "Ala  Nowak (ola)"
    ));
    // Ta sama nazwa drugi raz – bez zmian na liście.
    peer.act(
        "room-message",
        json!({ "room": "k1", "from": "ala", "nick": "Ala  Nowak", "body": "x" }),
    );
    let ev = next(&mut rx).await;
    assert!(
        matches!(&ev, Event::RoomMessage { nick, .. } if nick == "Ala  Nowak"),
        "{ev:?}"
    );
    // Własna wiadomość: od razu w oknie (sieć jej nie odsyła) i do wtyczki.
    handle.send(Command::SendRoomMessage {
        room: "k1@rooms.demo".into(),
        body: "Hej".into(),
        reply_to: String::new(),
    });
    assert!(matches!(
        next(&mut rx).await,
        Event::RoomMessage { nick, body, .. } if nick == "ja" && body == "Hej"
    ));
    let sent = peer.event("room-send").await;
    assert_eq!(
        (&sent["room"], &sent["body"]),
        (&json!("k1"), &json!("Hej"))
    );
    assert!(
        sent["id"]
            .as_str()
            .is_some_and(hejka_xmpp::valid_message_id),
        "{sent}"
    );
    handle.send(Command::InviteToRoom {
        room: "k1@rooms.demo".into(),
        jid: "ewa@demo".into(),
        reason: String::new(),
    });
    assert_eq!(
        peer.event("room-invite").await,
        json!({ "room": "k1", "id": "ewa" })
    );
    // Przeczytany pokój – tylko taki, w którym jesteśmy.
    handle.send(Command::MarkRead {
        jid: "k9@rooms.demo".into(),
    });
    handle.send(Command::MarkRead {
        jid: "k1@rooms.demo".into(),
    });
    assert_eq!(peer.event("room-read").await, json!({ "room": "k1" }));
    // Przeczytany w innym programie – tylko pokój, w którym jesteśmy.
    peer.act("read-elsewhere", json!({ "room": "k9" }));
    peer.act("read-elsewhere", json!({ "room": "k1" }));
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::ReadElsewhere { .. })).await,
        Event::ReadElsewhere {
            peer: "k1@rooms.demo".into()
        }
    );
    // Funkcji pokoju, których sieć nie ma – komunikat w pokoju, nic do wtyczki.
    handle.send(Command::SetRoomSubject {
        room: "k1@rooms.demo".into(),
        subject: "x".into(),
    });
    assert!(matches!(next(&mut rx).await, Event::RoomError { .. }));
    handle.send(Command::LeaveRoom {
        room: "k1@rooms.demo".into(),
    });
    assert!(matches!(next(&mut rx).await, Event::RoomLeft { room, .. } if room == "k1@rooms.demo"));
    assert_eq!(peer.event("room-leave").await, json!({ "room": "k1" }));
    // Zaproszenie: przyjęte wejściem do pokoju, drugie – odrzucone; bez zaproszenia – odmowa.
    peer.act(
        "room-invitation",
        json!({ "room": "k2", "from": "ala", "text": "Chodź" }),
    );
    assert_eq!(
        next(&mut rx).await,
        Event::RoomInvitation {
            room: "k2@rooms.demo".into(),
            from: "ala@demo".into(),
            reason: "Chodź".into(),
            password: None
        }
    );
    handle.send(Command::JoinRoom {
        room: "k2@rooms.demo".into(),
        nick: "ja".into(),
        password: None,
        history: false,
    });
    assert_eq!(
        peer.event("room-invite-reply").await,
        json!({ "room": "k2", "accept": true })
    );
    peer.act("room-invitation", json!({ "room": "k3", "from": "bob" }));
    assert!(matches!(next(&mut rx).await, Event::RoomInvitation { .. }));
    handle.send(Command::Plugin {
        name: "room-decline".into(),
        data: json!({ "room": "k3@rooms.demo" }),
    });
    assert_eq!(
        peer.event("room-invite-reply").await,
        json!({ "room": "k3", "accept": false })
    );
    handle.send(Command::JoinRoom {
        room: "k3@rooms.demo".into(),
        nick: "ja".into(),
        password: None,
        history: false,
    });
    assert!(matches!(next(&mut rx).await, Event::RoomError { .. }));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;

    // Sieć bez funkcji `rooms`: akcje pokojów odrzucone, polecenia – komunikat.
    let (handle, mut rx, peer) = online(config(3, None)).await;
    peer.act("room-joined", json!({ "room": "k1" }));
    handle.send(Command::SendRoomMessage {
        room: "k1@rooms.demo".into(),
        body: "x".into(),
        reply_to: String::new(),
    });
    assert!(matches!(next(&mut rx).await, Event::RoomError { .. }));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Obrazki w wiadomościach (API 3, `images`): sprawdzone, zapisane pod nazwą rdzenia, znaczniki
/// w treści zamienione; obcy znacznik przestaje nim być; obrazek z okna – `send-image`.
#[tokio::test(flavor = "multi_thread")]
async fn api3_images() {
    let png = b"\x89PNG\r\n\x1a\nobrazek".to_vec();
    let name = format!("{}.png", hejka_xmpp::sha1_hex(&png));
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.features = vec!["images".into()];
    let (handle, mut rx, peer) = online(cfg).await;
    // SVG, za dużo obrazków, zły `type` – cała wiadomość odrzucona.
    peer.act(
        "message",
        json!({ "from": "ala", "body": "x", "images": [{ "name": "a", "data": B64.encode("<svg/>") }] }),
    );
    peer.act(
        "message",
        json!({ "from": "ala", "body": "x", "images": [{ "name": "a", "type": "image/gif", "data": B64.encode(&png) }] }),
    );
    peer.act(
        "message",
        json!({ "from": "ala", "body": "Zobacz {image:kot.png} i {image:../x}",
                "images": [{ "name": "kot.png", "type": "image/png", "data": B64.encode(&png) }] }),
    );
    let Event::Message { body, .. } = next(&mut rx).await else {
        panic!("wiadomość")
    };
    assert_eq!(body, format!("Zobacz {{image:{name}}} i [obrazek ../x]"));
    // Obrazek bez znacznika i bez tekstu – sam znacznik.
    peer.act(
        "message",
        json!({ "from": "ala", "body": "", "images": [{ "name": "b", "data": B64.encode(&png) }] }),
    );
    let Event::Message { body, .. } = next(&mut rx).await else {
        panic!("wiadomość")
    };
    assert_eq!(body, format!("{{image:{name}}}"));
    assert_eq!(host.images.lock().unwrap().len(), 2);
    handle.send(Command::Plugin {
        name: "send-image".into(),
        data: json!({ "to": "bob@demo", "name": "zdjęcie/1.png", "data": B64.encode(&png) }),
    });
    let mut peer = peer;
    let ev = peer.event("send-image").await;
    assert_eq!(
        (ev["to"].as_str(), ev["type"].as_str()),
        (Some("bob"), Some("image/png"))
    );
    assert!(!ev["name"].as_str().unwrap().contains('/'));
    handle.send(Command::Plugin {
        name: "send-image".into(),
        data: json!({ "to": "bob@demo", "name": "a.svg", "data": B64.encode("<svg/>") }),
    });
    assert!(matches!(next(&mut rx).await, Event::Error(_)));
    // Bez `image-album` – `send-images` odrzucone.
    handle.send(Command::Plugin {
        name: "send-images".into(),
        data: json!({ "to": "bob@demo", "images": [
            { "name": "a.png", "data": B64.encode(&png) },
            { "name": "b.png", "data": B64.encode(&png) }] }),
    });
    assert!(matches!(next(&mut rx).await, Event::Error(_)));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;

    // Sieć bez `images`: wiadomość z obrazkami odrzucona, treść bez zmian.
    let (handle, mut rx, peer) = online(config(3, None)).await;
    peer.act(
        "message",
        json!({ "from": "ala", "body": "x", "images": [{ "name": "a", "data": B64.encode(&png) }] }),
    );
    peer.act("message", json!({ "from": "ala", "body": "{image:a}" }));
    let Event::Message { body, .. } = next(&mut rx).await else {
        panic!("wiadomość")
    };
    assert_eq!(body, "{image:a}");
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Obrazki doładowywane (od 0.9.11): wiadomość od razu z `images_wait` i znacznikami oczekującymi,
/// potem `message-images` – obrazek zapisany i [`Event::ImagesFilled`]; obce znaczniki oczekujące
/// przestają nimi być; bez `id` – odrzucone.
#[tokio::test(flavor = "multi_thread")]
async fn api3_images_wait() {
    let png = b"\x89PNG\r\n\x1a\nobrazek".to_vec();
    let name = format!("{}.png", hejka_xmpp::sha1_hex(&png));
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.features = vec!["images".into()];
    let (handle, mut rx, peer) = online(cfg).await;
    // Bez `id` – odrzucone; obrazek naraz w `images` i `images_wait` – też.
    peer.act(
        "message",
        json!({ "from": "ala", "body": "x", "images_wait": ["k1"] }),
    );
    peer.act(
        "message",
        json!({ "from": "ala", "id": "m0", "body": "x", "images_wait": ["k1"],
                "images": [{ "name": "k1", "data": B64.encode(&png) }] }),
    );
    peer.act(
        "message",
        json!({ "from": "ala", "id": "m1", "body": "Patrz {image-wait:k1} {image-wait:obcy}",
                "images_wait": ["k1", "k2"] }),
    );
    let Event::Message { body, ids, .. } = next(&mut rx).await else {
        panic!("wiadomość")
    };
    assert_eq!(
        body,
        "Patrz {image-wait:k1} [obrazek obcy]\n{image-wait:k2}"
    );
    assert_eq!(ids.mid, "m1");
    assert!(host.images.lock().unwrap().is_empty());
    peer.act(
        "message-images",
        json!({ "from": "ala", "id": "m1", "images": [{ "name": "k1", "type": "image/png", "data": B64.encode(&png) }] }),
    );
    let ev = next(&mut rx).await;
    assert_eq!(
        ev,
        Event::ImagesFilled {
            peer: "ala@demo".into(),
            id: "m1".into(),
            images: vec![("k1".into(), Some(name.clone()))],
        }
    );
    assert_eq!(host.images.lock().unwrap().len(), 1);
    peer.act(
        "message-images",
        json!({ "from": "ala", "id": "m1", "missing": ["k2"] }),
    );
    assert_eq!(
        next(&mut rx).await,
        Event::ImagesFilled {
            peer: "ala@demo".into(),
            id: "m1".into(),
            images: vec![("k2".into(), None)],
        }
    );
    // Pusta, zła nazwa, zły identyfikator – błąd (bez zdarzenia).
    peer.act("message-images", json!({ "from": "ala", "id": "m1" }));
    peer.act(
        "message-images",
        json!({ "from": "ala", "id": "m1", "missing": ["a/b"] }),
    );
    peer.act(
        "message-images",
        json!({ "from": "ala", "id": "", "missing": ["k2"] }),
    );
    peer.act("message", json!({ "from": "ala", "body": "koniec" }));
    let Event::Message { body, .. } = next(&mut rx).await else {
        panic!("wiadomość")
    };
    assert_eq!(body, "koniec");
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Kilka obrazków jedną wiadomością (API 3, `image-album`, od 0.9.10): jedno zdarzenie
/// `send-images`; zła liczba, nie-obrazek, za duży obrazek, zły adres – błąd.
#[tokio::test(flavor = "multi_thread")]
async fn api3_image_album() {
    let png = B64.encode(b"\x89PNG\r\n\x1a\nobrazek");
    let gif = B64.encode(b"GIF89a-obrazek");
    let mut cfg = config(3, None);
    cfg.features = vec!["images".into(), "image-album".into()];
    let (handle, mut rx, mut peer) = online(cfg).await;
    let img = |n: &str, d: &str| json!({ "name": n, "data": d });
    let mut big = b"\x89PNG\r\n\x1a\n".to_vec();
    big.resize(hejka_core::media::MAX_CHAT_IMAGE + 1, 0);
    let big = B64.encode(&big);
    // Pięć obrazków po 1 MiB – razem ponad `MAX_ALBUM_BYTES` (program dzieli takie partie).
    let mut full = b"\x89PNG\r\n\x1a\n".to_vec();
    full.resize(hejka_core::media::MAX_CHAT_IMAGE, 0);
    let full = B64.encode(&full);
    let bad = [
        json!({ "to": "bob@demo", "images": vec![img("a.png", &full); 5] }),
        json!({ "to": "bob@demo", "images": [img("a.png", &png)] }),
        json!({ "to": "bob@demo", "images": vec![img("a.png", &png); 11] }),
        json!({ "to": "bob@demo", "images": [img("a.png", &png), img("b.svg", &B64.encode("<svg/>"))] }),
        json!({ "to": "bob@demo", "images": [img("a.png", &png), img("b.png", &big)] }),
        json!({ "to": "bob@inna", "images": [img("a.png", &png), img("b.png", &png)] }),
        json!({ "to": "bob@demo", "images": "x" }),
    ];
    for data in bad {
        handle.send(Command::Plugin {
            name: "send-images".into(),
            data,
        });
        assert!(matches!(next(&mut rx).await, Event::Error(_)));
    }
    handle.send(Command::Plugin {
        name: "send-images".into(),
        data: json!({ "to": "bob@demo", "images": [img("zdjęcie/1.png", &png), img("b.gif", &gif)] }),
    });
    let ev = peer.event("send-images").await;
    assert_eq!(ev["to"].as_str(), Some("bob"));
    let list = ev["images"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(
        (list[0]["type"].as_str(), list[1]["type"].as_str()),
        (Some("image/png"), Some("image/gif"))
    );
    assert_eq!(list[1]["data"].as_str(), Some(gif.as_str()));
    assert!(!list[0]["name"].as_str().unwrap().contains('/'));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Pliki (API 3, `files`): odbiór po zgodzie użytkownika porcjami w zgłoszonym rozmiarze, odmowa,
/// wysyłka porcjami na prośbę wtyczki, przerwanie, koniec sesji; bez `files` – odmowa.
#[tokio::test(flavor = "multi_thread")]
async fn api3_files() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.features = vec!["files".into()];
    let (handle, mut rx, mut peer) = online(cfg).await;
    let sync = |peer: &Peer| peer.act("storage-get", json!({ "key": "x" }));
    // Numer z puli programu, zły rozmiar – odrzucone; dobre zgłoszenie – do programu.
    peer.act(
        "file-offer",
        json!({ "transfer": OUT_BASE_TEST, "from": "ala", "name": "a", "size": 3 }),
    );
    peer.act(
        "file-offer",
        json!({ "transfer": 1, "from": "ala", "name": "a", "size": 0 }),
    );
    peer.act(
        "file-offer",
        json!({ "transfer": 1, "from": "ala", "name": "../notatka.txt", "size": 10 }),
    );
    // Dane przed zgodą – odrzucone.
    peer.act(
        "file-data",
        json!({ "transfer": 1, "data": B64.encode("01234") }),
    );
    sync(&peer);
    peer.event("storage").await;
    {
        let offers = host.offers.lock().unwrap();
        assert_eq!(offers.len(), 1);
        assert_eq!(
            (offers[0].0, offers[0].1.as_str(), offers[0].3),
            (1, "ala@demo", 10)
        );
        assert!(!offers[0].2.contains('/'));
    }
    handle.send(Command::Plugin {
        name: "file-answer".into(),
        data: json!({ "transfer": 1, "accept": true }),
    });
    assert_eq!(peer.event("file-accept").await, json!({ "transfer": 1 }));
    peer.act(
        "file-data",
        json!({ "transfer": 1, "data": B64.encode("01234") }),
    );
    // Reszta danych i koniec – plik odebrany.
    peer.act(
        "file-data",
        json!({ "transfer": 1, "data": B64.encode("56789") }),
    );
    peer.act("file-done", json!({ "transfer": 1 }));
    sync(&peer);
    peer.event("storage").await;
    assert_eq!(host.received.lock().unwrap()[&1], b"0123456789");
    assert_eq!(host.ends.lock().unwrap().pop(), Some((1, Ok(()))));
    // Drugi plik: dane ponad rozmiar – przerwany, wtyczka dostaje `file-cancel`.
    peer.act(
        "file-offer",
        json!({ "transfer": 2, "from": "ala", "name": "b", "size": 2 }),
    );
    sync(&peer);
    peer.event("storage").await;
    handle.send(Command::Plugin {
        name: "file-answer".into(),
        data: json!({ "transfer": 2, "accept": true }),
    });
    peer.event("file-accept").await;
    peer.act(
        "file-data",
        json!({ "transfer": 2, "data": B64.encode("abc") }),
    );
    assert_eq!(peer.event("file-cancel").await, json!({ "transfer": 2 }));
    assert!(matches!(host.ends.lock().unwrap().pop(), Some((2, Err(_)))));
    // Odmowa użytkownika.
    peer.act(
        "file-offer",
        json!({ "transfer": 3, "from": "ala", "name": "c", "size": 2 }),
    );
    sync(&peer);
    peer.event("storage").await;
    handle.send(Command::Plugin {
        name: "file-answer".into(),
        data: json!({ "transfer": 3, "accept": false }),
    });
    assert_eq!(peer.event("file-reject").await, json!({ "transfer": 3 }));
    // Wysyłka: numer programu, porcje na prośbę wtyczki, ostatnia z `eof`.
    let out = OUT_BASE_TEST + 7;
    handle.send(Command::Plugin {
        name: "file-send".into(),
        data: json!({ "transfer": out, "to": "bob@demo", "name": "raport.txt", "size": OUTGOING.len() }),
    });
    assert_eq!(
        peer.event("file-send").await,
        json!({ "transfer": out, "to": "bob", "name": "raport.txt", "size": OUTGOING.len() })
    );
    peer.act("file-next", json!({ "transfer": out, "max": 10 }));
    let r = peer.event("file-read").await;
    assert_eq!(
        (r["data"].as_str(), r["eof"].as_bool()),
        (Some(B64.encode(&OUTGOING[..10]).as_str()), Some(false))
    );
    peer.act("file-next", json!({ "transfer": out }));
    let r = peer.event("file-read").await;
    assert_eq!(
        (r["data"].as_str(), r["eof"].as_bool()),
        (Some(B64.encode(&OUTGOING[10..]).as_str()), Some(true))
    );
    peer.act("file-done", json!({ "transfer": out }));
    sync(&peer);
    peer.event("storage").await;
    assert_eq!(host.ends.lock().unwrap().pop(), Some((out, Ok(()))));
    // Wiadomość głosowa: `voice` przechodzi tylko jako prawdziwe `true`.
    for (voice, passed) in [
        (json!(true), true),
        (json!("true"), false),
        (json!(1), false),
    ] {
        let t = out + 10 + u32::from(passed);
        handle.send(Command::Plugin {
            name: "file-send".into(),
            data: json!({ "transfer": t, "to": "bob@demo", "name": "1.m4a", "size": 5, "voice": voice }),
        });
        let ev = peer.event("file-send").await;
        assert_eq!(ev.get("voice") == Some(&json!(true)), passed, "{ev}");
        handle.send(Command::Plugin {
            name: "file-cancel".into(),
            data: json!({ "transfer": t }),
        });
        peer.event("file-cancel").await;
    }
    // Przerwanie przez użytkownika i koniec sesji z trwającym odbiorem.
    handle.send(Command::Plugin {
        name: "file-send".into(),
        data: json!({ "transfer": out + 1, "to": "bob@demo", "name": "x", "size": 5 }),
    });
    peer.event("file-send").await;
    handle.send(Command::Plugin {
        name: "file-cancel".into(),
        data: json!({ "transfer": out + 1 }),
    });
    assert_eq!(
        peer.event("file-cancel").await,
        json!({ "transfer": out + 1 })
    );
    peer.act(
        "file-offer",
        json!({ "transfer": 4, "from": "ala", "name": "d", "size": 2 }),
    );
    sync(&peer);
    peer.event("storage").await;
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
    assert!(matches!(host.ends.lock().unwrap().pop(), Some((4, Err(_)))));

    // Sieć bez `files`: zgłoszenie odrzucone, wysyłka – komunikat.
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    let (handle, mut rx, peer) = online(cfg).await;
    peer.act(
        "file-offer",
        json!({ "transfer": 1, "from": "ala", "name": "a", "size": 3 }),
    );
    handle.send(Command::Plugin {
        name: "file-send".into(),
        data: json!({ "transfer": OUT_BASE_TEST, "to": "bob@demo", "name": "x", "size": 5 }),
    });
    assert!(matches!(next(&mut rx).await, Event::Error(_)));
    assert!(host.offers.lock().unwrap().is_empty());
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

const OUT_BASE_TEST: u32 = FILE_OUT_BASE;

/// Funkcje sieci API 3 (`vcard`, `typing`, `blocking`): bez wpisu – wizytówka od razu pusta, stan
/// pisania nie idzie do wtyczki, blokowanie – komunikat; z `vcard` – zapis własnej wizytówki.
#[tokio::test(flavor = "multi_thread")]
async fn api3_features_vcard_typing_blocking() {
    let (handle, mut rx, mut peer) = online(config(3, None)).await;
    handle.send(Command::RequestVCard {
        jid: Some("bob@demo".into()),
        room: None,
    });
    assert_eq!(
        next(&mut rx).await,
        Event::VCard {
            jid: Some("bob@demo".into()),
            card: Box::default()
        }
    );
    handle.send(Command::SetBlocked {
        jids: vec!["bob@demo".into()],
        block: true,
    });
    assert!(matches!(next(&mut rx).await, Event::Error(_)));
    handle.send(Command::SendChatState {
        to: "bob@demo".into(),
        state: ChatState::Composing,
    });
    handle.send(Command::SendMessage {
        to: "bob@demo".into(),
        body: "x".into(),
        id: None,
    });
    // Pierwsze zdarzenie po wiadomości – sama wiadomość (stanu pisania nie było).
    let line = tokio::time::timeout(Duration::from_secs(10), peer.lines.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(line["event"], "send-message");
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;

    let mut cfg = config(3, None);
    cfg.features = vec!["vcard".into(), "typing".into(), "blocking".into()];
    let (handle, mut rx, mut peer) = online(cfg).await;
    let card = hejka_core::vcard::VCard {
        full_name: "Ja\u{7} Sam".into(),
        ..Default::default()
    };
    handle.send(Command::PublishVCard(Box::new(card)));
    let ev = peer.event("vcard-set").await;
    assert_eq!(ev["card"]["full_name"], "Ja  Sam");
    peer.act("vcard-saved", json!({}));
    assert_eq!(next(&mut rx).await, Event::VCardSaved);
    handle.send(Command::SendChatState {
        to: "bob@demo".into(),
        state: ChatState::Composing,
    });
    assert_eq!(peer.event("chat-state").await["state"], "composing");
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3, `avatar`: własny awatar – obrazek sprawdzony (rodzaj, limit) przed `avatar-set`,
/// `avatar-saved` tylko po zapisie w toku; po nim program ma obrazek (albo jego brak) od razu.
#[tokio::test(flavor = "multi_thread")]
async fn api3_own_avatar() {
    use hejka_xmpp::AvatarImage;
    let png = b"\x89PNG\r\n\x1a\nobrazek".to_vec();
    let img = |data: Vec<u8>| AvatarImage {
        data,
        width: 96,
        height: 96,
    };
    // Bez funkcji `avatar` – komunikat, nic do wtyczki.
    let (handle, mut rx, _peer) = online(config(3, None)).await;
    handle.send(Command::PublishAvatar(Some(img(png.clone()))));
    assert!(matches!(next(&mut rx).await, Event::Error(_)));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;

    let mut cfg = config(3, None);
    cfg.features = vec!["avatar".into()];
    let (handle, mut rx, mut peer) = online(cfg).await;
    // „Zapisano” bez zapisu w toku – odrzucone (następne zdarzenie to już komunikat niżej).
    peer.act("avatar-saved", json!({}));
    // Nie obrazek i obrazek ponad limit – komunikat, bez zdarzenia.
    handle.send(Command::PublishAvatar(Some(img(b"GIF? nie".to_vec()))));
    assert!(matches!(next(&mut rx).await, Event::Error(_)));
    let mut big = png.clone();
    big.resize(MAX_OWN_AVATAR + 1, 0);
    handle.send(Command::PublishAvatar(Some(img(big))));
    assert!(matches!(next(&mut rx).await, Event::Error(_)));
    handle.send(Command::PublishAvatar(Some(img(png.clone()))));
    let ev = peer.event("avatar-set").await;
    assert_eq!(ev["type"], "image/png");
    assert_eq!(ev["width"], 96);
    assert_eq!(B64.decode(ev["data"].as_str().unwrap()).unwrap(), png);
    peer.act("avatar-saved", json!({}));
    assert_eq!(next(&mut rx).await, Event::AvatarPublished);
    assert_eq!(
        next(&mut rx).await,
        Event::Avatar {
            jid: "ja@demo".into(),
            hash: hejka_xmpp::sha1_hex(&png),
            data: png,
        }
    );
    // Usunięcie: `data: null`, po zapisie – brak awatara.
    handle.send(Command::PublishAvatar(None));
    assert!(peer.event("avatar-set").await["data"].is_null());
    peer.act("avatar-saved", json!({}));
    assert_eq!(next(&mut rx).await, Event::AvatarPublished);
    assert_eq!(
        next(&mut rx).await,
        Event::AvatarHint {
            jid: "ja@demo".into(),
            hash: None,
            pep: false,
        }
    );
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3 (od 0.9.25): położenie tylko po działaniu użytkownika, jedna prośba na działanie; odmowa programu
/// i odpowiedź okna wracają jako `location-reply`.
#[tokio::test(flavor = "multi_thread")]
async fn api3_location() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    let (handle, _rx, mut peer) = online(cfg).await;
    peer.act("location-get", json!({ "request": 1 }));
    let refused = peer.event("location-reply").await;
    assert_eq!(refused["request"], 1);
    assert!(refused["error"].is_string() && host.locations.lock().unwrap().is_empty());

    handle.send(Command::Plugin {
        name: "command".into(),
        data: json!({ "command": "losuj" }),
    });
    peer.event("command").await;
    peer.act("location-get", json!({ "request": 2 }));
    peer.act("location-get", json!({ "request": 3 })); // okno już czeka
    let busy = peer.event("location-reply").await;
    assert!(busy["request"] == 3 && busy["error"].is_string());
    assert_eq!(*host.locations.lock().unwrap(), [2]);
    // Odpowiedź na inną prośbę przepada; właściwa jest przybliżona i tylko raz.
    for request in [9, 2, 2] {
        handle.send(Command::Plugin {
            name: "location-reply".into(),
            data: json!({ "request": request, "lat": 52.2297, "lon": 21.0122 }),
        });
    }
    assert_eq!(
        peer.event("location-reply").await,
        json!({ "request": 2, "lat": 52.23, "lon": 21.01 })
    );
    // Jedno działanie – jedna prośba.
    peer.act("location-get", json!({ "request": 4 }));
    let again = peer.event("location-reply").await;
    assert!(again["request"] == 4 && again["error"].is_string());
}

/// API 3: pliki użytkownika – okno zapisu i wyboru tylko po poleceniu, jedno naraz, odpowiedź
/// tylko na czekającą prośbę; treść pliku sprawdzona (UTF-8 jako tekst, inne – base64).
#[tokio::test(flavor = "multi_thread")]
async fn api3_user_files() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    let (handle, mut rx, mut peer) = online(cfg).await;
    let sync = |peer: &Peer| peer.act("storage-get", json!({ "key": "x" }));
    let command = |handle: &Handle| {
        handle.send(Command::Plugin {
            name: "command".into(),
            data: json!({ "command": "eksport" }),
        })
    };
    // Bez polecenia użytkownika – odmowa.
    peer.act(
        "save-file",
        json!({ "request": 1, "name": "a.xml", "text": "x" }),
    );
    sync(&peer);
    peer.event("storage").await;
    assert!(host.saves.lock().unwrap().is_empty());
    // Po poleceniu: zapis z oczyszczoną nazwą; drugie okno – odmowa (jedno na polecenie).
    command(&handle);
    peer.event("command").await;
    peer.act(
        "save-file",
        json!({ "request": 2, "name": "../lista/kontakty.xml", "text": "<ContactBook/>" }),
    );
    peer.act("open-file", json!({ "request": 3, "title": "Import" }));
    sync(&peer);
    peer.event("storage").await;
    {
        let saves = host.saves.lock().unwrap();
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].0, 2);
        assert!(!saves[0].1.contains('/') && saves[0].1.ends_with("kontakty.xml"));
        assert_eq!(saves[0].2, "<ContactBook/>");
    }
    assert!(host.opens.lock().unwrap().is_empty());
    // Odpowiedź na inną prośbę – pominięta; na czekającą – zdarzenie, potem już nie.
    let reply = |handle: &Handle, name: &str, data: Value| {
        handle.send(Command::Plugin {
            name: name.into(),
            data,
        })
    };
    reply(
        &handle,
        "save-file-reply",
        json!({ "request": 9, "saved": true }),
    );
    reply(
        &handle,
        "open-file-reply",
        json!({ "request": 2, "data": "eA==" }),
    );
    reply(
        &handle,
        "save-file-reply",
        json!({ "request": 2, "saved": true }),
    );
    assert_eq!(
        peer.event("save-file-reply").await,
        json!({ "request": 2, "saved": true })
    );
    reply(
        &handle,
        "save-file-reply",
        json!({ "request": 2, "saved": true }),
    );

    // Wybór pliku: tekst UTF-8 (bez BOM), inne kodowanie – base64, rezygnacja, błąd, za duży.
    // Kolejność jak u użytkownika: polecenie dotarło do wtyczki (zdarzenie „command”), dopiero potem prośba
    // o okno, a odpowiedź programu – po jej obsłużeniu (synchronizacja przez „storage”). Polecenie i akcja idą
    // różnymi kanałami – bez czekania prośba bywa (wolniejsza maszyna) przed poleceniem i jest słusznie odrzucana.
    async fn open(handle: &Handle, peer: &mut Peer, request: u32) {
        handle.send(Command::Plugin {
            name: "command".into(),
            data: json!({ "command": "eksport" }),
        });
        peer.event("command").await;
        peer.act(
            "open-file",
            json!({ "request": request, "title": "Import\nlisty" }),
        );
        peer.act("storage-get", json!({ "key": "x" }));
        peer.event("storage").await;
    }
    open(&handle, &mut peer, 4).await;
    reply(
        &handle,
        "open-file-reply",
        json!({ "request": 4, "name": "C:\\lista.txt", "data": B64.encode("\u{feff}Zażółć") }),
    );
    let r = peer.event("open-file-reply").await;
    assert_eq!(r["text"], "Zażółć");
    assert!(!r["name"].as_str().unwrap().contains('\\'));
    assert_eq!(host.opens.lock().unwrap()[0], (4, "Import listy".into()));
    open(&handle, &mut peer, 5).await;
    reply(
        &handle,
        "open-file-reply",
        json!({ "request": 5, "data": B64.encode([0xb9u8, 0xea]) }),
    );
    let r = peer.event("open-file-reply").await;
    assert_eq!(r["data"], B64.encode([0xb9u8, 0xea]));
    assert!(r.get("text").is_none());
    open(&handle, &mut peer, 6).await;
    reply(&handle, "open-file-reply", json!({ "request": 6 }));
    assert_eq!(peer.event("open-file-reply").await, json!({ "request": 6 }));
    open(&handle, &mut peer, 7).await;
    let big = B64.encode(vec![b'a'; MAX_USER_FILE + 1]);
    reply(
        &handle,
        "open-file-reply",
        json!({ "request": 7, "data": big }),
    );
    let r = peer.event("open-file-reply").await;
    assert!(r["error"].as_str().unwrap().contains("za duży"), "{r}");
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Serwer HTTP jednego żądania na tym komputerze: oddaje odebrane żądanie, odsyła `reply`.
async fn http_once(
    reply: &'static [u8],
) -> (std::net::SocketAddr, tokio::task::JoinHandle<String>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let h = tokio::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let mut req = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let n = s.read(&mut buf).await.unwrap();
            req.extend_from_slice(&buf[..n]);
            if let Some(end) = req.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&req[..end]).to_ascii_lowercase();
                let len = head
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length: "))
                    .and_then(|v| v.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                if req.len() >= end + 4 + len {
                    break;
                }
            }
            if n == 0 {
                break;
            }
        }
        s.write_all(reply).await.unwrap();
        s.shutdown().await.ok();
        String::from_utf8_lossy(&req).into_owned()
    });
    (addr, h)
}

/// API 3 `http-request`: metoda, nagłówki z listy, formularz i plik z transferu programu;
/// odpowiedź z każdym kodem i wybranymi nagłówkami. Odmowy: nagłówek spoza listy, token po
/// `http://`, treść przy GET, host spoza listy – od razu `http-response` z błędem.
#[tokio::test(flavor = "multi_thread")]
async fn api3_http_request() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.features = vec!["files".into()];
    cfg.http = vec!["*.example.com".into(), "plain.example.org".into()];
    cfg.http_plain = vec!["plain.example.org".into()];
    let (addr, server) = http_once(
        b"HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nSet-Cookie: s=1\r\nX-Limit: 5\r\nContent-Length: 13\r\n\r\n{\"error\":\"l\"}",
    )
    .await;
    cfg.http_test = Some(addr);
    let (handle, mut rx, mut peer) = online(cfg).await;
    let sync = |peer: &Peer| peer.act("storage-get", json!({ "key": "x" }));
    for bad in [
        json!({ "request": 1, "method": "GET", "url": "https://api.example.com/", "headers": { "Host": "x" } }),
        json!({ "request": 1, "method": "GET", "url": "https://api.example.com/", "headers": { "Cookie": "a" } }),
        json!({ "request": 1, "method": "GET", "url": "http://plain.example.org/", "headers": { "Authorization": "IMToken t" } }),
        json!({ "request": 1, "method": "GET", "url": "https://api.example.com/", "body": "x" }),
        json!({ "request": 1, "method": "TRACE", "url": "https://api.example.com/" }),
        json!({ "request": 1, "method": "GET", "url": "https://example.net/" }),
        json!({ "request": 1, "method": "POST", "url": "https://api.example.com/", "body": "a", "form": {} }),
        json!({ "request": 1, "method": "PUT", "url": "https://api.example.com/", "file": 5 }),
    ] {
        peer.act("http-request", bad);
    }
    // Odmowa – od razu odpowiedź z błędem (wtyczka nie czeka bez końca), bez wartości nagłówków.
    for _ in 0..8 {
        let r = peer.event("http-response").await;
        assert_eq!((&r["request"], &r["ok"]), (&json!(1), &json!(false)), "{r}");
        let e = r["error"].as_str().unwrap();
        assert!(!e.is_empty() && !e.contains("IMToken"), "{e}");
    }
    sync(&peer);
    peer.event("storage").await;
    peer.act(
        "http-request",
        json!({ "request": 2, "method": "POST", "url": "https://vegas.example.com/r/pl:1",
                "headers": { "Authorization": "IMToken sekret", "Accept": "application/json" },
                "form": [["gender", 2], ["age_ranges[]", "16,30"]] }),
    );
    let r = peer.event("http-response").await;
    assert_eq!(r["request"], 2);
    assert_eq!(r["ok"], true);
    assert_eq!(r["status"], 403);
    assert_eq!(r["headers"]["x-limit"], "5");
    assert!(r["headers"].get("set-cookie").is_none());
    assert_eq!(
        B64.decode(r["data"].as_str().unwrap()).unwrap(),
        b"{\"error\":\"l\"}"
    );
    let req = server.await.unwrap();
    assert!(req.starts_with("POST /r/pl:1 HTTP/1.1\r\n"), "{req}");
    assert!(req.contains("Host: vegas.example.com\r\n"));
    assert!(req.contains("Authorization: IMToken sekret\r\n"));
    assert!(req.contains("Content-Type: application/x-www-form-urlencoded\r\n"));
    assert!(req.ends_with("\r\n\r\ngender=2&age_ranges%5B%5D=16%2C30"));
    // Plik z transferu programu jako treść PUT.
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
    let (addr, server) = http_once(
        b"HTTP/1.1 201 Created\r\nX-Gged-Target-Path: /OUTBOX/a.txt\r\nContent-Length: 0\r\n\r\n",
    )
    .await;
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.features = vec!["files".into()];
    cfg.http = vec!["drive.example.com".into()];
    cfg.http_test = Some(addr);
    let (handle, mut rx, mut peer) = online(cfg).await;
    let out = OUT_BASE_TEST + 1;
    handle.send(Command::Plugin {
        name: "file-send".into(),
        data: json!({ "transfer": out, "to": "bob@demo", "name": "a.txt", "size": OUTGOING.len() }),
    });
    peer.event("file-send").await;
    peer.act(
        "http-request",
        json!({ "request": 3, "method": "PUT", "url": "https://drive.example.com/me/a.txt",
                "headers": { "X-Gged-Upload-Id": "77", "Content-Type": "text/plain" }, "file": out }),
    );
    let r = peer.event("http-response").await;
    assert_eq!(r["status"], 201);
    assert_eq!(r["headers"]["x-gged-target-path"], "/OUTBOX/a.txt");
    let req = server.await.unwrap();
    assert!(req.contains("X-Gged-Upload-Id: 77\r\n"), "{req}");
    assert!(req.ends_with(std::str::from_utf8(OUTGOING).unwrap()));
    // Ten sam plik drugi raz – odmowa (już przeczytany); koniec transferu – akcją wtyczki.
    peer.act(
        "http-request",
        json!({ "request": 4, "method": "PUT", "url": "https://drive.example.com/me/a.txt", "file": out }),
    );
    let r = peer.event("http-response").await;
    assert_eq!((&r["request"], &r["ok"]), (&json!(4), &json!(false)));
    peer.act("file-done", json!({ "transfer": out }));
    sync(&peer);
    peer.event("storage").await;
    assert_eq!(host.ends.lock().unwrap().pop(), Some((out, Ok(()))));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// `http-request` z `save` (od 0.9.14): treść odpowiedzi 2xx idzie wprost do przyjętego odbioru
/// pliku, ponad limit `max` (plik większy niż 1 MiB, dwie porcje z `Range`); pełny plik kończy
/// transfer. Odmowy: transfer nieprzyjęty, metoda inna niż GET.
#[tokio::test(flavor = "multi_thread")]
async fn api3_http_request_saves_to_file() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let host = Arc::new(TestHost::default());
    let size = 1024 * 1024 + 300_000usize;
    let file: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
    let first = 1024 * 1024;
    let mut r1 = format!(
        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-{}/{size}\r\nContent-Length: {first}\r\n\r\n",
        first - 1
    )
    .into_bytes();
    r1.extend_from_slice(&file[..first]);
    let mut r2 = format!(
        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\n\r\n",
        size - first
    )
    .into_bytes();
    r2.extend_from_slice(&file[first..]);
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let mut heads = Vec::new();
        for reply in [r1, r2] {
            let (mut s, _) = l.accept().await.unwrap();
            let mut req = Vec::new();
            let mut buf = [0u8; 4096];
            while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = s.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                req.extend_from_slice(&buf[..n]);
            }
            s.write_all(&reply).await.unwrap();
            s.shutdown().await.ok();
            heads.push(String::from_utf8_lossy(&req).into_owned());
        }
        heads
    });
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.features = vec!["files".into()];
    cfg.http = vec!["drive.example.com".into()];
    cfg.http_test = Some(addr);
    let (handle, mut rx, mut peer) = online(cfg).await;
    peer.act(
        "file-offer",
        json!({ "transfer": 9, "from": "ala", "name": "duży.bin", "size": size }),
    );
    // Przed zgodą użytkownika i z metodą inną niż GET – odmowa.
    peer.act(
        "http-request",
        json!({ "request": 1, "method": "GET", "url": "https://drive.example.com/f", "save": 9 }),
    );
    let r = peer.event("http-response").await;
    assert_eq!((&r["request"], &r["ok"]), (&json!(1), &json!(false)), "{r}");
    handle.send(Command::Plugin {
        name: "file-answer".into(),
        data: json!({ "transfer": 9, "accept": true }),
    });
    peer.event("file-accept").await;
    peer.act(
        "http-request",
        json!({ "request": 2, "method": "DELETE", "url": "https://drive.example.com/f", "save": 9 }),
    );
    let r = peer.event("http-response").await;
    assert_eq!((&r["request"], &r["ok"]), (&json!(2), &json!(false)), "{r}");
    peer.act(
        "http-request",
        json!({ "request": 3, "method": "GET", "url": "https://drive.example.com/f",
                "headers": { "Range": format!("bytes=0-{}", first - 1) }, "save": 9 }),
    );
    let r = peer.event("http-response").await;
    assert_eq!(r["status"], 206, "{r}");
    assert_eq!(r["saved"], first);
    assert_eq!(r["complete"], false);
    assert_eq!(r["data"], "");
    peer.act(
        "http-request",
        json!({ "request": 4, "method": "GET", "url": "https://drive.example.com/f",
                "headers": { "Range": format!("bytes={first}-") }, "save": 9 }),
    );
    let r = peer.event("http-response").await;
    assert_eq!(
        (&r["saved"], &r["complete"]),
        (&json!(size - first), &json!(true)),
        "{r}"
    );
    assert!(host.received.lock().unwrap()[&9] == file);
    assert_eq!(host.ends.lock().unwrap().pop(), Some((9, Ok(()))));
    let heads = server.await.unwrap();
    assert!(
        heads[1].contains(&format!("Range: bytes={first}-\r\n")),
        "{}",
        heads[1]
    );
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3 `open-url` i `open`: tylko po poleceniu użytkownika albo odpowiedzi w oknie wtyczki,
/// raz na takie działanie; adres https://, okno ze stałej listy dla kontaktu tej sieci.
#[tokio::test(flavor = "multi_thread")]
async fn api3_open_after_user_action() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    let (handle, mut rx, mut peer) = online(cfg).await;
    let sync = |peer: &Peer| peer.act("storage-get", json!({ "key": "x" }));
    // Bez działania użytkownika – odmowa.
    peer.act("open-url", json!({ "url": "https://example.com/konto" }));
    sync(&peer);
    peer.event("storage").await;
    assert!(host.shown.lock().unwrap().is_empty());
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Error(_))).await,
        Event::Error(e) if e.contains("tylko po poleceniu użytkownika")
    ));
    handle.send(Command::Plugin {
        name: "command".into(),
        data: json!({ "command": "konto" }),
    });
    peer.event("command").await;
    for bad in [
        json!({ "url": "http://example.com/" }),
        json!({ "url": "https://example.com/a b" }),
        json!({ "url": "javascript:alert(1)" }),
    ] {
        peer.act("open-url", bad);
    }
    peer.act("open", json!({ "window": "settings", "id": "eve" }));
    peer.act("open", json!({ "window": "chat", "id": "eve@x" }));
    peer.act(
        "open-url",
        json!({ "url": "https://example.com/konto?code=1" }),
    );
    peer.act("open-url", json!({ "url": "https://example.com/drugi" }));
    sync(&peer);
    peer.event("storage").await;
    assert_eq!(
        *host.shown.lock().unwrap(),
        vec![Open::Url("https://example.com/konto?code=1".into())]
    );
    // Odpowiedź w oknie wtyczki – jedno okno programu.
    peer.act(
        "dialog",
        json!({ "request": 1, "title": "Wylosowano", "buttons": ["ok"] }),
    );
    sync(&peer);
    peer.event("storage").await;
    handle.send(Command::Plugin {
        name: "dialog-reply".into(),
        data: json!({ "request": 1, "button": "ok" }),
    });
    peer.event("dialog-reply").await;
    peer.act("open", json!({ "window": "chat", "id": "eve" }));
    peer.act("open", json!({ "window": "vcard", "id": "eve" }));
    sync(&peer);
    peer.event("storage").await;
    assert_eq!(
        host.shown.lock().unwrap().last(),
        Some(&Open::Chat("eve@demo".into()))
    );
    assert_eq!(host.shown.lock().unwrap().len(), 2);
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Akcja `info` (program 0.8.5): pary napis – wartość z limitami, pusty napis i zły kształt – błąd.
#[test]
fn info_rows_are_checked() {
    use crate::session::{MAX_INFO_ROWS, MAX_INFO_VALUE, info_rows};
    let rows =
        info_rows(&json!({ "rows": [["GG Premium", "aktywne\u{7}"], ["Pusta", ""]] })).unwrap();
    assert_eq!(
        rows,
        vec![
            ("GG Premium".to_owned(), "aktywne".to_owned()),
            ("Pusta".to_owned(), String::new())
        ]
    );
    let long = "x".repeat(MAX_INFO_VALUE + 50);
    assert_eq!(
        info_rows(&json!({ "rows": [["A", long]] })).unwrap()[0]
            .1
            .chars()
            .count(),
        MAX_INFO_VALUE
    );
    assert!(info_rows(&json!({ "rows": [["", "x"]] })).is_err());
    assert!(info_rows(&json!({ "rows": [["A"]] })).is_err());
    assert!(info_rows(&json!({})).is_err());
    let many: Vec<_> = (0..=MAX_INFO_ROWS)
        .map(|i| json!([format!("w{i}"), "v"]))
        .collect();
    assert!(info_rows(&json!({ "rows": many })).is_err());
}

/// API 3 `media` w wiadomości: zły odnośnik (http://, host spoza listy, za dużo, nagłówek) nie
/// gubi wiadomości i niczego nie pobiera; dobry – sesja pobiera plik z `User-Agent` sieci
/// i oddaje go programowi z adresem nadawcy i oczyszczoną nazwą.
#[tokio::test(flavor = "multi_thread")]
async fn api3_message_media() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.features = vec!["files".into()];
    cfg.http = vec!["drive.example.com".into()];
    let (addr, server) =
        http_once(b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\nOggS\0\x02ab").await;
    cfg.http_test = Some(addr);
    let (_handle, mut rx, peer) = online(cfg).await;
    let link = |url: &str| json!({ "url": url, "name": "../glos.ogg" });
    for media in [
        json!([link("http://drive.example.com/a")]),
        json!([link("https://example.net/a")]),
        Value::Array(vec![link("https://drive.example.com/a"); 5]),
        json!([{ "url": "https://drive.example.com/a", "user_agent": "a\r\nX: b" }]),
        json!([{ "url": "https://drive.example.com/a", "cookie": "a=1; b=2" }]),
        json!([{ "url": "https://drive.example.com/a", "cookie": "a=1\r\nX: b" }]),
        json!([{ "url": "https://drive.example.com/a", "cookie": "bez-rownosci" }]),
        json!("https://drive.example.com/a"),
    ] {
        peer.act(
            "message",
            json!({ "from": "ala", "body": "zly", "media": media }),
        );
        until(
            &mut rx,
            |e| matches!(e, Event::Message { body, .. } if body == "zly"),
        )
        .await;
    }
    assert!(host.media.lock().unwrap().is_empty());
    peer.act(
        "message",
        json!({ "from": "ala", "body": "Wiadomość głosowa",
                "media": [{ "url": "https://drive.example.com/f/1", "name": "../glos.ogg",
                            "user_agent": "GG-Android/4.39.16", "cookie": "Ab-1_x=1" }] }),
    );
    until(
        &mut rx,
        |e| matches!(e, Event::Message { body, .. } if body == "Wiadomość głosowa"),
    )
    .await;
    let req = server.await.unwrap();
    assert!(req.starts_with("GET /f/1 HTTP/1.1\r\n"), "{req}");
    assert!(req.contains("User-Agent: GG-Android/4.39.16\r\n"), "{req}");
    assert!(req.contains("Cookie: Ab-1_x=1\r\n"), "{req}");
    for _ in 0..50 {
        if !host.media.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let media = host.media.lock().unwrap();
    assert_eq!(media.len(), 1);
    assert_eq!(media[0].0, "ala@demo");
    assert!(!media[0].1.contains('/'), "{}", media[0].1);
    assert_eq!(media[0].2, b"OggS\0\x02ab");
}

/// `contact-add` z zaproszeniem od programu – adres wymagany, nazwa i grupy oczyszczone.
#[test]
fn add_with_invite_is_checked() {
    let many: Vec<String> = (0..40).map(|i| format!("g{i}")).collect();
    let (jid, name, groups) = add_with_invite(&json!({
        "jid": "5@gg", "name": "Ala\u{7}", "groups": ["", "A", "A", 3, many[0]]
    }))
    .unwrap();
    assert_eq!((jid.as_str(), name.as_str()), ("5@gg", "Ala"));
    assert_eq!(groups, ["A", "g0"]);
    let (_, _, g) = add_with_invite(&json!({ "jid": "5@gg", "groups": many })).unwrap();
    assert_eq!(g.len(), contact::MAX_GROUPS);
    assert!(add_with_invite(&json!({ "name": "x" })).is_none());
}

#[test]
fn plugin_presence_priority_is_validated() {
    use serde_json::json;
    assert_eq!(super::presence_priority(&json!({})), Ok(0));
    assert_eq!(
        super::presence_priority(&json!({ "priority": -128 })),
        Ok(-128)
    );
    assert_eq!(
        super::presence_priority(&json!({ "priority": 127 })),
        Ok(127)
    );
    assert!(super::presence_priority(&json!({ "priority": 128 })).is_err());
    assert!(super::presence_priority(&json!({ "priority": "5" })).is_err());
}

/// Wolny port (UDP i TCP) do testów sieci lokalnej.
fn free_port() -> u16 {
    loop {
        let t = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = t.local_addr().unwrap().port();
        if std::net::UdpSocket::bind(("0.0.0.0", port)).is_ok() {
            return port;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn lan_udp_and_incoming_tcp() {
    let (pu, pt, other) = (free_port(), free_port(), free_port());
    let mut cfg = config(3, None);
    cfg.lan = vec![pu, pt];
    let (handle, mut rx, mut peer) = online(cfg).await;
    // Port spoza `protocol.lan` – odrzucony (pakiet na niego nie dociera do wtyczki).
    peer.act("udp-bind", json!({ "port": other }));
    peer.act("udp-bind", json!({ "port": pu }));
    peer.act("tcp-listen", json!({ "port": pt }));
    tokio::time::sleep(Duration::from_millis(300)).await;
    let probe = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    probe.send_to(b"inny", ("127.0.0.1", other)).unwrap();
    probe.send_to(b"hej", ("127.0.0.1", pu)).unwrap();
    let d = peer.event("udp-data").await;
    assert_eq!(d["port"], pu);
    assert_eq!(d["from"], "127.0.0.1");
    assert_eq!(d["data"], B64.encode("hej"));
    // Wysłanie do siebie (ten sam komputer) – wraca jako `udp-data`; adres spoza sieci lokalnej
    // i port spoza listy – odrzucone.
    peer.act(
        "udp-send",
        json!({ "port": pu, "to": "8.8.8.8", "to_port": pu, "data": B64.encode("x") }),
    );
    peer.act(
        "udp-send",
        json!({ "port": pu, "to": "127.0.0.1", "to_port": other, "data": B64.encode("x") }),
    );
    peer.act(
        "udp-send",
        json!({ "port": pu, "to": "127.0.0.1", "to_port": pu, "data": B64.encode("echo") }),
    );
    let d = peer.event("udp-data").await;
    assert_eq!(d["data"], B64.encode("echo"));
    // Połączenie przychodzące: numer od programu, dane jak z każdego gniazda (wtyczka
    // „Przekaźnik” wykonuje wiersze akcji z dowolnego gniazda).
    let mut tcp = tokio::net::TcpStream::connect(("127.0.0.1", pt))
        .await
        .unwrap();
    let a = peer.event("socket-accepted").await;
    assert!(a["socket"].as_u64().unwrap() >= u64::from(lan::ACCEPT_BASE));
    assert_eq!(
        (a["from"].as_str(), a["port"].as_u64()),
        (Some("127.0.0.1"), Some(u64::from(pt)))
    );
    tcp.write_all(b"{\"action\":\"error\",\"args\":{\"text\":\"z sieci lokalnej\"}}\n")
        .await
        .unwrap();
    let e = until(&mut rx, |e| matches!(e, Event::Error(_))).await;
    assert_eq!(e, Event::Error("z sieci lokalnej".into()));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn lan_port_in_use_and_without_lan() {
    let busy = std::net::UdpSocket::bind(("0.0.0.0", 0)).unwrap();
    let port = busy.local_addr().unwrap().port();
    let mut cfg = config(3, None);
    cfg.lan = vec![port];
    let (handle, mut rx, mut peer) = online(cfg).await;
    peer.act("udp-bind", json!({ "port": port }));
    let e = peer.event("lan-error").await;
    assert_eq!(
        (e["port"].as_u64(), e["kind"].as_str()),
        (Some(u64::from(port)), Some("udp"))
    );
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
    // Bez `protocol.lan` – akcje odrzucone, gniazdo nie powstaje.
    drop(busy);
    let (handle, mut rx, peer) = online(config(3, None)).await;
    peer.act("udp-bind", json!({ "port": port }));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(std::net::UdpSocket::bind(("0.0.0.0", port)).is_ok());
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

#[test]
fn lan_addresses() {
    use std::net::Ipv4Addr;
    for ok in [
        "192.168.1.5",
        "10.0.0.1",
        "172.16.4.4",
        "169.254.1.1",
        "127.0.0.1",
    ] {
        assert!(lan::lan_addr(ok.parse().unwrap()), "{ok}");
    }
    for bad in ["8.8.8.8", "172.32.0.1", "100.64.0.1", "255.255.255.255"] {
        assert!(!lan::lan_addr(bad.parse().unwrap()), "{bad}");
    }
    assert!(Ipv4Addr::BROADCAST.is_broadcast());
}

#[test]
fn start_gives_host_utc_offset() {
    let cfg = config(3, None);
    let m = start_message(&cfg, 60);
    assert_eq!(m["host"]["utc_offset"], 60);
    // Rodzaje stylów ponad pierwszy zestaw (od 0.9.24).
    assert_eq!(
        m["host"]["styles"],
        json!(["code", "spoiler", "link", "block", "room"])
    );
    assert_eq!(
        m["host"]["media"],
        json!(["message", "room-message", "history-page"])
    );
    assert_eq!(m["host"]["message_media"], json!(["empty", "sent"]));
    assert_eq!(m["host"]["expires"][4], "message-expires");
    assert_eq!(m["host"]["api"], API);
    // Tłumaczenia dodatku (od 0.9.29) – tylko, gdy ma katalog w języku programu.
    assert_eq!(m["host"]["language"], "pl");
    assert!(m.get("texts").is_none());
    let texts = json!({ "language": "en", "texts": { "Komputery": "Computers" } });
    let translated = Config {
        texts: Some(texts.clone()),
        ..cfg.clone()
    };
    assert_eq!(start_message(&translated, 0)["texts"], texts);
    // Spoza zakresu stref – przycięte.
    assert_eq!(start_message(&cfg, -5000)["host"]["utc_offset"], -840);
    assert!(utc_offset_minutes().abs() <= MAX_UTC_OFFSET);
}

/// Serwer HTTP na kolejne żądania: odpowiedzi po kolei, zwraca treść każdego żądania.
async fn http_many(
    replies: Vec<&'static [u8]>,
) -> (std::net::SocketAddr, tokio::task::JoinHandle<Vec<String>>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let h = tokio::spawn(async move {
        let mut all = Vec::new();
        for reply in replies {
            let (mut s, _) = l.accept().await.unwrap();
            let mut req = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).await.unwrap();
                req.extend_from_slice(&buf[..n]);
                if n == 0 || req.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            s.write_all(reply).await.unwrap();
            s.shutdown().await.ok();
            all.push(String::from_utf8_lossy(&req).into_owned());
        }
        all
    });
    (addr, h)
}

/// API 3 (0.9.4): losowość w `start`/`connect` i `random-get`, czas programu w zdarzeniach,
/// `PATCH`, ciasteczka sesji (wtyczka ich nie widzi), własne nagłówki z `plugin.headers`.
#[tokio::test(flavor = "multi_thread")]
async fn api3_entropy_time_cookies_headers() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.http = vec!["*.example.com".into()];
    cfg.headers = vec!["authentication".into()];
    let (addr, server) = http_many(vec![
        b"HTTP/1.1 200 OK\r\nSet-Cookie: sid=s3cr3t; Path=/\r\nContent-Length: 2\r\n\r\nok",
        b"HTTP/1.1 204 No Content\r\n\r\n",
        b"HTTP/1.1 204 No Content\r\n\r\n",
    ])
    .await;
    cfg.http_test = Some(addr);
    let (port, peer) = Peer::start().await;
    cfg.server = Some(("127.0.0.1".into(), port));
    let (handle, mut rx) = spawn(cfg).unwrap();
    let mut peer = peer.await.unwrap();
    let c = peer.event("connect").await;
    let entropy = B64.decode(c["entropy"].as_str().unwrap()).unwrap();
    assert_eq!(entropy.len(), changes::ENTROPY);
    peer.act("connection", json!({ "state": "online" }));
    until(&mut rx, |e| matches!(e, Event::Online { .. })).await;
    peer.act("random-get", json!({ "request": 7, "len": 16 }));
    peer.act("random-get", json!({ "request": 8, "len": 1000 }));
    let r = peer.lines.recv().await.unwrap();
    assert_eq!(r["event"], "random");
    assert_eq!(r["data"]["request"], 7);
    assert_eq!(
        B64.decode(r["data"]["data"].as_str().unwrap())
            .unwrap()
            .len(),
        16
    );
    // Czas programu: UTC w milisekundach i zegar sesji.
    assert!(r["time"]["utc"].as_u64().unwrap() > 1_700_000_000_000);
    assert!(r["time"]["mono"].as_u64().is_some());
    // Pierwsze żądanie zbiera ciasteczko, drugie (PATCH) je wysyła; trzecie – bez `cookies`.
    peer.act(
        "http-request",
        json!({ "request": 1, "method": "POST", "url": "https://login.example.com/a", "body": "x", "cookies": true }),
    );
    let r = peer.event("http-response").await;
    assert_eq!(r["status"], 200);
    assert!(r["headers"].get("set-cookie").is_none(), "{r}");
    peer.act(
        "http-request",
        json!({ "request": 2, "method": "PATCH", "url": "https://login.example.com/b",
                "headers": { "Authentication": "skypetoken=t" }, "body": "{}", "cookies": true }),
    );
    assert_eq!(peer.event("http-response").await["status"], 204);
    peer.act(
        "http-request",
        json!({ "request": 3, "method": "GET", "url": "https://login.example.com/c" }),
    );
    assert_eq!(peer.event("http-response").await["status"], 204);
    // Nagłówek spoza listy i `plugin.headers` – odmowa.
    peer.act(
        "http-request",
        json!({ "request": 4, "method": "GET", "url": "https://login.example.com/d", "headers": { "Proxy-X": "1" } }),
    );
    assert_eq!(peer.event("http-response").await["ok"], false);
    let reqs = server.await.unwrap();
    assert!(
        !reqs[0].to_ascii_lowercase().contains("cookie:"),
        "{}",
        reqs[0]
    );
    assert!(reqs[1].starts_with("PATCH /b HTTP/1.1\r\n"), "{}", reqs[1]);
    assert!(reqs[1].contains("Cookie: sid=s3cr3t\r\n"), "{}", reqs[1]);
    assert!(
        reqs[1].contains("Authentication: skypetoken=t\r\n"),
        "{}",
        reqs[1]
    );
    assert!(!reqs[2].contains("sid=s3cr3t"), "{}", reqs[2]);
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3 (0.9.4): WebSocket prowadzony przez program – powitanie z nagłówkami i podprotokołem,
/// wiadomości w obie strony, zamknięcie przez serwer, odmowy (adres, nagłówek).
#[tokio::test(flavor = "multi_thread")]
async fn api3_websocket() {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::{
        Message as WsMessage,
        handshake::server::{Request, Response},
        protocol::{CloseFrame, frame::coding::CloseCode},
    };
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws_port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let seen2 = seen.clone();
    let server = tokio::spawn(async move {
        let (s, _) = l.accept().await.unwrap();
        let cb = move |req: &Request, mut resp: Response| {
            let mut h = seen2.lock().unwrap();
            for (n, v) in req.headers() {
                h.push((n.as_str().to_owned(), v.to_str().unwrap_or("").to_owned()));
            }
            h.push(("path".into(), req.uri().to_string()));
            resp.headers_mut()
                .insert("sec-websocket-protocol", "json".parse().unwrap());
            Ok(resp)
        };
        let mut ws = tokio_tungstenite::accept_hdr_async(s, cb).await.unwrap();
        ws.send(WsMessage::Text("witaj".into())).await.unwrap();
        let got = loop {
            match ws.next().await.unwrap().unwrap() {
                WsMessage::Text(t) => break t.as_str().to_owned(),
                _ => continue,
            }
        };
        ws.send(WsMessage::Binary(vec![1u8, 2, 3].into()))
            .await
            .unwrap();
        ws.close(Some(CloseFrame {
            code: CloseCode::from(4000),
            reason: "koniec".into(),
        }))
        .await
        .unwrap();
        while ws.next().await.is_some() {}
        got
    });
    let mut cfg = config(3, None);
    cfg.allow = vec![Allow {
        host: "localhost".into(),
        port: ws_port,
        plain: true,
    }];
    cfg.headers = vec!["authentication".into()];
    let (handle, mut rx, mut peer) = online(cfg).await;
    // Odmowy: host spoza listy, nagłówek spoza list – od razu `ws-closed` z powodem.
    peer.act(
        "ws-open",
        json!({ "socket": 9, "url": "wss://evil.example.org/" }),
    );
    let r = peer.event("ws-closed").await;
    assert_eq!(r["socket"], 9);
    assert!(
        r["error"].as_str().unwrap().contains("evil.example.org"),
        "{r}"
    );
    peer.act(
        "ws-open",
        json!({ "socket": 9, "url": format!("ws://localhost:{ws_port}/"), "headers": { "Cookie": "a=1" } }),
    );
    assert!(
        peer.event("ws-closed").await["error"]
            .as_str()
            .unwrap()
            .contains("Cookie")
    );
    peer.act(
        "ws-open",
        json!({ "socket": 5, "url": format!("ws://localhost:{ws_port}/gw?v=9"),
                "headers": { "Origin": "https://app.example.com", "Authentication": "tok" },
                "protocols": ["json"] }),
    );
    let o = peer.event("ws-open").await;
    assert_eq!(
        (o["socket"].as_u64(), o["protocol"].as_str()),
        (Some(5), Some("json"))
    );
    let m = peer.event("ws-message").await;
    assert_eq!(
        (m["socket"].as_u64(), m["text"].as_str()),
        (Some(5), Some("witaj"))
    );
    peer.act("ws-send", json!({ "socket": 5, "text": "zażółć" }));
    let m = peer.event("ws-message").await;
    assert_eq!(B64.decode(m["data"].as_str().unwrap()).unwrap(), [1, 2, 3]);
    let c = peer.event("ws-closed").await;
    assert_eq!(
        (c["code"].as_u64(), c["reason"].as_str()),
        (Some(4000), Some("koniec"))
    );
    assert_eq!(server.await.unwrap(), "zażółć");
    let h = seen.lock().unwrap().clone();
    let get = |n: &str| h.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone());
    assert_eq!(get("authentication").as_deref(), Some("tok"));
    assert_eq!(get("origin").as_deref(), Some("https://app.example.com"));
    assert_eq!(get("sec-websocket-protocol").as_deref(), Some("json"));
    assert_eq!(get("path").as_deref(), Some("/gw?v=9"));
    // Gniazdo zamknięte – wysyłka to błąd akcji, sesja trwa.
    peer.act("ws-send", json!({ "socket": 5, "text": "x" }));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3 (0.9.4): magazyn konta – zapis, odczyt, klucze z przedrostkiem, plik po sesji.
#[tokio::test(flavor = "multi_thread")]
async fn api3_account_store() {
    let dir = std::env::temp_dir().join(format!("hejka-wasm-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("demo.json");
    let mut cfg = config(3, None);
    cfg.store = Some(path.clone());
    // Bez funkcji `store` – odmowa (akcja do dziennika, bez zdarzenia).
    let (handle, mut rx, mut peer) = online(cfg.clone()).await;
    peer.act("store-set", json!({ "key": "a", "value": "1" }));
    peer.act("random-get", json!({ "request": 1, "len": 1 }));
    peer.event("random").await;
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
    assert!(!path.exists());
    cfg.features = vec!["store".into()];
    let (handle, mut rx, mut peer) = online(cfg.clone()).await;
    peer.act("store-set", json!({ "key": "signal/s:1", "value": "A" }));
    peer.act("store-set", json!({ "key": "signal/s:2", "value": "B" }));
    peer.act("store-set", json!({ "key": "zly klucz", "value": "C" }));
    peer.act("store-set", json!({ "key": "inne", "value": "D" }));
    peer.act("store-keys", json!({ "prefix": "signal/" }));
    assert_eq!(
        peer.event("store-keys").await["keys"],
        json!(["signal/s:1", "signal/s:2"])
    );
    peer.act("store-get", json!({ "key": "inne" }));
    assert_eq!(
        peer.event("store").await,
        json!({ "key": "inne", "value": "D" })
    );
    // Zapis w trakcie sesji, nie dopiero na jej końcu.
    for _ in 0..100 {
        if path.exists() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(path.exists());
    peer.act("store-set", json!({ "key": "inne", "value": null }));
    peer.act("store-get", json!({ "key": "inne" }));
    assert_eq!(peer.event("store").await["value"], Value::Null);
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
    // Zapis na końcu sesji; nowa sesja widzi dane.
    let saved: HashMap<String, String> =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved.len(), 2);
    let (handle, mut rx, mut peer) = online(cfg).await;
    peer.act("store-get", json!({ "key": "signal/s:2" }));
    assert_eq!(peer.event("store").await["value"], "B");
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
    let _ = std::fs::remove_dir_all(&dir);
}

/// API 3 (0.9.4): identyfikatory wiadomości, poprawki, wycofania, reakcje i odpowiedzi w obie
/// strony, wiadomość bez powiadomienia, historia z sieci, stan własny, pliki do konferencji.
#[tokio::test(flavor = "multi_thread")]
async fn api3_message_changes() {
    let mut cfg = config(3, None);
    cfg.features = [
        "corrections",
        "retraction",
        "reactions",
        "replies",
        "history",
        "rooms",
        "files",
    ]
    .map(String::from)
    .to_vec();
    let (handle, mut rx, mut peer) = online(cfg).await;
    handle.send(Command::SetExtras(hejka_xmpp::Extras {
        markers: true,
        corrections: true,
        replies: true,
        reactions: true,
        retraction: true,
        styling: true,
    }));
    // Polecenia sesji idą po kolei: zdarzenie „command” = rozszerzenia już ustawione (wiadomość wtyczki idzie
    // innym kanałem i bez tego bywa obsłużona wcześniej).
    handle.send(Command::Plugin {
        name: "command".into(),
        data: json!({ "command": "sync" }),
    });
    peer.event("command").await;
    peer.act(
        "message",
        json!({ "from": "bob", "body": "Cześć", "id": "n-1", "silent": true, "reply_to": "m-0" }),
    );
    let Event::Message { ids, extra, .. } =
        until(&mut rx, |e| matches!(e, Event::Message { .. })).await
    else {
        unreachable!()
    };
    assert_eq!((ids.mid.as_str(), ids.sid.as_str()), ("n-1", "n-1"));
    assert!(extra.silent);
    assert_eq!(extra.reply_to, "m-0");
    peer.act(
        "message",
        json!({ "from": "bob", "body": "x", "id": "zły id" }),
    );
    peer.act(
        "message-correct",
        json!({ "from": "bob", "id": "n-1", "body": "Cześć!" }),
    );
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::Corrected { .. })).await,
        Event::Corrected {
            peer: "bob@demo".into(),
            incoming: true,
            replaces: "n-1".into(),
            body: "Cześć!".into(),
            styles: Vec::new(),
        }
    );
    peer.act(
        "message-retract",
        json!({ "to": "bob", "sent": true, "id": "o-1" }),
    );
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::Retracted { .. })).await,
        Event::Retracted {
            peer: "bob@demo".into(),
            incoming: false,
            id: "o-1".into()
        }
    );
    peer.act(
        "message-react",
        json!({ "from": "bob", "id": "o-2", "reactions": ["👍", "👍", "<b>", "❤️"] }),
    );
    let Event::Reacted { reactions, .. } =
        until(&mut rx, |e| matches!(e, Event::Reacted { .. })).await
    else {
        unreachable!()
    };
    assert!(
        reactions.contains(&"👍".to_owned()) && reactions.len() <= 3,
        "{reactions:?}"
    );
    assert_eq!(reactions.iter().filter(|r| *r == "👍").count(), 1);
    // Z okna rozmowy do wtyczki.
    handle.send(Command::SendExtra {
        to: "bob@demo".into(),
        id: Some("o-3".into()),
        kind: hejka_xmpp::Outgoing::Reply {
            body: "Tak".into(),
            reply_to: "n-1".into(),
            quote: "Cześć".into(),
        },
    });
    assert_eq!(
        peer.event("send-message").await,
        json!({ "to": "bob", "body": "Tak", "id": "o-3", "reply_to": "n-1" })
    );
    handle.send(Command::SendExtra {
        to: "bob@demo".into(),
        id: Some("o-4".into()),
        kind: hejka_xmpp::Outgoing::Correction {
            body: "Tak!".into(),
            replaces: "o-3".into(),
        },
    });
    assert_eq!(
        peer.event("correct-message").await,
        json!({ "to": "bob", "id": "o-3", "body": "Tak!" })
    );
    handle.send(Command::SendExtra {
        to: "bob@demo".into(),
        id: None,
        kind: hejka_xmpp::Outgoing::Reactions {
            target: "n-1".into(),
            reactions: vec!["👍".into()],
        },
    });
    assert_eq!(
        peer.event("react").await,
        json!({ "to": "bob", "id": "n-1", "reactions": ["👍"] })
    );
    handle.send(Command::SendExtra {
        to: "bob@demo".into(),
        id: Some("o-5".into()),
        kind: hejka_xmpp::Outgoing::Retraction {
            target: "o-3".into(),
        },
    });
    assert_eq!(
        peer.event("retract-message").await,
        json!({ "to": "bob", "id": "o-3" })
    );
    // Historia z serwera sieci.
    handle.send(Command::SyncArchive {
        after: Some("p-1".into()),
    });
    assert_eq!(peer.event("history-sync").await, json!({ "after": "p-1" }));
    peer.act(
        "history-message",
        json!({ "from": "bob", "body": "stara", "time": 1_700_000_000, "id": "h-1" }),
    );
    peer.act(
        "history-message",
        json!({ "from": "bob", "body": "bez czasu", "id": "h-2" }),
    );
    peer.act("history-done", json!({ "last": "p-2" }));
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::ArchivedMessage { .. })).await,
        Event::ArchivedMessage { ref peer, incoming: true, time: 1_700_000_000, ref ids, .. }
            if peer == "bob@demo" && ids.mid == "h-1"
    ));
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::ArchiveSynced { .. })).await,
        Event::ArchiveSynced {
            last: Some("p-2".into()),
            ok: true
        }
    );
    // Stan własny z innego programu; rozłączony – odrzucony.
    peer.act("own-status", json!({ "status": "unavailable" }));
    peer.act(
        "own-status",
        json!({ "status": "away", "description": "w\npodróży" }),
    );
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::OwnStatus { .. })).await,
        Event::OwnStatus {
            availability: Availability::Away,
            status: "w\npodróży".into()
        }
    );
    // Plik do konferencji, w której sesja jest.
    peer.act(
        "room-joined",
        json!({ "room": "k1", "participants": ["bob"] }),
    );
    until(&mut rx, |e| matches!(e, Event::RoomJoined { .. })).await;
    handle.send(Command::Plugin {
        name: "file-send".into(),
        data: json!({ "transfer": files::OUT_BASE + 1, "to": "k1@rooms.demo", "name": "a.txt", "size": 3 }),
    });
    let f = peer.event("file-send").await;
    assert_eq!((f["room"].as_str(), f.get("to")), (Some("k1"), None));
    // Poprawki wyłączone w ustawieniach – poprawka od rozmówcy jak zwykła wiadomość.
    // Polecenia i wiadomości z sieci idą osobnymi kanałami: następne polecenie potwierdza, że ustawienie już działa.
    handle.send(Command::SetExtras(hejka_xmpp::Extras::default()));
    handle.send(Command::SyncArchive {
        after: Some("p-2".into()),
    });
    assert_eq!(peer.event("history-sync").await, json!({ "after": "p-2" }));
    peer.act(
        "message-correct",
        json!({ "from": "bob", "id": "n-1", "body": "Nowa" }),
    );
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Message { .. } | Event::Corrected { .. })).await,
        Event::Message { ref body, .. } if body == "Nowa"
    ));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Odpowiedzi w konferencjach (od 0.9.14, `rooms` + `replies`): odpowiedź z okna pokoju idzie do
/// wtyczki z `reply_to` i własny wiersz niesie cytat; wiadomość uczestnika z `reply_to` – też;
/// zły identyfikator – pominięty.
#[tokio::test(flavor = "multi_thread")]
async fn api3_room_replies() {
    let mut cfg = config(3, None);
    cfg.features = ["replies", "rooms"].map(String::from).to_vec();
    let (handle, mut rx, mut peer) = online(cfg).await;
    handle.send(Command::SetExtras(hejka_xmpp::Extras {
        replies: true,
        ..Default::default()
    }));
    peer.act(
        "room-joined",
        json!({ "room": "k1", "participants": ["bob"] }),
    );
    until(&mut rx, |e| matches!(e, Event::RoomJoined { .. })).await;
    handle.send(Command::SendRoomMessage {
        room: "k1@rooms.demo".into(),
        body: "Tak".into(),
        reply_to: "n-1".into(),
    });
    let Event::RoomMessage { extra, .. } =
        until(&mut rx, |e| matches!(e, Event::RoomMessage { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(extra.reply_to, "n-1");
    let sent = peer.event("room-send").await;
    assert_eq!(sent["reply_to"], "n-1", "{sent}");
    handle.send(Command::SendRoomMessage {
        room: "k1@rooms.demo".into(),
        body: "Nie".into(),
        reply_to: "zły identyfikator\n".into(),
    });
    let sent = peer.event("room-send").await;
    assert!(sent.get("reply_to").is_none(), "{sent}");
    peer.act(
        "room-message",
        json!({ "room": "k1", "from": "bob", "body": "A ja nie", "id": "n-2", "reply_to": "n-1" }),
    );
    let ev = until(
        &mut rx,
        |e| matches!(e, Event::RoomMessage { body, .. } if body == "A ja nie"),
    )
    .await;
    let Event::RoomMessage { extra, .. } = ev else {
        unreachable!()
    };
    assert_eq!(extra.reply_to, "n-1");
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Usunięcie konta z programu (od 0.9.14): wtyczka dostaje `account-removed`, jej akcje nie idą już
/// do okien, a po `connection` ze stanem `closed` (albo [`super::LEAVE_WAIT`]) sesja się kończy.
#[tokio::test(flavor = "multi_thread")]
async fn api3_account_removed_gives_time_to_log_out() {
    let (handle, mut rx, mut peer) = online(config(3, None)).await;
    let start = std::time::Instant::now();
    handle.send(Command::Plugin {
        name: "account-removed".into(),
        data: json!({}),
    });
    peer.event("account-removed").await;
    peer.act("message", json!({ "from": "bob", "body": "po usunięciu" }));
    peer.act("connection", json!({ "state": "closed" }));
    let ev = next(&mut rx).await;
    assert_eq!(ev, Event::Closed, "przed końcem nic do okien");
    assert!(
        start.elapsed() < super::LEAVE_WAIT,
        "„closed” kończy od razu"
    );
    // Bez odpowiedzi wtyczki – koniec po czasie.
    let (handle, mut rx, mut peer) = online(config(3, None)).await;
    let start = std::time::Instant::now();
    handle.send(Command::Plugin {
        name: "account-removed".into(),
        data: json!({}),
    });
    peer.event("account-removed").await;
    peer.event("disconnect").await;
    assert_eq!(next(&mut rx).await, Event::Closed);
    assert!(start.elapsed() >= super::LEAVE_WAIT - std::time::Duration::from_millis(100));
}

/// Wpis „Powiadomień” z kluczem przeczytany w programie (od 0.9.14) – zdarzenie `news-read`;
/// zły klucz albo źródło – pominięte.
#[tokio::test(flavor = "multi_thread")]
async fn api3_news_read_goes_to_plugin() {
    let (handle, mut rx, mut peer) = online(config(3, None)).await;
    for data in [
        json!({ "source": "Złe", "key": "1" }),
        json!({ "source": "mentions", "key": "a b" }),
        json!({ "source": "mentions", "key": "70:81" }),
    ] {
        handle.send(Command::Plugin {
            name: "news-read".into(),
            data,
        });
    }
    let ev = peer.event("news-read").await;
    assert_eq!(ev, json!({ "source": "mentions", "key": "70:81" }));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Wpis przeczytany w innym programie (od 0.9.27) – akcja `news-read`; złe pola odrzucone.
/// Zakres `room` tylko w sieci z konferencjami.
#[tokio::test(flavor = "multi_thread")]
async fn api3_news_read_action_and_room_span() {
    let host = std::sync::Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.features = ["formatting", "rooms"].map(String::from).to_vec();
    let (handle, mut rx, peer) = online(cfg).await;
    peer.act("news-read", json!({ "source": "Złe", "key": "1" }));
    peer.act("news-read", json!({ "source": "mentions", "key": "a b" }));
    peer.act(
        "news-read",
        json!({ "source": "mentions", "key": "81", "x": 1 }),
    );
    let styles = json!([{ "start": 0, "end": 5, "room": "k-1", "message": "m1", "time": 5 }]);
    peer.act(
        "message",
        json!({ "from": "bob", "body": "#film", "styles": styles }),
    );
    let ev = until(&mut rx, |e| matches!(e, Event::Message { .. })).await;
    let Event::Message { extra, .. } = ev else {
        unreachable!()
    };
    assert_eq!(extra.styles[0].room.as_deref(), Some("k-1"));
    let notes = host.notes.lock().unwrap().clone();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].1.contains("81") && !notes[0].1.contains("\"x\""),
        "{notes:?}"
    );
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Wizytówka z konferencji (od 0.9.14): `vcard-get` z `room` tylko dla konferencji sesji, role
/// w karcie oczyszczone; obrazek tła – rodzaj `banner` (`<id>@banners.<domena>`).
#[tokio::test(flavor = "multi_thread")]
async fn api3_vcard_room_roles_and_banner() {
    let mut cfg = config(3, None);
    cfg.features = ["vcard", "rooms"].map(String::from).to_vec();
    let (handle, mut rx, mut peer) = online(cfg).await;
    peer.act(
        "room-joined",
        json!({ "room": "k1", "participants": ["bob"] }),
    );
    until(&mut rx, |e| matches!(e, Event::RoomJoined { .. })).await;
    for room in ["k9@rooms.demo", "k1@rooms.demo"] {
        handle.send(Command::RequestVCard {
            jid: Some("bob@demo".into()),
            room: Some(room.into()),
        });
    }
    assert_eq!(peer.event("vcard-get").await, json!({ "id": "bob" }));
    assert_eq!(
        peer.event("vcard-get").await,
        json!({ "id": "bob", "room": "k1" })
    );
    peer.act(
        "vcard",
        json!({ "id": "bob", "card": { "full_name": "Bob", "roles": ["Admin", "Admin", " ", "Mod\u{7}"] } }),
    );
    let Event::VCard { card, .. } = until(&mut rx, |e| matches!(e, Event::VCard { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(card.roles, vec!["Admin".to_owned(), "Mod".to_owned()]);
    peer.act(
        "avatar-hint",
        json!({ "kind": "banner", "id": "bob", "hash": "0123456789abcdef0123456789abcdef01234567" }),
    );
    let ev = until(&mut rx, |e| matches!(e, Event::AvatarHint { .. })).await;
    assert!(
        matches!(&ev, Event::AvatarHint { jid, .. } if jid == "bob@banners.demo"),
        "{ev:?}"
    );
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3 (0.9.6): poprawki, wycofania i reakcje w konferencjach – własna wiadomość z okna dostaje
/// identyfikator (`room-send` z `id`), zmiany z sieci niosą `room`, polecenia okna pokoju – `room`;
/// konferencja, w której sesji nie ma, i odpowiedź z okna pokoju – odrzucone.
#[tokio::test(flavor = "multi_thread")]
async fn api3_room_message_changes() {
    let mut cfg = config(3, None);
    cfg.features = ["corrections", "retraction", "reactions", "rooms"]
        .map(String::from)
        .to_vec();
    let (handle, mut rx, mut peer) = online(cfg).await;
    handle.send(Command::SetExtras(hejka_xmpp::Extras {
        markers: true,
        corrections: true,
        replies: true,
        reactions: true,
        retraction: true,
        styling: true,
    }));
    peer.act(
        "room-joined",
        json!({ "room": "k1", "participants": ["bob"] }),
    );
    until(&mut rx, |e| matches!(e, Event::RoomJoined { .. })).await;
    // Własna wiadomość: wiersz i zdarzenie dla wtyczki z tym samym identyfikatorem.
    handle.send(Command::SendRoomMessage {
        room: "k1@rooms.demo".into(),
        body: "Hej".into(),
        reply_to: String::new(),
    });
    let Event::RoomMessage { ids, .. } =
        until(&mut rx, |e| matches!(e, Event::RoomMessage { .. })).await
    else {
        unreachable!()
    };
    assert!(
        hejka_xmpp::valid_message_id(&ids.mid) && ids.mid == ids.sid,
        "{ids:?}"
    );
    let sent = peer.event("room-send").await;
    assert_eq!(sent, json!({ "room": "k1", "body": "Hej", "id": ids.mid }));
    // Z sieci: poprawka uczestnika, wycofanie własnej, reakcje; obca konferencja – odrzucona.
    peer.act(
        "message-correct",
        json!({ "room": "k9", "id": "n-1", "body": "x" }),
    );
    peer.act(
        "message-correct",
        json!({ "room": "k1", "id": "n-1", "body": "Poprawione" }),
    );
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::Corrected { .. })).await,
        Event::Corrected {
            peer: "k1@rooms.demo".into(),
            incoming: true,
            replaces: "n-1".into(),
            body: "Poprawione".into(),
            styles: Vec::new(),
        }
    );
    peer.act(
        "message-retract",
        json!({ "room": "k1", "sent": true, "id": ids.mid }),
    );
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::Retracted { .. })).await,
        Event::Retracted {
            peer: "k1@rooms.demo".into(),
            incoming: false,
            id: ids.mid.clone()
        }
    );
    peer.act(
        "message-react",
        json!({ "room": "k1", "id": "n-1", "reactions": ["👍", "❤️"] }),
    );
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Reacted { .. })).await,
        Event::Reacted { ref peer, incoming: true, ref reactions, .. }
            if peer == "k1@rooms.demo" && reactions.len() == 2
    ));
    // Z okna pokoju do wtyczki.
    handle.send(Command::SendExtra {
        to: "k1@rooms.demo".into(),
        id: Some("o-1".into()),
        kind: hejka_xmpp::Outgoing::Correction {
            body: "Hej!".into(),
            replaces: ids.mid.clone(),
        },
    });
    assert_eq!(
        peer.event("correct-message").await,
        json!({ "room": "k1", "id": ids.mid, "body": "Hej!" })
    );
    handle.send(Command::SendExtra {
        to: "k1@rooms.demo".into(),
        id: None,
        kind: hejka_xmpp::Outgoing::Reactions {
            target: "n-1".into(),
            reactions: vec!["👍".into()],
        },
    });
    assert_eq!(
        peer.event("react").await,
        json!({ "room": "k1", "id": "n-1", "reactions": ["👍"] })
    );
    handle.send(Command::SendExtra {
        to: "k1@rooms.demo".into(),
        id: None,
        kind: hejka_xmpp::Outgoing::Retraction {
            target: ids.mid.clone(),
        },
    });
    assert_eq!(
        peer.event("retract-message").await,
        json!({ "room": "k1", "id": ids.mid })
    );
    // Odpowiedź z okna pokoju – komunikat, bez zdarzenia dla wtyczki.
    handle.send(Command::SendExtra {
        to: "k1@rooms.demo".into(),
        id: Some("o-2".into()),
        kind: hejka_xmpp::Outgoing::Reply {
            body: "Tak".into(),
            reply_to: "n-1".into(),
            quote: String::new(),
        },
    });
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Error(_))).await,
        Event::Error(t) if t.contains("nie jest jeszcze dostępna")
    ));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3 (0.9.6): temat konferencji – z sieci (`room-subject`, także pusty i od uczestnika) i z okna
/// pokoju (zdarzenie `room-subject`, tylko z funkcją `subject`).
#[tokio::test(flavor = "multi_thread")]
async fn api3_room_subject() {
    for with_feature in [true, false] {
        let mut cfg = config(3, None);
        cfg.features = if with_feature {
            vec!["rooms".into(), "subject".into()]
        } else {
            vec!["rooms".into()]
        };
        let (handle, mut rx, mut peer) = online(cfg).await;
        peer.act(
            "room-joined",
            json!({ "room": "k1", "participants": ["bob"], "title": "Grupa" }),
        );
        until(&mut rx, |e| matches!(e, Event::RoomJoined { .. })).await;
        until(&mut rx, |e| matches!(e, Event::RoomTitle { .. })).await;
        peer.act("room-subject", json!({ "room": "k9", "subject": "obca" }));
        peer.act(
            "room-subject",
            json!({ "room": "k1", "from": "bob", "subject": "Nowy\ntemat" }),
        );
        assert_eq!(
            until(&mut rx, |e| matches!(e, Event::RoomSubject { .. })).await,
            Event::RoomSubject {
                room: "k1@rooms.demo".into(),
                nick: "bob".into(),
                subject: "Nowy temat".into()
            }
        );
        handle.send(Command::SetRoomSubject {
            room: "k1@rooms.demo".into(),
            subject: "Mój".into(),
        });
        if with_feature {
            assert_eq!(
                peer.event("room-subject").await,
                json!({ "room": "k1", "subject": "Mój" })
            );
        } else {
            assert!(matches!(
                until(&mut rx, |e| matches!(e, Event::RoomError { .. })).await,
                Event::RoomError { ref text, .. } if text.contains("tej funkcji nie ma")
            ));
        }
        handle.send(Command::Disconnect);
        until(&mut rx, |e| *e == Event::Closed).await;
    }
}

/// API 3 (0.9.6): obrazki spoza kontaktów – własne konto, konferencja, przestrzeń (`kind`);
/// `avatar-get` z tym samym rodzajem; zły rodzaj – odrzucony.
#[tokio::test(flavor = "multi_thread")]
async fn api3_avatar_kinds() {
    let (handle, mut rx, mut peer) = online(config(3, None)).await;
    let png = B64.encode(include_bytes!("../../../../app/icons/32x32.png"));
    for (args, jid) in [
        (json!({ "kind": "own", "version": "v1" }), "ja@demo"),
        (
            json!({ "kind": "room", "id": "100", "version": "v1" }),
            "100@rooms.demo",
        ),
        (
            json!({ "kind": "space", "id": "7", "version": "v1" }),
            "7@spaces.demo",
        ),
        (json!({ "id": "ola", "version": "v1" }), "ola@demo"),
    ] {
        peer.act("avatar-hint", args);
        assert!(matches!(
            until(&mut rx, |e| matches!(e, Event::AvatarHint { .. })).await,
            Event::AvatarHint { jid: ref j, hash: Some(_), .. } if j == jid
        ));
    }
    peer.act(
        "avatar-hint",
        json!({ "kind": "grupa", "id": "1", "version": "v1" }),
    );
    peer.act(
        "avatar",
        json!({ "kind": "space", "id": "7", "data": png, "version": "v1" }),
    );
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Avatar { .. } | Event::AvatarHint { .. })).await,
        Event::Avatar { ref jid, .. } if jid == "7@spaces.demo"
    ));
    // Program prosi o obrazek – wtyczka dostaje rodzaj i numer.
    for (jid, want) in [
        ("7@spaces.demo", json!({ "kind": "space", "id": "7" })),
        ("100@rooms.demo", json!({ "kind": "room", "id": "100" })),
        ("ja@demo", json!({ "kind": "own" })),
        ("ola@demo", json!({ "id": "ola" })),
    ] {
        handle.send(Command::FetchAvatar {
            jid: jid.into(),
            hash: "h".into(),
            pep: false,
        });
        let ev = peer.event("avatar-get").await;
        for (k, v) in want.as_object().unwrap() {
            assert_eq!(&ev[k], v, "{ev}");
        }
        assert!(
            ev.get("kind").is_some() == want.get("kind").is_some(),
            "{ev}"
        );
    }
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3 bez funkcji zmian: polecenia okna – komunikat, akcje sieci – odrzucone.
#[tokio::test(flavor = "multi_thread")]
async fn api3_changes_need_features() {
    let (handle, mut rx, mut peer) = online(config(3, None)).await;
    handle.send(Command::SendExtra {
        to: "bob@demo".into(),
        id: Some("o-1".into()),
        kind: hejka_xmpp::Outgoing::Retraction {
            target: "o-0".into(),
        },
    });
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Error(_))).await,
        Event::Error(t) if t.contains("nie jest jeszcze dostępna")
    ));
    // Odpowiedź bez funkcji `replies` – zwykła wiadomość.
    handle.send(Command::SendExtra {
        to: "bob@demo".into(),
        id: Some("o-2".into()),
        kind: hejka_xmpp::Outgoing::Reply {
            body: "Tak".into(),
            reply_to: "n-1".into(),
            quote: String::new(),
        },
    });
    assert_eq!(
        peer.event("send-message").await,
        json!({ "to": "bob", "body": "Tak", "id": "o-2" })
    );
    handle.send(Command::SyncArchive { after: None });
    peer.act(
        "message-correct",
        json!({ "from": "bob", "id": "n-1", "body": "x" }),
    );
    peer.act("history-done", json!({}));
    peer.act("random-get", json!({ "request": 2, "len": 4 }));
    // Pierwsze zdarzenie po odrzuconych akcjach – `random` (bez `history-sync`).
    let r = peer.lines.recv().await.unwrap();
    assert_eq!(r["event"], "random", "{r}");
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

#[test]
fn entropy_and_time_only_for_api3_sessions() {
    // `start_message` ich nie ma – dokłada je sesja API 3 (`run`); API 1–2 bez zmian.
    let cfg = config(2, None);
    let m = start_message(&cfg, 0);
    assert!(m.get("entropy").is_none() && m.get("time").is_none());
}

/// API 3 (0.9.4): rozmowy w sieci wtyczki – sygnalizacja `call-*` w obie strony, serwery
/// STUN/TURN (także pusta lista po czasie), koniec rozmów z końcem sesji.
#[tokio::test(flavor = "multi_thread")]
async fn api3_calls() {
    let mut cfg = config(3, None);
    cfg.features = vec!["calls".into()];
    let (handle, mut rx, mut peer) = online(cfg).await;
    // Wychodząca: program → wtyczka.
    let out = calls::OUT_BASE + 7;
    handle.send(Command::CallStart {
        call: out,
        to: "bob@demo".into(),
        video: true,
    });
    assert_eq!(
        peer.event("call-start").await,
        json!({ "call": out, "to": "bob", "video": true })
    );
    peer.act("call-proceed", json!({ "call": out }));
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::CallProceed { .. })).await,
        Event::CallProceed { call: out }
    );
    handle.send(Command::CallServers { call: out });
    peer.event("call-servers").await;
    peer.act(
        "call-servers",
        json!({ "call": out, "servers": [{ "kind": "stun", "host": "stun.example.com", "port": 3478 }] }),
    );
    let Event::CallServers { servers, .. } =
        until(&mut rx, |e| matches!(e, Event::CallServers { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(servers.len(), 1);
    handle.send(Command::CallSdp {
        call: out,
        sdp: "v=0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\n".into(),
    });
    assert!(
        peer.event("call-sdp").await["sdp"]
            .as_str()
            .unwrap()
            .starts_with("v=0")
    );
    peer.act(
        "call-sdp",
        json!({ "call": out, "sdp": "zły", "offer": false }),
    );
    peer.act(
        "call-sdp",
        json!({ "call": out, "sdp": "v=0\r\ns=-\r\n", "offer": false }),
    );
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::CallRemoteSdp { .. })).await,
        Event::CallRemoteSdp { offer: false, .. }
    ));
    peer.act(
        "call-candidate",
        json!({ "call": out, "mid": "0", "candidate": "candidate:1 1 udp 1 192.168.1.2 5000 typ host" }),
    );
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::CallCandidate { .. })).await,
        Event::CallCandidate { ref mid, .. } if mid == "0"
    ));
    handle.send(Command::CallHangup {
        call: out,
        reject: false,
    });
    assert_eq!(
        peer.event("call-hangup").await,
        json!({ "call": out, "reject": false })
    );
    // Rozmowy już nie ma – akcje dla niej odrzucone.
    peer.act("call-proceed", json!({ "call": out }));
    // Przychodząca: numer wtyczki poniżej 2³¹; numer programu – odrzucony.
    peer.act(
        "call-incoming",
        json!({ "call": calls::OUT_BASE + 1, "from": "ala" }),
    );
    peer.act("call-incoming", json!({ "call": 3, "from": "ala" }));
    assert_eq!(
        until(&mut rx, |e| matches!(
            e,
            Event::CallIncoming { .. } | Event::CallProceed { .. }
        ))
        .await,
        Event::CallIncoming {
            call: 3,
            from: "ala@demo".into(),
            video: false
        }
    );
    handle.send(Command::CallAccept { call: 3 });
    assert_eq!(peer.event("call-accept").await, json!({ "call": 3 }));
    // Wtyczka nie podaje serwerów – po chwili pusta lista od programu.
    handle.send(Command::CallServers { call: 3 });
    peer.event("call-servers").await;
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::CallServers { .. })).await,
        Event::CallServers {
            call: 3,
            servers: Vec::new()
        }
    );
    // Koniec sesji kończy trwającą rozmowę.
    handle.send(Command::Disconnect);
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::CallEnded { .. })).await,
        Event::CallEnded { call: 3, .. }
    ));
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Sieć bez funkcji `calls`: rozmowa z programu kończy się od razu, akcje wtyczki – odrzucone.
#[tokio::test(flavor = "multi_thread")]
async fn api3_calls_need_feature() {
    let (handle, mut rx, peer) = online(config(3, None)).await;
    peer.act("call-incoming", json!({ "call": 1, "from": "ala" }));
    handle.send(Command::CallStart {
        call: calls::OUT_BASE,
        to: "bob@demo".into(),
        video: false,
    });
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::CallEnded { .. } | Event::CallIncoming { .. })).await,
        Event::CallEnded { ref reason, .. } if reason.contains("nie ma rozmów")
    ));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Rozmowy grupowe (`group_calls`, od 0.9.29): stan w konferencji, udział, łącza jak zwykłe `call-*`,
/// koniec z wyjściem i końcem sesji.
#[tokio::test]
async fn group_calls_in_a_room() {
    let mut cfg = config(3, None);
    cfg.features = vec!["calls".into(), "rooms".into()];
    cfg.group_calls = 3;
    let (handle, mut rx, mut peer) = online(cfg).await;
    let room = "k1@rooms.demo";
    let ended = |e: &Event| matches!(e, Event::GroupCallEnded { .. });
    let person = |id: &str| hejka_xmpp::GroupPerson {
        jid: format!("{id}@demo"),
        nick: id.into(),
    };
    // Nie ma nas w konferencji.
    handle.send(Command::GroupCallJoin {
        room: room.into(),
        video: false,
        join: false,
    });
    until(&mut rx, ended).await;
    peer.act(
        "room-joined",
        json!({ "room": "k1", "participants": ["bob", "ela"] }),
    );
    until(&mut rx, |e| matches!(e, Event::RoomJoined { .. })).await;
    // Ktoś zaczął rozmowę; za długa lista osób odrzucona.
    peer.act(
        "group-call",
        json!({ "room": "k1", "active": true, "participants": ["a", "b", "c", "d"] }),
    );
    peer.act(
        "group-call",
        json!({ "room": "k1", "active": true, "video": true, "participants": ["bob"], "ring": "bob" }),
    );
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::GroupCall { .. })).await,
        Event::GroupCall {
            room: room.into(),
            state: Some(hejka_xmpp::GroupCallState {
                video: true,
                people: vec![person("bob")],
                ring: Some(person("bob")),
            }),
        }
    );
    // Łącze bez udziału – odrzucone; po wejściu – przyjęte, najwyżej max − 1.
    peer.act(
        "group-call-peer",
        json!({ "room": "k1", "call": 5, "id": "bob", "offer": true }),
    );
    peer.act(
        "group-call",
        json!({ "room": "k1", "active": true, "participants": ["bob"] }),
    );
    until(&mut rx, |e| matches!(e, Event::GroupCall { .. })).await;
    handle.send(Command::GroupCallJoin {
        room: room.into(),
        video: true,
        join: true,
    });
    assert_eq!(
        peer.event("group-call-join").await,
        json!({ "room": "k1", "video": true })
    );
    for (call, nick) in [(6, "bob"), (7, "ela"), (8, "jan")] {
        peer.act(
            "group-call-peer",
            json!({ "room": "k1", "call": call, "id": nick, "offer": call == 6 }),
        );
    }
    let is_peer = |e: &Event| matches!(e, Event::GroupCallPeer { .. });
    for (call, nick) in [(6, "bob"), (7, "ela")] {
        assert_eq!(
            until(&mut rx, is_peer).await,
            Event::GroupCallPeer {
                room: room.into(),
                call,
                who: person(nick),
                offer: call == 6,
            }
        );
    }
    // Łącze działa jak zwykła rozmowa.
    handle.send(Command::CallSdp {
        call: 6,
        sdp: "v=0\r\ns=-\r\n".into(),
    });
    assert_eq!(peer.event("call-sdp").await["call"], 6);
    peer.act("call-ended", json!({ "call": 7 }));
    until(&mut rx, |e| matches!(e, Event::CallEnded { call: 7, .. })).await;
    // Druga rozmowa grupowa naraz – odmowa; wyjście z konferencji kończy udział i stan.
    handle.send(Command::GroupCallJoin {
        room: room.into(),
        video: false,
        join: true,
    });
    until(&mut rx, ended).await;
    peer.act("room-left", json!({ "room": "k1" }));
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::GroupCall { .. })).await,
        Event::GroupCall {
            room: room.into(),
            state: None,
        }
    );
    until(&mut rx, ended).await;
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Odpowiedzi w historii sieci (`reply_to` w `history-page` i `history-message`, od 0.9.26): rozmowa
/// i konferencja; zły identyfikator pomijany, wiadomość zostaje; bez `replies` albo wyłączone – bez wskazania.
#[tokio::test]
async fn api3_history_replies() {
    for (features, on, want) in [
        (&["history", "rooms", "replies"][..], true, "n-1"),
        (&["history", "rooms", "replies"][..], false, ""),
        (&["history", "rooms"][..], true, ""),
    ] {
        let mut cfg = config(3, None);
        cfg.features = features.iter().map(|f| (*f).to_owned()).collect();
        let (handle, mut rx, mut peer) = online(cfg).await;
        handle.send(Command::SetExtras(hejka_xmpp::Extras {
            replies: on,
            ..Default::default()
        }));
        peer.act(
            "room-joined",
            json!({ "room": "k1", "participants": ["bob"] }),
        );
        until(&mut rx, |e| matches!(e, Event::RoomJoined { .. })).await;
        for (request, jid) in [(1, "bob@demo"), (2, "k1@rooms.demo")] {
            handle.send(Command::RequestHistory {
                request,
                jid: jid.into(),
                before: None,
            });
            peer.event("history-request").await;
            peer.act(
                "history-page",
                json!({ "request": request, "items": [
                    { "from": "bob", "body": "tak", "time": 1_600_000_000, "id": "n-2", "reply_to": "n-1" },
                    { "from": "bob", "body": "nie", "time": 1_600_000_001, "id": "n-3", "reply_to": "a b" },
                    { "from": "bob", "body": "zwykła", "time": 1_600_000_002, "id": "n-4" }
                ] }),
            );
            let Event::HistoryPage { result, .. } =
                until(&mut rx, |e| matches!(e, Event::HistoryPage { .. })).await
            else {
                unreachable!()
            };
            let lines = result.unwrap().0;
            let ids: Vec<&str> = lines.iter().map(|l| l.reply.id.as_str()).collect();
            assert_eq!(ids, [want, "", ""], "{features:?} {on} {jid}");
        }
        peer.act(
            "history-message",
            json!({ "from": "bob", "body": "stara", "time": 1_700_000_000, "id": "h-1", "reply_to": "n-1" }),
        );
        let Event::ArchivedMessage { reply, .. } =
            until(&mut rx, |e| matches!(e, Event::ArchivedMessage { .. })).await
        else {
            unreachable!()
        };
        assert_eq!(reply.id, want);
    }
}

/// Starsze wiadomości przy przewijaniu w górę (`history-request` → `history-page`, od 0.9.6).
#[tokio::test]
async fn api3_history_pages() {
    use hejka_xmpp::HistoryBefore;
    let mut cfg = config(3, None);
    cfg.features = ["history", "rooms"].map(String::from).to_vec();
    let (handle, mut rx, mut peer) = online(cfg).await;
    let ask = |request, jid: &str, before| {
        handle.send(Command::RequestHistory {
            request,
            jid: jid.into(),
            before,
        })
    };
    ask(
        1,
        "bob@demo",
        Some(HistoryBefore {
            time: 1_700_000_000,
            id: "n-9".into(),
        }),
    );
    assert_eq!(
        peer.event("history-request").await,
        json!({ "request": 1, "to": "bob", "limit": 50,
                "before": { "time": 1_700_000_000, "id": "n-9" } })
    );
    peer.act(
        "history-page",
        json!({ "request": 1, "more": true, "items": [
            { "sent": true, "body": "druga", "time": 1_600_000_100, "id": "n-2" },
            { "from": "bob", "body": "pierw\u{7}sza", "time": 1_600_000_000, "id": "n-1" },
            { "from": "bob", "body": "bez czasu", "id": "n-3" },
            { "from": "bob", "body": "zły id", "time": 1_600_000_000, "id": "a b" },
            { "from": "zły@adres", "body": " ", "time": 1_600_000_000 }
        ] }),
    );
    let page = |e: Event| match e {
        Event::HistoryPage { request, result } => (request, result),
        e => panic!("{e:?}"),
    };
    let is_page = |e: &Event| matches!(e, Event::HistoryPage { .. });
    let (n, r) = page(until(&mut rx, is_page).await);
    let (lines, more) = r.unwrap();
    assert!(n == 1 && more);
    let got: Vec<_> = lines
        .iter()
        .map(|l| (l.incoming, l.body.as_str(), l.ids.mid.as_str()))
        .collect();
    assert_eq!(got, [(true, "pierwsza", "n-1"), (false, "druga", "n-2")]);
    // Druga odpowiedź na tę samą prośbę – odrzucona; konferencja, w której sesji nie ma – błąd od razu.
    peer.act("history-page", json!({ "request": 1, "items": [] }));
    ask(2, "k1@rooms.demo", None);
    let (n, r) = page(until(&mut rx, is_page).await);
    assert!(n == 2 && r.is_err());
    peer.act(
        "room-joined",
        json!({ "room": "k1", "nick": "Ja sam", "participants": ["ala"] }),
    );
    until(&mut rx, |e| matches!(e, Event::RoomJoined { .. })).await;
    ask(3, "k1@rooms.demo", None);
    assert_eq!(
        peer.event("history-request").await,
        json!({ "request": 3, "room": "k1", "before": null, "limit": 50 })
    );
    peer.act(
        "history-page",
        json!({ "request": 3, "items": [
            { "from": "ala", "nick": "Ala N.", "body": "hej", "time": 1_600_000_000, "id": "r-1" },
            { "sent": true, "body": "cześć", "time": 1_600_000_001, "id": "r-2" }
        ] }),
    );
    let (_, r) = page(until(&mut rx, is_page).await);
    let (lines, more) = r.unwrap();
    assert!(!more);
    assert_eq!(
        (lines[0].nick.as_str(), lines[0].incoming),
        ("Ala N.", true)
    );
    assert_eq!(
        (lines[1].nick.as_str(), lines[1].incoming),
        ("Ja sam", false)
    );
    // Błąd sieci i zła strona – okno dostaje powód, nie czeka.
    for (n, answer) in [
        (4, json!({ "request": 4, "error": "brak\u{7} dostępu" })),
        (5, json!({ "request": 5, "items": vec![json!({}); 101] })),
        (6, json!({ "request": 6 })),
    ] {
        ask(n, "bob@demo", None);
        peer.event("history-request").await;
        peer.act("history-page", answer);
        let (got, r) = page(until(&mut rx, is_page).await);
        assert!(got == n && r.is_err(), "{n}: {r:?}");
    }
    // Identyfikator wiadomości w konferencji.
    peer.act(
        "room-message",
        json!({ "room": "k1", "from": "ala", "body": "x", "id": "r-9" }),
    );
    let Event::RoomMessage { ids, .. } =
        until(&mut rx, |e| matches!(e, Event::RoomMessage { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(ids.mid, "r-9");
}

#[tokio::test]
async fn api3_history_needs_feature() {
    let (handle, mut rx, _peer) = online(config(3, None)).await;
    handle.send(Command::RequestHistory {
        request: 1,
        jid: "bob@demo".into(),
        before: None,
    });
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::HistoryPage { .. })).await,
        Event::HistoryPage {
            request: 1,
            result: Err(_)
        }
    ));
}

/// API 3 (0.9.8): formatowanie (`styles`, funkcja `formatting`) w obie strony i `silent`
/// w `room-message`; złe zakresy – akcja odrzucona.
#[tokio::test(flavor = "multi_thread")]
async fn api3_formatting_and_silent_rooms() {
    let mut cfg = config(3, None);
    cfg.features = ["formatting", "rooms"].map(String::from).to_vec();
    let (handle, mut rx, mut peer) = online(cfg).await;
    peer.act(
        "message",
        json!({ "from": "bob", "body": "zły", "styles": [{ "start": 0, "end": 1, "color": "red" }] }),
    );
    peer.act(
        "message",
        json!({ "from": "bob", "body": "Ala ma kota",
                "styles": [{ "start": 0, "end": 3, "bold": true }, { "start": 7, "end": 99, "color": "#00FF00" }] }),
    );
    let Event::Message { body, extra, .. } =
        until(&mut rx, |e| matches!(e, Event::Message { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(body, "Ala ma kota");
    assert_eq!(extra.styles.len(), 2);
    assert!(extra.styles[0].bold);
    assert_eq!(
        (extra.styles[1].end, extra.styles[1].color.as_deref()),
        (11, Some("#00ff00"))
    );
    handle.send(Command::SendMessage {
        to: "bob@demo".into(),
        body: "**Ala** ma _kota_".into(),
        id: None,
    });
    let sent = peer.event("send-message").await;
    assert_eq!(sent["body"], "Ala ma kota");
    assert_eq!(
        sent["styles"],
        json!([{ "start": 0, "end": 3, "bold": true }, { "start": 7, "end": 11, "italic": true }])
    );
    peer.act(
        "room-joined",
        json!({ "room": "k1", "participants": ["ala"] }),
    );
    peer.act(
        "room-message",
        json!({ "room": "k1", "from": "ala", "body": "cicho", "silent": true,
                "styles": [{ "start": 0, "end": 5, "strike": true }] }),
    );
    let Event::RoomMessage { extra, .. } =
        until(&mut rx, |e| matches!(e, Event::RoomMessage { .. })).await
    else {
        unreachable!()
    };
    assert!(extra.silent && extra.styles[0].strike);
    handle.send(Command::SendRoomMessage {
        room: "k1@rooms.demo".into(),
        body: "~~nie~~ tak".into(),
        reply_to: String::new(),
    });
    let sent = peer.event("room-send").await;
    assert_eq!(sent["body"], "nie tak");
    assert_eq!(
        sent["styles"],
        json!([{ "start": 0, "end": 3, "strike": true }])
    );
}

/// API 3 (0.9.8): konferencja tylko do odczytu – `readonly` w `room-joined` (powód, true,
/// false); zła wartość – akcja odrzucona.
#[tokio::test(flavor = "multi_thread")]
async fn api3_room_readonly() {
    let mut cfg = config(3, None);
    cfg.features = vec!["rooms".into()];
    let (_handle, mut rx, peer) = online(cfg).await;
    peer.act("room-joined", json!({ "room": "k1", "readonly": 5 }));
    peer.act(
        "room-joined",
        json!({ "room": "k1", "readonly": "Brak uprawnień\u{7}" }),
    );
    let ev = until(&mut rx, |e| matches!(e, Event::RoomReadOnly { .. })).await;
    assert_eq!(
        ev,
        Event::RoomReadOnly {
            room: "k1@rooms.demo".into(),
            reason: Some("Brak uprawnień".into())
        }
    );
    peer.act("room-joined", json!({ "room": "k1", "readonly": false }));
    let ev = until(&mut rx, |e| matches!(e, Event::RoomReadOnly { .. })).await;
    assert!(matches!(ev, Event::RoomReadOnly { reason: None, .. }));
}

/// API 3 (0.9.8): podpowiedzi pola pisania – zdarzenie `suggest` i akcja `suggestions` tylko na
/// czekającą prośbę, z limitami.
#[tokio::test(flavor = "multi_thread")]
async fn api3_suggestions() {
    let (handle, mut rx, mut peer) = online(config(3, None)).await;
    let ask = |request: u32, text: &str| Command::Plugin {
        name: "suggest".into(),
        data: json!({ "jid": "bob@demo", "trigger": "@", "text": text, "request": request }),
    };
    handle.send(ask(1, "zły tekst"));
    handle.send(ask(2, "al"));
    let ev = peer.event("suggest").await;
    assert_eq!(
        ev,
        json!({ "to": "bob", "trigger": "@", "text": "al", "request": 2 })
    );
    let items: Vec<Value> = (0..21)
        .map(|i| json!({ "label": format!("a{i}"), "insert": "@a" }))
        .collect();
    peer.act(
        "suggestions",
        json!({ "request": 1, "items": [{ "label": "x", "insert": "x" }] }),
    );
    peer.act("suggestions", json!({ "request": 2, "items": items }));
    peer.act(
        "suggestions",
        json!({ "request": 2, "items": [{ "label": "", "insert": "x" }] }),
    );
    peer.act(
        "suggestions",
        json!({ "request": 2, "items": [{ "label": "Ala\u{7}", "insert": "@ala", "description": "Ala Nowak" }] }),
    );
    let ev = until(&mut rx, |e| matches!(e, Event::Suggestions { .. })).await;
    assert_eq!(
        ev,
        Event::Suggestions {
            request: 2,
            items: vec![hejka_xmpp::Suggestion {
                label: "Ala".into(),
                insert: "@ala".into(),
                description: "Ala Nowak".into(),
                emoji: String::new(),
            }]
        }
    );
}

/// API 3 (0.9.8): widoki wtyczki – treść sprawdzona, limit widoków, działania tylko z treści
/// otwartego widoku, zamknięcie przez użytkownika i na końcu sesji.
#[tokio::test(flavor = "multi_thread")]
async fn api3_views() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    let (handle, _rx, mut peer) = online(cfg).await;
    peer.act(
        "view-open",
        json!({ "view": "zle", "blocks": [{ "kind": "html" }] }),
    );
    peer.act(
        "view-open",
        json!({ "view": "przypiete", "title": "Przypięte\u{7}", "blocks": [
            { "kind": "text", "style": "heading", "text": "Kanał" },
            { "kind": "list", "id": "lista", "items": [{ "id": "m1", "label": "Ala: cześć" }] },
            { "kind": "table", "id": "t", "columns": ["Kto"], "rows": [["x", "nadmiar"], { "id": "r1", "cells": ["y"] }] },
            { "kind": "fields", "fields": [{ "name": "szukaj", "max": 5 }] },
            { "kind": "buttons", "buttons": [{ "id": "szukaj", "label": "Szukaj" }] }
        ] }),
    );
    for i in 0..4 {
        peer.act(
            "view-open",
            json!({ "view": format!("v{i}"), "blocks": [] }),
        );
    }
    assert_eq!(
        peer.event("view-closed").await,
        json!({ "view": "przypiete" })
    );
    peer.act("storage-get", json!({ "key": "x" }));
    peer.event("storage").await;
    {
        let views = host.views.lock().unwrap();
        // Zły widok odrzucony; piąty ponad limit – najstarszy („przypiete”) się zamyka (od 0.9.20).
        assert_eq!(views.len(), 6);
        assert_eq!(views[4], ("przypiete".to_owned(), None));
        assert_eq!(views[5].0, "v3");
        let v = views[0].1.as_ref().unwrap();
        assert_eq!(v["title"], "Przypięte");
        assert_eq!(v["blocks"][2]["rows"][0]["cells"], json!(["x"]));
        assert_eq!(v["rev"], 1);
    }
    // Ponownie otwarty (v0 – teraz najstarszy – ustępuje miejsca), potem zmiana jednego bloku.
    peer.act(
        "view-open",
        json!({ "view": "przypiete", "title": "Przypięte", "blocks": [
            { "kind": "text", "id": "info", "text": "a" },
            { "kind": "list", "id": "lista", "items": [{ "id": "m1", "label": "Ala: cześć" }] },
            { "kind": "table", "id": "t", "columns": ["Kto"], "rows": [{ "id": "r1", "cells": ["y"] }] },
            { "kind": "fields", "fields": [{ "name": "szukaj", "max": 5 }] },
            { "kind": "buttons", "buttons": [{ "id": "szukaj", "label": "Szukaj" }] }
        ] }),
    );
    assert_eq!(peer.event("view-closed").await, json!({ "view": "v0" }));
    peer.act(
        "view-patch",
        json!({ "view": "przypiete", "blocks": [{ "kind": "text", "id": "info", "text": "b" }] }),
    );
    // Zmiana zamkniętego widoku – pomijana.
    peer.act("view-patch", json!({ "view": "v0", "blocks": [] }));
    peer.act("storage-get", json!({ "key": "x" }));
    peer.event("storage").await;
    {
        let views = host.views.lock().unwrap();
        let v = views.last().unwrap().1.as_ref().unwrap();
        assert_eq!(
            (&v["rev"], &v["blocks"][0]["text"]),
            (&json!(2), &json!("b"))
        );
    }
    let act = |data: Value| Command::Plugin {
        name: "view-event".into(),
        data,
    };
    handle.send(act(
        json!({ "view": "przypiete", "block": "lista", "item": "m9" }),
    ));
    handle.send(act(json!({ "view": "przypiete", "action": "usun" })));
    handle.send(act(
        json!({ "view": "przypiete", "action": "szukaj", "values": { "inne": "x" } }),
    ));
    handle.send(act(
        json!({ "view": "przypiete", "action": "szukaj", "values": { "szukaj": "abcdefgh" } }),
    ));
    let ev = peer.event("view-event").await;
    assert_eq!(
        ev,
        json!({ "view": "przypiete", "action": "szukaj", "values": { "szukaj": "abcde" } })
    );
    handle.send(act(
        json!({ "view": "przypiete", "block": "t", "item": "r1" }),
    ));
    assert_eq!(peer.event("view-event").await["item"], "r1");
    handle.send(Command::Plugin {
        name: "view-closed".into(),
        data: json!({ "view": "przypiete" }),
    });
    assert_eq!(
        peer.event("view-closed").await,
        json!({ "view": "przypiete" })
    );
    peer.act("view-close", json!({ "view": "v1" }));
    peer.act("storage-get", json!({ "key": "x" }));
    peer.event("storage").await;
    assert_eq!(
        host.views.lock().unwrap().last(),
        Some(&("v1".to_owned(), None))
    );
}

/// Reakcje na stronie historii (`reactions: {their, mine}`, od 0.9.15) – tylko z funkcją `reactions`.
#[tokio::test]
async fn api3_history_page_reactions() {
    for with in [true, false] {
        let mut cfg = config(3, None);
        let mut f = vec!["history"];
        if with {
            f.push("reactions");
        }
        cfg.features = f.into_iter().map(String::from).collect();
        let (handle, mut rx, mut peer) = online(cfg).await;
        handle.send(Command::RequestHistory {
            request: 1,
            jid: "bob@demo".into(),
            before: None,
        });
        peer.event("history-request").await;
        peer.act(
            "history-page",
            json!({ "request": 1, "items": [
                { "from": "bob", "body": "hej", "time": 1_600_000_000, "id": "n-1",
                  "reactions": { "their": ["🔥", "🔥", ":kaptur:"], "mine": ["❤️"] } },
                { "from": "bob", "body": "zła", "time": 1_600_000_001, "id": "n-2", "reactions": 5 }
            ] }),
        );
        let r = until(&mut rx, |e| matches!(e, Event::HistoryPage { .. })).await;
        let Event::HistoryPage { result, .. } = r else {
            unreachable!()
        };
        let (lines, _) = result.unwrap();
        assert_eq!(lines.len(), 2);
        if with {
            assert_eq!(lines[0].their_reactions, ["🔥", ":kaptur:"]);
            assert_eq!(lines[0].my_reactions, ["❤️"]);
        } else {
            assert!(lines[0].their_reactions.is_empty() && lines[0].my_reactions.is_empty());
        }
        assert!(lines[1].their_reactions.is_empty());
    }
}

/// API 3 (od 0.9.21): wiersze informacji konferencji (`room-notice`), rodzaj wiadomości i `reply`.
#[tokio::test(flavor = "multi_thread")]
async fn api3_room_notice_and_message_kind() {
    let mut cfg = config(3, None);
    cfg.features = vec!["rooms".into()];
    let (handle, mut rx, peer) = online(cfg).await;
    // Odrzucone: konferencja, w której sesji nie ma, zły rodzaj, brak tekstu, `id` przy `info`.
    peer.act("room-notice", json!({ "room": "k9", "text": "x" }));
    peer.act(
        "room-joined",
        json!({ "room": "k1", "participants": ["bob"] }),
    );
    peer.act(
        "room-notice",
        json!({ "room": "k1", "text": "x", "kind": "inny" }),
    );
    peer.act("room-notice", json!({ "room": "k1", "text": " " }));
    peer.act(
        "room-notice",
        json!({ "room": "k1", "text": "x", "id": "bob" }),
    );
    peer.act(
        "room-notice",
        json!({ "room": "k1", "text": format!("Bob\u{7} dodaje {}", "x".repeat(400)), "kind": "join", "id": "ewa" }),
    );
    let Event::RoomNotice {
        room,
        text,
        kind,
        nick,
    } = until(&mut rx, |e| matches!(e, Event::RoomNotice { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(
        (room.as_str(), kind),
        ("k1@rooms.demo", hejka_xmpp::NoticeKind::Join)
    );
    assert_eq!(nick.as_deref(), Some("ewa"));
    assert!(text.starts_with("Bob") && text.chars().count() <= 300 && !text.contains('\u{7}'));

    peer.act(
        "message",
        json!({ "from": "sms-48600", "body": "zły", "kind": "mms" }),
    );
    peer.act(
        "message",
        json!({ "from": "sms-48600", "body": "Hej", "kind": "sms", "reply": false, "nick": "SMS\u{7}+48600" }),
    );
    let Event::Message { body, extra, .. } =
        until(&mut rx, |e| matches!(e, Event::Message { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(body, "Hej");
    assert_eq!(
        (extra.kind, extra.no_reply),
        (hejka_xmpp::MessageKind::Sms, true)
    );
    assert_eq!(extra.nick.as_deref(), Some("SMS +48600"));
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// API 3 (od 0.9.21): pola własne i galeria w wizytówce; zapis oddaje tylko pola zmienialne.
#[tokio::test(flavor = "multi_thread")]
async fn api3_vcard_extra_and_gallery() {
    let mut cfg = config(3, None);
    cfg.features = vec!["vcard".into()];
    cfg.http = vec!["*.example.com".into()];
    let (addr, server) =
        http_once(b"HTTP/1.1 200 OK\r\nContent-Length: 14\r\n\r\n\x89PNG\r\n\x1a\nabcdef").await;
    cfg.http_test = Some(addr);
    let (handle, mut rx, mut peer) = online(cfg).await;
    // Odrzucone w całości: host spoza listy, http://, niedozwolony nagłówek, powtórzone pole.
    for bad in [
        json!({ "id": "bob", "gallery": [{ "url": "https://example.net/a" }] }),
        json!({ "id": "bob", "gallery": [{ "url": "http://g.example.com/a" }] }),
        json!({ "id": "bob", "gallery": [{ "url": "https://g.example.com/a", "headers": { "Host": "x" } }] }),
        json!({ "id": "bob", "extra": [{ "id": "a", "label": "A" }, { "id": "a", "label": "B" }] }),
    ] {
        peer.act("vcard", bad);
    }
    peer.act(
        "vcard",
        json!({ "id": "bob", "card": { "nickname": "Bob" },
            "extra": [{ "id": "wiek", "label": "Wiek", "value": "30" }],
            "gallery": [{ "url": "https://g.example.com/a", "label": "Morze",
                          "headers": { "Authorization": "IMToken sekret" } }] }),
    );
    let Event::VCard { card, .. } = until(&mut rx, |e| matches!(e, Event::VCard { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(
        (card.nickname.as_str(), card.extra[0].value.as_str()),
        ("Bob", "30")
    );
    let ev = until(&mut rx, |e| matches!(e, Event::VCardPhoto { .. })).await;
    assert!(
        matches!(&ev, Event::VCardPhoto { jid: Some(j), index: 0, label, data }
            if j == "bob@demo" && label == "Morze" && data.len() == 14),
        "{ev:?}"
    );
    let req = server.await.unwrap();
    assert!(
        req.starts_with("GET /a ") && req.contains("IMToken sekret"),
        "{req}"
    );
    let field = |id: &str, editable| hejka_core::vcard::Extra {
        id: id.into(),
        label: id.into(),
        value: "v".into(),
        editable,
    };
    handle.send(Command::PublishVCard(Box::new(hejka_core::vcard::VCard {
        extra: vec![field("a", true), field("b", false)],
        ..Default::default()
    })));
    let ev = peer.event("vcard-set").await;
    assert_eq!(ev["extra"], json!([{ "id": "a", "value": "v" }]));
    assert!(ev["card"].get("extra").is_none());
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Limity rosną razem z `http.max_response`, ale nie ponad [`HTTP_LIMIT`] i nie w dół.
#[test]
fn http_limits_scale() {
    use crate::sandbox::HTTP_LIMIT;
    let base = Limits::default();
    let same = base.with_http(1);
    assert_eq!(
        (same.http, same.message_size, same.memory),
        (base.http, base.message_size, base.memory)
    );
    let big = base.with_http(8 * 1024 * 1024);
    assert!(big.message_size > 8 * 1024 * 1024 / 3 * 4);
    assert!(big.memory > base.memory);
    assert_eq!(base.with_http(usize::MAX).http, HTTP_LIMIT);
}

/// `http.max_response` (od 0.9.21): większa odpowiedź trafia do wtyczki w całości, bez zgody – odmowa.
#[tokio::test(flavor = "multi_thread")]
async fn api3_http_max_response() {
    // Moduł testowy odsyła zdarzenie akcją (znowu base64), a ta ma własny limit 6 MiB.
    const SIZE: usize = 3 * 1024 * 1024;
    let mut reply = format!("HTTP/1.1 200 OK\r\nContent-Length: {SIZE}\r\n\r\n").into_bytes();
    reply.resize(reply.len() + SIZE, b'a');
    let (addr, _server) = http_once(reply.leak()).await;
    let req = |id: u32| json!({ "request": id, "method": "GET", "url": "https://a.example.com/", "max": SIZE });
    let cfg = |limits| {
        let mut cfg = config(3, None);
        cfg.http = vec!["*.example.com".into()];
        cfg.http_test = Some(addr);
        cfg.limits = limits;
        cfg
    };
    let (handle, _rx, mut peer) = online(cfg(Limits::default())).await;
    peer.act("http-request", req(1));
    assert_eq!(peer.event("http-response").await["ok"], false);
    handle.send(Command::Disconnect);
    let (handle, _rx, mut peer) = online(cfg(Limits::default().with_http(SIZE))).await;
    peer.act("http-request", req(2));
    let r = peer.event("http-response").await;
    assert_eq!((&r["ok"], &r["status"]), (&json!(true), &json!(200)));
    assert_eq!(B64.decode(r["data"].as_str().unwrap()).unwrap().len(), SIZE);
    handle.send(Command::Disconnect);
}

/// API 3 (0.9.23): emoji sieci – znaczniki tylko dla emoji wymienionych przy wiadomości, zestaw do
/// okna wyboru i obrazek tylko na prośbę programu.
#[tokio::test(flavor = "multi_thread")]
async fn api3_emoji() {
    let (handle, mut rx, mut peer) = online(config(3, None)).await;
    peer.act(
        "message",
        json!({ "from": "bob", "body": "Hej {emoji:9:kot} {emoji:7:obcy}", "emojis": ["9"] }),
    );
    let ev = until(&mut rx, |e| matches!(e, Event::Message { .. })).await;
    assert!(matches!(ev, Event::Message { body, .. } if body == "Hej {emoji:9:kot} :obcy:"));
    // Zła lista – wiadomość odrzucona.
    peer.act(
        "message",
        json!({ "from": "bob", "body": "zła", "emojis": ["../9"] }),
    );
    peer.act("message", json!({ "from": "bob", "body": "{emoji:9:kot}" }));
    let ev = until(&mut rx, |e| matches!(e, Event::Message { .. })).await;
    assert!(matches!(ev, Event::Message { body, .. } if body == ":kot:"));

    peer.act(
        "emoji-set",
        json!({ "set": "s1", "name": "Serwer", "items": [
            { "id": "9", "name": "kot" }, { "id": "9", "name": "kot" }, { "id": "X/", "name": "a" } ] }),
    );
    let ev = until(&mut rx, |e| matches!(e, Event::EmojiSet { .. })).await;
    assert_eq!(
        ev,
        Event::EmojiSet {
            set: "s1".into(),
            name: "Serwer".into(),
            items: vec![hejka_xmpp::EmojiItem {
                id: "9".into(),
                name: "kot".into()
            }]
        }
    );

    let get = |id: &str| Command::Plugin {
        name: "emoji-get".into(),
        data: json!({ "id": id }),
    };
    handle.send(get("../9"));
    handle.send(get("9"));
    handle.send(get("8"));
    assert_eq!(peer.event("emoji-get").await, json!({ "id": "9" }));
    assert_eq!(peer.event("emoji-get").await, json!({ "id": "8" }));
    let png = B64.encode(b"\x89PNG\r\n\x1a\nx");
    // Bez prośby i zły rodzaj – pomijane (zły obrazek liczy się jak brak).
    peer.act("emoji-image", json!({ "id": "5", "data": png }));
    peer.act("emoji-image", json!({ "id": "9", "data": png }));
    let ev = until(&mut rx, |e| matches!(e, Event::EmojiImage { .. })).await;
    assert!(
        matches!(ev, Event::EmojiImage { id, data: Some(d) } if id == "9" && d.ends_with(b"x"))
    );
    peer.act(
        "emoji-image",
        json!({ "id": "8", "data": B64.encode(b"<svg/>") }),
    );
    let ev = until(&mut rx, |e| matches!(e, Event::EmojiImage { .. })).await;
    assert_eq!(
        ev,
        Event::EmojiImage {
            id: "8".into(),
            data: None
        }
    );
}

/// API 3: naklejki – pole `stickers` zamiast znacznika w treści, zestawy, plik tylko na prośbę
/// programu, wysłanie identyfikatorem i ulubione.
#[tokio::test(flavor = "multi_thread")]
async fn api3_stickers() {
    let (handle, mut rx, mut peer) = online(config(3, None)).await;
    let kot = json!([{ "id": "55", "name": "Śpiący *kot*" }]);
    // Sama naklejka, potem z treścią; znacznik wpisany przez rozmówcę zostaje tekstem.
    peer.act(
        "message",
        json!({ "from": "bob", "body": "", "stickers": kot }),
    );
    let ev = until(&mut rx, |e| matches!(e, Event::Message { .. })).await;
    assert!(matches!(ev, Event::Message { body, .. } if body == "{sticker:55:Śpiący *kot*}"));
    peer.act(
        "message",
        json!({ "from": "bob", "body": "hej {sticker:9:x}", "stickers": kot }),
    );
    let ev = until(&mut rx, |e| matches!(e, Event::Message { .. })).await;
    assert!(
        matches!(&ev, Event::Message { body, .. } if body == "hej (sticker:9:x}\n{sticker:55:Śpiący *kot*}"),
        "{ev:?}"
    );
    // Złe listy – wiadomość odrzucona.
    let one = json!({ "id": "1", "name": "a" });
    for bad in [
        json!([{ "id": "../9", "name": "a" }]),
        json!([one, one, one, one, one]),
        json!("55"),
    ] {
        peer.act(
            "message",
            json!({ "from": "bob", "body": "zła", "stickers": bad }),
        );
    }
    peer.act("message", json!({ "from": "bob", "body": "dobra" }));
    let ev = until(&mut rx, |e| matches!(e, Event::Message { .. })).await;
    assert!(matches!(ev, Event::Message { body, .. } if body == "dobra"));

    let send = |body: &str| Command::SendMessage {
        to: "bob@demo".into(),
        body: body.into(),
        id: None,
    };
    let ask = |name: &str, data: Value| Command::Plugin {
        name: name.into(),
        data,
    };
    // Bez zestawu znacznik jest zwykłym tekstem, a ulubionych nie ma.
    handle.send(ask("sticker-favorite", json!({ "id": "55", "on": true })));
    handle.send(send("{sticker:55:Śpiący *kot*}"));
    let sent = peer.event("send-message").await;
    assert!(sent.get("sticker").is_none(), "{sent}");
    peer.act(
        "sticker-set",
        json!({ "set": "f", "name": "Ulubione", "favorites": true, "items": [
            { "id": "55", "name": "Śpiący *kot*", "tags": "sen" }, { "id": "55", "name": "a" }, { "id": "X/", "name": "a" } ] }),
    );
    let ev = until(&mut rx, |e| matches!(e, Event::StickerSet { .. })).await;
    assert_eq!(
        ev,
        Event::StickerSet {
            set: "f".into(),
            name: "Ulubione".into(),
            favorites: true,
            items: vec![hejka_xmpp::StickerItem {
                id: "55".into(),
                name: "Śpiący *kot*".into(),
                tags: "sen".into(),
            }],
        }
    );
    handle.send(send("{sticker:55:Śpiący *kot*}"));
    let sent = peer.event("send-message").await;
    assert_eq!(
        (&sent["sticker"], &sent["body"]),
        (&json!("55"), &json!(""))
    );
    handle.send(ask("sticker-favorite", json!({ "id": "55" })));
    handle.send(ask("sticker-favorite", json!({ "id": "55", "on": false })));
    assert_eq!(
        peer.event("sticker-favorite").await,
        json!({ "id": "55", "on": false })
    );

    handle.send(ask("sticker-get", json!({ "id": "../9" })));
    handle.send(ask("sticker-get", json!({ "id": "55" })));
    assert_eq!(peer.event("sticker-get").await, json!({ "id": "55" }));
    let gif = B64.encode(b"GIF89a\x40\x01\x40\x01");
    // Bez prośby – odrzucone; zły plik liczy się jak brak.
    peer.act("sticker-image", json!({ "id": "7", "data": gif }));
    peer.act("sticker-image", json!({ "id": "55", "data": gif }));
    let ev = until(&mut rx, |e| matches!(e, Event::StickerFile { .. })).await;
    assert!(matches!(ev, Event::StickerFile { id, data: Some(_) } if id == "55"));
    handle.send(ask("sticker-get", json!({ "id": "8" })));
    peer.event("sticker-get").await;
    peer.act(
        "sticker-image",
        json!({ "id": "8", "data": B64.encode(b"{}") }),
    );
    let ev = until(&mut rx, |e| matches!(e, Event::StickerFile { .. })).await;
    assert_eq!(
        ev,
        Event::StickerFile {
            id: "8".into(),
            data: None
        }
    );
    handle.send(Command::Disconnect);
}

/// `message-correct` z pustą treścią i `media`: plik zastępuje treść dopiero po pobraniu.
#[tokio::test]
async fn api3_correct_with_media() {
    let mut cfg = config(3, None);
    cfg.host = Some(Arc::new(TestHost::default()));
    cfg.features = vec!["files".into(), "corrections".into()];
    cfg.http = vec!["drive.example.com".into()];
    let (addr, _server) = media_server().await;
    cfg.http_test = Some(addr);
    let (handle, mut rx, mut peer) = online(cfg).await;
    handle.send(Command::SetExtras(hejka_xmpp::Extras {
        corrections: true,
        ..Default::default()
    }));
    // Zdarzenie następnego polecenia = ustawienie już działa (wiadomości idą innym kanałem).
    handle.send(Command::Plugin {
        name: "command".into(),
        data: json!({ "command": "sync" }),
    });
    peer.event("command").await;
    let correct = |id: &str, body: &str, media: Value| {
        peer.act(
            "message-correct",
            json!({ "from": "ala", "id": id, "body": body, "media": media }),
        );
    };
    // Nieudane pobranie, zły host i pusta lista – treść wiersza zostaje.
    correct("m1", "", json!([media_link("/przekierowanie")]));
    correct(
        "m2",
        "",
        json!([{ "url": "https://example.net/ok", "name": "a.png" }]),
    );
    correct("m3", "", json!([]));
    correct("m4", "", json!([media_link("/ok")]));
    let changed = |e: &Event| matches!(e, Event::MediaFilled { .. } | Event::Corrected { .. });
    assert_eq!(
        until(&mut rx, changed).await,
        Event::MediaFilled {
            peer: "ala@demo".into(),
            incoming: true,
            id: "m4".into(),
            mark: file_mark("/ok"),
        }
    );
    // Z treścią – zwykła poprawka.
    correct("m4", "tekst", json!([media_link("/ok")]));
    assert!(
        matches!(until(&mut rx, changed).await, Event::Corrected { body, .. } if body == "tekst")
    );
}

#[tokio::test]
async fn api3_gifs() {
    let (handle, mut rx, mut peer) = online(config(3, None)).await;
    let ask = |name: &str, data: Value| Command::Plugin {
        name: name.into(),
        data,
    };
    // Bez zgłoszenia wtyczki prośby nie docierają.
    handle.send(ask(
        "gif-search",
        json!({ "request": 1, "list": "trending", "query": "" }),
    ));
    peer.act("gif-support", json!({ "name": "Test" }));
    let ev = until(&mut rx, |e| matches!(e, Event::GifSupport { .. })).await;
    assert!(matches!(ev, Event::GifSupport { name, favorites: false } if name == "Test"));
    for (n, list) in [(2, "favorites"), (3, "inne"), (4, "search")] {
        handle.send(ask(
            "gif-search",
            json!({ "request": n, "list": list, "query": "kot" }),
        ));
    }
    assert_eq!(
        peer.event("gif-search").await,
        json!({ "request": 4, "list": "search", "query": "kot" })
    );
    // Odpowiedź na inną prośbę – pominięta; złe pozycje wypadają.
    peer.act("gif-results", json!({ "request": 1, "items": [] }));
    peer.act(
        "gif-results",
        json!({ "request": 4, "items": [
            { "id": "g1", "url": "https://gify.example/1", "name": "Kot", "width": 10.5, "height": -1 },
            { "id": "g1", "url": "https://gify.example/2" },
            { "id": "g2", "url": "http://gify.example/2" },
            { "id": "g3", "url": "https://gify.example/a b" },
            { "id": "../4", "url": "https://gify.example/4" } ] }),
    );
    let ev = until(&mut rx, |e| matches!(e, Event::GifResults { .. })).await;
    assert_eq!(
        ev,
        Event::GifResults {
            request: 4,
            result: Ok(vec![hejka_xmpp::GifItem {
                id: "g1".into(),
                url: "https://gify.example/1".into(),
                name: "Kot".into(),
                width: 10,
                height: 0,
            }]),
        }
    );
    // Podgląd tylko z wyników i na prośbę; ulubionych sieć nie ma.
    handle.send(ask("gif-favorite", json!({ "id": "g1", "on": true })));
    handle.send(ask("gif-get", json!({ "id": "g2" })));
    handle.send(ask("gif-get", json!({ "id": "g1" })));
    assert_eq!(peer.event("gif-get").await, json!({ "id": "g1" }));
    let gif = B64.encode(b"GIF89a\x40\x01\x40\x01");
    peer.act("gif-image", json!({ "id": "g2", "data": gif }));
    peer.act("gif-image", json!({ "id": "g1", "data": gif }));
    let ev = until(&mut rx, |e| matches!(e, Event::GifFile { .. })).await;
    assert!(matches!(ev, Event::GifFile { id, data: Some(_) } if id == "g1"));
    // Błąd sieci i ulubione po ponownym zgłoszeniu.
    peer.act("gif-support", json!({ "name": "Test", "favorites": true }));
    until(&mut rx, |e| matches!(e, Event::GifSupport { .. })).await;
    handle.send(ask("gif-favorite", json!({ "id": "g1", "on": true })));
    assert_eq!(
        peer.event("gif-favorite").await,
        json!({ "id": "g1", "on": true })
    );
    handle.send(ask(
        "gif-search",
        json!({ "request": 5, "list": "favorites" }),
    ));
    peer.event("gif-search").await;
    peer.act("gif-results", json!({ "request": 5, "error": "brak" }));
    let ev = until(&mut rx, |e| matches!(e, Event::GifResults { .. })).await;
    assert!(matches!(ev, Event::GifResults { request: 5, result: Err(e) } if e == "brak"));
    handle.send(Command::Disconnect);
}

/// Serwer plików testu `media`: `/ok…` – obrazek PNG (inny dla każdego adresu), `/duzy` – ponad
/// limit, `/przekierowanie` – 302, `/tekst` – nie obrazek. Zlicza żądania i liczbę naraz.
#[derive(Default)]
struct MediaServer {
    paths: Mutex<Vec<String>>,
    busy: std::sync::atomic::AtomicUsize,
    most: std::sync::atomic::AtomicUsize,
}

async fn media_server() -> (std::net::SocketAddr, Arc<MediaServer>) {
    use std::sync::atomic::Ordering::SeqCst;
    use tokio::io::AsyncWriteExt;
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let state = Arc::new(MediaServer::default());
    let shared = state.clone();
    tokio::spawn(async move {
        while let Ok((s, _)) = l.accept().await {
            let state = shared.clone();
            tokio::spawn(async move {
                let mut s = BufReader::new(s);
                let mut path = String::new();
                loop {
                    let mut line = String::new();
                    if s.read_line(&mut line).await.unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if path.is_empty() {
                        path = line.split(' ').nth(1).unwrap_or_default().to_owned();
                    }
                }
                state
                    .most
                    .fetch_max(state.busy.fetch_add(1, SeqCst) + 1, SeqCst);
                state.paths.lock().unwrap().push(path.clone());
                tokio::time::sleep(Duration::from_millis(30)).await;
                state.busy.fetch_sub(1, SeqCst);
                let head = |code: &str, len: usize| {
                    format!("HTTP/1.1 {code}\r\nContent-Length: {len}\r\n\r\n").into_bytes()
                };
                let reply = match path.as_str() {
                    "/duzy" => head("200 OK", hejka_core::media::MAX_CHAT_MEDIA + 1),
                    "/przekierowanie" => {
                        b"HTTP/1.1 302 Found\r\nLocation: https://drive.example.com/ok\r\nContent-Length: 0\r\n\r\n"
                            .to_vec()
                    }
                    "/tekst" => [head("200 OK", 5), b"tekst".to_vec()].concat(),
                    p => {
                        let png = [b"\x89PNG\r\n\x1a\n".as_slice(), p.as_bytes()].concat();
                        [head("200 OK", png.len()), png].concat()
                    }
                };
                let _ = s.get_mut().write_all(&reply).await;
                let _ = s.get_mut().shutdown().await;
            });
        }
    });
    (addr, state)
}

fn media_link(path: &str) -> Value {
    json!({ "url": format!("https://drive.example.com{path}"), "name": "kot.png" })
}

fn wait_mark(path: &str) -> String {
    let key = hejka_xmpp::sha1_hex(format!("https://drive.example.com{path}").as_bytes());
    format!("{{media-wait:{key}.image}}")
}

fn file_mark(path: &str) -> String {
    let png = [b"\x89PNG\r\n\x1a\n".as_slice(), path.as_bytes()].concat();
    format!("{{media:{}.png}}", hejka_xmpp::sha1_hex(&png))
}

/// API 3 `media` w `room-message` (od 0.9.24): sam obrazek bez treści, te same ograniczenia co
/// w `message`, zły odnośnik nie gubi wiadomości, a zaległa czeka na prośbę okna.
#[tokio::test(flavor = "multi_thread")]
async fn api3_room_message_media() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.features = vec!["files".into(), "rooms".into()];
    cfg.http = vec!["drive.example.com".into()];
    let (addr, server) = media_server().await;
    cfg.http_test = Some(addr);
    let (handle, mut rx, peer) = online(cfg).await;
    peer.act(
        "room-joined",
        json!({ "room": "k1", "nick": "ja", "participants": ["ala"] }),
    );
    until(&mut rx, |e| matches!(e, Event::RoomJoined { .. })).await;
    async fn message(rx: &mut UnboundedReceiver<Event>) -> (String, String, Vec<String>) {
        match until(rx, |e| matches!(e, Event::RoomMessage { .. })).await {
            Event::RoomMessage {
                nick, body, extra, ..
            } => (nick, body, extra.media),
            _ => unreachable!(),
        }
    }
    async fn ready(rx: &mut UnboundedReceiver<Event>) -> (String, String, String) {
        match until(rx, |e| matches!(e, Event::MediaReady { .. })).await {
            Event::MediaReady { peer, mark, body } => (peer, mark, body),
            _ => unreachable!(),
        }
    }
    let send = |body: &str, media: Value| {
        peer.act(
            "room-message",
            json!({ "room": "k1", "from": "ala", "body": body, "id": "m-1", "media": media }),
        );
    };
    // Złe odnośniki: wiadomość z treścią bez zmian, sama lista – napis zamiast obrazka.
    for bad in [
        json!([{ "url": "http://drive.example.com/ok", "name": "a.png" }]),
        json!([{ "url": "https://example.net/ok", "name": "a.png" }]),
        Value::Array(vec![media_link("/ok"); 5]),
        json!("https://drive.example.com/ok"),
    ] {
        send("tekst", bad.clone());
        assert_eq!(message(&mut rx).await.1, "tekst");
        send("", bad);
        assert_eq!(message(&mut rx).await.2, ["[obrazek niedostępny]"]);
    }
    assert!(server.paths.lock().unwrap().is_empty());
    // Sam obrazek: wiadomość od razu, plik po niej.
    send("", json!([media_link("/ok"), media_link("/ok")]));
    let (nick, body, media) = message(&mut rx).await;
    assert_eq!((nick.as_str(), body.as_str()), ("ala", ""));
    assert_eq!(media, [wait_mark("/ok")]);
    assert_eq!(
        ready(&mut rx).await,
        (
            "k1@rooms.demo".to_owned(),
            wait_mark("/ok"),
            file_mark("/ok")
        )
    );
    // Ten sam adres – z pamięci programu, bez pobierania.
    send("znów", json!([media_link("/ok")]));
    assert_eq!(message(&mut rx).await.2, [file_mark("/ok")]);
    // Za duży, przekierowanie, nie obrazek – napis w miejscu znacznika.
    for path in ["/duzy", "/przekierowanie", "/tekst"] {
        send("x", json!([media_link(path)]));
        message(&mut rx).await;
        let (_, mark, body) = ready(&mut rx).await;
        assert_eq!(
            (mark, body.as_str()),
            (wait_mark(path), "[obrazek niedostępny]")
        );
    }
    assert_eq!(server.paths.lock().unwrap().len(), 4);
    // Zaległa (`time`) – pobieranie dopiero, gdy okno poprosi.
    peer.act(
        "room-message",
        json!({ "room": "k1", "from": "ala", "body": "", "time": 1_700_000_000, "media": [media_link("/ok-2")] }),
    );
    assert_eq!(message(&mut rx).await.2, [wait_mark("/ok-2")]);
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(server.paths.lock().unwrap().len(), 4);
    let load = |mark: String| {
        handle.send(Command::Plugin {
            name: "media-load".into(),
            data: json!({ "jid": "k1@rooms.demo", "mark": mark }),
        })
    };
    load(wait_mark("/ok-2"));
    assert_eq!(ready(&mut rx).await.2, file_mark("/ok-2"));
    // Znacznik nieznany sesji (np. z poprzedniego połączenia) – odpowiedź od razu.
    load(wait_mark("/nieznany"));
    assert_eq!(ready(&mut rx).await.2, "[obrazek niedostępny]");
    // Znacznik wpisany przez rozmówcę zostaje tekstem.
    send(&file_mark("/ok"), Value::Null);
    let (_, body, media) = message(&mut rx).await;
    assert!(media.is_empty() && hejka_core::media::MediaMark::parse(&body).is_none());
}

/// API 3 `media` w `message` bez treści i z `sent: true` (`host.message_media`, od 0.9.24): pliki
/// są wierszami wiadomości; z treścią od rozmówcy – po staremu, plik osobno (`chat_media`).
#[tokio::test(flavor = "multi_thread")]
async fn api3_message_media_empty_and_sent() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.features = vec!["files".into()];
    cfg.http = vec!["drive.example.com".into()];
    let (addr, server) = media_server().await;
    cfg.http_test = Some(addr);
    let (_handle, mut rx, peer) = online(cfg).await;
    async fn next(rx: &mut UnboundedReceiver<Event>) -> Event {
        until(rx, |e| {
            matches!(
                e,
                Event::Message { .. } | Event::MessageSent { .. } | Event::MediaReady { .. }
            )
        })
        .await
    }
    // Puste `media` i brak treści – jak dotąd nic; zły odnośnik – napis.
    peer.act("message", json!({ "from": "ala", "body": "", "media": [] }));
    let bad = json!([{ "url": "https://example.net/ok", "name": "a.png" }]);
    peer.act(
        "message",
        json!({ "from": "ala", "body": " ", "media": bad }),
    );
    let Event::Message { extra, .. } = next(&mut rx).await else {
        panic!()
    };
    assert_eq!(extra.media, ["[obrazek niedostępny]"]);
    peer.act(
        "message",
        json!({ "to": "ala", "sent": true, "body": "tekst", "media": bad }),
    );
    let Event::MessageSent { body, extra, .. } = next(&mut rx).await else {
        panic!()
    };
    assert!(body == "tekst" && extra.media.is_empty());
    assert!(server.paths.lock().unwrap().is_empty());
    // Sam obrazek od rozmówcy, także zaległy: identyfikator i czas, plik od razu po wierszu.
    for (path, time) in [("/ok-1", None), ("/ok-2", Some(1_700_000_000))] {
        peer.act(
            "message",
            json!({ "from": "ala", "body": "", "id": "77", "time": time, "media": [media_link(path)] }),
        );
        let Event::Message {
            from,
            body,
            sent,
            ids,
            extra,
            ..
        } = next(&mut rx).await
        else {
            panic!()
        };
        assert_eq!((from.as_str(), body.as_str()), ("ala@demo", ""));
        assert_eq!((sent, ids.mid.as_str()), (time, "77"));
        assert_eq!(extra.media, [wait_mark(path)]);
        let Event::MediaReady { peer, mark, body } = next(&mut rx).await else {
            panic!()
        };
        assert_eq!(peer, "ala@demo");
        assert_eq!((mark, body), (wait_mark(path), file_mark(path)));
    }
    // Własna z innego klienta – z treścią i bez.
    for (path, text) in [("/ok-3", ""), ("/ok-4", "patrz")] {
        peer.act(
            "message",
            json!({ "to": "ala", "sent": true, "body": text, "media": [media_link(path)] }),
        );
        let Event::MessageSent {
            to, body, extra, ..
        } = next(&mut rx).await
        else {
            panic!()
        };
        assert_eq!((to.as_str(), body.as_str()), ("ala@demo", text));
        assert_eq!(extra.media, [wait_mark(path)]);
        let Event::MediaReady { body, .. } = next(&mut rx).await else {
            panic!()
        };
        assert_eq!(body, file_mark(path));
    }
    assert!(host.media.lock().unwrap().is_empty());
    // Treść i plik od rozmówcy (GG) – bez znaczników, plik do programu osobno.
    let url = "https://drive.example.com/ok-5";
    peer.act(
        "message",
        json!({ "from": "ala", "body": url, "media": [media_link("/ok-5")] }),
    );
    let Event::Message { body, extra, .. } = next(&mut rx).await else {
        panic!()
    };
    assert!(body == url && extra.media.is_empty());
    for _ in 0..50 {
        if !host.media.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(host.media.lock().unwrap().len(), 1);
}

/// Sieć bez funkcji `files`: `media` pominięte, wiadomości zostają.
#[tokio::test]
async fn api3_room_and_history_media_need_files() {
    let mut cfg = config(3, None);
    cfg.features = vec!["history".into()];
    cfg.http = vec!["drive.example.com".into()];
    let (handle, mut rx, mut peer) = online(cfg).await;
    handle.send(Command::RequestHistory {
        request: 1,
        jid: "bob@demo".into(),
        before: None,
    });
    peer.event("history-request").await;
    let item = |body: &str| json!({ "from": "bob", "body": body, "time": 1_600_000_000, "media": [media_link("/ok")] });
    peer.act(
        "history-page",
        json!({ "request": 1, "items": [item("tekst"), item("")] }),
    );
    let Event::HistoryPage { result, .. } =
        until(&mut rx, |e| matches!(e, Event::HistoryPage { .. })).await
    else {
        unreachable!()
    };
    let lines = result.unwrap().0;
    assert_eq!((lines[0].body.as_str(), lines[0].media.len()), ("tekst", 0));
    assert_eq!(lines[1].media, ["[obrazek niedostępny]"]);
}

/// Strona historii ze 100 obrazkami: nic nie pobiera się samo, a po prośbach okna – najwyżej
/// [`media::MAX_FETCHES`] naraz i każdy adres raz.
#[tokio::test(flavor = "multi_thread")]
async fn api3_history_media_is_lazy() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.features = vec!["files".into(), "history".into()];
    cfg.http = vec!["drive.example.com".into()];
    let (addr, server) = media_server().await;
    cfg.http_test = Some(addr);
    let (handle, mut rx, mut peer) = online(cfg).await;
    handle.send(Command::RequestHistory {
        request: 1,
        jid: "bob@demo".into(),
        before: None,
    });
    peer.event("history-request").await;
    let items: Vec<Value> = (0..100)
        .map(|i| {
            json!({ "from": "bob", "body": "", "time": 1_600_000_000 + i, "id": format!("n-{i}"),
                    "media": [media_link(&format!("/ok-{i}"))] })
        })
        .chain([json!({ "from": "bob", "body": "", "time": 1_600_000_000, "media": [] })])
        .take(100)
        .collect();
    peer.act("history-page", json!({ "request": 1, "items": items }));
    let Event::HistoryPage { result, .. } =
        until(&mut rx, |e| matches!(e, Event::HistoryPage { .. })).await
    else {
        unreachable!()
    };
    let lines = result.unwrap().0;
    assert_eq!(lines.len(), 100);
    assert_eq!(lines[7].media, [wait_mark("/ok-7")]);
    assert_eq!(
        (lines[7].time, lines[7].ids.mid.as_str()),
        (1_600_000_007, "n-7")
    );
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(server.paths.lock().unwrap().is_empty());
    for i in 0..12 {
        // Okno może poprosić dwa razy (wiersz narysowany od nowa).
        for _ in 0..2 {
            handle.send(Command::Plugin {
                name: "media-load".into(),
                data: json!({ "jid": "bob@demo", "mark": wait_mark(&format!("/ok-{i}")) }),
            });
        }
    }
    let mut done = std::collections::BTreeSet::new();
    while done.len() < 12 {
        if let Event::MediaReady { peer, body, .. } =
            until(&mut rx, |e| matches!(e, Event::MediaReady { .. })).await
        {
            assert_eq!(peer, "bob@demo");
            assert!(body.starts_with("{media:"), "{body}");
            done.insert(body);
        }
    }
    assert_eq!(server.paths.lock().unwrap().len(), 12);
    assert!(server.most.load(std::sync::atomic::Ordering::SeqCst) <= media::MAX_FETCHES);
}

/// Od 0.9.26: błąd i szyfrowanie przy wierszu, pisanie w konferencji (własne – tylko po zgodzie sieci),
/// ankieta z głosem, przejście do wiadomości, plik do wysłania wybrany przez użytkownika.
#[tokio::test(flavor = "multi_thread")]
async fn api3_conversation_additions() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.features = ["rooms", "files", "typing"].map(String::from).to_vec();
    let (handle, mut rx, mut peer) = online(cfg).await;
    let room = "k1@rooms.demo";

    // Powód przy wiadomości: rozmowa i konferencja; bez `id` – komunikat programu jak dotąd.
    peer.act(
        "message-error",
        json!({ "to": "bob", "id": "m1", "text": "Zablokowany" }),
    );
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::NotSent { .. })).await,
        Event::NotSent {
            peer: "bob@demo".into(),
            id: "m1".into(),
            text: "Zablokowany".into()
        }
    );
    peer.act("message-error", json!({ "to": "bob", "id": null }));
    assert!(matches!(
        until(&mut rx, |e| matches!(e, Event::Error(_))).await,
        Event::Error(e) if e.contains("bob")
    ));
    // Konferencja, w której sesji nie ma – odrzucona (bez zdarzenia).
    peer.act("message-error", json!({ "room": "k1", "id": "r1" }));

    let typing = |state| Command::SendChatState {
        to: room.into(),
        state,
    };
    // Bez `typing` w `room-joined` własne pisanie nie idzie do wtyczki.
    peer.act("room-joined", json!({ "room": "k1" }));
    until(&mut rx, |e| {
        matches!(e, Event::RoomJoined { .. } | Event::NotSent { .. })
    })
    .await;
    handle.send(typing(ChatState::Paused));
    peer.act("room-joined", json!({ "room": "k1", "typing": true }));
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::RoomSendTyping { .. })).await,
        Event::RoomSendTyping {
            room: room.into(),
            on: true
        }
    );
    handle.send(typing(ChatState::Composing));
    assert_eq!(
        peer.event("chat-state").await,
        json!({ "room": "k1", "state": "composing" })
    );
    peer.act(
        "chat-state",
        json!({ "room": "k1", "from": "ja", "state": "composing" }),
    );
    peer.act(
        "chat-state",
        json!({ "room": "k1", "from": "bob", "nick": "Robert", "state": "composing" }),
    );
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::RoomTyping { .. })).await,
        Event::RoomTyping {
            room: room.into(),
            nick: "Robert".into(),
            typing: true
        }
    );
    peer.act("message-encrypted", json!({ "room": "k1", "id": "r1" }));
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::SentEncrypted { .. })).await,
        Event::SentEncrypted {
            peer: room.into(),
            id: "r1".into()
        }
    );

    // Kłódka rozmowy: stan od wtyczki, kliknięcie wraca do niej.
    peer.act("chat-encryption", json!({ "room": "obca", "state": "on" }));
    peer.act("chat-encryption", json!({ "to": "bob", "state": "może" }));
    peer.act(
        "chat-encryption",
        json!({ "to": "bob", "room": "k1", "state": "on" }),
    );
    peer.act(
        "chat-encryption",
        json!({ "to": "bob", "state": "untrusted", "text": "Klucz\nniesprawdzony" }),
    );
    peer.act("chat-encryption", json!({ "room": "k1", "state": "none" }));
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::ChatEncryption { .. })).await,
        Event::ChatEncryption {
            peer: "bob@demo".into(),
            mark: Some(EncryptionMark {
                state: EncryptionState::Untrusted,
                text: "Klucz niesprawdzony".into(),
            }),
        }
    );
    assert_eq!(
        until(&mut rx, |e| matches!(e, Event::ChatEncryption { .. })).await,
        Event::ChatEncryption {
            peer: room.into(),
            mark: None,
        }
    );
    for (jid, data) in [
        ("bob@demo", json!({ "to": "bob" })),
        (room, json!({ "room": "k1" })),
    ] {
        handle.send(Command::EncryptionOpen { jid: jid.into() });
        assert_eq!(peer.event("chat-encryption").await, data);
    }

    // Ankieta: zła – zostaje sama wiadomość; głos wraca do wtyczki.
    let poll =
        json!({ "question": "Kiedy?", "answers": [{ "id": 1, "text": "Dziś", "votes": 2 }] });
    for (id, p) in [("p0", json!({ "question": "?" })), ("p1", poll.clone())] {
        peer.act(
            "room-message",
            json!({ "room": "k1", "from": "bob", "id": id, "body": "Ankieta", "poll": p, "encrypted": true }),
        );
        let Event::RoomMessage { extra, body, .. } =
            until(&mut rx, |e| matches!(e, Event::RoomMessage { .. })).await
        else {
            unreachable!()
        };
        assert_eq!(body, "Ankieta");
        assert!(extra.encrypted);
        assert_eq!(extra.poll.is_some(), id == "p1");
    }
    handle.send(Command::PollVote {
        to: room.into(),
        target: "p1".into(),
        answers: vec![1],
    });
    assert_eq!(
        peer.event("poll-vote").await,
        json!({ "room": "k1", "id": "p1", "answers": [1] })
    );
    peer.act(
        "poll-update",
        json!({ "room": "k1", "id": "p1", "poll": 5 }),
    );
    peer.act(
        "poll-update",
        json!({ "room": "k1", "id": "p1", "poll": poll }),
    );
    let ev = until(&mut rx, |e| matches!(e, Event::PollChanged { .. })).await;
    assert!(
        matches!(&ev, Event::PollChanged { peer, incoming: true, id, poll }
            if peer == room && id == "p1" && poll.answers[0].votes == 2),
        "{ev:?}"
    );

    // Przejście do wiadomości – po poleceniu; zły identyfikator i obca konferencja nie zużywają zgody.
    let command = || Command::Plugin {
        name: "command".into(),
        data: json!({ "command": "x" }),
    };
    handle.send(command());
    peer.event("command").await;
    for bad in [
        json!({ "window": "message", "room": "k9", "message": "p1" }),
        json!({ "window": "message", "room": "k1", "message": "" }),
        json!({ "window": "message", "room": "k1" }),
    ] {
        peer.act("open", bad);
    }
    peer.act(
        "open",
        json!({ "window": "message", "room": "k1", "message": "p1", "time": 1_700_000_000 }),
    );
    // Okno konferencji (0.9.36): po poleceniu, raz, tylko dla konferencji, w której sesja jest.
    let chat = |room: &str| json!({ "window": "chat", "room": room });
    peer.act("open", chat("k1"));
    // Dopiero po obsłużeniu poprzednich akcji – inaczej zgodę z polecenia zużyłyby one.
    peer.act("storage-get", json!({ "key": "x" }));
    peer.event("storage").await;
    handle.send(command());
    peer.event("command").await;
    for bad in [
        chat("k9"),
        chat(""),
        json!({ "window": "chat", "room": 5 }),
        json!({ "window": "chat", "room": "k1", "id": "eve" }),
        json!({ "window": "vcard", "room": "k1" }),
    ] {
        peer.act("open", bad);
    }
    peer.act("open", chat("k1"));
    peer.act("open", chat("k1"));
    // Plik do wysłania: zostaje w programie, wtyczka dostaje numer transferu.
    let pick = |request| json!({ "request": request, "transfer": true, "room": "k1", "title": "Załącznik" });
    peer.act("open-file", pick(1));
    peer.act("storage-get", json!({ "key": "x" }));
    peer.event("storage").await;
    assert_eq!(
        *host.shown.lock().unwrap(),
        vec![
            Open::Message {
                jid: room.into(),
                id: "p1".into(),
                time: Some(1_700_000_000)
            },
            Open::Room(room.into())
        ]
    );
    assert_eq!(*host.picks.lock().unwrap(), vec![(1, room.to_owned())]);
    let answer = |data| Command::Plugin {
        name: "open-file-reply".into(),
        data,
    };
    let transfer = crate::session::FILE_OUT_BASE + 5;
    handle.send(answer(
        json!({ "request": 1, "transfer": transfer, "name": "a.zip", "size": 10 }),
    ));
    assert_eq!(
        peer.event("open-file-reply").await,
        json!({ "request": 1, "transfer": transfer, "name": "a.zip", "size": 10 })
    );
    // Porcje jak w `file-send`.
    peer.act("file-next", json!({ "transfer": transfer, "max": 4 }));
    assert_eq!(peer.event("file-read").await["transfer"], transfer);
    // Rezygnacja i zły rozmiar (program kończy transfer).
    handle.send(command());
    peer.event("command").await;
    peer.act("open-file", pick(2));
    peer.act("storage-get", json!({ "key": "x" }));
    peer.event("storage").await;
    handle.send(answer(
        json!({ "request": 2, "transfer": transfer + 1, "name": "b", "size": 0 }),
    ));
    assert!(peer.event("open-file-reply").await["error"].is_string());
    assert!(
        host.ends
            .lock()
            .unwrap()
            .iter()
            .any(|(t, r)| *t == transfer + 1 && r.is_err())
    );
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
}

/// Od 0.9.29: `store-sync` – potwierdzenie dopiero po zapisie pliku, także bez zmian; bez magazynu
/// od razu błąd.
#[tokio::test(flavor = "multi_thread")]
async fn api3_store_sync() {
    let dir = std::env::temp_dir().join(format!("hejka-wasm-sync-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("demo.json");
    let mut cfg = config(3, None);
    cfg.features = vec!["store".into()];
    cfg.store = Some(path.clone());
    let (handle, mut rx, mut peer) = online(cfg.clone()).await;
    // Kolejne prośby w odstępie krótszym niż zwykły zapis – każda widzi swoją zmianę na dysku.
    for n in 1..=3 {
        peer.act("store-set", json!({ "key": "k", "value": n.to_string() }));
        peer.act("store-sync", json!({ "request": n }));
        assert_eq!(
            peer.event("store-saved").await,
            json!({ "request": n, "ok": true })
        );
        let saved: HashMap<String, String> =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["k"], n.to_string());
    }
    peer.act("store-sync", json!({ "request": 4 }));
    assert_eq!(peer.event("store-saved").await["ok"], true);
    handle.send(Command::Disconnect);
    until(&mut rx, |e| *e == Event::Closed).await;
    cfg.store = None;
    let (_handle, _rx, mut peer) = online(cfg).await;
    peer.act("store-sync", json!({ "request": 5 }));
    let r = peer.event("store-saved").await;
    assert_eq!((&r["request"], &r["ok"]), (&json!(5), &json!(false)));
    assert!(!r["error"].as_str().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Od 0.9.29: plik `media` podany treścią (`data`) – nagranie gotowe razem z wiadomością, w rozmowie
/// i konferencji; zła treść albo `url` razem z `data` nie gubi wiadomości.
#[tokio::test(flavor = "multi_thread")]
async fn api3_media_from_plugin_data() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.features = ["files", "rooms"].map(String::from).to_vec();
    let (_handle, mut rx, peer) = online(cfg).await;
    let voice = b"OggS\0\x02ab";
    let mark = format!("{{media:{}.ogg}}", hejka_xmpp::sha1_hex(voice));
    let item = json!([{ "name": "glos.ogg", "data": B64.encode(voice) }]);
    peer.act(
        "message",
        json!({ "from": "ala", "body": "", "id": "n-1", "media": item }),
    );
    let Event::Message { extra, .. } = until(&mut rx, |e| matches!(e, Event::Message { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(extra.media, std::slice::from_ref(&mark));
    peer.act(
        "room-joined",
        json!({ "room": "k1", "participants": ["bob"] }),
    );
    // To samo nagranie drugi raz – kopia z pamięci programu.
    peer.act(
        "room-message",
        json!({ "room": "k1", "from": "bob", "body": "", "id": "n-2", "media": item }),
    );
    let Event::RoomMessage { extra, .. } =
        until(&mut rx, |e| matches!(e, Event::RoomMessage { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(extra.media, [mark]);
    for bad in [
        json!([{ "name": "glos.ogg", "data": "to nie base64!" }]),
        json!([{ "name": "glos.ogg", "data": "" }]),
        json!([{ "name": "glos.ogg", "data": B64.encode("zwykły tekst") }]),
        json!([{ "name": "glos.ogg", "data": B64.encode(voice), "url": "https://a.example/" }]),
    ] {
        peer.act(
            "message",
            json!({ "from": "ala", "body": "", "media": bad }),
        );
        let Event::Message { extra, .. } =
            until(&mut rx, |e| matches!(e, Event::Message { .. })).await
        else {
            unreachable!()
        };
        assert_eq!(extra.media.len(), 1);
        assert!(extra.media[0].starts_with('['), "{:?}", extra.media);
    }
}

/// Od 0.9.29: treść żądania z porcji (`http-part`) ponad limit jednej akcji, zostaje na ponowienie;
/// zła porcja i limit kasują całość.
#[tokio::test(flavor = "multi_thread")]
async fn api3_http_body_in_parts() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    const PART: usize = 64 * 1024;
    // Razem 5 MiB – ponad limit treści w jednej akcji.
    const PARTS: usize = 80;
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let mut got = Vec::new();
        for _ in 0..2 {
            let (mut s, _) = l.accept().await.unwrap();
            let mut raw = Vec::new();
            let start = loop {
                s.read_buf(&mut raw).await.unwrap();
                if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    break i + 4;
                }
            };
            while raw.len() < start + PART * PARTS {
                assert!(s.read_buf(&mut raw).await.unwrap() > 0);
            }
            got.push(raw.split_off(start));
            s.write_all(b"HTTP/1.1 503 X\r\nContent-Length: 0\r\n\r\n")
                .await
                .unwrap();
        }
        got
    });
    let mut cfg = config(3, None);
    cfg.http = vec!["mmg.example.com".into()];
    cfg.http_test = Some(addr);
    let (_handle, _rx, mut peer) = online(cfg).await;
    let send = |peer: &Peer, request: u32, parts: u32| {
        peer.act(
            "http-request",
            json!({ "request": request, "method": "POST", "url": "https://mmg.example.com/u", "parts": parts }),
        )
    };
    let mut want = Vec::new();
    for i in 0..PARTS {
        let part = vec![i as u8; PART];
        peer.act(
            "http-part",
            json!({ "parts": 1, "data": B64.encode(&part) }),
        );
        want.extend(part);
    }
    for request in 1..=2 {
        send(&peer, request, 1);
        assert_eq!(peer.event("http-response").await["status"], 503);
    }
    assert!(server.await.unwrap().iter().all(|g| *g == want));
    // Usunięta i zepsuta treść nie wyjdzie, nawet częściowo.
    peer.act("http-part", json!({ "parts": 1, "drop": true }));
    peer.act("http-part", json!({ "parts": 2, "data": "AAAA" }));
    peer.act("http-part", json!({ "parts": 2, "data": "!" }));
    for (request, parts) in [(3, 1), (4, 2)] {
        send(&peer, request, parts);
        assert_eq!(peer.event("http-response").await["ok"], false);
    }
}

/// Od 0.9.29: `message-ack` w konferencji, w której sesja jest.
#[tokio::test(flavor = "multi_thread")]
async fn api3_room_acks() {
    let mut cfg = config(3, None);
    cfg.features = vec!["rooms".into()];
    let (_handle, mut rx, peer) = online(cfg).await;
    peer.act(
        "room-joined",
        json!({ "room": "k1", "participants": ["bob"] }),
    );
    for (room, id, state) in [
        ("obcy", "m-1", "read"),
        ("k1", "zły id\n", "read"),
        ("k1", "m-1", "delivered"),
        ("k1", "m-1", "read"),
    ] {
        peer.act(
            "message-ack",
            json!({ "room": room, "id": id, "state": state }),
        );
    }
    let is_ack = |e: &Event| matches!(e, Event::Delivered { .. } | Event::Displayed { .. });
    let (from, id) = ("k1@rooms.demo".to_owned(), "m-1".to_owned());
    assert_eq!(
        until(&mut rx, is_ack).await,
        Event::Delivered {
            from: from.clone(),
            id: id.clone()
        }
    );
    assert_eq!(until(&mut rx, is_ack).await, Event::Displayed { from, id });
}

/// Stany rozmów wspólne z siecią (sekcja `chat_state`, od 0.9.34) – akcje i zdarzenia.
#[tokio::test(flavor = "multi_thread")]
async fn api3_chat_state() {
    use hejka_xmpp::ChatFlag;
    let mut cfg = config(3, None);
    cfg.features = vec!["rooms".into()];
    cfg.chat_state = ["hide", "mute", "pin"].map(String::from).into();
    let (handle, mut rx, mut peer) = online(cfg).await;
    peer.act("room-joined", json!({ "room": "k1", "participants": [] }));
    let until_at = chrono::Utc::now().timestamp() + 3600;
    for (name, args) in [
        // Odrzucone: bez rozmowy, zły czas, obie rozmowy naraz, stan spoza opisu, obca konferencja.
        ("chat-mute", json!({ "until": -1 })),
        ("chat-mute", json!({ "to": "ala", "until": -2 })),
        (
            "chat-pin",
            json!({ "to": "ala", "room": "k1", "pinned": true }),
        ),
        ("chat-pin", json!({ "to": "ala" })),
        ("chat-archive", json!({ "to": "ala", "archived": true })),
        ("message-hide", json!({ "room": "obca", "id": "m1" })),
        ("message-hide", json!({ "to": "ala" })),
        ("chat-mute", json!({ "room": "k1", "until": until_at })),
        ("chat-pin", json!({ "to": "ala", "pinned": true })),
        (
            "message-hide",
            json!({ "to": "ala", "id": "m1", "sent": true }),
        ),
        ("message-hide", json!({ "room": "k1", "id": "m2" })),
    ] {
        peer.act(name, args);
    }
    let state = |e: &Event| matches!(e, Event::ChatFlag { .. } | Event::MessageHidden { .. });
    let hidden = |peer: &str, incoming: bool, id: &str| Event::MessageHidden {
        peer: peer.into(),
        incoming,
        id: id.into(),
    };
    for want in [
        Event::ChatFlag {
            peer: "k1@rooms.demo".into(),
            flag: ChatFlag::Muted(until_at),
        },
        Event::ChatFlag {
            peer: "ala@demo".into(),
            flag: ChatFlag::Pinned(true),
        },
        hidden("ala@demo", false, "m1"),
        hidden("k1@rooms.demo", true, "m2"),
    ] {
        assert_eq!(until(&mut rx, state).await, want);
    }
    // Zmiany w programie; stan spoza opisu nie trafia do wtyczki.
    let set = |to: &str, flag| {
        handle.send(Command::SetChatFlag {
            to: to.into(),
            flag,
        })
    };
    set("ala@demo", ChatFlag::Archived(true));
    set("k1@rooms.demo", ChatFlag::Muted(-1));
    set("ala@demo", ChatFlag::Pinned(false));
    handle.send(Command::HideMessage {
        to: "ala@demo".into(),
        id: "m3".into(),
        sent: false,
    });
    let ev = peer.event("chat-mute").await;
    assert_eq!((&ev["room"], &ev["until"]), (&json!("k1"), &json!(-1)));
    let ev = peer.event("chat-pin").await;
    assert_eq!((&ev["to"], &ev["pinned"]), (&json!("ala"), &json!(false)));
    let ev = peer.event("message-hide").await;
    assert_eq!((&ev["to"], &ev["id"]), (&json!("ala"), &json!("m3")));
    assert_eq!(ev["sent"], json!(false));
}

/// `expires` (od 0.9.34): termin w wiadomości, konferencji, historii i archiwum; miniony – bez wiadomości.
#[tokio::test(flavor = "multi_thread")]
async fn api3_expires() {
    let mut cfg = config(3, None);
    cfg.features = vec!["rooms".into(), "history".into()];
    let (handle, mut rx, mut peer) = online(cfg).await;
    peer.act(
        "room-joined",
        json!({ "room": "k1", "participants": ["bob"] }),
    );
    let now = chrono::Utc::now().timestamp();
    let at = now + 3600;
    for expires in [json!(now - 5), json!("jutro"), json!(at)] {
        peer.act(
            "message",
            json!({ "from": "ala", "body": "a", "expires": expires }),
        );
        peer.act(
            "room-message",
            json!({ "room": "k1", "from": "bob", "body": "b", "expires": expires }),
        );
        peer.act(
            "history-message",
            json!({ "from": "ala", "id": "h1", "body": "c", "time": now - 10, "expires": expires }),
        );
    }
    let mut seen = Vec::new();
    while seen.len() < 3 {
        match rx.recv().await.unwrap() {
            Event::Message { extra, .. } | Event::RoomMessage { extra, .. } => {
                seen.push(extra.expires)
            }
            Event::ArchivedMessage { expires, .. } => seen.push(expires),
            _ => {}
        }
    }
    assert_eq!(seen, [Some(at); 3], "tylko wiadomości z dobrym terminem");
    handle.send(Command::RequestHistory {
        request: 7,
        jid: "ala@demo".into(),
        before: None,
    });
    let ask = peer.event("history-request").await;
    let item = |id: &str, expires: i64| json!({ "from": "ala", "id": id, "body": id, "time": now - 10, "expires": expires });
    peer.act(
        "history-page",
        json!({ "request": ask["request"], "items": [item("p1", now - 1), item("p2", at)] }),
    );
    let Event::HistoryPage { result, .. } =
        until(&mut rx, |e| matches!(e, Event::HistoryPage { .. })).await
    else {
        unreachable!()
    };
    let lines = result.unwrap().0;
    assert_eq!(lines.len(), 1);
    assert_eq!(
        (lines[0].ids.mid.as_str(), lines[0].expires),
        ("p2", Some(at))
    );
}

/// `message-expires` (od 0.9.34): termin wiadomości, która już jest w rozmowie; bez `sent` – własnej.
#[tokio::test(flavor = "multi_thread")]
async fn api3_message_expires() {
    let mut cfg = config(3, None);
    cfg.features = vec!["rooms".into()];
    let (_handle, mut rx, peer) = online(cfg).await;
    peer.act(
        "room-joined",
        json!({ "room": "k1", "participants": ["bob"] }),
    );
    let now = chrono::Utc::now().timestamp();
    let at = now + 3600;
    for args in [
        json!({ "to": "ala", "id": "m1" }),
        json!({ "to": "ala", "id": "m1", "expires": "jutro" }),
        json!({ "to": "ala", "expires": at }),
        json!({ "room": "obca", "id": "m1", "expires": at }),
        json!({ "to": "ala", "id": "m1", "expires": at }),
        json!({ "room": "k1", "id": "m2", "sent": false, "expires": at }),
        json!({ "to": "ala", "id": "m3", "expires": now - 5 }),
    ] {
        peer.act("message-expires", args);
    }
    let ours = |e: &Event| {
        matches!(
            e,
            Event::MessageExpires { .. } | Event::MessageHidden { .. }
        )
    };
    let expires = |peer: &str, incoming, id: &str| Event::MessageExpires {
        peer: peer.into(),
        incoming,
        id: id.into(),
        at,
    };
    assert_eq!(until(&mut rx, ours).await, expires("ala@demo", false, "m1"));
    let room = until(&mut rx, ours).await;
    assert!(
        matches!(&room, Event::MessageExpires { incoming: true, id, .. } if id == "m2"),
        "{room:?}"
    );
    let gone = until(&mut rx, ours).await;
    assert!(
        matches!(&gone, Event::MessageHidden { incoming: false, id, .. } if id == "m3"),
        "{gone:?}"
    );
}

/// `role` w `room-participant` (od 0.9.34), także własna; zostaje przy zmianie pseudonimu.
#[tokio::test(flavor = "multi_thread")]
async fn api3_participant_roles() {
    use hejka_core::room::Affiliation;
    let mut cfg = config(3, None);
    cfg.features = vec!["rooms".into()];
    let (_handle, mut rx, peer) = online(cfg).await;
    peer.act(
        "room-joined",
        json!({ "room": "k1", "participants": ["bob"] }),
    );
    let role = |id: &str, extra: Value| {
        let mut args = json!({ "room": "k1", "id": id, "present": true });
        args.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        peer.act("room-participant", args);
    };
    role("bob", json!({ "role": "szef" }));
    role("bob", json!({ "role": "admin" }));
    role("ja", json!({ "role": "owner" }));
    role("ja", json!({ "role": "owner" }));
    role("bob", json!({ "nick": "Bob" }));
    role("bob", json!({ "role": null }));
    let mut seen = Vec::new();
    while seen.len() < 7 {
        if let Event::Occupant {
            occupant, removed, ..
        } = rx.recv().await.unwrap()
        {
            seen.push((occupant.nick, occupant.affiliation, removed));
        }
    }
    let own = |a| ("ja".to_owned(), a, false);
    let bob = |n: &str, a, gone| (n.to_owned(), a, gone);
    assert_eq!(
        seen,
        [
            own(Affiliation::None),
            bob("bob", Affiliation::None, false),
            bob("bob", Affiliation::Admin, false),
            own(Affiliation::Owner),
            bob("bob", Affiliation::Admin, true),
            bob("Bob", Affiliation::Admin, false),
            bob("Bob", Affiliation::None, false),
        ]
    );
}

/// `file-offer` z `room` (od 0.9.34): konferencja, w której sesja jest, i pseudonim nadawcy.
#[tokio::test(flavor = "multi_thread")]
async fn api3_file_offer_in_a_room() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.features = vec!["rooms".into(), "files".into()];
    cfg.host = Some(host.clone());
    let (_handle, _rx, mut peer) = online(cfg).await;
    peer.act("room-joined", json!({ "room": "k1", "participants": [] }));
    for (n, room, nick) in [(1, "obca", "Bob"), (2, "k1", "Bob")] {
        peer.act(
            "file-offer",
            json!({ "transfer": n, "from": "bob", "room": room, "nick": nick, "name": "a.pdf", "size": 3 }),
        );
    }
    peer.act("storage-get", json!({ "key": "x" }));
    peer.event("storage").await;
    assert_eq!(
        *host.offers.lock().unwrap(),
        [(
            2,
            "bob@demo w k1@rooms.demo jako Bob".to_owned(),
            "a.pdf".to_owned(),
            3
        )]
    );
}

/// Widok okna konta z przyciskiem i polem hasła.
fn account_view() -> Value {
    json!({ "view": "account", "title": "Konto", "blocks": [
        { "kind": "fields", "fields": [{ "name": "haslo", "password": true }] },
        { "kind": "buttons", "buttons": [{ "id": "ok", "label": "Zapisz" }] }] })
}

fn click(handle: &Handle) {
    handle.send(Command::Plugin {
        name: "view-event".into(),
        data: json!({ "view": "account", "action": "ok", "values": { "haslo": " tajne " } }),
    });
}

/// Sesja konfiguracji (od 0.9.30): bez `connect`, tylko akcje okna, zapis raz na kliknięcie, koniec z oknem.
#[tokio::test(flavor = "multi_thread")]
async fn api3_account_window_of_new_account() {
    let host = Arc::new(TestHost::default());
    let (port, peer) = Peer::start().await;
    let mut cfg = config(3, Some(("127.0.0.1".into(), port)));
    cfg.host = Some(host.clone());
    cfg.settings = json!({ "account_relay": true, "host": "127.0.0.1", "port": port });
    cfg.setup = Some(json!({ "window": "add", "account": null }));
    let (handle, mut rx) = spawn(cfg).unwrap();
    let mut peer = peer.await.unwrap();
    // Pierwsze zdarzenie to okno konta, nie `connect`; do czasu treści wtyczki – widok czekania.
    let first = peer.lines.recv().await.unwrap();
    assert_eq!(
        (&first["event"], &first["data"]),
        (
            &json!("account-window"),
            &json!({ "window": "add", "view": "account", "account": null })
        )
    );
    assert_eq!(host.views.lock().unwrap()[0].0, "account");
    // Bez kliknięcia nie ma zapisu, a rozmowy i kontakty są poza oknem konta.
    peer.act("view-open", account_view());
    peer.act("connection", json!({ "state": "online" }));
    peer.act("roster", json!({ "contacts": [{ "id": "ala" }] }));
    peer.act("account-save", json!({ "login": "ola" }));
    assert_eq!(peer.event("account-saved").await["ok"], false);
    click(&handle);
    assert_eq!(peer.event("view-event").await["values"]["haslo"], " tajne ");
    // Usunięcia nowego konta nie ma – i nie zużywa ono kliknięcia.
    peer.act("account-delete", json!({}));
    assert_eq!(peer.event("account-deleted").await["ok"], false);
    peer.act("account-save", json!({ "login": "zajety" }));
    let r = peer.event("account-saved").await;
    assert_eq!(
        r,
        json!({ "ok": false, "error": "Takie konto już istnieje" })
    );
    peer.act("account-save", json!({ "login": "ola" }));
    assert_eq!(peer.event("account-saved").await["ok"], false);
    click(&handle);
    peer.act("account-save", json!({ "password": "x" }));
    assert_eq!(peer.event("account-saved").await["ok"], false);
    peer.act(
        "account-save",
        json!({ "login": "ola", "password": " tajne " }),
    );
    assert_eq!(peer.event("account-saved").await, json!({ "ok": true }));
    assert_eq!(
        *host.saves_account.lock().unwrap(),
        [(Some("ola".to_owned()), Some(" tajne ".to_owned()))]
    );
    // Okno zamknięte – koniec sesji bez żadnego zdarzenia połączenia ani kontaktów.
    peer.act("view-close", json!({ "view": "account" }));
    assert_eq!(next(&mut rx).await, Event::Closed);
    assert_eq!(*host.window_ends.lock().unwrap(), [None]);
    assert_eq!(host.views.lock().unwrap().last().unwrap().1, None);
}

/// Okno konta w połączonej sesji: usunięcie po kliknięciu, zamknięcie okna nie kończy sesji.
#[tokio::test(flavor = "multi_thread")]
async fn api3_account_window_of_connected_account() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    cfg.settings = json!({ "account_relay": true });
    let (handle, _rx, mut peer) = online(cfg).await;
    let open = || {
        handle.send(Command::Plugin {
            name: "account-window".into(),
            data: json!({ "window": "remove", "account": { "login": "ja" } }),
        })
    };
    // Bez okna – odmowa także po kliknięciu w zwykłym widoku.
    peer.act("view-open", account_view());
    peer.act("account-delete", json!({}));
    assert_eq!(peer.event("account-deleted").await["ok"], false);
    open();
    assert_eq!(peer.event("account-window").await["account"]["login"], "ja");
    peer.act("view-open", account_view());
    peer.act("account-delete", json!({}));
    assert_eq!(peer.event("account-deleted").await["ok"], false);
    click(&handle);
    peer.event("view-event").await;
    peer.act("account-delete", json!({}));
    peer.act("random-get", json!({ "request": 1, "bytes": 1 }));
    handle.send(Command::Plugin {
        name: "account-deleted".into(),
        data: json!({ "ok": false, "refused": true }),
    });
    assert_eq!(
        peer.event("account-deleted").await,
        json!({ "ok": false, "refused": true })
    );
    handle.send(Command::Plugin {
        name: "view-closed".into(),
        data: json!({ "view": "account" }),
    });
    assert_eq!(peer.event("view-closed").await["view"], "account");
    // Sesja działa dalej i może pokazać okno jeszcze raz.
    open();
    peer.event("account-window").await;
    assert_eq!(*host.deletes.lock().unwrap(), 1);
    assert_eq!(*host.window_ends.lock().unwrap(), [None]);
}

/// Wtyczka, która nie pokazała okna w czasie: koniec sesji konfiguracji i powód dla programu.
#[tokio::test(flavor = "multi_thread")]
async fn api3_account_window_not_shown() {
    let host = Arc::new(TestHost::default());
    let mut cfg = config(3, None);
    cfg.host = Some(host.clone());
    // Serwer spoza listy – wtyczka się nie połączy i nie poda okna.
    cfg.settings = json!({ "account_relay": true });
    cfg.setup = Some(json!({ "window": "add", "account": null }));
    let (_handle, mut rx) = spawn(cfg).unwrap();
    assert_eq!(next(&mut rx).await, Event::Closed);
    assert!(host.window_ends.lock().unwrap()[0].is_some());
}

/// Podgląd ruchu („Debugowanie”): zdarzenia i akcje sesji z czasem i błędem, bez hasła konta i danych gniazd;
/// bez włączenia – nic.
#[tokio::test(flavor = "multi_thread")]
async fn trace_records_events_and_actions_without_secrets() {
    use hejka_core::plugin_trace::{self, Kind};
    let id = "test-podglad-sesji";
    let run = async || {
        let mut cfg = config(3, None);
        cfg.plugin = id.into();
        cfg.host = Some(Arc::new(TestHost::default()));
        let (handle, mut rx, peer) = online(cfg).await;
        peer.act("nie-ma-takiej", json!({ "a": 1 }));
        handle.send(Command::Plugin {
            name: "command".into(),
            data: json!({ "command": "x" }),
        });
        handle.send(Command::Disconnect);
        until(&mut rx, |e| *e == Event::Closed).await;
    };
    run().await;
    assert!(plugin_trace::entries(id, 0).is_empty());
    assert!(plugin_trace::set(id, true));
    run().await;
    let list = plugin_trace::entries(id, 0);
    plugin_trace::forget(id);
    let find = |kind, name: &str| {
        list.iter()
            .find(|e| e.kind == kind && e.name == name)
            .unwrap_or_else(|| panic!("brak {name}: {list:?}"))
    };
    find(Kind::Event, "start");
    assert!(find(Kind::Event, "connect").took_us.is_some());
    assert!(find(Kind::Event, "command").data.contains("\"x\""));
    find(Kind::Action, "socket-open");
    assert!(
        list.iter().all(|e| !e.data.contains("tajne")),
        "hasło w podglądzie: {list:?}"
    );
}
