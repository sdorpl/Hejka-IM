//! Połączenia kont w aplikacji: uruchamianie, przekazywanie zdarzeń do okien i komendy listy
//! kontaktów, grup, autoryzacji i rozmów. Logika stanu jest w `model.rs` (z testami), tu – tylko
//! sklejenie z Tauri i walidacja argumentów komend (dane z okna są obce).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hejka_core::account::{AccountId, TlsMode};
use hejka_core::contact::{self, Availability, ChatState};
use hejka_core::roster::{DEFAULT_GROUP, GroupView, ViewOptions};
use hejka_xmpp::{Command, Config, Handle, Security, Server};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use hejka_core::archive::{Amend, Archive, Kind, KnownIds, Message};

use crate::model::{
    ChatLine, ConnState, Conversation, Model, RoomState, STRANGERS, Ui, page_lines,
};
use crate::state::{AppState, SettingsPatch};

/// Odpowiedź sieci na prośbę o starsze wiadomości: strona i czy są jeszcze starsze.
type HistoryResult = Result<(Vec<hejka_xmpp::HistoryLine>, bool), String>;
type HistoryWait = tokio::sync::oneshot::Sender<HistoryResult>;

/// Stan sieciowy aplikacji.
#[derive(Default)]
pub struct Net {
    model: Mutex<Model>,
    handles: Mutex<BTreeMap<AccountId, Handle>>,
    archive: std::sync::OnceLock<Archive>,
    /// Zapisy do archiwum czekające na dysk.
    archive_writer: crate::archive_writer::Writer,
    /// Konta, którym w bieżącej synchronizacji nie zapisała się wiadomość z archiwum serwera – punkt
    /// synchronizacji zostaje, więc przyjdzie jeszcze raz.
    sync_failed: Mutex<std::collections::BTreeSet<AccountId>>,
    /// Wiadomości przychodzące dopisane w tej synchronizacji i jeszcze nieprzeczytane (konto Jabbera).
    missed: Mutex<MissedByChat>,
    /// Konta, których synchronizacja zaczęła się od zapamiętanego punktu – pierwsza (14 dni wstecz) to
    /// historia, nie zaległe wiadomości.
    sync_resumed: Mutex<std::collections::BTreeSet<AccountId>>,
    archive_target: Mutex<Option<(u32, String)>>,
    /// Na czas synchronizacji z archiwum serwera: identyfikatory wiadomości zapisanych w rozmowach
    /// (wczytane raz na rozmówcę, uzupełniane przy każdym zapisie).
    synced: Mutex<BTreeMap<(AccountId, String), KnownIds>>,
    /// Prośby o starsze wiadomości z sieci ([`chat_history_older`]) czekające na odpowiedź.
    history: Mutex<BTreeMap<(AccountId, u32), HistoryWait>>,
    history_seq: std::sync::atomic::AtomicU32,
    /// Wiadomość do pokazania w oknie rozmów ([`chat_goto`]).
    goto: Mutex<Option<Goto>>,
    vcard_target: Mutex<Option<VCardTarget>>,
    /// Okno konsoli XML jest otwarte.
    console: std::sync::atomic::AtomicBool,
    /// Pokoje: wejścia na życzenie użytkownika, cel okna konfiguracji.
    pub(crate) rooms: crate::rooms::RoomWishes,
    /// Otwarte zakładki z pełnym adresem (np. rozmowa z jednym zasobem kontaktu) – ostatnio
    /// przekazane połączeniom kont.
    resource_chats: Mutex<BTreeMap<AccountId, Vec<String>>>,
    /// Konta do połączenia od nowa zaraz po zakończeniu bieżącej sesji (nowa wersja wtyczki sieci –
    /// [`reconnect_protocol`]).
    reconnect: Mutex<std::collections::BTreeSet<AccountId>>,
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

pub(crate) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Najdłuższe czekanie na zapis archiwum przy zamykaniu programu.
const ARCHIVE_CLOSE: std::time::Duration = std::time::Duration::from_secs(5);

impl Net {
    /// Program w tle albo na wierzchu – stan dla serwerów wszystkich kont (CSI, XEP-0352).
    pub(crate) fn set_inactive(&self, inactive: bool) {
        for h in lock(&self.handles).values() {
            h.send(Command::SetInactive(inactive));
        }
    }

    /// Sieć urządzenia pojawiła się albo zmieniła (`true`), albo jej nie ma – dla wszystkich kont.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(crate) fn set_network(&self, online: bool) {
        for h in lock(&self.handles).values() {
            h.send(Command::SetNetwork(online));
        }
    }

    pub fn model(&self) -> MutexGuard<'_, Model> {
        lock(&self.model)
    }

    pub fn set_archive_target(&self, account: u32, jid: String) {
        *lock(&self.archive_target) = Some((account, jid));
    }

    pub fn take_archive_target(&self) -> Option<(u32, String)> {
        lock(&self.archive_target).take()
    }

    /// Archiwum (otwierane przy pierwszym użyciu w katalogu danych) po wykonaniu zapisów zleconych do
    /// tej chwili. Długi odczyt nie wstrzymuje innych. Nie wołać z blokadą `synced` ani modelu.
    pub fn archive<R>(&self, state: &AppState, f: impl FnOnce(&Archive) -> R) -> R {
        self.archive_writer.wait();
        f(self.archive_now(state))
    }

    /// Archiwum bez czekania na kolejkę – dla samych zapisów.
    fn archive_now(&self, state: &AppState) -> &Archive {
        self.archive
            .get_or_init(|| Archive::new(state.data_path("archive")))
    }

    /// Przy zamykaniu programu: dokańcza i utrwala zapisy archiwum (z limitem czasu – uszkodzony
    /// dysk nie zatrzyma zamykania).
    pub fn close_archive(&self) {
        if !self.archive_writer.flush(ARCHIVE_CLOSE) {
            eprintln!("Hejka IM: archiwum nie zapisało wszystkiego na czas");
            return;
        }
        if let Some(Err(e)) = self.archive.get().map(Archive::save_indexes) {
            eprintln!("Hejka IM: nie zapisano skorowidza archiwum: {e}");
        }
    }

    /// Konta z połączeniem (także w trakcie łączenia).
    pub(crate) fn accounts(&self) -> Vec<AccountId> {
        lock(&self.handles).keys().copied().collect()
    }

    pub(crate) fn handle(&self, account: AccountId) -> Option<Handle> {
        lock(&self.handles).get(&account).cloned()
    }

    /// Otwarte zakładki konta z pełnym adresem (zasób kontaktu, rozmowa prywatna z pokoju, inne
    /// połączenie konta) – sesja kieruje wiadomości od tych adresów do nich, nie do kontaktu.
    fn resource_chat_list(&self, account: AccountId) -> Vec<String> {
        self.model()
            .chats
            .iter()
            .filter(|c| c.account == account.0 && c.room.is_none() && c.jid.contains('/'))
            .map(|c| c.jid.clone())
            .collect()
    }

    /// Po zmianie zakładek: nowa lista rozmów z zasobami dla połączeń, w których się zmieniła.
    pub(crate) fn sync_resource_chats(&self) {
        let handles: Vec<(AccountId, Handle)> = lock(&self.handles)
            .iter()
            .map(|(a, h)| (*a, h.clone()))
            .collect();
        for (account, h) in handles {
            let list = self.resource_chat_list(account);
            let mut sent = lock(&self.resource_chats);
            if sent.get(&account) != Some(&list) {
                sent.insert(account, list.clone());
                h.send(Command::ResourceChats(list));
            }
        }
    }

    /// Polecenie dla sesji konta także w trakcie łączenia (np. odpowiedź z okna wtyczki sieci przy
    /// logowaniu); błąd, gdy sesji nie ma.
    pub(crate) fn send_session(&self, account: AccountId, cmd: Command) -> Result<(), String> {
        match self.handle(account) {
            Some(h) if h.send(cmd) => Ok(()),
            _ => Err(tr!("Brak połączenia z serwerem")),
        }
    }

    /// Polecenie dla połączenia konta; błąd, gdy konto nie jest połączone.
    pub(crate) fn send(&self, account: AccountId, cmd: Command) -> Result<(), String> {
        // Sesja czekająca na wznowienie (XEP-0198) przyjmuje polecenia do kolejki.
        let online = {
            let m = self.model();
            matches!(m.conn.get(&account), Some(ConnState::Online { .. }))
                || m.suspended.contains(&account)
        };
        match self.handle(account) {
            Some(h) if online && h.send(cmd) => Ok(()),
            _ => Err(tr!("Brak połączenia z serwerem")),
        }
    }
}

/// Zapamiętana lista kontaktów konta z wersją (XEP-0237).
pub(crate) fn roster_cache_path(state: &AppState, account: AccountId) -> std::path::PathBuf {
    state
        .data_path("roster")
        .join(format!("{}.json", account.0))
}

/// Łączy konto z wybranym stanem własnym. Bez zapamiętanego hasła – komunikat.
pub fn connect(app: &AppHandle, account: AccountId) {
    let state = app.state::<AppState>();
    let net = app.state::<Net>();
    if net.handle(account).is_some() || crate::account_windows::defer_connect(app, account) {
        return;
    }
    let Some((acc, password)) = state.account_with_password(account) else {
        return;
    };
    let Some(password) = crate::protocols::login_password(app, account.0, password) else {
        return emit(
            app,
            vec![Ui::Notice(tr!(
                "Konto {jid}: brak zapamiętanego hasła",
                jid = acc.jid
            ))],
        );
    };
    // Łączenie przy stanie „Rozłączony” oznacza wejście do sieci – stan „Połączony”.
    let (own, status) = {
        let mut model = net.model();
        let mut own = model.own_of(account);
        if own.0 == Availability::Unavailable {
            own.0 = Availability::Available;
            match model.own_by.get_mut(&account) {
                Some(o) => o.0 = Availability::Available,
                None => model.own.0 = Availability::Available,
            }
        }
        own
    };
    let spawned = match &acc.protocol {
        // Sieć z wtyczki protokołowej (np. GG) – sesja w wykonawcy wtyczek.
        Some(_) => crate::protocols::spawn(app, &acc, password),
        None => {
            let server = match (&acc.host, acc.port) {
                (Some(host), port) => Server::Host {
                    host: host.clone(),
                    port: port.unwrap_or(hejka_xmpp::DEFAULT_PORT),
                },
                (None, Some(port)) => Server::Host {
                    host: domain_of(&acc.jid),
                    port,
                },
                (None, None) => Server::Auto,
            };
            let security = match acc.tls {
                TlsMode::StartTls => Security::StartTls,
                TlsMode::Direct => Security::DirectTls,
                TlsMode::None => Security::PlainLocal,
            };
            let roster = hejka_xmpp::RosterCache::load(
                &roster_cache_path(&state, account),
                &acc.jid.to_lowercase(),
            );
            // Lista z poprzedniego połączenia widoczna od razu (kontakty rozłączone), zanim serwer
            // odpowie – na telefonie łączenie trwa kilka sekund (pomiar 2026-12-10).
            if let Some(cache) = &roster
                && net.model().preload_roster(account, cache.contacts.clone())
            {
                emit(app, vec![Ui::RosterChanged]);
            }
            let cfg = Config {
                jid: acc.jid.clone(),
                password,
                resource: acc.resource,
                priority: acc.priority,
                server,
                security,
                network: crate::services::network(app),
                roster,
                omemo: crate::omemo::load_state(app, account),
                login: state.saved_login(account, &acc.jid),
            };
            // `spawn` z hejka-xmpp potrzebuje środowiska tokio – to samo, na którym działa Tauri.
            let rt = tauri::async_runtime::handle();
            let _enter = rt.inner().enter();
            hejka_xmpp::spawn(cfg).map_err(|e| e.to_string())
        }
    };
    let (handle, mut rx) = match spawned {
        Ok(x) => x,
        Err(e) => {
            return emit(
                app,
                vec![Ui::Notice(tr!(
                    "Konto {jid}: {error}",
                    jid = acc.jid,
                    error = e
                ))],
            );
        }
    };
    handle.send(Command::SetPresence {
        availability: own,
        status,
    });
    if net.console.load(std::sync::atomic::Ordering::Relaxed) {
        handle.send(Command::SetConsole(true));
    }
    if crate::platform::in_background() {
        handle.send(Command::SetInactive(true));
    }
    if !crate::platform::network_online() {
        handle.send(Command::SetNetwork(false));
    }
    handle.send(Command::SetExtras(extras_of(
        &app.state::<AppState>().chat_settings(),
    )));
    handle.send(Command::SetPluginNamespaces(
        crate::plugins::xmpp_namespaces(app),
    ));
    let chats = net.resource_chat_list(account);
    lock(&net.resource_chats).insert(account, chats.clone());
    handle.send(Command::ResourceChats(chats));
    lock(&net.handles).insert(account, handle);
    if acc.protocol.is_none() {
        crate::push::on_connect(app, account, &acc.jid);
        crate::omemo::session_started(app, account);
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(ev) = rx.recv().await {
            let closed = ev == hejka_xmpp::Event::Closed;
            let online = matches!(ev, hejka_xmpp::Event::Online { .. });
            plugin_events(&app, account, &ev);
            match &ev {
                hejka_xmpp::Event::Presence {
                    jid,
                    availability,
                    status,
                    ..
                } => crate::plugins::contact_status(&app, account.0, jid, *availability, status),
                hejka_xmpp::Event::Online { jid } => {
                    crate::plugins::account_connected(&app, account.0, jid)
                }
                // Stan konta zmieniony w innym programie (sieć wtyczki) – „Niewidoczny” tylko
                // w sieci, która go ma; model zapamiętuje stan konta, wtyczki JS go widzą.
                hejka_xmpp::Event::OwnStatus {
                    availability,
                    status,
                } => {
                    if *availability == Availability::Invisible
                        && !crate::protocols::has_invisible(&app, account)
                    {
                        continue;
                    }
                    crate::plugins::own_status(&app, Some(account.0), *availability, status);
                }
                hejka_xmpp::Event::ArchivedMessage { .. } => {
                    archive_synced(&app, account, ev);
                    continue;
                }
                hejka_xmpp::Event::ArchiveSynced { last, ok } => {
                    archive_sync_done(&app, account, last.as_deref(), *ok);
                    continue;
                }
                hejka_xmpp::Event::HistoryPage { request, result } => {
                    let wait = lock(&app.state::<Net>().history).remove(&(account, *request));
                    if let Some(w) = wait {
                        let _ = w.send(result.clone());
                    }
                    continue;
                }
                hejka_xmpp::Event::EmojiSet { .. } | hejka_xmpp::Event::EmojiImage { .. } => {
                    crate::emoji::on_event(&app, account.0, &ev);
                    continue;
                }
                hejka_xmpp::Event::StickerSet { .. } | hejka_xmpp::Event::StickerFile { .. } => {
                    crate::stickers::on_event(&app, account.0, &ev);
                    continue;
                }
                hejka_xmpp::Event::GifSupport { .. }
                | hejka_xmpp::Event::GifResults { .. }
                | hejka_xmpp::Event::GifFile { .. } => {
                    crate::gifs::on_event(&app, account.0, &ev);
                    continue;
                }
                hejka_xmpp::Event::MediaFilled {
                    peer,
                    incoming,
                    id,
                    mark,
                } => archive_amend(&app, account, peer, *incoming, id, Amend::Media(mark)),
                hejka_xmpp::Event::Corrected {
                    peer,
                    incoming,
                    replaces,
                    body,
                    styles,
                } => {
                    let text = hejka_core::format::with_links(body, styles);
                    archive_amend(&app, account, peer, *incoming, replaces, Amend::Edit(&text))
                }
                hejka_xmpp::Event::Retracted { peer, incoming, id } => {
                    archive_amend(&app, account, peer, *incoming, id, Amend::Retract)
                }
                hejka_xmpp::Event::MessageHidden { peer, incoming, id } => {
                    archive_amend(&app, account, peer, *incoming, id, Amend::Hide)
                }
                hejka_xmpp::Event::MessageExpires {
                    peer,
                    incoming,
                    id,
                    at,
                } => archive_amend(&app, account, peer, *incoming, id, Amend::Expire(*at)),
                hejka_xmpp::Event::ChatFlag {
                    peer,
                    flag: hejka_xmpp::ChatFlag::Pinned(on),
                } => {
                    crate::pinned::from_network(&app, account, peer, *on);
                    continue;
                }
                hejka_xmpp::Event::RoomMessageRemoved {
                    room,
                    id,
                    moderated,
                    ..
                } => archive_amend(
                    &app,
                    account,
                    room,
                    true,
                    id,
                    Amend::Remove(moderated.as_deref()),
                ),
                hejka_xmpp::Event::ImagesFilled { peer, id, images } => {
                    archive_amend(&app, account, peer, true, id, Amend::Fill(images))
                }
                hejka_xmpp::Event::RosterCache(cache) => {
                    let path = roster_cache_path(&app.state::<AppState>(), account);
                    // Błąd zapisu nie przeszkadza: następnym razem serwer przyśle całą listę.
                    let _ = cache.save(&path);
                    continue;
                }
                hejka_xmpp::Event::OmemoState(blob) => {
                    crate::omemo::save_state(&app, account, &blob.0);
                    continue;
                }
                hejka_xmpp::Event::LoginState(login) => {
                    // Błąd zapisu nie przeszkadza: następnym razem wystarczy hasło.
                    let _ = app
                        .state::<AppState>()
                        .save_login(account, login.as_ref().clone());
                    continue;
                }
                hejka_xmpp::Event::OmemoDevices { jid, devices } => {
                    crate::omemo::devices_in(&app, account, jid, devices);
                    continue;
                }
                hejka_xmpp::Event::Bookmarks { rooms } => {
                    crate::bookmarks::server_list(&app, account, rooms);
                    continue;
                }
                hejka_xmpp::Event::PluginIq {
                    key,
                    from,
                    set,
                    payload,
                } => {
                    crate::plugins::xmpp_iq_in(&app, account.0, *key, from, *set, payload.clone());
                    continue;
                }
                hejka_xmpp::Event::PluginIqResult { request, result } => {
                    crate::plugins::xmpp_iq_result(&app, *request, result.clone());
                    continue;
                }
                hejka_xmpp::Event::PluginExtension {
                    from,
                    presence,
                    payload,
                } => {
                    crate::plugins::xmpp_extension(&app, account.0, from, *presence, payload);
                    continue;
                }
                _ => {}
            }
            // Prośby o uwagę wyłączone – nie przyjmujemy ich (wzór: opcja działa w obie strony).
            if matches!(ev, hejka_xmpp::Event::Attention { .. })
                && !app.state::<AppState>().chat_settings().allow_attention
            {
                continue;
            }
            if let hejka_xmpp::Event::Message { from, .. }
            | hejka_xmpp::Event::MessageSent { to: from, .. }
            | hejka_xmpp::Event::Attention { from } = &ev
            {
                let fresh = !app
                    .state::<Net>()
                    .model()
                    .chats
                    .iter()
                    .any(|c| c.account == account.0 && c.jid == *from);
                if fresh {
                    app.state::<Net>().model().open_chat(account, from);
                    load_history(&app, account, from);
                    crate::tray::refresh_closed(&app);
                }
            }
            let roster_loaded = matches!(ev, hejka_xmpp::Event::Roster(_));
            let touch_tabs = !matches!(
                ev,
                hejka_xmpp::Event::Presence { .. }
                    | hejka_xmpp::Event::RosterChanged { .. }
                    | hejka_xmpp::Event::ChatState { .. }
                    | hejka_xmpp::Event::RoomTyping { .. }
                    | hejka_xmpp::Event::MediaReady { .. }
                    | hejka_xmpp::Event::ChatFlag { .. }
            );
            // Po połączeniu sieć podaje stany setek rozmów naraz – okna odświeżają się raz.
            let flags = matches!(ev, hejka_xmpp::Event::ChatFlag { .. });
            let media_ready = matches!(ev, hejka_xmpp::Event::MediaReady { .. });
            let joined = match &ev {
                hejka_xmpp::Event::RoomJoined { room, .. } => Some(room.clone()),
                _ => None,
            };
            let ui = app.state::<Net>().model().apply(account, ev, now());
            // Pokój od razu z wierszami z dysku; nowsze dołoży sieć.
            if let Some(room) = joined {
                load_history(&app, account, &room);
            }
            // Zdarzenia wtyczek po zmianie modelu: wtyczka od razu widzi nową listę.
            if roster_loaded {
                crate::plugins::contacts_ready(&app, account.0);
            }
            for u in &ui {
                if let Ui::Attention { account, jid } = u {
                    crate::plugins::attention(&app, *account, jid);
                }
            }
            for u in &ui {
                // Komunikaty programu nie trafiają do archiwum, a historia przysłana przez pokój – tylko brakująca.
                // Plik jeszcze niepobrany – dopiero, gdy przyjdzie (`MediaReady`).
                let line = match u {
                    Ui::ChatLine { jid, line, .. } if !media_ready && !waiting_file(line) => {
                        Some((jid, line))
                    }
                    Ui::LineChanged { jid, line, .. } if media_ready => Some((jid, line)),
                    _ => None,
                };
                // Zaszyfrowaną wiadomość z historii pokoju da się odczytać tylko raz – trafia do archiwum od razu.
                if let Some((jid, line)) = line
                    && !line.system
                    && (!line.history || line.encrypted)
                {
                    let kind = if app.state::<Net>().model().is_room(account, jid) {
                        Kind::Room
                    } else {
                        Kind::Chat
                    };
                    archive_line(&app, account, jid, kind, line);
                } else if let Some((jid, line)) = line {
                    archive_history(&app, account, jid, vec![line.clone()]);
                } else if let Ui::LinesMerged { jid, lines, .. } = u {
                    archive_history(&app, account, jid, lines.clone());
                }
            }
            let ui = filter_display(&app, account, ui).await;
            emit(&app, ui);
            if touch_tabs {
                tabs_changed(&app);
                crate::recent::touch(&app);
            } else if flags {
                schedule_touch(&app);
            }
            if online {
                crate::services::account_online(&app, account);
                sync_server_archive(&app, account);
            }
            if closed {
                break;
            }
        }
        let net = app.state::<Net>();
        lock(&net.handles).remove(&account);
        crate::account_windows::end(&app, account.0, None);
        if lock(&net.reconnect).remove(&account) {
            connect(&app, account);
        }
    });
}

