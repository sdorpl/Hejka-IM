//! Sieci z wtyczek protokołowych (WASM): lista sieci dla okna konta, sprawdzanie konta
//! i uruchamianie sesji konta w wykonawcy wtyczek (`hejka-wasm`). Sesja daje te same
//! zdarzenia co połączenie XMPP, więc reszta programu (`net.rs`) obsługuje ją bez zmian.
//!
//! Wtyczka musi być zainstalowana i włączona, a program nie może być w trybie awaryjnym
//! (`--bez-wtyczek`). Adresy z opisu wtyczki są dozwolone tylko z zatwierdzonym uprawnieniem
//! `network`; serwer wpisany przez użytkownika w koncie – zawsze.

use std::collections::BTreeMap;
use std::sync::Arc;

use hejka_core::account::{Account, AccountDraft, Secret};
use hejka_theme::plugin::{Login, Permission, Protocol};
use hejka_wasm::session::Events;
use hejka_wasm::{Allow, Limits};
use hejka_xmpp::Handle;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::plugins::{Plugins, RunState};

/// Sieć dla okna konta.
#[derive(Debug, Clone, Serialize)]
pub struct ProtocolView {
    /// Identyfikator wtyczki (pole `protocol` konta).
    pub id: String,
    pub name: String,
    pub domain: String,
    pub login: Login,
    /// Wtyczka włączona (konto wyłączonej wtyczki się nie połączy).
    pub enabled: bool,
    /// Ikony stanów sieci: stan → adres `data:` (sprawdzony obrazek z paczki).
    pub icons: BTreeMap<String, String>,
    /// Strony sieci, które program umie otworzyć (`register`, `password`, `account`).
    pub links: Vec<String>,
    /// Sieć ma stan „Niewidoczny” (menu konta).
    pub invisible: bool,
}

/// Sieci zainstalowanych wtyczek protokołowych (okno konta: „Sieć”).
#[tauri::command]
pub fn protocol_list(plugins: State<'_, Plugins>) -> Vec<ProtocolView> {
    plugins
        .protocols()
        .into_iter()
        .map(|(id, enabled, p)| ProtocolView {
            icons: plugins.protocol_icons(&id),
            links: p.links.into_keys().collect(),
            invisible: p.invisible,
            id,
            name: p.name,
            domain: p.domain,
            login: p.login,
            enabled,
        })
        .collect()
}

/// Konto sieci z wtyczki, która ma stan „Niewidoczny” (`protocol.invisible`, API 2).
pub fn has_invisible(app: &AppHandle, account: hejka_core::account::AccountId) -> bool {
    let Some(plugin) = app
        .state::<crate::state::AppState>()
        .account_with_password(account)
        .and_then(|(a, _)| a.protocol)
    else {
        return false;
    };
    app.state::<Plugins>()
        .protocols()
        .into_iter()
        .any(|(id, _, p)| id == plugin && p.invisible)
}

/// Otwiera w przeglądarce stronę sieci z opisu wtyczki (rejestracja, przypomnienie hasła,
/// konto). Adres bierze rdzeń z opisu – okno podaje tylko rodzaj strony.
#[tauri::command]
pub fn protocol_link_open(
    app: AppHandle,
    plugins: State<'_, Plugins>,
    id: String,
    kind: String,
) -> Result<(), String> {
    let url = link_of(&plugins.protocols(), &id, &kind)?;
    crate::services::open_url(app, url)
}

/// Adres strony `kind` sieci wtyczki `id`.
fn link_of(protocols: &[(String, bool, Protocol)], id: &str, kind: &str) -> Result<String, String> {
    let (_, _, p) = protocols
        .iter()
        .find(|(pid, _, _)| pid == id)
        .ok_or("Nie ma zainstalowanej wtyczki tej sieci")?;
    p.links
        .get(kind)
        .cloned()
        .ok_or_else(|| format!("Sieć {} nie podaje tej strony", p.name))
}

