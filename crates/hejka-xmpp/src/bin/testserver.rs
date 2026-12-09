//! Serwer XMPP do testów i pokazów (bez TLS, tylko 127.0.0.1).
//!
//! Użycie: hejka-xmpp-testserver [--port N] [--domain D] [--user nazwa:hasło]... [--contact nazwa:jid[:Grupa]]... [--captcha]
//!        [--room nazwa:Tytuł]...
//! Bez `--user`: konta `jan`/`jan` i `ola`/`ola` (domena `hejka.test`), wzajemnie na listach.
//! Bez `--room`: stały pokój `ogolny@muc.<domena>` („Ogólny”).

use std::net::SocketAddr;

use hejka_xmpp::testserver::TestServer;

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("hejka-xmpp-testserver: {e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let mut port: u16 = 15222;
    let mut domain = "hejka.test".to_owned();
    let mut users: Vec<(String, String)> = Vec::new();
    let mut contacts: Vec<(String, String, Option<String>)> = Vec::new();
    let mut rooms: Vec<(String, String)> = Vec::new();
    let mut captcha = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("brak wartości dla {arg}"));
        match arg.as_str() {
            // Rejestracja konta i w bramce GG z obrazkiem do przepisania (odpowiedź „hejka”).
            "--captcha" => captcha = true,
            "--port" => port = value()?.parse().map_err(|_| "zły port".to_owned())?,
            "--domain" => domain = value()?,
            "--user" => {
                let v = value()?;
                let (u, p) = v.split_once(':').ok_or("--user nazwa:hasło")?;
                users.push((u.to_owned(), p.to_owned()));
            }
            "--contact" => {
                let v = value()?;
                let mut it = v.splitn(3, ':');
                let (Some(u), Some(j)) = (it.next(), it.next()) else {
                    return Err("--contact nazwa:jid[:Grupa]".into());
                };
                contacts.push((u.to_owned(), j.to_owned(), it.next().map(str::to_owned)));
            }
            "--room" => {
                let v = value()?;
                let (n, t) = v.split_once(':').ok_or("--room nazwa:Tytuł")?;
                rooms.push((n.to_owned(), t.to_owned()));
            }
            _ => return Err(format!("nieznana opcja {arg}")),
        }
    }
    if users.is_empty() {
        users = vec![("jan".into(), "jan".into()), ("ola".into(), "ola".into())];
        contacts = vec![
            (
                "jan".into(),
                format!("ola@{domain}"),
                Some("Znajomi".into()),
            ),
            (
                "ola".into(),
                format!("jan@{domain}"),
                Some("Znajomi".into()),
            ),
        ];
    }
    if rooms.is_empty() {
        rooms.push(("ogolny".into(), "Ogólny".into()));
    }
    let server = TestServer::start_on(SocketAddr::from(([127, 0, 0, 1], port)), &domain)
        .await
        .map_err(|e| e.to_string())?;
    for (u, p) in &users {
        server.add_user(u, p);
    }
    for (u, j, g) in &contacts {
        let groups: Vec<&str> = g.iter().map(String::as_str).collect();
        server.add_contact(u, j, None, &groups);
    }
    for (n, t) in &rooms {
        server.add_room(n, t);
    }
    server.require_captcha(captcha);
    println!("Serwer testowy XMPP: {} (domena {domain})", server.addr());
    tokio::signal::ctrl_c().await.map_err(|e| e.to_string())?;
    Ok(())
}
