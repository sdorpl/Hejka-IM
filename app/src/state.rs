//! Stan aplikacji niezależny od Tauri: ustawienia, konta, hasła i komunikaty dla użytkownika.
//! Komendy (`commands.rs`) tylko przekładają wywołania okna na metody [`AppState`], więc całą
//! logikę i walidację da się sprawdzić testami bez okna.

use std::sync::{Mutex, MutexGuard};

use hejka_core::DataDir;
use hejka_core::account::{
    Account, AccountDraft, AccountId, AccountList, SavedLogin, Secret, Secrets, TlsMode,
};
use hejka_core::roster::SortKey;
use hejka_core::settings::{
    AppearanceSettings, AutoSettings, ChatSettings, ContactMarks, EmoticonSettings, FavoriteRoom,
    NetworkSettings, NotifySettings, Settings, SoundSettings, StatusSettings, is_valid_addon_id,
};
use hejka_core::store::{Loaded, StoreError};
use serde::{Deserialize, Serialize};

/// Najwięcej komunikatów czekających na odbiór przez okno.
const MAX_NOTICES: usize = 32;

/// Plik, którego nie udało się odczytać z powodu błędu systemu plików: nie zapisujemy go,
/// żeby nie nadpisać danych, których nie znamy.
#[derive(Debug, Default)]
struct Locked {
    settings: bool,
    accounts: bool,
    secrets: bool,
}

#[derive(Debug)]
struct Inner {
    data: DataDir,
    settings: Settings,
    accounts: AccountList,
    secrets: Secrets,
    locked: Locked,
    notices: Vec<String>,
}

/// Stan współdzielony przez komendy.
#[derive(Debug)]
pub struct AppState {
    inner: Mutex<Inner>,
}

/// Konto tak, jak widzi je okno (bez hasła).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AccountView {
    pub id: u32,
    pub jid: String,
    pub resource: String,
    pub priority: i8,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub auto_connect: bool,
    pub tls: TlsMode,
    /// Sieć z wtyczki (identyfikator wtyczki); brak – Jabber/XMPP.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<String>,
    pub has_password: bool,
}

/// Zmiana ustawień z okna: tylko pola podane są zmieniane.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsPatch {
    pub show_offline: Option<bool>,
    /// Kontakty sieci z dodatków w osobnej grupie (etap 12a).
    pub net_groups: Option<bool>,
    /// Język interfejsu – jeden z `hejka_core::i18n::LANGUAGES` (działa po ponownym uruchomieniu).
    pub language: Option<String>,
    pub skin: Option<String>,
    pub appearance: Option<AppearanceSettings>,
    pub show_descriptions: Option<bool>,
    pub sort: Option<Vec<SortKey>>,
    pub group_order: Option<Vec<String>>,
    pub collapsed_groups: Option<Vec<String>>,
    pub online_groups: Option<Vec<String>>,
    pub extra_groups: Option<Vec<String>>,
    pub chat: Option<ChatSettings>,
    pub transfers: Option<hejka_core::settings::TransferSettings>,
    pub emoticons: Option<EmoticonSettings>,
    pub sounds: Option<SoundSettings>,
    /// Urządzenia rozmów (strona „Kamera i mikrofon”) – identyfikatory oczyszcza `sanitize`.
    pub media: Option<hejka_core::settings::MediaSettings>,
    pub auto: Option<AutoSettings>,
    pub network: Option<NetworkSettings>,
    pub statuses: Option<StatusSettings>,
    pub notify: Option<NotifySettings>,
    pub marks: Option<ContactMarks>,
    pub favorite_rooms: Option<Vec<FavoriteRoom>>,
    pub hide_on_close: Option<bool>,
    pub show_splash: Option<bool>,
    /// Wartości opcji skórek (całość; komenda `skin_options_set` sprawdza je ze skórką).
    pub skin_options: Option<hejka_core::settings::SkinOptionValues>,
    /// Interfejs dotykowy telefonu (etap 13).
    pub touch: Option<hejka_core::settings::TouchSettings>,
}

/// Informacje o programie dla okna „O programie” i nagłówka.
#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
}

pub const APP_INFO: AppInfo = AppInfo {
    name: "Hejka IM",
    version: env!("CARGO_PKG_VERSION"),
};