/// Szkic konta z okna: dla sieci z wtyczki pole `jid` to identyfikator w tej sieci
/// (np. numer GG) – sprawdzany według opisu wtyczki i zamieniany na `numer@domena`.
pub fn prepare_draft(app: &AppHandle, mut draft: AccountDraft) -> Result<AccountDraft, String> {
    let Some(id) = draft.protocol.clone().filter(|p| !p.is_empty()) else {
        draft.protocol = None;
        return Ok(draft);
    };
    let proto = app
        .state::<Plugins>()
        .protocols()
        .into_iter()
        .find(|(pid, _, _)| *pid == id)
        .map(|(_, _, p)| p)
        .ok_or("Nie ma zainstalowanej wtyczki tej sieci")?;
    let raw = draft.jid.trim();
    let login = match raw.rsplit_once('@') {
        Some((l, d)) if d.eq_ignore_ascii_case(&proto.domain) => l,
        Some(_) => return Err(format!("{}: podaj sam identyfikator", proto.login.label)),
        None => raw,
    };
    draft.jid = format!("{}@{}", proto.check_login(login)?, proto.domain);
    if draft.host.as_deref().is_some_and(|h| !h.trim().is_empty()) && draft.port.is_none() {
        return Err("Podaj port serwera".into());
    }
    Ok(draft)
}

/// Uruchamia sesję konta sieci z wtyczki. Błąd – tekst dla użytkownika.
pub fn spawn(app: &AppHandle, acc: &Account, password: Secret) -> Result<(Handle, Events), String> {
    let id = acc
        .protocol
        .clone()
        .ok_or("To konto nie jest kontem sieci z wtyczki")?;
    let plugins = app.state::<Plugins>();
    let start = plugins.protocol_start(&id)?;
    let Protocol {
        name,
        domain,
        network,
        login: login_field,
        directory,
        ..
    } = start.protocol;
    let login = acc
        .jid
        .strip_suffix(&format!("@{domain}"))
        .ok_or_else(|| format!("Adres konta nie należy do sieci {name}"))?
        .to_owned();
    let allow = if start.granted.contains(&Permission::Network) {
        network
            .iter()
            .map(|t| Allow {
                host: t.host.clone(),
                port: t.port,
                plain: t.plain,
            })
            .collect()
    } else {
        Vec::new()
    };
    let host: Arc<dyn hejka_wasm::PluginHost> = Arc::new(crate::plugins::ProtocolHost {
        app: app.clone(),
        id: id.clone(),
        granted: start.granted.clone(),
    });
    let cfg = hejka_wasm::Config {
        plugin: id.clone(),
        name: name.clone(),
        version: start.version,
        module: Arc::new(start.module),
        domain,
        login,
        password,
        server: acc
            .host
            .clone()
            .map(|h| (h, acc.port.unwrap_or(0)))
            .filter(|(_, port)| *port != 0),
        allow,
        network: crate::services::network(app),
        settings: serde_json::Value::Object(start.settings),
        limits: Limits::default(),
        api: u64::from(start.api),
        http: start.http,
        http_plain: start.http_plain,
        directory: directory.then_some(login_field.label),
        host: Some(host),
    };
    let rt = tauri::async_runtime::handle();
    let _enter = rt.inner().enter();
    match hejka_wasm::session::spawn(cfg) {
        Ok(x) => {
            plugins.set_runtime(&id, RunState::Running, "");
            Ok(x)
        }
        Err(e) => {
            plugins.set_runtime(&id, RunState::Error, &e.to_string());
            Err(format!("Wtyczka „{name}”: {e}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gg() -> (String, bool, Protocol) {
        let p = Protocol {
            name: "GG".into(),
            domain: "gg".into(),
            login: Login {
                label: "Numer GG".into(),
                digits: true,
                max: 10,
            },
            network: Vec::new(),
            icons: BTreeMap::new(),
            links: BTreeMap::from([("register".into(), "https://login.gg.pl/register/".into())]),
            invisible: true,
            directory: false,
        };
        ("gg".into(), true, p)
    }

    /// Okno podaje rodzaj strony, adres bierze rdzeń z opisu wtyczki – innego nie otworzy.
    #[test]
    fn links_come_only_from_the_plugin() {
        let list = [gg()];
        assert_eq!(
            link_of(&list, "gg", "register").unwrap(),
            "https://login.gg.pl/register/"
        );
        assert!(link_of(&list, "gg", "password").is_err());
        assert!(link_of(&list, "gg", "https://zly.example/").is_err());
        assert!(link_of(&list, "inna", "register").is_err());
    }
}
