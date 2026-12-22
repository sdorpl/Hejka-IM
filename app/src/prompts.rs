//! Okienka próśb poza oknem głównym (komputer): przyjęcie plików, zaproszenia do pokoi i konferencji,
//! prośby o autoryzację. Jak okienko przychodzącej rozmowy (`calls.rs`) – małe okno w rogu ekranu,
//! na wierzchu, bez ramki, nie zabiera skupienia. Na telefonie (i w teście trybu telefonu) pytania
//! zostają w oknie głównym – rdzeń wysyła tam zdarzenia jak dotąd.
//!
//! Okienka same czytają dane: pliki – `transfers_list`, autoryzacje – `overview`, zaproszenia – kolejka
//! tutaj (`invitations_list`), bo zaproszenie przychodzi tylko zdarzeniem. Granice: najwięcej
//! [`MAX_INVITATIONS`] czekających zaproszeń (starsze wypadają), numer zaproszenia z tej kolejki.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::net::lock;

/// Okienko przyjęcia plików (`offers.html`).
pub const OFFERS: &str = "offers";
/// Okienko zaproszeń do pokoi i konferencji (`invitation.html`).
pub const INVITATION: &str = "invitation";
/// Okienko próśb o autoryzację (`auth-request.html`).
pub const AUTH: &str = "auth-request";

/// Okno zlecone, ale jeszcze nie utworzone (tworzenie jest asynchroniczne): przez tyle czasu nie
/// zlecamy drugiego – dwa okna o tej samej nazwie rozjeżdżały się (zamykało się nie to, które widać).
#[cfg_attr(mobile, allow(dead_code))]
const OPENING: Duration = Duration::from_secs(5);

/// Najwięcej czekających zaproszeń.
pub const MAX_INVITATIONS: usize = 32;

#[cfg(desktop)]
const OFFERS_SIZE: (f64, f64) = (360.0, 260.0);
#[cfg(desktop)]
const INVITATION_SIZE: (f64, f64) = (360.0, 200.0);
#[cfg(desktop)]
const AUTH_SIZE: (f64, f64) = (360.0, 200.0);

/// Okienka próśb – wszystkie trzy (dla ramek, pamiętania rozmiaru i uprawnień).
pub fn is_prompt(label: &str) -> bool {
    matches!(label, OFFERS | INVITATION | AUTH)
}

/// Zaproszenie czekające na odpowiedź.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Invitation {
    pub id: u64,
    pub account: u32,
    pub room: String,
    pub from: String,
    pub reason: String,
    pub password: Option<String>,
}

#[derive(Default)]
pub struct Prompts {
    invitations: Mutex<VecDeque<Invitation>>,
    next: AtomicU64,
    /// Okienka zlecone do utworzenia i chwila zlecenia.
    opening: Mutex<HashMap<&'static str, Instant>>,
    /// Okienka w trakcie zamykania (okno istnieje aż do zniszczenia); `true` – w tym czasie przyszła
    /// nowa prośba, więc po zamknięciu okienko otwiera się od nowa.
    closing: Mutex<HashMap<&'static str, bool>>,
}

impl Prompts {
    /// Okienko już jest albo zostało zamknięte – zlecenie nieaktualne.
    fn opened(&self, label: &str) {
        lock(&self.opening).remove(label);
    }

    fn start_closing(&self, label: &'static str) {
        lock(&self.closing).entry(label).or_insert(false);
    }

    /// Nowa prośba, gdy okienko istnieje: `true` – właśnie się zamyka, otworzy się od nowa.
    #[cfg_attr(mobile, allow(dead_code))]
    fn reopen_later(&self, label: &str) -> bool {
        lock(&self.closing)
            .get_mut(label)
            .map(|again| *again = true)
            .is_some()
    }

    /// Koniec zamykania (okno zniszczone albo jednak zostaje); `true` – czeka nowa prośba.
    fn end_closing(&self, label: &str) -> bool {
        lock(&self.closing).remove(label).unwrap_or(false)
    }

    /// Czy zlecić utworzenie okienka `label` (nie było zlecone w ciągu [`OPENING`]).
    #[cfg_attr(mobile, allow(dead_code))]
    fn start_opening(&self, label: &'static str, now: Instant) -> bool {
        let mut o = lock(&self.opening);
        if o.get(label)
            .is_some_and(|t| now.duration_since(*t) < OPENING)
        {
            return false;
        }
        o.insert(label, now);
        true
    }

    /// Dopisuje zaproszenie (to samo – ten sam pokój i konto – zastępuje poprzednie); zwraca numer.
    fn push(&self, mut inv: Invitation) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        inv.id = id;
        let mut q = lock(&self.invitations);
        q.retain(|o| !(o.account == inv.account && o.room == inv.room));
        q.push_back(inv);
        while q.len() > MAX_INVITATIONS {
            q.pop_front();
        }
        id
    }
}

