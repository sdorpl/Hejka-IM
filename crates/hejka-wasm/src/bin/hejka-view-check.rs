//! `hejka-view-check plik.json` – sprawdza widok wtyczki (argumenty akcji `view-open`) tym samym
//! walidatorem co program i wypisuje ten sam komunikat błędu, który trafiłby do dziennika wtyczki.
//! `--json` – zamiast podsumowania wypisuje widok w postaci dla okna (do podglądu `tools/view-preview`).
//! Plik może też zawierać listę widoków. Kod wyjścia: 0 – dobry, 1 – błąd widoku, 2 – zły plik.

use std::process::ExitCode;

use hejka_wasm::session::View;
use serde_json::Value;

/// Bloki (także w zakładkach, szczegółach i blokach układu), pola i obrazki – to, co liczy się do limitów.
fn count(v: &Value) -> (usize, usize, usize) {
    match v {
        Value::Array(l) => l.iter().map(count).fold((0, 0, 0), add),
        Value::Object(m) => {
            let own = (
                usize::from(m.contains_key("kind")),
                m.get("fields")
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len),
                usize::from(m.contains_key("type") && m.contains_key("data")),
            );
            m.values().map(count).fold(own, add)
        }
        _ => (0, 0, 0),
    }
}

fn add(a: (usize, usize, usize), b: (usize, usize, usize)) -> (usize, usize, usize) {
    (a.0 + b.0, a.1 + b.1, a.2 + b.2)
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
