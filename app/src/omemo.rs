//! Szyfrowanie OMEMO w programie (kont Jabbera): zapis kluczy konta, rozmowy z włączonym
//! szyfrowaniem i komendy okien (przełącznik w rozmowie, okno „Klucze OMEMO”). Kryptografia
//! i protokół – `hejka-omemo` i sesja `hejka-xmpp`.
//!
//! - Klucze i sesje konta: `omemo/<konto>.json` w danych programu, plik prywatny (`0600`), zapis
//!   atomowy przy każdym [`hejka_xmpp::Event::OmemoState`].
//! - Rozmowy z szyfrowaniem: `omemo/rozmowy.json` (konto → adresy); sesja dostaje listę
//!   ([`Command::SetOmemo`]) po uruchomieniu i po każdej zmianie.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use hejka_core::account::AccountId;
use hejka_xmpp::{Command, OmemoDevice, OmemoTrust};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::net::{Net, lock};
use crate::state::AppState;

/// Najwięcej rozmów z szyfrowaniem na konto.
const MAX_CHATS: usize = 4096;
/// Największy zapis kluczy konta (sesje z wieloma urządzeniami mieszczą się w kilkuset KB).
const MAX_STATE: u64 = 16 * 1024 * 1024;

/// Rozmowy z włączonym szyfrowaniem: konto → adresy bez zasobu.
#[derive(Default, Serialize, Deserialize)]
struct Chats(BTreeMap<u32, BTreeSet<String>>);

#[derive(Default)]
pub struct Omemo {
    chats: Mutex<Option<Chats>>,
    /// Okno „Klucze OMEMO”: konto i rozmówca.
    target: Mutex<Option<(u32, String)>>,
}

fn chats_path(app: &AppHandle) -> std::path::PathBuf {
    app.state::<AppState>()
        .data_path("omemo")
        .join("rozmowy.json")
}

fn state_path(app: &AppHandle, account: AccountId) -> std::path::PathBuf {
    app.state::<AppState>()
        .data_path("omemo")
        .join(format!("{}.json", account.0))
}

/// Zapisane klucze konta (do [`hejka_xmpp::Config::omemo`]); brak albo za duży plik – `None`.
pub(crate) fn load_state(app: &AppHandle, account: AccountId) -> Option<Vec<u8>> {
    let path = state_path(app, account);
    let len = std::fs::metadata(&path).ok()?.len();
    if len > MAX_STATE {
        return None;
    }
    std::fs::read(path).ok()
}

/// Zapis kluczy konta – plik prywatny, atomowo. Błąd – komunikat (klucze zostają w sesji).
pub(crate) fn save_state(app: &AppHandle, account: AccountId, data: &[u8]) {
    let path = state_path(app, account);
    let r = path
        .parent()
        .map(std::fs::create_dir_all)
        .transpose()
        .map_err(|e| e.to_string())
        .and_then(|_| {
            hejka_core::store::write_atomic_private(&path, data).map_err(|e| e.to_string())
        });
    if let Err(e) = r {
        let _ = app.emit(
            "notice",
            tr!("Nie zapisano kluczy OMEMO: {error}", error = e),
        );
    }
}

impl Omemo {
    fn with<T>(&self, app: &AppHandle, f: impl FnOnce(&mut Chats) -> T) -> T {
        let mut g = lock(&self.chats);
        let chats = g.get_or_insert_with(|| {
            std::fs::read(chats_path(app))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default()
        });
        f(chats)
    }

    /// Adresy z szyfrowaniem na koncie.
    pub(crate) fn peers(&self, app: &AppHandle, account: AccountId) -> Vec<String> {
        self.with(app, |c| {
            c.0.get(&account.0)
                .map(|s| s.iter().cloned().collect())
                .unwrap_or_default()
        })
    }

    pub(crate) fn enabled(&self, app: &AppHandle, account: AccountId, jid: &str) -> bool {
        self.with(app, |c| {
            c.0.get(&account.0).is_some_and(|s| s.contains(jid))
        })
    }

