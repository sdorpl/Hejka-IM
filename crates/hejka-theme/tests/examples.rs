//! Przykładowe dodatki muszą przechodzić walidację: skórki i emotki z `docs/przyklady/` (wbudowane w program),
//! wtyczki z repozytorium SDK (`../Hejka-IM-SDK/examples`, inne miejsce – zmienna `HEJKA_SDK`).

use std::fs;
use std::path::Path;

use hejka_theme::library::Package;
use hejka_theme::{Kind, Library, zip};

fn collect(dir: &Path, prefix: &str, out: &mut Vec<(String, Vec<u8>)>) {
    let mut entries: Vec<_> = fs::read_dir(dir).unwrap().flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = format!("{prefix}{}", e.file_name().to_string_lossy());
        if e.path().is_dir() {
            collect(&e.path(), &format!("{name}/"), out);
        } else {
            out.push((name, fs::read(e.path()).unwrap()));
        }
    }
}

fn pack(dir: &Path) -> Vec<u8> {
    let mut files = Vec::new();
    collect(dir, "", &mut files);
    let refs: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(n, d)| (n.as_str(), d.as_slice()))
        .collect();
    zip::write(&refs, true)
}

#[test]
fn examples_install_and_load() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/przyklady");
    let lib =
        Library::new(std::env::temp_dir().join(format!("hejka-examples-{}", std::process::id())));
    for (dir, kind) in [
        ("nocny-granat", Kind::Skin),
        ("standard-2-6-modern", Kind::Skin),
        ("standard-0-3", Kind::Skin),
        ("srebrna-7", Kind::Skin),
        ("linie", Kind::Skin),
        ("emotki-kropki", Kind::Emoticons),
    ] {
        let pkg = Package::read(&pack(&root.join(dir))).unwrap_or_else(|e| panic!("{dir}: {e}"));
        assert_eq!(pkg.manifest.kind, kind);
        lib.install(&pkg).unwrap();
    }
    assert!(!lib.skin("nocny-granat").unwrap().variables.is_empty());
    let standard = lib.skin("standard-2-6-modern").unwrap();
    assert!(standard.css.contains("@media (pointer: coarse)"));
    assert!(!standard.css.contains("/*"));
    // Rozbudowana skórka na wzór kompozycji Standard AQQ 3.0 („Standard 0.3”): 12 szablonów, bez błędów i bez ostrzeżeń kontraktu.
    let standard_0_3 = lib.skin("standard-0-3").unwrap();
    assert_eq!(standard_0_3.templates.len(), 12);
    assert!(standard_0_3.template_errors.is_empty());
    assert_eq!(standard_0_3.outside_contract, Vec::<String>::new());
    let pkg_standard_0_3 = Package::read(&pack(&root.join("standard-0-3"))).unwrap();
    assert!(pkg_standard_0_3.info().warnings.is_empty());
    // Jasna skórka w stylu Windows 7 (wzór: AQQ 7): 12 szablonów, bez błędów i bez ostrzeżeń kontraktu.
    let srebrna_7 = lib.skin("srebrna-7").unwrap();
    assert_eq!(srebrna_7.templates.len(), 12);
    assert!(srebrna_7.template_errors.is_empty());
    assert_eq!(srebrna_7.outside_contract, Vec::<String>::new());
    let pkg_srebrna_7 = Package::read(&pack(&root.join("srebrna-7"))).unwrap();
    assert!(pkg_srebrna_7.info().warnings.is_empty());
    // Skórka z szablonami: wszystkie z opisu, części tylko z kontraktu, bez ostrzeżeń instalatora.
    let linie = lib.skin("linie").unwrap();
    assert_eq!(linie.templates.len(), 12);
    assert!(linie.template_errors.is_empty());
    assert_eq!(linie.outside_contract, Vec::<String>::new());
    let pkg = Package::read(&pack(&root.join("linie"))).unwrap();
    assert!(pkg.info().warnings.is_empty());
    // Każda skórka przykładowa ma zrzuty podglądu (tools/skin-previews.sh).
    for id in ["linie", "nocny-granat", "srebrna-7", "standard-0-3"] {
        for kind in ["list", "chat"] {
            let shot = lib.skin_preview(id, kind).unwrap();
            assert!(
                shot.is_some_and(|s| s.starts_with("data:image/png;base64,")),
                "{id}: brak podglądu {kind}"
            );
        }
    }
    let emots = lib.emoticons("emotki-kropki").unwrap();
    assert!(
        emots[0]
            .image
            .as_deref()
            .unwrap()
            .starts_with("data:image/svg+xml;base64,")
    );
    let _ = fs::remove_dir_all(lib.root());
}

