//! Okna konta wtyczki (API 3, sekcja `account` opisu, od programu 0.9.30): wtyczka sieci pokazuje własne okno
//! zamiast okien programu – dodanie, rejestracja, edycja, zmiana hasła i usunięcie konta.
//!
//! Program wysyła `account-window` do połączonej sesji konta albo – gdy konta jeszcze nie ma lub nie jest
//! połączone – do **sesji konfiguracji** ([`Config::setup`]): moduł dostaje `start` i `account-window` zamiast
//! `connect`, a akcje są ograniczone do [`setup_allows`] (bez rozmów, kontaktów i konferencji). Okno to zwykły
//! widok o identyfikatorze [`VIEW`]. Wynik zapisuje akcja `account-save`, konto usuwa `account-delete` – obie
//! tylko po przycisku klikniętym w tym widoku, raz na kliknięcie.

use std::time::Duration;

use hejka_core::account::Secret;
use serde_json::{Value, json};
use tokio::time::Instant;

use super::{NETWORK_PASSWORD_GRANT, Session, check_network_password};

/// Rodzaje okien konta (`account.windows` opisu wtyczki, pole `window` zdarzenia).
pub const WINDOWS: &[&str] = &["add", "register", "edit", "password", "remove"];
/// Widok, który jest oknem konta.
pub const VIEW: &str = "account";
/// Tyle czasu ma wtyczka na pokazanie okna; potem program proponuje własne.
pub const SHOW_WAIT: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 10 });
/// Najdłuższy login i host w `account-save` (bajty; reguły sieci sprawdza program).
const MAX_LOGIN: usize = 256;
const MAX_HOST: usize = 253;

/// Dane konta z akcji `account-save`; `None` – bez zmian (nowe konto – wartość domyślna).
#[derive(Clone, Default, PartialEq)]
pub struct AccountSave {
    pub login: Option<String>,
    pub password: Option<Secret>,
    /// `Some(None)` – serwer domyślny sieci.
    pub server: Option<Option<(String, u16)>>,
    pub auto_connect: Option<bool>,
    /// Połączyć po zapisie (zamknięciu okna); `None` – nowe konto jak `auto_connect`, istniejące – bez zmian.
    pub connect: Option<bool>,
}

impl AccountSave {
    fn parse(args: &Value) -> Result<Self, String> {
        let given = |k: &str| args.get(k).filter(|v| !v.is_null());
        let text = |k: &str, max: usize| match given(k) {
            None => Ok(None),
            Some(v) => v
                .as_str()
                .map(str::trim)
                .filter(|t| !t.is_empty() && t.len() <= max && !t.chars().any(char::is_control))
                .map(|t| Some(t.to_owned()))
                .ok_or(format!("zły „{k}”")),
        };
        let flag = |k: &str| match given(k) {
            None => Ok(None),
            Some(v) => v.as_bool().map(Some).ok_or(format!("„{k}” – tak albo nie")),
        };
        let password = match given("password") {
            None => None,
            Some(p) => {
                let p = p.as_str().ok_or("„password” musi być tekstem")?;
                check_network_password(p)?;
                Some(Secret::new(p.to_owned()).map_err(|e| e.to_string())?)
            }
        };
        // `server: null` podany wprost – domyślny serwer sieci; brak pola – bez zmian.
        let server = match args.get("server") {
            None => None,
            Some(Value::Null) => Some(None),
            Some(s) => {
                let host = s.get("host").and_then(Value::as_str).map(str::trim);
                let port = s
                    .get("port")
                    .and_then(Value::as_u64)
                    .and_then(|p| u16::try_from(p).ok());
                match (host, port) {
                    (Some(h), Some(p)) if !h.is_empty() && h.len() <= MAX_HOST && p != 0 => {
                        Some(Some((h.to_owned(), p)))
                    }
                    _ => return Err("zły „server” (host i port 1–65535)".into()),
                }
            }
        };
        Ok(Self {
            login: text("login", MAX_LOGIN)?,
            password,
            server,
            auto_connect: flag("auto_connect")?,
            connect: flag("connect")?,
        })
    }
}

