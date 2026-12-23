//! Położenie użytkownika: okno zgody dla wtyczek (API 3, `location-get`, od 0.9.25) i „Udostępnij położenie”
//! w rozmowie. Położenie urządzenia mierzy samo okno (`navigator.geolocation`); można też wpisać współrzędne
//! albo wkleić odnośnik z mapy. Wtyczka dostaje położenie przybliżone do ok. 1 km i tylko za zgodą –
//! jednorazową albo stałą ([`Consent`]: pomiar w oknie głównym bez pytania, do cofnięcia na stronie dodatku).

use std::sync::Mutex;

use hejka_core::account::AccountId;
use hejka_core::location::Position;
use hejka_xmpp::Command;
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::oneshot;

use crate::net::{Net, lock};
use crate::plugins::Plugins;

/// Okno położenia – na Linuksie tylko ono dostaje zgodę na pomiar (`mic.rs`).
pub const WINDOW: &str = "location";

/// Czas na pomiar bez okna (stała zgoda); potem ostatnie znane położenie.
const MEASURE: std::time::Duration = std::time::Duration::from_secs(18);

/// Stała zgoda użytkownika dla wtyczki. `measured` – położenie urządzenia: każda prośba mierzy je od nowa,
/// a zapisane jest na wypadek nieudanego pomiaru; inaczej – miejsce wpisane ręcznie, zawsze to samo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, serde::Deserialize)]
pub struct Consent {
    #[serde(flatten)]
    pub position: Position,
    #[serde(default)]
    pub measured: bool,
}

impl Consent {
    /// Z pliku: współrzędne w zakresie, przybliżone.
    pub fn checked(self) -> Option<Self> {
        let position = Position::new(self.position.lat, self.position.lon)?.coarse();
        Some(Self { position, ..self })
    }
}

/// Komu trafi położenie.
enum Target {
    /// Sesja wtyczki sieci: konto i numer prośby.
    Session {
        account: u32,
        id: String,
        request: u32,
    },
    /// Skrypt JS czekający na wynik wywołania.
    Script {
        id: String,
        reply: oneshot::Sender<Value>,
    },
    /// Odnośnik do mapy w polu pisania rozmowy.
    Chat { account: u32, jid: String },
}

struct Pending {
    target: Target,
    /// Nazwa wtyczki albo rozmówcy.
    name: String,
    /// Powód z opisu dodatku (sekcja `location`).
    reason: String,
}

type Measures = std::collections::HashMap<u32, oneshot::Sender<Option<Position>>>;

#[derive(Default)]
pub struct Locations {
    pending: Mutex<Option<Pending>>,
    /// Pomiary bez okna: numer → czekający.
    measures: Mutex<(u32, Measures)>,
}

/// Położenie przy stałej zgodzie: pomiar w oknie głównym (`main.js`), bez pokazywania okna; nieudany –
/// ostatnie zapisane.
async fn measured(app: &AppHandle, id: &str, consent: Consent) -> Position {
    if !consent.measured {
        return consent.position;
    }
    let (done, wait) = oneshot::channel();
    let n = {
        let state = app.state::<Locations>();
        let mut m = lock(&state.measures);
        m.0 = m.0.wrapping_add(1);
        let n = m.0;
        m.1.insert(n, done);
        n
    };
    let _ = app.emit_to("main", "location-measure", n);
    let got = tokio::time::timeout(MEASURE, wait).await;
    lock(&app.state::<Locations>().measures).1.remove(&n);
    let Ok(Ok(Some(position))) = got else {
        return consent.position;
    };
    // Zgoda cofnięta w czasie pomiaru – bez zapisu (`set_location` przywróciłby ją).
    let position = position.coarse();
    let plugins = app.state::<Plugins>();
    if plugins.location(id).is_some() && position != consent.position {
        let _ = plugins.set_location(
            id,
            Some(Consent {
                position,
                ..consent
            }),
        );
        crate::plugins::changed(app);
    }
    position
}

/// Wynik pomiaru z okna głównego; bez współrzędnych – nieudany.
#[tauri::command]
pub fn location_measured(state: State<'_, Locations>, n: u32, lat: Option<f64>, lon: Option<f64>) {
    let position = lat.zip(lon).and_then(|(a, b)| Position::new(a, b));
    if let Some(done) = lock(&state.measures).1.remove(&n) {
        let _ = done.send(position);
    }
}

