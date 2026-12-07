//! Różnice okien między systemami stacjonarnymi (Linux, Windows) a Androidem.
//!
//! Na komputerze każde okno programu (rozmowa, ustawienia, usługi) jest osobnym oknem Tauri. Na Androidzie
//! Tauri 2 ma jedną aktywność z jednym WebView – okna są **widokami** w oknie głównym: ramkami `<iframe>`
//! na stosie (`main.js`, „Widoki”), z paskiem tytułu i Wstecz. Rdzeń otwiera, szuka i zamyka okna tylko
//! przez ten moduł, a zdarzenia do okien wysyła przez [`emit_to`] – na Androidzie trafiają do okna
//! głównego, w którym słuchają ramki widoków. Na podstawie AQQ-RS (`app/src/platform.rs`), MIT.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewWindow};

use crate::net::lock;

/// Okno programu do otwarcia.
#[cfg_attr(mobile, allow(dead_code))]
pub struct Win<'a> {
    pub label: &'a str,
    pub title: &'a str,
    /// Strona z `app/ui` (z ewentualnym `#fragmentem`).
    pub url: String,
    /// Rozmiar na komputerze (na Androidzie widok zajmuje cały ekran).
    pub size: (f64, f64),
    pub min_size: (f64, f64),
}

/// Otwarte widoki (Android): etykiety od najstarszego do wierzchniego.
#[derive(Default)]
pub struct Views {
    stack: Mutex<Vec<String>>,
}

/// Najwięcej widoków na stosie (jak w AQQ-RS) – najstarszy wypada.
#[cfg_attr(desktop, allow(dead_code))]
pub const MAX_VIEWS: usize = 8;

#[cfg_attr(desktop, allow(dead_code))]
#[derive(Clone, Serialize)]
struct ViewOpen<'a> {
    label: &'a str,
    title: &'a str,
    /// `None` – widok już jest, tylko na wierzch.
    url: Option<&'a str>,
}

#[cfg_attr(desktop, allow(dead_code))]
impl Views {
    fn contains(&self, label: &str) -> bool {
        lock(&self.stack).iter().any(|l| l == label)
    }

    /// Widok na wierzch stosu (nowy albo przeniesiony); zwraca etykietę, która wypadła ze stosu.
    fn push(&self, label: &str) -> Option<String> {
        let mut stack = lock(&self.stack);
        stack.retain(|l| l != label);
        stack.push(label.to_owned());
        (stack.len() > MAX_VIEWS).then(|| stack.remove(0))
    }

    /// Zamknięty widok; `false` – takiego nie było.
    fn remove(&self, label: &str) -> bool {
        let mut stack = lock(&self.stack);
        let before = stack.len();
        stack.retain(|l| l != label);
        stack.len() != before
    }

    fn top(&self) -> Option<String> {
        lock(&self.stack).last().cloned()
    }
}

/// Otwiera okno albo pokazuje otwarte (`focus` – na wierzch). `Ok(true)` – okno już było.
///
/// Na Androidzie nowe okno bez skupienia (np. rozmowa po wiadomości przychodzącej) się nie otwiera,
/// żeby nie zasłonić bieżącego widoku – wiadomość czeka na liście kontaktów.
pub fn open(app: &AppHandle, win: Win<'_>, focus: bool) -> Result<bool, String> {
    #[cfg(desktop)]
    {
        if let Some(w) = app.get_webview_window(win.label) {
            let _ = w.show();
            if focus {
                bring_to_front(&w);
            }
            return Ok(true);
        }
        tauri::WebviewWindowBuilder::new(app, win.label, tauri::WebviewUrl::App(win.url.into()))
            .title(win.title)
            .inner_size(win.size.0, win.size.1)
            .min_inner_size(win.min_size.0, win.min_size.1)
            .focused(focus)
            .build()
            .map(|_| false)
            .map_err(|e| e.to_string())
    }
    #[cfg(mobile)]
    {
        let views = app.state::<Views>();
        let existed = views.contains(win.label);
        if !existed && !focus {
            return Ok(false);
        }
        if focus || !existed {
            if let Some(dropped) = views.push(win.label) {
                crate::window_closed(app, &dropped);
            }
            let _ = app.emit_to(
                "main",
                "view-open",
                ViewOpen {
                    label: win.label,
                    title: win.title,
                    url: (!existed).then_some(win.url.as_str()),
                },
            );
        }
        Ok(existed)
    }
}

/// Czy okno (widok) jest otwarte.
pub fn is_open(app: &AppHandle, label: &str) -> bool {
    #[cfg(desktop)]
    {
        app.get_webview_window(label).is_some()
    }
    #[cfg(mobile)]
    {
        label == "main" || app.state::<Views>().contains(label)
    }
}