impl AppState {
    /// Wczytuje dane z katalogu. Nigdy nie zawodzi: przy błędzie zostają wartości domyślne,
    /// plik jest chroniony przed zapisem, a okno dostaje komunikat.
    pub fn load(data: DataDir) -> Self {
        let mut notices = Vec::new();
        let mut locked = Locked::default();

        let settings = take(data.load_settings(), &mut notices, &mut locked.settings);
        let accounts = take(data.load_accounts(), &mut notices, &mut locked.accounts);
        let secrets = take(
            data.load_secrets(&accounts),
            &mut notices,
            &mut locked.secrets,
        );

        Self {
            inner: Mutex::new(Inner {
                data,
                settings,
                accounts,
                secrets,
                locked,
                notices,
            }),
        }
    }

    /// Blokada odporna na zatrucie: panika w innym wątku nie unieruchamia aplikacji.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Ścieżka w katalogu danych (np. archiwum).
    pub fn data_path(&self, name: &str) -> std::path::PathBuf {
        self.lock().data.path(name)
    }

    pub fn settings(&self) -> Settings {
        self.lock().settings.clone()
    }

    /// Tylko ustawienia rozmowy – sprawdzane przy każdej wiadomości, więc bez kopii całości.
    pub fn chat_settings(&self) -> ChatSettings {
        self.lock().settings.chat.clone()
    }

    pub fn update_settings(&self, patch: SettingsPatch) -> Result<Settings, String> {
        let mut st = self.lock();
        let mut next = st.settings.clone();
        if let Some(v) = patch.show_offline {
            next.show_offline = v;
        }
        if let Some(v) = patch.net_groups {
            next.net_groups = v;
        }
        if let Some(v) = patch.language {
            if !hejka_core::i18n::is_language(&v) {
                return Err(tr!("Nieznany język"));
            }
            next.language = v;
        }
        if let Some(skin) = patch.skin {
            if !is_valid_addon_id(&skin) {
                return Err(tr!("Nieprawidłowa nazwa skórki"));
            }
            next.skin = skin;
        }
        if let Some(v) = patch.appearance {
            next.appearance = v;
        }
        if let Some(v) = patch.skin_options {
            next.skin_options = v;
        }
        if let Some(v) = patch.show_descriptions {
            next.show_descriptions = v;
        }
        if let Some(v) = patch.sort {
            next.sort = v;
        }
        if let Some(v) = patch.group_order {
            next.group_order = v;
        }
        if let Some(v) = patch.collapsed_groups {
            next.collapsed_groups = v;
        }
        if let Some(v) = patch.online_groups {
            next.online_groups = v;
        }
        if let Some(v) = patch.extra_groups {
            next.extra_groups = v;
        }
        if let Some(v) = patch.chat {
            next.chat = v;
        }
        if let Some(v) = patch.transfers {
            next.transfers = v;
        }
        if let Some(v) = patch.emoticons {
            next.emoticons = v;
        }
        if let Some(v) = patch.sounds {
            next.sounds = v;
        }
        if let Some(v) = patch.media {
            next.media = v;
        }
        if let Some(v) = patch.auto {
            next.auto = v;
        }
        if let Some(v) = patch.network {
            next.network = v;
        }
        if let Some(v) = patch.statuses {
            next.statuses = v;
        }
        if let Some(v) = patch.notify {
            next.notify = v;
        }
        if let Some(v) = patch.marks {
            next.marks = v;
        }
        if let Some(v) = patch.favorite_rooms {
            next.favorite_rooms = v;
        }
        if let Some(v) = patch.hide_on_close {
            next.hide_on_close = v;
        }
        if let Some(v) = patch.show_splash {
            next.show_splash = v;
        }
        if let Some(v) = patch.touch {
            next.touch = v;
        }
        // Listy z okna – te same limity co dla pliku.
        next.sanitize();
        if st.locked.settings {
            return Err(locked_msg(DataDir::SETTINGS));
        }
        st.data.save_settings(&next).map_err(|e| e.to_string())?;
        st.settings = next.clone();
        Ok(next)
    }

    /// Zapamiętuje rozmiar treści i położenie innego okna (przy zamykaniu, etykieta okna).
    pub fn save_window(
        &self,
        label: &str,
        geometry: hejka_core::settings::WindowGeometry,
    ) -> Result<(), String> {
        let mut st = self.lock();
        let mut next = st.settings.clone();
        next.windows.insert(label.to_owned(), geometry);
        next.sanitize();
        if next == st.settings {
            return Ok(());
        }
        if st.locked.settings {
            return Err(locked_msg(DataDir::SETTINGS));
        }
        st.data.save_settings(&next).map_err(|e| e.to_string())?;
        st.settings = next;
        Ok(())
    }