/// Okno położenia do pokazania.
#[derive(Serialize)]
pub struct LocationView {
    /// Prośba wtyczki (inaczej – odnośnik do rozmowy).
    plugin: bool,
    name: String,
    reason: String,
}

/// Nazwa wtyczki, powód prośby i stała zgoda użytkownika.
fn declared(app: &AppHandle, id: &str) -> Result<(String, String, Option<Consent>), String> {
    let plugins = app.state::<Plugins>();
    let (m, p, _) = plugins.lib.plugin(id).map_err(|e| e.to_string())?;
    let reason = p
        .location
        .ok_or_else(|| tr!("wtyczka nie ma sekcji „location” w opisie"))?;
    Ok((m.name, reason, plugins.location(id)))
}

fn position_data(p: Position) -> Value {
    let p = p.coarse();
    json!({ "lat": p.lat, "lon": p.lon })
}

/// Wynik do wtyczki albo do pola pisania; `data` bez współrzędnych – odmowa.
fn finish(app: &AppHandle, target: Target, mut data: Value) {
    match target {
        Target::Session {
            account, request, ..
        } => {
            data["request"] = json!(request);
            let _ = app.state::<Net>().send(
                AccountId(account),
                Command::Plugin {
                    name: "location-reply".into(),
                    data,
                },
            );
        }
        Target::Script { reply, .. } => {
            let _ = reply.send(data);
        }
        Target::Chat { .. } => {}
    }
}

/// Zajmuje okno (jedno naraz) i je otwiera; nieudane otwarcie wraca do proszącego jako błąd.
fn show(app: &AppHandle, pending: Pending) -> Result<(), String> {
    {
        let state = app.state::<Locations>();
        let mut slot = lock(&state.pending);
        if slot.is_some() {
            return Err(tr!("okno położenia już jest otwarte"));
        }
        *slot = Some(pending);
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let win = crate::platform::Win {
            label: WINDOW,
            title: &tr!("Położenie"),
            url: "location.html".into(),
            size: (440.0, 380.0),
            min_size: (360.0, 320.0),
        };
        match crate::platform::open(&app, win, true) {
            Ok(_) => {
                let _ = crate::platform::emit_to(&app, WINDOW, "location-target", ());
            }
            Err(e) => {
                let pending = lock(&app.state::<Locations>().pending).take();
                if let Some(p) = pending {
                    finish(&app, p.target, json!({ "error": e }));
                }
                let _ = app.emit("notice", e);
            }
        }
    });
    Ok(())
}

/// `location-get` wtyczki sieci (działanie użytkownika sprawdziła sesja).
pub fn ask_session(app: &AppHandle, account: u32, id: &str, request: u32) -> Result<(), String> {
    let (name, reason, saved) = declared(app, id)?;
    let target = Target::Session {
        account,
        id: id.to_owned(),
        request,
    };
    if let Some(consent) = saved {
        let (app, id) = (app.clone(), id.to_owned());
        tauri::async_runtime::spawn(async move {
            let p = measured(&app, &id, consent).await;
            finish(&app, target, position_data(p));
        });
        return Ok(());
    }
    show(
        app,
        Pending {
            target,
            name,
            reason,
        },
    )
}

/// `location-get` skryptu JS: `{lat, lon}` albo `null` – odmowa.
pub async fn ask_script(app: &AppHandle, id: &str) -> Result<Value, String> {
    let (name, reason, saved) = declared(app, id)?;
    if let Some(consent) = saved {
        return Ok(position_data(measured(app, id, consent).await));
    }
    let (reply, wait) = oneshot::channel();
    let target = Target::Script {
        id: id.to_owned(),
        reply,
    };
    show(
        app,
        Pending {
            target,
            name,
            reason,
        },
    )?;
    let data = wait.await.unwrap_or(Value::Null);
    match data["error"].as_str() {
        Some(e) => Err(e.to_owned()),
        None if data["lat"].is_number() => Ok(data),
        None => Ok(Value::Null),
    }
}

