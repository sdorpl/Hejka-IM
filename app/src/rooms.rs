//! Pokoje rozmów w aplikacji: okna „Dołącz do pokoju rozmów” (wzór `frmChatJoin`, 265×273),
//! „Utwórz nowy pokój rozmów” (`frmChatCreate`, 266×322) i „Konfiguracja pokoju”
//! (`frmChatConfig`, 433×535), komendy pokoi i zdarzenia pokoi dla okien. Argumenty komend –
//! obce dane z okna, sprawdzane tutaj.

use std::collections::HashMap;
use std::sync::Mutex;

use hejka_core::account::{AccountId, Secret};
use hejka_core::contact;
use hejka_core::room::{self, Affiliation, Form};
use hejka_xmpp::Command;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::model::Ui;
use crate::net::{Net, account_id, bare_jid, lock, open_chat_window};
use crate::state::AppState;

/// Najdłuższy identyfikator nowego pokoju (jak w oknie wzoru).
const MAX_ROOM_NAME: usize = 64;
/// Najdłuższe hasło pokoju.
const MAX_ROOM_PASSWORD: usize = 256;

/// Wejścia do pokoi zlecone przez użytkownika (pokój → pokazać konfigurację po utworzeniu)
/// i cel okien dołączania i konfiguracji.
#[derive(Default)]
pub struct RoomWishes {
    joins: Mutex<HashMap<(u32, String), bool>>,
    join_target: Mutex<Option<JoinTarget>>,
    create_target: Mutex<Option<CreateTarget>>,
    config_target: Mutex<Option<RoomRef>>,
    /// Konta, dla których użytkownik zlecił nową konferencję sieci wtyczki – adres pokoju nadaje
    /// sieć, więc pierwszy pokój, do którego sesja wejdzie, otwiera okno rozmów.
    plugin_creates: Mutex<std::collections::HashSet<u32>>,
}

/// Użytkownik zlecił konferencję sieci wtyczki na koncie `account` (okno pokoju po wejściu).
pub(crate) fn wish_plugin_room(net: &Net, account: u32) {
    lock(&net.rooms.plugin_creates).insert(account);
}

/// Użytkownik przyjął zaproszenie do pokoju – okno pokoju po wejściu.
pub(crate) fn wish_join(net: &Net, account: u32, room: &str) {
    lock(&net.rooms.joins).insert((account, room.to_owned()), false);
}

/// Okno konferencji, do której sesja wtyczki weszła (akcja `open` z `room`). Akcja może wyprzedzić
/// zdarzenie wejścia, więc najpierw zostaje życzenie: okno otwiera zdarzenie albo – gdy pokój już jest –
/// ta funkcja; nigdy oba.
pub(crate) fn open_joined(app: &AppHandle, account: u32, room: &str) -> Result<(), String> {
    let net = app.state::<Net>();
    wish_join(&net, account, room);
    let known = net.model().is_room(AccountId(account), room);
    if known && take_wish(&net, account, room) {
        return crate::net::open_tab(app, AccountId(account), room, true);
    }
    Ok(())
}

fn take_wish(net: &Net, account: u32, room: &str) -> bool {
    lock(&net.rooms.joins)
        .remove(&(account, room.to_owned()))
        .is_some()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoomRef {
    account: u32,
    room: String,
}

/// Wypełnienie okna dołączania (np. z zaproszenia). `nick` i `hint` – po odmowie z braku hasła:
/// pseudonim z próby i opis błędu do podpowiedzi pola hasła (kursor w tym polu).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct JoinTarget {
    account: Option<u32>,
    room: String,
    password: String,
    nick: String,
    hint: String,
}

/// Najdłuższy opis błędu w podpowiedzi okna dołączania.
const MAX_HINT: usize = 512;

impl JoinTarget {
    /// Pola okna z limitami (dane mogą przyjść z okna albo z serwera).
    fn clamp(mut self) -> Self {
        self.nick = self.nick.chars().take(room::MAX_NICK).collect();
        self.hint = self.hint.chars().take(MAX_HINT).collect();
        self
    }
}

/// Wypełnienie okna tworzenia pokoju (konto i serwer pokoi z listy pokoi rozmów).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct CreateTarget {
    account: u32,
    server: String,
}