/// Pytania w osobnych okienkach – na komputerze; telefon pyta w oknie głównym.
pub fn separate() -> bool {
    !crate::platform::is_phone()
}

/// Pokazuje okienko `label` albo – gdy już jest – każe mu wczytać dane od nowa.
pub fn show(app: &AppHandle, label: &'static str) {
    // Telefon: okienek nie ma (pytania w oknie głównym – `separate`).
    #[cfg(mobile)]
    let _ = (app, label);
    #[cfg(desktop)]
    show_window(app, label);
}

#[cfg(desktop)]
fn show_window(app: &AppHandle, label: &'static str) {
    if app.get_webview_window(label).is_some() {
        app.state::<Prompts>().opened(label);
        // Zamykane okno już nic nie pokaże – nowe otworzy `window_closed`.
        if !app.state::<Prompts>().reopen_later(label) {
            let _ = app.emit_to(label, "prompt-changed", ());
        }
        return;
    }
    app.state::<Prompts>().end_closing(label);
    // Okno w drodze – wczyta dane przy starcie, w tym te nowe.
    if !app.state::<Prompts>().start_opening(label, Instant::now()) {
        return;
    }
    let (url, title, size) = match label {
        OFFERS => ("offers.html", tr!("Przyjęcie plików"), OFFERS_SIZE),
        INVITATION => ("invitation.html", tr!("Zaproszenie"), INVITATION_SIZE),
        _ => ("auth-request.html", tr!("Prośba o autoryzację"), AUTH_SIZE),
    };
    crate::services::corner_window(app, label, url, &title, size, lift(app, label));
}

/// Nazwa okienka próśb jako stała; inne okno – `None`.
fn known(label: &str) -> Option<&'static str> {
    [OFFERS, INVITATION, AUTH].into_iter().find(|l| *l == label)
}

/// Okienko zamknięte: następna prośba otwiera je od razu, a ta, która przyszła w trakcie zamykania –
/// teraz.
pub fn window_closed(app: &AppHandle, label: &str) {
    let prompts = app.state::<Prompts>();
    prompts.opened(label);
    let again = prompts.end_closing(label);
    if let Some(label) = known(label).filter(|_| again) {
        let app = app.clone();
        // Po obsłudze tego zdarzenia: dopiero wtedy Tauri zwalnia nazwę okna.
        tauri::async_runtime::spawn(async move {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || show(&handle, label));
        });
    }
}

/// Czy w okienku `label` jest jeszcze o co pytać.
fn pending(app: &AppHandle, label: &str) -> bool {
    match label {
        OFFERS => crate::files::offers_waiting(app),
        INVITATION => !lock(&app.state::<Prompts>().invitations).is_empty(),
        _ => !app
            .state::<crate::net::Net>()
            .model()
            .auth_requests
            .is_empty(),
    }
}

/// Zamyka okienko. `empty` – bo nie ma już o co pytać: prośba, która zdążyła przyjść, je zatrzymuje.
fn close(app: &AppHandle, label: &'static str, empty: bool) {
    if app.get_webview_window(label).is_none() {
        return;
    }
    let prompts = app.state::<Prompts>();
    // Najpierw znacznik, potem sprawdzenie – prośba z innego wątku trafi w jedno albo w drugie.
    prompts.start_closing(label);
    if empty && pending(app, label) {
        prompts.end_closing(label);
        let _ = app.emit_to(label, "prompt-changed", ());
        return;
    }
    crate::platform::close(app, label);
}

/// Rdzeń: nie ma już o co pytać – okienko znika.
pub fn close_empty(app: &AppHandle, label: &'static str) {
    close(app, label, true);
}

/// Okienko prosi o zamknięcie siebie: puste albo „Później” (`empty` = false).
#[tauri::command]
pub fn prompt_close(window: tauri::WebviewWindow, empty: bool) -> Result<(), String> {
    let label = known(window.label()).ok_or_else(|| tr!("To nie jest okienko próśb."))?;
    close(window.app_handle(), label, empty);
    Ok(())
}

#[cfg(desktop)]
/// Okienka w rogu ekranu (dymek, dzwonienie, prośby) – nowe okienko prośby staje nad tymi, które już są,
/// zamiast je zasłaniać.
const CORNER: [&str; 5] = ["popup", crate::calls::RING_WINDOW, OFFERS, INVITATION, AUTH];
/// Odstęp między okienkami w rogu.
#[cfg(desktop)]
const GAP: f64 = 8.0;

