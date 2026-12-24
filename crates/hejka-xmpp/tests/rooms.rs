//! Wiadomości pokojów ponad XEP-0045: odpowiedzi, poprawki, wycofania i reakcje, uzupełnianie po
//! przerwie, strona historii z archiwum pokoju i OMEMO w pokoju dla członków.

use std::time::Duration;

use hejka_core::account::Secret;
use hejka_xmpp::testserver::TestServer;
use hejka_xmpp::{
    Command, Config, Event, Extras, Handle, HistoryBefore, Outgoing, Security, Server, spawn,
};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio_xmpp::minidom::Element;

const WAIT: Duration = Duration::from_secs(10);
const ROOM: &str = "ogolny@muc.hejka.test";
const SECRET_ROOM: &str = "zarzad@muc.hejka.test";

async fn server() -> TestServer {
    let s = TestServer::start("hejka.test").await.unwrap();
    for u in ["jan", "ola", "ewa"] {
        s.add_user(u, "tajne");
    }
    s.add_room("ogolny", "Ogólny");
    s.add_private_room("zarzad", "Zarząd", &["jan", "ola", "ewa"]);
    s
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

/// Logowanie i wejście do pokoju (czeka na jego możliwości).
async fn enter(
    server: &TestServer,
    local: &str,
    room: &str,
) -> (Handle, UnboundedReceiver<Event>, Event) {
    let (h, mut rx) = spawn(Config {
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
        omemo: None,
        login: None,
    })
    .unwrap();
    h.send(Command::SetExtras(Extras {
        markers: true,
        corrections: true,
        replies: true,
        reactions: true,
        retraction: true,
        styling: true,
    }));
    wait_for(&mut rx, "Online", |e| matches!(e, Event::Online { .. })).await;
    h.send(Command::JoinRoom {
        room: room.into(),
        nick: local.into(),
        password: None,
        history: false,
    });
    let f = wait_for(&mut rx, "RoomFeatures", |e| {
        matches!(e, Event::RoomFeatures { .. })
    })
    .await;
    (h, rx, f)
}

fn say(h: &Handle, room: &str, body: &str, reply_to: &str) {
    h.send(Command::SendRoomMessage {
        room: room.into(),
        body: body.into(),
        reply_to: reply_to.into(),
    });
}

struct Got {
    nick: String,
    body: String,
    mid: String,
    extra: hejka_xmpp::MessageExtra,
}

async fn message(rx: &mut UnboundedReceiver<Event>) -> Got {
    let ev = wait_for(rx, "RoomMessage", |e| {
        assert!(!matches!(e, Event::Error(_)), "{e:?}");
        matches!(e, Event::RoomMessage { .. })
    })
    .await;
    let Event::RoomMessage {
        nick,
        body,
        ids,
        extra,
        ..
    } = ev
    else {
        unreachable!()
    };
    Got {
        nick,
        body,
        mid: ids.mid,
        extra,
    }
}

fn change(h: &Handle, kind: Outgoing) {
    h.send(Command::SendExtra {
        to: ROOM.into(),
        id: None,
        kind,
    });
}

fn is_change(e: &Event) -> bool {
    matches!(
        e,
        Event::Corrected { .. } | Event::Retracted { .. } | Event::Reacted { .. }
    )
}

#[tokio::test]
async fn replies_corrections_reactions_and_retraction() {
    let server = server().await;
    let (jan, mut jan_rx, f) = enter(&server, "jan", ROOM).await;
    assert_eq!(
        f,
        Event::RoomFeatures {
            room: ROOM.into(),
            omemo: false,
            history: true,
            changes: true,
            moderation: true
        }
    );
    let (ola, mut ola_rx, _) = enter(&server, "ola", ROOM).await;
    let (ewa, mut ewa_rx, _) = enter(&server, "ewa", ROOM).await;
    say(&jan, ROOM, "Spotkanie o 5", "");
    let first = message(&mut jan_rx).await;
    assert_eq!(first.mid, message(&mut ola_rx).await.mid);
    message(&mut ewa_rx).await;
    assert!(!first.mid.is_empty());

    // Odpowiedź: cytat zastępczy znika z treści, zostaje wskazanie.
    say(&ola, ROOM, "Będę", &first.mid);
    let r = message(&mut jan_rx).await;
    assert_eq!((r.body.as_str(), &r.extra.reply_to), ("Będę", &first.mid));
    message(&mut ola_rx).await;
    message(&mut ewa_rx).await;

    // Poprawka wskazuje aplikacji identyfikator pokoju, w sieci – nadawcy.
    change(
        &jan,
        Outgoing::Correction {
            body: "Spotkanie o 6".into(),
            replaces: first.mid.clone(),
        },
    );
    let corrected = |incoming| Event::Corrected {
        peer: ROOM.into(),
        incoming,
        replaces: first.mid.clone(),
        body: "Spotkanie o 6".into(),
        styles: Vec::new(),
    };
    assert_eq!(
        wait_for(&mut ola_rx, "poprawka", is_change).await,
        corrected(true)
    );
    assert_eq!(
        wait_for(&mut jan_rx, "poprawka", is_change).await,
        corrected(false)
    );

    // Cudzej wiadomości nie da się poprawić – ani stąd, ani podrobioną strofą innej osoby.
    change(
        &ola,
        Outgoing::Correction {
            body: "nie".into(),
            replaces: first.mid.clone(),
        },
    );
    wait_for(&mut ola_rx, "odmowa", |e| matches!(e, Event::Error(_))).await;
    let sent = server.routed_xml("ogolny");
    let id = sent[0]
        .split(" id='")
        .nth(1)
        .unwrap()
        .split('\'')
        .next()
        .unwrap();
    let forged: Element = format!(
        "<message xmlns='jabber:client' from='{ROOM}/ola' type='groupchat' id='x1'>\
         <body>podrobiona</body><replace xmlns='urn:xmpp:message-correct:0' id='{id}'/>\
         <stanza-id xmlns='urn:xmpp:sid:0' by='{ROOM}' id='pok-99'/></message>"
    )
    .parse()
    .unwrap();
    server.inject("jan", forged);
    let ev = wait_for(&mut jan_rx, "zwykła wiadomość", |e| {
        is_change(e) || matches!(e, Event::RoomMessage { .. })
    })
    .await;
    assert!(matches!(ev, Event::RoomMessage { .. }), "{ev:?}");

    // Reakcje dwóch osób: aplikacja dostaje wszystkie cudze naraz.
    for h in [&ola, &ewa] {
        change(
            h,
            Outgoing::Reactions {
                target: first.mid.clone(),
                reactions: vec!["👍".into()],
            },
        );
    }
    wait_for(
        &mut jan_rx,
        "dwie reakcje",
        |e| matches!(e, Event::Reacted { incoming: true, id, reactions, .. } if *id == first.mid && reactions.len() == 2),
    )
    .await;

    change(
        &jan,
        Outgoing::Retraction {
            target: first.mid.clone(),
        },
    );
    wait_for(
        &mut ola_rx,
        "wycofanie",
        |e| matches!(e, Event::Retracted { incoming: true, id, .. } if *id == first.mid),
    )
    .await;
}

#[tokio::test]
async fn missed_messages_come_once_and_in_order() {
    let server = server().await;
    let (jan, mut jan_rx, _) = enter(&server, "jan", ROOM).await;
    let (_ola, mut ola_rx, _) = enter(&server, "ola", ROOM).await;
    say(&jan, ROOM, "przed", "");
    message(&mut jan_rx).await;
    assert!(!message(&mut ola_rx).await.extra.missed);
    server.cut("ola", false);
    for i in 0..3 {
        say(&jan, ROOM, &format!("zaległa {i}"), "");
        message(&mut jan_rx).await;
    }
    wait_for(&mut ola_rx, "powrót", |e| {
        matches!(e, Event::RoomFeatures { .. })
    })
    .await;
    say(&jan, ROOM, "po", "");
    let mut got = Vec::new();
    while got.last().is_none_or(|(b, _): &(String, bool)| b != "po") {
        let m = message(&mut ola_rx).await;
        got.push((m.body, m.extra.missed));
    }
    let want: Vec<(String, bool)> = ["zaległa 0", "zaległa 1", "zaległa 2", "po"]
        .iter()
        .map(|b| ((*b).to_owned(), *b != "po"))
        .collect();
    // „po” mogła wejść jeszcze do pobieranej strony – wtedy też jest zaległa, ale nadal raz.
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(&want) {
        assert_eq!(g.0, w.0);
        assert!(g.1 || !w.1, "{got:?}");
    }
}

#[tokio::test]
async fn history_page_has_changes_applied() {
    let server = server().await;
    let (jan, mut jan_rx, _) = enter(&server, "jan", ROOM).await;
    for b in ["a", "b", "c"] {
        say(&jan, ROOM, b, "");
    }
    let mut mids = Vec::new();
    for _ in 0..3 {
        mids.push(message(&mut jan_rx).await.mid);
    }
    change(
        &jan,
        Outgoing::Correction {
            body: "c2".into(),
            replaces: mids[2].clone(),
        },
    );
    wait_for(&mut jan_rx, "poprawka", is_change).await;
    change(
        &jan,
        Outgoing::Retraction {
            target: mids[0].clone(),
        },
    );
    wait_for(&mut jan_rx, "wycofanie", is_change).await;

    let (ola, mut ola_rx, _) = enter(&server, "ola", ROOM).await;
    let ask = |request, id: &str| Command::RequestHistory {
        request,
        jid: ROOM.into(),
        before: Some(HistoryBefore {
            time: 0,
            id: id.into(),
        }),
    };
    ola.send(ask(7, ""));
    let page = |ev| match ev {
        Event::HistoryPage {
            result: Ok((lines, more)),
            ..
        } => (
            lines
                .into_iter()
                .map(|l: hejka_xmpp::HistoryLine| (l.body, l.incoming, l.ids.mid))
                .collect::<Vec<_>>(),
            more,
        ),
        e => panic!("{e:?}"),
    };
    let is_page =
        |n| move |e: &Event| matches!(e, Event::HistoryPage { request, .. } if *request == n);
    let (lines, more) = page(wait_for(&mut ola_rx, "strona", is_page(7)).await);
    assert_eq!(
        lines,
        [
            ("b".to_owned(), true, mids[1].clone()),
            ("c2".to_owned(), true, mids[2].clone())
        ]
    );
    assert!(!more);
    ola.send(ask(8, &mids[1]));
    let (lines, _) = page(wait_for(&mut ola_rx, "strona przed", is_page(8)).await);
    assert_eq!(lines, [("a".to_owned(), true, mids[0].clone())]);
    // Nieznana granica – błąd z tekstem, nie cisza.
    ola.send(ask(9, "nie-ma"));
    let ev = wait_for(&mut ola_rx, "błąd strony", is_page(9)).await;
    assert!(matches!(ev, Event::HistoryPage { result: Err(_), .. }));
}

#[tokio::test]
async fn omemo_in_members_only_room() {
    let server = server().await;
    let (jan, mut jan_rx, f) = enter(&server, "jan", SECRET_ROOM).await;
    assert!(
        matches!(f, Event::RoomFeatures { omemo: true, .. }),
        "{f:?}"
    );
    let (ola, mut ola_rx, _) = enter(&server, "ola", SECRET_ROOM).await;
    // Ola nie włączyła szyfrowania, a i tak odczyta (Ewa jest członkiem bez kluczy).
    jan.send(Command::SetOmemo(vec![SECRET_ROOM.into()]));
    say(&jan, SECRET_ROOM, "tylko dla nas", "");
    let Event::RoomNotice { text, .. } = wait_for(&mut jan_rx, "ostrzeżenie", |e| {
        matches!(e, Event::RoomNotice { .. })
    })
    .await
    else {
        unreachable!()
    };
    assert!(
        text.contains("ewa@hejka.test") && !text.contains("ola@"),
        "{text}"
    );
    for rx in [&mut jan_rx, &mut ola_rx] {
        let m = message(rx).await;
        assert_eq!((m.nick.as_str(), m.body.as_str()), ("jan", "tylko dla nas"));
        assert!(m.extra.encrypted && !m.extra.untrusted);
    }

    ola.send(Command::SetOmemo(vec![SECRET_ROOM.into()]));
    say(&ola, SECRET_ROOM, "jasne", "");
    let m = message(&mut jan_rx).await;
    assert_eq!((m.body.as_str(), m.extra.encrypted), ("jasne", true));
    // Poprawka w zaszyfrowanym pokoju też jest szyfrowana.
    jan.send(Command::SendExtra {
        to: SECRET_ROOM.into(),
        id: None,
        kind: Outgoing::Reply {
            body: "do zobaczenia".into(),
            reply_to: m.mid.clone(),
            quote: String::new(),
        },
    });
    message(&mut ola_rx).await; // własna „jasne”
    let r = message(&mut ola_rx).await;
    assert_eq!(
        (r.body.as_str(), &r.extra.reply_to),
        ("do zobaczenia", &m.mid)
    );

    // Urządzenia pokoju – wszystkich członków, z adresami.
    jan.send(Command::OmemoDevices {
        jid: SECRET_ROOM.into(),
    });
    let Event::OmemoDevices { devices, .. } = wait_for(
        &mut jan_rx,
        "urządzenia",
        |e| matches!(e, Event::OmemoDevices { jid, .. } if jid == SECRET_ROOM),
    )
    .await
    else {
        unreachable!()
    };
    assert!(devices.iter().all(|d| d.owner == "ola@hejka.test") && devices.len() == 1);

    let all = server.routed_xml("zarzad").join("\n");
    for secret in ["tylko dla nas", "jasne", "do zobaczenia"] {
        assert!(!all.contains(secret), "{secret} wyszło jawnie");
    }
}

#[tokio::test]
async fn omemo_refuses_open_room() {
    let server = server().await;
    let (jan, mut jan_rx, _) = enter(&server, "jan", ROOM).await;
    let (_ola, _ola_rx, _) = enter(&server, "ola", ROOM).await;
    jan.send(Command::SetOmemo(vec![ROOM.into()]));
    say(&jan, ROOM, "tajne", "");
    let ev = wait_for(&mut jan_rx, "odmowa", |e| {
        matches!(e, Event::Error(_) | Event::RoomMessage { .. })
    })
    .await;
    assert!(matches!(ev, Event::Error(_)), "{ev:?}");
    assert!(server.routed_xml("ogolny").is_empty());
}

/// Drugie połączenie tego samego konta dowiaduje się, co przeczytano na pierwszym (XEP-0490).
#[tokio::test]
async fn reading_on_one_device_clears_the_other() {
    let server = server().await;
    let connect = |resource: &'static str| {
        let port = server.addr().port();
        async move {
            let (h, mut rx) = spawn(Config {
                jid: "jan@hejka.test".into(),
                password: Secret::new("tajne".into()).unwrap(),
                resource: resource.into(),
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
            })
            .unwrap();
            h.send(Command::SetExtras(Extras {
                markers: true,
                ..Default::default()
            }));
            wait_for(&mut rx, "Online", |e| matches!(e, Event::Online { .. })).await;
            (h, rx)
        }
    };
    let (phone, mut phone_rx) = connect("Telefon").await;
    let (_pc, mut pc_rx) = connect("Komputer").await;
    let (ola, _ola_rx, _) = enter(&server, "ola", ROOM).await;
    ola.send(Command::SendMessage {
        to: "jan@hejka.test".into(),
        body: "hej".into(),
        id: None,
    });
    for rx in [&mut phone_rx, &mut pc_rx] {
        wait_for(rx, "wiadomość", |e| matches!(e, Event::Message { .. })).await;
    }
    phone.send(Command::MarkRead {
        jid: "ola@hejka.test".into(),
    });
    wait_for(
        &mut pc_rx,
        "przeczytane",
        |e| matches!(e, Event::ReadElsewhere { peer } if peer == "ola@hejka.test"),
    )
    .await;
    // Komputer połączony później: wiadomość z archiwum serwera jest od razu przeczytana.
    let (late, mut late_rx) = connect("Praca").await;
    late.send(Command::SyncArchive { after: None });
    let ev = wait_for(&mut late_rx, "archiwum", |e| {
        matches!(e, Event::ArchivedMessage { .. })
    })
    .await;
    assert!(
        matches!(ev, Event::ArchivedMessage { read: true, .. }),
        "{ev:?}"
    );
}