impl JoinTarget {
    pub(crate) fn new(account: Option<u32>, room: String, password: String) -> Self {
        Self {
            account,
            room,
            password,
            ..Default::default()
        }
    }
}

/// Adres pokoju: `nazwa@serwer`, bez zasobu, małymi literami (tak jak odsyła go pokój –
/// nodeprep), żeby zakładka i życzenia wejścia pasowały do zdarzeń z sieci.
fn room_jid(room: &str) -> Result<String, String> {
    let jid = bare_jid(room)?.to_lowercase();
    if !jid.contains('@') {
        return Err(tr!("Podaj adres pokoju w postaci nazwa@serwer"));
    }
    Ok(jid)
}

fn nick(n: &str) -> Result<String, String> {
    let n = room::clean_nick(n).ok_or_else(|| tr!("Podaj pseudonim"))?;
    hejka_core::jid::check_resource(&n).map_err(|e| e.to_string())?;
    Ok(n)
}

fn password(p: Option<String>) -> Result<Option<Secret>, String> {
    match p {
        Some(p) if !p.is_empty() => {
            if p.chars().count() > MAX_ROOM_PASSWORD || p.chars().any(char::is_control) {
                return Err(tr!("Nieprawidłowe hasło pokoju"));
            }
            Secret::new(p).map(Some).map_err(|e| e.to_string())
        }
        _ => Ok(None),
    }
}

/// Adres nowego pokoju z identyfikatora i serwera.
fn new_room(name: &str, server: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(tr!("Podaj identyfikator nowego pokoju"));
    }
    if name.chars().count() > MAX_ROOM_NAME {
        return Err(tr!("Identyfikator pokoju jest za długi"));
    }
    let server = hejka_core::jid::normalize_domain(server.trim()).map_err(|e| e.to_string())?;
    room_jid(&format!("{}@{server}", name.to_lowercase()))
}

fn open_window(app: &AppHandle, label: &str, title: &str, size: (f64, f64)) -> Result<(), String> {
    let win = crate::platform::Win {
        label,
        title,
        url: format!("{label}.html"),
        size,
        min_size: size,
    };
    crate::platform::open(app, win, true).map(|_| ())
}

// ---------------------------------------------------------------- okna

#[tauri::command]
pub async fn open_room_join(app: AppHandle, target: Option<JoinTarget>) -> Result<(), String> {
    let target = target.unwrap_or_default().clamp();
    *lock(&app.state::<Net>().rooms.join_target) = Some(target.clone());
    let _ = crate::platform::emit_to(&app, "room-join", "join-target", target);
    open_window(
        &app,
        "room-join",
        &tr!("Dołącz do pokoju rozmów"),
        (265.0, 273.0),
    )
}

#[tauri::command]
pub fn room_create_target(net: State<'_, Net>) -> Option<CreateTarget> {
    lock(&net.rooms.create_target).take()
}

#[tauri::command]
pub fn room_join_target(net: State<'_, Net>) -> Option<JoinTarget> {
    lock(&net.rooms.join_target).take()
}

#[tauri::command]
pub async fn open_room_create(app: AppHandle, target: Option<CreateTarget>) -> Result<(), String> {
    if let Some(t) = &target {
        hejka_core::jid::normalize_domain(t.server.trim()).map_err(|e| e.to_string())?;
    }
    *lock(&app.state::<Net>().rooms.create_target) = target.clone();
    if let Some(t) = target {
        let _ = crate::platform::emit_to(&app, "room-create", "create-target", t);
    }
    open_window(
        &app,
        "room-create",
        &tr!("Utwórz nowy pokój rozmów"),
        (266.0, 322.0),
    )
}

#[tauri::command]
pub async fn open_room_config(app: AppHandle, account: u32, room: String) -> Result<(), String> {
    let account = account_id(&app.state::<AppState>(), account)?;
    let target = RoomRef {
        account: account.0,
        room: room_jid(&room)?,
    };
    *lock(&app.state::<Net>().rooms.config_target) = Some(target.clone());
    let _ = crate::platform::emit_to(&app, "room-config", "room-config-target", target);
    open_window(
        &app,
        "room-config",
        &tr!("Konfiguracja pokoju"),
        (433.0, 535.0),
    )
}

