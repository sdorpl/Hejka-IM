//! Ostatnie rozmowy, trwałe nieprzeczytane i ostatnio zamknięte zakładki (etap 11): odczyt przy
//! starcie, zapis z opóźnieniem (i od razu przy zamknięciu programu), odświeżanie okien, zasobnika
//! i plakietki oraz komendy dla okien. Logika liczników – `model.rs` i `hejka_core::recent`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use hejka_core::account::AccountId;
use hejka_core::chat_state::{self, ChatStates};
use hejka_core::contact::Availability;
use hejka_core::events::{self, EventKind, Events};
use hejka_core::recent::{self, Recent, RecentKind};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::net::{Net, account_id, now, peer_jid};
use crate::state::AppState;

/// Co ile sekund zapisywać zmienioną listę.
const SAVE_DELAY: Duration = Duration::from_secs(3);

/// Ostatnio rozesłana wersja listy (żeby nie odświeżać okien bez zmian).
static EMITTED: AtomicU64 = AtomicU64::new(0);
/// Jak [`EMITTED`] dla wyciszeń i ukryć rozmów.
static FLAGS_EMITTED: AtomicU64 = AtomicU64::new(0);
/// Zapis w toku – jeden naraz (zapis z pętli i przy zamknięciu programu).
static SAVING: Mutex<()> = Mutex::new(());

/// Wczytuje listę przy starcie. Uszkodzony plik – odłożony obok, komunikat i odbudowa z archiwum;
/// brak pliku – odbudowa z archiwum (w tle).
pub fn init(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let path = state.data_path(recent::FILE);
    let known = state.account_ids();
    let existed = path.exists();
    let mut rebuild = !existed;
    let loaded = match Recent::load(&path, &known, settings.chat.remember_unread, now()) {
        Ok(l) => {
            if let Some(aside) = &l.quarantined {
                state.push_notice(tr!("Lista ostatnich rozmów była uszkodzona (odłożono ją jako {file}) – zostanie odtworzona z archiwum.", file = aside.display()));
                rebuild = true;
            }
            l.value
        }
        Err(e) => {
            state.push_notice(tr!(
                "Nie można wczytać listy ostatnich rozmów: {error}",
                error = e
            ));
            Recent::default()
        }
    };
    let mut events = match Events::load(&state.data_path(events::FILE), &known, now()) {
        Ok(l) => {
            if let Some(aside) = &l.quarantined {
                state.push_notice(tr!(
                    "Lista zdarzeń była uszkodzona (odłożono ją jako {file}).",
                    file = aside.display()
                ));
            }
            l.value
        }
        Err(e) => {
            state.push_notice(tr!("Nie można wczytać listy zdarzeń: {error}", error = e));
            Events::default()
        }
    };
    crate::i18n::restate_events(&mut events);
    let flags = match ChatStates::load(&state.data_path(chat_state::FILE), &known, now()) {
        Ok(l) => {
            if let Some(aside) = &l.quarantined {
                state.push_notice(tr!(
                    "Lista wyciszonych i ukrytych rozmów była uszkodzona (odłożono ją jako {file}).",
                    file = aside.display()
                ));
            }
            l.value
        }
        Err(e) => {
            state.push_notice(tr!(
                "Nie można wczytać listy wyciszonych i ukrytych rozmów: {error}",
                error = e
            ));
            ChatStates::default()
        }
    };
    {
        let net = app.state::<Net>();
        let mut m = net.model();
        m.recent = loaded;
        m.chat_state = flags;
        m.events = events;
        m.recent_bodies = settings.chat.archive;
        m.room_notices = settings.chat.room_notices;
        m.event_kinds = settings.notify.events;
        m.recent_dirty = !settings.chat.remember_unread && existed;
    }
    if rebuild && settings.chat.archive {
        let app = app.clone();
        std::thread::spawn(move || rebuild_from_archive(&app, &known));
    }
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(SAVE_DELAY);
            crate::net::expire_messages(&app);
            save(&app);
            // Zmiany spoza zdarzeń sieci (np. wysłana wiadomość) – najpóźniej tu.
            touch(&app);
        }
    });
}

