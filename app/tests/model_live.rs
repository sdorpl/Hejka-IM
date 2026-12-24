//! Model aplikacji z prawdziwymi połączeniami do serwera testowego: dwa konta w jednym modelu,
//! lista kontaktów, obecność i wiadomość widoczne tak, jak zobaczy je okno.

use std::time::Duration;

use hejka_app_lib::model::{ConnState, Model, Ui};
use hejka_core::account::{AccountId, Secret};
use hejka_core::contact::Availability;
use hejka_core::roster::ViewOptions;
use hejka_core::settings::Settings;
use hejka_xmpp::testserver::TestServer;
use hejka_xmpp::{Command, Config, Event, Handle, Security, Server, spawn};
use tokio::sync::mpsc::UnboundedReceiver;

const JAN: AccountId = AccountId(1);
const OLA: AccountId = AccountId(2);

fn config(server: &TestServer, local: &str, password: &str) -> Config {
    Config {
        jid: format!("{local}@hejka.test"),
        password: Secret::new(password.into()).unwrap(),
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
    }
}

/// Przepuszcza zdarzenia przez model, aż warunek na modelu będzie spełniony.
async fn pump_until(
    model: &mut Model,
    rx: &mut [(AccountId, &mut UnboundedReceiver<Event>)],
    ui_log: &mut Vec<Ui>,
    what: &str,
    done: impl Fn(&Model) -> bool,
) {
    let fut = async {
        while !done(model) {
            let mut got = false;
            for (account, r) in rx.iter_mut() {
                while let Ok(ev) = r.try_recv() {
                    ui_log.extend(model.apply(*account, ev, 0));
                    got = true;
                }
            }
            if !got {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), fut)
        .await
        .unwrap_or_else(|_| panic!("model nie osiągnął stanu: {what}"));
}

fn connect(server: &TestServer, local: &str, password: &str) -> (Handle, UnboundedReceiver<Event>) {
    let (h, rx) = spawn(config(server, local, password)).unwrap();
    h.send(Command::SetPresence {
        availability: Availability::Available,
        status: "Jestem".into(),
    });
    (h, rx)
}

#[tokio::test]
async fn two_accounts_roster_presence_and_chat() {
    let server = TestServer::start("hejka.test").await.unwrap();
    server.add_user("jan", "tajne");
    server.add_user("ola", "haslo");
    server.add_contact("jan", "ola@hejka.test", Some("Ola"), &["Znajomi"]);
    server.add_contact("ola", "jan@hejka.test", None, &[]);

    let mut model = Model::default();
    let mut ui = Vec::new();
    let (_jan, mut jan_rx) = connect(&server, "jan", "tajne");
    let (ola, mut ola_rx) = connect(&server, "ola", "haslo");
    let mut rx = [(JAN, &mut jan_rx), (OLA, &mut ola_rx)];

    pump_until(
        &mut model,
        &mut rx,
        &mut ui,
        "Ola dostępna na liście Jana",
        |m| m.roster.presence(JAN, "ola@hejka.test").0 == Availability::Available,
    )
    .await;
    assert!(matches!(
        model.conn.get(&JAN),
        Some(ConnState::Online { .. })
    ));
    assert!(matches!(
        model.conn.get(&OLA),
        Some(ConnState::Online { .. })
    ));
    assert_eq!(model.roster.presence(JAN, "ola@hejka.test").1, "Jestem");

    let settings = Settings::default();
    let opts = ViewOptions {
        show_offline: true,
        sort: &settings.sort,
        group_order: &settings.group_order,
        collapsed: &settings.collapsed_groups,
        extra_groups: &settings.extra_groups,
        filter: None,
        ..Default::default()
    };
    let view = model.roster.view(&opts);
    let znajomi = view
        .iter()
        .find(|g| g.name == "Znajomi")
        .expect("grupa Znajomi");
    assert_eq!(znajomi.contacts[0].name, "Ola");
    assert_eq!(znajomi.online, 1);

    ola.send(Command::SendMessage {
        to: "jan@hejka.test".into(),
        body: "Cześć <b>".into(),
        id: None,
    });
    pump_until(&mut model, &mut rx, &mut ui, "wiadomość od Oli", |m| {
        m.chats
            .iter()
            .any(|c| c.account == JAN.0 && c.jid == "ola@hejka.test")
    })
    .await;
    let chat = model.chats.iter().find(|c| c.account == JAN.0).unwrap();
    assert_eq!(chat.unread, 1);
    assert_eq!(chat.lines[0].body, "Cześć <b>");
    assert!(chat.lines[0].incoming);
    assert!(
        ui.iter()
            .any(|u| matches!(u, Ui::ChatLine { open: true, .. }))
    );

    ola.send(Command::Disconnect);
    pump_until(&mut model, &mut rx, &mut ui, "Ola rozłączona", |m| {
        m.conn.get(&OLA) == Some(&ConnState::Offline)
            && m.roster.presence(JAN, "ola@hejka.test").0 == Availability::Unavailable
    })
    .await;
}