#[tauri::command]
pub fn room_config_target(net: State<'_, Net>) -> Option<RoomRef> {
    lock(&net.rooms.config_target).clone()
}

/// Dane domyślne okien: połączone konta, pseudonim (nazwa konta), serwer pokoi.
#[derive(Serialize)]
pub struct RoomDefaults {
    accounts: Vec<(u32, String)>,
    nick: String,
    server: String,
}

#[tauri::command]
pub fn room_defaults(state: State<'_, AppState>, net: State<'_, Net>) -> RoomDefaults {
    let online: Vec<(u32, String)> = {
        let model = net.model();
        state
            .accounts()
            .into_iter()
            .filter(|a| {
                matches!(
                    model.conn.get(&AccountId(a.id)),
                    Some(crate::model::ConnState::Online { .. })
                )
            })
            .map(|a| (a.id, a.jid))
            .collect()
    };
    let first = online.first().map(|(_, j)| j.clone()).unwrap_or_default();
    let (local, domain) = first.split_once('@').unwrap_or(("", ""));
    RoomDefaults {
        nick: local.to_owned(),
        server: if domain.is_empty() {
            String::new()
        } else {
            format!("conference.{domain}")
        },
        accounts: online,
    }
}

// ---------------------------------------------------------------- komendy

#[tauri::command]
pub fn room_join(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    room: String,
    nick: String,
    password: Option<String>,
    history: bool,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let room = room_jid(&room)?;
    let cmd = Command::JoinRoom {
        room: room.clone(),
        nick: self::nick(&nick)?,
        password: self::password(password)?,
        history,
    };
    lock(&net.rooms.joins).insert((account.0, room), false);
    net.send(account, cmd)
}

/// Wejście do ulubionego pokoju po połączeniu (bez okna; błędy – komunikat).
pub(crate) fn join_quietly(app: &AppHandle, account: AccountId, room: &str, nick: &str) {
    let net = app.state::<Net>();
    let (Ok(room), Ok(nick)) = (room_jid(room), self::nick(nick)) else {
        let _ = app.emit(
            "notice",
            tr!(
                "Nie można wejść do pokoju {room}: błędny adres albo pseudonim",
                room = room
            ),
        );
        return;
    };
    lock(&net.rooms.joins).insert((account.0, room.clone()), false);
    let cmd = Command::JoinRoom {
        room,
        nick,
        password: None,
        history: true,
    };
    if let Err(e) = net.send(account, cmd) {
        let _ = app.emit("notice", e);
    }
}

/// Wejście do pokoju z listy ostatnich rozmów (albo ostatnio zamkniętej zakładki).
pub(crate) fn join_with_nick(
    app: &AppHandle,
    account: AccountId,
    room: &str,
    nick: &str,
) -> Result<(), String> {
    let net = app.state::<Net>();
    let room = room_jid(room)?;
    let cmd = Command::JoinRoom {
        room: room.clone(),
        nick: self::nick(nick)?,
        password: None,
        history: true,
    };
    lock(&net.rooms.joins).insert((account.0, room), false);
    net.send(account, cmd)
}

#[tauri::command]
pub fn room_create(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    name: String,
    nick: String,
    server: String,
    show_config: bool,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let room = new_room(&name, &server)?;
    let cmd = Command::JoinRoom {
        room: room.clone(),
        nick: self::nick(&nick)?,
        password: None,
        history: false,
    };
    lock(&net.rooms.joins).insert((account.0, room), show_config);
    net.send(account, cmd)
}

#[tauri::command]
pub fn room_subject(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    room: String,
    subject: String,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let room = room_jid(&room)?;
    net.send(
        account,
        Command::SetRoomSubject {
            room,
            subject: contact::clean_status(&subject),
        },
    )
}

/// Ponowne wejście do pokoju z otwartej zakładki (po wyjściu, wyrzuceniu, rozłączeniu).
#[tauri::command]
pub fn room_rejoin(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    room: String,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let room = room_jid(&room)?;
    let nick = net
        .model()
        .room_mut(account, &room)
        .map(|r| r.nick.clone())
        .ok_or_else(|| tr!("Nie ma takiego pokoju"))?;
    lock(&net.rooms.joins).insert((account.0, room.clone()), false);
    net.send(
        account,
        Command::JoinRoom {
            room,
            nick,
            password: None,
            history: false,
        },
    )
}

