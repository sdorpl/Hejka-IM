//! Widok „Czaty” okna głównego (wzór `pnMultiChat`) – lista pokoi rozmów – i edycja serwerów
//! rozmów (wzór `frmChatEditor`). Pokoje odkrywa widok zapytaniami usług (`service_query`);
//! tutaj: serwery do wyboru, filtr i pokoje, w których jesteśmy właścicielem albo
//! administratorem. Na podstawie AQQ-RS (`app/src/chats.rs`), MIT.

use hejka_core::account::AccountId;
use hejka_core::room::Affiliation;
use hejka_core::settings::{ChatServer, MAX_CHAT_SERVER_NAME, MAX_CHAT_SERVERS, RoomFilter};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::model::ConnState;
use crate::net::Net;
use crate::state::AppState;

/// Komunikat przy zapisie niepełnej listy serwerów.
const INCOMPLETE: &str = "Uzupełnij brakujące pola lub usuń zaznaczony serwer z listy.";

/// Pozycja listy serwerów: serwer połączonego konta albo serwer z edycji serwerów rozmów.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct RoomSource {
    label: String,
    /// Serwer, na którym szukamy usługi pokoi.
    host: String,
    /// Konto, którym pytamy.
    account: u32,
    /// Serwer spoza konta – usługa pokoi rozpoznawana po tożsamości `conference`.
    remote: bool,
}

#[derive(Debug, Serialize)]
pub struct RoomListInfo {
    sources: Vec<RoomSource>,
    filter: RoomFilter,
    /// Pokoje (adresy), w których jesteśmy właścicielem albo administratorem.
    own: Vec<String>,
    /// Pokoje, w których jesteśmy.
    joined: Vec<String>,
}

/// Serwery do wyboru: każde połączone konto, potem serwery z edycji – każdy przez preferowane
/// konto, gdy jest połączone, inaczej przez pierwsze połączone.
fn sources(online: &[(u32, String)], servers: &[ChatServer]) -> Vec<RoomSource> {
    let Some((first, _)) = online.first() else {
        return Vec::new();
    };
    let mut out: Vec<RoomSource> = online
        .iter()
        .filter_map(|(id, jid)| {
            let (_, domain) = jid.split_once('@')?;
            Some(RoomSource {
                label: jid.clone(),
                host: domain.to_owned(),
                account: *id,
                remote: false,
            })
        })
        .collect();
    out.extend(servers.iter().map(|s| {
        RoomSource {
            label: s.name.clone(),
            host: s.host.clone(),
            account: online
                .iter()
                .find(|(_, j)| !s.account.is_empty() && j.eq_ignore_ascii_case(&s.account))
                .map_or(*first, |(id, _)| *id),
            remote: true,
        }
    }));
    out
}

fn online_accounts(state: &AppState, net: &Net) -> Vec<(u32, String)> {
    let model = net.model();
    state
        .accounts()
        .into_iter()
        .filter(|a| {
            matches!(
                model.conn.get(&AccountId(a.id)),
                Some(ConnState::Online { .. })
            )
        })
        .map(|a| (a.id, a.jid))
        .collect()
}

#[tauri::command]
pub fn room_list_info(state: State<'_, AppState>, net: State<'_, Net>) -> RoomListInfo {
    let online = online_accounts(&state, &net);
    let settings = state.settings().room_list;
    let mut own = Vec::new();
    let mut joined = Vec::new();
    for c in &net.model().chats {
        let Some(room) = &c.room else { continue };
        if room.joined {
            joined.push(c.jid.clone());
        }
        let mine = room
            .occupants
            .get(&room.nick)
            .is_some_and(|o| matches!(o.affiliation, Affiliation::Owner | Affiliation::Admin));
        if mine {
            own.push(c.jid.clone());
        }
    }
    RoomListInfo {
        sources: sources(&online, &settings.servers),
        filter: settings.filter,
        own,
        joined,
    }
}

/// Pozycja menu filtra (`all`, `own`, `persistent`, `temporary`, `no_empty`, `normalize`).
#[tauri::command]
pub fn room_filter_set(state: State<'_, AppState>, action: String) -> Result<RoomFilter, String> {
    let mut err = None;
    let s = state.edit_settings(|s| {
        if let Err(e) = s.room_list.filter.apply(&action) {
            err = Some(e);
        }
    })?;
    match err {
        Some(e) => Err(e),
        None => Ok(s.room_list.filter),
    }
}

#[derive(Debug, Serialize)]
pub struct ChatServersView {
    servers: Vec<ChatServer>,
    /// Konta do pola „Preferowane konto” (poza „Dowolne konto”).
    accounts: Vec<String>,
}