/// Wiersz z plikiem, którego program jeszcze nie pobrał.
fn waiting_file(line: &ChatLine) -> bool {
    matches!(
        hejka_core::media::MediaMark::parse(&line.body),
        Some(hejka_core::media::MediaMark::Wait { .. })
    )
}

/// Zdarzenia połączenia dla wtyczek (API 2), sprawdzane przed zmianą modelu: dodanie i usunięcie
/// kontaktu, utrata połączenia, uczestnicy pokojów, stan pisania, wizytówki dla `contact-vcard`.
fn plugin_events(app: &AppHandle, account: AccountId, ev: &hejka_xmpp::Event) {
    use hejka_xmpp::Event as E;
    let net = app.state::<Net>();
    match ev {
        E::RosterChanged { jid, contact } => {
            // Poprzednia nazwa i grupy kontaktu z listy (bez obcych).
            let before = net
                .model()
                .roster
                .get(account, jid)
                .filter(|c| !c.groups.iter().any(|g| g == STRANGERS))
                .map(|c| (c.name.clone(), c.groups.clone()));
            match (contact, before) {
                (Some(c), None) => crate::plugins::contact_added(app, account.0, c),
                (None, Some(_)) => crate::plugins::contact_removed(app, account.0, jid),
                (Some(c), Some((name, groups))) if c.name != name || c.groups != groups => {
                    crate::plugins::contact_updated(app, account.0, c)
                }
                _ => {}
            }
        }
        E::Closed
        | E::Connecting
        | E::Retrying { .. }
        | E::AuthFailed { .. }
        | E::ResourceConflict { .. } => {
            crate::plugins::contacts_unready(app, account.0);
            let was_online = matches!(
                net.model().conn.get(&account),
                Some(ConnState::Online { .. })
            );
            if was_online {
                let reason = match ev {
                    E::Retrying { reason, .. }
                    | E::AuthFailed { reason }
                    | E::ResourceConflict { reason } => reason.as_str(),
                    _ => "",
                };
                crate::plugins::account_disconnected(app, account.0, reason);
            }
        }
        E::Occupant {
            room,
            occupant,
            removed,
            new_nick,
        } => crate::plugins::room_presence(
            app,
            account.0,
            room,
            occupant,
            *removed,
            new_nick.as_deref(),
        ),
        E::ChatState { from, state, .. } => crate::plugins::typing(app, account.0, from, *state),
        E::VCard {
            jid: Some(jid),
            card,
        } => {
            if let Some(p) = app.try_state::<crate::plugins::Plugins>() {
                p.vcard_arrived(account.0, jid, card);
            }
        }
        _ => {}
    }
}

/// Zmiana zakładek rozmów: wtyczki i połączenia (rozmowy z jednym zasobem kontaktu).
fn tabs_changed(app: &AppHandle) {
    crate::plugins::tabs_sync(app);
    app.state::<Net>().sync_resource_chats();
}

/// Wysłany wiersz rozmowy (nie pokoju) do archiwum – np. odnośnik do wysłanego pliku.
pub(crate) fn archive_outgoing(app: &AppHandle, account: AccountId, jid: &str, line: &ChatLine) {
    archive_line(app, account, jid, Kind::Chat, line);
}

/// Komunikat o błędzie archiwum. Z osobnego zadania: wątek zapisu nie może czekać na okna, bo one
/// mogą czekać na niego.
fn archive_error(app: &AppHandle, text: String) {
    eprintln!("Hejka IM: {text}");
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = app.emit("notice", text);
    });
}

/// Zleca zapis w archiwum: wykona się w osobnym wątku, w kolejności zleceń.
fn archive_write(app: &AppHandle, job: impl FnOnce(&AppHandle, &Net, &Archive) + Send + 'static) {
    let (sync, app) = (app.clone(), app.clone());
    let writer = app.clone();
    writer.state::<Net>().archive_writer.push(
        move || {
            let net = sync.state::<Net>();
            if let Err(e) = net.archive_now(&sync.state::<AppState>()).sync() {
                // Nie wiadomo, co z ostatnich wiadomości jest na dysku, a powtórzone utrwalenie może
                // się „udać” mimo straty – trwające synchronizacje nie zapiszą punktu.
                lock(&net.sync_failed).extend(net.accounts());
                archive_error(
                    &sync,
                    tr!("Nie zapisano wiadomości w archiwum: {error}", error = e),
                );
            }
        },
        move || {
            let net = app.state::<Net>();
            job(&app, &net, net.archive_now(&app.state::<AppState>()));
        },
    );
}

/// Zapis wiersza rozmowy w archiwum (gdy włączone). Błąd zapisu – komunikat, rozmowa trwa dalej.
pub(crate) fn archive_line(
    app: &AppHandle,
    account: AccountId,
    jid: &str,
    kind: Kind,
    line: &ChatLine,
) {
    archive_one(app, account, jid, kind, line.clone(), None);
}

/// Wiersze historii (przysłane przez pokój przy wejściu albo strona z serwera sieci) – do archiwum te, których
/// tam nie ma: przy następnym otwarciu rozmowa pokaże je od razu z dysku.
fn archive_history(app: &AppHandle, account: AccountId, jid: &str, lines: Vec<ChatLine>) {
    let kind = if app.state::<Net>().model().is_room(account, jid) {
        Kind::Room
    } else {
        Kind::Chat
    };
    let network = app
        .state::<AppState>()
        .accounts()
        .iter()
        .any(|a| a.id == account.0 && a.protocol.is_some());
    for line in lines {
        // Plik jeszcze niepobrany – gdy przyjdzie (`MediaReady`); wycofana nie ma treści.
        if line.system || line.retracted || waiting_file(&line) || line.body.trim().is_empty() {
            continue;
        }
        archive_one(app, account, jid, kind, line, Some(network));
    }
}

/// `history` – wiersz z historii: zapis tylko, gdy archiwum go nie ma (wartość: sieć wtyczki).
fn archive_one(
    app: &AppHandle,
    account: AccountId,
    jid: &str,
    kind: Kind,
    line: ChatLine,
    history: Option<bool>,
) {
    if !app.state::<AppState>().chat_settings().archive {
        return;
    }
    let peer = app.state::<Net>().model().archive_peer(account, jid);
    // Archiwum trzyma sam tekst – adres odnośnika z napisem obok napisu.
    let body = hejka_core::format::with_links(&line.body, &line.styles);
    let rooms = hejka_core::format::room_links(&line.body, &line.styles);
    archive_write(app, move |app, net, ar| {
        let (reply_to, reply_text) = line
            .reply
            .as_ref()
            .map_or(("", ""), |q| (q.mid.as_str(), q.given.as_str()));
        let msg = Message {
            kind,
            incoming: line.incoming,
            sender: &line.resource,
            body: &body,
            time: line.time,
            sid: &line.ids.sid,
            mid: &line.ids.mid,
            encrypted: line.encrypted && !line.untrusted,
            reply_to,
            reply_text,
            rooms: &rooms,
            expires: line.expires,
        };
        if let Some(network) = history {
            let stored = store_synced(ar, &mut lock(&net.synced), account, &peer, &msg, network);
            if let Err(e) = stored {
                archive_error(
                    app,
                    tr!("Nie zapisano wiadomości w archiwum: {error}", error = e),
                );
            }
            return;
        }
        match ar.append(account, &peer, msg) {
            Ok(_) => {
                if let Some(k) = lock(&net.synced).get_mut(&(account, peer)) {
                    k.add(&msg);
                }
            }
            Err(e) => archive_error(
                app,
                tr!("Nie zapisano wiadomości w archiwum: {error}", error = e),
            ),
        }
    });
}

/// Zmiana wiadomości w archiwum ([`Amend`]) z własną treścią – na czas czekania w kolejce.
enum OwnedAmend {
    Edit(String),
    Retract,
    Remove(Option<String>),
    Fill(Vec<(String, Option<String>)>),
    Media(String),
    Hide,
    Expire(i64),
}

/// Poprawka albo wycofanie wiadomości w archiwum (gdy włączone).
pub(crate) fn archive_amend(
    app: &AppHandle,
    account: AccountId,
    jid: &str,
    incoming: bool,
    mid: &str,
    change: Amend<'_>,
) {
    // Usunięcie u siebie i termin dotyczą też tego, co zapisano przed wyłączeniem archiwum.
    if !app.state::<AppState>().chat_settings().archive
        && !matches!(change, Amend::Hide | Amend::Expire(_))
    {
        return;
    }
    let peer = app.state::<Net>().model().archive_peer(account, jid);
    let mid = mid.to_owned();
    let change = match change {
        Amend::Edit(body) => OwnedAmend::Edit(body.to_owned()),
        Amend::Retract => OwnedAmend::Retract,
        Amend::Remove(reason) => OwnedAmend::Remove(reason.map(str::to_owned)),
        Amend::Fill(images) => OwnedAmend::Fill(images.to_vec()),
        Amend::Media(mark) => OwnedAmend::Media(mark.to_owned()),
        Amend::Hide => OwnedAmend::Hide,
        Amend::Expire(at) => OwnedAmend::Expire(at),
    };
    let jid = jid.to_owned();
    archive_write(app, move |app, net, ar| {
        let change = match &change {
            OwnedAmend::Edit(body) => Amend::Edit(body),
            OwnedAmend::Retract => Amend::Retract,
            OwnedAmend::Remove(reason) => Amend::Remove(reason.as_deref()),
            OwnedAmend::Fill(images) => Amend::Fill(images),
            OwnedAmend::Media(mark) => Amend::Media(mark),
            OwnedAmend::Hide => Amend::Hide,
            OwnedAmend::Expire(at) => Amend::Expire(*at),
        };
        // Rozmowa bez zakładki: początek ukrytej wiadomości na liście ostatnich zna tylko archiwum.
        let hidden = matches!(change, Amend::Hide)
            .then(|| ar.find_message(account, &peer, &mid).ok().flatten())
            .flatten();
        match ar.amend(account, &peer, incoming, &mid, change) {
            Ok(_) => {
                if let Some(e) = hidden {
                    net.model().forget_preview(account, &jid, e.time);
                }
            }
            Err(e) => archive_error(
                app,
                tr!("Nie zmieniono wiadomości w archiwum: {error}", error = e),
            ),
        }
    });
}

/// Po błędzie sprzątania archiwum następna próba dopiero po tylu sekundach.
const EXPIRE_RETRY: i64 = 60;
/// Najbliższa próba sprzątania archiwum (czas uniksowy).
static EXPIRE_AT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Znikające wiadomości sieci wtyczek (`expires`, od 0.9.34): po terminie wypadają z okien i z archiwum,
/// a wyciszenia na czas się kończą. Wołane co kilka sekund (`recent.rs`).
pub(crate) fn expire_messages(app: &AppHandle) {
    use std::sync::atomic::Ordering::Relaxed;
    let now = now();
    let ui = app.state::<Net>().model().expire(now);
    if !ui.is_empty() {
        emit(app, ui);
    }
    if EXPIRE_AT.load(Relaxed) > now {
        return;
    }
    let state = app.state::<AppState>();
    let due: Vec<AccountId> = {
        let net = app.state::<Net>();
        let ar = net.archive_now(&state);
        let ids = state.account_ids().into_iter();
        ids.filter(|a| ar.expire_due(*a, now)).collect()
    };
    if due.is_empty() {
        return;
    }
    // Do końca zlecenia w kolejce – bez następnych takich samych.
    EXPIRE_AT.store(now + EXPIRE_RETRY, Relaxed);
    archive_write(app, move |app, net, ar| {
        let mut ok = true;
        for account in due {
            match ar.expire(account, now) {
                Ok(gone) => {
                    let mut m = net.model();
                    for (jid, time) in gone {
                        m.forget_preview(account, &jid, time);
                    }
                }
                Err(e) => {
                    ok = false;
                    archive_error(
                        app,
                        tr!("Nie zmieniono wiadomości w archiwum: {error}", error = e),
                    );
                }
            }
        }
        if ok {
            EXPIRE_AT.store(0, Relaxed);
        }
    });
}

/// Stan kont zmieniony poza modelem (push): usługa w tle i okna.
pub(crate) fn accounts_changed(app: &AppHandle) {
    emit(app, vec![Ui::AccountsChanged]);
}

/// Włączone rozszerzenia wiadomości z ustawień rozmowy.
pub(crate) fn extras_of(c: &hejka_core::settings::ChatSettings) -> hejka_xmpp::Extras {
    hejka_xmpp::Extras {
        markers: c.read_markers,
        corrections: c.corrections,
        replies: c.replies,
        reactions: c.reactions,
        retraction: c.retraction,
        styling: c.styling,
    }
}

/// Po zmianie ustawień: rozszerzenia wiadomości dla wszystkich połączeń.
pub(crate) fn apply_extras(app: &AppHandle) {
    let ex = extras_of(&app.state::<AppState>().chat_settings());
    let net = app.state::<Net>();
    for a in net.accounts() {
        if let Some(h) = net.handle(a) {
            h.send(Command::SetExtras(ex));
        }
    }
}

/// Wiadomość z archiwum serwera (XEP-0313): do archiwum programu, jeśli jej tam jeszcze nie ma.
/// Okna rozmów nie zmienia – rozmowa pokaże ją przy następnym otwarciu, na swoim miejscu w czasie.
fn archive_synced(app: &AppHandle, account: AccountId, ev: hejka_xmpp::Event) {
    let hejka_xmpp::Event::ArchivedMessage {
        peer,
        incoming,
        resource,
        body,
        time,
        ids,
        encrypted,
        read,
        reply,
        expires,
    } = ev
    else {
        return;
    };
    let state = app.state::<AppState>();
    if !state.chat_settings().archive {
        return;
    }
    let network = state
        .accounts()
        .iter()
        .any(|a| a.id == account.0 && a.protocol.is_some());
    archive_write(app, move |app, net, ar| {
        let msg = Message {
            kind: Kind::Chat,
            incoming,
            sender: &resource,
            body: &body,
            time,
            sid: &ids.sid,
            mid: &ids.mid,
            encrypted,
            reply_to: &reply.id,
            reply_text: &reply.text,
            rooms: &[],
            expires,
        };
        match store_synced(ar, &mut lock(&net.synced), account, &peer, &msg, network) {
            Ok(added) if !network => {
                let m = Missed {
                    resource: resource.clone(),
                    body: body.clone(),
                    time,
                    ids: ids.clone(),
                    encrypted,
                    reply: reply.clone(),
                };
                let step = if read || !incoming {
                    Step::Read
                } else if added {
                    Step::New(m)
                } else {
                    Step::Known
                };
                note_missed(&mut lock(&net.missed), (account, peer.clone()), step);
            }
            Ok(_) => {}
            Err(e) => {
                lock(&net.sync_failed).insert(account);
                archive_error(
                    app,
                    tr!("Nie zapisano wiadomości w archiwum: {error}", error = e),
                );
            }
        }
    });
}

/// Wiadomość dopisana z archiwum serwera, której użytkownik jeszcze nie widział.
struct Missed {
    resource: String,
    body: String,
    time: i64,
    ids: hejka_xmpp::MessageIds,
    encrypted: bool,
    reply: hejka_xmpp::ReplyTo,
}

/// Zaległe wiadomości rozmowy.
#[derive(Default)]
struct MissedChat {
    lines: Vec<Missed>,
    /// Ostatnia wiadomość jest przeczytana w innym programie – licznik rozmowy znika.
    read: bool,
}

type MissedByChat = BTreeMap<(AccountId, String), MissedChat>;

/// Najwięcej wierszy z jednej rozmowy pokazywanych jako nieprzeczytane.
const MAX_MISSED: usize = 200;

/// Kolejna wiadomość z synchronizacji (od najstarszej).
enum Step {
    /// Własna odpowiedź albo znacznik z innego urządzenia: wszystko do tego miejsca przeczytane.
    Read,
    /// Przychodząca, nowa dla programu.
    New(Missed),
    /// Przychodząca, którą program dostał już inną drogą – jej stan zna rozmowa.
    Known,
}

fn note_missed(map: &mut MissedByChat, key: (AccountId, String), step: Step) {
    let c = map.entry(key).or_default();
    match step {
        Step::Read => {
            c.lines.clear();
            c.read = true;
        }
        Step::New(m) => {
            c.read = false;
            if c.lines.len() < MAX_MISSED {
                c.lines.push(m);
            }
        }
        Step::Known => c.read = false,
    }
}

/// Po synchronizacji: licznik nieprzeczytanych i lista ostatnich rozmów, a w otwartej karcie – wiersze
/// (bez dźwięku i otwierania okna).
fn show_missed(app: &AppHandle, account: AccountId, chats: Vec<(String, MissedChat)>) {
    let mut ui = Vec::new();
    {
        let net = app.state::<Net>();
        let mut model = net.model();
        for (peer, chat) in chats {
            if chat.read {
                let ev = hejka_xmpp::Event::ReadElsewhere { peer };
                ui.extend(model.apply(account, ev, now()));
                continue;
            }
            for m in chat.lines {
                ui.extend(model.missed(
                    account,
                    &peer,
                    m.resource,
                    m.body,
                    m.time,
                    m.ids,
                    m.encrypted,
                    m.reply,
                    now(),
                ));
            }
        }
    }
    emit(app, ui);
    tabs_changed(app);
    crate::recent::touch(app);
}

/// Zapis wiadomości z archiwum serwera, jeśli nie ma jej w rozmowie; `synced` – znane identyfikatory
/// (wczytane raz na rozmówcę). `true` – dopisana.
fn store_synced(
    ar: &Archive,
    synced: &mut BTreeMap<(AccountId, String), KnownIds>,
    account: AccountId,
    peer: &str,
    msg: &Message<'_>,
    network: bool,
) -> Result<bool, hejka_core::store::StoreError> {
    let known = match synced.entry((account, peer.to_owned())) {
        std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
        std::collections::btree_map::Entry::Vacant(e) => e.insert(ar.known_ids(account, peer)?),
    };
    // Sieć wtyczki zna własne wiadomości pod swoimi identyfikatorami (od 0.9.21).
    let own = network && known.take_own(msg);
    if known.has(msg) || own {
        return Ok(false);
    }
    ar.append(account, peer, *msg)?;
    if network {
        known.insert(msg.sid, msg.mid);
    } else {
        known.add(msg);
    }
    Ok(true)
}

