//! Ikony, które zmienia skórka poza arkuszami okien (etap 5c): ikony dodatków (zestaw `icon_set/<dodatek>/`)
//! oraz – tylko na komputerze – ikona okien programu i zasobnika (`app.png`, `tray.png`). Pliki sprawdza
//! `hejka-theme` przy wczytaniu skórki; tu tylko wybór i zapis szablonu dla autora.

use std::collections::BTreeMap;
#[cfg(desktop)]
use std::path::Path;

#[cfg(desktop)]
use base64::Engine;
use hejka_theme::plugin::ICON_STATES;
use tauri::AppHandle;
#[cfg(desktop)]
use tauri::{Emitter, Manager};

/// Ikony dodatku: `own` z jego paczki, podmienione tymi ze skórki.
fn overlay(
    own: &mut BTreeMap<String, String>,
    skin: Option<&BTreeMap<String, String>>,
    keep: impl Fn(&str) -> bool,
) {
    for (key, url) in skin.into_iter().flatten().filter(|(k, _)| keep(k)) {
        own.insert(key.clone(), url.clone());
    }
}

/// Podmienia ikony stanów sieci dodatku `id` (`protocol.icons`) tymi ze skórki.
pub fn protocol_icons(app: &AppHandle, id: &str, own: &mut BTreeMap<String, String>) {
    crate::addons::with_style(app, |s| {
        overlay(own, s.addon_icons.get(id), |k| ICON_STATES.contains(&k));
    });
}

/// Podmienia ikony własne dodatku `id` (`plugin.icons`) tymi ze skórki.
pub fn plugin_icons(app: &AppHandle, id: &str, own: &mut BTreeMap<String, String>) {
    crate::addons::with_style(app, |s| {
        // Tylko ikony, które dodatek ma – nazwa spoza jego paczki może być ikoną programu (`icon: "search"`).
        let names: Vec<String> = own.keys().cloned().collect();
        overlay(own, s.addon_icons.get(id), |k| names.iter().any(|n| n == k));
    });
}

/// Rodzaj i bajty obrazka z adresu `data:` ikony (adresy tworzy program).
#[cfg(desktop)]
fn decode(url: &str) -> Option<(&'static str, Vec<u8>)> {
    let (mime, data) = url.strip_prefix("data:")?.split_once(";base64,")?;
    let ext = match mime {
        "image/png" => "png",
        "image/svg+xml" => "svg",
        "image/gif" => "gif",
        _ => return None,
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .ok()?;
    Some((ext, bytes))
}

/// Ikona PNG `name` dodatku ze skórki (ikona osobnego okna widoku).
#[cfg(desktop)]
pub fn addon_png(app: &AppHandle, id: &str, name: &str) -> Option<Vec<u8>> {
    let url = crate::addons::with_style(app, |s| s.addon_icons.get(id)?.get(name).cloned())?;
    decode(&url)
        .filter(|(ext, _)| *ext == "png")
        .map(|(_, bytes)| bytes)
}

#[cfg(desktop)]
mod system {
    use std::sync::Mutex;

    use hejka_theme::skin::SystemIcons;
    use tauri::image::Image;
    use tauri::{AppHandle, Manager, WebviewWindow};

    use crate::net::lock;

    #[derive(Default)]
    struct Current {
        from: SystemIcons,
        app: Option<Image<'static>>,
        tray: Option<Image<'static>>,
    }

    static CURRENT: Mutex<Option<Current>> = Mutex::new(None);

    fn image(png: Option<&Vec<u8>>) -> Option<Image<'static>> {
        let image = Image::from_bytes(png?);
        image
            .inspect_err(|e| eprintln!("ikona programu ze skórki: {e}"))
            .ok()
    }

    /// Ikony ze skórki `from`; `false` – takie same jak dotąd.
    pub fn set(from: SystemIcons) -> bool {
        let mut current = lock(&CURRENT);
        let before = current.as_ref().map(|c| &c.from);
        if before == Some(&from) || (before.is_none() && from == SystemIcons::default()) {
            return false;
        }
        let app = image(from.app.as_ref());
        let tray = image(from.tray.as_ref()).or_else(|| app.clone());
        *current = Some(Current { from, app, tray });
        true
    }

    fn default(app: &AppHandle) -> Option<Image<'static>> {
        app.default_window_icon().map(|i| i.clone().to_owned())
    }

    /// Ikona zasobnika: ze skórki albo programu.
    pub fn tray(app: &AppHandle) -> Option<Image<'static>> {
        let skin = lock(&CURRENT).as_ref().and_then(|c| c.tray.clone());
        skin.or_else(|| default(app))
    }

    /// Ikona nowego okna, gdy skórka ma własną (bez niej okno ma ikonę programu od systemu okien).
    pub fn new_window(w: &WebviewWindow) {
        if let Some(icon) = lock(&CURRENT).as_ref().and_then(|c| c.app.clone()) {
            let _ = w.set_icon(icon);
        }
    }

    /// Ikona wszystkich otwartych okien po zmianie skórki; okna widoków z własną ikoną – z tą ikoną.
    pub fn all_windows(app: &AppHandle) {
        let icon = lock(&CURRENT).as_ref().and_then(|c| c.app.clone());
        let Some(icon) = icon.or_else(|| default(app)) else {
            return;
        };
        for (label, w) in app.webview_windows() {
            if !crate::protocols::refresh_view_icon(app, &label) {
                let _ = w.set_icon(icon.clone());
            }
        }
    }
}

