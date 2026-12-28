//! Powiadomienia push na Androidzie (etap 8b B): UnifiedPush i XEP-0357.
//!
//! Dystrybutor UnifiedPush w telefonie (np. ntfy) daje programowi adres `https://…` (`endpoint`).
//! Program przekazuje go serwerowi każdego konta Jabbera razem z bramką z ustawień
//! (Ustawienia → Ogólne → „Działanie w tle”, `network.push_gateway`) – serwer, gdy nie ma połączenia
//! z programem, publikuje powiadomienie do bramki, a ta wywołuje adres UnifiedPush. Dystrybutor budzi
//! program, a rdzeń od razu sprawdza połączenia ([`wake`]) – sesja wznawia się i wiadomości
//! przychodzą zwykłą drogą.
//!
//! Tryb konta wybiera się sam: push, gdy serwer przyjął włączenie (stan w modelu, `Event::Push`),
//! inaczej stałe połączenie w usłudze pierwszoplanowej (`platform::background_text` pomija konta
//! z push). Na komputerach adresu UnifiedPush nie ma – nic się nie zmienia.

use std::sync::Mutex;

use hejka_core::account::AccountId;
use hejka_xmpp::{Command, PushState, PushTarget};
use tauri::{AppHandle, Manager};

use crate::net::{Net, lock};
use crate::state::AppState;

/// Stan UnifiedPush z systemu.
#[derive(Default)]
pub struct Push {
    /// Adres UnifiedPush tej instalacji (od dystrybutora), sprawdzony.
    endpoint: Mutex<Option<String>>,
    /// Telefon ma dystrybutor UnifiedPush (`None` – jeszcze nie wiadomo).
    distributor: Mutex<Option<bool>>,
}

/// Wiadomość z systemu (Kotlin `HejkaPushService`) – obca: limit długości, sprawdzony adres.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(serde::Deserialize, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FromSystem {
    /// Nowy adres (albo jego utrata – `None`); `distributor` – czy telefon ma dystrybutor.
    Endpoint {
        endpoint: Option<String>,
        distributor: bool,
    },
    /// Powiadomienie od bramki – sprawdzić połączenia.
    Wake,
    /// Sieć telefonu pojawiła się albo zmieniła (`true`), albo jej nie ma.
    Network { online: bool },
}

/// Najdłuższa wiadomość z systemu.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub const MAX_SYSTEM_MESSAGE: usize = 4096;

/// Rozbiór wiadomości z systemu: zły JSON, za długi albo adres nie-`https` – `None`.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn parse(json: &str) -> Option<FromSystem> {
    if json.len() > MAX_SYSTEM_MESSAGE {
        return None;
    }
    let mut msg: FromSystem = serde_json::from_str(json).ok()?;
    if let FromSystem::Endpoint { endpoint, .. } = &mut msg
        && let Some(e) = endpoint
    {
        let url = hejka_xmpp::http::Url::parse(e).ok()?;
        if !url.https {
            return None;
        }
    }
    Some(msg)
}

/// Bramka i adres dla konta `jid`; `None` – push wyłączony (brak bramki albo adresu).
pub fn target_for(gateway: &str, endpoint: Option<&str>, jid: &str) -> Option<PushTarget> {
    let endpoint = endpoint?;
    if gateway.is_empty() {
        return None;
    }
    Some(PushTarget {
        service: gateway.to_owned(),
        node: hejka_xmpp::push_node(endpoint, jid),
        endpoint: endpoint.to_owned(),
    })
}

fn target(app: &AppHandle, jid: &str) -> Option<PushTarget> {
    let gateway = app.state::<AppState>().settings().network.push_gateway;
    let push = app.state::<Push>();
    let endpoint = lock(&push.endpoint).clone();
    target_for(&gateway, endpoint.as_deref(), jid)
}

