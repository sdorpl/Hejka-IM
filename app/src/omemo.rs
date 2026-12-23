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

/// Wybór szyfrowania w rozmowach: konto → adresy bez zasobu. Starszy zapis to sama mapa `on`.
#[derive(Default, Serialize, Deserialize)]
struct Chats {
    #[serde(default)]
    on: BTreeMap<u32, BTreeSet<String>>,
    /// Szyfrowanie wyłączone przez użytkownika – opcja „Włączaj szyfrowanie samo” tych rozmów nie rusza.
    #[serde(default)]
    off: BTreeMap<u32, BTreeSet<String>>,
}

impl Chats {
    fn parse(data: &[u8]) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_slice(data).ok()?;
        if v.get("on").is_some() || v.get("off").is_some() {
            return serde_json::from_value(v).ok();
        }
        Some(Self {
            on: serde_json::from_value(v).ok()?,
            off: BTreeMap::new(),
        })
    }

    fn has(map: &BTreeMap<u32, BTreeSet<String>>, account: u32, jid: &str) -> bool {
        map.get(&account).is_some_and(|s| s.contains(jid))
    }

    /// Użytkownik (albo opcja) już wybrał dla tej rozmowy.
    fn decided(&self, account: u32, jid: &str) -> bool {
        Self::has(&self.on, account, jid) || Self::has(&self.off, account, jid)
    }

    /// Nowy wybór; `false` – za dużo rozmów.
    fn set(&mut self, account: u32, jid: &str, on: bool) -> bool {
        let (to, from) = if on {
            (&mut self.on, &mut self.off)
        } else {
            (&mut self.off, &mut self.on)
        };
        let set = to.entry(account).or_default();
        if !set.contains(jid) && set.len() >= MAX_CHATS {
            // Pełna lista wyłączonych: wyłączenie i tak musi się udać, wypada pierwszy wpis.
            if on {
                return false;
            }
            set.pop_first();
        }
        set.insert(jid.to_owned());
        if let Some(s) = from.get_mut(&account) {
            s.remove(jid);
        }
        self.on.retain(|_, s| !s.is_empty());
        self.off.retain(|_, s| !s.is_empty());
        true
    }
}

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
                .and_then(|b| Chats::parse(&b))
                .unwrap_or_default()
        });
        f(chats)
    }

    /// Adresy z szyfrowaniem na koncie.
    pub(crate) fn peers(&self, app: &AppHandle, account: AccountId) -> Vec<String> {
        self.with(app, |c| {
            c.on.get(&account.0)
                .map(|s| s.iter().cloned().collect())
                .unwrap_or_default()
        })
    }

    pub(crate) fn enabled(&self, app: &AppHandle, account: AccountId, jid: &str) -> bool {
        self.with(app, |c| Chats::has(&c.on, account.0, jid))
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
            if !c.set(account.0, jid, on) {
                return Err(tr!("Za dużo rozmów z szyfrowaniem"));
            }
            write_chats(app, c)?;
            Ok(c.on
                .get(&account.0)
                .map(|s| s.iter().cloned().collect())
                .unwrap_or_default())
        })
    }
}

fn write_chats(app: &AppHandle, chats: &Chats) -> Result<(), String> {
    let body = serde_json::to_vec(chats).map_err(|e| e.to_string())?;
    let path = chats_path(app);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    hejka_core::store::write_atomic(&path, &body).map_err(|e| e.to_string())
}

/// Usunięte konto: klucze prywatne i wybór rozmów znikają z dysku. Numer konta może dostać następne konto,
/// a ono nie może przejąć cudzej tożsamości OMEMO.
pub(crate) fn remove_account(app: &AppHandle, account: AccountId) {
    let path = state_path(app, account);
    if path.exists()
        && let Err(e) = std::fs::remove_file(&path)
    {
        let _ = app.emit(
            "notice",
            tr!("Nie usunięto kluczy OMEMO konta: {error}", error = e),
        );
    }
    app.state::<Omemo>().with(app, |c| {
        let had = c.on.remove(&account.0).is_some() | c.off.remove(&account.0).is_some();
        if had && let Err(e) = write_chats(app, c) {
            eprintln!("Hejka IM: lista rozmów OMEMO: {e}");
        }
    });
}

/// Opcja „Włączaj szyfrowanie samo”: rozmowa bez wyboru użytkownika.
fn auto_wanted(app: &AppHandle, account: AccountId, jid: &str) -> bool {
    app.state::<AppState>().chat_settings().omemo_default
        && !app
            .state::<Omemo>()
            .with(app, |c| c.decided(account.0, jid))
}

/// Po uruchomieniu sesji konta: lista rozmów z szyfrowaniem.
pub(crate) fn session_started(app: &AppHandle, account: AccountId) {
    let peers = app.state::<Omemo>().peers(app, account);
    if let Some(h) = app.state::<Net>().handle(account) {
        h.send(Command::SetOmemo(peers));
    }
}