#[cfg(desktop)]
pub use system::{new_window, tray};

/// Skórka albo jej ikony się zmieniły: ikona okien i zasobnika (tylko komputer).
#[cfg_attr(mobile, allow(unused_variables))]
pub fn refresh(app: &AppHandle) {
    #[cfg(desktop)]
    if system::set(crate::addons::with_style(app, |s| s.system_icons.clone())) {
        system::all_windows(app);
        crate::tray::icon_changed(app);
    }
}

/// Najwięcej wolnych nazw katalogu szablonu (`ikony-hejka-im`, `ikony-hejka-im-2`…).
#[cfg(desktop)]
const MAX_TEMPLATE_DIRS: u32 = 99;

#[cfg(desktop)]
const TEMPLATE_README: &str = "\
Szablon ikon kompozycji Hejka IM

Skopiuj ten katalog do katalogu swojej kompozycji (np. jako „ikony”) i wpisz w addon.json:
  \"skin\": { \"icon_set\": \"ikony\" }
Zostaw tylko te pliki, które zmieniasz – brakujące ikony program weźmie z zestawu wbudowanego albo z dodatku.

Pliki w katalogu głównym  – ikony programu (spis: docs/DODATKI.md, „Ikony”).
Podkatalogi               – ikony dodatków; nazwa katalogu to identyfikator dodatku.
app.png, tray.png         – ikona okien i zasobnika (tylko komputer), kwadratowy PNG o boku 16–512 pikseli.

Formaty: SVG, PNG albo GIF (do 64 KiB; GIF do 64×64 pikseli i 100 klatek). Gdy są pliki o tej samej nazwie,
wygrywa SVG, potem PNG, potem GIF. Ikona kompozycji jest rysowana w swoich kolorach.
";

/// Pliki szablonu ikon: bieżące ikony programu i zainstalowanych dodatków (ścieżka → zawartość).
#[cfg(desktop)]
fn template_files(app: &AppHandle) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    out.insert("CZYTAJ.txt".to_owned(), TEMPLATE_README.into());
    let (icons, system) =
        crate::addons::with_style(app, |s| (s.icons.clone(), s.system_icons.clone()));
    for i in hejka_theme::icons::for_window(&icons) {
        if let Some((ext, bytes)) = decode(&i.url) {
            out.insert(format!("{}.{ext}", i.name), bytes);
        }
    }
    let program = || include_bytes!("../icons/128x128.png").to_vec();
    let window = system.app.unwrap_or_else(program);
    out.insert(
        "tray.png".into(),
        system.tray.unwrap_or_else(|| window.clone()),
    );
    out.insert("app.png".into(), window);
    let addons = app.state::<crate::addons::Addons>();
    for info in addons.lib.list(hejka_theme::Kind::Plugin) {
        for (key, url) in crate::plugins::all_icons(app, &info.id) {
            if let Some((ext, bytes)) = decode(&url) {
                out.insert(format!("{}/{key}.{ext}", info.id), bytes);
            }
        }
    }
    out
}

