//! `hejka-view-check [--ui katalog-wtyczki] plik.json` – sprawdza widok wtyczki (argumenty akcji `view-open`) tym
//! samym walidatorem co program i wypisuje ten sam komunikat błędu, który trafiłby do dziennika wtyczki.
//! `--ui` – z kontraktem okien wtyczki (sekcja `ui` jej `addon.json`): widok używa tylko zadeklarowanych części,
//! stanów, hooków i zmiennych; bez pliku widoku sprawdza sam kontrakt i wygląd domyślny.
//! `--skin katalog-skórki` – sprawdza też część skórki dla okien tej wtyczki.
//! `--json` – zamiast podsumowania wypisuje widok w postaci dla okna, a `--style` – wygląd okien (do podglądu
//! `tools/view-preview`). Plik może też zawierać listę widoków. Kod wyjścia: 0 – dobry, 1 – błąd widoku,
//! kontraktu albo skórki, 2 – zły plik.

use std::path::Path;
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

const USAGE: &str = "użycie: hejka-view-check [--json] [--style] [--ui katalog-wtyczki] [--skin katalog-skórki] [plik.json]";

fn main() -> ExitCode {
    let (mut json, mut style) = (false, false);
    let (mut ui_dir, mut skin_dir, mut path) = (None, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--json" => json = true,
            "--style" => style = true,
            "--ui" => ui_dir = args.next(),
            "--skin" => skin_dir = args.next(),
            _ if a.starts_with("--") || path.is_some() => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
            _ => path = Some(a),
        }
    }
    if (path.is_none() && ui_dir.is_none()) || (ui_dir.is_none() && (skin_dir.is_some() || style)) {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let ui = match ui_dir
        .as_deref()
        .map(|d| (d, hejka_theme::library::plugin_ui_from_dir(Path::new(d))))
    {
        None => None,
        Some((_, Ok(Some(ui)))) => Some(ui),
        Some((d, Ok(None))) => {
            eprintln!("{d}: wtyczka nie ma kontraktu okien (sekcja „ui” w addon.json)");
            return ExitCode::from(1);
        }
        Some((d, Err(e))) => {
            eprintln!("{d}: {e}");
            return ExitCode::from(1);
        }
    };
    if let Some(ui) = &ui {
        let skin = match skin_dir
            .as_deref()
            .map(|d| (d, hejka_theme::library::skin_from_dir(Path::new(d))))
        {
            None => None,
            Some((_, Ok(s))) => Some(s),
            Some((d, Err(e))) => {
                eprintln!("{d}: {e}");
                return ExitCode::from(1);
            }
        };
        let part = skin.as_ref().and_then(|s| s.plugins.get(&ui.plugin));
        let (out, notes) = hejka_theme::plugin_ui::style(ui, part);
        for n in &notes {
            eprintln!("uwaga: {n}");
        }
        if style {
            // Podgląd dostaje też samą skórkę (`skin` – jak odpowiedź `skin_style` programu).
            let mut v = serde_json::to_value(&out).unwrap_or_default();
            v["skin"] = serde_json::to_value(&skin).unwrap_or_default();
            println!("{v}");
        } else if !json {
            let c = &ui.contract;
            println!(
                "kontrakt okien „{}” w wersji {}: dobry – zmienne {}, części {}, stany {}, hooki {}",
                ui.plugin,
                c.version,
                c.variables.len(),
                c.parts.len(),
                c.states.len(),
                c.hooks.len()
            );
        }
    }
    let Some(path) = path else {
        return ExitCode::SUCCESS;
    };
    let view_ui = ui.as_ref().map(|u| u.view_ui());
    let data: Value = match std::fs::read_to_string(&path)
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
        match View::parse_ui(args, view_ui.as_ref()) {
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
