//! Pliki i obrazki (etap 6): awatary kontaktów i własne (XEP-0153 / XEP-0084), wysyłanie plików przez
//! usługę serwera (HTTP File Upload, XEP-0363), pobieranie plików z odnośników i okno „Transfery
//! plików” (wzór `frmTransfers`). Opis – `docs/ANALIZA.md` § „Pliki i awatary”.
//!
//! Granice danych: plik od okna (bajty, nazwa w nagłówku) – limit rozmiaru i oczyszczona nazwa;
//! odnośnik od rozmówcy – `hejka_xmpp::http` (tylko http/https, bez sieci lokalnej, limity); awatar –
//! rodzaj po treści i limit (`hejka_core::media`); identyfikatory transferów – liczby z tej tablicy.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use hejka_core::account::{AccountId, TlsMode};
use hejka_core::i18n;
use hejka_core::media::{self, AvatarStore};
use hejka_xmpp::http::{self, Cancel, Options};
use hejka_xmpp::{AvatarImage, Command, Event};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::net::{Net, lock, now};
use crate::state::AppState;

/// Największy własny awatar (wzór `frmAvatar`: „Wielkość pliku (max 100KB)”).
pub const MAX_OWN_AVATAR: usize = 100 * 1024;
/// Największy plik wysyłany z okna (twardy limit; serwer zwykle ma niższy).
pub const MAX_SEND: u64 = 100 * 1024 * 1024;
/// Największy plik pobierany z odnośnika.
pub const MAX_DOWNLOAD: u64 = 1024 * 1024 * 1024;
/// Największy obrazek pokazywany w rozmowie (podgląd z odnośnika).
pub const MAX_PREVIEW: usize = 8 * 1024 * 1024;
/// Najwięcej plików jednej partii (wzór `FileTransferDropLimit` odrzucał ponad 10; od 0.9.10 –
/// kolejka: wysyłki idą po [`UPLOADS_AT_ONCE`] naraz, obrazki sieci – kolejnymi albumami).
pub const MAX_BATCH: usize = 50;
/// Wysyłki na serwer plików (HTTP File Upload) naraz; reszta czeka w kolejce.
const UPLOADS_AT_ONCE: usize = 2;
static UPLOAD_QUEUE: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(UPLOADS_AT_ONCE);
/// Najwięcej transferów na liście okna.
const MAX_TRANSFERS: usize = 200;
/// Podglądy obrazków trzymane w pamięci.
const MAX_PREVIEWS: usize = 24;
/// Formy doręczenia wtyczek (od 0.9.10): wysyłki naraz (reszta czeka w kolejce – `upload_queue`),
/// najwięcej czekających i czas wtyczki na każdy krok.
const PLUGIN_UPLOADS_AT_ONCE: usize = 2;
const MAX_PLUGIN_QUEUE: usize = MAX_BATCH * 4;
const PLUGIN_UPLOAD_WAIT: Duration = Duration::from_secs(60);

/// Stan transferu (wzór: `Const.lng` – Negocjacja, W trakcie, Zakończono, Przerwano, Błąd połączenia).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TransferState {
    Negotiation,
    Active,
    Finished,
    Aborted,
    Failure,
}

impl TransferState {
    fn done(self) -> bool {
        matches!(self, Self::Finished | Self::Aborted | Self::Failure)
    }
}

/// Sposób wysłania (wzór `frmDeliveryType`: Obrazek, Plik, URL).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Delivery {
    /// Obrazek w rozmowie (odnośnik z `jabber:x:oob` – rozmówca widzi obrazek).
    Image,
    /// Plik (odnośnik z `jabber:x:oob`).
    File,
    /// Sam adres jako zwykły tekst.
    Url,
    /// Bezpośrednio do rozmówcy (Jingle, XEP-0234) – bez serwera plików.
    Direct,
}

#[derive(Clone, Debug, Serialize)]
pub struct Transfer {
    pub id: u64,
    pub incoming: bool,
    pub account: u32,
    pub jid: String,
    /// Pseudonim nadawcy pliku wysłanego w konferencji (`jid` – jej adres; od 0.9.34).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender: Option<String>,
    /// Nazwa tej konferencji w chwili propozycji.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    pub name: String,
    pub size: u64,
    pub done: u64,
    pub state: TransferState,
    pub error: String,
    /// Plik na dysku (odebrany albo wysyłany).
    pub path: Option<String>,
    pub url: Option<String>,
    pub started: i64,
    /// Bajty na sekundę (średnio od początku).
    pub speed: u64,
    /// Nieudana wysyłka przez serwer plików z zachowanym plikiem – okno rozmowy pokazuje „Ponów”
    /// (`transfer_retry`; etap 12d M3.3).
    pub retry: bool,
    /// Plik od kontaktu czeka na odpowiedź użytkownika (Przyjmij/Odrzuć, także zbiorczo –
    /// `plugin_file_answer_many`).
    pub offer: bool,
    #[serde(skip)]
    delivery: Option<Delivery>,
    #[serde(skip)]
    clock: Option<Instant>,
    /// Plik tymczasowy do usunięcia po wysłaniu.
    #[serde(skip)]
    temp: bool,
    /// Forma doręczenia wtyczki (od 0.9.10): jej identyfikator – „Ponów” wysyła tą samą formą.
    #[serde(skip)]
    via: Option<String>,
    /// Rozmowa z szyfrowaniem OMEMO: na serwer plików idzie zaszyfrowana kopia, a klucz w wiadomości.
    #[serde(skip)]
    secret: bool,
}

/// Krok wysyłki formą doręczenia wtyczki.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UploadStep {
    /// Po `file-upload` – czeka na `file-upload-send`.
    Waiting,
    /// Program wysyła plik.
    Sending,
    /// Plik wysłany – czeka na `file-upload-done` albo `file-upload-error`.
    Sent,
}

/// Wysyłka formą doręczenia wtyczki: wtyczka, krok i jego numer (do sprawdzenia limitu czasu).
#[derive(Clone, Debug)]
struct PluginUpload {
    plugin: String,
    step: UploadStep,
    seq: u64,
}

/// Plik przekazany przez okno, czekający na wybór formy doręczenia.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Staged {
    pub id: u64,
    pub name: String,
    pub size: u64,
    /// Rodzaj obrazka (po treści) – okno „Forma doręczenia” pokazuje podgląd.
    pub image: Option<media::ImageKind>,
    /// Plik większy niż limit serwera albo obrazka – tylko „Plik” i „URL” (wzór `SendPicErrorLimit`).
    pub too_big: bool,
    #[serde(skip)]
    path: PathBuf,
}

#[derive(Default)]
pub struct Files {
    avatars: Mutex<Option<AvatarStore>>,
    /// Awatary, o które program poprosił: skrót → kiedy.
    fetching: Mutex<HashMap<String, Instant>>,
    /// Adresy ze zmienionym awatarem, czekające na wspólny zapis i odświeżenie okien.
    avatar_changes: Mutex<BTreeSet<String>>,
    /// Usługa wysyłania plików każdego konta: limit rozmiaru (jeśli podany).
    upload: Mutex<BTreeMap<u32, Option<u64>>>,
    transfers: Mutex<VecDeque<Transfer>>,
    cancels: Mutex<HashMap<u64, Cancel>>,
    staged: Mutex<HashMap<u64, Staged>>,
    previews: Mutex<VecDeque<(String, String)>>,
    /// Miniatury galerii: (źródło:nazwa, `data:`), najwyżej [`MAX_THUMBS`].
    thumbs: Mutex<VecDeque<(String, String)>>,
    next: AtomicU64,
    /// Cel okna „Forma doręczenia”: konto, rozmówca, pliki.
    delivery: Mutex<Option<DeliveryTarget>>,
    /// Transfery sieci wtyczek (API 3, `files`): (konto, numer w sesji wtyczki) → numer na liście.
    plugin: Mutex<HashMap<(u32, u32), u64>>,
    /// Wysyłki formą doręczenia wtyczek (od 0.9.10): numer transferu → stan.
    uploads: Mutex<HashMap<u64, PluginUpload>>,
    /// Wysyłki formą doręczenia wtyczek czekające na swoją kolej (najstarsza pierwsza).
    upload_queue: Mutex<VecDeque<QueuedUpload>>,
}

/// Wysyłka formą doręczenia wtyczki w kolejce: zdarzenie `file-upload` czeka na wolne miejsce.
#[derive(Clone, Debug)]
struct QueuedUpload {
    id: u64,
    plugin: String,
    event: serde_json::Value,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeliveryTarget {
    pub account: u32,
    pub jid: String,
    pub files: Vec<Staged>,
}

impl Files {
    fn next_id(&self) -> u64 {
        self.next.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn with_avatars<R>(&self, app: &AppHandle, f: impl FnOnce(&mut AvatarStore) -> R) -> Option<R> {
        let mut g = lock(&self.avatars);
        if g.is_none() {
            let root = app.state::<AppState>().data_path("");
            match AvatarStore::open(&root) {
                Ok(s) => *g = Some(s),
                Err(e) => {
                    let _ = app.emit(
                        "notice",
                        tr!("Pamięć awatarów niedostępna: {error}", error = e),
                    );
                    return None;
                }
            }
        }
        g.as_mut().map(f)
    }

    fn update(&self, id: u64, f: impl FnOnce(&mut Transfer)) -> Option<Transfer> {
        let mut list = lock(&self.transfers);
        let t = list.iter_mut().find(|t| t.id == id)?;
        f(t);
        Some(t.clone())
    }

    fn push(&self, t: Transfer) {
        let mut list = lock(&self.transfers);
        while list.len() >= MAX_TRANSFERS {
            match list.iter().position(|t| t.state.done()) {
                Some(i) => {
                    if let Some(t) = list.remove(i)
                        && t.retry
                    {
                        cleanup(&t);
                    }
                }
                None => break,
            }
        }
        list.push_back(t);
    }
}

fn changed(app: &AppHandle) {
    let _ = app.emit("transfers-changed", ());
    // Okienko przyjęcia plików (komputer) – zamyka je rdzeń, gdy żaden plik już nie czeka na odpowiedź.
    if !offers_waiting(app) {
        crate::prompts::close_empty(app, crate::prompts::OFFERS);
    }
}

/// Czy jakiś plik czeka na przyjęcie albo odrzucenie.
pub(crate) fn offers_waiting(app: &AppHandle) -> bool {
    lock(&app.state::<Files>().transfers)
        .iter()
        .any(|t| t.incoming && t.offer)
}

/// Ustawienia połączenia HTTP konta: pośrednik jak dla XMPP; adresy lokalne tylko dla konta bez
/// szyfrowania (serwer testowy na 127.0.0.1 – `Security::PlainLocal`).
fn options(app: &AppHandle, account: u32) -> Options {
    let state = app.state::<AppState>();
    let local = state
        .account_with_password(AccountId(account))
        .is_some_and(|(a, _)| a.tls == TlsMode::None);
    Options {
        proxy: crate::services::network(app).proxy,
        allow_local: local,
        no_redirects: false,
        connect_to: None,
    }
}

/// Katalog odebranych plików (wzór: „Folder odebranych”): Pobrane/Hejka IM, a gdy go nie ma
/// (Android) – katalog danych programu.
fn incoming_dir(app: &AppHandle) -> Result<PathBuf, String> {
    // Telefon: najpierw katalog programu – stamtąd plik przechodzi do systemowych Pobranych.
    #[cfg(desktop)]
    let dir = app
        .path()
        .download_dir()
        .ok()
        .map(|d| d.join("Hejka IM"))
        .unwrap_or_else(|| app.state::<AppState>().data_path("Odebrane"));
    #[cfg(mobile)]
    let dir = app.state::<AppState>().data_path("Odebrane");
    std::fs::create_dir_all(&dir)
        .map_err(|e| tr!("Nie można utworzyć folderu odebranych: {error}", error = e))?;
    Ok(dir)
}

fn temp_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.state::<AppState>().data_path("transfers");
    std::fs::create_dir_all(&dir).map_err(|e| tr!("Błąd zapisu: {error}", error = e))?;
    Ok(dir)
}

/// Usuwa pliki tymczasowe po poprzednim uruchomieniu (wysyłki przerwane zamknięciem programu).
pub fn clean_temp(app: &AppHandle) {
    if let Ok(dir) = temp_dir(app)
        && let Ok(rd) = std::fs::read_dir(dir)
    {
        for e in rd.flatten() {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Rodzaj zawartości dla serwera: obrazek po treści, inne po rozszerzeniu (tylko kilka znanych).
fn content_type(name: &str, image: Option<media::ImageKind>) -> &'static str {
    if let Some(k) = image {
        return k.mime();
    }
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "txt" => "text/plain",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" => "audio/ogg",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    }
}

// ---------------------------------------------------------------- zdarzenia połączenia

/// Ponowna prośba o ten sam awatar najwcześniej po tym czasie (poprzednia mogła przepaść razem
/// z połączeniem).
const AVATAR_AGAIN: Duration = Duration::from_secs(15 * 60);

/// Czy poprosić o awatar `hash` (i zapamiętanie prośby).
fn ask_again(asked: &mut HashMap<String, Instant>, hash: &str, now: Instant) -> bool {
    if asked
        .get(hash)
        .is_some_and(|t| now.saturating_duration_since(*t) < AVATAR_AGAIN)
    {
        return false;
    }
    asked.insert(hash.to_owned(), now);
    true
}

/// Tyle program zbiera zmiany awatarów, zanim zapisze spis i odświeży okna: przy pierwszym połączeniu
/// przychodzą setki, a każda osobno oznaczała `fsync` i odświeżenie list we wszystkich oknach.
const AVATARS_TOGETHER: Duration = Duration::from_millis(250);

/// Awatar adresu się zmienił: jeden zapis spisu i jedno zdarzenie `avatars-changed` (lista adresów) na serię.
/// Zmiany niezapisane przed zamknięciem programu sieć podaje znowu przy połączeniu.
fn avatar_changed(app: &AppHandle, jid: &str) {
    {
        let files = app.state::<Files>();
        let mut waiting = lock(&files.avatar_changes);
        let first = waiting.is_empty();
        waiting.insert(jid.trim().to_owned());
        if !first {
            return;
        }
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(AVATARS_TOGETHER).await;
        let files = app.state::<Files>();
        let jids = std::mem::take(&mut *lock(&files.avatar_changes));
        if let Some(Err(e)) = files.with_avatars(&app, |s| s.save()) {
            let _ = app.emit("notice", tr!("Nie zapisano awatara: {error}", error = e));
        }
        let _ = app.emit("avatars-changed", jids);
    });
}

/// Zdarzenia awatarów i wysyłania plików z połączenia konta.
pub fn on_event(app: &AppHandle, account: u32, ev: Event) {
    let files = app.state::<Files>();
    match ev {
        Event::AvatarHint { jid, hash, pep } => {
            if !known(app, account, &jid) {
                return;
            }
            match hash {
                None => {
                    if files.with_avatars(app, |s| s.assign(&jid, None)) == Some(true) {
                        avatar_changed(app, &jid);
                    }
                }
                Some(h) => {
                    let have = files.with_avatars(app, |s| s.has(&h)).unwrap_or(false);
                    if have {
                        if files.with_avatars(app, |s| s.assign(&jid, Some(&h))) == Some(true) {
                            avatar_changed(app, &jid);
                        }
                    } else if ask_again(&mut lock(&files.fetching), &h, Instant::now()) {
                        let _ = app.state::<Net>().send(
                            AccountId(account),
                            Command::FetchAvatar { jid, hash: h, pep },
                        );
                    }
                }
            }
        }
        Event::Avatar { jid, hash, data } => {
            lock(&files.fetching).remove(&hash);
            if !known(app, account, &jid) {
                return;
            }
            let res = files.with_avatars(app, |s| {
                s.put(&hash, &data)?;
                s.assign(&jid, Some(&hash));
                Ok::<_, String>(())
            });
            match res {
                // Także bez zmiany przypisania: plik mógł wrócić po usunięciu z dysku.
                Some(Ok(())) => avatar_changed(app, &jid),
                Some(Err(e)) => {
                    let _ = app.emit("notice", tr!("Nie zapisano awatara: {error}", error = e));
                }
                None => {}
            }
        }
        Event::AvatarPublished => {
            let _ = app.emit("notice", tr!("Awatar ustawiony prawidłowo."));
            let _ = app.emit("avatars-changed", ());
        }
        Event::UploadService { max_size, .. } => {
            lock(&files.upload).insert(account, max_size);
        }
        Event::UploadSlot {
            id,
            put,
            get,
            headers,
        } => {
            let Some(id) = id.strip_prefix('t').and_then(|n| n.parse::<u64>().ok()) else {
                return;
            };
            upload(app, id, put, get, headers);
        }
        Event::UploadFailed { id, reason } => {
            let Some(id) = id.strip_prefix('t').and_then(|n| n.parse::<u64>().ok()) else {
                return;
            };
            fail(app, id, &reason);
        }
        // Bezpośrednie przesyłanie (Jingle, SI) – ten sam obieg co pliki sieci z wtyczek.
        Event::FileOffer {
            transfer,
            from,
            name,
            size,
        } => {
            let auto = auto_accept(app, account, &from, &name, size);
            match file_offer(app, account, transfer, (&from, None), &name, size, !auto) {
                Ok(id) if auto => {
                    if let Err(e) = answer_offer(app, id, true) {
                        let _ = app.emit("notice", e);
                    }
                    changed(app);
                }
                Ok(_) => {}
                Err(e) => {
                    let _ = app.emit("notice", e);
                    let _ = app.state::<Net>().send(
                        AccountId(account),
                        Command::FileAnswer {
                            transfer,
                            accept: false,
                        },
                    );
                }
            }
        }
        Event::FileData { transfer, data } => {
            if let Err(e) = plugin_file_data(app, account, transfer, &data) {
                let _ = app
                    .state::<Net>()
                    .send(AccountId(account), Command::FileCancel { transfer });
                plugin_file_end(app, account, transfer, Err(e));
            }
        }
        Event::FileNext {
            transfer,
            offset,
            max,
        } => {
            let data = plugin_file_read(app, account, transfer, offset, max).unwrap_or_default();
            let _ = app
                .state::<Net>()
                .send(AccountId(account), Command::FileChunk { transfer, data });
        }
        Event::FileEnd { transfer, result } => plugin_file_end(app, account, transfer, result),
        _ => {}
    }
}

/// Awatar przyjmujemy tylko od kontaktów z listy i od własnych kont (obcy nie zapełnią dysku).
fn known(app: &AppHandle, account: u32, jid: &str) -> bool {
    let own = app
        .state::<AppState>()
        .account_with_password(AccountId(account))
        .is_some_and(|(a, _)| a.jid == jid);
    own || app
        .state::<Net>()
        .model()
        .roster
        .get(AccountId(account), jid)
        .is_some()
        || crate::protocols::protocol_of(app, account)
            .is_some_and(|(_, p)| network_image(&p.domain, jid))
}

/// Obrazek sieci wtyczki spoza listy kontaktów (od 0.9.6): uczestnik konferencji (`<login>@<domena>`),
/// konferencja (`rooms.<domena>`) albo przestrzeń drzewa kanałów (`spaces.<domena>`). Adresy innych
/// sieci – nie (sesja wtyczki tworzy tylko adresy swojej domeny, to drugie sprawdzenie).
fn network_image(domain: &str, jid: &str) -> bool {
    let Some((local, host)) = jid.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !jid.contains('/')
        && [
            domain.to_owned(),
            format!("rooms.{domain}"),
            format!("spaces.{domain}"),
        ]
        .iter()
        .any(|d| d.eq_ignore_ascii_case(host))
}

fn fail(app: &AppHandle, id: u64, reason: &str) {
    let files = app.state::<Files>();
    lock(&files.cancels).remove(&id);
    let t = files.update(id, |t| {
        t.state = TransferState::Failure;
        t.error = reason.to_owned();
        t.retry = keeps_for_retry(t) && t.path.as_deref().is_some_and(|p| Path::new(p).is_file());
    });
    if let Some(t) = t {
        if !t.retry {
            cleanup(&t);
        }
        let _ = app.emit("notice", format!("{}: {reason}", t.name));
    }
    changed(app);
}

/// Czy nieudana wysyłka zachowuje plik do ponowienia: własny plik tymczasowy wysyłany przez serwer plików
/// (obrazek, plik, adres). Odbiór, wysyłka bezpośrednia i pliki sieci z wtyczek – bez ponowienia. Plik
/// znika przy usunięciu wpisu, przy ponowieniu albo przy następnym uruchomieniu (`clean_temp`).
fn keeps_for_retry(t: &Transfer) -> bool {
    !t.incoming
        && t.temp
        && t.state == TransferState::Failure
        && (t.via.is_some()
            || matches!(
                t.delivery,
                Some(Delivery::Image | Delivery::File | Delivery::Url)
            ))
}

/// Ponawia nieudaną wysyłkę (okno rozmowy, „Ponów”): ten sam plik, rozmówca i forma doręczenia, nowy wpis
/// transferu w miejsce starego.
#[tauri::command]
pub fn transfer_retry(app: AppHandle, id: u64) -> Result<(), String> {
    let files = app.state::<Files>();
    let old = {
        let mut list = lock(&files.transfers);
        let i = list
            .iter()
            .position(|t| t.id == id && t.retry)
            .ok_or_else(|| tr!("Tej wysyłki nie można ponowić"))?;
        list.remove(i)
            .ok_or_else(|| tr!("Tej wysyłki nie można ponowić"))?
    };
    let Some(path) = old.path.clone() else {
        return Err(tr!("Tej wysyłki nie można ponowić"));
    };
    if old.via.is_none() && old.delivery.is_none() {
        return Err(tr!("Tej wysyłki nie można ponowić"));
    }
    let path = PathBuf::from(path);
    let mut head = Vec::with_capacity(64);
    let read = std::fs::File::open(&path).and_then(|f| {
        use std::io::Read;
        f.take(64).read_to_end(&mut head)
    });
    if read.is_err() {
        changed(&app);
        return Err(tr!("Plik do ponownej wysyłki już nie istnieje"));
    }
    let new_id = files.next_id();
    lock(&files.staged).insert(
        new_id,
        Staged {
            id: new_id,
            name: old.name.clone(),
            size: old.size,
            image: media::sniff(&head),
            too_big: false,
            path,
        },
    );
    changed(&app);
    match (old.via, old.delivery) {
        (Some(plugin), _) => {
            file_send_plugin(app.clone(), old.account, old.jid.clone(), new_id, plugin)
        }
        (None, Some(delivery)) => file_send(
            app.clone(),
            old.account,
            old.jid.clone(),
            new_id,
            delivery,
            None,
        ),
        (None, None) => Err(tr!("Tej wysyłki nie można ponowić")),
    }
}

fn cleanup(t: &Transfer) {
    if t.temp
        && let Some(p) = &t.path
    {
        let _ = std::fs::remove_file(p);
    }
}

/// Wysłanie pliku na adres szczeliny, potem wiadomość z odnośnikiem.
fn upload(app: &AppHandle, id: u64, put: String, get: String, headers: Vec<(String, String)>) {
    let files = app.state::<Files>();
    let Some(t) = files.update(id, |t| {
        t.state = TransferState::Active;
        t.url = Some(get.clone());
        t.clock = Some(Instant::now());
    }) else {
        return;
    };
    changed(app);
    let cancel = lock(&files.cancels).entry(id).or_default().clone();
    let opts = options(app, t.account);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // Kolejka: najwyżej `UPLOADS_AT_ONCE` wysyłek naraz (semafor nie jest zamykany).
        let _slot = UPLOAD_QUEUE.acquire().await;
        if cancel.is_cancelled() {
            let files = app.state::<Files>();
            lock(&files.cancels).remove(&id);
            if let Some(t) = files.update(id, |t| t.state = TransferState::Aborted) {
                cleanup(&t);
            }
            changed(&app);
            return;
        }
        let path = PathBuf::from(t.path.clone().unwrap_or_default());
        let progress = |n: u64| progress(&app, id, n);
        let res = if t.secret {
            put_secret(&path, &put, &get, &headers, &opts, &cancel, &progress).await
        } else {
            let ct = content_type(&t.name, media::sniff(&file_head(&path)));
            http::put_file(&put, &headers, &path, t.size, ct, &opts, &cancel, &progress)
                .await
                .map(|()| get)
        };
        let files = app.state::<Files>();
        lock(&files.cancels).remove(&id);
        match res {
            Ok(link) => {
                let t = files.update(id, |t| {
                    t.state = TransferState::Finished;
                    t.done = t.size;
                    t.url = Some(link.clone());
                });
                if let Some(t) = t {
                    cleanup(&t);
                    send_link(&app, &t, &link);
                }
                changed(&app);
            }
            Err(e) if cancel.is_cancelled() => {
                let t = files.update(id, |t| {
                    t.state = TransferState::Aborted;
                    t.error = e;
                });
                if let Some(t) = t {
                    cleanup(&t);
                }
                changed(&app);
            }
            Err(e) => fail(&app, id, &e),
        }
    });
}