/// Program na ekranie (Android: `visibilitychange` okna głównego, [`app_visible`]).
static VISIBLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Okno główne widoczne albo schowane (Android – program zszedł do tła).
#[tauri::command]
pub fn app_visible(visible: bool) {
    VISIBLE.store(visible, std::sync::atomic::Ordering::Relaxed);
}

/// Czy okno ma skupienie (na Androidzie – widok na wierzchu, gdy program jest na ekranie).
pub fn is_focused(app: &AppHandle, label: &str) -> bool {
    #[cfg(desktop)]
    {
        app.get_webview_window(label)
            .and_then(|w| w.is_focused().ok())
            .unwrap_or(false)
    }
    #[cfg(mobile)]
    {
        VISIBLE.load(std::sync::atomic::Ordering::Relaxed)
            && app.state::<Views>().top().as_deref() == Some(label)
    }
}

/// Zdarzenie do okna o etykiecie `label` (na Androidzie – do okna głównego, gdy widok jest otwarty).
pub fn emit_to<S: Serialize + Clone>(
    app: &AppHandle,
    label: &str,
    event: &str,
    payload: S,
) -> tauri::Result<()> {
    #[cfg(desktop)]
    {
        app.emit_to(label, event, payload)
    }
    #[cfg(mobile)]
    {
        if is_open(app, label) {
            app.emit_to("main", event, payload)
        } else {
            Ok(())
        }
    }
}

/// Zamyka okno (widok).
pub fn close(app: &AppHandle, label: &str) {
    #[cfg(desktop)]
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.close();
    }
    #[cfg(mobile)]
    if app.state::<Views>().remove(label) {
        let _ = app.emit_to("main", "view-close", label);
        crate::window_closed(app, label);
    }
}

/// Widok zamknięty w oknie głównym (Wstecz, „Zamknij” w widoku) – tylko Android.
#[tauri::command]
pub fn view_closed(app: AppHandle, label: String) {
    if label.len() <= 32 && app.state::<Views>().remove(&label) {
        crate::window_closed(&app, &label);
    }
}

/// Pokazuje okno na wierzchu (przywraca zminimalizowane i daje mu skupienie).
pub fn bring_to_front<R: Runtime>(w: &WebviewWindow<R>) {
    let _ = w.show();
    #[cfg(desktop)]
    let _ = w.unminimize();
    let _ = w.set_focus();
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
    // Odczyt DNS systemu czeka na kontekst Androida ([`init_dns`]).
    #[cfg(target_os = "android")]
    hejka_xmpp::dns::set_mode(hejka_xmpp::dns::Mode::Pending);
}