    /// Zmiana dla rozmowy; zapis listy (atomowo). `Ok(lista konta)` do wysłania sesji.
    fn set(
        &self,
        app: &AppHandle,
        account: AccountId,
        jid: &str,
        on: bool,
    ) -> Result<Vec<String>, String> {
        self.with(app, |c| {
            let set = c.0.entry(account.0).or_default();
            if on && !set.contains(jid) && set.len() >= MAX_CHATS {
                return Err(tr!("Za dużo rozmów z szyfrowaniem"));
            }
            if on {
                set.insert(jid.to_owned());
            } else {
                set.remove(jid);
            }
            let list = set.iter().cloned().collect();
            c.0.retain(|_, s| !s.is_empty());
            let body = serde_json::to_vec(&*c).map_err(|e| e.to_string())?;
            let path = chats_path(app);
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            hejka_core::store::write_atomic(&path, &body).map_err(|e| e.to_string())?;
            Ok(list)
        })
    }
}

/// Po uruchomieniu sesji konta: lista rozmów z szyfrowaniem.
pub(crate) fn session_started(app: &AppHandle, account: AccountId) {
    let peers = app.state::<Omemo>().peers(app, account);
    if let Some(h) = app.state::<Net>().handle(account) {
        h.send(Command::SetOmemo(peers));
    }
}

/// Urządzenia adresu od sesji – do okien (rozmowa, „Klucze OMEMO”).
pub(crate) fn devices_in(app: &AppHandle, account: AccountId, jid: &str, devices: &[OmemoDevice]) {
    let _ = app.emit(
        "omemo-devices",
        serde_json::json!({ "account": account.0, "jid": jid, "devices": devices }),
    );
}

/// Adres rozmowy z szyfrowaniem: konto Jabbera (nie sieć wtyczki), kontakt bez zasobu, nie pokój.
fn chat_target(app: &AppHandle, account: u32, jid: &str) -> Result<(AccountId, String), String> {
    let jid = crate::net::bare_jid(jid)?;
    if crate::protocols::features_of(app, account).is_some() {
        return Err(tr!("Szyfrowanie OMEMO działa tylko na kontach Jabbera"));
    }
    let account = AccountId(account);
    if app.state::<Net>().model().is_room(account, &jid) {
        return Err(tr!(
            "Szyfrowanie OMEMO działa tylko w rozmowach z kontaktami"
        ));
    }
    Ok((account, jid))
}

/// Czy rozmowa jest szyfrowana.
#[tauri::command]
pub fn omemo_chat_get(app: AppHandle, omemo: State<'_, Omemo>, account: u32, jid: String) -> bool {
    chat_target(&app, account, &jid).is_ok_and(|(a, j)| omemo.enabled(&app, a, &j))
}

/// Włączenie albo wyłączenie szyfrowania rozmowy; włączenie pobiera też urządzenia rozmówcy.
#[tauri::command]
pub fn omemo_chat_set(
    app: AppHandle,
    omemo: State<'_, Omemo>,
    account: u32,
    jid: String,
    on: bool,
) -> Result<(), String> {
    let (account, jid) = chat_target(&app, account, &jid)?;
    let list = omemo.set(&app, account, &jid, on)?;
    if let Some(h) = app.state::<Net>().handle(account) {
        h.send(Command::SetOmemo(list));
        if on {
            h.send(Command::OmemoDevices { jid: jid.clone() });
        }
    }
    let _ = app.emit(
        "omemo-chat",
        serde_json::json!({ "account": account.0, "jid": jid, "on": on }),
    );
    Ok(())
}

/// Prośba o urządzenia adresu (także własnego konta) – odpowiedź zdarzeniem `omemo-devices`.
#[tauri::command]
pub fn omemo_devices(app: AppHandle, account: u32, jid: String) -> Result<(), String> {
    let jid = crate::net::bare_jid(&jid)?;
    if crate::protocols::features_of(&app, account).is_some() {
        return Err(tr!("Szyfrowanie OMEMO działa tylko na kontach Jabbera"));
    }
    let h = app
        .state::<Net>()
        .handle(AccountId(account))
        .ok_or_else(|| tr!("Konto nie jest połączone"))?;
    h.send(Command::OmemoDevices { jid });
    Ok(())
}

