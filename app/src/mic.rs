//! Mikrofon w oknie rozmowy na Linuksie (nagranie wiadomości głosowej). WebKitGTK ma domyślnie
//! wyłączone `getUserMedia`, a wry go nie włącza: tu włączamy strumienie mediów w ustawieniach
//! widoku i przyjmujemy **tylko** prośby o sam mikrofon (bez kamery i bez ekranu). Prośbę daje
//! dopiero kliknięcie przycisku mikrofonu – strona programu nie nagrywa sama. Inne systemy:
//! WebView2 pyta o zgodę sam, Android – Tauri (uprawnienie `RECORD_AUDIO`).

use tauri::WebviewWindow;

/// Okno, w którym wolno nagrywać.
const RECORDING_WINDOW: &str = "chat";

/// Czy prośba dotyczy samego dźwięku (mikrofonu).
#[cfg_attr(mobile, allow(dead_code))]
pub fn audio_only(audio: bool, video: bool) -> bool {
    audio && !video
}

/// Po zbudowaniu okna rozmowy: mikrofon dla nagrań (Linux).
#[cfg_attr(mobile, allow(dead_code))]
pub fn allow_microphone(w: &WebviewWindow) {
    if w.label() != RECORDING_WINDOW {
        return;
    }
    #[cfg(target_os = "linux")]
    {
        let res = w.with_webview(|pw| {
            use webkit2gtk::glib::object::Cast;
            use webkit2gtk::{
                PermissionRequestExt, SettingsExt, UserMediaPermissionRequest,
                UserMediaPermissionRequestExt, WebViewExt,
            };
            let view = pw.inner();
            if let Some(settings) = WebViewExt::settings(&view) {
                settings.set_enable_media_stream(true);
            }
            view.connect_permission_request(|_, req| {
                match req.downcast_ref::<UserMediaPermissionRequest>() {
                    Some(m) if audio_only(m.is_for_audio_device(), m.is_for_video_device()) => {
                        req.allow()
                    }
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
}
