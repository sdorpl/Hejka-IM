//! Widok „Czaty” okna głównego (wzór `pnMultiChat`) – lista pokoi rozmów – i edycja serwerów
//! rozmów (wzór `frmChatEditor`). Pokoje odkrywa widok zapytaniami usług (`service_query`);
//! tutaj: serwery do wyboru, filtr i pokoje, w których jesteśmy właścicielem albo
//! administratorem. Na podstawie AQQ-RS (`app/src/chats.rs`), MIT.

use hejka_core::account::AccountId;
use hejka_core::room::Affiliation;
use hejka_core::settings::{ChatServer, MAX_CHAT_SERVER_NAME, MAX_CHAT_SERVERS, RoomFilter};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::model::ConnState;
use crate::net::Net;
use crate::state::AppState;

/// Komunikat przy zapisie niepełnej listy serwerów.
const INCOMPLETE: &str = tr_mark!("Uzupełnij brakujące pola lub usuń zaznaczony serwer z listy.");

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
    /// Sieć dodatku (nazwa, np. „Discord”) – lista pokoi wtyczki (`room-list`, API 3): bez
    /// zakładania pokoi i bez okna dołączania.
    #[serde(skip_serializing_if = "Option::is_none")]
    net: Option<String>,
}

/// Połączone konto: numer, adres i sieć dodatku (nazwa sieci z `room-list`; `Some("")` – sieć
/// dodatku bez listy pokoi).
pub(crate) struct Online {
    id: u32,
    jid: String,
    net: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RoomListInfo {
    sources: Vec<RoomSource>,
    filter: RoomFilter,
    /// Pokoje (adresy), w których jesteśmy właścicielem albo administratorem.
    own: Vec<String>,
    /// Pokoje, w których jesteśmy.
    joined: Vec<String>,
    /// Te same pokoje z kontem i nazwą – zakładka „Moje” widoku „Czaty” na telefonie (etap 12d R6).
    rooms: Vec<JoinedRoom>,
}

/// Pokój, w którym jesteśmy: konto, adres, nazwa jak w ostatnich rozmowach.
#[derive(Debug, Serialize)]
pub struct JoinedRoom {
    account: u32,
    jid: String,
    name: String,
}

/// Serwery do wyboru: każde połączone konto Jabber, konta sieci dodatków z listą pokoi (usługa
/// `rooms.<domena>`), potem serwery z edycji – każdy przez preferowane konto Jabber, gdy jest
/// połączone, inaczej przez pierwsze połączone konto Jabber.
fn sources(online: &[Online], servers: &[ChatServer]) -> Vec<RoomSource> {
    let jabber: Vec<&Online> = online.iter().filter(|o| o.net.is_none()).collect();
    let mut out: Vec<RoomSource> = jabber
        .iter()
        .filter_map(|o| {
            let (_, domain) = o.jid.split_once('@')?;
            Some(RoomSource {
                label: o.jid.clone(),
                host: domain.to_owned(),
                account: o.id,
                remote: false,
                net: None,
            })
        })
        .collect();
    if let Some(first) = jabber.first() {
        out.extend(servers.iter().map(|s| {
            RoomSource {
                label: s.name.clone(),
                host: s.host.clone(),
                account: jabber
                    .iter()
                    .find(|o| !s.account.is_empty() && o.jid.eq_ignore_ascii_case(&s.account))
                    .map_or(first.id, |o| o.id),
                remote: true,
                net: None,
            }
        }));
    }
    out.extend(online.iter().filter_map(|o| {
        let net = o.net.as_ref().filter(|n| !n.is_empty())?;
        let (login, domain) = o.jid.rsplit_once('@')?;
        Some(RoomSource {
            label: format!("{net} – {}", hejka_theme::plugin::account_login(login)),
            host: format!("rooms.{domain}"),
            account: o.id,
            remote: false,
            net: Some(net.clone()),
        })
    }));
    out
}

fn online_accounts(app: &AppHandle, state: &AppState, net: &Net) -> Vec<Online> {
    let lists: Vec<(String, String)> = app
        .state::<crate::plugins::Plugins>()
        .protocols()
        .into_iter()
        .filter(|(_, on, p)| *on && p.has("room-list"))
        .map(|(id, _, p)| (id, p.name))
        .collect();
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
        .map(|a| Online {
            id: a.id,
            net: a.protocol.as_ref().map(|p| {
                lists
                    .iter()
                    .find(|(id, _)| id == p)
                    .map(|(_, n)| n.clone())
                    .unwrap_or_default()
            }),
            jid: a.jid,
        })
        .collect()
}

#[tauri::command]
pub fn room_list_info(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
) -> RoomListInfo {
    let online = online_accounts(&app, &state, &net);
    let settings = state.settings().room_list;
    let nets = crate::net::account_nets(&app);
    let mut own = Vec::new();
    let mut joined = Vec::new();
    let mut rooms = Vec::new();
    let m = net.model();
    for c in &m.chats {
        let Some(room) = &c.room else { continue };
        if room.joined {
            joined.push(c.jid.clone());
            rooms.push(JoinedRoom {
                account: c.account,
                jid: c.jid.clone(),
                name: crate::net::room_list_name(
                    &m,
                    AccountId(c.account),
                    &c.jid,
                    nets.get(&c.account),
                ),
            });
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
        rooms,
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
            tr!("Najwięcej {max} serwerów.", max = MAX_CHAT_SERVERS),
        ));
    }
    if let Some(i) = servers
        .iter()
        .position(|s| s.name.trim().is_empty() || s.host.trim().is_empty())
    {
        return Err((i, hejka_core::i18n::tr(INCOMPLETE)));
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
                    tr!("Nazwa jest za długa albo zawiera niedozwolone znaki."),
                ));
            }
            if !s.account.is_empty() && !accounts.iter().any(|a| a.eq_ignore_ascii_case(&s.account))
            {
                return Err((i, tr!("Nieznane konto.")));
            }
            let host = s.host.trim().to_owned();
            s.clean()
                .ok_or_else(|| (i, tr!("Nieprawidłowy serwer „{host}”.", host = host)))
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
        let acc = |id, jid: &str, net: Option<&str>| Online {
            id,
            jid: jid.into(),
            net: net.map(Into::into),
        };
        // Konto sieci dodatku bez listy pokoi – pomijane; z listą – usługa `rooms.<domena>`.
        let online = vec![
            acc(3, "12345@gg", Some("")),
            acc(1, "ja@a.pl", None),
            acc(4, "ola\\40example.org@discord", Some("Discord")),
            acc(2, "ty@b.pl", None),
        ];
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
                ("d.pl", 2, true),
                ("rooms.discord", 4, false)
            ]
        );
        assert_eq!(s[4].label, "Discord – ola@example.org");
        assert_eq!(s[4].net.as_deref(), Some("Discord"));
        assert!(sources(&[], &servers).is_empty(), "bez połączenia – pusto");
        // Same konta dodatków – bez serwerów z edycji (pytają tylko konta Jabber).
        let only = sources(&[acc(4, "x@discord", Some("Discord"))], &servers);
        assert_eq!(only.len(), 1);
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