    /// Zapamiętuje rozmiar i położenie okna listy (przy zamykaniu).
    pub fn save_main_window(&self, width: u32, height: u32, x: i32, y: i32) -> Result<(), String> {
        let mut st = self.lock();
        let mut next = st.settings.clone();
        next.main_window.width = width;
        next.main_window.height = height;
        next.main_window.x = Some(x);
        next.main_window.y = Some(y);
        next.sanitize();
        if next == st.settings {
            return Ok(());
        }
        if st.locked.settings {
            return Err(locked_msg(DataDir::SETTINGS));
        }
        st.data.save_settings(&next).map_err(|e| e.to_string())?;
        st.settings = next;
        Ok(())
    }

    /// Konto i zapamiętane hasło – do połączenia.
    pub fn account_with_password(&self, id: AccountId) -> Option<(Account, Option<Secret>)> {
        let st = self.lock();
        let account = st.accounts.get(id)?.clone();
        Some((account, st.secrets.password(id).cloned()))
    }

    /// Czy magazyn haseł został odczytany – brak hasła oznacza wtedy, że nie jest zapamiętane.
    pub fn secrets_readable(&self) -> bool {
        !self.lock().locked.secrets
    }

    /// Identyfikatory kont w kolejności listy.
    pub fn account_ids(&self) -> Vec<AccountId> {
        self.lock()
            .accounts
            .accounts()
            .iter()
            .map(|a| a.id)
            .collect()
    }

    /// Zmiana danych konta; `password` – `None` zostawia zapamiętane hasło, pusty tekst je usuwa.
    pub fn update_account(
        &self,
        id: u32,
        draft: AccountDraft,
        password: Option<String>,
    ) -> Result<(), String> {
        let id = AccountId(id);
        let secret = password
            .map(Secret::new)
            .transpose()
            .map_err(|e| e.to_string())?;
        let mut st = self.lock();
        if st.locked.accounts || st.locked.secrets {
            return Err(locked_msg(if st.locked.accounts {
                DataDir::ACCOUNTS
            } else {
                DataDir::SECRETS
            }));
        }
        let mut accounts = st.accounts.clone();
        accounts.update(id, &draft).map_err(|e| e.to_string())?;
        st.data
            .save_accounts(&accounts)
            .map_err(|e| e.to_string())?;
        st.accounts = accounts;
        if let Some(secret) = secret {
            let mut secrets = st.secrets.clone();
            secrets.set_password(id, secret);
            st.data.save_secrets(&secrets).map_err(|e| e.to_string())?;
            st.secrets = secrets;
        }
        Ok(())
    }

    /// Przesunięcie konta na liście.
    pub fn move_account(&self, id: u32, up: bool) -> Result<bool, String> {
        let mut st = self.lock();
        if st.locked.accounts {
            return Err(locked_msg(DataDir::ACCOUNTS));
        }
        let mut accounts = st.accounts.clone();
        let moved = accounts
            .move_by_one(AccountId(id), up)
            .map_err(|e| e.to_string())?;
        if moved {
            st.data
                .save_accounts(&accounts)
                .map_err(|e| e.to_string())?;
            st.accounts = accounts;
        }
        Ok(moved)
    }

    pub fn accounts(&self) -> Vec<AccountView> {
        let st = self.lock();
        st.accounts
            .accounts()
            .iter()
            .map(|a| AccountView {
                id: a.id.0,
                jid: a.jid.clone(),
                resource: a.resource.clone(),
                priority: a.priority,
                host: a.host.clone(),
                port: a.port,
                auto_connect: a.auto_connect,
                tls: a.tls,
                protocol: a.protocol.clone(),
                has_password: st.secrets.password(a.id).is_some(),
            })
            .collect()
    }