/// Koniec synchronizacji z archiwum serwera: punkt dla następnej (po utrwaleniu wiadomości na dysku;
/// gdy któraś się nie zapisała – bez zmian), pamięć identyfikatorów – zwolniona.
fn archive_sync_done(app: &AppHandle, account: AccountId, last: Option<&str>, ok: bool) {
    let last = last
        .filter(|_| ok && app.state::<AppState>().chat_settings().archive)
        .map(str::to_owned);
    archive_write(app, move |app, net, ar| {
        lock(&net.synced).retain(|(a, _), _| *a != account);
        let failed = lock(&net.sync_failed).remove(&account);
        if let Some(last) = last
            && !failed
            && let Err(e) = ar.set_sync_point(account, &last)
        {
            archive_error(
                app,
                tr!("Nie zapisano stanu archiwum serwera: {error}", error = e),
            );
        }
        let resumed = lock(&net.sync_resumed).remove(&account);
        let chats: Vec<(String, MissedChat)> = {
            let mut missed = lock(&net.missed);
            let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut *missed)
                .into_iter()
                .partition(|((a, _), _)| *a == account);
            missed.extend(rest);
            mine.into_iter().map(|((_, p), c)| (p, c)).collect()
        };
        if resumed && !chats.is_empty() {
            show_missed(app, account, chats);
        }
    });
}

/// Po połączeniu: pobranie z archiwum serwera wiadomości od ostatniej synchronizacji (gdy archiwum
/// programu jest włączone – bez niego nie ma ich gdzie zapisać).
fn sync_server_archive(app: &AppHandle, account: AccountId) {
    let state = app.state::<AppState>();
    if !state.chat_settings().archive {
        return;
    }
    let net = app.state::<Net>();
    let after = net.archive(&state, |ar| ar.sync_point(account));
    lock(&net.synced).retain(|(a, _), _| *a != account);
    lock(&net.sync_failed).remove(&account);
    lock(&net.missed).retain(|(a, _), _| *a != account);
    if after.is_some() {
        lock(&net.sync_resumed).insert(account);
    } else {
        lock(&net.sync_resumed).remove(&account);
    }
    let _ = net.send(account, Command::SyncArchive { after });
}

/// Wiadomość wycofana przez nadawcę – w historii z archiwum.
const RETRACTED: &str = tr_mark!("(wiadomość wycofana)");

/// Wpis archiwum → wiersz rozmowy.
fn old_line(e: hejka_core::archive::Entry) -> crate::model::OldLine {
    crate::model::OldLine {
        time: e.time,
        incoming: e.incoming,
        sender: String::new(),
        encrypted: e.encrypted && !e.retracted,
        styles: if e.retracted { Vec::new() } else { e.rooms },
        reply: if e.retracted {
            Default::default()
        } else {
            hejka_xmpp::ReplyTo {
                id: e.reply_to,
                text: e.reply_text,
            }
        },
        body: if e.retracted {
            match e.moderated.as_deref() {
                Some("") => tr!("(wiadomość usunięta przez moderatora)"),
                Some(reason) => {
                    tr!(
                        "(wiadomość usunięta przez moderatora: {reason})",
                        reason = reason
                    )
                }
                None => hejka_core::i18n::tr(RETRACTED),
            }
        } else {
            e.body
        },
        ids: hejka_xmpp::MessageIds {
            sid: e.sid,
            mid: e.mid,
        },
        expires: e.expires,
    }
}

/// Ostatnie wiadomości z archiwum do świeżo otwartej rozmowy.
fn load_history(app: &AppHandle, account: AccountId, jid: &str) {
    let state = app.state::<AppState>();
    // Wszystkie nieprzeczytane (do limitu wierszy rozmowy), nie tylko „ostatnie N”.
    let unread = app.state::<Net>().model().recent.unread(account, jid) as usize;
    let set = state.chat_settings().recent_lines as usize;
    let room = {
        let net = app.state::<Net>();
        let m = net.model();
        let shown = m
            .chats
            .iter()
            .any(|c| c.account == account.0 && c.jid == jid && !c.lines.is_empty());
        if shown {
            return; // ponowne wejście do pokoju
        }
        m.is_room(account, jid)
    };
    // Pokój bez wierszy z archiwum czekałby na stronę z serwera – tyle samo wierszy co ona.
    let n = if room && set > 0 {
        set.max(ARCHIVE_PAGE)
    } else {
        set
    }
    .max(unread)
    .min(crate::model::MAX_LINES);
    if n == 0 {
        return;
    }
    let peer = app.state::<Net>().model().archive_peer(account, jid);
    let recent = app
        .state::<Net>()
        .archive(&state, |ar| ar.recent(account, &peer, n))
        .unwrap_or_default();
    let lines = recent
        .into_iter()
        .map(|mut e| {
            let sender = if room {
                std::mem::take(&mut e.sender)
            } else {
                String::new()
            };
            crate::model::OldLine {
                sender,
                ..old_line(e)
            }
        })
        .collect();
    app.state::<Net>().model().add_history(account, jid, lines);
}

fn domain_of(jid: &str) -> String {
    jid.split_once('@')
        .map(|(_, d)| d.to_owned())
        .unwrap_or_default()
}

/// Łączy konta z „Łącz przy starcie”. Konta sieci z wtyczek – po skompilowaniu modułu w tle, żeby
/// nie wstrzymywać pierwszego rysowania okna.
pub fn connect_on_start(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut networks = Vec::new();
    for id in state.account_ids() {
        let Some((acc, saved)) = state.account_with_password(id) else {
            continue;
        };
        if crate::protocols::login_password(app, id.0, saved).is_none() {
            continue;
        }
        match acc.protocol {
            _ if !acc.auto_connect => {}
            Some(plugin) => networks.push((id, plugin)),
            None => connect(app, id),
        }
    }
    if networks.is_empty() {
        return;
    }
    let background = app.clone();
    let start = move || {
        for (id, plugin) in networks {
            crate::protocols::prepare(&background, &plugin);
            // Połączenie w wątku głównym, jak z okna – nie zbiegnie się z „Połącz” użytkownika.
            let app = background.clone();
            let _ = background.run_on_main_thread(move || connect(&app, id));
        }
    };
    // Bez wątku – konta można połączyć ręcznie.
    if let Err(e) = std::thread::Builder::new()
        .name("wtyczki".into())
        .spawn(start)
    {
        eprintln!("Hejka IM: brak wątku wczytania wtyczek: {e}");
    }
}

/// Rozłącza konto (np. przed usunięciem).
pub fn disconnect(app: &AppHandle, account: AccountId) {
    if let Some(h) = app.state::<Net>().handle(account) {
        h.send(Command::Disconnect);
    }
}

/// Rozłącza konta sieci z wtyczki `plugin` (wyłączona, usunięta, zmienione uprawnienia –
/// nowe zasady obowiązują od kolejnego połączenia).
pub fn disconnect_protocol(app: &AppHandle, plugin: &str) {
    crate::account_windows::close_plugin(app, plugin);
    let state = app.state::<AppState>();
    for id in state.account_ids() {
        if state
            .account_with_password(id)
            .is_some_and(|(a, _)| a.protocol.as_deref() == Some(plugin))
        {
            disconnect(app, id);
        }
    }
}

/// Łączy od nowa połączone (i łączące się) konta sieci z wtyczki `plugin`: sesja wczytuje moduł
/// wtyczki przy łączeniu, więc po instalacji nowej wersji stara sesja działałaby na starym module –
/// polecenia nowej wersji (np. działania na stronie wtyczki) trafiałyby w próżnię.
pub fn reconnect_protocol(app: &AppHandle, plugin: &str) {
    let state = app.state::<AppState>();
    let net = app.state::<Net>();
    for id in state.account_ids() {
        let ours = state
            .account_with_password(id)
            .is_some_and(|(a, _)| a.protocol.as_deref() == Some(plugin));
        if ours && net.handle(id).is_some() {
            reconnect(app, id);
        }
    }
}

/// Łączy konto, a połączone (i łączące się) – od nowa.
pub fn reconnect(app: &AppHandle, id: AccountId) {
    let net = app.state::<Net>();
    // Znacznik przed rozłączeniem: koniec sesji (pętla zdarzeń w `connect`) łączy od nowa.
    lock(&net.reconnect).insert(id);
    match net.handle(id) {
        Some(h) => {
            h.send(Command::Disconnect);
        }
        // Sesji nie ma albo skończyła się w międzyczasie – znacznika nikt już nie zdejmie.
        None => {
            if lock(&net.reconnect).remove(&id) {
                connect(app, id);
            }
        }
    }
}

/// Polecenie dla sesji kont sieci z wtyczki `plugin` (wszystkich albo jednego – `account`);
/// zwraca liczbę sesji, które je dostały (konta połączone albo łączące się).
pub fn protocol_send(
    app: &AppHandle,
    plugin: &str,
    account: Option<AccountId>,
    cmd: &Command,
) -> usize {
    let state = app.state::<AppState>();
    let net = app.state::<Net>();
    let mut sent = 0;
    for id in state.account_ids() {
        if account.is_some_and(|a| a != id) {
            continue;
        }
        let ours = state
            .account_with_password(id)
            .is_some_and(|(a, _)| a.protocol.as_deref() == Some(plugin));
        if ours && net.handle(id).is_some_and(|h| h.send(cmd.clone())) {
            sent += 1;
        }
    }
    sent
}

/// Filtry wtyczek przed wyświetleniem (API 2): treść przychodzących wierszy rozmów i pokojów
/// (bez historii i komunikatów programu) po zmianach wtyczek trafia do okna, powiadomień i modelu;
/// archiwum ma już oryginał. Bez filtrów – bez czekania.
async fn filter_display(app: &AppHandle, account: AccountId, mut ui: Vec<Ui>) -> Vec<Ui> {
    for u in &mut ui {
        let Ui::ChatLine { jid, line, .. } = u else {
            continue;
        };
        if !line.incoming || line.system || line.history || line.body.is_empty() {
            continue;
        }
        // Wiersz z samym plikiem nie ma tekstu do zmiany.
        if hejka_core::media::MediaMark::parse(&line.body).is_some() {
            continue;
        }
        let room = app.state::<Net>().model().is_room(account, jid);
        let info = serde_json::json!({
            "account": account.0, "jid": jid, "room": room,
            "nick": if room { Some(line.resource.as_str()) } else { None },
        });
        let body = line.body.clone();
        if let crate::plugins::Filtered::Body(new) =
            crate::plugins::filter(app, crate::plugins::Phase::Display, info, body).await
            && new != line.body
        {
            app.state::<Net>()
                .model()
                .change_line_by_id(account, jid, line.id, |l| {
                    l.body.clone_from(&new);
                    l.styles.clear();
                });
            // Pozycje stylów dotyczyły poprzedniej treści.
            line.body = new;
            line.styles.clear();
        }
    }
    ui
}

/// Odświeżenie list i liczników raz na serię zmian stanów rozmów.
fn schedule_touch(app: &AppHandle) {
    use std::sync::atomic::{AtomicBool, Ordering};

    static PENDING: AtomicBool = AtomicBool::new(false);
    if PENDING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        PENDING.store(false, Ordering::SeqCst);
        crate::recent::touch(&app);
    });
}

/// Grupuje częste zmiany listy kontaktów (np. przy logowaniu do Discorda), żeby nie zalewać UI.
fn schedule_roster_changed(app: &AppHandle) {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    static ROSTER_PENDING: AtomicBool = AtomicBool::new(false);
    if ROSTER_PENDING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(60)).await;
        ROSTER_PENDING.store(false, Ordering::SeqCst);
        let _ = app.emit("roster-changed", ());
    });
}

/// Zdarzenia modelu → zdarzenia Tauri dla okien.
pub(crate) fn emit(app: &AppHandle, ui: Vec<Ui>) {
    for u in ui {
        let _ = match u {
            Ui::RosterChanged => {
                schedule_roster_changed(app);
                Ok(())
            }
            Ui::ContactOnline { account, jid } => {
                crate::addons::play(app, "contact_online");
                crate::services::online_popup(app, account, &jid);
                Ok(())
            }
            Ui::Service { account, event } => {
                crate::services::emit(app, account, *event);
                Ok(())
            }
            Ui::Files { account, event } => {
                crate::files::on_event(app, account, *event);
                Ok(())
            }
            Ui::Calls { account, event } => {
                crate::calls::on_event(app, account, *event);
                Ok(())
            }
            Ui::AccountsChanged => {
                crate::tray::refresh(app);
                let status = crate::platform::background_text(
                    app.state::<Net>().model().background_states(),
                );
                crate::platform::set_background_connection(app, status);
                app.emit("accounts-changed", ())
            }
            Ui::ChatLine {
                account,
                jid,
                line,
                open,
            } => {
                // `silent` (sieć wtyczki, np. wyciszona rozmowa) – bez dźwięku, dymka i okna.
                if !line.system && !line.history && line.incoming && !line.silent {
                    let room = app.state::<Net>().model().is_room(AccountId(account), &jid);
                    // Telefon: pokój otwarty w tle (widok rozmów zamknięty) odzywa się tylko przy wzmiance.
                    let quiet = cfg!(mobile)
                        && room
                        && !crate::platform::is_open(app, "chat")
                        && !app.state::<Net>().model().mentions_me(
                            AccountId(account),
                            &jid,
                            &line.body,
                        );
                    if !quiet {
                        crate::addons::play(
                            app,
                            match (room, open) {
                                (true, _) => "room_in",
                                (false, true) => "message_first",
                                (false, false) => "message_in",
                            },
                        );
                    }
                    if !room {
                        let shown = hejka_core::format::hidden(&line.body, &line.styles);
                        crate::services::message_popup(app, account, &jid, &shown);
                        // Znacznik pliku to wewnętrzny zapis programu – wtyczki go nie dostają.
                        if hejka_core::media::MediaMark::parse(&line.body).is_none() {
                            crate::plugins::message_in(app, account, &jid, &line.body);
                        }
                    }
                }
                if !line.system
                    && !line.history
                    && hejka_core::media::MediaMark::parse(&line.body).is_none()
                    && app.state::<Net>().model().is_room(AccountId(account), &jid)
                {
                    crate::plugins::room_message(
                        app,
                        account,
                        &jid,
                        &line.resource,
                        &line.body,
                        line.incoming,
                    );
                }
                // Telefon: wiadomość w pokoju nie otwiera widoku rozmów – pokoje zostają otwarte w tle.
                let room_behind = cfg!(mobile)
                    && !crate::platform::is_open(app, "chat")
                    && app.state::<Net>().model().is_room(AccountId(account), &jid);
                let focus =
                    !room_behind && app.state::<AppState>().chat_settings().focus_on_message;
                // Wiersz wysłany (np. kopia z innego połączenia) okno otwiera tylko z `open`.
                if open || (line.incoming && !line.silent && !crate::platform::is_open(app, "chat"))
                {
                    open_chat_window(app, focus && line.incoming);
                }
                app.emit("chat-line", ChatLinePayload { account, jid, line })
            }
            Ui::ChatState {
                account,
                jid,
                state,
            } => {
                if app.state::<AppState>().chat_settings().show_typing {
                    app.emit(
                        "chat-state",
                        ChatStatePayload {
                            account,
                            jid,
                            state,
                        },
                    )
                } else {
                    Ok(())
                }
            }
            Ui::RoomTyping {
                account,
                room,
                nick,
                typing,
            } => {
                if app.state::<AppState>().chat_settings().show_typing {
                    crate::platform::emit_to(
                        app,
                        "chat",
                        "room-typing",
                        serde_json::json!({ "account": account, "room": room, "nick": nick, "typing": typing }),
                    )
                } else {
                    Ok(())
                }
            }
            Ui::Delivered { account, jid, line } => crate::platform::emit_to(
                app,
                "chat",
                "chat-delivered",
                DeliveredPayload { account, jid, line },
            ),
            Ui::Displayed {
                account,
                jid,
                lines,
            } => crate::platform::emit_to(
                app,
                "chat",
                "chat-displayed",
                DisplayedPayload {
                    account,
                    jid,
                    lines,
                },
            ),
            Ui::LineChanged { account, jid, line } => crate::platform::emit_to(
                app,
                "chat",
                "chat-line-changed",
                LinePayload { account, jid, line },
            ),
            Ui::LinesMerged { account, jid, .. } => crate::platform::emit_to(
                app,
                "chat",
                "chat-lines-merged",
                AuthPayload { account, jid },
            ),
            Ui::LinesRemoved {
                account,
                jid,
                lines,
            } => crate::platform::emit_to(
                app,
                "chat",
                "chat-lines-removed",
                DisplayedPayload {
                    account,
                    jid,
                    lines,
                },
            ),
            Ui::Attention { account, jid } => {
                crate::addons::play(app, "attention");
                let name = app
                    .state::<Net>()
                    .model()
                    .roster
                    .display_name(AccountId(account), &jid);
                crate::services::popup(
                    app,
                    &name,
                    &hejka_core::i18n::tr(crate::model::ATTENTION_IN),
                    Some((account, jid.clone())),
                );
                if !crate::platform::is_open(app, "chat") {
                    open_chat_window(app, false);
                }
                crate::platform::request_attention(app, "chat");
                crate::platform::emit_to(
                    app,
                    "chat",
                    "chat-attention",
                    AuthPayload { account, jid },
                )
            }
            Ui::AuthRequest { account, jid, nick } => {
                crate::addons::play(app, "auth_request");
                let who = match &nick {
                    Some(n) => format!("{n} ({jid})"),
                    None => jid.clone(),
                };
                // Komputer: osobne okienko próśb (`prompts.rs`) zamiast dymka; telefon – dymek i karta
                // w oknie głównym.
                if crate::prompts::separate() {
                    crate::prompts::show(app, crate::prompts::AUTH);
                } else {
                    crate::services::popup(app, &tr!("Prośba o autoryzację"), &who, None);
                }
                app.emit("auth-request", AuthRequestPayload { account, jid, nick })
            }
            Ui::Notice(text) => app.emit("notice", text),
            Ui::Suggestions {
                account,
                request,
                items,
            } => app.emit(
                "chat-suggestions",
                serde_json::json!({ "account": account, "request": request, "items": items }),
            ),
            Ui::VCard { account, jid, card } => {
                crate::platform::emit_to(app, "vcard", "vcard", VCardPayload { account, jid, card })
            }
            Ui::VCardPhoto {
                account,
                jid,
                index,
                label,
                data,
            } => {
                let Some(kind) = hejka_core::media::sniff(&data) else {
                    return;
                };
                let src = format!("data:{};base64,{}", kind.mime(), crate::files::b64(&data));
                crate::platform::emit_to(
                    app,
                    "vcard",
                    "vcard-photo",
                    serde_json::json!({ "account": account, "jid": jid, "index": index,
                        "label": label, "src": src }),
                )
            }
            Ui::VCardSaved { account } => {
                let _ = app.emit("notice", tr!("Wizytówka została zapisana na serwerze."));
                crate::platform::emit_to(app, "vcard", "vcard-saved", account)
            }
            Ui::BlocklistChanged { account } => app.emit("blocklist-changed", account),
            Ui::ChannelsChanged { account } => app.emit("channels-changed", account),
            Ui::ChatEncryption { account, jid } => crate::platform::emit_to(
                app,
                "chat",
                "chat-encryption",
                serde_json::json!({ "account": account, "jid": jid }),
            ),
            Ui::ReadElsewhere { account, jid } => {
                // Powiadomienie systemu o rozmowie przeczytanej w innym programie też znika (telefon).
                crate::platform::message_seen(app, account, &jid);
                crate::platform::emit_to(app, "chat", "chat-tabs-changed", ())
            }
            u @ (Ui::RoomJoined { .. }
            | Ui::RoomChanged { .. }
            | Ui::RoomConfig { .. }
            | Ui::RoomConfigSaved { .. }
            | Ui::RoomAffiliations { .. }
            | Ui::RoomInvitation { .. }
            | Ui::RoomPassword { .. }) => crate::rooms::emit(app, u),
            Ui::Xml {
                account,
                incoming,
                xml,
            } => crate::platform::emit_to(
                app,
                "console",
                "console-xml",
                XmlPayload {
                    account,
                    incoming,
                    xml,
                    time: now(),
                },
            ),
        };
    }
}

#[derive(Clone, Serialize)]
struct ChatLinePayload {
    account: u32,
    jid: String,
    line: ChatLine,
}

#[derive(Clone, Serialize)]
struct ChatStatePayload {
    account: u32,
    jid: String,
    state: ChatState,
}

#[derive(Clone, Serialize)]
struct VCardPayload {
    account: u32,
    jid: Option<String>,
    card: Box<hejka_core::vcard::VCard>,
}

#[derive(Clone, Serialize)]
struct XmlPayload {
    account: u32,
    incoming: bool,
    xml: String,
    time: i64,
}

#[derive(Clone, Serialize)]
struct LinePayload {
    account: u32,
    jid: String,
    line: ChatLine,
}

#[derive(Clone, Serialize)]
struct DeliveredPayload {
    account: u32,
    jid: String,
    line: u64,
}

/// Wiersze przeczytane przez rozmówcę (jeden znacznik potwierdza też wcześniejsze).
#[derive(Clone, Serialize)]
struct DisplayedPayload {
    account: u32,
    jid: String,
    lines: Vec<u64>,
}

