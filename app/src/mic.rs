//! Mikrofon i kamera na Linuksie. WebKitGTK ma domyślnie wyłączone `getUserMedia`, a wry
//! go nie włącza: tu włączamy je w ustawieniach widoku tylko w dwóch oknach – w oknie rozmów
//! (nagranie wiadomości głosowej: **tylko** mikrofon, bez kamery i ekranu) i w oknie rozmowy
//! głosowej/wideo (etap 10: mikrofon i kamera; bez przechwytywania ekranu – dźwięk rozmowy na
//! Linuksie idzie natywnie, `media.rs`, bo WebKitGTK z Debiana nie ma WebRTC). Prośbę daje
//! dopiero działanie użytkownika (przycisk mikrofonu, rozpoczęcie albo odebranie rozmowy).
//! Tą samą drogą okno „Położenie” i okno główne (`location.rs`) dostają zgodę na pomiar położenia (GeoClue). Inne
//! systemy: WebView2 pyta o zgodę sam, Android – Tauri (`RECORD_AUDIO`, `CAMERA`).

use tauri::WebviewWindow;

/// Okno, w którym wolno nagrywać (sam mikrofon).
const RECORDING_WINDOW: &str = "chat";
/// Okno rozmowy głosowej i wideo (mikrofon, kamera, WebRTC).
pub const CALL_WINDOW: &str = "call";
/// Okno rozmowy grupowej – te same prawa co okno rozmowy.
const GROUP_WINDOW: &str = crate::group_calls::WINDOW;

/// Czy prośba dotyczy samego dźwięku (mikrofonu).
#[cfg_attr(mobile, allow(dead_code))]
pub fn audio_only(audio: bool, video: bool) -> bool {
    audio && !video
}

/// Czy prośba o urządzenie jest dozwolona w oknie `label` (dźwięk, obraz z kamery).
#[cfg_attr(mobile, allow(dead_code))]
pub fn allowed(label: &str, audio: bool, video: bool) -> bool {
    match label {
        RECORDING_WINDOW => audio_only(audio, video),
        CALL_WINDOW | GROUP_WINDOW => audio || video,
        _ => false,
    }
}

/// Po zbudowaniu okna: mikrofon dla nagrań, mikrofon i kamera dla rozmów (Linux).
#[cfg_attr(mobile, allow(dead_code))]
pub fn allow_microphone(w: &WebviewWindow) {
    let position = matches!(w.label(), crate::location::WINDOW | "main");
    let media = matches!(w.label(), RECORDING_WINDOW | CALL_WINDOW | GROUP_WINDOW);
    if !media && !position {
        return;
    }
    #[cfg(target_os = "linux")]
    let label = w.label().to_owned();
    #[cfg(target_os = "linux")]
    {
        let res = w.with_webview(move |pw| {
            use webkit2gtk::glib::object::{Cast, ObjectExt};
            use webkit2gtk::{
                GeolocationPermissionRequest, PermissionRequestExt, SettingsExt,
                UserMediaPermissionRequest, UserMediaPermissionRequestExt, WebViewExt,
            };
            let view = pw.inner();
            if !position && let Some(settings) = WebViewExt::settings(&view) {
                settings.set_enable_media_stream(true);
            }
            view.connect_permission_request(move |_, req| {
                match req.downcast_ref::<UserMediaPermissionRequest>() {
                    Some(m)
                        if allowed(&label, m.is_for_audio_device(), m.is_for_video_device()) =>
                    {
                        req.allow()
                    }
                    // Położenie: okno zgody i okno główne (stała zgoda dla wtyczki – `location.rs`).
                    None if position && req.is::<GeolocationPermissionRequest>() => req.allow(),
                    _ => req.deny(),
                }
                true
            });
        });
        if let Err(e) = res {
            eprintln!("Hejka IM: mikrofon w oknie rozmowy niedostępny: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_microphone_is_allowed() {
        assert!(super::audio_only(true, false));
        assert!(!super::audio_only(true, true));
        assert!(!super::audio_only(false, true));
        assert!(!super::audio_only(false, false));
    }

    #[test]
    fn camera_only_in_the_call_window() {
        assert!(super::allowed("call", true, true));
        assert!(super::allowed("call", false, true));
        assert!(super::allowed("group-call", true, true));
        assert!(!super::allowed("chat", true, true));
        assert!(super::allowed("chat", true, false));
        assert!(!super::allowed("main", true, false));
    }
}