    /// Dodaje konto i (opcjonalnie) zapamiętuje hasło. Najpierw zapis kont, potem haseł –
    /// po awarii między nimi zostaje konto bez hasła, nigdy hasło bez konta.
    pub fn add_account(&self, draft: AccountDraft, password: String) -> Result<u32, String> {
        let secret = Secret::new(password).map_err(|e| e.to_string())?;
        let mut st = self.lock();
        if st.locked.accounts || st.locked.secrets {
            return Err(locked_msg(if st.locked.accounts {
                DataDir::ACCOUNTS
            } else {
                DataDir::SECRETS
            }));
        }
        let mut accounts = st.accounts.clone();
        let id = accounts.add(&draft).map_err(|e| e.to_string())?;
        st.data
            .save_accounts(&accounts)
            .map_err(|e| e.to_string())?;
        st.accounts = accounts;
        if !secret.is_empty() {
            let mut secrets = st.secrets.clone();
            secrets.set_password(id, secret);
            st.data.save_secrets(&secrets).map_err(|e| e.to_string())?;
            st.secrets = secrets;
        }
        Ok(id.0)
    }

    /// Usuwa konto i jego hasło.
    pub fn remove_account(&self, id: u32) -> Result<(), String> {
        let id = AccountId(id);
        let mut st = self.lock();
        if st.locked.accounts || st.locked.secrets {
            return Err(locked_msg(if st.locked.accounts {
                DataDir::ACCOUNTS
            } else {
                DataDir::SECRETS
            }));
        }
        let mut accounts = st.accounts.clone();
        accounts.remove(id).map_err(|e| e.to_string())?;
        // Najpierw hasło: po awarii zostaje konto bez hasła, nie hasło bez konta.
        let mut secrets = st.secrets.clone();
        secrets.set_password(id, Secret::default());
        st.data.save_secrets(&secrets).map_err(|e| e.to_string())?;
        st.secrets = secrets;
        st.data
            .save_accounts(&accounts)
            .map_err(|e| e.to_string())?;
        st.accounts = accounts;
        Ok(())
    }

    /// Zmiana ustawień funkcją (zapis jak w [`AppState::update_settings`]); bez zmiany – bez zapisu.
    pub fn edit_settings(&self, f: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
        let mut st = self.lock();
        let mut next = st.settings.clone();
        f(&mut next);
        next.sanitize();
        if next == st.settings {
            return Ok(next);
        }
        if st.locked.settings {
            return Err(locked_msg(DataDir::SETTINGS));
        }
        st.data.save_settings(&next).map_err(|e| e.to_string())?;
        st.settings = next.clone();
        Ok(next)
    }

    /// Hasło pośrednika (proxy), jeśli zapamiętane.
    pub fn proxy_password(&self) -> Option<Secret> {
        self.lock().secrets.proxy_password().cloned()
    }

    /// Sekret dostawcy zapasowego TURN.
    pub fn turn_secret(&self) -> Option<Secret> {
        self.lock().secrets.turn_secret().cloned()
    }

    /// Zapisuje sekret dostawcy TURN (pusty usuwa).
    pub fn set_turn_secret(&self, secret: String) -> Result<(), String> {
        let secret = Secret::new(secret).map_err(|e| e.to_string())?;
        self.edit_secrets(|s| s.set_turn_secret(secret))
    }

    pub fn has_proxy_password(&self) -> bool {
        self.lock().secrets.proxy_password().is_some()
    }

    /// Zapisuje hasło pośrednika (puste usuwa).
    pub fn set_proxy_password(&self, password: String) -> Result<(), String> {
        let secret = Secret::new(password).map_err(|e| e.to_string())?;
        self.edit_secrets(|s| s.set_proxy_password(secret))
    }

    /// Hasło skrzynki źródła powiadomień.
    pub fn mail_password(&self, source: &str) -> Option<Secret> {
        self.lock().secrets.mail_password(source).cloned()
    }

    /// Zapisuje hasło skrzynki (puste usuwa).
    pub fn set_mail_password(&self, source: &str, password: String) -> Result<(), String> {
        let secret = Secret::new(password).map_err(|e| e.to_string())?;
        self.edit_secrets(|s| s.set_mail_password(source, secret))
    }

    /// Zapamiętane szybkie logowanie konta XMPP.
    pub fn saved_login(&self, id: AccountId, jid: &str) -> Option<SavedLogin> {
        self.lock().secrets.login(id, jid).cloned()
    }

    /// Zapisuje szybkie logowanie – tylko konta z zapamiętanym hasłem i pod tym samym adresem.
    pub fn save_login(&self, id: AccountId, login: SavedLogin) -> Result<(), String> {
        {
            let st = self.lock();
            let same = st
                .accounts
                .get(id)
                .is_some_and(|a| a.jid.eq_ignore_ascii_case(&login.jid));
            if !same || st.secrets.password(id).is_none() {
                return Ok(());
            }
        }
        self.edit_secrets(|s| {
            s.set_login(id, login);
        })
    }