/// Otwarte okno konta sesji.
pub(super) struct AccountWindow {
    /// Okno dotyczy istniejącego konta.
    existing: bool,
    /// Termin na pokazanie okna; `None` – wtyczka już je pokazała.
    due: Option<Instant>,
    /// Ostatni niewykorzystany przycisk użytkownika w oknie.
    click: Option<Instant>,
}

/// Akcje dozwolone w sesji konfiguracji: sieć, zegary, dane wtyczki i okna – nic, co dotyczy rozmów i kontaktów.
fn setup_allows(name: &str) -> bool {
    [
        "socket-",
        "timer-",
        "http-",
        "ws-",
        "udp-",
        "tcp-",
        "keypair-",
        "storage-",
        "store-",
        "view-",
        "dialog",
        "account-save",
        "account-delete",
    ]
    .iter()
    .any(|p| name.starts_with(p))
        || ["open-url", "log", "error", "random-get"].contains(&name)
}

impl Session {
    /// Sesja konfiguracji odrzuca akcje spoza listy.
    pub(super) fn setup_check(&self, name: &str) -> Result<(), String> {
        if self.cfg.setup.is_none() || setup_allows(name) {
            Ok(())
        } else {
            Err("akcja niedostępna w oknie konta (konto nie jest połączone)".into())
        }
    }

    /// Program prosi o okno konta (`{ window, account }`): czekający widok od razu, wtyczka ma [`SHOW_WAIT`]
    /// na swój. `None` – złe dane albo okno już jest.
    pub(super) fn account_window(&mut self, data: &Value) -> Option<Value> {
        let window = data["window"].as_str().filter(|w| WINDOWS.contains(w))?;
        if !self.v3() || self.account_window.is_some() {
            return None;
        }
        // Widok wtyczki o tej samej nazwie, otwarty wcześniej, nie jest oknem konta.
        let _ = self.view_action("view-close", &json!({ "view": VIEW }));
        self.account_window = Some(AccountWindow {
            existing: data["account"].is_object(),
            due: Some(Instant::now() + SHOW_WAIT),
            click: None,
        });
        let size = json!({ "mode": "own", "width": 480, "height": 560 });
        self.view_placeholder(VIEW, &self.cfg.name.clone(), &size);
        Some(self.event(
            "account-window",
            json!({ "window": window, "view": VIEW, "account": data["account"] }),
        ))
    }

    pub(super) fn account_due(&self) -> Option<Instant> {
        self.account_window.as_ref()?.due
    }

    pub(super) fn account_chores(&mut self, now: Instant) {
        if self.account_due().is_some_and(|at| at <= now) {
            self.account_window_end(Some(hejka_core::tr!("wtyczka nie pokazała swojego okna")));
        }
    }

    /// Wtyczka pokazała albo zamknęła widok okna konta.
    pub(super) fn account_view_changed(&mut self, name: &str, args: &Value) {
        if args.get("view").and_then(Value::as_str) != Some(VIEW) {
            return;
        }
        match name {
            "view-close" => self.account_window_end(None),
            _ => {
                if let Some(w) = &mut self.account_window {
                    w.due = None;
                }
            }
        }
    }

    /// Przycisk użytkownika w oknie konta – zgoda na jeden zapis albo usunięcie. Powrót i odświeżenie to nie zgoda.
    pub(super) fn account_click(&mut self, ev: &Value) {
        let button = ev["action"]
            .as_str()
            .is_some_and(|a| !["back", "refresh"].contains(&a))
            && ev.get("item").is_none();
        if ev["view"] == VIEW
            && button
            && let Some(w) = self.account_window.as_mut().filter(|w| w.due.is_none())
        {
            w.click = Some(Instant::now());
        }
    }

    /// Koniec okna konta (zamknięte, koniec sesji albo `failed` – powód, dla którego wtyczka go nie pokazała).
    /// Sesja konfiguracji kończy się razem z nim.
    pub(super) fn account_window_end(&mut self, failed: Option<String>) {
        if self.account_window.take().is_none() {
            return;
        }
        let _ = self.view_action("view-close", &json!({ "view": VIEW }));
        // Magazyn na dysku, zanim program przeniesie go na konto.
        if self.cfg.setup.is_some() {
            let _ = self.store_save();
        }
        if let Some(host) = self.cfg.host.clone() {
            host.account_window_end(failed.as_deref());
        }
        if self.cfg.setup.is_some() {
            self.finish();
        }
    }