/// Okno „Klucze OMEMO” dla rozmowy (otwarte – przełącza się na nową).
#[tauri::command]
pub async fn open_omemo(app: AppHandle, account: u32, jid: String) -> Result<(), String> {
    let (account, jid) = chat_target(&app, account, &jid)?;
    *lock(&app.state::<Omemo>().target) = Some((account.0, jid));
    let win = crate::platform::Win {
        label: "omemo",
        title: &tr!("Klucze OMEMO"),
        url: "omemo.html".into(),
        size: (520.0, 420.0),
        min_size: (400.0, 300.0),
    };
    crate::platform::open(&app, win, true)?;
    let _ = app.emit_to("omemo", "omemo-target", ());
    Ok(())
}

/// Cel okna „Klucze OMEMO”: konto, rozmówca, jego nazwa i własny adres konta.
#[tauri::command]
pub fn omemo_target(app: AppHandle, omemo: State<'_, Omemo>) -> Result<serde_json::Value, String> {
    let (account, jid) = lock(&omemo.target)
        .clone()
        .ok_or_else(|| tr!("Nie wybrano rozmowy"))?;
    let own = app
        .state::<AppState>()
        .account_with_password(AccountId(account))
        .map(|(a, _)| a.jid.to_lowercase())
        .ok_or_else(|| tr!("Nie ma takiego konta"))?;
    let name = app
        .state::<Net>()
        .model()
        .roster
        .get(AccountId(account), &jid)
        .and_then(|c| c.name.clone())
        .unwrap_or_else(|| jid.clone());
    Ok(serde_json::json!({
        "account": account,
        "jid": jid,
        "name": name,
        "own": own,
        "on": omemo.enabled(&app, AccountId(account), &jid),
    }))
}

/// Zaufanie z okna: `verified` | `untrusted` | `undecided`.
pub(crate) fn parse_trust(trust: &str) -> Result<OmemoTrust, String> {
    match trust {
        "verified" => Ok(OmemoTrust::Verified),
        "untrusted" => Ok(OmemoTrust::Untrusted),
        "undecided" => Ok(OmemoTrust::Undecided),
        _ => Err(tr!("Nieznany poziom zaufania")),
    }
}

/// Zaufanie do urządzenia adresu; odpowiedź – nowa lista (`omemo-devices`).
#[tauri::command]
pub fn omemo_trust(
    app: AppHandle,
    account: u32,
    jid: String,
    device: u32,
    trust: String,
) -> Result<(), String> {
    let jid = crate::net::bare_jid(&jid)?;
    let trust = parse_trust(&trust)?;
    if device == 0 || device > i32::MAX as u32 {
        return Err(tr!("Nieprawidłowy numer urządzenia"));
    }
    let h = app
        .state::<Net>()
        .handle(AccountId(account))
        .ok_or_else(|| tr!("Konto nie jest połączone"))?;
    h.send(Command::OmemoTrust { jid, device, trust });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trust_names_from_the_window() {
        assert_eq!(parse_trust("verified"), Ok(OmemoTrust::Verified));
        assert_eq!(parse_trust("untrusted"), Ok(OmemoTrust::Untrusted));
        assert_eq!(parse_trust("undecided"), Ok(OmemoTrust::Undecided));
        assert!(parse_trust("Verified").is_err());
        assert!(parse_trust("").is_err());
    }

    #[test]
    fn chats_file_round_trip() {
        let mut c = Chats::default();
        c.0.entry(3).or_default().insert("ola@x".into());
        let b = serde_json::to_vec(&c).unwrap();
        let back: Chats = serde_json::from_slice(&b).unwrap();
        assert!(back.0[&3].contains("ola@x"));
        // Uszkodzony plik – pusta lista (bez szyfrowania), program działa dalej.
        assert!(serde_json::from_slice::<Chats>(b"[1,2").is_err());
    }
}