#[derive(Clone, Serialize)]
struct AuthPayload {
    account: u32,
    jid: String,
}

/// Prośba o autoryzację; `nick` – pseudonim podany w prośbie.
#[derive(Clone, Serialize)]
struct AuthRequestPayload {
    account: u32,
    jid: String,
    nick: Option<String>,
}

/// Okno rozmów (jedno, z zakładkami), domyślnie 460×336 jak we wzorze.
pub(crate) fn open_chat_window(app: &AppHandle, focus: bool) {
    let win = crate::platform::Win {
        label: "chat",
        title: &tr!("Rozmowa"),
        url: "chat.html".into(),
        size: (460.0, 336.0),
        min_size: (300.0, 200.0),
    };
    if let Err(e) = crate::platform::open(app, win, focus) {
        let _ = app.emit(
            "notice",
            tr!("Nie można otworzyć okna rozmów: {error}", error = e),
        );
    }
}

// ---------------------------------------------------------------- walidacja argumentów

pub(crate) fn account_id(state: &AppState, id: u32) -> Result<AccountId, String> {
    let id = AccountId(id);
    state
        .account_with_password(id)
        .map(|_| id)
        .ok_or_else(|| tr!("Nie ma takiego konta"))
}

pub(crate) fn bare_jid(jid: &str) -> Result<String, String> {
    hejka_core::jid::normalize_bare(jid).map_err(|e| e.to_string())
}

/// Rozmówca: adres bez zasobu albo uczestnik pokoju „pokój/pseudonim” (wiadomość prywatna).
pub(crate) fn peer_jid(jid: &str) -> Result<String, String> {
    match jid.trim().split_once('/') {
        None => bare_jid(jid),
        Some((bare, nick)) => {
            let bare = bare_jid(bare)?;
            hejka_core::jid::check_resource(nick).map_err(|e| e.to_string())?;
            Ok(format!("{bare}/{nick}"))
        }
    }
}

pub(crate) fn group_name(name: &str) -> Result<String, String> {
    let name = contact::clean_text(name, contact::MAX_NAME);
    if name.is_empty() {
        return Err(tr!("Podaj nazwę grupy"));
    }
    Ok(name)
}

// ---------------------------------------------------------------- komendy: lista i stany

/// Lista kontaktów do okna listy; `all` – także rozłączeni i grupy „tylko dostępni” (wybór kontaktu na
/// telefonie, etap 12d R1), niezależnie od ustawienia „Pokazuj rozłączonych”.
#[tauri::command]
pub fn roster_view(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
    filter: Option<String>,
    all: Option<bool>,
) -> Vec<GroupView> {
    let all = all.unwrap_or(false);
    let s = state.settings();
    let account_groups = if s.net_groups {
        let logins: BTreeMap<u32, String> = state
            .accounts()
            .into_iter()
            .map(|a| {
                (
                    a.id,
                    a.jid
                        .rsplit_once('@')
                        .map_or(a.jid.clone(), |(l, _)| l.to_owned()),
                )
            })
            .collect();
        net_group_names(&account_nets(&app), &logins)
    } else {
        BTreeMap::new()
    };
    let filter: Option<String> = filter.map(|f| f.chars().take(256).collect());
    let opts = ViewOptions {
        show_offline: s.show_offline || all,
        sort: &s.sort,
        group_order: &s.group_order,
        collapsed: &s.collapsed_groups,
        online_groups: if all { &[] } else { &s.online_groups },
        extra_groups: &s.extra_groups,
        filter: filter.as_deref(),
        vip: &s.marks.vip,
        always_visible: &s.marks.always_visible,
        notify_online: &s.marks.notify_online,
        unread: None,
        account_groups: Some(&account_groups),
    };
    let model = net.model();
    let unread: BTreeMap<(u32, String), u32> = model
        .recent
        .all()
        .into_iter()
        .filter(|(_, e)| e.unread > 0)
        .map(|(a, e)| ((a.0, e.jid.clone()), e.unread))
        .collect();
    model.roster.view(&ViewOptions {
        unread: Some(&unread),
        ..opts
    })
}

/// Grupy kont sieci z dodatków (etap 12a, `net_groups`): nazwa sieci, a przy kilku kontach tej sieci
/// – „Sieć (login)”. `nets` – konto → (domena, nazwa sieci), `logins` – konto → login.
fn net_group_names(
    nets: &BTreeMap<u32, (String, String)>,
    logins: &BTreeMap<u32, String>,
) -> BTreeMap<u32, String> {
    nets.iter()
        .map(|(id, (domain, name))| {
            let many = nets.values().filter(|(d, _)| d == domain).count() > 1;
            let login = logins.get(id).map_or("", String::as_str);
            let label = if many && !login.is_empty() {
                format!("{name} ({login})")
            } else {
                name.clone()
            };
            (*id, label)
        })
        .collect()
}

#[derive(Serialize)]
pub struct AccountStatus {
    id: u32,
    jid: String,
    conn: ConnState,
    /// Stan i opis tego konta (wybrany dla niego albo wspólny).
    own: Availability,
    status: String,
    /// Stan wybrany osobno dla tego konta (menu konta na pasku stanu).
    custom: bool,
    /// Inne połączenia tego konta (zasoby).
    resources: Vec<OwnResource>,
    /// Sieć z wtyczki (np. „gg”); brak – konto Jabber.
    #[serde(skip_serializing_if = "Option::is_none")]
    protocol: Option<String>,
}

#[derive(Serialize)]
pub struct OwnResource {
    resource: String,
    availability: Availability,
    status: String,
}

#[derive(Serialize)]
pub struct Overview {
    accounts: Vec<AccountStatus>,
    own: Availability,
    status: String,
    /// Stan zbiorczy połączonych kont (karta „Ja”).
    combined: Availability,
    groups: Vec<String>,
    auth_requests: Vec<AuthRequestPayload>,
    /// Zablokowani według konta.
    blocked: BTreeMap<u32, Vec<String>>,
}