/// Konta Jabbera (bez sieci wtyczek) z adresem.
fn xmpp_accounts(app: &AppHandle) -> Vec<(AccountId, String)> {
    app.state::<AppState>()
        .accounts()
        .into_iter()
        .filter(|a| a.protocol.is_none())
        .map(|a| (AccountId(a.id), a.jid))
        .collect()
}

/// Nowe połączenie konta: bramka z bieżących ustawień (po zalogowaniu sesja włącza ją sama).
pub fn on_connect(app: &AppHandle, account: AccountId, jid: &str) {
    let t = target(app, jid);
    if t.is_none() {
        return;
    }
    if let Some(h) = app.state::<Net>().handle(account) {
        h.send(Command::SetPush(t));
    }
}

/// Po zmianie bramki albo adresu: włączenie albo wyłączenie push na wszystkich kontach Jabbera
/// i zapis/wyrejestrowanie w dystrybutorze.
pub fn apply(app: &AppHandle) {
    let net = app.state::<Net>();
    for (account, jid) in xmpp_accounts(app) {
        let t = target(app, &jid);
        if t.is_none() {
            net.model().push.remove(&account);
        }
        if let Some(h) = net.handle(account) {
            h.send(Command::SetPush(t));
        }
    }
    let wanted = !app
        .state::<AppState>()
        .settings()
        .network
        .push_gateway
        .is_empty();
    crate::platform::set_push(app, wanted);
    crate::net::accounts_changed(app);
}

/// Start programu: rejestracja w dystrybutorze UnifiedPush, gdy w ustawieniach jest bramka.
pub fn init(app: &AppHandle) {
    crate::platform::push_attach(app);
    let wanted = !app
        .state::<AppState>()
        .settings()
        .network
        .push_gateway
        .is_empty();
    crate::platform::set_push(app, wanted);
}

/// Wiadomość z systemu (kanał pluginu Androida).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn from_system(app: &AppHandle, msg: FromSystem) {
    match msg {
        FromSystem::Endpoint {
            endpoint,
            distributor,
        } => {
            let push = app.state::<Push>();
            *lock(&push.distributor) = Some(distributor);
            let changed = {
                let mut e = lock(&push.endpoint);
                let changed = *e != endpoint;
                *e = endpoint;
                changed
            };
            if changed {
                apply(app);
            } else {
                crate::net::accounts_changed(app);
            }
        }
        FromSystem::Wake => wake(app),
        FromSystem::Network { online } => crate::platform::network_changed(app, online),
    }
}

/// Obudzenie przez bramkę: ping kont z push – zerwane łącze wychodzi od razu i sesja się wznawia.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn wake(app: &AppHandle) {
    let net = app.state::<Net>();
    let accounts: Vec<AccountId> = net
        .model()
        .push
        .iter()
        .filter(|(_, s)| **s == PushState::Enabled)
        .map(|(a, _)| *a)
        .collect();
    for a in accounts {
        match net.handle(a) {
            Some(h) => {
                h.send(Command::Ping);
            }
            None => crate::net::connect(app, a),
        }
    }
}

/// Stan dla strony „Działanie w tle”.
#[derive(serde::Serialize)]
pub struct Status {
    gateway: String,
    /// `None` – jeszcze nie wiadomo (system nie odpowiedział), poza Androidem zawsze `None`.
    distributor: Option<bool>,
    endpoint: bool,
    /// Tryb każdego konta Jabbera: `push`, `service` (stałe połączenie) i powód.
    accounts: Vec<AccountMode>,
}

#[derive(serde::Serialize)]
pub struct AccountMode {
    jid: String,
    push: bool,
    reason: String,
}

pub fn status(app: &AppHandle) -> Status {
    let gateway = app.state::<AppState>().settings().network.push_gateway;
    let push = app.state::<Push>();
    let distributor = *lock(&push.distributor);
    let endpoint = lock(&push.endpoint).is_some();
    let list = xmpp_accounts(app);
    let net = app.state::<Net>();
    let model = net.model();
    let accounts = list
        .into_iter()
        .map(|(a, jid)| {
            let (push, reason) = mode_reason(
                &gateway,
                distributor,
                endpoint,
                model.push.get(&a),
                model.conn.contains_key(&a),
            );
            AccountMode { jid, push, reason }
        })
        .collect();
    Status {
        gateway,
        distributor,
        endpoint,
        accounts,
    }
}