/// Odbudowa z końców plików archiwum (brak albo uszkodzenie listy).
fn rebuild_from_archive(app: &AppHandle, accounts: &[AccountId]) {
    let state = app.state::<AppState>();
    let net = app.state::<Net>();
    for &a in accounts {
        let tails = net.archive(&state, |ar| ar.tails(a)).unwrap_or_default();
        let mut m = net.model();
        m.recent.rebuild(a, &tails, true);
        m.touch_recent();
    }
    touch(app);
}

/// Zapis list (ostatnie rozmowy, zdarzenia), gdy się zmieniły.
pub fn save(app: &AppHandle) {
    let _guard = SAVING.lock().unwrap_or_else(|p| p.into_inner());
    let (recent, events, flags) = {
        let net = app.state::<Net>();
        let mut m = net.model();
        let recent = m.recent_dirty.then(|| m.recent.clone());
        let events = m.events_dirty.then(|| m.events.clone());
        m.recent_dirty = false;
        m.events_dirty = false;
        let flags = m.chat_state_dirty.then(|| m.chat_state.clone());
        m.chat_state_dirty = false;
        (recent, events, flags)
    };
    let state = app.state::<AppState>();
    if let Some(r) = recent
        && let Err(e) = r.save(&state.data_path(recent::FILE))
    {
        app.state::<Net>().model().recent_dirty = true;
        eprintln!("Hejka IM: nie zapisano listy ostatnich rozmów: {e}");
    }
    if let Some(ev) = events
        && let Err(e) = ev.save(&state.data_path(events::FILE))
    {
        app.state::<Net>().model().events_dirty = true;
        eprintln!("Hejka IM: nie zapisano listy zdarzeń: {e}");
    }
    if let Some(f) = flags
        && let Err(e) = f.save(&state.data_path(chat_state::FILE))
    {
        app.state::<Net>().model().chat_state_dirty = true;
        eprintln!("Hejka IM: nie zapisano stanów rozmów: {e}");
    }
}

/// Po zmianie modelu: gdy lista się zmieniła – okna, zasobnik i plakietka.
pub fn touch(app: &AppHandle) {
    let (generation, unread, events, flags) = {
        let net = app.state::<Net>();
        let m = net.model();
        (
            m.recent_generation(),
            m.total_unread(),
            m.unread_events(),
            m.chat_state_generation(),
        )
    };
    if FLAGS_EMITTED.swap(flags, Ordering::Relaxed) != flags {
        let _ = app.emit("chat-flags-changed", ());
    }
    if EMITTED.swap(generation, Ordering::Relaxed) == generation {
        return;
    }
    crate::tray::refresh(app);
    crate::platform::set_unread_badge(app, unread, events);
    let _ = app.emit("recent-changed", ());
}

/// Zmiana ustawień: początki wiadomości tylko z zapisem rozmów, rodzaje zdarzeń w widoku.
pub fn settings_changed(app: &AppHandle) {
    let settings = app.state::<AppState>().settings();
    {
        let net = app.state::<Net>();
        let mut m = net.model();
        m.recent_bodies = settings.chat.archive;
        m.room_notices = settings.chat.room_notices;
        m.set_event_kinds(settings.notify.events);
    }
    touch(app);
}

// ---------------------------------------------------------------- widoki

#[derive(Serialize)]
pub struct RecentView {
    account: u32,
    /// Nazwa konta (tylko przy wielu kontach).
    account_name: Option<String>,
    jid: String,
    kind: RecentKind,
    name: String,
    availability: Availability,
    time: i64,
    outgoing: bool,
    preview: String,
    unread: u32,
    fresh: bool,
    /// Wyciszona (stan wspólny z siecią wtyczki).
    muted: bool,
}