/// Android: kontekst dla `hickory-resolver` (serwery DNS systemu → rekordy SRV) – w osobnym wątku,
/// bo aktywność może jeszcze nie istnieć. Udane ustawienie włącza odczyt SRV; nieudane – drogę
/// zapasową bez SRV (`hejka_xmpp::dns`) i wpis w logu. Na komputerach nic nie robi.
pub fn init_dns() {
    #[cfg(target_os = "android")]
    std::thread::spawn(|| {
        use hejka_xmpp::dns::{Mode, set_mode};
        let mut last = String::new();
        // Do ~10 s na utworzenie aktywności (tao zapisuje jej kontekst w `onActivityCreate`).
        for _ in 0..50 {
            match std::panic::catch_unwind(android_dns::init) {
                Ok(Ok(())) => {
                    set_mode(Mode::System);
                    eprintln!("hejka: DNS systemu (SRV) dostępny");
                    return;
                }
                Ok(Err(android_dns::Error::NoActivity)) => {
                    last = "brak aktywności".to_owned();
                }
                Ok(Err(android_dns::Error::Failed(e))) => {
                    last = e;
                    break;
                }
                Err(_) => {
                    last = "panika przy ustawianiu kontekstu".to_owned();
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        set_mode(Mode::Fallback);
        eprintln!("hejka: DNS systemu niedostępny ({last}) – połączenia bez rekordów SRV");
    });
}

/// Ustawienie kontekstu Androida (`ndk-context`) raz na proces: JavaVM i globalna referencja do
/// kontekstu **aplikacji** (żyje tyle co proces – aktywność może zostać zamknięta, gdy usługa
/// połączenia trzyma proces). JavaVM i aktywność daje `tao` (Tauri), JNI – jego `jni`; bez nowych
/// zależności poza `ndk-context`.
#[cfg(target_os = "android")]
mod android_dns {
    use std::sync::Mutex;

    use tauri::tao::platform::android::prelude::{jni, main_android_context};

    pub enum Error {
        /// Aktywność jeszcze nie powstała – można spróbować później.
        NoActivity,
        Failed(String),
    }

    /// `true` – kontekst ustawiony (`initialize_android_context` panikuje przy drugim wywołaniu).
    static DONE: Mutex<bool> = Mutex::new(false);

    pub fn init() -> Result<(), Error> {
        let mut done = DONE.lock().unwrap_or_else(|p| p.into_inner());
        if *done {
            return Ok(());
        }
        let ctx = main_android_context().ok_or(Error::NoActivity)?;
        if ctx.java_vm.is_null() || ctx.context_jobject.is_null() {
            return Err(Error::NoActivity);
        }
        let failed = |what: &str, e: jni::errors::Error| Error::Failed(format!("{what}: {e}"));
        // SAFETY: wskaźnik JavaVM procesu z `tao` (ważny do końca procesu).
        let vm = unsafe { jni::JavaVM::from_raw(ctx.java_vm.cast()) }
            .map_err(|e| failed("JavaVM", e))?;
        let mut env = vm
            .attach_current_thread()
            .map_err(|e| failed("wątek JNI", e))?;
        // SAFETY: globalna referencja aktywności trzymana przez `tao`/`wry`; tylko pożyczona
        // (`JObject` nie zwalnia referencji przy porzuceniu).
        let activity = unsafe { jni::objects::JObject::from_raw(ctx.context_jobject.cast()) };
        let app_ctx = env
            .call_method(
                &activity,
                "getApplicationContext",
                "()Landroid/content/Context;",
                &[],
            )
            .and_then(|v| v.l());
        let app_ctx = match app_ctx {
            Ok(o) if !o.is_null() => o,
            Ok(_) => return Err(Error::Failed("brak kontekstu aplikacji".to_owned())),
            Err(e) => {
                if env.exception_check().unwrap_or(false) {
                    let _ = env.exception_clear();
                }
                return Err(failed("getApplicationContext", e));
            }
        };
        let global = env
            .new_global_ref(app_ctx)
            .map_err(|e| failed("referencja kontekstu", e))?;
        let raw = global.as_obj().as_raw();
        // Referencja na cały czas życia procesu – `ndk-context` trzyma surowy wskaźnik.
        std::mem::forget(global);
        // SAFETY: ważne wskaźniki (JavaVM procesu, globalna referencja powyżej); jednokrotnie –
        // pilnuje `DONE` pod blokadą; nikt inny w procesie go nie ustawia (tao 0.35 tego nie robi).
        unsafe { ndk_context::initialize_android_context(ctx.java_vm, raw.cast()) };
        *done = true;
        Ok(())
    }
}

/// Android: pytanie o zgodę na powiadomienia (Android 13+) przy starcie, gdy program jest na ekranie –
/// w osobnym wątku, bo czeka na odpowiedź użytkownika. Odmowa – bez powiadomień, bez ponawiania.
pub fn ask_notifications(app: &AppHandle) {
    #[cfg(mobile)]
    {
        use tauri_plugin_notification::{NotificationExt, PermissionState};
        let app = app.clone();
        std::thread::spawn(move || {
            let n = app.notification();
            if matches!(
                n.permission_state(),
                Ok(PermissionState::Prompt | PermissionState::PromptWithRationale)
            ) {
                let _ = n.request_permission();
            }
        });
    }
    #[cfg(desktop)]
    let _ = app;
}

/// Powiadomienie systemu (Android – zamiast dymków); tylko ze zgodą użytkownika ([`ask_notifications`]).
#[cfg_attr(desktop, allow(dead_code))]
pub fn notify(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::{NotificationExt, PermissionState};
    let n = app.notification();
    if !matches!(n.permission_state(), Ok(PermissionState::Granted)) {
        return;
    }
    #[cfg_attr(not(target_os = "android"), allow(unused_mut))]
    let mut b = n.builder().title(title).body(body);
    // Jednobarwna sylwetka dymku (`app/icons/android/drawable-*/ic_stat_hejka.png`) – pasek stanu
    // maluje małą ikonę jednym kolorem, kolorowa ikona programu byłaby białym kwadratem.
    #[cfg(target_os = "android")]
    {
        b = b.icon("ic_stat_hejka");
    }
    let _ = b.show();
}

/// Android: usługa pierwszoplanowa `ConnectionService` (`packaging/android/`) trzyma proces przy życiu,
/// dopóki któreś konto łączy się albo jest połączone – bez niej system zamraża program po zejściu
/// z ekranu. Decyduje rdzeń (stan kont w `net.rs`), nie okno: JS programu w tle nie działa. Plugin
/// `ConnectionPlugin.kt` przyjmuje tylko wartość logiczną i nie ma uprawnień dla JS. Na podstawie AQQ-RS
/// (`app/src/platform.rs`, `android_service`), MIT.
#[cfg(target_os = "android")]
mod android {
    use std::sync::atomic::{AtomicU8, Ordering};

    use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager, Wry};

    pub struct Connection {
        handle: PluginHandle<Wry>,
        /// Ostatnio wysłany stan: 0 – bez usługi, 1 – z usługą, 2 – jeszcze nic.
        last: AtomicU8,
    }

    pub fn init() -> TauriPlugin<Wry> {
        Builder::new("hejka-connection")
            .setup(|app, api| {
                let handle = api.register_android_plugin("pl.hejka.im", "ConnectionPlugin")?;
                app.manage(Connection {
                    handle,
                    last: AtomicU8::new(2),
                });
                Ok(())
            })
            .build()
    }

    fn plugin(app: &AppHandle) -> Option<PluginHandle<Wry>> {
        app.try_state::<Connection>().map(|c| c.handle.clone())
    }

    pub fn set(app: &AppHandle, keep: bool) {
        let Some(c) = app.try_state::<Connection>() else {
            return;
        };
        if c.last.swap(u8::from(keep), Ordering::SeqCst) == u8::from(keep) {
            return;
        }
        let handle = c.handle.clone();
        // Wywołanie czeka na Kotlina – poza wątkiem sieci i bez blokady stanu.
        std::thread::spawn(move || {
            let _ = handle.run_mobile_plugin::<serde_json::Value>(
                "setConnected",
                serde_json::json!({ "connected": keep }),
            );
        });
    }

    #[derive(serde::Deserialize)]
    struct Battery {
        unrestricted: bool,
    }

    pub fn battery_unrestricted(app: &AppHandle) -> Option<bool> {
        plugin(app)?
            .run_mobile_plugin::<Battery>("batteryStatus", ())
            .ok()
            .map(|b| b.unrestricted)
    }

    pub fn battery_request(app: &AppHandle) {
        if let Some(p) = plugin(app) {
            let _ = p.run_mobile_plugin::<serde_json::Value>("batteryRequest", ());
        }
    }
}

/// Plugin usługi połączenia w tle (tylko Android).
#[cfg(target_os = "android")]
pub fn connection_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    android::init()
}

/// Android: utrzymuj program w tle, dopóki któreś konto łączy się, jest połączone albo czeka na
/// ponowienie. Na komputerach nic nie robi.
pub fn set_background_connection(app: &AppHandle, keep: bool) {
    #[cfg(target_os = "android")]
    android::set(app, keep);
    #[cfg(not(target_os = "android"))]
    let _ = (app, keep);
}

#[derive(Serialize)]
pub struct Background {
    /// Ustawienie dotyczy tego systemu (Android).
    supported: bool,
    /// System nie usypia programu (wyjątek od optymalizacji baterii).
    unrestricted: bool,
}

/// Ustawienia → Ogólne → „Działanie w tle” (Android): czy program ma wyjątek od oszczędzania baterii.
#[tauri::command]
pub async fn background_status(app: AppHandle) -> Background {
    #[cfg(target_os = "android")]
    {
        let unrestricted = android::battery_unrestricted(&app);
        Background {
            supported: unrestricted.is_some(),
            unrestricted: unrestricted.unwrap_or(false),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Background {
            supported: false,
            unrestricted: false,
        }
    }
}

/// Systemowe pytanie o wyjątek od oszczędzania baterii (bez danych wejściowych; Kotlin ogranicza
/// częstotliwość).
#[tauri::command]
pub async fn background_request(app: AppHandle) {
    #[cfg(target_os = "android")]
    android::battery_request(&app);
    #[cfg(not(target_os = "android"))]
    let _ = app;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_stack_moves_known_views_up_and_drops_the_oldest() {
        let v = Views::default();
        assert_eq!(v.push("settings"), None);
        assert_eq!(v.push("chat"), None);
        assert_eq!(v.push("settings"), None);
        assert_eq!(v.top().as_deref(), Some("settings"));
        assert!(v.contains("chat"));
        for i in 0..MAX_VIEWS - 2 {
            assert_eq!(v.push(&format!("w{i}")), None);
        }
        assert_eq!(v.push("ostatni").as_deref(), Some("chat"));
        assert!(!v.contains("chat"));
        assert!(v.remove("settings"));
        assert!(!v.remove("settings"));
    }
}