#[tauri::command]
pub fn overview(state: State<'_, AppState>, net: State<'_, Net>) -> Overview {
    let model = net.model();
    let accounts = state
        .accounts()
        .into_iter()
        .map(|a| AccountStatus {
            own: model.own_of(AccountId(a.id)).0,
            status: model.own_of(AccountId(a.id)).1,
            custom: model.own_by.contains_key(&AccountId(a.id)),
            resources: model
                .own_resources
                .get(&AccountId(a.id))
                .map(|l| {
                    l.iter()
                        .map(|(r, (availability, status))| OwnResource {
                            resource: r.clone(),
                            availability: *availability,
                            status: status.clone(),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            conn: model
                .conn
                .get(&AccountId(a.id))
                .cloned()
                .unwrap_or_default(),
            id: a.id,
            jid: a.jid,
            protocol: a.protocol,
        })
        .collect();
    let mut groups = model.roster.groups();
    for g in state.settings().extra_groups {
        if !groups.contains(&g) {
            groups.push(g);
        }
    }
    groups.retain(|g| g != STRANGERS);
    Overview {
        accounts,
        own: model.own.0,
        status: model.own.1.clone(),
        combined: model.combined_own(),
        groups,
        blocked: model
            .blocked
            .iter()
            .map(|(a, l)| (a.0, l.iter().cloned().collect()))
            .collect(),
        auth_requests: model
            .auth_requests
            .iter()
            .map(|(a, j, n)| AuthRequestPayload {
                account: a.0,
                jid: j.clone(),
                nick: n.clone(),
            })
            .collect(),
    }
}

/// Stan jednego konta (menu konta na pasku stanu): od teraz konto nie idzie za makrem stanów,
/// dopóki makro nie zostanie użyte ponownie. „Rozłączony” rozłącza tylko to konto. Opis
/// przechodzi przez filtry wtyczek (API 3, `hejka.filter("status")`).
#[tauri::command]
pub async fn account_presence_set(
    app: AppHandle,
    id: u32,
    availability: Availability,
    status: String,
) -> Result<(), String> {
    account_id(&app.state::<AppState>(), id)?;
    let status =
        crate::plugins::filter_status(&app, Some(id), availability, contact::clean_status(&status))
            .await;
    account_presence_apply(&app, id, availability, status)
}

/// Stan jednego konta bez filtrów opisu (także akcja `set-status` wtyczki).
pub(crate) fn account_presence_apply(
    app: &AppHandle,
    id: u32,
    availability: Availability,
    status: String,
) -> Result<(), String> {
    let app = app.clone();
    let account = account_id(&app.state::<AppState>(), id)?;
    if availability == Availability::Invisible && !crate::protocols::has_invisible(&app, account) {
        return Err(tr!("Ta sieć nie ma stanu „Niewidoczny”"));
    }
    let status = contact::clean_status(&status);
    crate::services::remember_status(&app.state::<AppState>(), &status);
    let net = app.state::<Net>();
    net.model()
        .own_by
        .insert(account, (availability, status.clone()));
    match net.handle(account) {
        Some(h) => {
            h.send(Command::SetPresence {
                availability,
                status: status.clone(),
            });
        }
        None if availability != Availability::Unavailable => connect(&app, account),
        None => {}
    }
    crate::tray::refresh(&app);
    let _ = app.emit("accounts-changed", ());
    crate::plugins::own_status(&app, Some(id), availability, &status);
    Ok(())
}

/// Stan własny dla wszystkich kont (jak makro stanów wzoru). „Rozłączony” rozłącza wszystkie.
/// Opis przechodzi przez filtry wtyczek (API 3, `hejka.filter("status")`).
#[tauri::command]
pub async fn presence_set(app: AppHandle, availability: Availability, status: String) {
    if availability != Availability::Invisible {
        let status =
            crate::plugins::filter_status(&app, None, availability, contact::clean_status(&status))
                .await;
        presence_apply(&app, availability, status);
    } else {
        presence_apply(&app, availability, status);
    }
}

/// Stan wszystkich kont bez filtrów opisu (także akcja `set-status` wtyczki).
pub(crate) fn presence_apply(app: &AppHandle, availability: Availability, status: String) {
    let app = app.clone();
    // „Niewidoczny” to stan jednego konta sieci z wtyczki (menu konta), nie wszystkich kont.
    if availability == Availability::Invisible {
        let _ = app.emit(
            "notice",
            tr!("Stan „Niewidoczny” wybierz w menu konta tej sieci."),
        );
        return;
    }
    let status = contact::clean_status(&status);
    crate::services::remember_status(&app.state::<AppState>(), &status);
    let net = app.state::<Net>();
    {
        let mut model = net.model();
        model.own = (availability, status.clone());
        // Makro stanów obejmuje wszystkie konta – także te z osobno wybranym stanem.
        model.own_by.clear();
    }
    let ids = app.state::<AppState>().account_ids();
    for id in ids {
        match net.handle(id) {
            Some(h) => {
                h.send(Command::SetPresence {
                    availability,
                    status: status.clone(),
                });
            }
            None if availability != Availability::Unavailable => connect(&app, id),
            None => {}
        }
    }
    crate::tray::refresh(&app);
    let _ = app.emit("accounts-changed", ());
    crate::plugins::own_status(&app, None, availability, &status);
}

/// Słuchany utwór z wtyczki (API 3, `now-playing`) na połączonych kontach Jabber.
pub(crate) fn publish_tune(app: &AppHandle, tune: Option<hejka_xmpp::Tune>) {
    let state = app.state::<AppState>();
    let net = app.state::<Net>();
    for id in state.account_ids() {
        if state
            .account_with_password(id)
            .is_some_and(|(a, _)| a.protocol.is_some())
        {
            continue;
        }
        if let Some(h) = net.handle(id) {
            h.send(Command::PublishTune(tune.clone()));
        }
    }
}

/// Autostan (Oddalony/Nieobecny po bezczynności i powrót): stan wspólny tylko dla połączonych kont
/// bez stanu wybranego osobno – stanów ustawionych ręcznie nie zmienia, rozłączonych kont nie łączy.
pub(crate) fn presence_set_auto(app: &AppHandle, availability: Availability, status: String) {
    let ids = app.state::<AppState>().account_ids();
    let net = app.state::<Net>();
    let targets: Vec<AccountId> = {
        let mut model = net.model();
        model.own = (availability, status.clone());
        ids.into_iter()
            .filter(|id| !model.own_by.contains_key(id))
            .collect()
    };
    for id in targets {
        if let Some(h) = net.handle(id) {
            h.send(Command::SetPresence {
                availability,
                status: status.clone(),
            });
        }
    }
    crate::tray::refresh(app);
    let _ = app.emit("accounts-changed", ());
    crate::plugins::own_status(app, None, availability, &status);
}

// ---------------------------------------------------------------- komendy: kontakty

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn contact_add(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
    name: Option<String>,
    group: Option<String>,
    invite: Option<bool>,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let jid = bare_jid(&jid)?;
    let groups = group
        .map(|g| group_name(&g))
        .transpose()?
        .into_iter()
        .filter(|g| g != DEFAULT_GROUP)
        .collect();
    let protocol = crate::protocols::protocol_of(&app, account.0);
    let name = added_name(name, &jid, protocol.is_some());
    // Sieć z zaproszeniami (`invite`): dodanie z zaproszeniem – zdarzenie `contact-add` z `invite`.
    // Inne sieci pole pomijają (okno pokazuje je tylko dla sieci z `invite`).
    if invite == Some(true)
        && let Some((_, p)) = protocol
        && p.has("invite")
    {
        return net.send(
            account,
            crate::protocols::add_with_invite(jid, name, groups),
        );
    }
    net.send(account, Command::AddContact { jid, name, groups })
}

/// Nazwa nowego kontaktu: wpisana albo – w sieci z wtyczki (GG: `numer@gg`) – sam identyfikator
/// sprzed `@`, nie cały adres z domeną sieci.
fn added_name(name: Option<String>, jid: &str, plugin_net: bool) -> Option<String> {
    match name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()) {
        Some(n) => Some(n),
        None if plugin_net => jid.split_once('@').map(|(local, _)| local.to_owned()),
        None => None,
    }
}

/// Zmiana nazwy i grup kontaktu (przenieś do / skopiuj do / usuń z grupy).
#[tauri::command]
pub fn contact_update(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
    name: Option<String>,
    groups: Vec<String>,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let jid = bare_jid(&jid)?;
    let mut clean = Vec::new();
    for g in groups.iter().take(contact::MAX_GROUPS) {
        let g = group_name(g)?;
        if g != DEFAULT_GROUP && g != STRANGERS && !clean.contains(&g) {
            clean.push(g);
        }
    }
    net.send(
        account,
        Command::UpdateContact {
            jid,
            name,
            groups: clean,
        },
    )
}

#[tauri::command]
pub fn contact_remove(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let jid = bare_jid(&jid)?;
    // Nadawca spoza listy – tylko lokalnie.
    let stranger = net
        .model()
        .roster
        .get(account, &jid)
        .is_some_and(|c| c.groups.iter().any(|g| g == STRANGERS));
    if stranger {
        net.model().roster.remove(account, &jid);
        return Ok(());
    }
    net.send(account, Command::RemoveContact { jid })
}

#[tauri::command]
pub fn contact_request_auth(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    net.send(
        account,
        Command::RequestAuthorization {
            jid: bare_jid(&jid)?,
        },
    )
}

/// Odpowiedź na prośbę o autoryzację; `add_back` – dodaj też kontakt do swojej listy.
#[tauri::command]
pub fn auth_answer(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
    grant: bool,
    add_back: bool,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let jid = bare_jid(&jid)?;
    net.send(
        account,
        Command::Authorize {
            jid: jid.clone(),
            grant,
        },
    )?;
    // Pseudonim z prośby (XEP-0172) – nazwa kontaktu dodawanego w zamian.
    let nick = net.model().take_auth_request(account, &jid);
    let left = net.model().auth_requests.len();
    crate::prompts::auth_answered(&app, left);
    if grant && add_back && net.model().roster.get(account, &jid).is_none() {
        net.send(
            account,
            Command::AddContact {
                jid,
                name: nick,
                groups: Vec::new(),
            },
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------- komendy: grupy

fn settings_lists_rename(state: &AppState, old: &str, new: Option<&str>) -> Result<(), String> {
    let s = state.settings();
    let map = |list: Vec<String>| -> Vec<String> {
        list.into_iter()
            .filter_map(|g| {
                if g == old {
                    new.map(str::to_owned)
                } else {
                    Some(g)
                }
            })
            .collect()
    };
    state
        .update_settings(SettingsPatch {
            group_order: Some(map(s.group_order)),
            collapsed_groups: Some(map(s.collapsed_groups)),
            online_groups: Some(map(s.online_groups)),
            extra_groups: Some(map(s.extra_groups)),
            ..Default::default()
        })
        .map(|_| ())
}

#[tauri::command]
pub fn group_add(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
    name: String,
) -> Result<(), String> {
    let name = group_name(&name)?;
    let s = state.settings();
    if net.model().roster.groups().contains(&name) || s.extra_groups.contains(&name) {
        return Err(tr!("Grupa o tej nazwie już istnieje."));
    }
    let mut extra = s.extra_groups;
    extra.push(name);
    state.update_settings(SettingsPatch {
        extra_groups: Some(extra),
        ..Default::default()
    })?;
    let _ = app.emit("roster-changed", ());
    Ok(())
}

#[tauri::command]
pub fn group_collapse(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    collapsed: bool,
) -> Result<(), String> {
    let name = group_name(&name)?;
    let mut list = state.settings().collapsed_groups;
    list.retain(|g| *g != name);
    if collapsed {
        list.push(name);
    }
    state.update_settings(SettingsPatch {
        collapsed_groups: Some(list),
        ..Default::default()
    })?;
    let _ = app.emit("roster-changed", ());
    Ok(())
}

/// Przełącznik w nagłówku grupy „Pokaż/Ukryj kontakty rozłączone” (wzór: `CC_EXECVIS`): `online_only` –
/// w grupie tylko dostępne kontakty. Zapamiętany w ustawieniach (`online_groups`).
#[tauri::command]
pub fn group_online_only(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    online_only: bool,
) -> Result<(), String> {
    let name = group_name(&name)?;
    let mut list = state.settings().online_groups;
    list.retain(|g| *g != name);
    if online_only {
        list.push(name);
    }
    state.update_settings(SettingsPatch {
        online_groups: Some(list),
        ..Default::default()
    })?;
    let _ = app.emit("roster-changed", ());
    Ok(())
}

/// Zmiana nazwy grupy: każdy kontakt grupy dostaje nową nazwę na serwerze.
#[tauri::command]
pub fn group_rename(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
    old: String,
    new: String,
    merge: Option<bool>,
) -> Result<(), String> {
    let new = group_name(&new)?;
    if new == old {
        return Ok(());
    }
    if old == STRANGERS || new == STRANGERS {
        return Err(tr!("Tej grupy nie można zmienić"));
    }
    // Nazwa istniejącej grupy – scalenie tylko na wyraźne życzenie (okno pyta).
    let exists =
        net.model().roster.groups().contains(&new) || state.settings().extra_groups.contains(&new);
    if exists && merge != Some(true) {
        return Err(tr!("Grupa o tej nazwie już istnieje."));
    }
    let members = net.model().roster.members(&old);
    for (account, c) in &members {
        let mut groups: Vec<String> = c.groups.iter().filter(|g| **g != old).cloned().collect();
        if !groups.contains(&new) {
            groups.push(new.clone());
        }
        net.send(
            *account,
            Command::UpdateContact {
                jid: c.jid.clone(),
                name: c.name.clone(),
                groups,
            },
        )?;
    }
    settings_lists_rename(&state, &old, Some(&new))?;
    let _ = app.emit("roster-changed", ());
    Ok(())
}

/// Usunięcie grupy. `with_contacts` – kontakty tylko z tej grupy znikają z listy; pozostałe
/// tracą tę grupę.
#[tauri::command]
pub fn group_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
    name: String,
    with_contacts: bool,
) -> Result<(), String> {
    let members = net.model().roster.members(&name);
    for (account, _) in &members {
        if !matches!(
            net.model().conn.get(account),
            Some(ConnState::Online { .. })
        ) {
            return Err(tr!("Brak połączenia – grupa nie została usunięta"));
        }
    }
    for (account, c) in members {
        let rest: Vec<String> = c.groups.iter().filter(|g| **g != name).cloned().collect();
        let cmd = if rest.is_empty() && with_contacts {
            Command::RemoveContact { jid: c.jid }
        } else {
            Command::UpdateContact {
                jid: c.jid,
                name: c.name,
                groups: rest,
            }
        };
        net.send(account, cmd)?;
    }
    settings_lists_rename(&state, &name, None)?;
    let _ = app.emit("roster-changed", ());
    Ok(())
}

/// Wiadomość do wszystkich kontaktów grupy. Zwraca opis wyniku do pokazania.
#[tauri::command]
pub fn group_message(
    app: AppHandle,
    archive: bool,
    net: State<'_, Net>,
    groups: Vec<String>,
    body: String,
) -> Result<String, String> {
    let (body, truncated) = contact::clean_message(&body);
    if body.trim().is_empty() {
        return Err(tr!("Pusta wiadomość"));
    }
    if truncated {
        return Err(tr!("Wiadomość jest za długa"));
    }
    let mut targets: Vec<(AccountId, String)> = Vec::new();
    for g in groups.iter().take(contact::MAX_GROUPS) {
        for (a, c) in net.model().roster.members(g) {
            if !targets.iter().any(|(ta, tj)| *ta == a && *tj == c.jid) {
                targets.push((a, c.jid));
            }
        }
    }
    Ok(message_many(&app, &net, targets, &body, archive))
}

/// Wiadomość do zaznaczonych kontaktów (etap 12a; wzór: „Wyślij do grupy”). Do
/// [`crate::batch::MAX_BATCH`] kontaktów, adresy sprawdzane.
#[tauri::command]
pub fn contacts_message(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
    targets: Vec<crate::batch::Target>,
    body: String,
    archive: bool,
) -> Result<String, String> {
    if targets.is_empty() || targets.len() > crate::batch::MAX_BATCH {
        return Err(tr!(
            "Zaznacz od 1 do {max} kontaktów",
            max = crate::batch::MAX_BATCH
        ));
    }
    let (body, truncated) = contact::clean_message(&body);
    if body.trim().is_empty() {
        return Err(tr!("Pusta wiadomość"));
    }
    if truncated {
        return Err(tr!("Wiadomość jest za długa"));
    }
    let mut list: Vec<(AccountId, String)> = Vec::new();
    for t in &targets {
        let pair = (account_id(&state, t.account)?, bare_jid(&t.jid)?);
        if !list.contains(&pair) {
            list.push(pair);
        }
    }
    Ok(message_many(&app, &net, list, &body, archive))
}

/// Ta sama wiadomość do wielu kontaktów; opis wyniku.
fn message_many(
    app: &AppHandle,
    net: &Net,
    targets: Vec<(AccountId, String)>,
    body: &str,
    archive: bool,
) -> String {
    let body = body.to_owned();
    let (mut sent, mut failed) = (0usize, 0usize);
    for (account, jid) in targets {
        if net
            .send(
                account,
                Command::SendMessage {
                    to: jid.clone(),
                    body: body.clone(),
                    id: None,
                },
            )
            .is_ok()
        {
            if archive {
                let line = ChatLine {
                    id: 0,
                    time: now(),
                    incoming: false,
                    body: body.clone(),
                    resource: String::new(),
                    history: false,
                    system: false,
                    ..Default::default()
                };
                archive_line(app, account, &jid, Kind::Chat, &line);
            }
            sent += 1;
        } else {
            failed += 1;
        }
    }
    if failed == 0 {
        tr!(
            "Wiadomość została wysłana poprawnie do: {sent} kontaktów.",
            sent = sent
        )
    } else {
        tr!(
            "Wiadomość wysłano do: {sent} kontaktów; do {failed} nie dotarła z powodu braku połączenia.",
            sent = sent,
            failed = failed
        )
    }
}

// ---------------------------------------------------------------- komendy: rozmowy

#[derive(Serialize)]
pub struct ChatView {
    account: u32,
    jid: String,
    name: String,
    availability: Availability,
    status: String,
    unread: usize,
    /// Pokój z nowymi wiadomościami bez wzmianki (sam znak, bez liczby).
    fresh: bool,
    /// Pierwszy nieprzeczytany wiersz – kreska „Nowe wiadomości” (0 – brak).
    first_unread: u64,
    typing: Option<ChatState>,
    lines: Vec<ChatLine>,
    room: Option<crate::model::RoomState>,
    /// Konferencja sieci z wtyczki: domena sieci (ikony stanów uczestników, okno bez tematu).
    #[serde(skip_serializing_if = "Option::is_none")]
    net: Option<String>,
    /// Konferencja sieci z wtyczki: nazwy uczestników z listy kontaktów (pseudonim to login).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    names: BTreeMap<String, String>,
    /// Rozmówca spoza listy kontaktów (nie pokój, nie inne połączenie własnego konta) – okno
    /// pokazuje plakietkę „Dodaj kontakt”.
    stranger: bool,
    /// Nie można odpisać (`reply: false` ostatniej wiadomości sieci wtyczki, od 0.9.21).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    no_reply: bool,
}

/// Najwięcej uczestników w nazwie konferencji sieci z wtyczki (reszta – „…”).
const ROOM_NAME_PEOPLE: usize = 3;

/// Nazwy uczestników konferencji sieci `net` (pseudonim = login kontaktu) z listy kontaktów konta;
/// bez nazwy na liście – brak wpisu (okno pokazuje login).
fn room_names(
    model: &Model,
    account: AccountId,
    net: &str,
    room: &RoomState,
) -> BTreeMap<String, String> {
    room.occupants
        .keys()
        .filter(|nick| **nick != room.nick)
        .filter_map(|nick| {
            let jid = format!("{nick}@{net}");
            let name = model.roster.display_name(account, &jid);
            (name != jid).then(|| (nick.clone(), name))
        })
        .collect()
}

/// Nazwa konferencji sieci z wtyczki bez tematu: uczestnicy poza nami (nazwy z listy albo loginy).
fn room_people(room: &RoomState, names: &BTreeMap<String, String>) -> Option<String> {
    let people: Vec<&str> = room
        .occupants
        .keys()
        .filter(|nick| **nick != room.nick)
        .map(|nick| names.get(nick).map_or(nick.as_str(), String::as_str))
        .collect();
    let mut text = people
        .iter()
        .take(ROOM_NAME_PEOPLE)
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    if people.len() > ROOM_NAME_PEOPLE {
        text.push_str(", …");
    }
    (!text.is_empty()).then_some(text)
}

/// Sieci kont z wtyczek protokołowych: konto → (domena sieci z adresu konta, `numer@gg` → `gg`;
/// nazwa sieci z opisu wtyczki, bez wtyczki – domena).
pub fn account_nets(app: &AppHandle) -> BTreeMap<u32, (String, String)> {
    let protocols = app.state::<crate::plugins::Plugins>().protocols();
    app.state::<AppState>()
        .accounts()
        .into_iter()
        .filter_map(|a| {
            let plugin = a.protocol.as_ref()?;
            let domain = a.jid.rsplit_once('@')?.1.to_owned();
            let name = protocols
                .iter()
                .find(|(id, _, _)| id == plugin)
                .map_or_else(|| domain.clone(), |(_, _, p)| p.name.clone());
            Some((a.id, (domain, name)))
        })
        .collect()
}

/// Tytuł konferencji sieci wtyczki (jak na karcie rozmowy); bez tytułu – jej numer.
pub fn room_title(model: &Model, account: AccountId, jid: &str) -> String {
    model
        .chats
        .iter()
        .find(|c| c.account == account.0 && c.jid == jid)
        .and_then(|c| c.room.as_ref())
        .map(|r| r.subject.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| jid.split('@').next().unwrap_or(jid).to_owned())
}

/// Nazwa pokoju w listach programu (ostatnie rozmowy, „Powiadomienia”, zamknięte zakładki).
/// Konferencja sieci z wtyczki (`…@rooms.<sieć>` konta tej sieci, `net` z [`account_nets`]) –
/// „Konferencja GG: uczestnicy” jak w tytule okna rozmów, a bez otwartej rozmowy (uczestnicy
/// nieznani) „Konferencja GG”; numer konferencji nic nie mówi. Pokój Jabbera – nazwa z adresu.
pub fn room_list_name(
    model: &Model,
    account: AccountId,
    jid: &str,
    net: Option<&(String, String)>,
) -> String {
    let local = jid.split('@').next().unwrap_or(jid);
    let Some((domain, name)) = net.filter(|(d, _)| {
        jid.rsplit_once('@')
            .is_some_and(|(_, x)| x.strip_prefix("rooms.") == Some(d.as_str()))
    }) else {
        return local.to_owned();
    };
    let room = model
        .chats
        .iter()
        .find(|c| c.account == account.0 && c.jid == jid)
        .and_then(|c| c.room.as_ref());
    // Kanał z tytułem od wtyczki – ta sama nazwa co w oknie rozmowy, nie lista uczestników.
    if let Some(r) = room.filter(|r| !r.subject.is_empty()) {
        return r.subject.clone();
    }
    let people = room.and_then(|r| room_people(r, &room_names(model, account, domain, r)));
    match people {
        Some(p) => tr!("Konferencja {name}: {people}", name = name, people = p),
        None => tr!("Konferencja {name}", name = name),
    }
}

/// Nazwa rozmówcy (nie pokoju) – ta sama w oknie rozmowy i w Historii: inne połączenie własnego
/// konta „zasób (moje połączenie)”, wiadomość prywatna z pokoju „pseudonim (pokój)”, kontakt – nazwa
/// z listy albo JID. `own_bare` – własny JID konta.
pub fn peer_name(model: &Model, account: AccountId, own_bare: Option<&str>, jid: &str) -> String {
    match jid.split_once('/') {
        Some((bare, r)) if Some(bare) == own_bare => {
            tr!("{resource} (moje połączenie)", resource = r)
        }
        Some((room, nick)) => format!("{nick} ({})", room.split('@').next().unwrap_or(room)),
        None => model.roster.display_name(account, jid),
    }
}

/// Rozmowa bez wierszy i uczestników (`chat_heads`): to, co zmienia lista kontaktów.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ChatHead {
    account: u32,
    jid: String,
    name: String,
    availability: Availability,
    status: String,
}

/// Nazwa i stan jednego pokoju (`room_state`), bez wierszy rozmowy.
#[derive(Debug, Serialize)]
pub struct RoomView {
    name: String,
    room: RoomState,
}

/// Domena sieci z wtyczki, gdy rozmowa jest konferencją tej sieci (`…@rooms.<sieć>`).
fn room_net<'a>(c: &Conversation, net: Option<&'a str>) -> Option<&'a str> {
    net.filter(|n| {
        c.room.is_some()
            && c.jid
                .rsplit_once('@')
                .is_some_and(|(_, d)| d.strip_prefix("rooms.") == Some(*n))
    })
}

/// Własny JID konta bez zasobu (konto połączone).
fn own_bare(model: &Model, account: AccountId) -> Option<&str> {
    match model.conn.get(&account) {
        Some(ConnState::Online { jid }) => jid.split('/').next(),
        _ => None,
    }
}

/// Nazwa, stan i opis rozmowy; `net` jak w [`chat_view`], `names` – nazwy uczestników konferencji.
fn chat_head(
    model: &Model,
    c: &Conversation,
    net: Option<&str>,
    names: &BTreeMap<String, String>,
) -> ChatHead {
    let account = AccountId(c.account);
    let room_net = room_net(c, net);
    let own_bare = own_bare(model, account);
    let (mut availability, mut status) = model.roster.presence(account, &c.jid);
    // Inne połączenie własnego konta („konto/zasób”): stan i opis tego połączenia.
    let own_resource = c
        .jid
        .split_once('/')
        .filter(|(bare, _)| c.room.is_none() && Some(*bare) == own_bare)
        .map(|(_, r)| r);
    if let Some(r) = own_resource {
        (availability, status) = model
            .own_resources
            .get(&account)
            .and_then(|l| l.get(r))
            .cloned()
            .unwrap_or((Availability::Unavailable, String::new()));
    }
    let name = match (&c.room, c.jid.split_once('/')) {
        (None, _) => peer_name(model, account, own_bare, &c.jid),
        // Pokój sieci dodatku: tytuł od wtyczki (np. „#pomoc – Linux PL”) zamiast numeru kanału.
        (Some(r), _) if !r.subject.is_empty() && room_net.is_some() => r.subject.clone(),
        (Some(r), _) if !r.subject.is_empty() => {
            format!(
                "{} ({})",
                c.jid.split('@').next().unwrap_or(&c.jid),
                r.subject
            )
        }
        (Some(r), _) => room_net
            .and_then(|_| room_people(r, names))
            .unwrap_or_else(|| c.jid.split('@').next().unwrap_or(&c.jid).to_owned()),
    };
    ChatHead {
        account: c.account,
        jid: c.jid.clone(),
        name,
        availability,
        status,
    }
}

/// Nazwy uczestników konferencji sieci z wtyczki (inna rozmowa – pusto).
fn chat_names(model: &Model, c: &Conversation, net: Option<&str>) -> BTreeMap<String, String> {
    match (&c.room, room_net(c, net)) {
        (Some(r), Some(n)) => room_names(model, AccountId(c.account), n, r),
        _ => BTreeMap::new(),
    }
}

/// `net` – domena sieci z wtyczki, gdy rozmowa należy do konta tej sieci.
fn chat_view(model: &Model, c: &Conversation, net: Option<&str>) -> ChatView {
    let account = AccountId(c.account);
    let names = chat_names(model, c, net);
    let ChatHead {
        name,
        availability,
        status,
        ..
    } = chat_head(model, c, net, &names);
    let room_net = room_net(c, net);
    let own_bare = own_bare(model, account);
    ChatView {
        account: c.account,
        jid: c.jid.clone(),
        name,
        availability,
        status,
        unread: c.unread,
        fresh: model.recent.get(account, &c.jid).is_some_and(|e| e.fresh),
        first_unread: c.first_unread,
        typing: c.typing,
        lines: c.lines.iter().cloned().collect(),
        room: c.room.clone(),
        net: room_net.map(str::to_owned),
        names,
        no_reply: c.no_reply,
        stranger: !c.no_reply
            && c.room.is_none()
            && !c.jid.contains('/')
            && Some(c.jid.as_str()) != own_bare
            && model
                .roster
                .get(account, &c.jid)
                .is_none_or(|x| x.groups.iter().any(|g| g == STRANGERS)),
    }
}

/// Widok rozmów dopiero się otworzy, a pokoje są już w modelu (telefon): wybrana rozmowa na koniec, bo strona
/// zaczyna od ostatniej – bez mignięcia innym pokojem.
fn raise_unseen(app: &AppHandle, account: AccountId, jid: &str) {
    if cfg!(mobile) && !crate::platform::is_open(app, "chat") {
        app.state::<Net>().model().raise_chat(account, jid);
    }
}

/// Otwiera rozmowę z kontaktem w oknie rozmów.
#[tauri::command]
pub async fn chat_open(app: AppHandle, account: u32, jid: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    let account = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    let fresh = !app
        .state::<Net>()
        .model()
        .chats
        .iter()
        .any(|c| c.account == account.0 && c.jid == jid);
    app.state::<Net>().model().open_chat(account, &jid);
    raise_unseen(&app, account, &jid);
    if fresh {
        load_history(&app, account, &jid);
    }
    open_chat_window(&app, true);
    let _ = app.emit(
        "chat-focus",
        AuthPayload {
            account: account.0,
            jid,
        },
    );
    tabs_changed(&app);
    crate::tray::refresh_closed(&app);
    Ok(())
}

/// Karta rozmowy na prośbę wtyczki (API 2, `tab-open` / `tab-focus`): rozmowę z kontaktem
/// otwiera, pokój – tylko gdy jego karta już jest. `focus` – karta wybrana i okno na wierzchu.
pub(crate) fn open_tab(
    app: &AppHandle,
    account: AccountId,
    jid: &str,
    focus: bool,
) -> Result<(), String> {
    let net = app.state::<Net>();
    let exists = net
        .model()
        .chats
        .iter()
        .any(|c| c.account == account.0 && c.jid == jid);
    if !exists {
        let bare = jid.split('/').next().unwrap_or(jid);
        if net.model().is_room(account, bare) {
            return Err(tr!("Rozmowę prywatną w pokoju otwiera okno pokoju"));
        }
        if jid.contains('/') {
            return Err(tr!("Kartę otworzysz dla kontaktu (adres bez zasobu)"));
        }
        net.model().open_chat(account, jid);
        load_history(app, account, jid);
    }
    raise_unseen(app, account, jid);
    open_chat_window(app, focus);
    if focus {
        let _ = app.emit(
            "chat-focus",
            AuthPayload {
                account: account.0,
                jid: jid.to_owned(),
            },
        );
    } else {
        let _ = crate::platform::emit_to(app, "chat", "chat-tabs-changed", ());
    }
    tabs_changed(app);
    Ok(())
}

/// Zamyka kartę na prośbę wtyczki (API 2, `tab-close`) – jak zamknięcie w oknie.
pub(crate) fn close_tab(app: &AppHandle, account: AccountId, jid: &str) -> Result<(), String> {
    let exists = app
        .state::<Net>()
        .model()
        .chats
        .iter()
        .any(|c| c.account == account.0 && c.jid == jid);
    if !exists {
        return Err(tr!("Nie ma takiej karty"));
    }
    close_chat_tab(app, account, jid);
    let _ = crate::platform::emit_to(
        app,
        "chat",
        "chat-tab-closed",
        AuthPayload {
            account: account.0,
            jid: jid.to_owned(),
        },
    );
    Ok(())
}

/// Drzewo kanałów konta sieci z wtyczki (funkcja `channels`, etap 12c); bez drzewa – pusta lista.
#[tauri::command]
pub fn channels_get(net: State<'_, Net>, account: u32) -> Vec<hejka_core::channels::Node> {
    net.model()
        .channels
        .get(&AccountId(account))
        .cloned()
        .unwrap_or_default()
}

/// Domeny sieci kont z wtyczek (`numer@gg` → `gg`) – konferencje tych sieci.
fn net_domains(state: &AppState) -> BTreeMap<u32, String> {
    state
        .accounts()
        .into_iter()
        .filter(|a| a.protocol.is_some())
        .filter_map(|a| Some((a.id, a.jid.rsplit_once('@')?.1.to_owned())))
        .collect()
}

/// Nazwy, stany i opisy otwartych rozmów – po zmianie listy kontaktów, bez wierszy i uczestników
/// (pełne `chat_list` przy wielu kartach to megabajty).
#[tauri::command]
pub fn chat_heads(state: State<'_, AppState>, net: State<'_, Net>) -> Vec<ChatHead> {
    let nets = net_domains(&state);
    let model = net.model();
    model
        .chats
        .iter()
        .map(|c| {
            let net = nets.get(&c.account).map(String::as_str);
            chat_head(&model, c, net, &chat_names(&model, c, net))
        })
        .collect()
}

/// Stan jednego otwartego pokoju (zdarzenie `room-changed`); bez karty pokoju – `None`.
#[tauri::command]
pub fn room_state(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    room: String,
) -> Result<Option<RoomView>, String> {
    let account = account_id(&state, account)?;
    let room = bare_jid(&room)?;
    let nets = net_domains(&state);
    let model = net.model();
    Ok(room_view(
        &model,
        account,
        &room,
        nets.get(&account.0).map(String::as_str),
    ))
}

fn room_view(model: &Model, account: AccountId, room: &str, net: Option<&str>) -> Option<RoomView> {
    let c = model
        .chats
        .iter()
        .find(|c| c.account == account.0 && c.jid == room)?;
    let state = c.room.clone()?;
    Some(RoomView {
        name: chat_head(model, c, net, &chat_names(model, c, net)).name,
        room: state,
    })
}

#[tauri::command]
pub fn chat_list(state: State<'_, AppState>, net: State<'_, Net>) -> Vec<ChatView> {
    let nets = net_domains(&state);
    let model = net.model();
    model
        .chats
        .iter()
        .map(|c| chat_view(&model, c, nets.get(&c.account).map(String::as_str)))
        .collect()
}

#[tauri::command]
pub async fn chat_send(
    app: AppHandle,
    account: u32,
    jid: String,
    body: String,
    reply: Option<u64>,
) -> Result<Option<ChatLine>, String> {
    let account = account_id(&app.state::<AppState>(), account)?;
    let jid = peer_jid(&jid)?;
    let (clean, truncated) = contact::clean_message(&body);
    if clean.trim().is_empty() {
        return Err(tr!("Pusta wiadomość"));
    }
    if truncated {
        return Err(tr!("Wiadomość jest za długa"));
    }
    // Filtry wtyczek przed wysłaniem (API 2): zmiana treści albo zatrzymanie – tekst zostaje
    // wtedy w polu pisania razem z komunikatem.
    let room = app.state::<Net>().model().is_room(account, &jid);
    let info = serde_json::json!({ "account": account.0, "jid": jid, "room": room });
    let clean = match crate::plugins::filter(&app, crate::plugins::Phase::Send, info, clean).await {
        crate::plugins::Filtered::Body(b) => b,
        crate::plugins::Filtered::Cancelled(name) => {
            return Err(tr!(
                "Wtyczka „{name}” zatrzymała wysłanie wiadomości",
                name = name
            ));
        }
    };
    // Limit sieci wtyczki (`protocol.limits.message`) – tekst zostaje w polu pisania.
    crate::protocols::check_message_limit(&clean, crate::protocols::message_limit(&app, account))?;
    let state = app.state::<AppState>();
    let net = app.state::<Net>();
    // Konferencja tylko do odczytu (sieć wtyczki, od 0.9.8) – tekst zostaje w polu pisania.
    if let Some(why) = net.model().room_readonly(account, &jid) {
        return Err(if why.is_empty() {
            tr!("W tej konferencji nie możesz pisać")
        } else {
            tr!("W tej konferencji nie możesz pisać: {reason}", reason = why)
        });
    }
    // Rozmówca, któremu sieć nie pozwala odpisać (`reply: false`, np. SMS z bramki, od 0.9.21).
    if net.model().no_reply(account, &jid) {
        return Err(tr!("Na te wiadomości nie można odpowiedzieć"));
    }
    // Pokój odsyła wiadomość wszystkim, także nadawcy – wiersz powstaje z tej kopii.
    if net.model().is_room(account, &jid) {
        // Odpowiedź w konferencji sieci wtyczki (od 0.9.14) albo w pokoju Jabbera – identyfikator
        // wiadomości z sieci.
        let reply_to = reply
            .filter(|_| state.chat_settings().replies)
            .and_then(|id| net.model().line(account, &jid, id))
            .filter(|l| !l.system && !l.retracted)
            .map(|l| l.ids.mid)
            .unwrap_or_default();
        net.send(
            account,
            Command::SendRoomMessage {
                room: jid,
                body: clean,
                reply_to,
            },
        )?;
        crate::addons::play(&app, "room_out");
        return Ok(None);
    }
    let stanza = net.model().new_stanza_id();
    // Odpowiedź (XEP-0461) – tylko na wiadomość z identyfikatorem, gdy odpowiedzi są włączone.
    let target = reply
        .filter(|_| state.chat_settings().replies)
        .and_then(|id| net.model().line(account, &jid, id))
        .filter(|l| !l.system && !l.retracted && !l.ids.mid.is_empty());
    let cmd = match &target {
        Some(t) => Command::SendExtra {
            to: jid.clone(),
            id: Some(stanza.clone()),
            kind: hejka_xmpp::Outgoing::Reply {
                body: clean.clone(),
                reply_to: t.ids.mid.clone(),
                quote: t.body.clone(),
            },
        },
        None => Command::SendMessage {
            to: jid.clone(),
            body: clean.clone(),
            id: Some(stanza.clone()),
        },
    };
    net.send(account, cmd)?;
    let (shown, styles) = shown_text(&app, account, clean);
    let (mut line, _) = net
        .model()
        .push_line(account, &jid, false, shown, String::new(), now());
    if !styles.is_empty() {
        net.model()
            .change_line_by_id(account, &jid, line.id, |l| l.styles.clone_from(&styles));
        line.styles = styles;
    }
    line.ids.mid.clone_from(&stanza);
    net.model().set_stanza(account, &jid, line.id, stanza);
    // Rozmowa z szyfrowaniem OMEMO: wiersz z kłódką (bez kluczy rozmówcy sesja nie wyśle
    // wiadomości i zgłosi błąd).
    if app
        .state::<crate::omemo::Omemo>()
        .enabled(&app, account, &jid)
    {
        net.model()
            .change_line_by_id(account, &jid, line.id, |l| l.encrypted = true);
        line.encrypted = true;
    }
    if let Some(t) = target {
        let quote = crate::model::Quote {
            mid: t.ids.mid.clone(),
            line: t.id,
            known: true,
            incoming: t.incoming,
            who: String::new(),
            given: String::new(),
            text: hejka_core::sticker::as_text(&hejka_core::format::hidden(&t.body, &t.styles))
                .chars()
                .take(crate::model::QUOTE_LEN)
                .collect(),
        };
        net.model()
            .change_line_by_id(account, &jid, line.id, |l| l.reply = Some(quote.clone()));
        line.reply = Some(quote);
    }
    archive_line(&app, account, &jid, Kind::Chat, &line);
    crate::addons::play(&app, "message_out");
    crate::plugins::message_out(&app, account.0, &jid, &line.body, None);
    Ok(Some(line))
}

/// Podpowiedzi pola pisania (sieć wtyczki z `protocol.suggest`, od 0.9.8): fragment `text` po
/// znaku `trigger` w rozmowie albo konferencji `jid`; lista wraca zdarzeniem `chat-suggestions`
/// z tym samym `request`. Sieć bez tego znaku – błąd; resztę sprawdza sesja wtyczki.
#[tauri::command]
pub fn chat_suggest(
    app: AppHandle,
    account: u32,
    jid: String,
    trigger: String,
    text: String,
    request: u32,
) -> Result<(), String> {
    let account = account_id(&app.state::<AppState>(), account)?;
    let jid = peer_jid(&jid)?;
    let net = app.state::<Net>();
    let triggers = crate::protocols::suggest_of(&app, account.0);
    if !triggers.contains(&trigger) {
        return Err(tr!("Ta sieć nie podpowiada po tym znaku"));
    }
    net.send(
        account,
        Command::Plugin {
            name: "suggest".into(),
            data: serde_json::json!({ "jid": jid, "trigger": trigger, "text": text, "request": request }),
        },
    )
}

/// Wiadomość wysłana przez wtyczkę (akcja `send-message`, sprawdzona w `plugins.rs`): tylko
/// rozmowa (nie pokój); wiersz trafia do okna rozmów i archiwum jak wysłany z okna, więc
/// użytkownik widzi, co wtyczka napisała w jego imieniu.
pub(crate) fn send_from_plugin(
    app: &AppHandle,
    plugin: &str,
    account: u32,
    jid: &str,
    body: &str,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let account = account_id(&state, account)?;
    let jid = peer_jid(jid)?;
    let (clean, truncated) = contact::clean_message(body);
    if clean.trim().is_empty() {
        return Err(tr!("Pusta wiadomość"));
    }
    if truncated {
        return Err(tr!("Wiadomość jest za długa"));
    }
    let net = app.state::<Net>();
    if net.model().is_room(account, &jid) || jid.contains('/') {
        return Err(tr!("Wtyczka nie może pisać w pokojach rozmów"));
    }
    let stanza = net.model().new_stanza_id();
    net.send(
        account,
        Command::SendMessage {
            to: jid.clone(),
            body: clean.clone(),
            id: Some(stanza.clone()),
        },
    )?;
    let fresh = !net
        .model()
        .chats
        .iter()
        .any(|c| c.account == account.0 && c.jid == jid);
    if fresh {
        net.model().open_chat(account, &jid);
        load_history(app, account, &jid);
    }
    let (mut line, _) = net
        .model()
        .push_line(account, &jid, false, clean, String::new(), now());
    line.ids.mid.clone_from(&stanza);
    net.model().set_stanza(account, &jid, line.id, stanza);
    // Okno rozmów pokazuje, co wtyczka napisała w imieniu użytkownika.
    let open = true;
    archive_line(app, account, &jid, Kind::Chat, &line);
    let body = line.body.clone();
    emit(
        app,
        vec![Ui::ChatLine {
            account: account.0,
            jid: jid.clone(),
            line,
            open,
        }],
    );
    crate::plugins::message_out(app, account.0, &jid, &body, Some(plugin));
    tabs_changed(app);
    Ok(())
}

/// Kłódka rozmowy sieci wtyczki: `state` („on”, „off”, „untrusted”) i podpowiedź.
#[derive(Debug, Clone, serde::Serialize)]
pub struct EncryptionView {
    state: &'static str,
    text: String,
}

/// Stan szyfrowania podany przez wtyczkę sieci; bez niego okno rozmów nie pokazuje kłódki.
#[tauri::command]
pub fn chat_encryption(net: State<'_, Net>, account: u32, jid: String) -> Option<EncryptionView> {
    use hejka_xmpp::EncryptionState::*;
    let m = net.model();
    let mark = m.encryption(AccountId(account), &jid)?;
    Some(EncryptionView {
        state: match mark.state {
            On => "on",
            Off => "off",
            Untrusted => "untrusted",
        },
        text: mark.text.clone(),
    })
}

/// Kliknięta kłódka rozmowy sieci wtyczki – resztą (okno, menu) zajmuje się wtyczka.
#[tauri::command]
pub fn chat_encryption_open(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    if net.model().encryption(account, &jid).is_none() {
        return Err(tr!("Brak rozmowy"));
    }
    net.send(account, Command::EncryptionOpen { jid })
}

/// Prośba o uwagę rozmówcy (XEP-0224): tylko rozmowa z kontaktem (nie pokój), gdy opcja jest
/// włączona, nie częściej niż co [`crate::model::ATTENTION_INTERVAL`]. Zwraca komunikat do rozmowy.
#[tauri::command]
pub fn chat_attention(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
) -> Result<ChatLine, String> {
    if !state.chat_settings().allow_attention {
        return Err(tr!(
            "Proszenie o uwagę jest wyłączone w ustawieniach (Rozmowa)."
        ));
    }
    let account = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    if jid.contains('/') || net.model().is_room(account, &jid) {
        return Err(tr!("O uwagę można prosić tylko kontakt, nie pokój rozmów."));
    }
    if !net.model().attention_allowed(account, &jid, false, now()) {
        return Err(tr!(
            "O uwagę można prosić najwyżej raz na {seconds} s.",
            seconds = crate::model::ATTENTION_INTERVAL
        ));
    }
    net.send(account, Command::SendAttention { to: jid.clone() })?;
    match net.model().attention_line(account, &jid, false, now()) {
        Ui::ChatLine { line, .. } => Ok(line),
        _ => Err(tr!("Brak rozmowy")),
    }
}

/// Wiersz informacji wtyczki w otwartej karcie (`chat-info`, API 3): komunikat programu, bez
/// archiwum; karty nie otwiera.
pub(crate) fn info_from_plugin(
    app: &AppHandle,
    account: u32,
    jid: &str,
    text: &str,
) -> Result<(), String> {
    let acc = account_id(&app.state::<AppState>(), account)?;
    let ui = app
        .state::<Net>()
        .model()
        .system_line(acc, jid, text.to_owned(), now())
        .ok_or_else(|| tr!("Nie ma takiej karty w oknie rozmów"))?;
    emit(app, vec![ui]);
    Ok(())
}

/// Prośba o uwagę od wtyczki (`attention-send`, API 3): te same warunki co przycisk w oknie
/// rozmowy, tylko konta Jabber; komunikat trafia do rozmowy (otwiera kartę w tle).
pub(crate) fn attention_from_plugin(
    app: &AppHandle,
    account: u32,
    jid: &str,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let acc = account_id(&state, account)?;
    if state
        .account_with_password(acc)
        .is_some_and(|(a, _)| a.protocol.is_some())
    {
        return Err(tr!("prośba o uwagę – tylko dla kont Jabber"));
    }
    let fresh = !app
        .state::<Net>()
        .model()
        .chats
        .iter()
        .any(|c| c.account == account && c.jid == jid);
    let line = chat_attention(state, app.state::<Net>(), account, jid.to_owned())?;
    if fresh {
        load_history(app, acc, jid);
    }
    open_tab(app, acc, jid, false)?;
    emit(
        app,
        vec![Ui::ChatLine {
            account,
            jid: jid.to_owned(),
            line,
            open: false,
        }],
    );
    Ok(())
}

#[tauri::command]
pub fn chat_typing(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
    typing: ChatState,
) -> Result<(), String> {
    if !state.chat_settings().send_typing {
        return Ok(());
    }
    let account = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    // Konferencja – tylko sieci wtyczki, która przyjmuje stan pisania (od 0.9.26).
    {
        let mut model = net.model();
        if model.is_room(account, &jid) && !model.room_mut(account, &jid).is_some_and(|r| r.typing)
        {
            return Ok(());
        }
    }
    let _ = net.send(
        account,
        Command::SendChatState {
            to: jid,
            state: typing,
        },
    );
    Ok(())
}

/// „Wczytaj ostatnią rozmowę” (wzór: menu podglądu rozmowy): poprzednia rozmowa z archiwum –
/// wiadomości bez przerwy ≥ 30 minut – nad najstarszym wierszem zakładki. Wynik – liczba wierszy
/// (0 – w archiwum nie ma wcześniejszej rozmowy). Pokój – bez polecenia (jak wzór).
/// `async` – jak [`chat_archive_older`]; gdy w czasie odczytu doszły inne starsze wiersze – odczyt od nowa.
#[tauri::command(async)]
pub fn chat_load_previous(app: AppHandle, account: u32, jid: String) -> Result<usize, String> {
    let state = app.state::<AppState>();
    let account = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    let net = app.state::<Net>();
    for _ in 0..PREVIOUS_TRIES {
        let before = net
            .model()
            .oldest_line_time(account, &jid)
            .ok_or_else(|| tr!("Ta zakładka nie ma archiwum rozmów."))?;
        let entries = net
            .archive(&state, |ar| {
                ar.conversation_before(account, &jid, before, crate::model::MAX_LINES)
            })
            .map_err(|e| e.to_string())?;
        let lines = entries.into_iter().map(old_line).collect();
        let added = net.model().prepend_before(account, &jid, before, lines);
        if let Some(added) = added {
            return Ok(added);
        }
    }
    Err(tr!(
        "Rozmowa zmieniła się w czasie wczytywania – spróbuj ponownie."
    ))
}

/// Najwięcej odczytów w [`chat_load_previous`], gdy w ich czasie dochodzą inne starsze wiersze.
const PREVIOUS_TRIES: usize = 5;

/// Wiersze strony archiwum ([`chat_archive_older`]).
const ARCHIVE_PAGE: usize = 50;

/// Przewinięcie rozmowy albo pokoju na samą górę (ponad wzór): strona starszych wiadomości z archiwum
/// programu nad pokazanymi wierszami. Sieć wtyczki z funkcją `history` – gdy serwer nie ma już starszych.
/// `async` – odczyt dużego pliku archiwum poza wątkiem okna.
#[tauri::command(async)]
pub fn chat_archive_older(app: AppHandle, account: u32, jid: String) -> Result<OlderLines, String> {
    let state = app.state::<AppState>();
    let account = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    let net = app.state::<Net>();
    let (edge, peer, room, free) = {
        let m = net.model();
        let edge = m
            .archive_edge(account, &jid)
            .ok_or_else(|| tr!("Nie ma takiej rozmowy."))?;
        (
            edge,
            m.archive_peer(account, &jid),
            m.is_room(account, &jid),
            m.history_room(account, &jid),
        )
    };
    if free == 0 {
        return Ok(OlderLines {
            added: 0,
            more: false,
            full: true,
        });
    }
    // Wiersze przysłane przez pokój albo sieć mogą mieć w archiwum inny czas i identyfikator – powtórzenia
    // odsiewa `prepend_page`; w zwykłej rozmowie granica jest dokładna.
    let merge = room
        || crate::protocols::features_of(&app, account.0)
            .is_some_and(|f| f.iter().any(|x| x == "history"));
    let shown = edge.clone();
    let edge = edge.map(|mut e| {
        if merge {
            e.same_time = 0;
        }
        e
    });
    let (entries, more) = net
        .archive(&state, |ar| {
            ar.page_before(account, &peer, edge.as_ref(), ARCHIVE_PAGE.min(free))
        })
        .map_err(|e| e.to_string())?;
    let mut model = net.model();
    // W czasie odczytu mogła dojść inna strona („Wczytaj ostatnią rozmowę”) – ta byłaby nie na miejscu.
    if model.archive_edge(account, &jid).flatten() != shown {
        return Ok(OlderLines {
            added: 0,
            more: true,
            full: false,
        });
    }
    let added = if merge {
        let lines = entries
            .into_iter()
            .map(|e| {
                let nick = if room {
                    e.sender.clone()
                } else {
                    String::new()
                };
                let l = old_line(e);
                hejka_xmpp::HistoryLine {
                    time: l.time,
                    incoming: l.incoming,
                    nick,
                    body: l.body,
                    ids: l.ids,
                    reply: l.reply,
                    styles: l.styles,
                    expires: l.expires,
                    ..Default::default()
                }
            })
            .collect();
        model.prepend_page(account, &jid, lines)
    } else {
        model.prepend_history(account, &jid, entries.into_iter().map(old_line).collect())
    };
    Ok(OlderLines {
        added,
        // Bez nowych wierszy granica stoi w miejscu – kolejna prośba dałaby tę samą stronę.
        more: more && added > 0,
        full: more && model.history_room(account, &jid) == 0,
    })
}

/// Wynik [`chat_quote`].
#[derive(Serialize)]
pub struct QuoteAt {
    quote: crate::model::Quote,
    /// Wiadomość jest w archiwum przed najstarszym pokazanym wierszem – wczytanie starszych do niej dojdzie.
    older: bool,
}

/// Cytat wiersza `line` od nowa: z wierszy rozmowy, a gdy cytowanej wiadomości tam nie ma – z archiwum
/// programu; nieznana zostaje z tym, co podał nadawca odpowiedzi. `jump` – kliknięcie cytatu: karta dostaje
/// miejsce na wiersze do cytowanej wiadomości. `None` – wiersz bez cytatu.
/// `async` – jak [`chat_archive_older`].
#[tauri::command(async)]
pub fn chat_quote(
    app: AppHandle,
    account: u32,
    jid: String,
    line: u64,
    jump: bool,
) -> Result<Option<QuoteAt>, String> {
    let state = app.state::<AppState>();
    let account = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    let net = app.state::<Net>();
    let Some(old) = net.model().line(account, &jid, line).and_then(|l| l.reply) else {
        return Ok(None);
    };
    let at = message_at(&app, account, &jid, old, jump)?;
    let _ = net
        .model()
        .change_line_by_id(account, &jid, line, |l| l.reply = Some(at.quote.clone()));
    Ok(Some(at))
}

/// Wiadomość `old.mid` rozmowy: jej wiersz w oknie albo wpis w archiwum programu (jak cytat). `jump` –
/// karta dostaje miejsce na wiersze do niej.
fn message_at(
    app: &AppHandle,
    account: AccountId,
    jid: &str,
    old: crate::model::Quote,
    jump: bool,
) -> Result<QuoteAt, String> {
    let state = app.state::<AppState>();
    let net = app.state::<Net>();
    let (shown, peer, room, oldest) = {
        let m = net.model();
        (
            m.quote(account, jid, &old.mid),
            m.archive_peer(account, jid),
            m.is_room(account, jid),
            m.oldest_line(account, jid).flatten().map(|l| l.time),
        )
    };
    let mut older = false;
    let quote = match shown {
        Some(q) => q,
        None => {
            let entry = net
                .archive(&state, |ar| ar.find_message(account, &peer, &old.mid))
                .map_err(|e| e.to_string())?;
            match entry {
                Some(e) => {
                    older = oldest.is_none_or(|t| e.time <= t);
                    let who = if room {
                        e.sender.clone()
                    } else {
                        String::new()
                    };
                    let l = old_line(e);
                    crate::model::Quote {
                        mid: old.mid,
                        line: 0,
                        known: true,
                        incoming: l.incoming,
                        who,
                        text: hejka_core::sticker::as_text(&l.body)
                            .chars()
                            .take(crate::model::QUOTE_LEN)
                            .collect(),
                        given: old.given,
                    }
                }
                None => crate::model::Quote { line: 0, ..old },
            }
        }
    };
    if jump && quote.line == 0 {
        net.model().widen(account, jid);
    }
    Ok(QuoteAt { quote, older })
}

/// Wiadomość, do której okno rozmów ma przejść na prośbę wtyczki (`open` z `window: "message"`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Goto {
    account: u32,
    jid: String,
    message: String,
    /// Czas wiadomości według sieci.
    time: Option<i64>,
}

/// Rozmowa na wierzchu i przejście do wiadomości `message` (od 0.9.26). Konferencja – tylko ta, w
/// której jesteśmy (jej karta już jest).
pub(crate) async fn chat_goto(
    app: AppHandle,
    account: u32,
    jid: String,
    message: String,
    time: Option<i64>,
) -> Result<(), String> {
    {
        let state = app.state::<AppState>();
        let id = account_id(&state, account)?;
        let net = app.state::<Net>();
        // Prośba czeka, aż okno ją odbierze – może się dopiero otwierać.
        *lock(&net.goto) = Some(Goto {
            account,
            jid: jid.clone(),
            message,
            time,
        });
        if net.model().is_room(id, &jid) {
            open_tab(&app, id, &jid, true)?;
        }
    }
    if !app.state::<Net>().model().is_room(AccountId(account), &jid) {
        chat_open(app.clone(), account, jid).await?;
    }
    let _ = crate::platform::emit_to(&app, "chat", "chat-goto", ());
    Ok(())
}

/// Okno rozmów odbiera wiadomość do pokazania – raz.
#[tauri::command]
pub fn chat_goto_take(net: State<'_, Net>) -> Option<Goto> {
    lock(&net.goto).take()
}

/// Miejsce wiadomości `message` (identyfikator z sieci) – jak [`chat_quote`], dla [`chat_goto`]. `time` –
/// jej czas: starsza niż pokazane wiersze na pewno wymaga wczytania.
#[tauri::command(async)]
pub fn chat_message_at(
    app: AppHandle,
    account: u32,
    jid: String,
    message: String,
    time: Option<i64>,
) -> Result<QuoteAt, String> {
    let state = app.state::<AppState>();
    let account = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    if !hejka_xmpp::valid_message_id(&message) {
        return Err(tr!("Nieprawidłowy identyfikator wiadomości"));
    }
    let old = crate::model::Quote {
        mid: message,
        ..Default::default()
    };
    let mut at = message_at(&app, account, &jid, old, true)?;
    if at.quote.line == 0
        && let Some(t) = time
    {
        let net = app.state::<Net>();
        let oldest = net
            .model()
            .oldest_line(account, &jid)
            .flatten()
            .map(|l| l.time);
        at.older = oldest.is_none_or(|o| t <= o);
        // Nowsza niż najstarszy wiersz, a wiersza nie ma – wczytywanie starszych jej nie znajdzie.
        at.quote.known = true;
    }
    Ok(at)
}

/// Najdłuższe czekanie na starsze wiadomości z sieci.
const HISTORY_TIMEOUT: Duration = Duration::from_secs(20);

/// Wynik [`chat_history_older`] i [`chat_archive_older`] dla okna rozmowy.
#[derive(Serialize)]
pub struct OlderLines {
    /// Dołożone wiersze.
    added: usize,
    /// Sieć albo archiwum ma jeszcze starsze wiadomości.
    more: bool,
    /// Zakładka ma już najwięcej wierszy ([`crate::model::MAX_LINES`]).
    full: bool,
}

/// Przewinięcie na samą górę rozmowy albo konferencji sieci wtyczki (funkcja `history`, ponad
/// wzór) albo pokoju Jabbera z archiwum: strona starszych wiadomości z serwera sieci nad pokazanymi wierszami.
#[tauri::command]
pub async fn chat_history_older(
    app: AppHandle,
    account: u32,
    jid: String,
) -> Result<OlderLines, String> {
    let account = account_id(&app.state::<AppState>(), account)?;
    let jid = peer_jid(&jid)?;
    let before = {
        let net = app.state::<Net>();
        let m = net.model();
        let before = m
            .oldest_line(account, &jid)
            .ok_or_else(|| tr!("Nie ma takiej rozmowy."))?;
        if m.history_room(account, &jid) == 0 {
            return Ok(OlderLines {
                added: 0,
                more: false,
                full: true,
            });
        }
        before
    };
    let (lines, more) = request_history(&app, account, &jid, before).await?;
    archive_history(
        &app,
        account,
        &jid,
        lines.iter().cloned().flat_map(page_lines).collect(),
    );
    let net = app.state::<Net>();
    let mut model = net.model();
    let added = model.prepend_page(account, &jid, lines);
    Ok(OlderLines {
        added,
        more,
        full: model.history_room(account, &jid) == 0,
    })
}

/// Najnowsza strona historii z serwera do zakładki pokazanej z archiwum programu: brakujące wiadomości na swoje
/// miejsce, zmienione – z nową treścią. `more: false` – strona sięga początku rozmowy.
#[tauri::command]
pub async fn chat_history_latest(
    app: AppHandle,
    account: u32,
    jid: String,
) -> Result<OlderLines, String> {
    let account = account_id(&app.state::<AppState>(), account)?;
    let jid = peer_jid(&jid)?;
    if app
        .state::<Net>()
        .model()
        .oldest_line(account, &jid)
        .is_none()
    {
        return Err(tr!("Nie ma takiej rozmowy."));
    }
    let (lines, more) = request_history(&app, account, &jid, None).await?;
    archive_history(
        &app,
        account,
        &jid,
        lines.iter().cloned().flat_map(page_lines).collect(),
    );
    let merged = app
        .state::<Net>()
        .model()
        .merge_latest(account, &jid, lines, more);
    for c in &merged.changed {
        let amend = c.body.as_deref().map_or(Amend::Retract, Amend::Edit);
        archive_amend(&app, account, &jid, c.incoming, &c.mid, amend);
    }
    Ok(OlderLines {
        added: merged.added,
        more,
        full: false,
    })
}

/// Strona historii z serwera sieci sprzed `before` (bez – najnowsza) i czy są jeszcze starsze wiadomości.
async fn request_history(
    app: &AppHandle,
    account: AccountId,
    jid: &str,
    before: Option<hejka_xmpp::HistoryBefore>,
) -> Result<(Vec<hejka_xmpp::HistoryLine>, bool), String> {
    let has = match crate::protocols::features_of(app, account.0) {
        Some(f) => f.iter().any(|x| x == "history"),
        None => app
            .state::<Net>()
            .model()
            .room_features(account, jid)
            .is_some_and(|(_, history, _)| history),
    };
    if !has {
        return Err(tr!("Ta sieć nie ma historii na serwerze."));
    }
    let (request, rx) = {
        let net = app.state::<Net>();
        let request = net
            .history_seq
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            & 0x7fff_ffff;
        let (tx, rx) = tokio::sync::oneshot::channel();
        lock(&net.history).insert((account, request), tx);
        let sent = net.send(
            account,
            Command::RequestHistory {
                request,
                jid: jid.to_owned(),
                before,
            },
        );
        if let Err(e) = sent {
            lock(&net.history).remove(&(account, request));
            return Err(e);
        }
        (request, rx)
    };
    let answer = tokio::time::timeout(HISTORY_TIMEOUT, rx).await;
    let net = app.state::<Net>();
    lock(&net.history).remove(&(account, request));
    match answer {
        Ok(Ok(r)) => r,
        Ok(Err(_)) => Err(tr!("Konto się rozłączyło.")),
        Err(_) => Err(tr!(
            "Sieć nie odpowiedziała na prośbę o starsze wiadomości."
        )),
    }
}

/// Odpowiedź z powiadomienia o wiadomości (telefon, etap 12d M1.3): wysłana jak z okna rozmowy (te same
/// sprawdzenia i filtry wtyczek w [`chat_send`]), wiersz trafia do okna rozmów, a rozmowa jest przeczytana.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) async fn reply_from_notification(
    app: AppHandle,
    account: u32,
    jid: String,
    text: String,
) -> Result<(), String> {
    {
        let state = app.state::<AppState>();
        let id = account_id(&state, account)?;
        let net = app.state::<Net>();
        let fresh = !net
            .model()
            .chats
            .iter()
            .any(|c| c.account == account && c.jid == jid);
        if fresh {
            net.model().open_chat(id, &jid);
            load_history(&app, id, &jid);
        }
    }
    if let Some(line) = chat_send(app.clone(), account, jid.clone(), text, None).await? {
        emit(
            &app,
            vec![Ui::ChatLine {
                account,
                jid: jid.clone(),
                line,
                open: false,
            }],
        );
    }
    tabs_changed(&app);
    // Powiadomienie zostaje – z odpowiedzią na końcu (system czeka na jego odświeżenie po odpowiedzi).
    mark_read(&app, account, jid);
    Ok(())
}