/// Ostatnie rozmowy wszystkich kont: nieprzeczytane na górze, potem od najnowszej; do liczby
/// z ustawień (nieprzeczytane zawsze).
#[tauri::command]
pub fn recent_list(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
) -> Vec<RecentView> {
    let nets = crate::net::account_nets(&app);
    let limit = state.chat_settings().recent_chats as usize;
    let accounts = state.accounts();
    let many = accounts.len() > 1;
    let m = net.model();
    let now = now();
    let mut all: Vec<_> = m.shown_recent().collect();
    all.retain(|(a, _)| accounts.iter().any(|x| x.id == a.0));
    all.sort_by_key(|(_, e)| !e.is_unread());
    let mut out = Vec::new();
    for (a, e) in all {
        if out.len() >= limit && !e.is_unread() {
            continue;
        }
        let own_bare = accounts
            .iter()
            .find(|x| x.id == a.0)
            .map(|x| x.jid.as_str());
        let name = match e.kind {
            RecentKind::Room => crate::net::room_list_name(&m, a, &e.jid, nets.get(&a.0)),
            _ => crate::net::peer_name(&m, a, own_bare, &e.jid),
        };
        let availability = match e.kind {
            RecentKind::Chat => m.roster.presence(a, &e.jid).0,
            _ => Availability::Unavailable,
        };
        out.push(RecentView {
            account: a.0,
            account_name: many.then(|| own_bare.unwrap_or_default().to_owned()),
            jid: e.jid.clone(),
            kind: e.kind,
            name,
            availability,
            time: e.time,
            outgoing: e.outgoing,
            preview: e.preview.clone(),
            unread: e.unread,
            fresh: e.fresh,
            muted: m.chat_state.get(a, &e.jid).is_muted(now),
        });
    }
    out
}

/// Liczniki dla okna listy (ikona widoku, tytuł).
#[derive(Serialize)]
pub struct UnreadSummary {
    /// Nieprzeczytane wiadomości.
    messages: u32,
    /// Nieodczytane zdarzenia widoku „Powiadomienia” (rozmowa z nowymi = jedno zdarzenie).
    events: usize,
}

#[tauri::command]
pub fn unread_summary(net: State<'_, Net>) -> UnreadSummary {
    let m = net.model();
    UnreadSummary {
        messages: m.total_unread(),
        events: m.unread_events(),
    }
}

#[tauri::command]
pub fn unread_mark_read(app: AppHandle, account: u32, jid: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    let account = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    app.state::<Net>()
        .model()
        .mark_read_everywhere(account, &jid);
    crate::platform::message_seen(&app, account.0, &jid);
    let _ = app
        .state::<Net>()
        .send(account, hejka_xmpp::Command::MarkRead { jid });
    let _ = crate::platform::emit_to(&app, "chat", "chat-tabs-changed", ());
    touch(&app);
    Ok(())
}

/// „Oznacz jako nieprzeczytane”: znak tylko w tym programie, rozmówca i inne urządzenia o nim nie wiedzą.
#[tauri::command]
pub fn unread_mark_unread(app: AppHandle, account: u32, jid: String) -> Result<(), String> {
    let account = account_id(&app.state::<AppState>(), account)?;
    let jid = peer_jid(&jid)?;
    app.state::<Net>().model().mark_unread(account, &jid);
    touch(&app);
    Ok(())
}

/// „Oznacz wszystkie jako przeczytane” (`account` – tylko jednego konta).
#[tauri::command]
pub fn unread_mark_all_read(app: AppHandle, account: Option<u32>) -> Result<(), String> {
    let state = app.state::<AppState>();
    let account = account.map(|a| account_id(&state, a)).transpose()?;
    let net = app.state::<Net>();
    // Wpisy wtyczek nie mają konta – przeczytane tylko przy „wszystkie”.
    let keys = if account.is_none() {
        news_keys(&net.model().events, |_| true)
    } else {
        Vec::new()
    };
    let read = net.model().mark_all_read(account);
    send_news_read(&app, keys);
    for (account, jid) in read {
        crate::platform::message_seen(&app, account.0, &jid);
        let _ = net.send(account, hejka_xmpp::Command::MarkRead { jid });
    }
    let _ = crate::platform::emit_to(&app, "chat", "chat-tabs-changed", ());
    touch(&app);
    Ok(())
}