/// O ile zaszyfrowany plik jest dłuższy od jawnego.
const SECRET_EXTRA: u64 = hejka_xmpp::omemo_file::TAG_LEN as u64;

/// Nazwa zaszyfrowanego pliku na serwerze: losowa, z samym rozszerzeniem (rozmówca poznaje po nim rodzaj).
fn secret_name(name: &str) -> String {
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| (1..=8).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_alphanumeric()))
        .unwrap_or("bin");
    format!(
        "{}.{}",
        hejka_xmpp::omemo_file::random_name(),
        ext.to_ascii_lowercase()
    )
}

/// Szyfruje plik do kopii tymczasowej i wysyła ją; wynik – odnośnik `aesgcm://` z kluczem.
async fn put_secret(
    path: &Path,
    put: &str,
    get: &str,
    headers: &[(String, String)],
    opts: &Options,
    cancel: &Cancel,
    progress: &(dyn Fn(u64) + Send + Sync),
) -> Result<String, String> {
    let sealed = path.with_extension("aesgcm");
    let (from, to) = (path.to_owned(), sealed.clone());
    let key = blocking(move || {
        let mut data = std::fs::read(&from).map_err(|e| tr!("Błąd odczytu: {error}", error = e))?;
        if data.len() as u64 > MAX_SEND {
            return Err(tr!(
                "Plik jest za duży – limit to {limit}",
                limit = media::human_size(MAX_SEND)
            ));
        }
        let key =
            hejka_xmpp::omemo_file::encrypt(&mut data).map_err(|e| i18n::tr(&e.to_string()))?;
        std::fs::write(&to, &data).map_err(|e| tr!("Błąd zapisu: {error}", error = e))?;
        Ok((key, data.len() as u64))
    })
    .await;
    let res = match key {
        Ok((key, size)) => match http::make_secret_link(get, &key) {
            Some(link) => {
                let ct = "application/octet-stream";
                http::put_file(put, headers, &sealed, size, ct, opts, cancel, progress)
                    .await
                    .map(|()| link)
            }
            None => Err(tr!(
                "Serwer plików nie używa HTTPS – zaszyfrowanego pliku nie można wysłać"
            )),
        },
        Err(e) => Err(e),
    };
    let _ = std::fs::remove_file(&sealed);
    res
}

/// Treść odnośnika do pamięci (do `max` bajtów); `aesgcm://` – odszyfrowana.
async fn fetch_link(url: &str, max: usize, opts: &Options) -> Result<Vec<u8>, String> {
    let Some(secret) = http::secret_link(url) else {
        return Ok(http::fetch(url, max, opts).await?.0);
    };
    let (address, key) = secret?;
    let (mut data, _) = http::fetch(&address, max + SECRET_EXTRA as usize, opts).await?;
    blocking(move || {
        hejka_xmpp::omemo_file::decrypt(&mut data, &key).map_err(|e| i18n::tr(&e.to_string()))?;
        Ok(data)
    })
    .await
}

/// Odnośnik do pliku `dest`; `aesgcm://` – pobrany obok, odszyfrowany w pamięci (do [`MAX_SEND`]) i dopiero
/// po sprawdzeniu całości zapisany pod właściwą nazwą.
async fn download_link(
    url: &str,
    dest: &Path,
    opts: &Options,
    cancel: &Cancel,
    progress: &(dyn Fn(u64) + Send + Sync),
) -> Result<u64, String> {
    let Some(secret) = http::secret_link(url) else {
        return http::download(url, dest, MAX_DOWNLOAD, opts, cancel, progress)
            .await
            .map(|f| f.size);
    };
    let (address, key) = secret?;
    let sealed = dest.with_file_name(format!(
        "{}.aesgcm",
        dest.file_name().and_then(|n| n.to_str()).unwrap_or("plik")
    ));
    let max = MAX_SEND + SECRET_EXTRA;
    http::download(&address, &sealed, max, opts, cancel, progress).await?;
    let (from, to) = (sealed.clone(), dest.to_owned());
    let res = blocking(move || {
        let mut data = std::fs::read(&from).map_err(|e| tr!("Błąd odczytu: {error}", error = e))?;
        hejka_xmpp::omemo_file::decrypt(&mut data, &key).map_err(|e| i18n::tr(&e.to_string()))?;
        if to.exists() {
            return Err(tr!("Plik o tej nazwie już istnieje"));
        }
        hejka_core::store::write_atomic(&to, &data)
            .map_err(|e| tr!("Błąd zapisu: {error}", error = e))?;
        Ok(data.len() as u64)
    })
    .await;
    let _ = std::fs::remove_file(&sealed);
    res
}

/// Początek pliku (do 16 bajtów) – do rozpoznania rodzaju bez czytania całego pliku (do 100 MiB).
fn file_head(path: &Path) -> Vec<u8> {
    use std::io::Read;
    let mut head = Vec::with_capacity(16);
    if let Ok(f) = std::fs::File::open(path) {
        let _ = f.take(16).read_to_end(&mut head);
    }
    head
}

/// Ostatnie zdarzenie postępu – wspólne dla wszystkich transferów, żeby kilka wysyłek naraz nie
/// mnożyło odświeżeń okien (każde pobiera całą listę i rysuje ją od nowa).
static LAST_PROGRESS: Mutex<Option<Instant>> = Mutex::new(None);

/// Zdarzenie postępu do okien najwyżej co 250 ms (łącznie dla wszystkich transferów). Początek
/// i koniec transferu zgłaszają się osobno przez [`changed`].
fn progress_changed(app: &AppHandle) {
    {
        let mut l = lock(&LAST_PROGRESS);
        if l.is_some_and(|l| l.elapsed().as_millis() < 250) {
            return;
        }
        *l = Some(Instant::now());
    }
    changed(app);
}

/// Postęp wysyłki lub pobierania HTTP.
fn progress(app: &AppHandle, id: u64, n: u64) {
    let files = app.state::<Files>();
    files.update(id, |t| {
        t.done = n;
        if let Some(c) = t.clock {
            let secs = c.elapsed().as_secs_f64();
            if secs > 0.2 {
                t.speed = (n as f64 / secs) as u64;
            }
        }
    });
    progress_changed(app);
}

/// Wiadomość z odnośnikiem po wysłaniu (Obrazek/Plik – z `jabber:x:oob`, URL – sam tekst) i wiersz
/// w rozmowie i archiwum jak przy zwykłej wiadomości.
fn send_link(app: &AppHandle, t: &Transfer, url: &str) {
    let net = app.state::<Net>();
    let account = AccountId(t.account);
    let room = net.model().is_room(account, &t.jid);
    let cmd = match t.delivery {
        _ if t.secret => Command::SendAttachment {
            to: t.jid.clone(),
            url: url.to_owned(),
            room,
        },
        Some(Delivery::Url) if room => Command::SendRoomMessage {
            room: t.jid.clone(),
            body: url.to_owned(),
            reply_to: String::new(),
        },
        Some(Delivery::Url) => Command::SendMessage {
            to: t.jid.clone(),
            body: url.to_owned(),
            id: None,
        },
        _ => Command::SendAttachment {
            to: t.jid.clone(),
            url: url.to_owned(),
            room,
        },
    };
    if let Err(e) = net.send(account, cmd) {
        let _ = app.emit("notice", e);
        return;
    }
    if !room {
        outgoing_line(app, account, &t.jid, url);
    }
    crate::addons::play(app, "message_out");
}

/// Wiersz wysłanej wiadomości w rozmowie i archiwum (pokój dostaje go z kopii od serwera).
fn outgoing_line(app: &AppHandle, account: AccountId, jid: &str, body: &str) {
    let net = app.state::<Net>();
    let (mut line, _) =
        net.model()
            .push_line(account, jid, false, body.to_owned(), String::new(), now());
    if app
        .state::<crate::omemo::Omemo>()
        .enabled(app, account, jid)
    {
        net.model()
            .change_line_by_id(account, jid, line.id, |l| l.encrypted = true);
        line.encrypted = true;
    }
    crate::net::archive_outgoing(app, account, jid, &line);
    let _ = app.emit(
        "chat-line",
        serde_json::json!({ "account": account.0, "jid": jid, "line": line }),
    );
}

// ---------------------------------------------------------------- komendy: wysyłanie

/// Plik z okna (surowe bajty; nazwa w nagłówku `x-name`, zakodowana jak w adresie). Zwraca opis do
/// okna „Forma doręczenia”. Za duży – odmowa.
#[tauri::command(async)]
pub fn file_stage(app: AppHandle, request: tauri::ipc::Request<'_>) -> Result<Staged, String> {
    let data = crate::platform::invoke_bytes(request.body(), MAX_SEND as usize)?;
    let name = request
        .headers()
        .get("x-name")
        .and_then(|v| v.to_str().ok())
        .map(http::percent_decode)
        .unwrap_or_default();
    stage_bytes(&app, &name, &data)
}

/// Treść do wysłania: obrazek bez metadanych (położenie, aparat, autor, daty – zostaje orientacja),
/// zanim trafi do kolejki – każda sieć i forma doręczenia (serwer plików, Jingle, wtyczki) dostaje
/// już czystą kopię. Inne pliki – bez zmian.
fn send_copy(data: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    if media::sniff(data).is_some() {
        std::borrow::Cow::Owned(hejka_core::strip::strip_metadata(data.to_vec()))
    } else {
        std::borrow::Cow::Borrowed(data)
    }
}

