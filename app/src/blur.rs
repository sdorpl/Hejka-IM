//! Rozmycie tła za oknami na Waylandzie (Linux): protokół `ext-background-effect-v1`, m.in. KDE Plasma.
//!
//! Odpowiednik efektów Fluent z Windows: kompozytor rozmywa to, co jest za oknem, a arkusz (`system.css`,
//! `data-hk-fluent="blur"`) maluje półprzezroczyste tła. Korzystamy z połączenia GTK z kompozytorem, na własnej
//! kolejce zdarzeń. To samo rozmycie dostaje szkło skórki z przezroczystą ramką (`skin.frame_transparent`) – tylko pod
//! zaokrągloną taflą `#frame-bg`, bez marginesu cienia. Bez protokołu (GNOME, X11, starsza Plasma) opcji w Ustawieniach nie ma. Wszystko w wątku GTK.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

use gtk::gdk::WindowState;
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

/// Promień rogów obszaru rozmycia pod ramką skórki (px) – jak domyślne zaokrąglenie ramek programu.
const RADIUS: i32 = 8;

/// Co rozmywać za oknem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    /// Całe okno (wygląd systemowy).
    Window,
    /// Tafla ramki skórki: okno bez marginesu cienia (px), z zaokrąglonymi rogami. Tylko okna z własną ramką.
    Frame { shadow: i32 },
}

impl Area {
    /// Prostokąty (x, y, szerokość, wysokość) obszaru w oknie `w`×`h`; `flat` – okno zmaksymalizowane albo
    /// przyklejone do krawędzi (bez cienia i zaokrągleń, jak w `common.js`).
    fn rects(self, (w, h): (i32, i32), flat: bool) -> Vec<(i32, i32, i32, i32)> {
        let shadow = match self {
            Area::Window => return vec![(0, 0, i32::MAX, i32::MAX)],
            Area::Frame { .. } if flat => return vec![(0, 0, w, h)],
            Area::Frame { shadow } => shadow,
        };
        let (w, h) = (w - 2 * shadow, h - 2 * shadow);
        if w <= 2 * RADIUS || h <= 2 * RADIUS {
            return Vec::new();
        }
        let mut out = vec![(shadow, shadow + RADIUS, w, h - 2 * RADIUS)];
        for y in 0..RADIUS {
            let (r, dy) = (f64::from(RADIUS), f64::from(RADIUS - y) - 0.5);
            #[allow(clippy::cast_possible_truncation)] // 0–8
            let inset = (r - (r * r - dy * dy).sqrt()).ceil() as i32;
            let (x, width) = (shadow + inset, w - 2 * inset);
            out.push((x, shadow + y, width, 1));
            out.push((x, shadow + h - 1 - y, width, 1));
        }
        out
    }
}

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

    /// Efekt rozmycia powierzchni okna (jeszcze bez obszaru).
    fn add(&self, surface: *mut c_void) -> Option<ExtBackgroundEffectSurfaceV1> {
        // SAFETY: `surface` to żywa powierzchnia pokazanego okna GTK z tego samego połączenia.
        let id = unsafe { ObjectId::from_ptr(wl_surface::WlSurface::interface(), surface.cast()) };
        let surface = wl_surface::WlSurface::from_id(&self.conn, id.ok()?).ok()?;
        Some(self.manager.get_background_effect(&surface, &self.qh, ()))
    }

    fn region(&self, effect: &ExtBackgroundEffectSurfaceV1, rects: &[(i32, i32, i32, i32)]) {
        let region = self.compositor.create_region(&self.qh, ());
        for &(x, y, w, h) in rects {
            region.add(x, y, w, h);
        }
        effect.set_blur_region(Some(&region));
        region.destroy();
        let _ = self.conn.flush();
    }

    fn remove(&self, effect: &ExtBackgroundEffectSurfaceV1) {
        effect.destroy();
        let _ = self.conn.flush();
    }
}

struct Effect {
    surface: ExtBackgroundEffectSurfaceV1,
    rects: Vec<(i32, i32, i32, i32)>,
}