/// „Usuń z widoku” – archiwum zostaje.
#[tauri::command]
pub fn recent_remove(app: AppHandle, account: u32, jid: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    let account = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    app.state::<Net>().model().remove_recent(account, &jid);
    touch(&app);
    Ok(())
}

/// „Usuń wszystko z widoku” – nieprzeczytane zostają.
#[tauri::command]
pub fn recent_clear(app: AppHandle) {
    {
        let net = app.state::<Net>();
        let mut m = net.model();
        m.clear_recent();
        m.edit_events(|e| e.clear_read());
    }
    touch(&app);
}

// ---------------------------------------------------------------- inne zdarzenia

#[derive(Serialize)]
pub struct EventView {
    id: u64,
    account: u32,
    /// Nazwa konta (tylko przy wielu kontach).
    account_name: Option<String>,
    kind: EventKind,
    jid: String,
    /// Nazwa kontaktu albo pokoju; błąd konta – adres konta.
    name: String,
    text: String,
    time: i64,
    read: bool,
    /// Wpis wtyczki: identyfikator wtyczki, adres `https://` (pusty – bez adresu).
    #[serde(skip_serializing_if = "Option::is_none")]
    plugin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    /// Ikona źródła wtyczki (adres `data:` z paczki).
    #[serde(skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
}

/// Inne zdarzenia widoku „Powiadomienia”, od najnowszego (hasło zaproszenia nie trafia do okna).
#[tauri::command]
pub fn events_list(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
) -> Vec<EventView> {
    let accounts = state.accounts();
    let mut icons: std::collections::HashMap<String, std::collections::BTreeMap<String, String>> =
        Default::default();
    let many = accounts.len() > 1;
    let nets = crate::net::account_nets(&app);
    let m = net.model();
    m.events
        .items()
        .iter()
        .filter(|e| m.event_kinds.allows(e.kind))
        .filter_map(|e| {
            // Wpis wtyczki (API 3): nazwa źródła, tytuł i opis.
            if let Some(n) = &e.news {
                return Some(EventView {
                    id: e.id,
                    account: 0,
                    account_name: None,
                    kind: e.kind,
                    jid: String::new(),
                    name: n.source_name.clone(),
                    text: if e.text.is_empty() {
                        n.title.clone()
                    } else {
                        format!("{} – {}", n.title, e.text)
                    },
                    time: e.time,
                    read: e.read,
                    plugin: Some(n.plugin.clone()),
                    url: Some(n.url.clone()),
                    icon: (!n.icon.is_empty())
                        .then(|| {
                            icons
                                .entry(n.plugin.clone())
                                .or_insert_with(|| crate::plugins::plugin_icons(&app, &n.plugin))
                                .get(&n.icon)
                                .cloned()
                        })
                        .flatten(),
                });
            }
            // Komunikat programu – bez konta.
            if e.kind == EventKind::Notice {
                return Some(EventView {
                    id: e.id,
                    account: 0,
                    account_name: None,
                    kind: e.kind,
                    jid: String::new(),
                    name: tr!("Komunikat"),
                    text: e.text.clone(),
                    time: e.time,
                    read: e.read,
                    plugin: None,
                    url: None,
                    icon: None,
                });
            }
            let acc = accounts.iter().find(|x| x.id == e.account)?;
            let name = match e.kind {
                EventKind::Error => acc.jid.clone(),
                EventKind::Invite | EventKind::FileDone
                    if e.kind == EventKind::Invite
                        || nets
                            .get(&e.account)
                            .is_some_and(|(d, _)| crate::pinned::net_room(&e.jid, d)) =>
                {
                    crate::net::room_list_name(
                        &m,
                        AccountId(e.account),
                        &e.jid,
                        nets.get(&e.account),
                    )
                }
                _ => m.roster.display_name(AccountId(e.account), &e.jid),
            };
            Some(EventView {
                id: e.id,
                account: e.account,
                account_name: many.then(|| acc.jid.clone()),
                kind: e.kind,
                jid: e.jid.clone(),
                name,
                text: e.text.clone(),
                time: e.time,
                read: e.read,
                plugin: None,
                url: None,
                icon: None,
            })
        })
        .collect()
}

