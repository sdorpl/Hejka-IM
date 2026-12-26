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

/// Okno rozmów (zdjęcie z kamery).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const PHOTO_WINDOW: &str = "chat";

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
    /// Kamera włączona do zdjęcia w oknie rozmów i jej ostatnia klatka.
    #[cfg(target_os = "linux")]
    photo: std::sync::Mutex<Option<MediaTest>>,
    #[cfg(target_os = "linux")]
    photo_frame: std::sync::Mutex<Option<Vec<u8>>>,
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

/// Kamera do zdjęcia w oknie rozmów.
#[derive(Serialize)]
pub struct PhotoCamera {
    /// Obraz daje program (Linux: zdarzenia `camera-photo` i klatki `/photo`); inaczej – widok.
    pub native: bool,
    /// Kamera wybrana w ustawieniach (dla widoku; pusta – domyślna).
    pub camera: String,
}

/// Włącza kamerę do zdjęcia. Zdarzenia `camera-photo` do okna rozmów: `frame` (numer klatki), `ended`.
#[tauri::command]
pub async fn camera_photo_start(
    app: AppHandle,
    window: tauri::WebviewWindow,
) -> Result<PhotoCamera, String> {
    use tauri::Manager as _;
    let camera = app
        .state::<crate::state::AppState>()
        .settings()
        .media
        .camera;
    #[cfg(target_os = "linux")]
    {
        if window.label() != PHOTO_WINDOW {
            return Err(tr!("Zdjęcie robi się w oknie rozmowy"));
        }
        if crate::calls::in_call(&app) {
            return Err(tr!("Trwa rozmowa – kamera jest zajęta."));
        }
        // Kamera jest jedna: podgląd z ustawień i poprzednie włączenie ją zwalniają.
        release(&app);
        let handle = app.clone();
        let sink: std::sync::Arc<dyn Fn(TestOut) + Send + Sync> = std::sync::Arc::new(move |out| {
            let ev = match out {
                TestOut::Frame(jpeg) => {
                    let tests = handle.state::<DeviceTests>();
                    *lock(&tests.photo_frame) = Some(jpeg);
                    let seq = tests.seq.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    serde_json::json!({ "kind": "frame", "seq": seq })
                }
                TestOut::Ended(error) => serde_json::json!({ "kind": "ended", "error": error }),
                TestOut::Level(_) => return,
            };
            let _ = handle.emit_to(PHOTO_WINDOW, "camera-photo", ev);
        });
        let id = camera.clone();
        let test = tauri::async_runtime::spawn_blocking(move || MediaTest::photo(&id, sink))
            .await
            .map_err(|e| e.to_string())??;
        // Okno zamknięte w czasie uruchamiania kamery – nic jej już nie wyłączy.
        if app.get_webview_window(PHOTO_WINDOW).is_none() {
            return Err(tr!("Zdjęcie robi się w oknie rozmowy"));
        }
        *lock(&app.state::<DeviceTests>().photo) = Some(test);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = window;
    Ok(PhotoCamera {
        native: cfg!(target_os = "linux"),
        camera,
    })
}

/// Zdjęcie: ostatnia klatka kamery jako `data:` (JPEG); kamera zostaje wyłączona.
#[tauri::command]
pub fn camera_photo_take(app: AppHandle) -> Result<String, String> {
    #[cfg(target_os = "linux")]
    let frame = photo_frame(&app);
    #[cfg(not(target_os = "linux"))]
    let frame: Option<Vec<u8>> = None;
    photo_stop(&app);
    frame
        .map(|jpeg| hejka_theme::data_uri("image/jpeg", &jpeg))
        .ok_or_else(|| tr!("Kamera nie dała jeszcze obrazu."))
}

/// Wyłącza kamerę włączoną do zdjęcia.
#[tauri::command]
pub fn camera_photo_stop(app: AppHandle) {
    photo_stop(&app);
}

pub fn photo_stop(app: &AppHandle) {
    #[cfg(target_os = "linux")]
    if let Some(tests) = app.try_state::<DeviceTests>() {
        let t = lock(&tests.photo).take();
        drop(t);
        *lock(&tests.photo_frame) = None;
    }
    #[cfg(not(target_os = "linux"))]
    let _ = app;
}

/// Ostatnia klatka kamery włączonej do zdjęcia (schemat klatek, adres `/photo`).
#[cfg(target_os = "linux")]
pub fn photo_frame(app: &AppHandle) -> Option<Vec<u8>> {
    app.try_state::<DeviceTests>()
        .and_then(|t| lock(&t.photo_frame).clone())
}

/// Zwalnia kamerę i mikrofon przed rozmową: próby z ustawień i kamera do zdjęcia.
pub fn release(app: &AppHandle) {
    stop(app);
    photo_stop(app);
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