#[tauri::command]
pub fn chat_read(app: AppHandle, account: u32, jid: String) {
    crate::platform::message_seen(&app, account, &jid);
    mark_read(&app, account, jid);
}

/// Rozmowa przeczytana: licznik, znacznik „przeczytane” (XEP-0333) i potwierdzenie sieci wtyczki.
fn mark_read(app: &AppHandle, account: u32, jid: String) {
    let state = app.state::<AppState>();
    let net = app.state::<Net>();
    let account = AccountId(account);
    net.model().mark_read(account, &jid);
    crate::recent::touch(app);
    // Sieci wtyczek (np. GG) potwierdzają przeczytanie serwerowi – zdarzenie `chat-read`.
    let _ = net.send(account, Command::MarkRead { jid: jid.clone() });
    // Znacznik „przeczytane” (XEP-0333) – dla ostatniej wiadomości, która o niego prosi.
    if state.chat_settings().read_markers && !net.model().is_room(account, &jid) {
        let target = net.model().displayed_target(account, &jid);
        if let Some(target) = target {
            let _ = net.send(
                account,
                Command::SendExtra {
                    to: jid,
                    id: None,
                    kind: hejka_xmpp::Outgoing::Displayed { target },
                },
            );
        }
    }
}

/// Konto sieci wtyczki bez funkcji `feature` (`protocol.features`, API 3) – np. poprawek;
/// konto Jabber – zawsze ma.
fn network_lacks(app: &AppHandle, account: AccountId, feature: &str) -> Result<(), String> {
    match crate::protocols::features_of(app, account.0) {
        Some(f) if !f.iter().any(|x| x == feature) => Err(tr!("Ta sieć tego nie obsługuje")),
        _ => Ok(()),
    }
}

