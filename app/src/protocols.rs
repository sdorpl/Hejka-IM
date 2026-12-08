//! Sieci z wtyczek protokołowych (WASM): lista sieci dla okna konta, sprawdzanie konta
//! i uruchamianie sesji konta w wykonawcy wtyczek (`hejka-wasm`). Sesja daje te same
//! zdarzenia co połączenie XMPP, więc reszta programu (`net.rs`) obsługuje ją bez zmian.
//!
//! Wtyczka musi być zainstalowana i włączona, a program nie może być w trybie awaryjnym
//! (`--bez-wtyczek`). Adresy z opisu wtyczki są dozwolone tylko z zatwierdzonym uprawnieniem
//! `network`; serwer wpisany przez użytkownika w koncie – zawsze.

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
}

/// Sieci zainstalowanych wtyczek protokołowych (okno konta: „Sieć”).
#[tauri::command]
pub fn protocol_list(plugins: State<'_, Plugins>) -> Vec<ProtocolView> {
    plugins
        .protocols()
        .into_iter()
        .map(|(id, enabled, p)| ProtocolView {
            id,
            name: p.name,
            domain: p.domain,
            login: p.login,
            enabled,
        })
        .collect()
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
