//! Różnice okien między systemami stacjonarnymi (Linux, Windows) a Androidem. Na Androidzie Tauri 2
//! ma jedną aktywność z jednym WebView: nie ma minimalizacji, skupienia przy tworzeniu okna ani
//! zasobnika – te wywołania są tutaj, żeby reszta kodu kompilowała się wszędzie bez `cfg`.

use tauri::{Manager, Runtime, WebviewWindow, WebviewWindowBuilder};

/// Pokazuje okno na wierzchu (przywraca zminimalizowane i daje mu skupienie).
pub fn bring_to_front<R: Runtime>(w: &WebviewWindow<R>) {
    let _ = w.show();
    #[cfg(desktop)]
    let _ = w.unminimize();
    let _ = w.set_focus();
}

/// Czy nowe okno ma dostać skupienie (na Androidzie bez znaczenia).
pub fn focused<'a, R: Runtime, M: Manager<R>>(
    b: WebviewWindowBuilder<'a, R, M>,
    focus: bool,
) -> WebviewWindowBuilder<'a, R, M> {
    #[cfg(desktop)]
    {
        b.focused(focus)
    }
    #[cfg(mobile)]
    {
        let _ = focus;
        b
    }
}

/// Przygotowanie procesu – na samym początku `run()`, zanim powstaną inne wątki.
///
/// Android nie ma `/etc/ssl`: `rustls-native-certs` (TLS do serwera XMPP) czyta wtedy urzędy
/// certyfikacji z katalogu wskazanego przez `SSL_CERT_DIR` (pliki PEM systemu). Na podstawie AQQ-RS
/// (`app/src/lib.rs`, `android_cert_dir`), MIT.
pub fn init_process() {
    #[cfg(target_os = "android")]
    if std::env::var_os("SSL_CERT_DIR").is_none() && std::env::var_os("SSL_CERT_FILE").is_none() {
        // SAFETY: wywołane jako pierwsze w `run()`, zanim program uruchomi inne wątki.
        unsafe { std::env::set_var("SSL_CERT_DIR", "/system/etc/security/cacerts") };
    }
}