pub(crate) fn stage_bytes(app: &AppHandle, name: &str, data: &[u8]) -> Result<Staged, String> {
    let data = send_copy(data);
    let data = &data[..];
    let size = data.len() as u64;
    if size == 0 {
        return Err(tr!("Plik jest pusty"));
    }
    if size > MAX_SEND {
        return Err(tr!(
            "Plik jest za duży (limit {limit})",
            limit = media::human_size(MAX_SEND)
        ));
    }
    let files = app.state::<Files>();
    {
        let staged = lock(&files.staged);
        if staged.len() >= MAX_BATCH * 4 {
            return Err(tr!("Za dużo plików czeka na wysłanie"));
        }
    }
    let id = files.next_id();
    let path = temp_dir(app)?.join(format!("wysylka-{id}"));
    // Plik tymczasowy (usuwany po wysłaniu i przy starcie) – bez `fsync`: zapis atomowy z `fsync`
    // kosztuje dziesiątki ms na plik i to on opóźniał okno „Forma doręczenia” przy kilku plikach.
    // Plik trafia do `staged` dopiero po pełnym zapisie, więc nikt nie czyta go w połowie.
    std::fs::write(&path, data).map_err(|e| tr!("Błąd zapisu: {error}", error = e))?;
    let image = media::sniff(data);
    let staged = Staged {
        id,
        name: media::safe_file_name(name),
        size,
        image,
        too_big: image.is_some() && data.len() > MAX_PREVIEW,
        path,
    };
    lock(&files.staged).insert(id, staged.clone());
    Ok(staged)
}

/// Pliki upuszczone na okno rozmów (ścieżki od systemu): do wysłania, okno dostaje ich opis
/// (`files-dropped`) i otwiera „Formę doręczenia” dla bieżącej rozmowy. Ponad limit – odrzucone
/// (wzór `FileTransferDropLimit`).
pub fn dropped(app: &AppHandle, paths: &[PathBuf]) {
    // Czytanie i zapis plików (do 100 MiB każdy, z `fsync`) poza wątkiem okien – inaczej okna stają.
    let app = app.clone();
    let paths = paths.to_vec();
    std::thread::spawn(move || dropped_files(&app, &paths));
}

/// Ile plików przygotowujemy naraz (czytanie, usuwanie metadanych, zapis kopii).
const STAGE_PARALLEL: usize = 4;

fn dropped_files(app: &AppHandle, paths: &[PathBuf]) {
    let mut files: Vec<&PathBuf> = paths.iter().filter(|p| p.is_file()).collect();
    if files.len() > MAX_BATCH {
        let _ = app.emit(
            "notice",
            tr!(
                "Najwięcej {max} plików naraz. Reszta plików została odrzucona.",
                max = MAX_BATCH
            ),
        );
        files.truncate(MAX_BATCH);
    }
    // Po kilka plików naraz (kolejność zostaje) – przy wielu zdjęciach okno pokazuje się szybciej.
    let mut out = Vec::new();
    for chunk in files.chunks(STAGE_PARALLEL) {
        let staged: Vec<Option<Staged>> = std::thread::scope(|sc| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|p| sc.spawn(move || dropped_one(app, p)))
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().ok().flatten())
                .collect()
        });
        out.extend(staged.into_iter().flatten());
    }
    if !out.is_empty() {
        let _ = app.emit_to("chat", "files-dropped", out);
    }
}

/// Jeden upuszczony plik do wysłania; błąd – komunikat i `None`.
fn dropped_one(app: &AppHandle, p: &Path) -> Option<Staged> {
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let read = std::fs::metadata(p)
        .map_err(|e| e.to_string())
        .and_then(|m| {
            if m.len() > MAX_SEND {
                Err(tr!(
                    "Plik jest za duży (limit {limit})",
                    limit = media::human_size(MAX_SEND)
                ))
            } else {
                std::fs::read(p).map_err(|e| e.to_string())
            }
        });
    match read.and_then(|d| stage_bytes(app, &name, &d)) {
        Ok(s) => Some(s),
        Err(e) => {
            let _ = app.emit("notice", format!("{name}: {e}"));
            None
        }
    }
}

/// Zamknięcie okna transferów: „Zawsze usuwaj przy zamykaniu okna” czyści zakończone.
pub fn transfers_closed(app: &AppHandle) {
    if app.state::<AppState>().settings().transfers.auto_clear {
        lock(&app.state::<Files>().transfers).retain(|t| !t.state.done());
    }
}

/// Podgląd pliku czekającego na wysłanie (okno „Forma doręczenia”) – tylko obrazki, jako `data:`.
#[tauri::command(async)]
pub fn file_staged_preview(files: State<'_, Files>, id: u64) -> Result<String, String> {
    let s = lock(&files.staged)
        .get(&id)
        .cloned()
        .ok_or_else(|| tr!("Nie ma takiego pliku"))?;
    let kind = s.image.ok_or_else(|| tr!("To nie jest obrazek"))?;
    if s.size as usize > MAX_PREVIEW {
        return Err(tr!("Obrazek jest za duży na podgląd"));
    }
    let data = std::fs::read(&s.path).map_err(|e| e.to_string())?;
    Ok(data_url(kind, &data))
}

fn data_url(kind: media::ImageKind, data: &[u8]) -> String {
    hejka_theme::data_uri(kind.mime(), data)
}

/// Porzuca pliki czekające na wysłanie (Anuluj w „Formie doręczenia”).
#[tauri::command]
pub fn file_unstage(files: State<'_, Files>, ids: Vec<u64>) {
    let mut staged = lock(&files.staged);
    for id in ids.iter().take(MAX_BATCH * 4) {
        if let Some(s) = staged.remove(id) {
            let _ = std::fs::remove_file(s.path);
        }
    }
}

/// Nagranie z okna rozmowy zapisane przez WebView w kawałkach (MP4) → zwykły MP4 z długością
/// w nagłówku (klient GG i inne odtwarzacze inaczej pokazują 0:00). Inny plik albo błąd – bez zmian.
fn flatten_recording(staged: &mut Staged) {
    let Ok(data) = std::fs::read(&staged.path) else {
        return;
    };
    let Some(flat) = hejka_core::mp4_flat::flatten(&data) else {
        return;
    };
    if hejka_core::store::write_atomic(&staged.path, &flat).is_ok() {
        staged.size = flat.len() as u64;
    }
}

/// Nagranie przed wysłaniem: do kontaktu Jabbera – zwykły MP4 z długością (serwery i odtwarzacze innych
/// programów), do sieci wtyczki – według jej `voice` (od 0.9.22), a bez niego plik bez zmian.
fn prepare_recording(
    staged: &mut Staged,
    protocol: Option<&hejka_theme::plugin::Protocol>,
) -> Result<(), String> {
    use hejka_theme::plugin::VoiceFormat;
    let Some(p) = protocol else {
        flatten_recording(staged);
        return Ok(());
    };
    let Some(voice) = &p.voice else {
        return Ok(());
    };
    let mut head = [0; 12];
    let n = std::fs::File::open(&staged.path)
        .and_then(|mut f| std::io::Read::read(&mut f, &mut head))
        .map_err(|_| tr!("Nie można odczytać nagrania"))?;
    let format = voice_format(&head[..n], &voice.formats)
        .ok_or_else(|| tr!("Ta sieć nie przyjmuje nagrań w formacie tego systemu."))?;
    if format == VoiceFormat::Mp4Flat {
        flatten_recording(staged);
    }
    match voice.max_bytes {
        Some(max) if staged.size > max => Err(tr!(
            "Nagranie jest za duże – sieć przyjmuje do {limit}",
            limit = media::human_size(max)
        )),
        _ => Ok(()),
    }
}

/// Format wysłanego nagrania: rodzaj pliku po zawartości i pierwszy pasujący z listy sieci.
fn voice_format(
    head: &[u8],
    formats: &[hejka_theme::plugin::VoiceFormat],
) -> Option<hejka_theme::plugin::VoiceFormat> {
    use hejka_theme::plugin::VoiceFormat::*;
    let kinds: &[_] = if head.get(4..8) == Some(b"ftyp") {
        &[Mp4Flat, Mp4]
    } else if head.starts_with(b"OggS") {
        &[OggOpus]
    } else if head.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        &[WebmOpus]
    } else {
        return None;
    };
    formats.iter().copied().find(|f| kinds.contains(f))
}

/// Wysyła plik czekający na wysłanie do rozmówcy (albo pokoju) wybraną formą; `voice` – nagranie
/// z okna rozmowy (sieć wtyczki dostaje `voice: true` w `file-send`, XMPP – zwykły plik).
#[tauri::command(async)]
pub fn file_send(
    app: AppHandle,
    account: u32,
    jid: String,
    id: u64,
    delivery: Delivery,
    voice: Option<bool>,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let account_id = crate::net::account_id(&state, account)?;
    let jid = crate::net::peer_jid(&jid)?;
    let files = app.state::<Files>();
    let mut staged = lock(&files.staged)
        .remove(&id)
        .ok_or_else(|| tr!("Nie ma takiego pliku"))?;
    if voice == Some(true) {
        let protocol = crate::protocols::protocol_of(&app, account).map(|(_, p)| p);
        if let Err(e) = prepare_recording(&mut staged, protocol.as_ref()) {
            let _ = std::fs::remove_file(&staged.path);
            return Err(e);
        }
    }
    // Konto sieci wtyczki (API 3): obrazki i pliki przez wtyczkę, bez usługi serwera.
    if let Some(features) = crate::protocols::features_of(&app, account) {
        return match delivery {
            Delivery::Image if features.iter().any(|f| f == "images") => {
                send_plugin_image(&app, account, &jid, &staged)
            }
            Delivery::File if features.iter().any(|f| f == "files") => {
                let max = plugin_send_limits(&app, account).1;
                if staged.size > max {
                    let _ = std::fs::remove_file(&staged.path);
                    return Err(tr!(
                        "Plik jest za duży – sieć przyjmuje do {limit}",
                        limit = media::human_size(max)
                    ));
                }
                send_plugin_file(&app, account, &jid, &staged, voice == Some(true))
            }
            _ => {
                let _ = std::fs::remove_file(&staged.path);
                Err(match delivery {
                    Delivery::Image => tr!("Ta sieć nie przyjmuje obrazków."),
                    Delivery::Url => {
                        tr!("Ta sieć nie ma serwera plików – nie można wysłać adresu.")
                    }
                    Delivery::File | Delivery::Direct => {
                        tr!("Ta sieć nie obsługuje wysyłania plików.")
                    }
                })
            }
        };
    }
    let max = lock(&files.upload).get(&account).copied();
    // Rozmowa szyfrowana: Jingle nie szyfruje pliku OMEMO, więc zamiast cichego wysłania bez szyfrowania – odmowa.
    if app
        .state::<crate::omemo::Omemo>()
        .enabled(&app, account_id, &jid)
        && (delivery == Delivery::Direct
            || !max.is_some_and(|m| m.is_none_or(|m| staged.size + SECRET_EXTRA <= m)))
    {
        let _ = std::fs::remove_file(&staged.path);
        return Err(tr!(
            "Rozmowa jest szyfrowana, a ten plik można wysłać tylko bez szyfrowania (serwer plików go nie \
             przyjmie albo wybrano wysyłanie bezpośrednie). Wyłącz szyfrowanie OMEMO, aby go wysłać."
        ));
    }
    // Bez serwera plików albo plik ponad jego limit – plik i obrazek idą bezpośrednio (Jingle);
    // sam adres (URL) wymaga serwera.
    let fits = max.is_some_and(|m| m.is_none_or(|m| staged.size <= m));
    if delivery == Delivery::Direct || (!fits && delivery != Delivery::Url) {
        if staged.size > MAX_SEND {
            let _ = std::fs::remove_file(&staged.path);
            return Err(tr!(
                "Plik jest za duży – limit to {limit}",
                limit = media::human_size(MAX_SEND)
            ));
        }
        return send_direct_file(&app, account, &jid, &staged);
    }
    let Some(max) = max else {
        let _ = std::fs::remove_file(&staged.path);
        return Err(tr!(
            "Serwer tego konta nie udostępnia wysyłania plików (HTTP File Upload)."
        ));
    };
    if max.is_some_and(|m| staged.size > m) {
        let _ = std::fs::remove_file(&staged.path);
        return Err(tr!(
            "Plik jest za duży – serwer przyjmuje do {limit}",
            limit = media::human_size(max.unwrap_or_default())
        ));
    }
    let secret = app
        .state::<crate::omemo::Omemo>()
        .enabled(&app, account_id, &jid);
    let t = Transfer {
        id,
        incoming: false,
        account,
        jid: jid.clone(),
        sender: None,
        place: None,
        name: staged.name.clone(),
        size: staged.size,
        done: 0,
        state: TransferState::Negotiation,
        error: String::new(),
        path: Some(staged.path.to_string_lossy().into_owned()),
        url: None,
        started: now(),
        speed: 0,
        retry: false,
        offer: false,
        delivery: Some(delivery),
        clock: None,
        temp: true,
        via: None,
        secret,
    };
    files.push(t);
    changed(&app);
    let res = app.state::<Net>().send(
        account_id,
        Command::RequestUploadSlot {
            id: format!("t{id}"),
            name: if secret {
                secret_name(&staged.name)
            } else {
                staged.name.clone()
            },
            size: staged.size + if secret { SECRET_EXTRA } else { 0 },
            content_type: if secret {
                "application/octet-stream".into()
            } else {
                content_type(&staged.name, staged.image).into()
            },
        },
    );
    if let Err(e) = res {
        fail(&app, id, &e);
        return Err(e);
    }
    Ok(())
}

/// Czy konto może wysyłać pliki (usługa serwera znaleziona) i limit rozmiaru.
/// `image`, `file`, `url` – formy doręczenia, które konto przyjmuje (okno „Forma doręczenia”).
#[derive(Serialize)]
pub struct UploadInfo {
    pub available: bool,
    pub max_size: Option<u64>,
    pub image: bool,
    pub file: bool,
    pub url: bool,
    /// Bezpośrednio do rozmówcy (Jingle) – tylko konta XMPP; plik do `direct_max`.
    pub direct: bool,
    pub direct_max: u64,
    /// Kilka obrazków naraz jedną wiadomością (`file_send_images`) – sieć wtyczki z `image-album`.
    pub album: bool,
    /// Sieć wtyczki: największy obrazek po zmniejszeniu (`protocol.limits.image`, od 0.9.12) i największy
    /// obrazek, który program zmniejsza; większy obrazek program zmniejsza przed wysłaniem.
    pub image_max: Option<u64>,
    pub image_input: Option<u64>,
    /// Sieć wtyczki: największy plik formą „Plik” (`protocol.limits.file`, od 0.9.12).
    pub file_max: Option<u64>,
    /// Sieć wtyczki: formaty i limity nagrań głosowych (`voice`, od 0.9.22).
    pub voice: Option<hejka_theme::plugin::Voice>,
}

/// Limity wysyłki do sieci wtyczki konta: obrazek (bajty, po zmniejszeniu; do
/// [`media::MAX_CHAT_IMAGE`]) i plik (do [`MAX_SEND`]) – z `protocol.limits` wtyczki, bez nich limity
/// programu.
pub(crate) fn plugin_send_limits(app: &AppHandle, account: u32) -> (usize, u64) {
    let limits = crate::protocols::protocol_of(app, account)
        .map(|(_, p)| p.limits)
        .unwrap_or_default();
    send_limits(limits.image, limits.file)
}

fn send_limits(image: Option<u64>, file: Option<u64>) -> (usize, u64) {
    let max_image = media::MAX_CHAT_IMAGE as u64;
    (
        image.map_or(max_image, |n| n.min(max_image)) as usize,
        file.map_or(MAX_SEND, |n| n.min(MAX_SEND)),
    )
}

#[tauri::command]
pub fn file_upload_info(app: AppHandle, account: u32) -> UploadInfo {
    // Sieć wtyczki (API 3): obrazki (`images`) i pliki (`files`) przez wtyczkę, bez adresów.
    if let Some(features) = crate::protocols::features_of(&app, account) {
        let image = features.iter().any(|f| f == "images");
        let file = features.iter().any(|f| f == "files");
        let (image_max, file_max) = plugin_send_limits(&app, account);
        let image_input = hejka_core::shrink::MAX_SHRINK_INPUT as u64;
        return UploadInfo {
            available: image || file,
            max_size: Some(match (image, file) {
                (true, true) => file_max.max(image_input),
                (false, true) => file_max,
                _ => image_input,
            }),
            image_max: image.then_some(image_max as u64),
            image_input: image.then_some(image_input),
            file_max: file.then_some(file_max),
            image,
            file,
            url: false,
            direct: false,
            direct_max: 0,
            album: image && features.iter().any(|f| f == "image-album"),
            voice: crate::protocols::protocol_of(&app, account).and_then(|(_, p)| p.voice),
        };
    }
    // Konto XMPP: serwer plików (gdy jest) i zawsze bezpośrednio do rozmówcy (Jingle).
    match lock(&app.state::<Files>().upload).get(&account) {
        Some(max) => UploadInfo {
            available: true,
            max_size: *max,
            image: true,
            file: true,
            url: true,
            direct: true,
            direct_max: MAX_SEND,
            album: false,
            image_max: None,
            image_input: None,
            file_max: None,
            voice: None,
        },
        None => UploadInfo {
            available: true,
            max_size: Some(MAX_SEND),
            image: true,
            file: true,
            url: false,
            direct: true,
            direct_max: MAX_SEND,
            album: false,
            image_max: None,
            image_input: None,
            file_max: None,
            voice: None,
        },
    }
}

