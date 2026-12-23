//! Powiązanie paczek dodatków (`.hjk`) z programem w systemie (etap 12a): dwuklik w menedżerze plików
//! otwiera „Instalator dodatków” – plik przychodzi jako argument (`links::handle_args`), na Androidzie jako
//! intencja `ACTION_VIEW` (`ConnectionPlugin.kt`).
//!
//! Paczki deb i rpm oraz instalator Windows ustawiają powiązanie same. Ten moduł robi to na życzenie
//! (Ustawienia → Powiązania) dla AppImage, tar.gz i zip – tylko dla bieżącego użytkownika.

#[cfg(target_os = "linux")]
pub use linux::{registered, set};
#[cfg(target_os = "windows")]
pub use windows::{registered, set};

/// Czy program umie sam ustawić powiązanie w tym systemie.
pub const SUPPORTED: bool = cfg!(any(target_os = "linux", target_os = "windows"));

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn registered() -> bool {
    false
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn set(_on: bool) -> Result<(), String> {
    Err(tr!(
        "Na tym systemie powiązanie ustawia instalator programu"
    ))
}

/// Linux (freedesktop.org): typ MIME z rozszerzenia i plik `.desktop` użytkownika.
#[cfg(target_os = "linux")]
mod linux {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    use hejka_core::store::write_atomic;

    const MIME: &str = "application/x-hejka-addon";
    /// Ten sam opis typu, który instalują paczki deb i rpm.
    const MIME_XML: &str = include_str!("../../packaging/linux/hejka-im-mime.xml");
    const MIME_FILE: &str = "mime/packages/hejka-im.xml";
    const HANDLER: &str = "hejka-im-addon.desktop";
    /// Plik `.desktop` z paczki systemu.
    const PACKAGED: &str = "hejka-im.desktop";

    /// Katalog danych użytkownika według specyfikacji XDG (ścieżka względna jest pomijana).
    fn data_home() -> Result<PathBuf, String> {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .map(|h| h.join(".local/share"))
            })
            .ok_or_else(|| tr!("Nie znaleziono katalogu danych użytkownika"))
    }

    /// Program do uruchomienia: plik AppImage, a nie jego tymczasowe zamontowanie.
    fn program() -> Result<String, String> {
        std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .map_or_else(std::env::current_exe, Ok)
            .map_err(|e| e.to_string())?
            .into_os_string()
            .into_string()
            .map_err(|_| tr!("Ścieżka programu ma nieobsługiwane znaki"))
    }

    /// Ścieżka w kluczu `Exec`: cudzysłów i znaki specjalne według specyfikacji Desktop Entry (najpierw
    /// zasady cudzysłowu, potem zasady wartości tekstowej – stąd podwójne ukośniki), `%` jako `%%`.
    fn quote_exec(path: &str) -> Option<String> {
        if path.is_empty() || path.chars().any(char::is_control) {
            return None;
        }
        let mut out = String::from("\"");
        for c in path.chars() {
            match c {
                '\\' => out.push_str("\\\\\\\\"),
                '"' | '`' | '$' => {
                    out.push_str("\\\\");
                    out.push(c);
                }
                '%' => out.push_str("%%"),
                _ => out.push(c),
            }
        }
        out.push('"');
        Some(out)
    }

    fn desktop_entry(program: &str) -> Option<String> {
        Some(format!(
            "[Desktop Entry]\nType=Application\nName=Hejka IM\nExec={} %f\nIcon=hejka-im\nTerminal=false\n\
             NoDisplay=true\nMimeType={MIME};\n",
            quote_exec(program)?
        ))
    }

    /// Narzędzie systemu; biblioteki z AppImage mu nie służą.
    fn tool(name: &str) -> Command {
        let mut c = Command::new(name);
        c.env_remove("LD_LIBRARY_PATH")
            .stdin(Stdio::null())
            .stderr(Stdio::null());
        c
    }

    fn run(name: &str, args: &[&Path]) -> Result<(), String> {
        let status = tool(name)
            .args(args)
            .stdout(Stdio::null())
            .status()
            .map_err(|e| format!("{name}: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("{name}: {status}"))
        }
    }

    /// Czy domyślnym programem dla `.hjk` jest Hejka IM.
    pub fn registered() -> bool {
        tool("xdg-mime")
            .args(["query", "default", MIME])
            .output()
            .is_ok_and(|o| {
                let name = String::from_utf8_lossy(&o.stdout);
                [HANDLER, PACKAGED].contains(&name.trim())
            })
    }

    pub fn set(on: bool) -> Result<(), String> {
        let data = data_home()?;
        let apps = data.join("applications");
        let handler = apps.join(HANDLER);
        let mime = data.join(MIME_FILE);
        if on {
            let entry = desktop_entry(&program()?)
                .ok_or_else(|| tr!("Ścieżka programu ma nieobsługiwane znaki"))?;
            for f in [&mime, &handler] {
                if let Some(dir) = f.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
            }
            write_atomic(&mime, MIME_XML.as_bytes()).map_err(|e| e.to_string())?;
            write_atomic(&handler, entry.as_bytes()).map_err(|e| e.to_string())?;
        } else {
            for f in [&handler, &mime] {
                match std::fs::remove_file(f) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                        return Err(e.to_string());
                    }
                    _ => {}
                }
            }
        }
        if data.join("mime").is_dir() {
            run("update-mime-database", &[&data.join("mime")])?;
        }
        // Bez tej bazy powiązanie też działa (wpis domyślny niżej), więc jej brak nie jest błędem.
        let _ = run("update-desktop-database", &[&apps]);
        if on {
            run(
                "xdg-mime",
                &[Path::new("default"), Path::new(HANDLER), Path::new(MIME)],
            )?;
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn program_path_is_quoted_for_the_desktop_file() {
            assert_eq!(
                quote_exec("/opt/Hejka IM/hejka-im").as_deref(),
                Some("\"/opt/Hejka IM/hejka-im\"")
            );
            assert_eq!(
                quote_exec("/a/100%/b$c`d\"e\\f").as_deref(),
                Some(r#""/a/100%%/b\\$c\\`d\\"e\\\\f""#)
            );
            // Nowa linia dopisałaby własny klucz do pliku.
            assert_eq!(quote_exec("/a\nExec=zle"), None);
            assert_eq!(quote_exec(""), None);
            let entry = desktop_entry("/usr/bin/hejka-im").unwrap();
            assert!(entry.contains("\nExec=\"/usr/bin/hejka-im\" %f\n"));
            assert!(entry.contains(&format!("\nMimeType={MIME};\n")));
        }

        /// Prawdziwe narzędzia systemu; tylko z osobnymi `XDG_DATA_HOME` i `XDG_CONFIG_HOME`.
        #[test]
        #[ignore = "zmienia powiązania w katalogach XDG"]
        fn system_opens_packages_after_registration() {
            let own = |v| std::env::var(v).is_ok_and(|p: String| p.contains("hejka-test"));
            assert!(own("XDG_DATA_HOME") && own("XDG_CONFIG_HOME"));
            set(true).unwrap();
            assert!(registered());
            let file = data_home().unwrap().join("Skórka A.hjk");
            std::fs::write(&file, b"PK\x03\x04").unwrap();
            let out = tool("xdg-mime")
                .args(["query", "filetype"])
                .arg(&file)
                .output()
                .unwrap();
            assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), MIME);
            set(false).unwrap();
            assert!(!registered());
            set(false).unwrap();
        }

        #[test]
        fn packages_and_program_describe_the_same_type() {
            assert!(MIME_XML.contains(&format!("type=\"{MIME}\"")));
            let desktop = include_str!("../../packaging/linux/hejka-im.desktop");
            assert!(desktop.contains(&format!("MimeType={MIME};")));
        }
    }
}