#[tokio::test]
async fn moderator_removes_message_and_room_refuses_others() {
    let server = server().await;
    server.add_moderator("ogolny", "jan");
    let (jan, mut jan_rx, _) = enter(&server, "jan", ROOM).await;
    let (ola, mut ola_rx, _) = enter(&server, "ola", ROOM).await;
    let (_ewa, mut ewa_rx, _) = enter(&server, "ewa", ROOM).await;
    say(&ola, ROOM, "tania reklama", "");
    let ad = message(&mut ola_rx).await.mid;
    say(&jan, ROOM, "zostaje", "");
    let stays = message(&mut ola_rx).await.mid;
    for rx in [&mut jan_rx, &mut ewa_rx] {
        message(rx).await;
        message(rx).await;
    }
    let moderate = |id: &str, reason: &str| Command::ModerateMessage {
        room: ROOM.into(),
        id: id.into(),
        reason: reason.into(),
    };
    let removed = |e: &Event| matches!(e, Event::RoomMessageRemoved { .. });
    let refused = |e: &Event| {
        assert!(!removed(e), "{e:?}");
        matches!(e, Event::RoomError { .. })
    };

    // Zwykły uczestnik i nieznany identyfikator: odmowa, wiadomość zostaje.
    ola.send(moderate(&stays, ""));
    wait_for(&mut ola_rx, "odmowa", refused).await;
    jan.send(moderate("nie-ma", ""));
    wait_for(&mut jan_rx, "brak wiadomości", refused).await;

    // Uczestnik podszywa się pod pokój: jego strofa dociera do wszystkich, ale nic nie usuwa. Tak samo
    // pseudonim, który po oczyszczeniu jest pusty.
    for (n, nick) in ["ola", " "].into_iter().enumerate() {
        let xml = format!(
            "<message xmlns='jabber:client' type='groupchat' id='f{n}' from='{ROOM}/{nick}'>\
             <retract xmlns='urn:xmpp:message-retract:1' id='{stays}'>\
             <moderated xmlns='urn:xmpp:message-moderate:1' by='{ROOM}/jan'/></retract></message>"
        );
        assert!(server.inject("ewa", xml.parse::<Element>().unwrap()) > 0);
    }

    jan.send(moderate(&ad, " reklama\n"));
    for rx in [&mut jan_rx, &mut ola_rx, &mut ewa_rx] {
        let ev = wait_for(rx, "usunięcie", removed).await;
        assert_eq!(
            ev,
            Event::RoomMessageRemoved {
                room: ROOM.into(),
                id: ad.clone(),
                moderated: Some("reklama".into()),
                line: None,
            }
        );
    }

    // Autor nie przywróci treści poprawką.
    change(
        &ola,
        Outgoing::Correction {
            body: "znowu reklama".into(),
            replaces: ad.clone(),
        },
    );
    say(&ola, ROOM, "koniec", "");
    let ev = wait_for(&mut ewa_rx, "koniec", |e| {
        assert!(!is_change(e), "{e:?}");
        matches!(e, Event::RoomMessage { .. })
    })
    .await;
    assert!(
        matches!(&ev, Event::RoomMessage { body, .. } if body == "koniec"),
        "{ev:?}"
    );
}