/// Okno „Forma doręczenia” dla plików czekających na wysłanie (wzór `frmDeliveryType`, 541×379).
#[tauri::command]
pub async fn open_delivery(
    app: AppHandle,
    account: u32,
    jid: String,
    ids: Vec<u64>,
) -> Result<(), String> {
    let jid = crate::net::peer_jid(&jid)?;
    let files = app.state::<Files>();
    let list: Vec<Staged> = {
        let staged = lock(&files.staged);
        ids.iter()
            .take(MAX_BATCH)
            .filter_map(|i| staged.get(i).cloned())
            .collect()
    };
    if list.is_empty() {
        return Err(tr!("Nie ma plików do wysłania"));
    }
    *lock(&files.delivery) = Some(DeliveryTarget {
        account,
        jid,
        files: list,
    });
    let win = crate::platform::Win {
        label: "delivery",
        title: &tr!("Forma doręczenia"),
        url: "delivery.html".into(),
        size: (541.0, 379.0),
        min_size: (541.0, 379.0),
    };
    crate::platform::open(&app, win, true)?;
    let _ = app.emit_to("delivery", "delivery-target", ());
    Ok(())
}

#[tauri::command]
pub fn delivery_target(files: State<'_, Files>) -> Option<DeliveryTarget> {
    lock(&files.delivery).clone()
}

// ---------------------------------------------------------------- formy doręczenia wtyczek

/// Wysyła plik czekający na wysłanie formą doręczenia wtyczki `plugin` (API 3, od 0.9.10): wpis
/// transferu (Negocjacja) i zdarzenie `file-upload` tylko dla tej wtyczki. Dalej prowadzi ją wtyczka
/// akcjami `file-upload-send` i `file-upload-done`/`-error`, każdą w ciągu 60 s.
#[tauri::command(async)]
pub fn file_send_plugin(
    app: AppHandle,
    account: u32,
    jid: String,
    id: u64,
    plugin: String,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let account_id = crate::net::account_id(&state, account)?;
    let jid = crate::net::peer_jid(&jid)?;
    let files = app.state::<Files>();
    let staged = lock(&files.staged)
        .remove(&id)
        .ok_or_else(|| tr!("Nie ma takiego pliku"))?;
    let refuse = |e: String| {
        let _ = std::fs::remove_file(&staged.path);
        Err(e)
    };
    if !crate::plugins::upload_forms(&app)
        .iter()
        .any(|f| f.plugin == plugin)
    {
        return refuse(tr!(
            "Ta forma doręczenia nie jest dostępna (wtyczka wyłączona?)"
        ));
    }
    if lock(&files.upload_queue).len() >= MAX_PLUGIN_QUEUE {
        return refuse(tr!(
            "Za dużo wysyłek formami wtyczek w kolejce (najwięcej {max})",
            max = MAX_PLUGIN_QUEUE
        ));
    }
    let room = app.state::<Net>().model().is_room(account_id, &jid);
    files.push(Transfer {
        id,
        incoming: false,
        account,
        jid: jid.clone(),
        sender: None,
        place: None,
        name: staged.name.clone(),
        size: staged.size,
        done: 0,
        state: TransferState::Negotiation,
        error: String::new(),
        path: Some(staged.path.to_string_lossy().into_owned()),
        url: None,
        started: now(),
        speed: 0,
        retry: false,
        offer: false,
        delivery: None,
        clock: None,
        temp: true,
        via: Some(plugin.clone()),
        secret: false,
    });
    lock(&files.upload_queue).push_back(QueuedUpload {
        id,
        plugin,
        event: serde_json::json!({
            "upload": id,
            "account": account,
            "jid": jid,
            "room": room,
            "name": staged.name,
            "size": staged.size,
            "type": content_type(&staged.name, staged.image),
        }),
    });
    changed(&app);
    pump_plugin_uploads(&app);
    Ok(())
}

/// Kolejka form doręczenia wtyczek: następne wysyłki ruszają, gdy trwa mniej niż
/// [`PLUGIN_UPLOADS_AT_ONCE`] (wołane po dodaniu i po każdym końcu wysyłki).
fn pump_plugin_uploads(app: &AppHandle) {
    let files = app.state::<Files>();
    loop {
        let next = {
            let mut uploads = lock(&files.uploads);
            if uploads.len() >= PLUGIN_UPLOADS_AT_ONCE {
                return;
            }
            let Some(q) = lock(&files.upload_queue).pop_front() else {
                return;
            };
            let seq = files.next_id();
            uploads.insert(
                q.id,
                PluginUpload {
                    plugin: q.plugin.clone(),
                    step: UploadStep::Waiting,
                    seq,
                },
            );
            (q, seq)
        };
        let (q, seq) = next;
        crate::plugins::upload_event(app, &q.plugin, "file-upload", q.event);
        upload_deadline(app, q.id, seq);
    }
}

/// Wysyłka formą wtyczki jeszcze w kolejce – usunięta (przerwanie w oknie transferów).
fn unqueue_plugin_upload(app: &AppHandle, id: u64) -> bool {
    let files = app.state::<Files>();
    let found = {
        let mut queue = lock(&files.upload_queue);
        let before = queue.len();
        queue.retain(|q| q.id != id);
        queue.len() != before
    };
    if found {
        aborted(app, id, &tr!("Przerwano"));
    }
    found
}

/// Po 60 s krok wysyłki o numerze `seq` (czekanie na wtyczkę) wciąż trwa – wysyłka nieudana.
fn upload_deadline(app: &AppHandle, id: u64, seq: u64) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(PLUGIN_UPLOAD_WAIT).await;
        let files = app.state::<Files>();
        let late = {
            let mut uploads = lock(&files.uploads);
            let late = uploads
                .get(&id)
                .is_some_and(|u| u.seq == seq && u.step != UploadStep::Sending);
            if late {
                uploads.remove(&id);
            }
            late
        };
        if late {
            fail(&app, id, &tr!("wtyczka nie odpowiedziała na czas"));
            pump_plugin_uploads(&app);
        }
    });
}

/// Wysyłka `upload` wtyczki `plugin` w kroku `step` – przejście do `next` z nowym numerem kroku.
fn upload_step(
    files: &Files,
    plugin: &str,
    upload: u64,
    step: UploadStep,
    next: Option<UploadStep>,
) -> Result<u64, String> {
    let mut uploads = lock(&files.uploads);
    let u = uploads
        .get_mut(&upload)
        .filter(|u| u.plugin == plugin)
        .ok_or_else(|| tr!("Nie ma takiej wysyłki (zakończona albo nie tej wtyczki)"))?;
    if u.step != step {
        return Err(match u.step {
            UploadStep::Waiting => tr!("Plik nie został jeszcze wysłany (file-upload-send)"),
            UploadStep::Sending => tr!("Plik jest właśnie wysyłany"),
            UploadStep::Sent => tr!("Plik został już wysłany (file-upload-send raz na wysyłkę)"),
        });
    }
    let seq = files.next_id();
    match next {
        Some(n) => {
            u.step = n;
            u.seq = seq;
        }
        None => {
            uploads.remove(&upload);
        }
    }
    Ok(seq)
}

/// `file-upload-send`: program wysyła plik formularzem na adres wtyczki (host już sprawdzony
/// z `plugin.http`), z postępem w oknie transferów; wynik – odpowiedź serwera z każdym kodem.
pub async fn plugin_upload_send(
    app: &AppHandle,
    plugin: &str,
    upload: u64,
    url: &str,
    mut form: http::Form,
    max: usize,
) -> Result<http::Response, String> {
    let files = app.state::<Files>();
    upload_step(
        &files,
        plugin,
        upload,
        UploadStep::Waiting,
        Some(UploadStep::Sending),
    )?;
    let Some(t) = files.update(upload, |t| {
        t.state = TransferState::Active;
        t.clock = Some(Instant::now());
    }) else {
        lock(&files.uploads).remove(&upload);
        pump_plugin_uploads(app);
        return Err(tr!("Nie ma takiej wysyłki"));
    };
    changed(app);
    let cancel = lock(&files.cancels).entry(upload).or_default().clone();
    let path = PathBuf::from(t.path.clone().unwrap_or_default());
    let head = std::fs::File::open(&path)
        .and_then(|f| {
            use std::io::Read;
            let mut b = Vec::with_capacity(64);
            f.take(64).read_to_end(&mut b).map(|_| b)
        })
        .unwrap_or_default();
    form.file_name = t.name.clone();
    form.content_type = content_type(&t.name, media::sniff(&head)).into();
    let opts = Options {
        proxy: crate::services::network(app).proxy,
        allow_local: false,
        no_redirects: true,
        // Test okna (osobny katalog danych): serwer usług HTTP zamiast hosta z adresu.
        connect_to: crate::protocols::test_plugin_http(),
    };
    let progress = |n: u64| progress(app, upload, n);
    let res = http::upload_form(url, &form, &path, t.size, max, &opts, &cancel, &progress).await;
    lock(&files.cancels).remove(&upload);
    match res {
        Ok(r) => {
            let seq = upload_step(
                &files,
                plugin,
                upload,
                UploadStep::Sending,
                Some(UploadStep::Sent),
            )?;
            files.update(upload, |t| t.done = t.size);
            changed(app);
            upload_deadline(app, upload, seq);
            Ok(r)
        }
        Err(e) if cancel.is_cancelled() => {
            lock(&files.uploads).remove(&upload);
            aborted(app, upload, &e);
            pump_plugin_uploads(app);
            crate::plugins::upload_event(
                app,
                plugin,
                "file-upload-cancel",
                serde_json::json!({ "upload": upload }),
            );
            Err(e)
        }
        Err(e) => {
            lock(&files.uploads).remove(&upload);
            fail(app, upload, &e);
            pump_plugin_uploads(app);
            Err(e)
        }
    }
}

/// `file-upload-done`: koniec wysyłki i wiadomość z odnośnikiem do rozmówcy – „`text`” i odnośnik
/// w drugim wierszu, bez `text` – „nazwa, rozmiar: odnośnik” (bez nawiasu – „B)” to emotka).
pub fn plugin_upload_done(
    app: &AppHandle,
    plugin: &str,
    upload: u64,
    url: &str,
    text: Option<&str>,
) -> Result<(), String> {
    let files = app.state::<Files>();
    upload_step(&files, plugin, upload, UploadStep::Sent, None)?;
    pump_plugin_uploads(app);
    let t = files
        .update(upload, |t| {
            t.state = TransferState::Finished;
            t.done = t.size;
            t.url = Some(url.to_owned());
        })
        .ok_or_else(|| tr!("Nie ma takiej wysyłki"))?;
    cleanup(&t);
    changed(app);
    let body = upload_message(&t.name, t.size, url, text);
    let account = AccountId(t.account);
    let net = app.state::<Net>();
    let room = net.model().is_room(account, &t.jid);
    let cmd = if room {
        Command::SendRoomMessage {
            room: t.jid.clone(),
            body: body.clone(),
            reply_to: String::new(),
        }
    } else {
        Command::SendMessage {
            to: t.jid.clone(),
            body: body.clone(),
            id: None,
        }
    };
    if let Err(e) = net.send(account, cmd) {
        let _ = app.emit("notice", format!("{}: {e}", t.name));
        return Err(e);
    }
    if !room {
        outgoing_line(app, account, &t.jid, &body);
    }
    crate::addons::play(app, if room { "room_out" } else { "message_out" });
    Ok(())
}

/// Treść wiadomości z odnośnikiem formy doręczenia wtyczki.
fn upload_message(name: &str, size: u64, url: &str, text: Option<&str>) -> String {
    match text.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => format!("{t}\n{url}"),
        None => format!("{name}, {}: {url}", media::human_size(size)),
    }
}

/// `file-upload-error`: wysyłka nieudana – komunikat „wtyczka: powód” i „Ponów” w oknie rozmowy.
pub fn plugin_upload_error(
    app: &AppHandle,
    plugin: &str,
    upload: u64,
    reason: &str,
) -> Result<(), String> {
    let files = app.state::<Files>();
    let step = lock(&files.uploads)
        .get(&upload)
        .filter(|u| u.plugin == plugin)
        .map(|u| u.step)
        .ok_or_else(|| tr!("Nie ma takiej wysyłki (zakończona albo nie tej wtyczki)"))?;
    if step == UploadStep::Sending {
        return Err(tr!("Plik jest właśnie wysyłany"));
    }
    upload_step(&files, plugin, upload, step, None)?;
    fail(app, upload, reason);
    pump_plugin_uploads(app);
    Ok(())
}

/// Przerwanie w oknie transferów wysyłki wtyczki, która czeka na wtyczkę (nie w trakcie wysyłania –
/// to przerywa `cancels`): koniec wysyłki i `file-upload-cancel` dla wtyczki.
fn plugin_upload_cancel(app: &AppHandle, id: u64) -> bool {
    let Some(u) = lock(&app.state::<Files>().uploads).remove(&id) else {
        return unqueue_plugin_upload(app, id);
    };
    aborted(app, id, &tr!("Przerwano"));
    pump_plugin_uploads(app);
    crate::plugins::upload_event(
        app,
        &u.plugin,
        "file-upload-cancel",
        serde_json::json!({ "upload": id }),
    );
    true
}

/// Transfer przerwany przez użytkownika: stan, usunięcie pliku tymczasowego, odświeżenie okien.
fn aborted(app: &AppHandle, id: u64, reason: &str) {
    let t = app.state::<Files>().update(id, |t| {
        t.state = TransferState::Aborted;
        t.error = reason.to_owned();
    });
    if let Some(t) = t {
        cleanup(&t);
    }
    changed(app);
}

// ---------------------------------------------------------------- komendy: pobieranie i lista

/// Pobiera plik z odnośnika w rozmowie do folderu odebranych.
#[tauri::command]
pub fn file_download(app: AppHandle, account: u32, jid: String, url: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    crate::net::account_id(&state, account)?;
    let jid = crate::net::peer_jid(&jid)?;
    let parsed = http::Url::parse(&match http::secret_link(&url) {
        Some(link) => link?.0,
        None => url.clone(),
    })?;
    let dir = incoming_dir(&app)?;
    let name = media::safe_file_name(&parsed.file_name());
    let dest = media::free_path(&dir, &name);
    let files = app.state::<Files>();
    let id = files.next_id();
    files.push(Transfer {
        id,
        incoming: true,
        account,
        jid,
        sender: None,
        place: None,
        name: dest
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or(name),
        size: 0,
        done: 0,
        state: TransferState::Active,
        error: String::new(),
        path: Some(dest.to_string_lossy().into_owned()),
        url: Some(url.clone()),
        started: now(),
        speed: 0,
        retry: false,
        offer: false,
        delivery: None,
        clock: Some(Instant::now()),
        temp: false,
        via: None,
        secret: false,
    });
    let cancel = lock(&files.cancels).entry(id).or_default().clone();
    changed(&app);
    crate::addons::play(&app, "transfer");
    let opts = options(&app, account);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let progress = |n: u64| progress(&app, id, n);
        let res = download_link(&url, &dest, &opts, &cancel, &progress).await;
        let files = app.state::<Files>();
        lock(&files.cancels).remove(&id);
        match res {
            Ok(size) => {
                // Android: plik z katalogu programu do systemowych Pobranych (tam go widać i otworzy go
                // inny program); nieudane przeniesienie zostawia plik w programie.
                let name = lock(&files.transfers)
                    .iter()
                    .find(|t| t.id == id)
                    .map(|t| t.name.clone())
                    .unwrap_or_default();
                let path = dest.to_string_lossy().into_owned();
                let handle = app.clone();
                let published = tauri::async_runtime::spawn_blocking(move || {
                    crate::platform::publish_download(&handle, &path, &name)
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                if let Err(e) = &published {
                    eprintln!("Hejka IM: pliku nie przeniesiono do Pobranych: {e}");
                }
                files.update(id, |t| {
                    t.state = TransferState::Finished;
                    t.size = size;
                    t.done = size;
                    if let Ok(Some(uri)) = &published {
                        t.path = Some(uri.clone());
                    }
                });
                crate::addons::play(&app, "transfer_end");
                changed(&app);
                if let Some((peer, file)) = lock(&files.transfers)
                    .iter()
                    .find(|t| t.id == id)
                    .map(|t| (t.jid.clone(), t.name.clone()))
                {
                    app.state::<Net>().model().add_event(
                        AccountId(account),
                        hejka_core::events::EventKind::FileDone,
                        &peer,
                        &tr!("Odebrano plik {file}", file = file),
                        None,
                        now(),
                    );
                    crate::recent::touch(&app);
                }
            }
            Err(e) if cancel.is_cancelled() => {
                files.update(id, |t| {
                    t.state = TransferState::Aborted;
                    t.error = e;
                });
                changed(&app);
            }
            Err(e) => fail(&app, id, &e),
        }
    });
    Ok(())
}

#[tauri::command]
pub fn transfers_list(files: State<'_, Files>) -> Vec<Transfer> {
    lock(&files.transfers).iter().cloned().collect()
}

/// Przerywa trwający transfer albo usuwa zakończony z listy (wzór: „Usuń”).
#[tauri::command]
pub fn transfer_remove(app: AppHandle, id: u64) {
    let files = app.state::<Files>();
    if let Some(c) = lock(&files.cancels).get(&id) {
        c.cancel();
        return;
    }
    if plugin_file_cancel(&app, id) {
        return;
    }
    if plugin_upload_cancel(&app, id) {
        return;
    }
    let mut list = lock(&files.transfers);
    if let Some(i) = list.iter().position(|t| t.id == id && t.state.done())
        && let Some(t) = list.remove(i)
        && t.retry
    {
        cleanup(&t);
    }
    drop(list);
    changed(&app);
}

/// Usuwa z listy zakończone transfery (wzór: „Usuń zakończone”).
#[tauri::command]
pub fn transfers_clear_done(app: AppHandle) {
    lock(&app.state::<Files>().transfers).retain(|t| {
        if t.state.done() && t.retry {
            cleanup(t);
        }
        !t.state.done()
    });
    changed(&app);
}