#[tauri::command]
pub fn chat_servers_get(state: State<'_, AppState>) -> ChatServersView {
    ChatServersView {
        servers: state.settings().room_list.servers,
        accounts: state.accounts().into_iter().map(|a| a.jid).collect(),
    }
}

/// Granica danych zapisu listy serwerów: pierwszy błędny wpis (indeks, komunikat) albo lista
/// oczyszczona. Pusta nazwa albo serwer – komunikat jak we wzorze; konto – tylko własne.
fn check_servers(
    servers: Vec<ChatServer>,
    accounts: &[String],
) -> Result<Vec<ChatServer>, (usize, String)> {
    if servers.len() > MAX_CHAT_SERVERS {
        return Err((
            MAX_CHAT_SERVERS,
            format!("Najwięcej {MAX_CHAT_SERVERS} serwerów."),
        ));
    }
    if let Some(i) = servers
        .iter()
        .position(|s| s.name.trim().is_empty() || s.host.trim().is_empty())
    {
        return Err((i, INCOMPLETE.into()));
    }
    servers
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            if s.name.trim().chars().count() > MAX_CHAT_SERVER_NAME
                || s.name.chars().any(char::is_control)
            {
                return Err((
                    i,
                    "Nazwa jest za długa albo zawiera niedozwolone znaki.".into(),
                ));
            }
            if !s.account.is_empty() && !accounts.iter().any(|a| a.eq_ignore_ascii_case(&s.account))
            {
                return Err((i, "Nieznane konto.".into()));
            }
            let host = s.host.trim().to_owned();
            s.clean()
                .ok_or_else(|| (i, format!("Nieprawidłowy serwer „{host}”.")))
        })
        .collect()
}

/// „OK” edycji serwerów: zapis listy i odświeżenie listy pokoi. Błąd: `(indeks, komunikat)`.
#[tauri::command]
pub fn chat_servers_save(
    app: AppHandle,
    state: State<'_, AppState>,
    servers: Vec<ChatServer>,
) -> Result<(), (usize, String)> {
    let accounts: Vec<String> = state.accounts().into_iter().map(|a| a.jid).collect();
    let servers = check_servers(servers, &accounts)?;
    state
        .edit_settings(|s| s.room_list.servers = servers)
        .map_err(|e| (0, e))?;
    let _ = app.emit("chat-servers-changed", ());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(name: &str, host: &str, account: &str) -> ChatServer {
        ChatServer {
            name: name.into(),
            host: host.into(),
            account: account.into(),
        }
    }

    #[test]
    fn sources_use_preferred_or_first_online_account() {
        let online = vec![(1, "ja@a.pl".to_owned()), (2, "ty@b.pl".to_owned())];
        let servers = [
            server("Obcy", "c.pl", ""),
            server("Przez B", "d.pl", "TY@b.pl"),
        ];
        let s = sources(&online, &servers);
        let got: Vec<_> = s
            .iter()
            .map(|s| (s.host.as_str(), s.account, s.remote))
            .collect();
        assert_eq!(
            got,
            [
                ("a.pl", 1, false),
                ("b.pl", 2, false),
                ("c.pl", 1, true),
                ("d.pl", 2, true)
            ]
        );
        assert!(sources(&[], &servers).is_empty(), "bez połączenia – pusto");
    }

    #[test]
    fn chat_servers_are_checked() {
        let acc = ["ja@a.pl".to_owned()];
        let ok = check_servers(vec![server(" Znajomy ", "Konf.A.PL", "ja@a.pl")], &acc).unwrap();
        assert_eq!(ok, [server("Znajomy", "konf.a.pl", "ja@a.pl")]);
        let err = |list: Vec<ChatServer>| check_servers(list, &acc).unwrap_err();
        assert_eq!(
            err(vec![server("A", "a.pl", ""), server("B", " ", "")]).0,
            1
        );
        assert_eq!(err(vec![server("", "a.pl", "")]).1, INCOMPLETE);
        assert_eq!(err(vec![server("A", "a b.pl", "")]).0, 0);
        assert_eq!(err(vec![server("A", "ja@a.pl", "")]).0, 0);
        assert_eq!(
            err(vec![server("A", "a.pl", "obcy@b.pl")]).1,
            "Nieznane konto."
        );
        assert_eq!(err(vec![server(&"x".repeat(65), "a.pl", "")]).0, 0);
        assert_eq!(
            err(vec![server("A", "a.pl", ""); MAX_CHAT_SERVERS + 1]).0,
            MAX_CHAT_SERVERS
        );
    }
}
