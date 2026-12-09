//! Skórki wbudowane w program: przykładowe skórki z `docs/przyklady/` dołączane przy budowie.
//! Powstaje `$OUT_DIR/bundled_skins.rs` z tablicą plików każdej skórki (`include_bytes!`). Program sprawdza
//! je przy użyciu tak samo jak paczkę `.hjk` (moduł `bundled`), więc tutaj – tylko zebranie plików.
//! Skórka „standard” (pliki `standard-2-6-modern`) jest wbudowana osobno, w `skin.rs`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

/// Katalogi skórek w `docs/przyklady/`, wbudowane obok skórki „standard” (test `every_example_skin_is_bundled`
/// pilnuje, żeby nie zabrakło żadnej).
const SKINS: &[&str] = &[
    "grafitowa",
    "linie",
    "neonowa",
    "nocny-granat",
    "rozana",
    "srebrna-7",
    "standard-0-3",
];

/// Granice jak dla paczki: najwyżej tyle plików i bajtów na skórkę (większa skórka – błąd budowy).
const MAX_FILES: usize = 200;
const MAX_BYTES: u64 = 4 * 1024 * 1024;

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.expect("wpis katalogu").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            // Nowy plik w podkatalogu zmienia tylko jego datę – śledzimy każdy katalog.
            println!("cargo:rerun-if-changed={}", path.display());
            collect(root, &path, out);
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .expect("ścieżka w katalogu skórki")
                .components()
                .map(|c| c.as_os_str().to_str().expect("nazwa pliku w UTF-8"))
                .collect::<Vec<_>>()
                .join("/");
            out.push((rel, path));
        }
    }
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let examples = manifest_dir.join("../../docs/przyklady");
    let mut src = String::from(
        "/// Pliki jednej skórki: ścieżka względna, treść.\n\
         pub(crate) type SkinFiles = &'static [(&'static str, &'static [u8])];\n\
         /// Skórki wbudowane: identyfikator → pliki. Wygenerowane przez build.rs.\n\
         pub(crate) static BUNDLED_SKINS: &[(&str, SkinFiles)] = &[\n",
    );
    for id in SKINS {
        let root = examples.join(id);
        println!("cargo:rerun-if-changed={}", root.display());
        let mut files = Vec::new();
        collect(&root, &root, &mut files);
        assert!(files.len() <= MAX_FILES, "skórka {id}: za dużo plików");
        let total: u64 = files
            .iter()
            .map(|(_, p)| fs::metadata(p).map(|m| m.len()).unwrap_or(0))
            .sum();
        assert!(total <= MAX_BYTES, "skórka {id}: za duża ({total} B)");
        writeln!(src, "    ({id:?}, &[").unwrap();
        for (rel, path) in &files {
            println!("cargo:rerun-if-changed={}", path.display());
            let abs = path.canonicalize().expect("ścieżka pliku skórki");
            writeln!(
                src,
                "        ({rel:?}, include_bytes!({:?})),",
                abs.display().to_string()
            )
            .unwrap();
        }
        writeln!(src, "    ]),").unwrap();
    }
    src.push_str("];\n");
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("bundled_skins.rs");
    fs::write(&out, src).expect("zapis bundled_skins.rs");
}
