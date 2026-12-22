//! Rejestracja nowego konta Jabber z Ustawień (wzór: kreator kont, „Chcę założyć nowe konto
//! Jabber”): połączenie bez logowania, formularz serwera (z obrazkiem CAPTCHA), po sukcesie –
//! konto dodane do programu. Jedna rejestracja naraz.

use hejka_core::account::{AccountDraft, TlsMode};
use hejka_xmpp::{Registration, RegistrationFailure, RegistrationForm, Security, Server};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::state::AppState;

/// Trwająca rejestracja i dane połączenia nowego konta.
#[derive(Default)]
pub struct Registrations(tauri::async_runtime::Mutex<Option<(Registration, AccountDraft)>>);

/// Wynik wysłania formularza: konto dodane albo niepowodzenie (z nowym formularzem po błędnym
/// obrazku).
#[derive(Debug, Serialize)]
pub struct Outcome {
    account: Option<u32>,
    jid: Option<String>,
    failure: Option<RegistrationFailure>,
}

fn security_of(tls: TlsMode) -> Security {
    match tls {
        TlsMode::StartTls => Security::StartTls,
        TlsMode::Direct => Security::DirectTls,
        TlsMode::None => Security::PlainLocal,
    }
}

/// Serwer połączenia: ręczny adres i port albo wyszukiwanie (SRV).
fn server_of(domain: &str, host: &Option<String>, port: Option<u16>) -> Server {
    match (host, port) {
        (Some(h), p) => Server::Host {
            host: h.clone(),
            port: p.unwrap_or(hejka_xmpp::DEFAULT_PORT),
        },
        (None, Some(p)) => Server::Host {
            host: domain.to_owned(),
            port: p,
        },
        (None, None) => Server::Auto,
    }
}

/// Łączy się z serwerem `server` i pobiera formularz rejestracji. Poprzednia rejestracja
/// (niedokończona) – porzucona.
#[tauri::command]
pub async fn account_register_open(
    app: AppHandle,
    regs: State<'_, Registrations>,
    server: String,
    tls: TlsMode,
    host: Option<String>,
    port: Option<u16>,
) -> Result<RegistrationForm, String> {
    let domain = hejka_core::jid::normalize_domain(server.trim()).map_err(|e| e.to_string())?;
    let host = host.map(|h| h.trim().to_owned()).filter(|h| !h.is_empty());
    if port == Some(0) {
        return Err(tr!("Port musi być liczbą od 1 do 65535"));
    }
    let mut slot = regs.0.lock().await;
    *slot = None;
    let (reg, form) = Registration::open(
        &domain,
        server_of(&domain, &host, port),
        security_of(tls),
        crate::services::network(&app),
    )
    .await?;
    let draft = AccountDraft {
        jid: String::new(),
        resource: String::new(),
        priority: 0,
        host,
        port,
        auto_connect: true,
        tls,
        protocol: None,
    };
    *slot = Some((reg, draft));
    Ok(form)
}

/// Nowy formularz (nowy obrazek) w trwającej rejestracji.
#[tauri::command]
pub async fn account_register_refresh(
    regs: State<'_, Registrations>,
) -> Result<RegistrationForm, String> {
    let mut slot = regs.0.lock().await;
    let (reg, _) = slot
        .as_mut()
        .ok_or_else(|| tr!("Rejestracja została przerwana"))?;
    reg.fetch().await
}

/// Wysyła formularz; po sukcesie dodaje konto (z hasłem z formularza) i – z `connect` – łączy.
#[tauri::command]
pub async fn account_register_submit(
    app: AppHandle,
    regs: State<'_, Registrations>,
    answer: Vec<(String, Vec<String>)>,
    connect: bool,
) -> Result<Outcome, String> {
    crate::services::check_answer(&answer)?;
    let mut slot = regs.0.lock().await;
    let (reg, draft) = slot
        .as_mut()
        .ok_or_else(|| tr!("Rejestracja została przerwana"))?;
    let done = match reg.submit(answer).await {
        Ok(done) => done,
        Err(failure) => {
            return Ok(Outcome {
                account: None,
                jid: None,
                failure: Some(failure),
            });
        }
    };
    let mut draft = draft.clone();
    draft.jid = done.jid.clone();
    draft.auto_connect = connect;
    *slot = None;
    drop(slot);
    let id = app
        .state::<AppState>()
        .add_account(draft, done.password.expose().to_owned())?;
    let _ = app.emit("accounts-changed", ());
    if connect {
        crate::net::connect(&app, hejka_core::account::AccountId(id));
    }
    Ok(Outcome {
        account: Some(id),
        jid: Some(done.jid),
        failure: None,
    })
}

/// Publiczne serwery do wyboru przy zakładaniu konta (stała lista z rdzenia).
#[tauri::command]
pub fn account_register_servers() -> &'static [hejka_core::servers::PublicServer] {
    hejka_core::servers::PUBLIC_SERVERS
}

/// Porzuca trwającą rejestrację (zamyka połączenie).
#[tauri::command]
pub async fn account_register_close(regs: State<'_, Registrations>) -> Result<(), String> {
    *regs.0.lock().await = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_and_security_follow_the_account_fields() {
        assert_eq!(server_of("x.org", &None, None), Server::Auto);
        assert_eq!(
            server_of("x.org", &None, Some(5223)),
            Server::Host {
                host: "x.org".into(),
                port: 5223
            }
        );
        assert_eq!(
            server_of("x.org", &Some("h.x.org".into()), None),
            Server::Host {
                host: "h.x.org".into(),
                port: hejka_xmpp::DEFAULT_PORT
            }
        );
        assert_eq!(security_of(TlsMode::None), Security::PlainLocal);
        assert_eq!(security_of(TlsMode::Direct), Security::DirectTls);
    }
}