#[tokio::test]
async fn tombstones_from_room_archive() {
    let server = server().await;
    server.add_moderator("ogolny", "jan");
    let (jan, mut jan_rx, _) = enter(&server, "jan", ROOM).await;
    let (_ola, mut ola_rx, _) = enter(&server, "ola", ROOM).await;
    say(&jan, ROOM, "znana", "");
    message(&mut jan_rx).await;
    message(&mut ola_rx).await;
    // Ola bez połączenia: druga wiadomość pojawia się i znika, zanim ją zobaczy.
    server.cut("ola", false);
    say(&jan, ROOM, "zniknie", "");
    let gone = message(&mut jan_rx).await.mid;
    jan.send(Command::ModerateMessage {
        room: ROOM.into(),
        id: gone.clone(),
        reason: String::new(),
    });
    wait_for(&mut jan_rx, "usunięcie", |e| {
        matches!(e, Event::RoomMessageRemoved { .. })
    })
    .await;
    let trace = |e: Event| match e {
        Event::RoomMessageRemoved {
            id,
            moderated,
            line,
            ..
        } => (id, moderated, line),
        e => panic!("{e:?}"),
    };
    let ev = wait_for(&mut ola_rx, "ślad po przerwie", |e| {
        matches!(e, Event::RoomMessageRemoved { .. })
    })
    .await;
    let (id, moderated, line) = trace(ev);
    let line = line.expect("wiersz śladu");
    assert_eq!((&id, moderated.as_deref()), (&gone, Some("")));
    assert!(line.retracted && line.body.is_empty() && line.nick == "jan" && line.incoming);

    // Strona historii: zdarzenie (treść mogła być już zapisana), potem strona z pustym wierszem.
    let (ewa, mut ewa_rx, _) = enter(&server, "ewa", ROOM).await;
    ewa.send(Command::RequestHistory {
        request: 1,
        jid: ROOM.into(),
        before: None,
    });
    let ev = wait_for(&mut ewa_rx, "ślad ze strony", |e| {
        matches!(e, Event::RoomMessageRemoved { .. })
    })
    .await;
    assert_eq!(trace(ev), (gone.clone(), Some(String::new()), None));
    let ev = wait_for(&mut ewa_rx, "strona", |e| {
        matches!(e, Event::HistoryPage { .. })
    })
    .await;
    let Event::HistoryPage {
        result: Ok((lines, _)),
        ..
    } = ev
    else {
        panic!("{ev:?}")
    };
    let got: Vec<_> = lines
        .iter()
        .map(|l| (l.body.as_str(), l.retracted, l.moderated.as_deref()))
        .collect();
    assert_eq!(got, [("znana", false, None), ("", true, Some(""))]);
}