/// Odebrany plik: ścieżka na dysku albo (Android) adres `content://` pliku w Pobranych, i jego nazwa.
fn finished_target(files: &Files, id: u64) -> Result<(String, String), String> {
    let list = lock(&files.transfers);
    let t = list
        .iter()
        .find(|t| t.id == id)
        .ok_or_else(|| tr!("Nie ma takiego transferu"))?;
    if !(t.incoming && t.state == TransferState::Finished) {
        return Err(tr!("Plik nie jest jeszcze odebrany"));
    }
    let target = t.path.clone().unwrap_or_default();
    if !target.starts_with("content://") && !Path::new(&target).is_file() {
        return Err(tr!(
            "Plik nie istnieje. Prawdopodobnie został już usunięty."
        ));
    }
    Ok((target, t.name.clone()))
}

/// Otwiera odebrany plik programem systemu (wzór: „Uruchom”).
#[tauri::command]
pub fn transfer_open(app: AppHandle, id: u64) -> Result<(), String> {
    let (target, name) = finished_target(&app.state::<Files>(), id)?;
    #[cfg(target_os = "android")]
    {
        crate::platform::open_received(&app, &target, &name)
            .map_err(|e| tr!("Nie można otworzyć pliku: {error}", error = e))
    }
    #[cfg(not(target_os = "android"))]
    {
        use tauri_plugin_opener::OpenerExt;
        let _ = name;
        app.opener()
            .open_path(target, None::<&str>)
            .map_err(|e| tr!("Nie można otworzyć pliku: {error}", error = e))
    }
}

/// Pokazuje odebrany plik w folderze (wzór: „Otwórz lokalizację pliku”).
#[tauri::command]
pub fn transfer_reveal(app: AppHandle, id: u64) -> Result<(), String> {
    let (target, _) = finished_target(&app.state::<Files>(), id)?;
    reveal(&app, Path::new(&target))
}

#[cfg(desktop)]
fn reveal(app: &AppHandle, p: &Path) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .reveal_item_in_dir(p)
        .map_err(|e| tr!("Nie można otworzyć folderu: {error}", error = e))
}

/// Android: pliku w folderze pokazać się nie da – systemowe Pobrane, gdzie leżą odebrane pliki.
#[cfg(mobile)]
fn reveal(app: &AppHandle, _p: &Path) -> Result<(), String> {
    open_incoming(app)
}

/// Otwiera folder odebranych (wzór: „Folder odebranych”).
#[tauri::command]
pub fn incoming_folder_open(app: AppHandle) -> Result<(), String> {
    open_incoming(&app)
}

#[cfg(desktop)]
fn open_incoming(app: &AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = incoming_dir(app)?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| tr!("Nie można otworzyć folderu: {error}", error = e))
}

#[cfg(mobile)]
fn open_incoming(app: &AppHandle) -> Result<(), String> {
    crate::platform::open_downloads(app)
        .map_err(|e| tr!("Nie można otworzyć Pobranych: {error}", error = e))
}

/// Okno „Transfery plików” (wzór `frmTransfers`, 434×563, najmniej 450×200).
#[tauri::command]
pub async fn open_transfers(app: AppHandle) -> Result<(), String> {
    let win = crate::platform::Win {
        label: "transfers",
        title: &tr!("Transfery plików"),
        url: "transfers.html".into(),
        size: (450.0, 563.0),
        min_size: (450.0, 200.0),
    };
    crate::platform::open(&app, win, true).map(|_| ())
}

/// Czy są trwające transfery (pytanie przy wyjściu – wzór `ExitWithTransfers`).
pub fn active_transfers(app: &AppHandle) -> usize {
    lock(&app.state::<Files>().transfers)
        .iter()
        .filter(|t| !t.state.done())
        .count()
}

/// Liczba trwających transferów (pytanie przy zamykaniu programu).
#[tauri::command]
pub fn transfers_active(app: AppHandle) -> usize {
    active_transfers(&app)
}

/// Przerywa wszystkie transfery (wyjście z programu).
pub fn cancel_all(app: &AppHandle) {
    for c in lock(&app.state::<Files>().cancels).values() {
        c.cancel();
    }
}

// ---------------------------------------------------------------- obrazki z wiadomości sieci wtyczek

/// Zapisuje obrazek z wiadomości sieci wtyczki (API 3, `images`; sprawdzony w `hejka-wasm`) w katalogu
/// danych programu pod nazwą `<SHA-1>.<rozszerzenie>` – ten sam obrazek drugi raz nie zajmuje miejsca.
/// Katalog danych, nie folder odebranych: obrazki przychodzą bez pytania, jak awatary.
pub fn save_chat_image(app: &AppHandle, name: &str, data: &[u8]) -> Result<(), String> {
    if !media::is_chat_image_name(name)
        || data.len() > media::MAX_CHAT_IMAGE
        || media::sniff(data).is_none_or(|k| !name.ends_with(&format!(".{}", k.ext())))
    {
        return Err(tr!("zły obrazek"));
    }
    let dir = app.state::<AppState>().data_path(media::CHAT_IMAGES_DIR);
    std::fs::create_dir_all(&dir).map_err(|e| tr!("Błąd zapisu obrazka: {error}", error = e))?;
    let path = dir.join(name);
    if path.is_file() {
        return Ok(());
    }
    hejka_core::store::write_atomic(&path, data)
        .map_err(|e| tr!("Błąd zapisu obrazka: {error}", error = e))
}

/// Obrazek z wiadomości sieci wtyczki dla okna rozmowy (`data:`); nazwa – tylko nadana przez rdzeń.
/// Odczyt poza wątkiem głównym (galeria woła po kilkadziesiąt obrazków naraz).
#[tauri::command]
pub async fn chat_image(app: AppHandle, name: String) -> Result<String, String> {
    blocking(move || {
        let (kind, data) = read_chat_image(&app, &name)?;
        Ok(data_url(kind, &data))
    })
    .await
}

/// Bajty obrazka z pamięci obrazków programu (`{image:}`) i jego rodzaj.
fn read_chat_image(app: &AppHandle, name: &str) -> Result<(media::ImageKind, Vec<u8>), String> {
    if !media::is_chat_image_name(name) {
        return Err(tr!("Nieprawidłowa nazwa obrazka"));
    }
    let path = app
        .state::<AppState>()
        .data_path(media::CHAT_IMAGES_DIR)
        .join(name);
    let data = std::fs::read(&path).map_err(|_| tr!("Obrazka nie ma w pamięci programu"))?;
    let kind = media::sniff(&data)
        .filter(|_| data.len() <= media::MAX_CHAT_IMAGE)
        .ok_or_else(|| tr!("To nie jest obrazek"))?;
    Ok((kind, data))
}

/// Praca na plikach i obrazkach w wątku puli (nie w wątku głównym okna).
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

/// Obrazek czekający na wysłanie do sieci wtyczki (plik tymczasowy usunięty): dane w limicie sieci
/// `max` (większy obrazek program zmniejsza – [`hejka_core::shrink`]), nazwa dla sieci (po zmianie na
/// JPEG – z rozszerzeniem `.jpg`) i nazwa kopii w pamięci obrazków (`<SHA-1>.<ext>`).
fn plugin_image_data(staged: &Staged, max: usize) -> Result<PluginImage, String> {
    let data = std::fs::read(&staged.path).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&staged.path);
    let before = media::sniff(data.as_deref().unwrap_or_default());
    let (data, kind) = hejka_core::shrink::fit_image(data?, max.min(media::MAX_CHAT_IMAGE))?;
    let file = if before == Some(kind) {
        staged.name.clone()
    } else {
        with_ext(&staged.name, kind.ext())
    };
    let name = format!("{}.{}", hejka_xmpp::sha1_hex(&data), kind.ext());
    Ok(PluginImage { data, file, name })
}

/// Obrazek gotowy do wysłania do sieci wtyczki ([`plugin_image_data`]).
struct PluginImage {
    data: Vec<u8>,
    /// Nazwa pliku dla sieci.
    file: String,
    /// Nazwa kopii w pamięci obrazków.
    name: String,
}

/// Nazwa pliku z innym rozszerzeniem (`zdjęcie.png` → `zdjęcie.jpg`; bez rozszerzenia – dopisane).
fn with_ext(name: &str, ext: &str) -> String {
    let stem = match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    };
    let stem = if stem.is_empty() { "obrazek" } else { stem };
    format!("{stem}.{ext}")
}

pub(crate) fn b64(data: &[u8]) -> String {
    base64::Engine::encode(&base64::engine::general_purpose::STANDARD, data)
}

/// Obrazek z okna rozmowy do kontaktu sieci wtyczki (forma „Obrazek”): zdarzenie `send-image` do
/// wtyczki, kopia w pamięci obrazków i wiersz rozmowy ze znacznikiem obrazka.
fn send_plugin_image(
    app: &AppHandle,
    account: u32,
    jid: &str,
    staged: &Staged,
) -> Result<(), String> {
    let img = plugin_image_data(staged, plugin_send_limits(app, account).0)?;
    save_chat_image(app, &img.name, &img.data)?;
    let data = serde_json::json!({ "to": jid, "name": img.file, "data": b64(&img.data) });
    plugin_image_line(app, account, jid, "send-image", data, &[img.name])
}

/// Zdarzenie obrazków do wtyczki i wiersz rozmowy z ich znacznikami (jeden po drugim).
fn plugin_image_line(
    app: &AppHandle,
    account: u32,
    jid: &str,
    event: &str,
    data: serde_json::Value,
    names: &[String],
) -> Result<(), String> {
    let net = app.state::<Net>();
    let id = AccountId(account);
    net.send(
        id,
        Command::Plugin {
            name: event.into(),
            data,
        },
    )?;
    let body = names
        .iter()
        .map(|n| format!("{{image:{n}}}"))
        .collect::<Vec<_>>()
        .join("\n");
    let (line, _) = net
        .model()
        .push_line(id, jid, false, body, String::new(), now());
    crate::net::archive_outgoing(app, id, jid, &line);
    let _ = app.emit(
        "chat-line",
        serde_json::json!({ "account": account, "jid": jid, "line": line }),
    );
    crate::addons::play(app, "message_out");
    Ok(())
}

/// Kilka obrazków naraz do kontaktu albo konferencji sieci wtyczki z funkcją `image-album`
/// (od 0.9.10, okno „Forma doręczenia”, forma „Obrazek”): jedno zdarzenie `send-images`
/// (2 do [`hejka_wasm::session::MAX_ALBUM`] obrazków), kopie w pamięci obrazków i jeden wiersz
/// rozmowy ze znacznikami wszystkich obrazków.
#[tauri::command(async)]
pub fn file_send_images(
    app: AppHandle,
    account: u32,
    jid: String,
    ids: Vec<u64>,
) -> Result<(), String> {
    let jid = crate::net::peer_jid(&jid)?;
    if !album_ids_ok(&ids) {
        return Err(tr!(
            "Od 2 do {max} obrazków w jednej wiadomości",
            max = hejka_wasm::session::MAX_ALBUM
        ));
    }
    let files = app.state::<Files>();
    let list: Vec<Staged> = {
        let mut staged = lock(&files.staged);
        ids.iter().filter_map(|i| staged.remove(i)).collect()
    };
    let album = crate::protocols::features_of(&app, account)
        .is_some_and(|f| f.iter().any(|x| x == "images") && f.iter().any(|x| x == "image-album"));
    if !album || list.len() != ids.len() {
        for s in &list {
            let _ = std::fs::remove_file(&s.path);
        }
        return Err(if album {
            tr!("Nie ma takiego pliku")
        } else {
            tr!("Ta sieć nie przyjmuje kilku obrazków w jednej wiadomości.")
        });
    }
    // Każdy obrazek w limicie sieci (większy – zmniejszony); łączny rozmiar – po zmniejszeniu.
    let max = plugin_send_limits(&app, account).0;
    let mut images = Vec::with_capacity(list.len());
    let mut names = Vec::with_capacity(list.len());
    let mut err = None;
    for s in &list {
        match plugin_image_data(s, max) {
            Ok(img) => {
                images.push((img.file, img.data));
                names.push(img.name);
            }
            Err(e) => err = err.or(Some(format!("{}: {e}", s.name))),
        }
    }
    if let Some(e) = err {
        return Err(e);
    }
    if images.iter().map(|(_, d)| d.len()).sum::<usize>() > hejka_wasm::session::MAX_ALBUM_BYTES {
        return Err(tr!(
            "Obrazki jednej wiadomości razem do {max} MiB",
            max = hejka_wasm::session::MAX_ALBUM_BYTES / (1024 * 1024)
        ));
    }
    for ((_, data), name) in images.iter().zip(&names) {
        save_chat_image(&app, name, data)?;
    }
    let images: Vec<serde_json::Value> = images
        .iter()
        .map(|(n, d)| serde_json::json!({ "name": n, "data": b64(d) }))
        .collect();
    let data = serde_json::json!({ "to": jid, "images": images });
    plugin_image_line(&app, account, &jid, "send-images", data, &names)
}

/// Liczba obrazków jednej wiadomości (2 do `MAX_ALBUM`), bez powtórzeń.
fn album_ids_ok(ids: &[u64]) -> bool {
    let mut seen = std::collections::HashSet::new();
    (2..=hejka_wasm::session::MAX_ALBUM).contains(&ids.len()) && ids.iter().all(|i| seen.insert(*i))
}

// ---------------------------------------------------------------- pliki sieci wtyczek (API 3, `files`)

/// Numer wysyłki z programu w sesji wtyczki (od `FILE_OUT_BASE` – wtyczka numeruje niżej).
fn plugin_out_id(id: u64) -> u32 {
    hejka_wasm::session::FILE_OUT_BASE | (id as u32 & 0x7fff_ffff)
}

/// Postęp transferu sieci wtyczki; okna dostają zdarzenie co 1 MiB (porcje mają do 64 KiB).
fn plugin_progress(app: &AppHandle, id: u64, done: u64) {
    app.state::<Files>().update(id, |t| {
        t.done = done;
        if let Some(c) = t.clock {
            let secs = c.elapsed().as_secs_f64();
            if secs > 0.2 {
                t.speed = (done as f64 / secs) as u64;
            }
        }
    });
    progress_changed(app);
}

/// Transfer sieci wtyczki: numer na liście i plik na dysku.
fn plugin_transfer(app: &AppHandle, account: u32, transfer: u32) -> Result<(u64, PathBuf), String> {
    let files = app.state::<Files>();
    let id = *lock(&files.plugin)
        .get(&(account, transfer))
        .ok_or_else(|| tr!("nie ma takiego transferu"))?;
    let path = lock(&files.transfers)
        .iter()
        .find(|t| t.id == id)
        .and_then(|t| t.path.clone())
        .ok_or_else(|| tr!("nie ma takiego transferu"))?;
    Ok((id, PathBuf::from(path)))
}

/// Plik od kontaktu sieci wtyczki (sprawdzony w `hejka-wasm`): pozycja „Negocjacja” na liście
/// transferów i pytanie w oknie głównym (wzór `frmTransferAuth`); odpowiedź – `plugin_file_answer`.
/// `room` – konferencja, w której plik wysłano, i pseudonim nadawcy (od 0.9.34).
pub fn plugin_file_offer(
    app: &AppHandle,
    account: u32,
    transfer: u32,
    from: &str,
    room: Option<(&str, &str)>,
    name: &str,
    size: u64,
) -> Result<(), String> {
    let from = room.map_or((from, None), |(room, nick)| (room, Some(nick)));
    file_offer(app, account, transfer, from, name, size, true).map(|_| ())
}

/// Obrazek albo nagranie (wiadomość głosowa) od kontaktu z autoryzacją (widzimy jego stan) –
/// przyjmowane bez pytania, gdy włączone `transfers.auto_accept_media`.
fn auto_accept(app: &AppHandle, account: u32, from: &str, name: &str, size: u64) -> bool {
    if !app
        .state::<AppState>()
        .settings()
        .transfers
        .auto_accept_media
        || !media::offer_is_chat_media(name, size)
    {
        return false;
    }
    let bare = from.split('/').next().unwrap_or(from);
    app.state::<Net>()
        .model()
        .roster
        .get(AccountId(account), bare)
        .is_some_and(|c| {
            matches!(
                c.subscription,
                hejka_core::contact::Subscription::To | hejka_core::contact::Subscription::Both
            )
        })
}

/// Propozycja pliku na liście transferów; `from` – adres rozmowy i nadawca w konferencji; `ask` – okno główne pyta o przyjęcie (inaczej przyjmuje
/// wołający). Zwraca numer transferu.
fn file_offer(
    app: &AppHandle,
    account: u32,
    transfer: u32,
    (from, sender): (&str, Option<&str>),
    name: &str,
    size: u64,
    ask: bool,
) -> Result<u64, String> {
    let place = sender.map(|_| {
        let nets = crate::net::account_nets(app);
        let net = app.state::<Net>();
        let m = net.model();
        crate::net::room_list_name(&m, AccountId(account), from, nets.get(&account))
    });
    let files = app.state::<Files>();
    let id = files.next_id();
    let path = temp_dir(app)?.join(format!("odbior-{id}"));
    std::fs::File::create(&path).map_err(|e| tr!("Błąd zapisu: {error}", error = e))?;
    files.push(Transfer {
        id,
        incoming: true,
        account,
        jid: from.to_owned(),
        sender: sender.map(str::to_owned),
        place,
        name: media::safe_file_name(name),
        size,
        done: 0,
        state: TransferState::Negotiation,
        error: String::new(),
        path: Some(path.to_string_lossy().into_owned()),
        url: None,
        started: now(),
        speed: 0,
        retry: false,
        offer: true,
        delivery: None,
        clock: None,
        temp: true,
        via: None,
        secret: false,
    });
    lock(&files.plugin).insert((account, transfer), id);
    if !ask {
        return Ok(id);
    }
    changed(app);
    let muted = {
        let net = app.state::<Net>();
        let m = net.model();
        m.muted(AccountId(account), from, now())
    };
    if !muted {
        crate::addons::play(app, "transfer");
    }
    // Komputer: osobne okienko przyjęcia plików (`prompts.rs`); telefon – pytanie w oknie głównym.
    if crate::prompts::separate() {
        crate::prompts::show(app, crate::prompts::OFFERS);
        return Ok(id);
    }
    let _ = app.emit_to(
        "main",
        "plugin-file-offer",
        serde_json::json!({ "id": id, "account": account, "jid": from, "name": media::safe_file_name(name), "size": size }),
    );
    Ok(id)
}