#[tauri::command]
pub fn room_config_request(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    room: String,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let room = room_jid(&room)?;
    net.send(account, Command::RequestRoomConfig { room: room.clone() })?;
    net.send(account, Command::RequestAffiliations { room })
}

/// Najwięcej pól i wartości w odpowiedzi z okna (dalsze sprawdzenie – z formularzem serwera).
const MAX_ANSWER: usize = room::MAX_FIELDS;

#[tauri::command]
pub fn room_config_submit(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    room: String,
    answer: Vec<(String, Vec<String>)>,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let room = room_jid(&room)?;
    if answer.len() > MAX_ANSWER || answer.iter().any(|(_, v)| v.len() > room::MAX_VALUES) {
        return Err(tr!("Za dużo pól formularza"));
    }
    net.send(account, Command::SubmitRoomConfig { room, answer })
}

#[tauri::command]
pub fn room_affiliation_set(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    room: String,
    jid: String,
    affiliation: Affiliation,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let room = room_jid(&room)?;
    let jid = bare_jid(&jid)?;
    net.send(
        account,
        Command::SetAffiliation {
            room,
            jid,
            affiliation,
        },
    )
}

/// Usunięcie cudzej wiadomości z pokoju przez moderatora (XEP-0425). Wiersz zmieni się, gdy pokój ogłosi
/// usunięcie; odmowa – komunikat w rozmowie.
#[tauri::command]
pub fn room_moderate(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    room: String,
    line: u64,
    reason: String,
) -> Result<(), String> {
    if !state.chat_settings().retraction {
        return Err(tr!("Wycofywanie wiadomości jest wyłączone w ustawieniach"));
    }
    let account = account_id(&state, account)?;
    let room = room_jid(&room)?;
    let id = net.model().moderation_target(account, &room, line)?;
    net.send(
        account,
        Command::ModerateMessage {
            room,
            id,
            reason: contact::clean_text(&reason, hejka_xmpp::MAX_MODERATION_REASON),
        },
    )
}

#[tauri::command]
pub fn room_destroy(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    room: String,
    reason: String,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let room = room_jid(&room)?;
    net.send(
        account,
        Command::DestroyRoom {
            room,
            reason: contact::clean_status(&reason),
        },
    )
}

#[tauri::command]
pub fn room_invite(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    room: String,
    jid: String,
    reason: String,
) -> Result<(), String> {
    let account = account_id(&state, account)?;
    let room = room_jid(&room)?;
    let jid = bare_jid(&jid)?;
    net.send(
        account,
        Command::InviteToRoom {
            room,
            jid,
            reason: contact::clean_status(&reason),
        },
    )
}

// ---------------------------------------------------------------- zdarzenia

#[derive(Clone, Serialize)]
struct ChatFocus {
    account: u32,
    jid: String,
}

#[derive(Clone, Serialize)]
struct ConfigPayload {
    account: u32,
    room: String,
    form: Box<Form>,
}

#[derive(Clone, Serialize)]
struct AffiliationsPayload {
    account: u32,
    room: String,
    affiliation: Affiliation,
    jids: Vec<String>,
}

#[derive(Clone, Serialize)]
struct InvitationPayload {
    account: u32,
    room: String,
    from: String,
    reason: String,
    password: Option<String>,
}

