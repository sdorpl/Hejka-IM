//! Automatyczna zmiana stanu przy bezczynności (strona „Automatyka”): po progu „Połączony”
//! albo „Wolny” przechodzi w „Oddalony”, po drugim – w „Nieobecny”; pierwszy ruch w oknach
//! programu przywraca stan sprzed zmiany. Bezczynność liczymy z ruchu myszy i klawiszy
//! w oknach programu (jak AQQ-RS) – bez zależności od systemu, więc działa wszędzie.

use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use hejka_core::contact::Availability;
use tauri::{AppHandle, Manager, State};

use crate::net::{Net, lock, now};
use crate::state::AppState;

/// Stan automatyki.
#[derive(Default)]
pub struct Idle {
    /// Ostatnia aktywność (sekundy od 1970).
    last: AtomicI64,
    /// Stan sprzed automatycznej zmiany i stan ustawiony automatycznie.
    saved: Mutex<Option<(Availability, String, Availability)>>,
}

/// Co należy zrobić przy danym stanie i bezczynności.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    None,
    Set(Availability),
}

/// Decyzja (czysta funkcja – testowana): `current` – stan własny, `auto` – stan ustawiony
/// automatycznie (gdy jest), `idle` – sekundy bezczynności.
fn decide(
    current: Availability,
    auto: Option<Availability>,
    idle: i64,
    away_min: u32,
    xa_min: u32,
) -> Step {
    let past = |m: u32| m > 0 && idle >= i64::from(m) * 60;
    match auto {
        None if matches!(current, Availability::Available | Availability::Chatty) => {
            if past(xa_min) {
                Step::Set(Availability::ExtendedAway)
            } else if past(away_min) {
                Step::Set(Availability::Away)
            } else {
                Step::None
            }
        }
        Some(Availability::Away) if current == Availability::Away && past(xa_min) => {
            Step::Set(Availability::ExtendedAway)
        }
        _ => Step::None,
    }
}

/// Odstęp sprawdzania; telefon w tle – rzadziej (bateria), oddalenie liczy się w minutach.
fn every() -> Duration {
    Duration::from_secs(if cfg!(mobile) && crate::platform::in_background() {
        60
    } else {
        10
    })
}

/// Uruchamia sprawdzanie co [`every`].
pub fn start(app: &AppHandle) {
    app.state::<Idle>().last.store(now(), Ordering::Relaxed);
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(every());
            tick(&app);
        }
    });
}

fn tick(app: &AppHandle) {
    let idle_state = app.state::<Idle>();
    let auto = app.state::<AppState>().settings().auto;
    let net = app.state::<Net>();
    let (current, status, online) = {
        let model = net.model();
        (model.own.0, model.own.1.clone(), model.any_online())
    };
    if !online {
        return;
    }
    let mut saved = lock(&idle_state.saved);
    let idle = now() - idle_state.last.load(Ordering::Relaxed);
    if let Step::Set(next) = decide(
        current,
        saved.as_ref().map(|s| s.2),
        idle,
        auto.away_minutes,
        auto.xa_minutes,
    ) {
        let before = saved
            .take()
            .map(|(a, s, _)| (a, s))
            .unwrap_or((current, status.clone()));
        *saved = Some((before.0, before.1, next));
        drop(saved);
        crate::net::presence_set_auto(app, next, status);
        crate::plugins::auto_away(app, true, next);
    }
}

/// Aktywność w oknie programu (najwyżej co kilka sekund z każdego okna).
#[tauri::command]
pub fn activity(app: AppHandle, idle: State<'_, Idle>) {
    idle.last.store(now(), Ordering::Relaxed);
    let restore = {
        let mut saved = lock(&idle.saved);
        let current = app.state::<Net>().model().own.0;
        match saved.take() {
            // Stan zmieniony ręcznie w międzyczasie – zostaje.
            Some((before, status, auto)) if auto == current => Some((before, status)),
            _ => None,
        }
    };
    if let Some((before, status)) = restore {
        crate::net::presence_set_auto(&app, before, status);
        crate::plugins::auto_away(&app, false, before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Availability::*;

    #[test]
    fn idle_steps() {
        assert_eq!(decide(Available, None, 299, 5, 15), Step::None);
        assert_eq!(decide(Available, None, 300, 5, 15), Step::Set(Away));
        assert_eq!(decide(Chatty, None, 900, 5, 15), Step::Set(ExtendedAway));
        assert_eq!(
            decide(Away, Some(Away), 900, 5, 15),
            Step::Set(ExtendedAway)
        );
        assert_eq!(decide(Away, Some(Away), 600, 5, 15), Step::None);
        // Stan ustawiony ręcznie nie jest zmieniany.
        assert_eq!(decide(Busy, None, 9999, 5, 15), Step::None);
        assert_eq!(decide(Away, None, 9999, 5, 15), Step::None);
        // Wyłączone progi.
        assert_eq!(decide(Available, None, 9999, 0, 0), Step::None);
        assert_eq!(
            decide(Available, None, 9999, 0, 15),
            Step::Set(ExtendedAway)
        );
    }
}