/// Zmiany wiadomości w pokoju: konferencja sieci wtyczki z funkcjami `rooms` i `feature` (od 0.9.6)
/// albo pokój Jabbera, który nadaje stałe identyfikatory.
fn room_allows(
    app: &AppHandle,
    account: AccountId,
    room: &str,
    feature: &str,
) -> Result<(), String> {
    let ok = match crate::protocols::features_of(app, account.0) {
        Some(f) => f.iter().any(|x| x == "rooms") && f.iter().any(|x| x == feature),
        None => app
            .state::<Net>()
            .model()
            .room_features(account, room)
            .is_some_and(|(_, _, changes)| changes),
    };
    ok.then_some(())
        .ok_or_else(|| tr!("Ten pokój tego nie obsługuje"))
}

/// Własny wiersz do zmiany: wysłany z tego programu, z identyfikatorem; w pokoju – gdy ten
/// obsługuje `feature` ([`room_allows`]).
fn own_line(
    app: &AppHandle,
    net: &Net,
    account: AccountId,
    jid: &str,
    line: u64,
    feature: &str,
) -> Result<ChatLine, String> {
    if net.model().is_room(account, jid) {
        room_allows(app, account, jid, feature)?;
    }
    net.model()
        .line(account, jid, line)
        .filter(|l| !l.incoming && !l.system && !l.history && !l.retracted && !l.ids.mid.is_empty())
        .ok_or_else(|| tr!("Nie można zmienić tej wiadomości"))
}

/// Własna treść do okna: w sieci z `formatting` (od 0.9.8) bez znaczników, ze stylami (sesja wtyczki
/// robi z nich zakresy dla sieci tak samo); w innych – bez zmian, na koncie Jabbera ze stylami.
fn shown_text(
    app: &AppHandle,
    account: AccountId,
    clean: String,
) -> (String, Vec<hejka_core::format::Span>) {
    // Nazwa naklejki bywa z gwiazdkami i podkreśleniami – to nie formatowanie.
    if hejka_core::sticker::only(&clean).is_some() {
        return (clean, Vec::new());
    }
    match crate::protocols::features_of(app, account.0) {
        Some(f) if f.iter().any(|x| x == "formatting") => hejka_core::format::from_markup(&clean),
        // Jabber: znaki zostają w treści, okno tylko pokazuje style (XEP-0393) – jak u rozmówcy.
        None if app.state::<AppState>().chat_settings().styling => {
            let styles = hejka_core::format::from_styling(&clean);
            (clean, styles)
        }
        _ => (clean, Vec::new()),
    }
}

/// Poprawka ostatniej wysłanej wiadomości (XEP-0308).
#[tauri::command]
pub fn chat_correct(
    app: AppHandle,
    account: u32,
    jid: String,
    line: u64,
    body: String,
) -> Result<ChatLine, String> {
    let state = app.state::<AppState>();
    if !state.chat_settings().corrections {
        return Err(tr!("Poprawianie wiadomości jest wyłączone w ustawieniach"));
    }
    let account = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    network_lacks(&app, account, "corrections")?;
    let net = app.state::<Net>();
    let target = own_line(&app, &net, account, &jid, line, "corrections")?;
    if net.model().last_outgoing(account, &jid).map(|l| l.id) != Some(line) {
        return Err(tr!("Poprawić można tylko ostatnią wysłaną wiadomość"));
    }
    let (clean, truncated) = contact::clean_message(&body);
    if clean.trim().is_empty() || truncated {
        return Err(tr!("Pusta albo za długa wiadomość"));
    }
    let (shown, styles) = shown_text(&app, account, clean.clone());
    // Bez zmian – nic do wysłania.
    if shown == target.body && styles == target.styles {
        return Ok(target);
    }
    let stanza = net.model().new_stanza_id();
    net.send(
        account,
        Command::SendExtra {
            to: jid.clone(),
            id: Some(stanza),
            kind: hejka_xmpp::Outgoing::Correction {
                body: clean.clone(),
                replaces: target.ids.mid.clone(),
            },
        },
    )?;
    archive_amend(
        &app,
        account,
        &jid,
        false,
        &target.ids.mid,
        // Jak przy zapisie wiersza: adres odnośnika z napisem obok napisu.
        Amend::Edit(&hejka_core::format::with_links(&shown, &styles)),
    );
    changed_line(&app, account, &jid, line, |l| {
        l.body = shown;
        l.styles = styles;
        l.edited = true;
    })
}

/// Wycofanie własnej wiadomości (XEP-0424).
#[tauri::command]
pub fn chat_retract(
    app: AppHandle,
    account: u32,
    jid: String,
    line: u64,
) -> Result<ChatLine, String> {
    let state = app.state::<AppState>();
    if !state.chat_settings().retraction {
        return Err(tr!("Wycofywanie wiadomości jest wyłączone w ustawieniach"));
    }
    let account = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    network_lacks(&app, account, "retraction")?;
    let net = app.state::<Net>();
    let target = own_line(&app, &net, account, &jid, line, "retraction")?;
    let stanza = net.model().new_stanza_id();
    net.send(
        account,
        Command::SendExtra {
            to: jid.clone(),
            id: Some(stanza),
            kind: hejka_xmpp::Outgoing::Retraction {
                target: target.ids.mid.clone(),
            },
        },
    )?;
    archive_amend(&app, account, &jid, false, &target.ids.mid, Amend::Retract);
    changed_line(&app, account, &jid, line, |l| {
        l.body.clear();
        l.retracted = true;
        l.their_reactions.clear();
        l.my_reactions.clear();
    })
}

/// Własna reakcja na wiadomość (XEP-0444): ta sama drugi raz – wycofana.
#[tauri::command]
pub fn chat_react(
    app: AppHandle,
    account: u32,
    jid: String,
    line: u64,
    reaction: String,
) -> Result<ChatLine, String> {
    let state = app.state::<AppState>();
    if !state.chat_settings().reactions {
        return Err(tr!("Reakcje są wyłączone w ustawieniach"));
    }
    let account = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    network_lacks(&app, account, "reactions")?;
    let reaction =
        hejka_xmpp::clean_reaction(&reaction).ok_or_else(|| tr!("Nieprawidłowa reakcja"))?;
    let net = app.state::<Net>();
    if net.model().is_room(account, &jid) {
        room_allows(&app, account, &jid, "reactions")?;
    }
    let target = net
        .model()
        .line(account, &jid, line)
        .filter(|l| !l.system && !l.retracted && !l.ids.mid.is_empty())
        .ok_or_else(|| tr!("Nie można zareagować na tę wiadomość"))?;
    let mut mine = target.my_reactions.clone();
    if let Some(p) = mine.iter().position(|r| *r == reaction) {
        mine.remove(p);
    } else if mine.len() < hejka_xmpp::MAX_REACTIONS {
        mine.push(reaction);
    }
    net.send(
        account,
        Command::SendExtra {
            to: jid.clone(),
            id: None,
            kind: hejka_xmpp::Outgoing::Reactions {
                target: target.ids.mid.clone(),
                reactions: mine.clone(),
            },
        },
    )?;
    changed_line(&app, account, &jid, line, |l| l.my_reactions = mine)
}

/// Głos w ankiecie (sieć wtyczki, od 0.9.26): cały zestaw odpowiedzi, pusty – wycofanie. Liczniki
/// przychodzą z sieci (`poll-update`), tu zmienia się tylko własne zaznaczenie.
#[tauri::command]
pub fn chat_poll_vote(
    app: AppHandle,
    account: u32,
    jid: String,
    line: u64,
    answers: Vec<u32>,
) -> Result<ChatLine, String> {
    let state = app.state::<AppState>();
    let account = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    let net = app.state::<Net>();
    let target = net
        .model()
        .line(account, &jid, line)
        .filter(|l| !l.system && !l.retracted && !l.ids.mid.is_empty())
        .ok_or_else(|| tr!("Wiadomości nie ma już w rozmowie"))?;
    let poll = target
        .poll
        .ok_or_else(|| tr!("Ta wiadomość nie jest ankietą"))?;
    let answers = poll.vote(&answers)?;
    net.send(
        account,
        Command::PollVote {
            to: jid.clone(),
            target: target.ids.mid.clone(),
            answers: answers.clone(),
        },
    )?;
    changed_line(&app, account, &jid, line, |l| {
        if let Some(p) = &mut l.poll {
            p.set_mine(&answers);
        }
    })
}

/// Zmiana wiersza w modelu i w oknie rozmów.
fn changed_line(
    app: &AppHandle,
    account: AccountId,
    jid: &str,
    line: u64,
    f: impl FnOnce(&mut ChatLine),
) -> Result<ChatLine, String> {
    let ui = app
        .state::<Net>()
        .model()
        .change_line_by_id(account, jid, line, f)
        .ok_or_else(|| tr!("Wiadomości nie ma już w rozmowie"))?;
    let Ui::LineChanged { line, .. } = &ui else {
        unreachable!("change_line_by_id zwraca LineChanged")
    };
    let line = line.clone();
    emit(app, vec![ui]);
    Ok(line)
}

/// Zamknięcie karty w oknie rozmów; `draft` – niewysłany tekst z pola pisania (dla wtyczek,
/// zdarzenie `tab-closed`, API 3; za długi albo pusty – pominięty).
#[tauri::command]
pub fn chat_close(app: AppHandle, account: u32, jid: String, draft: Option<String>) {
    if let Some(p) = app.try_state::<crate::plugins::Plugins>() {
        p.set_draft(account, &jid, draft);
    }
    close_chat_tab(&app, AccountId(account), &jid);
    if let Some(p) = app.try_state::<crate::plugins::Plugins>() {
        p.set_draft(account, &jid, None);
    }
}

/// Zamknięcie karty: wyjście z pokoju albo „zamknął rozmowę” dla rozmówcy.
fn close_chat_tab(app: &AppHandle, id: AccountId, jid: &str) {
    let net = app.state::<Net>();
    let room = net.model().is_room(id, jid);
    if room {
        let _ = net.send(
            id,
            Command::LeaveRoom {
                room: jid.to_owned(),
            },
        );
    } else if app.state::<AppState>().chat_settings().send_typing {
        let _ = net.send(
            id,
            Command::SendChatState {
                to: jid.to_owned(),
                state: ChatState::Gone,
            },
        );
    }
    net.model().close_chat(id, jid);
    if room {
        // „Czaty” – pokój znika z listy otwartych (`recent-changed` przychodzi tylko przy zmianie ostatnich).
        let _ = app.emit("open-rooms-changed", ());
    }
    tabs_changed(app);
    crate::recent::touch(app);
    crate::tray::refresh_closed(app);
}

/// Zamyka wszystkie rozmowy (zamknięte okno rozmów); rozmówcy dostają „zamknął rozmowę”.
/// Na telefonie Wstecz tylko zamyka widok: pokoje zostają otwarte, wychodzi z nich „Opuść pokój”.
pub fn close_all_chats(app: &AppHandle) {
    let net = app.state::<Net>();
    let chats: Vec<(u32, String)> = net
        .model()
        .chats
        .iter()
        .map(|c| (c.account, c.jid.clone()))
        .collect();
    let send_typing = app.state::<AppState>().chat_settings().send_typing;
    for (account, jid) in chats {
        if cfg!(mobile) && net.model().keep_room(AccountId(account), &jid) {
            continue;
        }
        if net.model().is_room(AccountId(account), &jid) {
            let _ = net.send(AccountId(account), Command::LeaveRoom { room: jid.clone() });
        } else if send_typing {
            let _ = net.send(
                AccountId(account),
                Command::SendChatState {
                    to: jid.clone(),
                    state: ChatState::Gone,
                },
            );
        }
        // Zamknięte okno rozmów nie zeruje nieprzeczytanych.
        net.model().drop_chat(AccountId(account), &jid);
    }
    tabs_changed(app);
    crate::recent::touch(app);
    crate::tray::refresh_closed(app);
}