/// Katalog przykładów repozytorium SDK; `None` – repozytorium nie ma obok (wtedy test wtyczek nic nie sprawdza).
fn sdk_examples() -> Option<std::path::PathBuf> {
    let root = std::env::var_os("HEJKA_SDK")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Hejka-IM-SDK"));
    let dir = root.join("examples");
    dir.is_dir().then_some(dir)
}

#[test]
fn sdk_plugin_examples_install_and_load() {
    let Some(root) = sdk_examples() else {
        eprintln!(
            "UWAGA: brak repozytorium Hejka-IM-SDK obok (ani HEJKA_SDK) – przykłady wtyczek niesprawdzone"
        );
        return;
    };
    let lib = Library::new(
        std::env::temp_dir().join(format!("hejka-sdk-examples-{}", std::process::id())),
    );
    for dir in [
        "autoodpowiedz",
        "statystyki",
        "skroty",
        "konta",
        "niewyslane",
        "gwiazdki",
        "otwieranie",
        "zgloszenia",
        "utwor",
        "pukanie",
        "zaczep-pytanie",
        "zaczep-odpowiedz",
        "nowosci",
    ] {
        let pkg = Package::read(&pack(&root.join(dir))).unwrap_or_else(|e| panic!("{dir}: {e}"));
        assert_eq!(pkg.manifest.kind, Kind::Plugin);
        lib.install(&pkg).unwrap();
    }
    // Przykład API 1 działa bez zmian obok przykładu API 2.
    let (_, plugin, source) = lib.plugin("autoodpowiedz").unwrap();
    assert_eq!(plugin.api, hejka_theme::plugin::MIN_API);
    assert_eq!(plugin.commands.len(), 3);
    assert!(source.contains("hejka.on(\"message-in\""));
    let (_, plugin, source) = lib.plugin("statystyki").unwrap();
    assert_eq!(plugin.api, 2);
    assert!(
        plugin
            .permissions
            .contains(&hejka_theme::plugin::Permission::TabsWrite)
    );
    assert!(source.contains("hejka.tabs.open("));
    let (_, plugin, source) = lib.plugin("konta").unwrap();
    assert_eq!(plugin.api, hejka_theme::plugin::API);
    assert!(source.contains("hejka.accounts.list()"));
    let (_, plugin, source) = lib.plugin("niewyslane").unwrap();
    assert!(plugin.icons.contains_key("notatka"));
    assert!(source.contains("hejka.chatInfo("));
    assert_eq!(
        lib.plugin_own_icons("niewyslane").unwrap()["notatka"].0,
        "image/svg+xml"
    );
    let (_, plugin, source) = lib.plugin("gwiazdki").unwrap();
    assert!(
        plugin
            .commands
            .iter()
            .any(|c| c.group.is_some() && c.icon.is_some())
    );
    assert!(source.contains("hejka.contacts.badge("));
    let (_, plugin, source) = lib.plugin("otwieranie").unwrap();
    assert!(plugin.permissions.is_empty());
    assert!(source.contains("hejka.openUrl(") && source.contains("hejka.open(\"archive\""));
    let (_, plugin, _) = lib.plugin("zgloszenia").unwrap();
    assert_eq!(plugin.links.len(), 2);
    let _ = fs::remove_dir_all(lib.root());
}

/// Wtyczka „Gofile” (`../Hejka-IM-Gofile/gofile`, inne miejsce – `HEJKA_GOFILE`): forma doręczenia
/// plików (`plugin.upload`, od 0.9.9) musi przechodzić walidację opisu.
#[test]
fn gofile_plugin_installs() {
    let dir = std::env::var_os("HEJKA_GOFILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Hejka-IM-Gofile/gofile")
        });
    if !dir.is_dir() {
        eprintln!(
            "UWAGA: brak repozytorium Hejka-IM-Gofile obok (ani HEJKA_GOFILE) – wtyczka niesprawdzona"
        );
        return;
    }
    let lib =
        Library::new(std::env::temp_dir().join(format!("hejka-gofile-{}", std::process::id())));
    let pkg = Package::read(&pack(&dir)).unwrap_or_else(|e| panic!("gofile: {e}"));
    lib.install(&pkg).unwrap();
    let (_, plugin, source) = lib.plugin("gofile").unwrap();
    assert_eq!(
        plugin.upload.as_ref().map(|u| u.label.as_str()),
        Some("Gofile")
    );
    assert!(plugin.http_allowed("upload.gofile.io"));
    assert!(source.contains("hejka.upload.send(") && source.contains("hejka.upload.done("));
}