/// Zapisuje pliki szablonu w nowym podkatalogu katalogu `parent`; istniejące pliki zostają nietknięte.
#[cfg(desktop)]
fn write_template(
    parent: &Path,
    files: &BTreeMap<String, Vec<u8>>,
) -> std::io::Result<std::path::PathBuf> {
    let mut n = 1;
    let dir = loop {
        let name = match n {
            1 => "ikony-hejka-im".to_owned(),
            n => format!("ikony-hejka-im-{n}"),
        };
        let dir = parent.join(name);
        match std::fs::create_dir(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < MAX_TEMPLATE_DIRS => {
                n += 1;
            }
            Err(e) => return Err(e),
        }
    };
    for (path, bytes) in files {
        let path = dir.join(path);
        if let Some(sub) = path.parent() {
            std::fs::create_dir_all(sub)?;
        }
        std::fs::write(path, bytes)?;
    }
    Ok(dir)
}

/// „Zapisz szablon ikon…” na stronie skórki w oknie „Dodatki”: wszystkie bieżące ikony pod nazwami,
/// których szuka `skin.icon_set`.
#[tauri::command]
pub fn skin_icons_template(app: AppHandle) -> Result<(), String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_dialog::DialogExt;
        let handle = app.clone();
        app.dialog()
            .file()
            .set_title(hejka_core::i18n::tr("Wybierz katalog na szablon ikon"))
            .pick_folder(move |path| {
                let Some(parent) = path.and_then(|p| p.into_path().ok()) else {
                    return;
                };
                std::thread::spawn(move || {
                    let text = match write_template(&parent, &template_files(&handle)) {
                        Ok(dir) => {
                            tr!("Zapisano szablon ikon: {dir}", dir = dir.display())
                        }
                        Err(e) => tr!("Nie udało się zapisać szablonu ikon: {e}", e = e),
                    };
                    let _ = handle.emit("notice", text);
                });
            });
        Ok(())
    }
    #[cfg(mobile)]
    {
        let _ = app;
        Err("Szablon ikon zapisuje się na komputerze".into())
    }
}

#[cfg(all(test, desktop))]
mod tests {
    use super::*;

    #[test]
    fn skin_icons_replace_the_ones_of_an_addon() {
        let map = |l: &[(&str, &str)]| -> BTreeMap<String, String> {
            l.iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        };
        let mut own = map(&[("away", "z paczki"), ("busy", "z paczki")]);
        let skin = map(&[("away", "ze skórki"), ("cmd-x", "ze skórki")]);
        overlay(&mut own, Some(&skin), |k| ICON_STATES.contains(&k));
        assert_eq!(own, map(&[("away", "ze skórki"), ("busy", "z paczki")]));
        overlay(&mut own, None, |_| true);
        assert_eq!(own.len(), 2);
    }

    #[test]
    fn template_goes_to_a_new_folder() {
        let parent = std::env::temp_dir().join(format!("hejka-ikony-{}", std::process::id()));
        std::fs::create_dir_all(&parent).unwrap();
        let files = BTreeMap::from([
            ("settings.svg".to_owned(), b"<svg/>".to_vec()),
            ("gg/away.png".to_owned(), b"png".to_vec()),
        ]);
        let a = write_template(&parent, &files).unwrap();
        let b = write_template(&parent, &files).unwrap();
        assert_ne!(a, b);
        assert_eq!(std::fs::read(b.join("gg/away.png")).unwrap(), b"png");
        std::fs::remove_dir_all(&parent).unwrap();
    }

    #[test]
    fn data_urls_decode_to_files() {
        let url = hejka_theme::data_uri("image/gif", b"GIF89a");
        assert_eq!(decode(&url), Some(("gif", b"GIF89a".to_vec())));
        assert_eq!(decode("data:text/html;base64,AAAA"), None);
        assert_eq!(decode("https://a.b/c.png"), None);
    }
}