/// Porcja przyjmowanego pliku – dopisana do pliku tymczasowego.
pub fn plugin_file_data(
    app: &AppHandle,
    account: u32,
    transfer: u32,
    data: &[u8],
) -> Result<(), String> {
    use std::io::Write;
    let (id, path) = plugin_transfer(app, account, transfer)?;
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .map_err(|e| tr!("Błąd zapisu: {error}", error = e))?;
    f.write_all(data)
        .map_err(|e| tr!("Błąd zapisu: {error}", error = e))?;
    let done = f.metadata().map(|m| m.len()).unwrap_or(0);
    plugin_progress(app, id, done);
    Ok(())
}

/// Porcja wysyłanego pliku dla wtyczki (od bajtu `offset`, do `max`).
pub fn plugin_file_read(
    app: &AppHandle,
    account: u32,
    transfer: u32,
    offset: u64,
    max: usize,
) -> Result<Vec<u8>, String> {
    use std::io::{Read, Seek, SeekFrom};
    let (id, path) = plugin_transfer(app, account, transfer)?;
    let mut f = std::fs::File::open(&path).map_err(|e| tr!("Błąd odczytu: {error}", error = e))?;
    f.seek(SeekFrom::Start(offset))
        .map_err(|e| tr!("Błąd odczytu: {error}", error = e))?;
    let mut buf = Vec::with_capacity(max);
    f.take(max as u64)
        .read_to_end(&mut buf)
        .map_err(|e| tr!("Błąd odczytu: {error}", error = e))?;
    let app_files = app.state::<Files>();
    app_files.update(id, |t| {
        if t.state == TransferState::Negotiation {
            t.state = TransferState::Active;
            t.clock = Some(Instant::now());
        }
    });
    plugin_progress(app, id, offset + buf.len() as u64);
    Ok(buf)
}

/// Koniec transferu sieci wtyczki. Odebrany plik – do folderu odebranych (wolna nazwa; na
/// telefonie – do systemowych Pobranych), zdarzenie „Odebrano plik” w powiadomieniach.
pub fn plugin_file_end(app: &AppHandle, account: u32, transfer: u32, result: Result<(), String>) {
    let files = app.state::<Files>();
    let Some(id) = lock(&files.plugin).remove(&(account, transfer)) else {
        return;
    };
    let Some(t) = lock(&files.transfers).iter().find(|t| t.id == id).cloned() else {
        return;
    };
    match result {
        Err(e) => {
            let aborted = matches!(e.as_str(), "odrzucony" | "przerwany");
            files.update(id, |t| {
                t.offer = false;
                t.state = if aborted {
                    TransferState::Aborted
                } else {
                    TransferState::Failure
                };
                t.error = match e.as_str() {
                    "odrzucony" => tr!("odrzucony"),
                    "przerwany" => tr!("przerwany"),
                    _ => e.clone(),
                };
            });
            cleanup(&t);
            if !aborted {
                let _ = app.emit("notice", format!("{}: {e}", t.name));
            }
            changed(app);
        }
        Ok(()) if !t.incoming => {
            files.update(id, |t| {
                t.state = TransferState::Finished;
                t.done = t.size;
            });
            // Wysłany obrazek albo nagranie – w oknie nadawcy też obrazek albo odtwarzacz (przed
            // `cleanup`, który usuwa plik czekający na wysłanie).
            let sent = t
                .path
                .as_deref()
                .and_then(|p| keep_chat_media(app, Path::new(p), &t.name));
            cleanup(&t);
            if let Some(file) = sent {
                media_line(app, account, &t.jid, &file, false);
            }
            crate::addons::play(app, "transfer_end");
            changed(app);
        }
        Ok(()) => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let handle = app.clone();
                let (temp, wanted) = (
                    PathBuf::from(t.path.clone().unwrap_or_default()),
                    t.name.clone(),
                );
                let moved = tauri::async_runtime::spawn_blocking(move || {
                    let dir = incoming_dir(&handle)?;
                    let dest = media::free_path(&dir, &wanted);
                    std::fs::File::open(&temp)
                        .and_then(|f| f.sync_all())
                        .map_err(|e| tr!("Błąd zapisu: {error}", error = e))?;
                    // Folder odebranych bywa na innym systemie plików niż katalog danych.
                    if std::fs::rename(&temp, &dest).is_err() {
                        std::fs::copy(&temp, &dest)
                            .map_err(|e| tr!("Błąd zapisu: {error}", error = e))?;
                        let _ = std::fs::remove_file(&temp);
                    }
                    let name = dest
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let path = dest.to_string_lossy().into_owned();
                    // Przed publikacją: na telefonie plik przechodzi wtedy do systemowych Pobranych.
                    let media = keep_chat_media(&handle, &dest, &name);
                    let published = crate::platform::publish_download(&handle, &path, &name);
                    Ok::<_, String>((name, path, published, media))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                let files = app.state::<Files>();
                match moved {
                    Ok((name, path, published, media)) => {
                        files.update(id, |x| {
                            x.state = TransferState::Finished;
                            x.done = x.size;
                            x.name = name.clone();
                            x.temp = false;
                            x.path = Some(match &published {
                                Ok(Some(uri)) => uri.clone(),
                                _ => path,
                            });
                        });
                        crate::addons::play(&app, "transfer_end");
                        app.state::<Net>().model().add_event(
                            AccountId(account),
                            hejka_core::events::EventKind::FileDone,
                            &t.jid,
                            &tr!("Odebrano plik {name}", name = name),
                            None,
                            now(),
                        );
                        crate::recent::touch(&app);
                        if let Some(file) = media {
                            match &t.sender {
                                Some(nick) => room_media_line(&app, account, &t.jid, nick, &file),
                                None => media_line(&app, account, &t.jid, &file, true),
                            }
                        }
                    }
                    Err(e) => {
                        files.update(id, |x| {
                            x.state = TransferState::Failure;
                            x.error = e.clone();
                        });
                        cleanup(&t);
                        let _ = app.emit("notice", format!("{}: {e}", t.name));
                    }
                }
                changed(&app);
            });
        }
    }
}

/// Odebrany obrazek albo nagranie (rozpoznane po zawartości, w limicie): kopia w katalogu danych pod
/// nazwą `<SHA-1>.<rozszerzenie>` do pokazania w rozmowie. Inny plik albo błąd – `None` (plik i tak
/// leży w folderze odebranych).
fn keep_chat_media(app: &AppHandle, path: &Path, name: &str) -> Option<String> {
    let len = std::fs::metadata(path).ok()?.len();
    if len == 0 || len > media::MAX_CHAT_MEDIA as u64 {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    match store_chat_media(app, name, &data) {
        Ok(file) => file,
        Err(e) => {
            let _ = app.emit(
                "notice",
                tr!(
                    "Nie zapisano kopii {name} dla rozmowy: {error}",
                    name = name,
                    error = e
                ),
            );
            None
        }
    }
}

/// Kopia obrazka albo nagrania w [`media::CHAT_MEDIA_DIR`]; inny plik – `Ok(None)`.
fn store_chat_media(app: &AppHandle, name: &str, data: &[u8]) -> Result<Option<String>, String> {
    let Some(kind) = media::sniff_chat_media(data, name) else {
        return Ok(None);
    };
    let file = format!("{}.{}", hejka_xmpp::sha1_hex(data), kind.ext());
    let dir = app.state::<AppState>().data_path(media::CHAT_MEDIA_DIR);
    let dest = dir.join(&file);
    if !dest.is_file() {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        hejka_core::store::write_atomic(&dest, data).map_err(|e| e.to_string())?;
    }
    Ok(Some(file))
}

/// Obrazek albo nagranie z odnośnika w wiadomości sieci wtyczki (API 3, `media`; pobrane przez
/// sesję w `hejka-wasm`): kopia w pamięci programu i wiersz rozmowy z obrazkiem albo odtwarzaczem.
pub fn plugin_chat_media(
    app: &AppHandle,
    account: u32,
    from: &str,
    name: &str,
    data: &[u8],
) -> Result<(), String> {
    let file = store_chat_media(app, name, data)?
        .ok_or_else(|| tr!("to nie jest obrazek ani nagranie"))?;
    media_line(app, account, from, &file, true);
    Ok(())
}

/// Plik odnośnika `media` zapisany wcześniej (`key` – skrót SHA-1 adresu): nazwa kopii. Obok kopii
/// leży `<skrót adresu>.link` z jej nazwą, więc ten sam adres nie pobiera się drugi raz także po
/// ponownym uruchomieniu; samego adresu na dysku nie ma.
pub fn linked_media(app: &AppHandle, key: &str) -> Option<String> {
    linked_in(
        &app.state::<AppState>().data_path(media::CHAT_MEDIA_DIR),
        key,
    )
}

fn linked_in(dir: &Path, key: &str) -> Option<String> {
    if !media::is_hash(key) {
        return None;
    }
    let name = std::fs::read_to_string(dir.join(format!("{key}.link"))).ok()?;
    media::ChatMedia::from_name(&name)?;
    dir.join(&name).is_file().then_some(name)
}

/// Zapis pliku pobranego z odnośnika `media` konferencji albo historii ([`linked_media`]).
pub fn keep_linked_media(
    app: &AppHandle,
    key: &str,
    name: &str,
    data: &[u8],
) -> Result<String, String> {
    let file = store_chat_media(app, name, data)?
        .ok_or_else(|| tr!("to nie jest obrazek ani nagranie"))?;
    if media::is_hash(key) {
        let dir = app.state::<AppState>().data_path(media::CHAT_MEDIA_DIR);
        // Bez tego zapisu plik najwyżej pobierze się drugi raz.
        let _ = hejka_core::store::write_atomic(&dir.join(format!("{key}.link")), file.as_bytes());
    }
    Ok(file)
}

/// Okno rozmowy pokazało wiersz z plikiem, którego program jeszcze nie ma (`mark` – znacznik
/// oczekujący, od 0.9.24): sesja sieci pobiera go i zgłasza `MediaReady`.
#[tauri::command]
pub fn chat_media_load(
    app: AppHandle,
    account: u32,
    jid: String,
    mark: String,
) -> Result<(), String> {
    if !matches!(
        media::MediaMark::parse(&mark),
        Some(media::MediaMark::Wait { .. })
    ) || !hejka_core::recent::valid_peer(&jid)
    {
        return Err(tr!("Nieprawidłowa nazwa pliku"));
    }
    app.state::<Net>().send(
        AccountId(account),
        Command::Plugin {
            name: "media-load".into(),
            data: serde_json::json!({ "jid": jid, "mark": mark }),
        },
    )
}

/// Wiersz rozmowy z odebranym obrazkiem albo nagraniem (znacznik `{media:<plik>}`; okno pokazuje
/// obrazek albo odtwarzacz – komenda `chat_media`).
fn media_line(app: &AppHandle, account: u32, jid: &str, file: &str, incoming: bool) {
    let id = AccountId(account);
    let (line, _) = app.state::<Net>().model().push_line(
        id,
        jid,
        incoming,
        format!("{{media:{file}}}"),
        String::new(),
        now(),
    );
    crate::net::archive_outgoing(app, id, jid, &line);
    let _ = app.emit(
        "chat-line",
        serde_json::json!({ "account": account, "jid": jid, "line": line }),
    );
}

/// Jak [`media_line`] dla pliku od uczestnika `nick` konferencji `room`.
fn room_media_line(app: &AppHandle, account: u32, room: &str, nick: &str, file: &str) {
    let id = AccountId(account);
    let body = format!("{{media:{file}}}");
    let line = app
        .state::<Net>()
        .model()
        .room_file(id, room, nick, body, now());
    crate::net::archive_line(app, id, room, hejka_core::archive::Kind::Room, &line);
    crate::recent::touch(app);
    if line.id != 0 {
        let _ = app.emit(
            "chat-line",
            serde_json::json!({ "account": account, "jid": room, "line": line }),
        );
    }
}

/// Odebrany obrazek albo nagranie dla okna rozmowy (`data:`); nazwa – tylko nadana przez rdzeń.
/// Odczyt poza wątkiem głównym.
#[tauri::command]
pub async fn chat_media(app: AppHandle, name: String) -> Result<String, String> {
    blocking(move || {
        let (kind, data) = read_chat_media(&app, &name)?;
        Ok(format!(
            "data:{};base64,{}",
            kind.mime(),
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &data)
        ))
    })
    .await
}

/// Bajty odebranego obrazka albo nagrania z pamięci programu (`{media:}`) i jego rodzaj.
fn read_chat_media(app: &AppHandle, name: &str) -> Result<(media::ChatMedia, Vec<u8>), String> {
    let kind = media::ChatMedia::from_name(name).ok_or_else(|| tr!("Nieprawidłowa nazwa pliku"))?;
    let path = app
        .state::<AppState>()
        .data_path(media::CHAT_MEDIA_DIR)
        .join(name);
    let data = std::fs::read(&path).map_err(|_| tr!("Pliku nie ma w pamięci programu"))?;
    let ok = match media::sniff_chat_media(&data, name) {
        // Przed 0.9.34 film WebM dostawał nazwę nagrania – kopia dalej się odtwarza.
        Some(found) => {
            found.ext() == kind.ext()
                || matches!(
                    (&found, &kind),
                    (
                        media::ChatMedia::Video(media::VideoKind::Webm),
                        media::ChatMedia::Audio(media::AudioKind::Webm)
                    )
                )
        }
        None => false,
    };
    if !ok {
        return Err(tr!("Uszkodzony plik"));
    }
    Ok((kind, data))
}

/// Źródło miniatury galerii: `media` – `{media:}`, `image` – `{image:}`, `url` – odnośnik do obrazka.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ThumbSource {
    Media,
    Image,
    Url,
}

impl ThumbSource {
    fn parse(kind: &str) -> Result<Self, String> {
        match kind {
            "media" => Ok(Self::Media),
            "image" => Ok(Self::Image),
            "url" => Ok(Self::Url),
            _ => Err(tr!("Nieznane źródło miniatury")),
        }
    }
}

/// Dłuższy bok miniatury w pasku galerii (z zapasem na ekrany o wysokiej gęstości).
const THUMB_EDGE: u32 = 160;
/// Miniatury trzymane w pamięci (każda kilka KiB).
const MAX_THUMBS: usize = 256;
/// Miniatury liczone naraz (reszta czeka) – kilkadziesiąt dużych zdjęć nie zajmuje całej pamięci.
static THUMB_QUEUE: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

/// Miniatura obrazka do paska galerii (`data:` JPEG o dłuższym boku [`THUMB_EDGE`]): pełny obrazek nie
/// trafia do okna, dekodowanie i zmniejszanie poza wątkiem głównym, najwyżej dwie naraz.
#[tauri::command]
pub async fn image_thumb(
    app: AppHandle,
    kind: String,
    name: String,
    account: Option<u32>,
) -> Result<String, String> {
    let source = ThumbSource::parse(&kind)?;
    if name.is_empty() || name.len() > 4096 {
        return Err(tr!("Nieprawidłowa nazwa obrazka"));
    }
    let key = format!("{kind}:{name}");
    if let Some((_, d)) = lock(&app.state::<Files>().thumbs)
        .iter()
        .find(|(k, _)| *k == key)
    {
        return Ok(d.clone());
    }
    let _turn = THUMB_QUEUE.acquire().await.map_err(|e| e.to_string())?;
    let data = match source {
        ThumbSource::Url => {
            let account = account.ok_or_else(|| tr!("Brak konta"))?;
            let opts = options(&app, account);
            http::fetch(&name, MAX_PREVIEW, &opts).await?.0
        }
        _ => Vec::new(),
    };
    let handle = app.clone();
    let d = blocking(move || {
        let data = match source {
            ThumbSource::Media => match read_chat_media(&handle, &name)? {
                (media::ChatMedia::Image(_), data) => data,
                _ => return Err(tr!("To nie jest obrazek")),
            },
            ThumbSource::Image => read_chat_image(&handle, &name)?.1,
            ThumbSource::Url => data,
        };
        let jpeg = hejka_core::shrink::thumbnail(&data, THUMB_EDGE)?;
        Ok(data_url(media::ImageKind::Jpeg, &jpeg))
    })
    .await?;
    let files = app.state::<Files>();
    let mut t = lock(&files.thumbs);
    if t.len() >= MAX_THUMBS {
        t.pop_front();
    }
    t.push_back((key, d.clone()));
    Ok(d)
}

