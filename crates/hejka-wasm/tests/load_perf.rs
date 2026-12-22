//! Pomiar wczytania modułu wtyczki sieci (wynik na wyjściu, bez progów):
//! `HEJKA_PERF_WASM=<moduł.wasm>[:<moduł.wasm>…] cargo test --release -p hejka-wasm --test load_perf -- --ignored --nocapture`.

use std::time::Instant;

use hejka_wasm::{Instance, Limits};

#[test]
#[ignore = "pomiar, uruchamiany ręcznie"]
fn load_perf() {
    let paths = std::env::var_os("HEJKA_PERF_WASM").expect("HEJKA_PERF_WASM");
    for path in std::env::split_paths(&paths) {
        let wasm = std::fs::read(&path).unwrap();
        let mut times = Vec::new();
        for _ in 0..4 {
            let s = Instant::now();
            Instance::new(&wasm, Limits::default()).unwrap();
            times.push(format!("{:.1}", s.elapsed().as_secs_f64() * 1000.0));
        }
        // Praca modułu: rozbiór wiadomości JSON po stronie wtyczki.
        let msg = serde_json::json!({
            "type": "event", "event": "nieznane", "data": { "tekst": "zażółć ".repeat(20_000) }
        });
        let mut plugin = Instance::new(&wasm, Limits::default()).unwrap();
        let s = Instant::now();
        for _ in 0..20 {
            std::hint::black_box(plugin.deliver(&msg)).unwrap();
        }
        let work = s.elapsed().as_secs_f64() * 1000.0;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        println!(
            "{name} ({} kB), kolejne wczytania: {} ms; 20 wiadomości: {work:.0} ms",
            wasm.len() / 1024,
            times.join(", ")
        );
    }
}
