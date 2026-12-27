//! Rozmycie tła za oknami na Waylandzie (Linux): protokół `ext-background-effect-v1`, m.in. KDE Plasma.
//!
//! Odpowiednik efektów Fluent z Windows: kompozytor rozmywa to, co jest za oknem, a arkusz (`system.css`,
//! `data-hk-fluent="blur"`) maluje półprzezroczyste tła. Korzystamy z połączenia GTK z kompozytorem, na własnej
//! kolejce zdarzeń. Bez protokołu (GNOME, X11, starsza Plasma) opcji w Ustawieniach nie ma. Wszystko w wątku GTK.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_compositor, wl_region, wl_registry, wl_surface};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1::{self, Capability, ExtBackgroundEffectManagerV1},
    ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
};

/// Kompozytor umie rozmywać – ustawiane przy pierwszym oknie.
static SUPPORTED: AtomicBool = AtomicBool::new(false);

/// Odbiorca zdarzeń: interesują nas tylko możliwości kompozytora.
#[derive(Default)]
struct Events {
    blur: bool,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Events {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtBackgroundEffectManagerV1, ()> for Events {
    fn event(
        state: &mut Self,
        _: &ExtBackgroundEffectManagerV1,
        event: ext_background_effect_manager_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_background_effect_manager_v1::Event::Capabilities { flags } = event {
            state.blur = matches!(flags, WEnum::Value(c) if c.contains(Capability::Blur));
        }
    }
}

delegate_noop!(Events: wl_compositor::WlCompositor);
delegate_noop!(Events: wl_region::WlRegion);
delegate_noop!(Events: ExtBackgroundEffectSurfaceV1);

struct Blur {
    conn: Connection,
    qh: QueueHandle<Events>,
    manager: ExtBackgroundEffectManagerV1,
    compositor: wl_compositor::WlCompositor,
    /// Kolejka musi żyć tak długo jak obiekty.
    _queue: wayland_client::EventQueue<Events>,
}

impl Blur {
    fn connect() -> Option<Blur> {
        let display = gtk::gdk::Display::default()?;
        if display.type_().name() != "GdkWaylandDisplay" {
            return None;
        }
        let ptr: *mut gtk::gdk::ffi::GdkDisplay = display.to_glib_none().0;
        // SAFETY: `display` jest typu GdkWaylandDisplay (sprawdzone wyżej) i żyje do końca programu.
        let wl = unsafe { gdk_wayland_sys::gdk_wayland_display_get_wl_display(ptr.cast()) };
        if wl.is_null() {
            return None;
        }
        // SAFETY: żywy `wl_display` z GTK; nie zamykamy go (połączenie obce).
        let conn = Connection::from_backend(unsafe { Backend::from_foreign_display(wl.cast()) });
        let (globals, mut queue) = registry_queue_init::<Events>(&conn).ok()?;
        let qh = queue.handle();
        let manager = globals.bind(&qh, 1..=1, ()).ok()?;
        let compositor = globals.bind(&qh, 1..=1, ()).ok()?;
        let mut events = Events::default();
        queue.roundtrip(&mut events).ok()?;
        events.blur.then_some(Blur {
            conn,
            qh,
            manager,
            compositor,
            _queue: queue,
        })
    }

    /// Rozmycie za całą powierzchnią okna.
    fn add(&self, surface: *mut c_void) -> Option<ExtBackgroundEffectSurfaceV1> {
        // SAFETY: `surface` to żywa powierzchnia pokazanego okna GTK z tego samego połączenia.
        let id = unsafe { ObjectId::from_ptr(wl_surface::WlSurface::interface(), surface.cast()) };
        let surface = wl_surface::WlSurface::from_id(&self.conn, id.ok()?).ok()?;
        let effect = self.manager.get_background_effect(&surface, &self.qh, ());
        let region = self.compositor.create_region(&self.qh, ());
        region.add(0, 0, i32::MAX, i32::MAX);
        effect.set_blur_region(Some(&region));
        region.destroy();
        let _ = self.conn.flush();
        Some(effect)
    }

    fn remove(&self, effect: &ExtBackgroundEffectSurfaceV1) {
        effect.destroy();
        let _ = self.conn.flush();
    }
}

#[derive(Default)]
struct State {
    blur: Option<Blur>,
    on: bool,
    /// Okna programu i nałożone efekty – według adresu okna GTK.
    windows: Vec<gtk::glib::WeakRef<gtk::Window>>,
    effects: HashMap<usize, ExtBackgroundEffectSurfaceV1>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

impl State {
    fn set(&mut self, w: &gtk::Window, on: bool) {
        let Some(blur) = &self.blur else { return };
        let key = w.as_ptr() as usize;
        if !on {
            if let Some(effect) = self.effects.remove(&key) {
                blur.remove(&effect);
                w.queue_draw();
            }
            return;
        }
        if self.effects.contains_key(&key) || !w.is_mapped() {
            return;
        }
        let Some(gdk) = w.window() else { return };
        if gdk.type_().name() != "GdkWaylandWindow" {
            return;
        }
        let ptr: *mut gtk::gdk::ffi::GdkWindow = gdk.to_glib_none().0;
        // SAFETY: okno GDK typu GdkWaylandWindow (sprawdzone wyżej).
        let surface = unsafe { gdk_wayland_sys::gdk_wayland_window_get_wl_surface(ptr.cast()) };
        if surface.is_null() {
            return;
        }
        if let Some(effect) = blur.add(surface.cast()) {
            self.effects.insert(key, effect);
            // Kompozytor stosuje rozmycie z następną klatką okna.
            w.queue_draw();
        }
    }
}

fn with_state(f: impl FnOnce(&mut State)) {
    STATE.with(|s| {
        // Zdarzenie okna w trakcie zmiany (zagnieżdżone) – pomijane zamiast paniki.
        if let Ok(mut s) = s.try_borrow_mut() {
            f(s.get_or_insert_with(|| {
                let blur = Blur::connect();
                SUPPORTED.store(blur.is_some(), Ordering::Relaxed);
                State {
                    blur,
                    ..State::default()
                }
            }));
        }
    });
}

/// Czy kompozytor rozmywa tło okien.
pub fn supported() -> bool {
    SUPPORTED.load(Ordering::Relaxed)
}

/// Nowe okno: efekt przy każdym pokazaniu (GTK tworzy wtedy powierzchnię od nowa), zdjęty przy ukryciu.
/// `on` – rozmycie włączone w ustawieniach. Wątek GTK.
pub fn watch(w: &gtk::Window, on: bool) {
    w.connect_map(|w| {
        with_state(|s| {
            let on = s.on;
            s.set(w, on);
        });
    });
    w.connect_unmap(|w| with_state(|s| s.set(w, false)));
    with_state(|s| {
        s.on = on;
        s.windows.retain(|w| w.upgrade().is_some());
        s.windows.push(w.downgrade());
        s.set(w, on);
    });
}

/// Zmiana ustawienia – we wszystkich oknach. Wątek GTK.
pub fn set(on: bool) {
    with_state(|s| {
        s.on = on;
        for w in s
            .windows
            .iter()
            .filter_map(gtk::glib::WeakRef::upgrade)
            .collect::<Vec<_>>()
        {
            s.set(&w, on);
        }
    });
}