/// Katalog kopii i nazwa w folderze odebranych dla obrazka albo nagrania z pamięci programu
/// (`{image:…}` – obrazki wiadomości, `{media:…}` – odebrane pliki); nazwa spoza rdzenia – `None`.
fn stored_chat_file(name: &str, in_media: bool) -> Option<(&'static str, String)> {
    let (hash, ext) = name.split_once('.')?;
    let (dir, prefix) = if in_media {
        let prefix = match media::ChatMedia::from_name(name)? {
            media::ChatMedia::Image(_) => "obrazek",
            media::ChatMedia::Audio(_) => "nagranie",
            media::ChatMedia::Video(_) => "film",
        };
        (media::CHAT_MEDIA_DIR, prefix)
    } else {
        if !media::is_chat_image_name(name) {
            return None;
        }
        (media::CHAT_IMAGES_DIR, "obrazek")
    };
    // Kopia filmu WebM ma rozszerzenie `mkv` (`webm` to nagranie) – na dysku użytkownika właściwe.
    let ext = if ext == "mkv" { "webm" } else { ext };
    Some((dir, format!("{prefix}-{}.{ext}", &hash[..8])))
}

/// Obrazek albo nagranie z pamięci programu do folderu odebranych (przycisk ⤓ przy obrazku w rozmowie);
/// zwraca nazwę zapisanego pliku. Telefon: dalej do systemowych Pobranych.
#[tauri::command]
pub async fn chat_file_save(app: AppHandle, name: String, media: bool) -> Result<String, String> {
    let (dir, file) =
        stored_chat_file(&name, media).ok_or_else(|| tr!("Nieprawidłowa nazwa pliku"))?;
    let src = app.state::<AppState>().data_path(dir).join(&name);
    let data = std::fs::read(&src).map_err(|_| tr!("Pliku nie ma w pamięci programu"))?;
    let dest = hejka_core::media::free_path(&incoming_dir(&app)?, &file);
    hejka_core::store::write_atomic(&dest, &data)
        .map_err(|e| tr!("Błąd zapisu: {error}", error = e))?;
    let saved = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or(file);
    let path = dest.to_string_lossy().into_owned();
    let (handle, shown) = (app.clone(), saved.clone());
    tauri::async_runtime::spawn_blocking(move || {
        crate::platform::publish_download(&handle, &path, &shown)
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(saved)
}

/// Najwięcej plików w jednej odpowiedzi zbiorczej (tyle, ile mieści lista transferów).
const MAX_ANSWER_IDS: usize = MAX_TRANSFERS;

/// Pliki do odpowiedzi zbiorczej: lista niepusta i nie dłuższa niż `MAX_ANSWER_IDS`; bez powtórzeń
/// i tylko przychodzące propozycje czekające na odpowiedź – już przyjęte, odrzucone, zakończone
/// albo nieznane są pomijane.
fn pending_offers(list: &VecDeque<Transfer>, ids: &[u64]) -> Result<Vec<u64>, String> {
    if ids.is_empty() {
        return Err(tr!("Nie wybrano plików"));
    }
    if ids.len() > MAX_ANSWER_IDS {
        return Err(tr!(
            "Za dużo plików naraz (najwięcej {max})",
            max = MAX_ANSWER_IDS
        ));
    }
    let mut seen = HashSet::new();
    Ok(ids
        .iter()
        .copied()
        .filter(|id| seen.insert(*id))
        .filter(|id| {
            list.iter().any(|t| {
                t.id == *id && t.incoming && t.offer && t.state == TransferState::Negotiation
            })
        })
        .collect())
}

/// Odpowiedź na jedną propozycję pliku; `Ok(false)` – na ten plik już odpowiedziano (np. w innym
/// oknie). Zdarzenie `transfers-changed` wysyła wołający.
fn answer_offer(app: &AppHandle, id: u64, accept: bool) -> Result<bool, String> {
    let files = app.state::<Files>();
    let (account, transfer) = lock(&files.plugin)
        .iter()
        .find(|(_, v)| **v == id)
        .map(|(k, _)| *k)
        .ok_or_else(|| tr!("Nie ma takiego pliku"))?;
    // Odpowiedź „zajmuje” propozycję pod blokadą listy – drugie okno nie odpowie jeszcze raz.
    let mut claimed = false;
    files.update(id, |t| {
        if !t.offer {
            return;
        }
        claimed = true;
        t.offer = false;
        if accept {
            t.state = TransferState::Active;
            t.clock = Some(Instant::now());
        }
    });
    if !claimed {
        return Ok(false);
    }
    // Konto XMPP – bezpośrednie przesyłanie w sesji (Jingle, SI); sieć wtyczki – przez wtyczkę.
    let cmd = if crate::protocols::features_of(app, account).is_none() {
        Command::FileAnswer { transfer, accept }
    } else {
        Command::Plugin {
            name: "file-answer".into(),
            data: serde_json::json!({ "transfer": transfer, "accept": accept }),
        }
    };
    let sent = app.state::<Net>().send(AccountId(account), cmd);
    if sent.is_err() {
        plugin_file_end(
            app,
            account,
            transfer,
            Err(tr!("Brak połączenia z serwerem")),
        );
    }
    sent.map(|()| true)
}

/// Odpowiedź użytkownika na plik od kontaktu (sieć wtyczki albo XMPP – Jingle, SI).
#[tauri::command]
pub fn plugin_file_answer(app: AppHandle, id: u64, accept: bool) -> Result<(), String> {
    let r = answer_offer(&app, id, accept);
    changed(&app);
    r.map(|_| ())
}

/// Zbiorcza odpowiedź na kilka plików naraz (Przyjmij/Odrzuć wszystkie albo zaznaczone – okno
/// główne, okno rozmowy, Transfery plików). Zwraca liczbę plików, na które odpowiedziano; pierwszy
/// błąd (np. konto rozłączone) – po próbie odpowiedzi na wszystkie.
#[tauri::command]
pub fn plugin_file_answer_many(
    app: AppHandle,
    ids: Vec<u64>,
    accept: bool,
) -> Result<usize, String> {
    let ids = {
        let files = app.state::<Files>();
        let list = lock(&files.transfers);
        pending_offers(&list, &ids)?
    };
    let mut answered = 0;
    let mut first_err = None;
    for id in ids {
        match answer_offer(&app, id, accept) {
            Ok(true) => answered += 1,
            Ok(false) => {}
            Err(e) => {
                first_err.get_or_insert(e);
            }
        }
    }
    changed(&app);
    match first_err {
        Some(e) => Err(e),
        None => Ok(answered),
    }
}

/// Przerywa transfer sieci wtyczki (Transfery plików → „Przerwij”); `false` – to nie taki transfer.
fn plugin_file_cancel(app: &AppHandle, id: u64) -> bool {
    let files = app.state::<Files>();
    let Some((account, transfer)) = lock(&files.plugin)
        .iter()
        .find(|(_, v)| **v == id)
        .map(|(k, _)| *k)
    else {
        return false;
    };
    let cmd = if crate::protocols::features_of(app, account).is_none() {
        Command::FileCancel { transfer }
    } else {
        Command::Plugin {
            name: "file-cancel".into(),
            data: serde_json::json!({ "transfer": transfer }),
        }
    };
    let sent = app.state::<Net>().send(AccountId(account), cmd);
    // Konto rozłączone – sesji nie ma, transfer kończymy sami.
    if sent.is_err() {
        plugin_file_end(app, account, transfer, Err("przerwany".into()));
    }
    true
}

/// Plik z okna rozmowy do kontaktu sieci wtyczki: pozycja na liście transferów i `file-send`;
/// porcje pobiera wtyczka (`file-next`).
fn send_plugin_file(
    app: &AppHandle,
    account: u32,
    jid: &str,
    staged: &Staged,
    voice: bool,
) -> Result<(), String> {
    let transfer = plugin_out(app, account, jid, staged);
    let res = app.state::<Net>().send(
        AccountId(account),
        Command::Plugin {
            name: "file-send".into(),
            data: plugin_file_send(transfer, jid, &staged.name, staged.size, voice),
        },
    );
    if let Err(e) = res {
        plugin_file_end(app, account, transfer, Err(e.clone()));
        return Err(e);
    }
    Ok(())
}

/// Wysyłka na liście transferów, której porcje czyta wtyczka sieci konta; numer transferu w sesji.
pub(crate) fn plugin_out(app: &AppHandle, account: u32, jid: &str, staged: &Staged) -> u32 {
    let files = app.state::<Files>();
    let id = staged.id;
    let transfer = plugin_out_id(id);
    files.push(Transfer {
        id,
        incoming: false,
        account,
        jid: jid.to_owned(),
        sender: None,
        place: None,
        name: staged.name.clone(),
        size: staged.size,
        done: 0,
        state: TransferState::Negotiation,
        error: String::new(),
        path: Some(staged.path.to_string_lossy().into_owned()),
        url: None,
        started: now(),
        speed: 0,
        retry: false,
        offer: false,
        delivery: Some(Delivery::File),
        clock: None,
        temp: true,
        via: None,
        secret: false,
    });
    lock(&files.plugin).insert((account, transfer), id);
    changed(app);
    transfer
}

/// Plik wybrany dla wtyczki sieci (`open-file` z `transfer`, od 0.9.26): kopia do wysłania i numer transferu.
pub(crate) fn plugin_picked(
    app: &AppHandle,
    account: u32,
    jid: &str,
    name: &str,
    data: &[u8],
) -> Result<(u32, Staged), String> {
    let staged = stage_bytes(app, name, data)?;
    lock(&app.state::<Files>().staged).remove(&staged.id);
    Ok((plugin_out(app, account, jid, &staged), staged))
}

/// Plik bezpośrednio do rozmówcy XMPP (Jingle przez IBB): pozycja na liście transferów
/// i `FileSend`; porcje sesja pobiera zdarzeniami `FileNext`.
fn send_direct_file(
    app: &AppHandle,
    account: u32,
    jid: &str,
    staged: &Staged,
) -> Result<(), String> {
    let files = app.state::<Files>();
    let id = staged.id;
    let transfer = plugin_out_id(id);
    files.push(Transfer {
        id,
        incoming: false,
        account,
        jid: jid.to_owned(),
        sender: None,
        place: None,
        name: staged.name.clone(),
        size: staged.size,
        done: 0,
        state: TransferState::Negotiation,
        error: String::new(),
        path: Some(staged.path.to_string_lossy().into_owned()),
        url: None,
        started: now(),
        speed: 0,
        retry: false,
        offer: false,
        delivery: Some(Delivery::Direct),
        clock: None,
        temp: true,
        via: None,
        secret: false,
    });
    lock(&files.plugin).insert((account, transfer), id);
    changed(app);
    let res = app.state::<Net>().send(
        AccountId(account),
        Command::FileSend {
            transfer,
            to: jid.to_owned(),
            name: staged.name.clone(),
            size: staged.size,
            media_type: Some(content_type(&staged.name, staged.image).into()),
        },
    );
    if let Err(e) = res {
        plugin_file_end(app, account, transfer, Err(e.clone()));
        return Err(e);
    }
    Ok(())
}

/// Dane `file-send` dla wtyczki; `voice` tylko, gdy to nagranie (starsze wtyczki go nie znają).
fn plugin_file_send(
    transfer: u32,
    jid: &str,
    name: &str,
    size: u64,
    voice: bool,
) -> serde_json::Value {
    let mut d = serde_json::json!({ "transfer": transfer, "to": jid, "name": name, "size": size });
    if voice {
        d["voice"] = serde_json::Value::Bool(true);
    }
    d
}

// ---------------------------------------------------------------- komendy: obrazki i awatary

/// Obrazek z odnośnika w rozmowie (podgląd) jako `data:` – tylko obrazki (po treści), do limitu.
#[tauri::command]
pub async fn image_preview(app: AppHandle, account: u32, url: String) -> Result<String, String> {
    let files = app.state::<Files>();
    if let Some((_, d)) = lock(&files.previews).iter().find(|(u, _)| *u == url) {
        return Ok(d.clone());
    }
    let opts = options(&app, account);
    let data = fetch_link(&url, MAX_PREVIEW, &opts).await?;
    let kind = media::sniff(&data).ok_or_else(|| tr!("To nie jest obrazek"))?;
    let d = data_url(kind, &data);
    let mut p = lock(&files.previews);
    if p.len() >= MAX_PREVIEWS {
        p.pop_front();
    }
    p.push_back((url, d.clone()));
    Ok(d)
}

/// Nagranie z odnośnika w rozmowie (wiadomość głosowa z serwera plików XMPP – np. z innego klienta albo
/// z tego programu) jako `data:` do odtwarzacza z falą: tylko nagranie (po treści i nazwie z adresu), do
/// [`MAX_VOICE_PREVIEW`]; ostatnie podglądy w pamięci (wspólnej z obrazkami).
#[tauri::command]
pub async fn audio_preview(app: AppHandle, account: u32, url: String) -> Result<String, String> {
    let files = app.state::<Files>();
    if let Some((_, d)) = lock(&files.previews).iter().find(|(u, _)| *u == url) {
        return Ok(d.clone());
    }
    let opts = options(&app, account);
    let data = fetch_link(&url, MAX_VOICE_PREVIEW, &opts).await?;
    let d = audio_data_url(&data, &url).ok_or_else(|| tr!("To nie jest nagranie"))?;
    let mut p = lock(&files.previews);
    if p.len() >= MAX_PREVIEWS {
        p.pop_front();
    }
    p.push_back((url, d.clone()));
    Ok(d)
}

/// Film dla odtwarzacza w rozmowie.
#[derive(Serialize)]
pub struct Film {
    src: String,
    /// Bez dźwięku – krótki okno pokazuje jak GIF (w pętli).
    silent: bool,
}

fn film(data: &[u8]) -> Option<Film> {
    if data.len() > media::MAX_CHAT_VIDEO {
        return None;
    }
    let v = media::sniff_video(data)?;
    Some(Film {
        src: format!(
            "data:{};base64,{}",
            v.kind.mime(),
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, data)
        ),
        silent: v.silent,
    })
}

/// Odebrany film z pamięci programu (`{media:}`) dla odtwarzacza w rozmowie.
#[tauri::command]
pub async fn chat_video(app: AppHandle, name: String) -> Result<Film, String> {
    blocking(move || {
        let (_, data) = read_chat_media(&app, &name)?;
        film(&data).ok_or_else(|| tr!("Tego filmu nie da się tu odtworzyć."))
    })
    .await
}

/// Film z odnośnika w rozmowie: tylko film (po treści), do [`media::MAX_CHAT_VIDEO`]. Bez pamięci
/// programu – okno pobiera go dopiero po naciśnięciu ▶ i samo trzyma ostatnie.
#[tauri::command]
pub async fn video_preview(app: AppHandle, account: u32, url: String) -> Result<Film, String> {
    let opts = options(&app, account);
    let data = fetch_link(&url, media::MAX_CHAT_VIDEO, &opts).await?;
    blocking(move || film(&data).ok_or_else(|| tr!("Tego filmu nie da się tu odtworzyć."))).await
}

/// Najwięcej bajtów nagrania pobieranego do odtwarzacza w rozmowie (kilka minut mowy z zapasem).
const MAX_VOICE_PREVIEW: usize = 8 * 1024 * 1024;

/// Bajty nagrania jako `data:` – rodzaj po treści, nazwa pliku z adresu rozstrzyga kontener MP4/WebM.
fn audio_data_url(data: &[u8], url: &str) -> Option<String> {
    if data.is_empty() || data.len() > MAX_VOICE_PREVIEW {
        return None;
    }
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or(path);
    let kind = media::sniff_audio(data, name)?;
    Some(format!(
        "data:{};base64,{}",
        kind.mime(),
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, data)
    ))
}

/// Przypisanie adresów do skrótów awatarów (lista kontaktów, rozmowa, wizytówka).
#[tauri::command]
pub fn avatars_map(app: AppHandle) -> BTreeMap<String, String> {
    let files = app.state::<Files>();
    files
        .with_avatars(&app, |s| s.index().clone())
        .unwrap_or_default()
}

/// Plik awatara adresu na dysku (powiadomienie o wiadomości na telefonie) – tylko sprawdzony obrazek.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn avatar_path(app: &AppHandle, jid: &str) -> Option<PathBuf> {
    let files = app.state::<Files>();
    let hash = files
        .with_avatars(app, |s| {
            let h = s.hash_of(jid)?.to_owned();
            s.get(&h).map(|_| h)
        })
        .flatten()?;
    Some(
        app.state::<AppState>()
            .data_path(AvatarStore::DIR)
            .join(hash),
    )
}

/// Obrazek awatara o skrócie jako `data:`.
#[tauri::command]
pub fn avatar_image(app: AppHandle, hash: String) -> Result<String, String> {
    let files = app.state::<Files>();
    files
        .with_avatars(&app, |s| s.get(&hash))
        .flatten()
        .map(|(k, d)| data_url(k, &d))
        .ok_or_else(|| tr!("Brak awatara"))
}

/// Ustawia własny awatar konta (bajty z okna „Awatar”: PNG albo JPEG do 100 KB).
#[tauri::command]
pub fn avatar_set(app: AppHandle, request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let data = crate::platform::invoke_bytes(request.body(), MAX_OWN_AVATAR)?;
    let header = |n: &str| -> Option<u32> { request.headers().get(n)?.to_str().ok()?.parse().ok() };
    let account = header("x-account").ok_or_else(|| tr!("Brak konta"))?;
    let (w, h) = (
        header("x-width").unwrap_or(0),
        header("x-height").unwrap_or(0),
    );
    set_avatar(&app, account, data.into_owned(), w, h)
}