/// Urządzenia adresu od sesji – do okien (rozmowa, „Klucze OMEMO”). Rozmówca z działającym urządzeniem
/// w rozmowie bez wyboru – szyfrowanie włącza się samo (gdy użytkownik tak ustawił).
pub(crate) fn devices_in(app: &AppHandle, account: AccountId, jid: &str, devices: &[OmemoDevice]) {
    let usable = devices
        .iter()
        .any(|d| !d.own && d.active && d.trusted && !d.fingerprint.is_empty());
    let own = app
        .state::<AppState>()
        .account_with_password(account)
        .is_some_and(|(a, _)| a.jid.eq_ignore_ascii_case(jid));
    let room = app.state::<Net>().model().is_room(account, jid);
    if usable && !own && !room && auto_wanted(app, account, jid) {
        let _ = switch(app, account, jid, true);
    }
    let _ = app.emit(
        "omemo-devices",
        serde_json::json!({ "account": account.0, "jid": jid, "devices": devices }),
    );
}

/// Adres rozmowy z szyfrowaniem: konto Jabbera (nie sieć wtyczki), kontakt bez zasobu albo pokój.
fn chat_target(app: &AppHandle, account: u32, jid: &str) -> Result<(AccountId, String), String> {
    let jid = crate::net::bare_jid(jid)?;
    if crate::protocols::features_of(app, account).is_some() {
        return Err(tr!("Szyfrowanie OMEMO działa tylko na kontach Jabbera"));
    }
    Ok((AccountId(account), jid))
}

/// Czy rozmowa jest szyfrowana.
#[tauri::command]
pub fn omemo_chat_get(app: AppHandle, omemo: State<'_, Omemo>, account: u32, jid: String) -> bool {
    let Ok((account, jid)) = chat_target(&app, account, &jid) else {
        return false;
    };
    let on = omemo.enabled(&app, account, &jid);
    // Rozmowa bez wyboru: pytanie o urządzenia rozmówcy, dalej [`devices_in`].
    if !on
        && !app.state::<Net>().model().is_room(account, &jid)
        && auto_wanted(&app, account, &jid)
        && let Some(h) = app.state::<Net>().handle(account)
    {
        h.send(Command::OmemoDevices { jid });
    }
    on
}

/// Włączenie albo wyłączenie szyfrowania rozmowy; włączenie pobiera też urządzenia rozmówcy.
#[tauri::command]
pub fn omemo_chat_set(app: AppHandle, account: u32, jid: String, on: bool) -> Result<(), String> {
    let (account, jid) = chat_target(&app, account, &jid)?;
    // Wyłączyć można zawsze, włączyć – tylko tam, gdzie wiadomo, kto czyta.
    if on {
        let net = app.state::<Net>();
        let m = net.model();
        if m.is_room(account, &jid) && !m.room_features(account, &jid).is_some_and(|f| f.0) {
            return Err(tr!(
                "Szyfrowanie OMEMO działa tylko w pokojach nieanonimowych i tylko dla członków (ustawia to właściciel pokoju)"
            ));
        }
    }
    switch(&app, account, &jid, on)?;
    if on && let Some(h) = app.state::<Net>().handle(account) {
        h.send(Command::OmemoDevices { jid });
    }
    Ok(())
}

/// Zmiana wyboru: zapis, lista do sesji, zdarzenie do okien.
fn switch(app: &AppHandle, account: AccountId, jid: &str, on: bool) -> Result<(), String> {
    let list = app.state::<Omemo>().set(app, account, jid, on)?;
    if let Some(h) = app.state::<Net>().handle(account) {
        h.send(Command::SetOmemo(list));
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
    let room = app.state::<Net>().model().is_room(AccountId(account), &jid);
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
        "room": room,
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
        assert!(!c.decided(3, "ola@x"));
        assert!(c.set(3, "ola@x", true) && c.set(3, "ewa@x", true));
        assert!(c.set(3, "ewa@x", false));
        let b = serde_json::to_vec(&c).unwrap();
        let back = Chats::parse(&b).unwrap();
        assert!(back.on[&3].contains("ola@x") && !back.on[&3].contains("ewa@x"));
        // Wyłączone przez użytkownika to też wybór – opcja domyślna go nie zmieni.
        assert!(back.decided(3, "ewa@x") && !back.decided(4, "ola@x"));
        // Starszy zapis: sama mapa rozmów z szyfrowaniem.
        let old = Chats::parse(br#"{"3":["ola@x"]}"#).unwrap();
        assert!(old.on[&3].contains("ola@x") && old.off.is_empty());
        // Uszkodzony plik – pusta lista (bez szyfrowania), program działa dalej.
        assert!(Chats::parse(b"[1,2").is_none());
    }
}