    /// Zapisuje nowe hasło konta, jeśli konto miało zapamiętane (po zmianie hasła na serwerze).
    pub fn replace_saved_password(&self, id: AccountId, secret: Secret) -> Result<bool, String> {
        if self.lock().secrets.password(id).is_none() {
            return Ok(false);
        }
        self.edit_secrets(|s| s.set_password(id, secret))
            .map(|_| true)
    }

    fn edit_secrets(&self, f: impl FnOnce(&mut Secrets)) -> Result<(), String> {
        let mut st = self.lock();
        if st.locked.secrets {
            return Err(locked_msg(DataDir::SECRETS));
        }
        let mut secrets = st.secrets.clone();
        f(&mut secrets);
        st.data.save_secrets(&secrets).map_err(|e| e.to_string())?;
        st.secrets = secrets;
        Ok(())
    }

    /// Dodaje komunikat dla użytkownika (z limitem liczby).
    pub fn push_notice(&self, text: String) {
        let mut st = self.lock();
        if st.notices.len() < MAX_NOTICES {
            st.notices.push(text);
        }
    }

    /// Oddaje i czyści komunikaty czekające na pokazanie.
    pub fn take_notices(&self) -> Vec<String> {
        std::mem::take(&mut self.lock().notices)
    }
}

fn take<T: Default>(
    r: Result<Loaded<T>, StoreError>,
    notices: &mut Vec<String>,
    locked: &mut bool,
) -> T {
    match r {
        Ok(Loaded {
            value,
            quarantined: None,
        }) => value,
        Ok(Loaded {
            value,
            quarantined: Some(aside),
        }) => {
            notices.push(tr!(
                "Plik był uszkodzony i został odłożony jako {file}. Przywrócono wartości domyślne.",
                file = aside.display()
            ));
            value
        }
        Err(e) => {
            *locked = true;
            notices.push(tr!(
                "Nie można odczytać pliku – zmiany nie będą zapisywane: {error}",
                error = e
            ));
            T::default()
        }
    }
}