    /// Akcje `account-save` i `account-delete`.
    pub(super) fn account_action(&mut self, name: &str, args: &Value) -> Result<(), String> {
        let done = if name == "account-save" {
            "account-saved"
        } else {
            "account-deleted"
        };
        let result = self.account_result(name, args);
        // Usunięcie potwierdza użytkownik – odpowiedź przyjdzie od programu.
        if name == "account-save" || result.is_err() {
            let mut data = json!({ "ok": result.is_ok() });
            if let Err(e) = &result {
                data["error"] = json!(e);
            }
            let ev = self.event(done, data);
            self.queue.push_back(ev);
        }
        result
    }

    fn account_result(&mut self, name: &str, args: &Value) -> Result<(), String> {
        let host = self.cfg.host.clone().ok_or("okna konta niedostępne")?;
        let save = if name == "account-save" {
            Some(AccountSave::parse(args)?)
        } else {
            None
        };
        let w = self
            .account_window
            .as_mut()
            .ok_or("okno konta nie jest otwarte")?;
        if save.is_none() && !w.existing {
            return Err("okno nie dotyczy istniejącego konta".into());
        }
        if save.as_ref().is_some_and(|s| s.login.is_none()) && !w.existing {
            return Err("nowe konto: brak „login”".into());
        }
        w.click
            .take()
            .filter(|t| t.elapsed() <= NETWORK_PASSWORD_GRANT)
            .ok_or("bez wcześniejszego przycisku użytkownika w oknie konta")?;
        match save {
            Some(save) => {
                if self.cfg.setup.is_some() {
                    self.store.save()?;
                }
                host.account_save(&save)
            }
            None => host.account_delete(),
        }
    }
}

/// Odpowiedź programu na `account-delete`: `ok` albo odmowa użytkownika (`refused`) lub błąd (`error`).
pub(super) fn deleted(data: &Value) -> Value {
    let mut out = json!({ "ok": data["ok"] == true });
    if data["refused"] == true {
        out["refused"] = json!(true);
    }
    if let Some(e) = data["error"].as_str() {
        out["error"] = json!(hejka_core::contact::clean_text(e, super::MAX_REASON));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_save_is_checked() {
        let s = AccountSave::parse(&json!({ "login": " ola ", "password": " tajne ", "server": { "host": "a.pl", "port": 1 },
            "auto_connect": false }))
        .unwrap();
        assert_eq!(s.login.as_deref(), Some("ola"));
        assert_eq!(s.password.unwrap().expose(), " tajne ");
        assert_eq!(s.server, Some(Some(("a.pl".into(), 1))));
        assert_eq!((s.auto_connect, s.connect), (Some(false), None));
        // Brak pola – bez zmian, `null` serwera – domyślny.
        assert!(AccountSave::parse(&json!({})).unwrap() == AccountSave::default());
        let s = AccountSave::parse(&json!({ "server": null, "login": null })).unwrap();
        assert_eq!((s.server, s.login), (Some(None), None));
        for bad in [
            json!({ "login": "" }),
            json!({ "login": 5 }),
            json!({ "login": "x".repeat(257) }),
            json!({ "password": "" }),
            json!({ "password": "a\nb" }),
            json!({ "password": "x".repeat(5000) }),
            json!({ "server": { "host": "a.pl" } }),
            json!({ "server": { "host": "a.pl", "port": 70000 } }),
            json!({ "server": { "host": "", "port": 1 } }),
            json!({ "auto_connect": "tak" }),
        ] {
            assert!(AccountSave::parse(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn setup_has_no_chat_actions() {
        for ok in [
            "socket-open",
            "http-request",
            "view-open",
            "dialog-close",
            "store-set",
            "account-save",
        ] {
            assert!(setup_allows(ok), "{ok}");
        }
        for bad in [
            "roster",
            "message",
            "message-hide",
            "message-expires",
            "chat-mute",
            "chat-pin",
            "chat-archive",
            "connection",
            "account-password",
            "notify",
            "room-joined",
            "avatar",
            "open",
            "save-file",
            "file-offer",
            "location-get",
            "hook-send",
            "news-item",
        ] {
            assert!(!setup_allows(bad), "{bad}");
        }
    }
}