/// Komunikat okna głównego (ostrzeżenie, wynik działania) – wpis w widoku „Powiadomienia”
/// zamiast paska; `false` – rodzaj wyłączony, okno pokazuje pasek.
#[tauri::command]
pub fn notice_add(app: AppHandle, text: String) -> Result<bool, String> {
    let added = app
        .state::<Net>()
        .model()
        .add_notice(&text, crate::net::now())?;
    touch(&app);
    Ok(added)
}

/// Nieprzeczytane wpisy wtyczek sieci z kluczem (`news-item` z `key`, od 0.9.14), które spełniają
/// `pick`: konto sesji, źródło i klucz – do zdarzenia `news-read`.
fn news_keys(
    events: &Events,
    pick: impl Fn(&events::EventEntry) -> bool,
) -> Vec<(u32, String, String)> {
    events
        .items()
        .iter()
        .filter(|e| !e.read && pick(e))
        .filter_map(|e| {
            let n = e.news.as_ref()?;
            let k = n.notify.as_ref()?;
            Some((k.account, n.source.clone(), k.key.clone()))
        })
        .collect()
}

/// Wpisy przeczytane w widoku „Powiadomienia” – do sesji kont wtyczek sieci (`news-read`); konto
/// rozłączone – nic (wtyczka zna stan z sieci po połączeniu).
fn send_news_read(app: &AppHandle, keys: Vec<(u32, String, String)>) {
    let net = app.state::<Net>();
    for (account, source, key) in keys {
        let _ = net.send(
            AccountId(account),
            hejka_xmpp::Command::Plugin {
                name: "news-read".into(),
                data: serde_json::json!({ "source": source, "key": key }),
            },
        );
    }
}

#[tauri::command]
pub fn event_mark_read(app: AppHandle, id: u64) {
    let keys = {
        let net = app.state::<Net>();
        let mut m = net.model();
        let keys = news_keys(&m.events, |e| e.id == id);
        m.edit_events(|e| e.mark_read(id));
        keys
    };
    send_news_read(&app, keys);
    touch(&app);
}

/// „Usuń z widoku”.
#[tauri::command]
pub fn event_remove(app: AppHandle, id: u64) {
    app.state::<Net>().model().edit_events(|e| e.remove(id));
    touch(&app);
}

/// Wykonuje zdarzenie (przeczytane): rozmowa, dołączanie do pokoju z zaproszenia, transfery,
/// ustawienia kont. Prośba o autoryzację – pasek nad listą kontaktów (okno samo wraca do listy).
#[tauri::command]
pub async fn event_open(app: AppHandle, id: u64) -> Result<(), String> {
    let entry = {
        let net = app.state::<Net>();
        let mut m = net.model();
        let entry = m
            .events
            .get(id)
            .cloned()
            .ok_or_else(|| tr!("Nie ma takiego zdarzenia."))?;
        let keys = news_keys(&m.events, |e| e.id == id);
        m.edit_events(|e| e.mark_read(id));
        (entry, keys)
    };
    let (entry, keys) = entry;
    send_news_read(&app, keys);
    touch(&app);
    match entry.kind {
        EventKind::Auth | EventKind::Notice => Ok(()),
        EventKind::AuthRevoked | EventKind::Online => {
            crate::net::chat_open(app, entry.account, entry.jid).await
        }
        EventKind::Invite => {
            crate::rooms::open_room_join(
                app,
                Some(crate::rooms::JoinTarget::new(
                    Some(entry.account),
                    entry.jid,
                    entry.password.unwrap_or_default(),
                )),
            )
            .await
        }
        EventKind::FileDone => crate::files::open_transfers(app).await,
        EventKind::Error => crate::net::open_settings(app, Some("accounts".to_owned())).await,
        // Wpis wtyczki: rozmowa w programie (wtyczka sieci, od 0.9.9), inaczej strona w
        // przeglądarce (adres sprawdzony przy dodaniu i przy odczycie).
        EventKind::News => {
            let Some(n) = entry.news else { return Ok(()) };
            // Konto rozłączone – komunikat programu, bez odsyłania do strony sieci.
            if let Some(t) = n.open {
                return recent_open(app, t.account, t.jid, t.room).await;
            }
            if n.url.is_empty() {
                Ok(())
            } else {
                crate::services::open_url(app, n.url)
            }
        }
    }
}

