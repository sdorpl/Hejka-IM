//! Dymek w rogu ekranu na Waylandzie (Linux).
//!
//! Na Waylandzie program nie wybiera położenia zwykłego okna – kompozytor (np. KWin) stawia dymek na
//! środku ekranu. Protokół layer-shell (KDE Plasma, kompozytory wlroots: Sway, Hyprland…) pozwala
//! przypiąć powierzchnię do krawędzi ekranu; obsługuje go biblioteka `libgtk-layer-shell` (MIT,
//! https://github.com/wmww/gtk-layer-shell). Wczytujemy ją w czasie działania, nie linkujemy: bez niej
//! (albo na GNOME, który protokołu nie ma) program działa jak dotąd – dymek tam, gdzie postawi go
//! kompozytor. Gotowy crate `gtk-layer-shell` linkuje bibliotekę na stałe, przez co program nie
//! uruchomiłby się bez niej.

use std::ffi::{c_char, c_int, c_void};
use std::sync::OnceLock;

/// Nazwa biblioteki (pakiet Debiana `libgtk-layer-shell0`).
const LIBRARY: &str = "libgtk-layer-shell.so.0";

/// Warstwa nad zwykłymi oknami (`GTK_LAYER_SHELL_LAYER_OVERLAY`).
const LAYER_OVERLAY: c_int = 3;
/// Krawędzie (`GtkLayerShellEdge`).
const EDGE_RIGHT: c_int = 1;
const EDGE_BOTTOM: c_int = 3;
/// Dymek nie zabiera klawiatury (`GTK_LAYER_SHELL_KEYBOARD_MODE_NONE`).
const KEYBOARD_NONE: c_int = 0;

type GtkWindowPtr = *mut c_void;

/// Funkcje biblioteki (podpisy z `gtk-layer-shell.h`, wersja ≥ 0.6).
struct Api {
    is_supported: unsafe extern "C" fn() -> c_int,
    init_for_window: unsafe extern "C" fn(GtkWindowPtr),
    set_namespace: unsafe extern "C" fn(GtkWindowPtr, *const c_char),
    set_layer: unsafe extern "C" fn(GtkWindowPtr, c_int),
    set_anchor: unsafe extern "C" fn(GtkWindowPtr, c_int, c_int),
    set_margin: unsafe extern "C" fn(GtkWindowPtr, c_int, c_int),
    set_keyboard_mode: unsafe extern "C" fn(GtkWindowPtr, c_int),
    /// Biblioteka zostaje wczytana do końca programu (wskaźniki wyżej z niej pochodzą).
    _lib: libloading::Library,
}

impl Api {
    fn load() -> Option<Api> {
        // SAFETY: wczytanie biblioteki systemu; jej konstruktory nie mają warunków wstępnych.
        let lib = unsafe { libloading::Library::new(LIBRARY) }.ok()?;
        // SAFETY: typy zgodne z deklaracjami w `gtk-layer-shell.h`; brak symbolu (stara wersja) =
        // biblioteka nieużywana.
        unsafe {
            Some(Api {
                is_supported: *lib.get(b"gtk_layer_is_supported\0").ok()?,
                init_for_window: *lib.get(b"gtk_layer_init_for_window\0").ok()?,
                set_namespace: *lib.get(b"gtk_layer_set_namespace\0").ok()?,
                set_layer: *lib.get(b"gtk_layer_set_layer\0").ok()?,
                set_anchor: *lib.get(b"gtk_layer_set_anchor\0").ok()?,
                set_margin: *lib.get(b"gtk_layer_set_margin\0").ok()?,
                set_keyboard_mode: *lib.get(b"gtk_layer_set_keyboard_mode\0").ok()?,
                _lib: lib,
            })
        }
    }
}

/// Biblioteka, gdy jest i kompozytor zna protokół; wywoływać w wątku GTK.
fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| {
        let api = Api::load()?;
        // SAFETY: wywołanie bez argumentów; GTK już działa (okna programu istnieją).
        (unsafe { (api.is_supported)() } != 0).then_some(api)
    })
    .as_ref()
}

/// Przypina jeszcze niepokazane okno do prawego dolnego rogu ekranu z odstępem `margin` (px
/// logiczne) – nad oknami, bez zabierania klawiatury; `false` – nie da się (okno zostaje zwykłe).
/// Okno nie może być jeszcze zrealizowane (przed pierwszym pokazaniem). Wywoływać w wątku GTK.
pub fn pin_bottom_right(window: &gtk::Window, margin: i32, bottom: i32) -> bool {
    use gtk::glib::translate::ToGlibPtr;
    use gtk::prelude::WidgetExt;
    let Some(api) = api() else {
        return false;
    };
    if window.is_realized() {
        return false;
    }
    let ptr: *mut gtk::ffi::GtkWindow = window.to_glib_none().0;
    let ptr = ptr.cast::<c_void>();
    // SAFETY: `ptr` to żywe okno GTK (trzymane przez `window`), wywołania w wątku GTK przed
    // realizacją okna – tak, jak wymaga biblioteka; napis zakończony zerem.
    unsafe {
        (api.init_for_window)(ptr);
        (api.set_namespace)(ptr, c"hejka-im-popup".as_ptr());
        (api.set_layer)(ptr, LAYER_OVERLAY);
        (api.set_anchor)(ptr, EDGE_RIGHT, 1);
        (api.set_anchor)(ptr, EDGE_BOTTOM, 1);
        (api.set_margin)(ptr, EDGE_RIGHT, margin);
        (api.set_margin)(ptr, EDGE_BOTTOM, bottom);
        (api.set_keyboard_mode)(ptr, KEYBOARD_NONE);
    }
    true
}