#[cfg(desktop)]
fn lift(app: &AppHandle, label: &str) -> f64 {
    CORNER
        .iter()
        .filter(|l| **l != label)
        .filter_map(|l| app.get_webview_window(l))
        .filter_map(|w| {
            let scale = w.scale_factor().ok()?;
            Some(w.outer_size().ok()?.to_logical::<f64>(scale).height + GAP)
        })
        .sum()
}

/// Nowe zaproszenie: na komputerze do kolejki i okienka; `false` – pytanie zostaje w oknie głównym.
pub fn invitation(app: &AppHandle, inv: Invitation) -> bool {
    if !separate() {
        return false;
    }
    app.state::<Prompts>().push(inv);
    show(app, INVITATION);
    true
}

/// Okno główne: pokazanie okienka `label` (np. prośby o autoryzację czekające od startu programu).
/// Na telefonie nic – pytania są w oknie głównym.
#[tauri::command]
pub fn prompt_show(app: AppHandle, label: String) -> Result<(), String> {
    let label = match label.as_str() {
        OFFERS => OFFERS,
        INVITATION => INVITATION,
        AUTH => AUTH,
        _ => return Err(tr!("Nieznane okienko próśb.")),
    };
    if separate() {
        show(&app, label);
    }
    Ok(())
}

#[tauri::command]
pub fn invitations_list(prompts: State<'_, Prompts>) -> Vec<Invitation> {
    lock(&prompts.invitations).iter().cloned().collect()
}

/// Zaproszenie załatwione (przyjęte albo odrzucone w okienku) – znika z kolejki.
#[tauri::command]
pub fn invitation_done(app: AppHandle, prompts: State<'_, Prompts>, id: u64) {
    let empty = {
        let mut q = lock(&prompts.invitations);
        q.retain(|i| i.id != id);
        q.is_empty()
    };
    if empty {
        close_empty(&app, INVITATION);
    } else {
        let _ = app.emit_to(INVITATION, "prompt-changed", ());
    }
}

/// Okienko próśb o autoryzację (komputer) zamyka rdzeń, gdy nie ma już czekających próśb.
pub fn auth_answered(app: &AppHandle, left: usize) {
    if left == 0 {
        close_empty(app, AUTH);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inv(account: u32, room: &str) -> Invitation {
        Invitation {
            id: 0,
            account,
            room: room.into(),
            from: "ola@hejka.test".into(),
            reason: String::new(),
            password: None,
        }
    }

    #[test]
    fn invitations_queue_replaces_same_room_and_is_bounded() {
        let p = Prompts::default();
        let a = p.push(inv(1, "a@muc"));
        let b = p.push(inv(1, "a@muc"));
        assert_ne!(a, b);
        assert_eq!(lock(&p.invitations).len(), 1);
        p.push(inv(2, "a@muc"));
        assert_eq!(lock(&p.invitations).len(), 2);
        for i in 0..100 {
            p.push(inv(1, &format!("r{i}@muc")));
        }
        let q = lock(&p.invitations);
        assert_eq!(q.len(), MAX_INVITATIONS);
        assert_eq!(q.back().map(|i| i.room.as_str()), Some("r99@muc"));
    }

    #[test]
    fn second_open_waits_for_the_first_window() {
        let p = Prompts::default();
        let t = Instant::now();
        assert!(p.start_opening(OFFERS, t));
        assert!(!p.start_opening(OFFERS, t + Duration::from_secs(1)));
        assert!(p.start_opening(AUTH, t));
        assert!(p.start_opening(OFFERS, t + OPENING));
        p.opened(OFFERS);
        assert!(p.start_opening(OFFERS, t + OPENING));
    }

    #[test]
    fn request_during_closing_reopens_the_window() {
        let p = Prompts::default();
        // Okienko zwyczajnie otwarte – odświeża się, nic nie otwiera.
        assert!(!p.reopen_later(OFFERS));
        assert!(!p.end_closing(OFFERS));
        // Zamknięte bez nowej prośby.
        p.start_closing(OFFERS);
        assert!(!p.end_closing(OFFERS));
        // Prośba w trakcie zamykania; drugie polecenie zamknięcia jej nie gubi.
        p.start_closing(OFFERS);
        assert!(p.reopen_later(OFFERS));
        p.start_closing(OFFERS);
        assert!(!p.reopen_later(AUTH));
        assert!(p.end_closing(OFFERS));
        assert!(!p.reopen_later(OFFERS));
    }

    #[test]
    fn prompt_labels() {
        assert!(is_prompt(OFFERS) && is_prompt(INVITATION) && is_prompt(AUTH));
        assert!(!is_prompt("popup"));
    }
}
