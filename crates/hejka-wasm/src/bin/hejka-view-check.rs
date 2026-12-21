//! `hejka-view-check plik.json` – sprawdza widok wtyczki (argumenty akcji `view-open`) tym samym
//! walidatorem co program i wypisuje ten sam komunikat błędu, który trafiłby do dziennika wtyczki.
//! `--json` – zamiast podsumowania wypisuje widok w postaci dla okna (do podglądu `tools/view-preview`).
//! Plik może też zawierać listę widoków. Kod wyjścia: 0 – dobry, 1 – błąd widoku, 2 – zły plik.

use std::process::ExitCode;

use hejka_wasm::session::View;
use serde_json::Value;

fn count(view: &Value) -> (usize, usize, usize) {
    let mut blocks = Vec::new();
    for b in view["blocks"].as_array().into_iter().flatten() {
        blocks.push(b);
    }
    for t in view["tabs"].as_array().into_iter().flatten() {
        blocks.extend(t["blocks"].as_array().into_iter().flatten());
    }
    let fields = blocks
        .iter()
        .filter_map(|b| b["fields"].as_array())
        .map(Vec::len)
        .sum();
    let images = blocks
        .iter()
        .map(|b| {
            b["images"].as_array().map_or(0, Vec::len)
                + b["items"]
                    .as_array()
                    .map_or(0, |i| i.iter().filter(|it| !it["image"].is_null()).count())
        })
        .sum();
    (blocks.len(), fields, images)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    let Some(path) = args.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("użycie: hejka-view-check [--json] plik.json");
        return ExitCode::from(2);
    };
    let data: Value = match std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
    {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{path}: {e}");
            return ExitCode::from(2);
        }
    };
    let list = match data {
        Value::Array(l) => l,
        one => vec![one],
    };
    let mut out = Vec::new();
    for (i, args) in list.iter().enumerate() {
        match View::parse(args) {
            Ok((id, v)) => {
                if !json {
                    let (b, f, im) = count(&v.view);
                    println!("widok „{id}”: dobry – bloki {b}, pola {f}, obrazki {im}");
                }
                out.push(v.view);
            }
            Err(e) => {
                eprintln!("{path}: widok {}: {e}", i + 1);
                return ExitCode::from(1);
            }
        }
    }
    if json {
        let v = if out.len() == 1 {
            out.remove(0)
        } else {
            Value::Array(out)
        };
        println!("{v}");
    }
    ExitCode::SUCCESS
}