#[derive(Default)]
struct State {
    blur: Option<Blur>,
    area: Option<Area>,
    /// Okna programu (i czy mają własną ramkę) oraz nałożone efekty z obszarem – według adresu okna GTK.
    windows: Vec<(gtk::glib::WeakRef<gtk::Window>, bool)>,
    effects: HashMap<usize, Effect>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

impl State {
    /// Stan okna według `area`; `framed` – okno ma własną ramkę (tylko ono ma szkło skórki).
    fn sync(&mut self, w: &gtk::Window, framed: bool) {
        let area = self.area.filter(|a| framed || matches!(a, Area::Window));
        self.set(w, area);
    }

    fn set(&mut self, w: &gtk::Window, area: Option<Area>) {
        let Some(blur) = &self.blur else { return };
        let key = w.as_ptr() as usize;
        let Some(area) = area else {
            if let Some(effect) = self.effects.remove(&key) {
                blur.remove(&effect.surface);
                w.queue_draw();
            }
            return;
        };
        if !w.is_mapped() {
            return;
        }
        let Some(gdk) = w.window() else { return };
        let flat = gdk.state().intersects(
            WindowState::MAXIMIZED
                | WindowState::FULLSCREEN
                | WindowState::TILED
                | WindowState::TOP_TILED
                | WindowState::RIGHT_TILED
                | WindowState::BOTTOM_TILED
                | WindowState::LEFT_TILED,
        );
        let rects = area.rects((w.allocated_width(), w.allocated_height()), flat);
        if let Some(effect) = self.effects.get_mut(&key) {
            if effect.rects != rects {
                blur.region(&effect.surface, &rects);
                effect.rects = rects;
                w.queue_draw();
            }
            return;
        }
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
            blur.region(&effect, &rects);
            self.effects.insert(
                key,
                Effect {
                    surface: effect,
                    rects,
                },
            );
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
/// Obszar pod ramką skórki idzie za rozmiarem i stanem okna. `area` – co rozmywać (`None` – nic),
/// `framed` – okno ma własną ramkę. Wątek GTK.
pub fn watch(w: &gtk::Window, framed: bool, area: Option<Area>) {
    w.connect_map(move |w| with_state(|s| s.sync(w, framed)));
    w.connect_size_allocate(move |w, _| with_state(|s| s.sync(w, framed)));
    w.connect_window_state_event(move |w, _| {
        with_state(|s| s.sync(w, framed));
        gtk::glib::Propagation::Proceed
    });
    w.connect_unmap(|w| with_state(|s| s.set(w, None)));
    with_state(|s| {
        s.area = area;
        s.windows.retain(|(w, _)| w.upgrade().is_some());
        s.windows.push((w.downgrade(), framed));
        s.sync(w, framed);
    });
}

/// Zmiana ustawienia albo skórki – we wszystkich oknach. Wątek GTK.
pub fn set(area: Option<Area>) {
    // Przed pierwszym oknem (start programu) nie ma jeszcze połączenia – `watch` poda stan samo.
    if STATE.with(|s| s.try_borrow().is_ok_and(|s| s.is_none())) {
        return;
    }
    with_state(|s| {
        s.area = area;
        let windows: Vec<_> = s
            .windows
            .iter()
            .filter_map(|(w, framed)| Some((w.upgrade()?, *framed)))
            .collect();
        for (w, framed) in windows {
            s.sync(&w, framed);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_area_skips_the_shadow_and_the_corners() {
        let area = Area::Frame { shadow: 12 };
        let rects = area.rects((300, 200), false);
        let inside = |px: i32, py: i32| {
            rects
                .iter()
                .any(|&(x, y, w, h)| (x..x + w).contains(&px) && (y..y + h).contains(&py))
        };
        // Margines cienia i same rogi – bez rozmycia; środek i środki krawędzi – z rozmyciem.
        for (x, y) in [
            (11, 100),
            (288, 100),
            (150, 11),
            (150, 188),
            (12, 12),
            (287, 187),
        ] {
            assert!(!inside(x, y), "{x},{y}");
        }
        for (x, y) in [(12, 100), (287, 100), (150, 12), (150, 187), (16, 16)] {
            assert!(inside(x, y), "{x},{y}");
        }
        assert_eq!(area.rects((300, 200), true), [(0, 0, 300, 200)]);
        assert!(area.rects((30, 30), false).is_empty());
    }
}