fn set_avatar(app: &AppHandle, account: u32, data: Vec<u8>, w: u32, h: u32) -> Result<(), String> {
    let state = app.state::<AppState>();
    let id = crate::net::account_id(&state, account)?;
    if data.len() > MAX_OWN_AVATAR {
        return Err(tr!(
            "Awatar jest za duży ({size}, limit {limit})",
            size = media::human_size(data.len() as u64),
            limit = media::human_size(MAX_OWN_AVATAR as u64)
        ));
    }
    if media::check_avatar(&data).is_none() {
        return Err(tr!("Wybrany plik nie jest obrazkiem lub jest uszkodzony."));
    }
    // Awatar widzą wszyscy kontakty – bez metadanych zdjęcia (położenie, aparat, autor).
    let data = hejka_core::strip::strip_metadata(data);
    let dim = |v: u32| {
        u16::try_from(v)
            .ok()
            .filter(|v| (1..=4096).contains(v))
            .unwrap_or(0)
    };
    app.state::<Net>().send(
        id,
        Command::PublishAvatar(Some(AvatarImage {
            data,
            width: dim(w),
            height: dim(h),
        })),
    )
}

/// Usuwa własny awatar konta.
#[tauri::command]
pub fn avatar_remove(app: AppHandle, account: u32) -> Result<(), String> {
    let state = app.state::<AppState>();
    let id = crate::net::account_id(&state, account)?;
    app.state::<Net>().send(id, Command::PublishAvatar(None))
}

/// Okno „Moje awatary” (wzór `frmProfileAvatar`, 431×319).
#[tauri::command]
pub async fn open_profile_avatars(app: AppHandle) -> Result<(), String> {
    let win = crate::platform::Win {
        label: "profile-avatar",
        title: &tr!("Moje awatary"),
        url: "profile-avatar.html".into(),
        size: (431.0, 319.0),
        min_size: (431.0, 319.0),
    };
    crate::platform::open(&app, win, true).map(|_| ())
}

/// Okno „Edytor awatara” dla konta (wzór `frmAvatar`, 745×568).
#[tauri::command]
pub async fn open_avatar_editor(app: AppHandle, account: u32) -> Result<(), String> {
    let state = app.state::<AppState>();
    crate::net::account_id(&state, account)?;
    let win = crate::platform::Win {
        label: "avatar",
        title: &tr!("Edytor awatara"),
        url: format!("avatar.html#{account}"),
        size: (745.0, 568.0),
        min_size: (745.0, 568.0),
    };
    crate::platform::open(&app, win, true).map(|_| ())
}

#[cfg(test)]
mod tests {

    #[test]
    fn avatar_is_asked_again_after_a_while() {
        let mut asked = std::collections::HashMap::new();
        let t = std::time::Instant::now();
        assert!(super::ask_again(&mut asked, "a", t));
        assert!(!super::ask_again(&mut asked, "a", t));
        assert!(super::ask_again(&mut asked, "b", t));
        assert!(super::ask_again(&mut asked, "a", t + super::AVATAR_AGAIN));
    }

    #[test]
    fn thumb_source_only_known_kinds() {
        use super::ThumbSource;
        assert_eq!(ThumbSource::parse("media"), Ok(ThumbSource::Media));
        assert_eq!(ThumbSource::parse("image"), Ok(ThumbSource::Image));
        assert_eq!(ThumbSource::parse("url"), Ok(ThumbSource::Url));
        assert!(ThumbSource::parse("file").is_err());
        assert!(ThumbSource::parse("").is_err());
    }

    #[test]
    fn staged_images_lose_metadata() {
        // JPEG z segmentem XMP (położenie) – znika; zwykły plik – bez zmian.
        let xmp = b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta>GPS 52.2,21.0</x:xmpmeta>";
        let mut jpg = vec![0xff, 0xd8, 0xff, 0xe1];
        jpg.extend_from_slice(&u16::try_from(xmp.len() + 2).unwrap().to_be_bytes());
        jpg.extend_from_slice(xmp);
        jpg.extend_from_slice(&[0xff, 0xda, 0x00, 0x02, 1, 2, 3, 0xff, 0xd9]);
        let out = super::send_copy(&jpg);
        assert!(out.len() < jpg.len(), "{out:?}");
        assert!(!out.windows(3).any(|w| w == b"GPS"));
        let txt = b"GPS 52.2,21.0".to_vec();
        assert_eq!(&super::send_copy(&txt)[..], &txt[..]);
    }

    /// Limity wysyłki sieci wtyczki (`protocol.limits.image`, `.file`) – nie ponad limity programu.
    #[test]
    fn voice_format_by_content() {
        use super::voice_format;
        use hejka_theme::plugin::VoiceFormat::*;
        let mp4 = b"\0\0\0\x20ftypiso5";
        let webm = [0x1a, 0x45, 0xdf, 0xa3, 0];
        assert_eq!(voice_format(mp4, &[OggOpus, Mp4Flat, Mp4]), Some(Mp4Flat));
        assert_eq!(voice_format(mp4, &[Mp4, Mp4Flat]), Some(Mp4));
        assert_eq!(voice_format(b"OggS", &[Mp4Flat, OggOpus]), Some(OggOpus));
        assert_eq!(voice_format(&webm, &[WebmOpus]), Some(WebmOpus));
        assert_eq!(voice_format(&webm, &[Mp4Flat]), None);
        for bad in [&b""[..], b"\0\0\0", b"RIFF1234WAVE"] {
            assert_eq!(voice_format(bad, &[Mp4Flat, Mp4, OggOpus, WebmOpus]), None);
        }
    }

    #[test]
    fn plugin_send_limits_capped_by_program() {
        use super::{MAX_SEND, media::MAX_CHAT_IMAGE, send_limits};
        assert_eq!(send_limits(None, None), (MAX_CHAT_IMAGE, MAX_SEND));
        assert_eq!(
            send_limits(Some(500_000), Some(25 << 20)),
            (500_000, 25 << 20)
        );
        assert_eq!(
            send_limits(Some(1 << 30), Some(1 << 40)),
            (MAX_CHAT_IMAGE, MAX_SEND)
        );
    }

    /// Obrazek zmieniony na JPEG – nazwa z rozszerzeniem `.jpg`.
    #[test]
    fn shrunk_image_name_gets_new_extension() {
        use super::with_ext;
        assert_eq!(with_ext("zdjęcie.png", "jpg"), "zdjęcie.jpg");
        assert_eq!(with_ext("a.b.webp", "jpg"), "a.b.jpg");
        assert_eq!(with_ext("plik", "jpg"), "plik.jpg");
        assert_eq!(with_ext(".png", "jpg"), ".png.jpg");
        assert_eq!(with_ext("", "jpg"), "obrazek.jpg");
    }

    #[test]
    fn album_needs_two_to_ten_distinct_images() {
        assert!(super::album_ids_ok(&[1, 2]));
        assert!(super::album_ids_ok(&(1..=10).collect::<Vec<_>>()));
        assert!(!super::album_ids_ok(&[1]));
        assert!(!super::album_ids_ok(&(1..=11).collect::<Vec<_>>()));
        assert!(!super::album_ids_ok(&[3, 3]));
    }

    #[test]
    fn film_only_from_film_content() {
        let mut webm = vec![0x1a, 0x45, 0xdf, 0xa3, 0x9f, 0x42, 0x82, 0x84];
        webm.extend_from_slice(b"webmV_VP8");
        let f = super::film(&webm).unwrap();
        assert!(f.silent && f.src.starts_with("data:video/webm;base64,"));
        assert!(super::film(b"OggS\0\0").is_none());
        assert!(super::film(b"").is_none());
        webm.resize(super::media::MAX_CHAT_VIDEO + 1, 0);
        assert!(super::film(&webm).is_none());
        // Zapis w folderze odebranych – z prawdziwym rozszerzeniem.
        let h = "0123456789abcdef0123456789abcdef01234567";
        let saved = |n: &str| super::stored_chat_file(n, true).map(|(_, n)| n);
        assert_eq!(
            saved(&format!("{h}.mkv")).as_deref(),
            Some("film-01234567.webm")
        );
        assert_eq!(
            saved(&format!("{h}.mp4")).as_deref(),
            Some("film-01234567.mp4")
        );
    }

    #[test]
    fn audio_preview_only_recordings() {
        let mut m4a = vec![0, 0, 0, 0x18];
        m4a.extend_from_slice(b"ftypM4A ");
        m4a.extend_from_slice(&[0; 8]);
        let d = super::audio_data_url(&m4a, "https://u.example/3/1797468041368.m4a?x=1").unwrap();
        assert!(d.starts_with("data:audio/"), "{d}");
        assert!(super::audio_data_url(b"OggS\0\0", "https://u.example/a.ogg").is_some());
        // Obrazek, pusty plik, film WebM bez rozszerzenia nagrania – nie.
        assert!(super::audio_data_url(b"\x89PNG\r\n\x1a\n", "https://u.example/a.m4a").is_none());
        assert!(super::audio_data_url(b"", "https://u.example/a.m4a").is_none());
        assert!(
            super::audio_data_url(&[0x1a, 0x45, 0xdf, 0xa3, 0], "https://u.example/film.mkv")
                .is_none()
        );
    }

    /// Wysyłka do testu ponowienia: własny plik tymczasowy przez serwer plików, nieudana.
    fn failed_upload(delivery: Option<super::Delivery>) -> super::Transfer {
        super::Transfer {
            id: 1,
            incoming: false,
            account: 1,
            jid: "ola@hejka.test".into(),
            sender: None,
            place: None,
            name: "a.png".into(),
            size: 3,
            done: 0,
            state: super::TransferState::Failure,
            error: "Błąd połączenia".into(),
            path: Some("/nie/ma".into()),
            url: None,
            started: 0,
            speed: 0,
            retry: false,
            offer: false,
            delivery,
            clock: None,
            temp: true,
            via: None,
            secret: false,
        }
    }

    #[test]
    fn failed_server_uploads_keep_file_for_retry() {
        use super::{Delivery, TransferState, keeps_for_retry};
        for d in [Delivery::Image, Delivery::File, Delivery::Url] {
            assert!(keeps_for_retry(&failed_upload(Some(d))));
        }
        // Wysyłka bezpośrednia, bez formy doręczenia, odbiór, plik użytkownika, inny stan – bez ponowienia.
        assert!(!keeps_for_retry(&failed_upload(Some(Delivery::Direct))));
        assert!(!keeps_for_retry(&failed_upload(None)));
        let mut t = failed_upload(Some(Delivery::File));
        t.incoming = true;
        assert!(!keeps_for_retry(&t));
        let mut t = failed_upload(Some(Delivery::File));
        t.temp = false;
        assert!(!keeps_for_retry(&t));
        let mut t = failed_upload(Some(Delivery::File));
        t.state = TransferState::Aborted;
        assert!(!keeps_for_retry(&t));
    }

    #[test]
    fn network_images_only_of_its_domain() {
        assert!(super::network_image("discord", "ola@discord"));
        assert!(super::network_image("discord", "100@rooms.discord"));
        assert!(super::network_image("discord", "7@spaces.discord"));
        assert!(!super::network_image("discord", "ola@example.org"));
        assert!(!super::network_image("discord", "7@spaces.gg"));
        assert!(!super::network_image("discord", "ola@discord/zasob"));
        assert!(!super::network_image("discord", "@discord"));
    }

    use super::*;

    #[test]
    fn stored_chat_file_accepts_core_names_only() {
        let hash = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(
            stored_chat_file(&format!("{hash}.png"), false),
            Some((media::CHAT_IMAGES_DIR, "obrazek-01234567.png".into()))
        );
        assert_eq!(
            stored_chat_file(&format!("{hash}.ogg"), true),
            Some((media::CHAT_MEDIA_DIR, "nagranie-01234567.ogg".into()))
        );
        assert_eq!(stored_chat_file(&format!("{hash}.ogg"), false), None);
        assert_eq!(stored_chat_file("../etc/passwd.png", false), None);
        assert_eq!(stored_chat_file(&format!("../{hash}.png"), true), None);
        assert_eq!(stored_chat_file(&format!("{hash}.exe"), true), None);
    }

    #[test]
    fn plugin_voice_flag_only_for_recordings() {
        let v = plugin_file_send(1 << 31, "bob", "1.m4a", 5, true);
        assert_eq!(v["voice"], true);
        assert!(
            plugin_file_send(1 << 31, "bob", "a.txt", 5, false)
                .get("voice")
                .is_none()
        );
    }

    /// Rodzaj pliku do wysłania – tylko z początku pliku; brak pliku albo krótki plik bez awarii.
    #[test]
    fn file_head_reads_only_the_start() {
        let dir = std::env::temp_dir().join(format!("hejka-file-head-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let big = dir.join("duzy.png");
        let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
        data.resize(1 << 20, 7);
        std::fs::write(&big, &data).unwrap();
        assert_eq!(file_head(&big), data[..16]);
        assert_eq!(media::sniff(&file_head(&big)), media::sniff(&data));
        let small = dir.join("maly");
        std::fs::write(&small, b"abc").unwrap();
        assert_eq!(file_head(&small), b"abc");
        assert!(file_head(&dir.join("nie-ma")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Numery wysyłek programu w sesji wtyczki – zawsze z puli programu (od `FILE_OUT_BASE`).
    #[test]
    fn bulk_answer_takes_only_pending_offers() {
        use super::{TransferState, pending_offers};
        let offer = |id: u64, state: TransferState, offer: bool, incoming: bool| super::Transfer {
            id,
            incoming,
            offer,
            state,
            ..failed_upload(None)
        };
        let list: std::collections::VecDeque<_> = [
            offer(1, TransferState::Negotiation, true, true),
            offer(2, TransferState::Negotiation, true, true),
            // już przyjęty, odrzucony (czeka na koniec), zakończony, wychodzący
            offer(3, TransferState::Active, false, true),
            offer(4, TransferState::Negotiation, false, true),
            offer(5, TransferState::Aborted, true, true),
            offer(6, TransferState::Negotiation, true, false),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            pending_offers(&list, &[1, 2, 3, 4, 5, 6, 2, 99]).unwrap(),
            vec![1, 2]
        );
        assert!(pending_offers(&list, &[]).is_err());
        let many: Vec<u64> = (0..=super::MAX_ANSWER_IDS as u64).collect();
        assert!(pending_offers(&list, &many).is_err());
        assert!(pending_offers(&list, &many[1..]).is_ok());
    }

    #[test]
    fn plugin_transfer_numbers_stay_in_program_range() {
        let base = hejka_wasm::session::FILE_OUT_BASE;
        for id in [1, 7, u64::from(u32::MAX), u64::MAX] {
            assert!(plugin_out_id(id) >= base, "{id}");
        }
        assert_ne!(plugin_out_id(1), plugin_out_id(2));
    }

    #[test]
    fn secret_file_name_hides_the_real_one() {
        let n = super::secret_name("Umowa Jana.PDF");
        assert!(n.ends_with(".pdf") && n.len() == 36 && !n.contains("Umowa"));
        assert_ne!(n, super::secret_name("Umowa Jana.PDF"));
        for odd in ["bez", "x.ż", "a.toolongext"] {
            assert!(super::secret_name(odd).ends_with(".bin"), "{odd}");
        }
    }

    #[test]
    fn content_types_are_from_a_fixed_list() {
        assert_eq!(content_type("a.PDF", None), "application/pdf");
        assert_eq!(
            content_type("a.png", Some(media::ImageKind::Png)),
            "image/png"
        );
        assert_eq!(content_type("a.exe", None), "application/octet-stream");
        assert_eq!(
            content_type("bez-rozszerzenia", None),
            "application/octet-stream"
        );
        // Rozszerzenie nie przesądza o obrazku – decyduje treść.
        assert_eq!(content_type("a.png", None), "application/octet-stream");
    }

    #[test]
    fn plugin_upload_message_and_retry() {
        assert_eq!(
            upload_message("a.pdf", 2048, "https://gofile.io/d/X", None),
            "a.pdf, 2,0 KB: https://gofile.io/d/X"
        );
        assert_eq!(
            upload_message("a.pdf", 1, "https://gofile.io/d/X", Some(" Plik: ")),
            "Plik:\nhttps://gofile.io/d/X"
        );
        let mut t = failed_upload(None);
        assert!(!keeps_for_retry(&t));
        t.via = Some("gofile".into());
        assert!(keeps_for_retry(&t));
    }

    #[test]
    fn transfer_states_finish() {
        assert!(
            TransferState::Finished.done()
                && TransferState::Aborted.done()
                && TransferState::Failure.done()
        );
        assert!(!TransferState::Active.done() && !TransferState::Negotiation.done());
    }

    /// Adres pobrany raz wskazuje kopię; zła nazwa w pliku i brak kopii – pobieranie od nowa.
    #[test]
    fn linked_media_points_to_an_existing_copy() {
        let dir = std::env::temp_dir().join(format!("hejka-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let key = "da39a3ee5e6b4b0d3255bfef95601890afd80709";
        let file = "16700108f5df2fcc2b77e748b2f7fe03aa11bb22.png";
        assert_eq!(linked_in(&dir, key), None);
        let link = dir.join(format!("{key}.link"));
        std::fs::write(&link, file).unwrap();
        assert_eq!(linked_in(&dir, key), None);
        std::fs::write(dir.join(file), b"x").unwrap();
        assert_eq!(linked_in(&dir, key).as_deref(), Some(file));
        std::fs::write(&link, "../../hasla.json").unwrap();
        assert_eq!(linked_in(&dir, key), None);
        assert_eq!(linked_in(&dir, "../x"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