/// Tryb konta i powód (dla użytkownika).
pub fn mode_reason(
    gateway: &str,
    distributor: Option<bool>,
    endpoint: bool,
    state: Option<&PushState>,
    connected: bool,
) -> (bool, String) {
    let service = |why: &str| (false, tr!("stałe połączenie – {reason}", reason = why));
    if gateway.is_empty() {
        return service(&tr!("nie podano bramki powiadomień"));
    }
    if distributor == Some(false) {
        return service(&tr!(
            "w telefonie nie ma dystrybutora UnifiedPush (np. ntfy)"
        ));
    }
    if !endpoint {
        return service(&tr!("czekanie na adres od dystrybutora UnifiedPush"));
    }
    match state {
        Some(PushState::Enabled) => (true, "powiadomienia push (UnifiedPush)".into()),
        Some(PushState::Unsupported(why)) => service(why),
        _ if !connected => service(&tr!("konto nie jest połączone")),
        _ => service(&tr!("czekanie na odpowiedź serwera")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_messages_are_checked() {
        assert_eq!(
            parse(
                r#"{"kind":"endpoint","endpoint":"https://ntfy.sh/upAB?up=1","distributor":true}"#
            ),
            Some(FromSystem::Endpoint {
                endpoint: Some("https://ntfy.sh/upAB?up=1".into()),
                distributor: true
            })
        );
        assert_eq!(
            parse(r#"{"kind":"endpoint","endpoint":null,"distributor":false}"#),
            Some(FromSystem::Endpoint {
                endpoint: None,
                distributor: false
            })
        );
        assert_eq!(parse(r#"{"kind":"wake"}"#), Some(FromSystem::Wake));
        assert_eq!(
            parse(r#"{"kind":"network","online":false}"#),
            Some(FromSystem::Network { online: false })
        );
        assert!(parse(r#"{"kind":"network","online":"tak"}"#).is_none());
        assert!(parse(r#"{"kind":"network"}"#).is_none());
        assert!(
            parse(r#"{"kind":"endpoint","endpoint":"http://x.pl/a","distributor":true}"#).is_none()
        );
        assert!(
            parse(r#"{"kind":"endpoint","endpoint":"file:///etc","distributor":true}"#).is_none()
        );
        assert!(parse(r#"{"kind":"inny"}"#).is_none());
        assert!(parse(&format!(r#"{{"kind":"wake","x":"{}"}}"#, "a".repeat(5000))).is_none());
    }

    #[test]
    fn target_needs_gateway_and_endpoint() {
        assert!(target_for("", Some("https://u.pl/x"), "jan@x.pl").is_none());
        assert!(target_for("push.x.pl", None, "jan@x.pl").is_none());
        let t = target_for("push.x.pl", Some("https://u.pl/x"), "jan@x.pl").unwrap();
        assert_eq!(t.service, "push.x.pl");
        assert_eq!(t.node.len(), 32);
        assert!(t.validate(false).is_ok());
    }

    #[test]
    fn account_mode_follows_state() {
        let on = PushState::Enabled;
        assert!(!mode_reason("", Some(true), true, Some(&on), true).0);
        assert!(!mode_reason("p.x.pl", Some(false), true, Some(&on), true).0);
        assert!(!mode_reason("p.x.pl", Some(true), false, Some(&on), true).0);
        assert!(mode_reason("p.x.pl", Some(true), true, Some(&on), true).0);
        let no = PushState::Unsupported("Serwer konta nie obsługuje".into());
        let (push, why) = mode_reason("p.x.pl", Some(true), true, Some(&no), true);
        assert!(!push && why.contains("nie obsługuje"));
    }
}