/// „Udostępnij położenie” w rozmowie: odnośnik do mapy trafi do pola pisania, wysyła go użytkownik.
#[tauri::command]
pub async fn open_location(app: AppHandle, account: u32, jid: String) -> Result<(), String> {
    let account = crate::net::account_id(&app.state::<crate::state::AppState>(), account)?;
    let jid = crate::net::bare_jid(&jid)?;
    let name = app
        .state::<Net>()
        .model()
        .roster
        .get(account, &jid)
        .and_then(|c| c.name.clone())
        .unwrap_or_else(|| jid.clone());
    show(
        &app,
        Pending {
            target: Target::Chat {
                account: account.0,
                jid,
            },
            name,
            reason: String::new(),
        },
    )
}

/// Prośba, na którą odpowiada okno.
#[tauri::command]
pub fn location_target(state: State<'_, Locations>) -> Option<LocationView> {
    lock(&state.pending).as_ref().map(|p| LocationView {
        plugin: !matches!(p.target, Target::Chat { .. }),
        name: p.name.clone(),
        reason: p.reason.clone(),
    })
}

/// Współrzędne z wpisanego tekstu albo odnośnika do mapy.
#[tauri::command]
pub fn location_read(text: String) -> Result<Position, String> {
    Position::parse(&text)
        .ok_or_else(|| tr!("Podaj współrzędne (np. 52,23 21,01) albo odnośnik z mapy"))
}

/// Zgoda z okna: `coarse` – w rozmowie tylko przybliżenie, `remember` – stała zgoda dla tej wtyczki,
/// `measured` – położenie urządzenia, nie wpisane ręcznie ([`Consent`]).
#[tauri::command]
pub fn location_share(
    app: AppHandle,
    lat: f64,
    lon: f64,
    coarse: bool,
    remember: bool,
    measured: bool,
) -> Result<(), String> {
    let p = Position::new(lat, lon).ok_or_else(|| tr!("Nieprawidłowe współrzędne"))?;
    let pending = lock(&app.state::<Locations>().pending)
        .take()
        .ok_or_else(|| tr!("Nikt już nie czeka na położenie"))?;
    let mut saved = Ok(());
    match &pending.target {
        Target::Chat { account, jid } => {
            let link = if coarse { p.coarse() } else { p }.map_link();
            crate::links::insert_text(&app, *account, jid, &link)?;
        }
        Target::Session { id, .. } | Target::Script { id, .. } if remember => {
            saved = app.state::<Plugins>().set_location(
                id,
                Some(Consent {
                    position: p.coarse(),
                    measured,
                }),
            );
            crate::plugins::changed(&app);
        }
        _ => {}
    }
    finish(&app, pending.target, position_data(p));
    crate::platform::close(&app, WINDOW);
    saved
}

/// Okno zamknięte bez zgody (✕, „Odmów”, Wstecz) – odmowa.
pub fn window_closed(app: &AppHandle) {
    let pending = lock(&app.state::<Locations>().pending).take();
    if let Some(p) = pending {
        finish(app, p.target, json!({}));
    }
}

/// Stała zgoda wtyczki na położenie cofnięta na stronie dodatku – następna prośba znowu zapyta.
#[tauri::command]
pub fn plugin_location_forget(app: AppHandle, id: String) -> Result<(), String> {
    if !hejka_core::settings::is_valid_addon_id(&id) {
        return Err(tr!("Nieprawidłowy identyfikator wtyczki"));
    }
    app.state::<Plugins>().set_location(&id, None)?;
    crate::plugins::changed(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugins_get_only_coarse_positions() {
        let p = Position::new(52.229_67, 21.012_2).unwrap();
        assert_eq!(position_data(p), json!({ "lat": 52.23, "lon": 21.01 }));
    }

    #[test]
    fn consent_from_file_is_checked() {
        let read = |s: &str| {
            serde_json::from_str::<Consent>(s)
                .ok()
                .and_then(Consent::checked)
        };
        let c = read(r#"{"lat":52.2297,"lon":21.0122,"measured":true}"#).unwrap();
        assert_eq!(c.position, Position::new(52.23, 21.01).unwrap());
        assert!(c.measured && !read(r#"{"lat":1,"lon":2}"#).unwrap().measured);
        assert_eq!(read(r#"{"lat":100,"lon":2}"#), None);
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(json, r#"{"lat":52.23,"lon":21.01,"measured":true}"#);
    }

    #[test]
    fn typed_text_is_checked() {
        assert!(location_read("52,23 21,01".into()).is_ok());
        assert!(location_read("Warszawa".into()).is_err());
    }
}