/// Okno rozmów zamyka się, bo zniknęła jego ostatnia karta (a nie z przycisku okna).
#[cfg(desktop)]
static CHAT_LEFT_EMPTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Ostatnia karta zamknięta – okno rozmów się zamyka. Zwraca `false`, gdy w tej chwili otworzyła się nowa rozmowa:
/// okno zostaje i ma wczytać karty od nowa.
#[tauri::command]
pub fn chat_window_leave(
    window: tauri::WebviewWindow,
    net: State<'_, Net>,
) -> Result<bool, String> {
    if window.label() != "chat" {
        return Err(tr!("Polecenie tylko dla okna rozmów"));
    }
    if !net.model().chats.is_empty() {
        return Ok(false);
    }
    #[cfg(desktop)]
    {
        use std::sync::atomic::Ordering;
        CHAT_LEFT_EMPTY.store(true, Ordering::SeqCst);
        if let Err(e) = window.close() {
            CHAT_LEFT_EMPTY.store(false, Ordering::SeqCst);
            return Err(e.to_string());
        }
    }
    Ok(true)
}

/// Okno rozmów zniknęło. Zamknięte przez użytkownika zamyka wszystkie karty. Zamknięte po ostatniej karcie – nie:
/// rozmowa otwarta, zanim okno zdążyło zniknąć (wejście do pokoju, nowa wiadomość), dostaje nowe okno.
pub fn chat_window_closed(app: &AppHandle) {
    #[cfg(desktop)]
    if CHAT_LEFT_EMPTY.swap(false, std::sync::atomic::Ordering::SeqCst) {
        if app.state::<Net>().model().chats.is_empty() {
            return;
        }
        let app = app.clone();
        // Poza wątkiem okien: budowa okna na niego czeka, a stare okno jest jeszcze chwilę na liście.
        tauri::async_runtime::spawn(async move {
            for _ in 0..100 {
                if !crate::platform::is_open(&app, "chat") {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            open_chat_window(&app, true);
        });
        return;
    }
    close_all_chats(app);
}

/// Okno ustawień (791×490 jak we wzorze).
#[tauri::command]
pub async fn open_settings(app: AppHandle, page: Option<String>) -> Result<(), String> {
    open_settings_at(&app, page.as_deref().and_then(settings_page))
}

/// Ustawienia na podanej stronie; `target` – nazwa strony albo miejsce na stronie „Dodatki”
/// (`addons::addons_target`), już sprawdzone. Otwarte okno przechodzi do niej zdarzeniem.
pub fn open_settings_at(app: &AppHandle, target: Option<&str>) -> Result<(), String> {
    let url = match target {
        Some(p) => format!("settings.html#{p}"),
        None => "settings.html".to_owned(),
    };
    let win = crate::platform::Win {
        label: "settings",
        title: &tr!("Ustawienia"),
        url,
        size: (791.0, 490.0),
        min_size: (600.0, 400.0),
    };
    if crate::platform::open(app, win, true)?
        && let Some(p) = target
    {
        let _ = app.emit("settings-page", p);
    }
    Ok(())
}

/// Nazwa strony ustawień z okna: tylko litery, cyfry i „-”, do 32 znaków.
fn settings_page(page: &str) -> Option<&str> {
    let ok = !page.is_empty()
        && page.len() <= 32
        && page.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    ok.then_some(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missed_messages_stop_at_the_last_read_one() {
        let mut map = MissedByChat::new();
        let key = || (AccountId(1), "ola@x".to_owned());
        let new = |b: &str| {
            Step::New(Missed {
                resource: String::new(),
                body: b.into(),
                time: 1,
                ids: Default::default(),
                encrypted: false,
                reply: Default::default(),
            })
        };
        note_missed(&mut map, key(), new("a"));
        note_missed(&mut map, key(), Step::Read);
        assert!(map[&key()].read && map[&key()].lines.is_empty());
        // Po własnej odpowiedzi przyszła wiadomość doręczona już inną drogą – licznika nie kasujemy.
        note_missed(&mut map, key(), Step::Known);
        assert!(!map[&key()].read && map[&key()].lines.is_empty());
        note_missed(&mut map, key(), new("b"));
        assert_eq!(map[&key()].lines[0].body, "b");
    }

    /// Odpowiedź z okna wtyczki trafia do sesji konta jeszcze w trakcie łączenia (logowanie wtyczki
    /// sieci), a zwykłe polecenie – dopiero do połączonego konta; bez sesji – błąd.
    #[test]
    fn session_commands_reach_connecting_account() {
        let net = Net::default();
        let reply = || Command::Plugin {
            name: "dialog-reply".into(),
            data: serde_json::json!({ "request": 2, "button": "ok", "values": {} }),
        };
        assert!(net.send_session(AccountId(1), reply()).is_err());
        let (h, mut rx) = Handle::channel();
        lock(&net.handles).insert(AccountId(1), h);
        // Konto łączy się (bez stanu „połączone” w modelu).
        assert!(net.send(AccountId(1), reply()).is_err());
        assert!(rx.try_recv().is_err());
        net.send_session(AccountId(1), reply()).unwrap();
        assert!(
            matches!(rx.try_recv(), Ok(Command::Plugin { name, .. }) if name == "dialog-reply")
        );
        // Sesja zakończona (odbiornik porzucony) – błąd, nie panika.
        drop(rx);
        assert!(net.send_session(AccountId(1), reply()).is_err());
    }

    #[test]
    fn net_groups_name_accounts_of_one_network_by_login() {
        let nets: BTreeMap<u32, (String, String)> = [
            (2, ("gg".into(), "GG".into())),
            (3, ("gg".into(), "GG".into())),
            (4, ("irc".into(), "IRC".into())),
        ]
        .into();
        let logins: BTreeMap<u32, String> =
            [(2, "123".into()), (3, "456".into()), (4, "ola".into())].into();
        let g = net_group_names(&nets, &logins);
        assert_eq!(g[&2], "GG (123)");
        assert_eq!(g[&3], "GG (456)");
        assert_eq!(g[&4], "IRC");
        assert!(!g.contains_key(&1)); // konto Jabber – grupy z listy

        // Widok listy: kontakty konta sieci w jednej grupie, Jabber – w swoich.
        let mut r = hejka_core::roster::RosterModel::default();
        let c = |jid: &str, groups: &[&str]| {
            hejka_core::contact::Contact::new(
                jid.into(),
                None,
                groups.iter().map(|g| (*g).to_owned()),
                hejka_core::contact::Subscription::Both,
                false,
            )
        };
        r.replace(AccountId(1), vec![c("ola@x", &["Praca"])]);
        r.replace(
            AccountId(4),
            vec![c("ewa@irc", &["Znajomi"]), c("jan@irc", &[])],
        );
        let v = r.view(&ViewOptions {
            show_offline: true,
            account_groups: Some(&g),
            ..Default::default()
        });
        let names: Vec<(&str, usize)> = v.iter().map(|x| (x.name.as_str(), x.total)).collect();
        assert!(
            names.contains(&("IRC", 2)) && names.contains(&("Praca", 1)),
            "{names:?}"
        );
        assert!(!names.iter().any(|(n, _)| *n == "Znajomi"));
    }

    #[test]
    fn light_commands_match_the_full_list() {
        let account = AccountId(1);
        let mut model = Model::default();
        model.open_chat(account, "ola@x");
        model.open_chat(account, "pokoj@muc.x");
        model.chats[1].room = Some(RoomState {
            subject: "Temat".into(),
            joined: true,
            ..RoomState::default()
        });
        for c in &model.chats {
            let full = chat_view(&model, c, None);
            let head = chat_head(&model, c, None, &chat_names(&model, c, None));
            assert_eq!(
                (head.name, head.availability, head.status),
                (full.name, full.availability, full.status)
            );
        }
        // Pokój – nazwa i stan; rozmowa z kontaktem, inne konto i nieznany adres – nic.
        let v = room_view(&model, account, "pokoj@muc.x", None).unwrap();
        assert_eq!(v.name, "pokoj (Temat)");
        assert!(v.room.joined);
        assert!(room_view(&model, account, "ola@x", None).is_none());
        assert!(room_view(&model, AccountId(2), "pokoj@muc.x", None).is_none());
        assert!(room_view(&model, account, "inny@muc.x", None).is_none());
        // Adres z okna sprawdzany jak w pozostałych komendach.
        assert!(bare_jid("").is_err() && bare_jid("pokój z odstępem@x").is_err());
    }

    #[test]
    fn plugin_conferences_show_contact_names() {
        use hejka_core::contact::{Contact, Subscription};
        use hejka_core::room::{Affiliation, Occupant, Role};
        let account = AccountId(1);
        let mut model = Model::default();
        let named = |jid: &str, name: Option<&str>| {
            Contact::new(
                jid.into(),
                name,
                Vec::<String>::new(),
                Subscription::Both,
                false,
            )
        };
        model.roster.replace(
            account,
            vec![named("555@gg", Some("Ala Testowa")), named("777@gg", None)],
        );
        let occ = |nick: &str| Occupant {
            nick: nick.into(),
            jid: None,
            affiliation: Affiliation::None,
            role: Role::Participant,
            availability: Availability::Available,
            status: String::new(),
        };
        let mut room = RoomState {
            nick: "1234".into(),
            joined: true,
            ..RoomState::default()
        };
        for n in ["1234", "555", "777", "888"] {
            room.occupants.insert(n.into(), occ(n));
        }
        model.open_chat(account, "43@rooms.gg");
        let mut c = model.chats.last().cloned().unwrap();
        c.room = Some(room);
        // Konto sieci GG: nazwy z listy (bez nazwy – login), nazwa zakładki z uczestników.
        let v = chat_view(&model, &c, Some("gg"));
        assert_eq!(v.net.as_deref(), Some("gg"));
        assert_eq!(v.names.len(), 1);
        assert_eq!(v.names["555"], "Ala Testowa");
        assert_eq!(v.name, "Ala Testowa, 777, 888");
        // Pokój Jabbera (konto bez sieci z wtyczki albo inna domena) – bez zmian.
        let v = chat_view(&model, &c, None);
        assert!(v.net.is_none() && v.names.is_empty());
        assert_eq!(v.name, "43");
        assert!(chat_view(&model, &c, Some("ggx")).net.is_none());
        // Więcej niż trzech uczestników – „…”.
        c.room
            .as_mut()
            .unwrap()
            .occupants
            .insert("999".into(), occ("999"));
        assert_eq!(
            chat_view(&model, &c, Some("gg")).name,
            "Ala Testowa, 777, 888, …"
        );
        // Listy programu (ostatnie rozmowy, „Powiadomienia”): nazwa jak w tytule okna, nie numer.
        let gg = ("gg".to_owned(), "GG".to_owned());
        let list = |m: &Model| room_list_name(m, account, "43@rooms.gg", Some(&gg));
        assert_eq!(list(&model), "Konferencja GG");
        model.chats.last_mut().unwrap().room = c.room.clone();
        assert_eq!(list(&model), "Konferencja GG: Ala Testowa, 777, 888, …");
        // Kanał z tytułem od wtyczki – nazwa jak w rozmowie.
        let r = model.chats.last_mut().unwrap().room.as_mut().unwrap();
        r.subject = "#pomoc – Linux PL".into();
        assert_eq!(list(&model), "#pomoc – Linux PL");
        model.chats.last_mut().unwrap().room = c.room.clone();
        // Pokój Jabbera, konto bez sieci z wtyczki, inna domena – nazwa z adresu.
        assert_eq!(room_list_name(&model, account, "43@rooms.gg", None), "43");
        let other = ("ggx".to_owned(), "X".to_owned());
        assert_eq!(
            room_list_name(&model, account, "43@rooms.gg", Some(&other)),
            "43"
        );
        assert_eq!(
            room_list_name(&model, account, "pokoj@conference.x.pl", Some(&gg)),
            "pokoj"
        );
    }

    #[test]
    fn group_names_are_cleaned() {
        assert_eq!(group_name("  Praca  ").unwrap(), "Praca");
        assert!(group_name("   ").is_err());
        assert!(group_name("\u{0}\u{7}").is_err());
        assert_eq!(
            group_name(&"x".repeat(1000)).unwrap().chars().count(),
            contact::MAX_NAME
        );
    }

    #[test]
    fn jids_are_checked() {
        assert!(bare_jid("ola@hejka.test").is_ok());
        assert!(bare_jid("").is_err());
        assert!(bare_jid("ola@").is_err());
    }

    /// Adres wpisany ręcznie w wyborze kontaktu (etap 12d R1) idzie do `chat_open`, `contact_add`,
    /// `room_invite` i `share_deliver` – granica danych sprawdzana w rdzeniu.
    #[test]
    fn typed_addresses_are_checked() {
        assert_eq!(peer_jid("  Ola@Hejka.Test ").unwrap(), "Ola@hejka.test");
        assert_eq!(
            peer_jid("ola@hejka.test/Telefon").unwrap(),
            "ola@hejka.test/Telefon"
        );
        assert_eq!(
            bare_jid("123456@gg.hejka.test").unwrap(),
            "123456@gg.hejka.test"
        );
        for bad in [
            "@hejka.test",
            "ola@",
            "ola@@hejka.test",
            "o la@hejka.test",
            "ola@hej ka.test",
            "ola\u{0}@hejka.test",
        ] {
            assert!(peer_jid(bad).is_err(), "{bad:?}");
        }
        assert!(peer_jid("ola@hejka.test/").is_err());
        assert!(bare_jid(&format!("{}@hejka.test", "a".repeat(1100))).is_err());
        assert!(bare_jid(&format!("ola@{}", "a".repeat(1100))).is_err());
    }

    #[test]
    fn settings_page_is_sanitized() {
        assert_eq!(settings_page("accounts"), Some("accounts"));
        assert_eq!(settings_page("../x"), None);
        assert_eq!(settings_page("a\"onload"), None);
        assert_eq!(settings_page(&"a".repeat(40)), None);
        assert_eq!(settings_page(""), None);
    }

    #[test]
    fn server_from_account() {
        assert_eq!(domain_of("jan@hejka.test"), "hejka.test");
        assert_eq!(domain_of("bez-domeny"), "");
    }
}

// ---------------------------------------------------------------- konsola XML

/// Konsola XML włączona albo wyłączona we wszystkich połączeniach.
pub fn set_console(app: &AppHandle, on: bool) {
    let net = app.state::<Net>();
    net.console.store(on, std::sync::atomic::Ordering::Relaxed);
    for h in lock(&net.handles).values() {
        h.send(Command::SetConsole(on));
    }
}

/// Okno konsoli XML.
#[tauri::command]
pub async fn open_console(app: AppHandle) -> Result<(), String> {
    let win = crate::platform::Win {
        label: "console",
        title: &tr!("Konsola XML"),
        url: "console.html".into(),
        size: (640.0, 480.0),
        min_size: (400.0, 300.0),
    };
    if !crate::platform::open(&app, win, true)? {
        set_console(&app, true);
    }
    Ok(())
}

/// Strofa wpisana w konsoli; poprawność sprawdza połączenie (błąd wraca jako komunikat).
#[tauri::command]
pub fn console_send(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    xml: String,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    if xml.len() > hejka_xmpp::console::MAX_RAW {
        return Err("Strofa jest za długa".into());
    }
    hejka_xmpp::console::parse_raw(&xml)?;
    net.send(account, Command::SendRaw(xml))
}

// ---------------------------------------------------------------- wizytówki

/// Rozmówca wizytówki do pokazania po otwarciu okna (konto, `None` – własna).
#[derive(Clone, Serialize)]
pub struct VCardTarget {
    account: u32,
    jid: Option<String>,
    /// Konferencja sieci wtyczki, z której otwarto wizytówkę uczestnika (od 0.9.14).
    #[serde(skip_serializing_if = "Option::is_none")]
    room: Option<String>,
}

/// Okno wizytówki: kontaktu albo własnej (`jid` `None`).
#[tauri::command]
pub async fn open_vcard(
    app: AppHandle,
    account: u32,
    jid: Option<String>,
    room: Option<String>,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let account = account_id(&state, account)?;
    let jid = jid.map(|j| bare_jid(&j)).transpose()?;
    let room = room.map(|r| bare_jid(&r)).transpose()?;
    let target = VCardTarget {
        account: account.0,
        jid,
        room,
    };
    *lock(&app.state::<Net>().vcard_target) = Some(target.clone());
    let _ = crate::platform::emit_to(&app, "vcard", "vcard-target", target);
    let win = crate::platform::Win {
        label: "vcard",
        title: &tr!("Wizytówka"),
        url: "vcard.html".into(),
        size: (678.0, 430.0),
        min_size: (560.0, 390.0),
    };
    crate::platform::open(&app, win, true).map(|_| ())
}

#[tauri::command]
pub fn vcard_target(net: State<'_, Net>) -> Option<VCardTarget> {
    lock(&net.vcard_target).clone()
}

#[tauri::command]
pub fn vcard_request(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: Option<String>,
    room: Option<String>,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let jid = jid.map(|j| bare_jid(&j)).transpose()?;
    // Konferencja (od 0.9.14) – tylko przy wizytówce kontaktu; sesja sprawdza, czy w niej jest.
    let room = room
        .filter(|_| jid.is_some())
        .map(|r| bare_jid(&r))
        .transpose()?;
    net.send(account, Command::RequestVCard { jid, room })
}

/// Zapis własnej wizytówki; pola z okna – nieznane odrzucane przy deserializacji, reszta przycinana.
#[tauri::command]
pub fn vcard_publish(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    card: hejka_core::vcard::VCard,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let mut card = card;
    card.clean();
    net.send(account, Command::PublishVCard(Box::new(card)))
}

// ---------------------------------------------------------------- zablokowani

/// Adres do zablokowania: konto (`nazwa@serwer`) albo cały serwer (domena).
fn block_target(jid: &str) -> Result<String, String> {
    let jid = jid.trim();
    if jid.contains('@') {
        bare_jid(jid)
    } else {
        hejka_core::jid::normalize_domain(jid).map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub fn blocked_list(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
) -> Result<Vec<String>, String> {
    let account = account_id(&state, account)?;
    Ok(net
        .model()
        .blocked
        .get(&account)
        .map(|l| l.iter().cloned().collect())
        .unwrap_or_default())
}

/// Zablokowanie albo odblokowanie adresów; wynik przychodzi jako zmiana listy od serwera.
#[tauri::command]
pub fn blocked_set(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jids: Vec<String>,
    block: bool,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    if jids.is_empty() || jids.len() > 1000 {
        return Err(tr!("Podaj od 1 do 1000 adresów"));
    }
    let jids = jids
        .iter()
        .map(|j| block_target(j))
        .collect::<Result<Vec<_>, _>>()?;
    net.send(account, Command::SetBlocked { jids, block })
}

/// Okno „Lista zablokowanych kontaktów” (393×306 jak we wzorze).
#[tauri::command]
pub async fn open_blocked(app: AppHandle) -> Result<(), String> {
    let win = crate::platform::Win {
        label: "blocked",
        title: &tr!("Lista zablokowanych kontaktów"),
        url: "blocked.html".into(),
        size: (393.0, 306.0),
        min_size: (330.0, 240.0),
    };
    crate::platform::open(&app, win, true).map(|_| ())
}

#[cfg(test)]
mod block_tests {
    #[test]
    fn added_name_drops_network_domain() {
        assert_eq!(added_name(None, "123@gg", true).as_deref(), Some("123"));
        assert_eq!(
            added_name(Some(" ".into()), "123@gg", true).as_deref(),
            Some("123")
        );
        assert_eq!(
            added_name(Some("Ala".into()), "123@gg", true).as_deref(),
            Some("Ala")
        );
        assert_eq!(added_name(None, "ala@jabber.pl", false), None);
    }

    use super::*;

    #[test]
    fn block_targets_are_checked() {
        assert_eq!(block_target(" spam@x.pl ").unwrap(), "spam@x.pl");
        assert_eq!(
            block_target("Spam.Example.ORG").unwrap(),
            "spam.example.org"
        );
        assert!(block_target("").is_err());
        assert!(block_target("a@").is_err());
        assert!(block_target("zła domena").is_err());
    }
}