fn locked_msg(file: &str) -> String {
    tr!(
        "Plik {file} nie został odczytany przy starcie – zapis wstrzymany, żeby go nie nadpisać",
        file = file
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir()
            .join("hejka-app-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn draft(jid: &str) -> AccountDraft {
        AccountDraft {
            jid: jid.into(),
            auto_connect: true,
            ..Default::default()
        }
    }

    #[test]
    fn fast_login_is_saved_only_with_the_password() {
        let root = dir("fast-login");
        let st = AppState::load(DataDir::open(&root).unwrap());
        let ids: Vec<AccountId> = {
            let mut l = st.lock();
            ["jan@example.org", "ola@example.org"]
                .map(|j| l.accounts.add(&draft(j)).unwrap())
                .to_vec()
        };
        st.edit_secrets(|s| s.set_password(ids[0], Secret::new("haslo".into()).unwrap()))
            .unwrap();
        let login = |jid: &str| SavedLogin {
            jid: jid.into(),
            client_id: "d4565fa7-4d72-4749-b3d3-740edbf87770".into(),
            mechanism: "HT-SHA-256-NONE".into(),
            token: Secret::new("token".into()).unwrap(),
            expiry: i64::MAX,
        };
        // Inny adres niż konta i konto bez zapamiętanego hasła – nic nie zapisujemy.
        st.save_login(ids[0], login("ola@example.org")).unwrap();
        st.save_login(ids[1], login("ola@example.org")).unwrap();
        assert_eq!(st.saved_login(ids[0], "jan@example.org"), None);
        assert_eq!(st.saved_login(ids[1], "ola@example.org"), None);
        st.save_login(ids[0], login("jan@example.org")).unwrap();
        assert!(st.saved_login(ids[0], "jan@example.org").is_some());
        // Nowe hasło unieważnia token.
        let new = Secret::new("nowe".into()).unwrap();
        assert!(st.replace_saved_password(ids[0], new).unwrap());
        assert_eq!(st.saved_login(ids[0], "jan@example.org"), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn settings_patch_is_validated_and_saved() {
        let root = dir("settings");
        let st = AppState::load(DataDir::open(&root).unwrap());
        assert!(st.take_notices().is_empty());
        let s = st
            .update_settings(SettingsPatch {
                show_offline: Some(false),
                net_groups: Some(true),
                ..Default::default()
            })
            .unwrap();
        assert!(!s.show_offline && s.net_groups);
        assert!(serde_json::from_str::<SettingsPatch>(r#"{"net_groups":"tak"}"#).is_err());
        let bad = SettingsPatch {
            skin: Some("../x".into()),
            ..Default::default()
        };
        assert!(st.update_settings(bad).is_err());
        let lang = |v: &str| SettingsPatch {
            language: Some(v.into()),
            ..Default::default()
        };
        assert_eq!(st.update_settings(lang("pl")).unwrap().language, "pl");
        for bad in ["", "xx", "PL", "../pl"] {
            assert!(st.update_settings(lang(bad)).is_err(), "{bad:?}");
        }
        let again = AppState::load(DataDir::open(&root).unwrap());
        assert!(!again.settings().show_offline);
        assert!(serde_json::from_str::<SettingsPatch>(r#"{"nieznane":1}"#).is_err());
        // Interfejs telefonu z okna (etap 13): nieznane wartości – domyślne, czcionka przycięta i zapisana.
        let patch: SettingsPatch = serde_json::from_str(
            r#"{"touch":{"modern":true,"swipes":"x","bottom_bar":false,"chat_font":999}}"#,
        )
        .unwrap();
        let s = st.update_settings(patch).unwrap();
        assert!(s.touch.modern && s.touch.swipes && !s.touch.bottom_bar);
        // Urządzenia rozmów z okna: identyfikator ze znakiem sterującym – urządzenie domyślne.
        let patch: SettingsPatch = serde_json::from_str(
            r#"{"media":{"microphone":"Mikrofon USB","speaker":"a\u0007b","camera":"Kamera"}}"#,
        )
        .unwrap();
        let m = st.update_settings(patch).unwrap().media;
        assert_eq!(
            (m.microphone.as_str(), m.speaker.as_str(), m.camera.as_str()),
            ("Mikrofon USB", "", "Kamera")
        );
        assert_eq!(s.touch.chat_font, hejka_core::settings::CHAT_FONT_MAX);
        let again = AppState::load(DataDir::open(&root).unwrap());
        assert!(again.settings().touch.modern);
    }

    #[test]
    fn proxy_password_and_password_replacement() {
        let root = dir("proxy");
        let st = AppState::load(DataDir::open(&root).unwrap());
        st.set_proxy_password("pp".into()).unwrap();
        let id = st
            .add_account(draft("jan@example.org"), "stare".into())
            .unwrap();
        let none = st
            .add_account(draft("ola@example.org"), String::new())
            .unwrap();
        let s = |p: &str| Secret::new(p.into()).unwrap();
        assert!(st.replace_saved_password(AccountId(id), s("nowe")).unwrap());
        assert!(
            !st.replace_saved_password(AccountId(none), s("nowe"))
                .unwrap()
        );
        let again = AppState::load(DataDir::open(&root).unwrap());
        assert_eq!(again.proxy_password().unwrap().expose(), "pp");
        let (_, pw) = again.account_with_password(AccountId(id)).unwrap();
        assert_eq!(pw.unwrap().expose(), "nowe");
        assert!(
            again
                .account_with_password(AccountId(none))
                .unwrap()
                .1
                .is_none()
        );
        again.set_proxy_password(String::new()).unwrap();
        assert!(!again.has_proxy_password());
        // Zmiana ustawień funkcją przechodzi przez te same limity.
        let s = again
            .edit_settings(|s| s.statuses.recent = vec!["  ".into(), "Obiad".into()])
            .unwrap();
        assert_eq!(s.statuses.recent, ["Obiad"]);
    }

    #[test]
    fn accounts_with_passwords() {
        let root = dir("accounts");
        let st = AppState::load(DataDir::open(&root).unwrap());
        let id = st
            .add_account(draft("jan@example.org"), "tajne".into())
            .unwrap();
        let none = st
            .add_account(draft("ola@example.org"), String::new())
            .unwrap();
        assert!(st.add_account(draft("zly jid"), String::new()).is_err());
        assert!(
            st.add_account(draft("ewa@example.org"), "a\0".into())
                .is_err()
        );
        let views = st.accounts();
        assert_eq!(views.len(), 2);
        assert!(views[0].has_password && !views[1].has_password);
        // Hasło nie wychodzi do okna.
        assert!(!serde_json::to_string(&views).unwrap().contains("tajne"));
        st.remove_account(id).unwrap();
        assert!(st.remove_account(id).is_err());
        let again = AppState::load(DataDir::open(&root).unwrap());
        assert_eq!(
            again.accounts().iter().map(|a| a.id).collect::<Vec<_>>(),
            [none]
        );
        let secrets = std::fs::read_to_string(root.join(DataDir::SECRETS)).unwrap();
        assert!(!secrets.contains("tajne"));
    }

    #[test]
    fn corrupt_file_gives_notice_and_defaults() {
        let root = dir("corrupt");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join(DataDir::ACCOUNTS), b"{zle").unwrap();
        let st = AppState::load(DataDir::open(&root).unwrap());
        assert!(st.accounts().is_empty());
        let notices = st.take_notices();
        assert_eq!(notices.len(), 1);
        assert!(notices[0].contains("uszkodzony"));
        assert!(st.take_notices().is_empty());
        // Po odłożeniu uszkodzonego pliku zapis działa.
        st.add_account(draft("jan@example.org"), String::new())
            .unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_file_blocks_saving() {
        // Katalog w miejscu pliku ustawień: odczyt kończy się błędem systemu plików.
        let root = dir("unreadable");
        std::fs::create_dir_all(root.join(DataDir::SETTINGS)).unwrap();
        let st = AppState::load(DataDir::open(&root).unwrap());
        assert_eq!(st.take_notices().len(), 1);
        let patch = SettingsPatch {
            show_offline: Some(false),
            ..Default::default()
        };
        assert!(
            st.update_settings(patch)
                .unwrap_err()
                .contains("wstrzymany")
        );
        assert!(root.join(DataDir::SETTINGS).is_dir());
    }

    #[test]
    fn update_and_move_accounts() {
        let root = dir("update");
        let st = AppState::load(DataDir::open(&root).unwrap());
        let a = st
            .add_account(draft("jan@example.org"), "stare".into())
            .unwrap();
        let b = st
            .add_account(draft("ola@example.org"), String::new())
            .unwrap();
        let mut d = draft("jan@example.org");
        d.resource = "Dom".into();
        st.update_account(a, d.clone(), None).unwrap();
        let (acc, pass) = st.account_with_password(AccountId(a)).unwrap();
        assert_eq!(
            (acc.resource.as_str(), pass.unwrap().expose()),
            ("Dom", "stare")
        );
        st.update_account(a, d.clone(), Some(String::new()))
            .unwrap();
        assert!(st.account_with_password(AccountId(a)).unwrap().1.is_none());
        assert!(
            st.update_account(a, draft("ola@example.org"), None)
                .is_err()
        );
        assert!(st.move_account(b, true).unwrap());
        assert_eq!(st.account_ids(), [AccountId(b), AccountId(a)]);
        assert!(!st.move_account(b, true).unwrap());
    }

    #[test]
    fn settings_lists_are_sanitized() {
        let st = AppState::load(DataDir::open(dir("lists")).unwrap());
        let patch = SettingsPatch {
            sort: Some(vec![SortKey::Name, SortKey::Name]),
            collapsed_groups: Some(vec!["A".into(), "A".into(), " ".into()]),
            online_groups: Some(vec!["B".into(), "B".into(), "".into()]),
            ..Default::default()
        };
        let s = st.update_settings(patch).unwrap();
        assert_eq!(s.sort, [SortKey::Name]);
        assert_eq!(s.collapsed_groups, ["A"]);
        assert_eq!(s.online_groups, ["B"]);
    }

    #[test]
    fn notices_are_limited() {
        let st = AppState::load(DataDir::open(dir("notices")).unwrap());
        for i in 0..100 {
            st.push_notice(format!("n{i}"));
        }
        assert_eq!(st.take_notices().len(), MAX_NOTICES);
    }

    #[test]
    fn main_window_geometry_is_clamped() {
        let root = dir("geometry");
        let st = AppState::load(DataDir::open(&root).unwrap());
        st.save_main_window(10, 500, 40, 50).unwrap();
        let g = st.settings().main_window;
        assert_eq!(
            (g.width, g.height, g.x, g.y),
            (200, 500, Some(40), Some(50))
        );
    }
}
