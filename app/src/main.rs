// Bez okna konsoli w wydaniu na Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
fn init_linux_env() {
    // W AppImage renderer DMA-BUF WebKit2GTK potrafi zawieszać aplikację przy niezgodności
    // bibliotek GPU/Mesa; w paczce .deb zostawiamy domyślne ustawienie systemowe.
    if std::env::var_os("APPIMAGE").is_some()
        && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
    {
        // SAFETY: wywołane na początku main(), zanim powstaną jakiekolwiek wątki.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    init_linux_env();
    hejka_app_lib::run();
}