#[derive(Serialize)]
pub struct ClosedTabView {
    account: u32,
    jid: String,
    room: bool,
    name: String,
}

/// Ostatnio zamknięte zakładki (menu okna rozmów, menu kompaktowe na Androidzie).
#[tauri::command]
pub fn closed_tabs_list(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
) -> Vec<ClosedTabView> {
    let nets = crate::net::account_nets(&app);
    let m = net.model();
    let accounts = state.accounts();
    m.closed_tabs
        .iter()
        .map(|t| {
            let own = accounts
                .iter()
                .find(|a| a.id == t.account)
                .map(|a| a.jid.as_str());
            ClosedTabView {
                account: t.account,
                jid: t.jid.clone(),
                room: t.room,
                name: if t.room {
                    crate::net::room_list_name(
                        &m,
                        AccountId(t.account),
                        &t.jid,
                        nets.get(&t.account),
                    )
                } else {
                    crate::net::peer_name(&m, AccountId(t.account), own, &t.jid)
                },
            }
        })
        .collect()
}

/// Otwiera rozmowę z listy ostatnich (albo ostatnio zamkniętą zakładkę). Pokój – ponowne wejście
/// z zapamiętanym pseudonimem (albo nazwą konta).
#[tauri::command]
pub async fn recent_open(
    app: AppHandle,
    account: u32,
    jid: String,
    room: bool,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let id = account_id(&state, account)?;
    let jid = peer_jid(&jid)?;
    if !room {
        return crate::net::chat_open(app.clone(), account, jid).await;
    }
    let net = app.state::<Net>();
    if net.model().is_room(id, &jid) {
        return crate::net::open_tab(&app, id, &jid, true);
    }
    let remembered = net
        .model()
        .closed_tabs
        .iter()
        .find(|t| t.account == account && t.jid == jid)
        .map(|t| t.nick.clone())
        .filter(|n| !n.is_empty());
    let nick = remembered.unwrap_or_else(|| {
        state
            .accounts()
            .into_iter()
            .find(|a| a.id == account)
            .and_then(|a| a.jid.split('@').next().map(str::to_owned))
            .unwrap_or_else(|| "hejka".to_owned())
    });
    crate::rooms::join_with_nick(&app, id, &jid, &nick)
}

/// Napisy ostatnio zamkniętych zakładek (menu zasobnika).
pub fn closed_names(app: &AppHandle) -> Vec<String> {
    let state = app.state::<AppState>();
    let net = app.state::<Net>();
    let nets = crate::net::account_nets(app);
    closed_tabs_list(app.clone(), state, net)
        .into_iter()
        .map(|t| {
            // Konferencja sieci z wtyczki ma już w nazwie „Konferencja …”.
            if t.room && !nets.contains_key(&t.account) {
                tr!("{name} (pokój)", name = t.name)
            } else {
                t.name
            }
        })
        .collect()
}

/// Otwiera `n`-tą ostatnio zamkniętą zakładkę (menu zasobnika); błąd – komunikat w oknie listy.
pub fn open_closed(app: &AppHandle, n: usize) {
    let tab = app.state::<Net>().model().closed_tabs.get(n).cloned();
    let Some(t) = tab else { return };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = recent_open(app.clone(), t.account, t.jid, t.room).await {
            let _ = app.emit("notice", e);
        }
    });
}