pub(crate) fn emit(app: &AppHandle, u: Ui) -> tauri::Result<()> {
    match u {
        Ui::RoomJoined {
            account,
            room,
            created,
        } => {
            let net = app.state::<Net>();
            let _ = app.emit("open-rooms-changed", ());
            let wish = lock(&net.rooms.joins)
                .remove(&(account, room.clone()))
                .or_else(|| {
                    // Konferencja sieci wtyczki (`…@rooms.<domena>`) utworzona przez użytkownika.
                    (room
                        .split_once('@')
                        .is_some_and(|(_, d)| d.starts_with("rooms."))
                        && lock(&net.rooms.plugin_creates).remove(&account))
                    .then_some(false)
                });
            if created {
                if wish == Some(true) {
                    let (app, room) = (app.clone(), room.clone());
                    tauri::async_runtime::spawn(async move {
                        let _ = open_room_config(app, account, room).await;
                    });
                } else {
                    // Bez okna konfiguracji: pokój z ustawieniami domyślnymi (XEP-0045 §10.1.2).
                    let _ = net.send(
                        AccountId(account),
                        Command::SubmitRoomConfig {
                            room: room.clone(),
                            answer: Vec::new(),
                        },
                    );
                }
            }
            // Wejście po ponownym połączeniu nie przenosi okna na wierzch.
            if wish.is_some() {
                open_chat_window(app, true);
                let _ = app.emit(
                    "chat-focus",
                    ChatFocus {
                        account,
                        jid: room.clone(),
                    },
                );
            }
            app.emit("room-changed", RoomRef { account, room })
        }
        Ui::RoomChanged { account, room } => app.emit("room-changed", RoomRef { account, room }),
        Ui::RoomConfig {
            account,
            room,
            form,
        } => crate::platform::emit_to(
            app,
            "room-config",
            "room-config",
            ConfigPayload {
                account,
                room,
                form,
            },
        ),
        Ui::RoomConfigSaved { account, room } => {
            let _ = app.emit("notice", tr!("Konfiguracja pokoju została zapisana."));
            crate::platform::emit_to(
                app,
                "room-config",
                "room-config-saved",
                RoomRef { account, room },
            )
        }
        Ui::RoomAffiliations {
            account,
            room,
            affiliation,
            jids,
        } => crate::platform::emit_to(
            app,
            "room-config",
            "room-affiliations",
            AffiliationsPayload {
                account,
                room,
                affiliation,
                jids,
            },
        ),
        Ui::RoomInvitation {
            account,
            room,
            from,
            reason,
            password,
        } => {
            // Komputer: osobne okienko zaproszeń (`prompts.rs`); telefon – pytanie w oknie głównym.
            let inv = crate::prompts::Invitation {
                id: 0,
                account,
                room,
                from,
                reason,
                password,
            };
            if crate::prompts::invitation(app, inv.clone()) {
                return Ok(());
            }
            app.emit_to(
                "main",
                "room-invitation",
                InvitationPayload {
                    account: inv.account,
                    room: inv.room,
                    from: inv.from,
                    reason: inv.reason,
                    password: inv.password,
                },
            )
        }
        Ui::RoomPassword {
            account,
            room,
            nick,
            text,
        } => {
            let target = JoinTarget {
                account: Some(account),
                room,
                nick,
                hint: text,
                ..Default::default()
            };
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = open_room_join(app.clone(), Some(target)).await {
                    let _ = app.emit("notice", e);
                }
            });
            Ok(())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_target_is_clamped() {
        let t = JoinTarget {
            nick: "n".repeat(500),
            hint: "h".repeat(5000),
            ..Default::default()
        }
        .clamp();
        assert_eq!(t.nick.chars().count(), room::MAX_NICK);
        assert_eq!(t.hint.chars().count(), MAX_HINT);
        // Z okna przychodzi bez nowych pól – wartości domyślne.
        let t: JoinTarget = serde_json::from_str(r#"{"room":"a@b"}"#).unwrap();
        assert_eq!((t.room.as_str(), t.nick.as_str()), ("a@b", ""));
    }

    #[test]
    fn room_arguments_are_checked() {
        assert_eq!(
            room_jid(" Kawiarnia@MUC.x.pl ").unwrap(),
            "kawiarnia@muc.x.pl"
        );
        assert!(room_jid("muc.x.pl").is_err());
        assert!(room_jid("a@b/c").is_err());
        assert_eq!(new_room("Pokój-1", "muc.x.pl").unwrap(), "pokój-1@muc.x.pl");
        assert!(new_room("", "muc.x.pl").is_err());
        assert!(new_room(&"x".repeat(65), "muc.x.pl").is_err());
        assert!(new_room("a b", "muc.x.pl").is_err());
        assert!(new_room("a", "zły serwer").is_err());
        assert_eq!(nick(" Jan ").unwrap(), "Jan");
        assert!(nick("").is_err());
        assert!(password(Some(String::new())).unwrap().is_none());
        assert!(password(Some("a\u{0}".into())).is_err());
        assert!(password(Some("x".repeat(300))).is_err());
        assert!(password(Some("kawa".into())).unwrap().is_some());
    }
}
