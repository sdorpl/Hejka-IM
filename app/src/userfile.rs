//! Pliki użytkownika dla wtyczek protokołowych (API 3, akcje `save-file` i `open-file`): okno
//! systemu „Zapisz jako” / „Otwórz”, zapis atomowy albo przez dostawcę treści (Android) i odczyt
//! w limicie. Wynik wraca do sesji wtyczki poleceniem `save-file-reply` / `open-file-reply`
//! (sesja sprawdza go jeszcze raz – `hejka-wasm`, `session/userfile.rs`).

use std::io::Read;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use hejka_core::account::AccountId;
use hejka_wasm::MAX_USER_FILE;
use hejka_xmpp::Command;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::impexp::{Target, save_target};
use crate::net::Net;

/// Odpowiedź dla sesji wtyczki konta `account`.
fn reply(app: &AppHandle, account: u32, name: &str, data: Value) {
    let _ = app.state::<Net>().send(
        AccountId(account),
        Command::Plugin {
            name: name.into(),
            data,
        },
    );
}

/// Rozszerzenie proponowanej nazwy dla filtra okna (same litery i cyfry, do 8 znaków).
fn extension(name: &str) -> Option<&str> {
    let (_, ext) = name.rsplit_once('.')?;
    (!ext.is_empty() && ext.len() <= 8 && ext.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then_some(ext)
}

/// „Zapisz jako” dla tekstu wtyczki (`name` oczyszczona w sesji, tekst w limicie).
pub fn save(app: &AppHandle, account: u32, plugin: &str, request: u32, name: &str, text: &str) {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app
        .dialog()
        .file()
        .set_title(tr!("Zapisz plik – {plugin}", plugin = plugin))
        .set_file_name(name);
    if let Some(ext) = extension(name) {
        dialog = dialog.add_filter(tr!("Plik .{ext}", ext = ext), &[ext]);
    }
    let handle = app.clone();
    let text = text.to_owned();
    dialog.save_file(move |path| {
        let Some(path) = path else {
            return reply(
                &handle,
                account,
                "save-file-reply",
                json!({ "request": request, "saved": false }),
            );
        };
        // Zapis poza wątkiem okna dialogowego – na Androidzie czeka na Kotlina.
        std::thread::spawn(move || {
            let result = match save_target(path) {
                Some(Target::Path(p)) => {
                    hejka_core::store::write_atomic(&p, text.as_bytes()).map_err(|e| e.to_string())
                }
                Some(Target::Content(uri)) => {
                    crate::platform::write_content_uri(&handle, &uri, &text)
                }
                None => Err(tr!("zapis do tego miejsca nie jest obsługiwany")),
            };
            let data = match result {
                Ok(()) => json!({ "request": request, "saved": true }),
                Err(e) => json!({ "request": request, "saved": false, "error": e }),
            };
            reply(&handle, account, "save-file-reply", data);
        });
    });
}

/// Plik z dysku: najwyżej `max` bajtów (dłuższy – błąd, bez czytania reszty).
fn read_limited(path: &Path, max: usize) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut data = Vec::new();
    file.take(max as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > max {
        return Err(tr!(
            "plik jest za duży (najwięcej {max} MiB)",
            max = max / 1024 / 1024
        ));
    }
    Ok(data)
}

/// „Otwórz” dla wtyczki: treść wybranego pliku w base64.
pub fn open(app: &AppHandle, account: u32, plugin: &str, request: u32, title: &str) {
    choose(app, plugin, title, MAX_USER_FILE, move |handle, read| {
        let data = match read {
            None => json!({ "request": request }),
            Some(Ok((name, data))) => {
                json!({ "request": request, "name": name, "data": B64.encode(data) })
            }
            Some(Err(e)) => json!({ "request": request, "error": e }),
        };
        reply(handle, account, "open-file-reply", data);
    });
}

/// „Otwórz” dla wtyczki z `transfer` (od 0.9.26): plik zostaje w programie jako wysyłka do `peer`.
pub fn pick(app: &AppHandle, account: u32, plugin: &str, request: u32, title: &str, peer: &str) {
    let peer = peer.to_owned();
    let max = crate::files::MAX_SEND as usize;
    choose(app, plugin, title, max, move |handle, read| {
        let picked = read.map(|r| {
            r.and_then(|(name, data)| {
                crate::files::plugin_picked(handle, account, &peer, &name, &data)
            })
        });
        let data = match picked {
            None => json!({ "request": request }),
            Some(Ok((transfer, f))) => {
                json!({ "request": request, "transfer": transfer, "name": f.name, "size": f.size })
            }
            Some(Err(e)) => json!({ "request": request, "error": e }),
        };
        reply(handle, account, "open-file-reply", data);
    });
}

/// Nazwa i treść wybranego pliku; `None` – rezygnacja.
type Chosen = Option<Result<(String, Vec<u8>), String>>;

/// Okno wyboru pliku; odczyt (do `max` bajtów) poza wątkiem okien.
fn choose(
    app: &AppHandle,
    plugin: &str,
    title: &str,
    max: usize,
    done: impl FnOnce(&AppHandle, Chosen) + Send + 'static,
) {
    use tauri_plugin_dialog::{DialogExt, FilePath};
    let title = if title.is_empty() {
        tr!("Otwórz plik – {plugin}", plugin = plugin)
    } else {
        title.to_owned()
    };
    let handle = app.clone();
    app.dialog().file().set_title(title).pick_file(move |path| {
        std::thread::spawn(move || {
            let from_disk = |p: &Path| {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                read_limited(p, max).map(|d| (name, d))
            };
            let read = path.map(|path| match path {
                FilePath::Path(p) => from_disk(&p),
                FilePath::Url(u) if u.scheme() == "file" => FilePath::Url(u)
                    .into_path()
                    .map_err(|e| e.to_string())
                    .and_then(|p| from_disk(&p)),
                FilePath::Url(u) => crate::platform::read_content_uri(&handle, u.as_str(), max)
                    .and_then(|(name, data)| {
                        B64.decode(data)
                            .map(|d| (name, d))
                            .map_err(|e| e.to_string())
                    }),
            });
            done(&handle, read);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_for_the_filter() {
        assert_eq!(extension("kontakty-gg-1.xml"), Some("xml"));
        assert_eq!(extension("lista"), None);
        assert_eq!(extension("a."), None);
        assert_eq!(extension("a.x y"), None);
        assert_eq!(extension("a.bardzodlugie"), None);
    }

    #[test]
    fn reading_stops_at_the_limit() {
        let dir = std::env::temp_dir().join(format!("hejka-userfile-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.txt");
        std::fs::write(&p, b"12345").unwrap();
        assert_eq!(read_limited(&p, 5).unwrap(), b"12345");
        assert!(read_limited(&p, 4).unwrap_err().contains("za duży"));
        assert!(read_limited(&dir.join("brak"), 4).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