/// Windows: klasa pliku w rejestrze użytkownika – ta sama, którą zapisuje instalator NSIS.
#[cfg(target_os = "windows")]
mod windows {
    use windows_registry::CURRENT_USER;

    const EXT: &str = r"Software\Classes\.hjk";
    const CLASS: &str = "HejkaIM.Addon";
    const CLASS_KEY: &str = r"Software\Classes\HejkaIM.Addon";
    /// Wybór użytkownika w „Otwórz za pomocą”; ma pierwszeństwo i programom nie wolno go zmieniać.
    const USER_CHOICE: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.hjk\UserChoice";

    pub fn registered() -> bool {
        if let Ok(id) = CURRENT_USER
            .open(USER_CHOICE)
            .and_then(|k| k.get_string("ProgId"))
        {
            return id == CLASS;
        }
        CURRENT_USER
            .open(EXT)
            .and_then(|k| k.get_string(""))
            .is_ok_and(|id| id == CLASS)
            && CURRENT_USER.open(CLASS_KEY).is_ok()
    }

    pub fn set(on: bool) -> Result<(), String> {
        let result = if on { add() } else { remove() };
        result.map_err(|e| e.to_string())?;
        // SAFETY: zdarzenie „zmiana powiązań” nie przyjmuje danych – oba wskaźniki są puste.
        unsafe {
            windows_sys::Win32::UI::Shell::SHChangeNotify(
                windows_sys::Win32::UI::Shell::SHCNE_ASSOCCHANGED as i32,
                windows_sys::Win32::UI::Shell::SHCNF_IDLIST,
                std::ptr::null(),
                std::ptr::null(),
            );
        }
        if on && !registered() {
            return Err(tr!(
                "System otwiera pliki .hjk innym programem, bo tak wybrano w „Otwórz za pomocą”. Zmień to w menu pliku: „Otwórz za pomocą” → „Wybierz inną aplikację” → Hejka IM."
            ));
        }
        Ok(())
    }

    fn add() -> Result<(), Box<dyn std::error::Error>> {
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        // Ścieżka `\\?\C:\…` nie działa w poleceniach powłoki.
        let exe = exe.strip_prefix(r"\\?\").unwrap_or(&exe);
        let class = CURRENT_USER.create(CLASS_KEY)?;
        class.set_string("", tr!("Dodatek Hejka IM"))?;
        class
            .create("DefaultIcon")?
            .set_string("", format!("{exe},0"))?;
        class
            .create(r"shell\open\command")?
            .set_string("", format!("\"{exe}\" \"%1\""))?;
        let ext = CURRENT_USER.create(EXT)?;
        ext.set_string("", CLASS)?;
        ext.create("OpenWithProgids")?.set_string(CLASS, "")?;
        Ok(())
    }

    fn remove() -> Result<(), Box<dyn std::error::Error>> {
        if CURRENT_USER.open(CLASS_KEY).is_ok() {
            CURRENT_USER.remove_tree(CLASS_KEY)?;
        }
        // Rozszerzenie przejęte przez inny program zostaje jego.
        if let Ok(ext) = CURRENT_USER.create(EXT) {
            if ext.get_string("").is_ok_and(|id| id == CLASS) {
                ext.remove_value("")?;
            }
            if let Ok(list) = ext.create("OpenWithProgids") {
                let _ = list.remove_value(CLASS);
            }
        }
        Ok(())
    }
}
