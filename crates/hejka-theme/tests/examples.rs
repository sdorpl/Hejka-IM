//! Przykładowe dodatki z `docs/przyklady/` (wzór dla autorów) muszą przechodzić walidację.

use std::fs;
use std::path::Path;

use hejka_theme::library::Package;
use hejka_theme::{Kind, Library, zip};

fn pack(dir: &Path) -> Vec<u8> {
    let files: Vec<(String, Vec<u8>)> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                fs::read(e.path()).unwrap(),
            )
        })
        .collect();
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
        ("emotki-kropki", Kind::Emoticons),
        ("autoodpowiedz", Kind::Plugin),
    ] {
        let pkg = Package::read(&pack(&root.join(dir))).unwrap_or_else(|e| panic!("{dir}: {e}"));
        assert_eq!(pkg.manifest.kind, kind);
        lib.install(&pkg).unwrap();
    }
    assert!(!lib.skin("nocny-granat").unwrap().variables.is_empty());
    let standard = lib.skin("standard-2-6-modern").unwrap();
    assert!(standard.css.contains("@media (pointer: coarse)"));
    assert!(!standard.css.contains("/*"));
    let emots = lib.emoticons("emotki-kropki").unwrap();
    assert!(
        emots[0]
            .image
            .as_deref()
            .unwrap()
            .starts_with("data:image/svg+xml;base64,")
    );
    let (_, plugin, source) = lib.plugin("autoodpowiedz").unwrap();
    assert_eq!(plugin.api, hejka_theme::plugin::API);
    assert_eq!(plugin.commands.len(), 3);
    assert!(source.contains("hejka.on(\"message-in\""));
    let _ = fs::remove_dir_all(lib.root());
}
