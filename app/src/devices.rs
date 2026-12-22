//! Strona ustawień „Kamera i mikrofon” (wzór: „Rozmowa Audio/Video” okna ustawień – „Korzystaj
//! z urządzenia”, „Przetestuj, zobacz jak Cię widzą Twoi rozmówcy”): lista urządzeń i ich próby.
//!
//! Linux: rozmowy idą natywnie przez GStreamer (`media.rs`), więc i lista, i próby są natywne –
//! poziom mikrofonu (z odsłuchem albo bez), podgląd kamery (klatki JPEG przez schemat
//! [`crate::calls::FRAME_SCHEME`], adres `/test`), dźwięk próbny głośnika. Inne systemy: widok ma
//! WebRTC – stronę obsługuje sam (`enumerateDevices`, `getUserMedia`); komendy zwracają
//! `native: false`.
//!
//! Granice danych: rodzaj urządzenia – wyliczenie, identyfikator – [`MediaSettings::clean_id`];
//! jedna próba naraz, nie w trakcie rozmowy; próba kończy się z oknem ustawień i przed rozmową.

use serde::Serialize;
use tauri::AppHandle;
#[cfg(target_os = "linux")]
use tauri::{Emitter, Manager};

#[cfg(target_os = "linux")]
use crate::media::{DeviceKind, MediaTest, TestOut};
#[cfg(target_os = "linux")]
use crate::net::lock;
use hejka_core::settings::MediaSettings;

/// Okno ustawień (zdarzenia prób i klatki podglądu).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const SETTINGS_WINDOW: &str = "settings";

/// Lista urządzeń dla strony ustawień.
#[derive(Serialize)]
pub struct DeviceList {
    /// Urządzenia i próby obsługuje program (Linux); inaczej – widok (WebRTC).
    pub native: bool,
    #[cfg(target_os = "linux")]
    pub devices: Vec<crate::media::DeviceInfo>,
    #[cfg(not(target_os = "linux"))]
    pub devices: Vec<()>,
}

/// Trwająca próba i ostatnia klatka podglądu kamery.
#[derive(Default)]
pub struct DeviceTests {
    #[cfg(target_os = "linux")]
    current: std::sync::Mutex<Option<MediaTest>>,
    #[cfg(target_os = "linux")]
    frame: std::sync::Mutex<Option<Vec<u8>>>,
    #[cfg(target_os = "linux")]
    seq: std::sync::atomic::AtomicU64,
}

#[tauri::command]
pub fn media_devices() -> Result<DeviceList, String> {
    #[cfg(target_os = "linux")]
    {
        Ok(DeviceList {
            native: true,
            devices: crate::media::devices()?,
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(DeviceList {
            native: false,
            devices: Vec::new(),
        })
    }
}

/// Urządzenia wybrane w ustawieniach dla rozmowy (Linux).
#[cfg(target_os = "linux")]
pub fn chosen(app: &AppHandle) -> crate::media::Devices {
    let m = app.state::<crate::state::AppState>().settings().media;
    crate::media::Devices {
        microphone: m.microphone,
        speaker: m.speaker,
        camera: m.camera,
    }
}

/// Próba urządzenia: `kind` – `microphone` (z `listen` – odsłuch na głośniku `speaker`), `camera`,
/// `speaker`. Zdarzenia `media-test` do okna ustawień: `level` (0–1), `frame` (numer klatki),
/// `ended` (z błędem albo bez).
#[tauri::command]
pub fn media_test_start(
    app: AppHandle,
    kind: String,
    device: String,
    listen: Option<bool>,
    speaker: Option<String>,
) -> Result<(), String> {
    let device = MediaSettings::clean_id(&device);
    let speaker = MediaSettings::clean_id(speaker.as_deref().unwrap_or(""));
    #[cfg(target_os = "linux")]
    {
        let kind = match kind.as_str() {
            "microphone" => DeviceKind::Microphone,
            "camera" => DeviceKind::Camera,
            "speaker" => DeviceKind::Speaker,
            _ => return Err(tr!("Nieznany rodzaj urządzenia")),
        };
        if crate::calls::in_call(&app) {
            return Err(tr!(
                "Trwa rozmowa – urządzenia sprawdzisz po jej zakończeniu."
            ));
        }
        let tests = app.state::<DeviceTests>();
        // Najpierw koniec poprzedniej próby (urządzenie bywa zajęte).
        lock(&tests.current).take();
        *lock(&tests.frame) = None;
        let handle = app.clone();
        let sink: std::sync::Arc<dyn Fn(TestOut) + Send + Sync> = std::sync::Arc::new(move |out| {
            let ev = match out {
                TestOut::Level(v) => serde_json::json!({ "kind": "level", "value": v }),
                TestOut::Frame(jpeg) => {
                    let tests = handle.state::<DeviceTests>();
                    *lock(&tests.frame) = Some(jpeg);
                    let seq = tests.seq.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    serde_json::json!({ "kind": "frame", "seq": seq })
                }
                TestOut::Ended(error) => serde_json::json!({ "kind": "ended", "error": error }),
            };
            let _ = handle.emit_to(SETTINGS_WINDOW, "media-test", ev);
        });
        let test = match kind {
            DeviceKind::Microphone => {
                MediaTest::microphone(&device, listen.unwrap_or(false).then_some(&speaker), sink)?
            }
            DeviceKind::Camera => MediaTest::camera(&device, sink)?,
            DeviceKind::Speaker => MediaTest::speaker(&device, sink)?,
        };
        *lock(&tests.current) = Some(test);
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, kind, device, listen, speaker);
        Err(tr!("Próby urządzeń prowadzi tu widok"))
    }
}

/// Koniec próby (przycisk, zmiana strony, zamknięcie okna, początek rozmowy).
#[tauri::command]
pub fn media_test_stop(app: AppHandle) {
    stop(&app);
}

pub fn stop(app: &AppHandle) {
    #[cfg(target_os = "linux")]
    {
        if let Some(tests) = app.try_state::<DeviceTests>() {
            let t = lock(&tests.current).take();
            drop(t);
            *lock(&tests.frame) = None;
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = app;
}

/// Ostatnia klatka podglądu kamery dla okna ustawień (schemat klatek, adres `/test`).
#[cfg(target_os = "linux")]
pub fn test_frame(app: &AppHandle) -> Option<Vec<u8>> {
    app.try_state::<DeviceTests>()
        .and_then(|t| lock(&t.frame).clone())
}
