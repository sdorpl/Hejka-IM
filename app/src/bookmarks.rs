//! Ulubione pokoje a zakładki pokojów na serwerach kont (XEP-0402, wstecz XEP-0048).
//!
//! Ulubione pokoje są wspólne dla wszystkich kont (wejście po połączeniu – na każdym), więc
//! zakładki każdego konta odpowiadają całej liście. Scalanie jest trójstronne: przy wpisie
//! pamiętamy konta, z których serwerem był zgodny (`synced`). Dzięki temu rozróżniamy
//! „dodane tutaj” (wysłać na serwer) od „usunięte na innym urządzeniu” (usunąć tutaj), a pokój
//! usunięty w programie przy rozłączonym koncie czeka na liście `removed_rooms`.

use hejka_core::account::AccountId;
use hejka_core::settings::{FavoriteRoom, RemovedRoom, Settings};
use hejka_xmpp::{Bookmark, Command};
use tauri::{AppHandle, Emitter, Manager};

use crate::net::Net;
use crate::state::AppState;

/// Polecenia dla serwerów po scaleniu albo zmianie listy.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Plan {
    /// Zakładki do zapisania (na serwerze scalanego konta albo – po zmianie – wszystkich).
    pub publish: Vec<Bookmark>,
    /// Zakładki do usunięcia: konto i pokój.
    pub retract: Vec<(u32, String)>,
    /// Pokoje do wejścia teraz (nowe z serwera, z wejściem po połączeniu).
    pub join: Vec<FavoriteRoom>,
}

fn to_bookmark(f: &FavoriteRoom) -> Bookmark {
    Bookmark {
        room: f.room.clone(),
        name: f.name.clone(),
        nick: f.nick.clone(),
        autojoin: f.autojoin,
    }
}

fn same(f: &FavoriteRoom, b: &Bookmark) -> bool {
    f.name == b.name && f.nick == b.nick && f.autojoin == b.autojoin
}

/// Usunięcie pokoju na serwerach `accounts`: zapamiętane do potwierdzenia (lista z serwera bez
/// tego pokoju), polecenia – od razu (rozłączone konta – przy następnym połączeniu).
fn forget(s: &mut Settings, plan: &mut Plan, room: &str, accounts: &[u32]) {
    if accounts.is_empty() {
        return;
    }
    plan.retract
        .extend(accounts.iter().map(|a| (*a, room.to_owned())));
    match s.removed_rooms.iter_mut().find(|r| r.room == room) {
        Some(r) => {
            for a in accounts {
                if !r.accounts.contains(a) {
                    r.accounts.push(*a);
                }
            }
        }
        None => s.removed_rooms.push(RemovedRoom {
            room: room.to_owned(),
            accounts: accounts.to_vec(),
        }),
    }
}

/// Scalenie zakładek z serwera konta `account` z ulubionymi pokojami.
pub(crate) fn merge(s: &mut Settings, account: u32, server: &[Bookmark]) -> Plan {
    let mut plan = Plan::default();
    let on_server = |room: &str| server.iter().find(|b| b.room == room);
    // Usunięte w programie: na serwerze jeszcze są – ponownie; nie ma – to konto załatwione.
    for r in &mut s.removed_rooms {
        if !r.accounts.contains(&account) {
            continue;
        }
        if on_server(&r.room).is_some() {
            plan.retract.push((account, r.room.clone()));
        } else {
            r.accounts.retain(|a| *a != account);
        }
    }
    s.removed_rooms.retain(|r| !r.accounts.is_empty());
    let mut gone = Vec::new();
    for f in &mut s.favorite_rooms {
        let synced = f.synced.contains(&account);
        match (on_server(&f.room), synced) {
            // Zgodny wcześniej – zmiana na serwerze (z innego urządzenia) wygrywa.
            (Some(b), true) => {
                f.name.clone_from(&b.name);
                f.nick.clone_from(&b.nick);
                f.autojoin = b.autojoin;
            }
            (Some(b), false) if same(f, b) => f.synced.push(account),
            // Dodany albo zmieniony tutaj – na serwer.
            (Some(_), false) | (None, false) => plan.publish.push(to_bookmark(f)),
            // Był na serwerze, już go nie ma – usunięty na innym urządzeniu.
            (None, true) => gone.push(f.clone()),
        }
    }
    for f in gone {
        s.favorite_rooms.retain(|x| x.room != f.room);
        let others: Vec<u32> = f.synced.iter().copied().filter(|a| *a != account).collect();
        forget(s, &mut plan, &f.room, &others);
    }
    for b in server {
        let known = s.favorite_rooms.iter().any(|f| f.room == b.room)
            || s.removed_rooms.iter().any(|r| r.room == b.room);
        if known || s.favorite_rooms.len() >= hejka_core::settings::MAX_FAVORITE_ROOMS {
            continue;
        }
        let f = FavoriteRoom {
            room: b.room.clone(),
            name: b.name.clone(),
            nick: b.nick.clone(),
            autojoin: b.autojoin,
            synced: vec![account],
        };
        if f.autojoin {
            plan.join.push(f.clone());
        }
        s.favorite_rooms.push(f);
    }
    plan
}

/// Lista zmieniona w programie (okno „Ulubione”): zmienione i nowe wpisy – na serwery
/// (zgodność od nowa), usunięte – z serwerów, na których były.
pub(crate) fn edited(s: &mut Settings, old: &[FavoriteRoom]) -> Plan {
    let mut plan = Plan::default();
    for f in &mut s.favorite_rooms {
        match old.iter().find(|o| o.room == f.room) {
            Some(o) if same(f, &to_bookmark(o)) => f.synced.clone_from(&o.synced),
            _ => {
                f.synced.clear();
                plan.publish.push(to_bookmark(f));
            }
        }
    }
    let kept: Vec<String> = s.favorite_rooms.iter().map(|f| f.room.clone()).collect();
    s.removed_rooms.retain(|r| !kept.contains(&r.room));
    for o in old.iter().filter(|o| !kept.contains(&o.room)) {
        forget(s, &mut plan, &o.room, &o.synced);
    }
    plan
}

fn run(app: &AppHandle, plan: Plan, publish_to: &[AccountId]) {
    let net = app.state::<Net>();
    for b in plan.publish {
        for a in publish_to {
            if let Some(h) = net.handle(*a) {
                h.send(Command::SetBookmark(b.clone()));
            }
        }
    }
    for (a, room) in plan.retract {
        if let Some(h) = net.handle(AccountId(a)) {
            h.send(Command::RemoveBookmark { room });
        }
    }
}

/// Zakładki z serwera konta (po pobraniu albo zmianie).
pub(crate) fn server_list(app: &AppHandle, account: AccountId, rooms: &[Bookmark]) {
    let state = app.state::<AppState>();
    let before = state.settings().favorite_rooms;
    let mut plan = Plan::default();
    if let Err(e) = state.edit_settings(|s| plan = merge(s, account.0, rooms)) {
        let _ = app.emit(
            "notice",
            tr!("Nie zapisano ulubionych pokojów: {error}", error = e),
        );
        return;
    }
    let join = std::mem::take(&mut plan.join);
    run(app, plan, &[account]);
    let local = state
        .account_with_password(account)
        .map(|(a, _)| a.jid.split('@').next().unwrap_or("").to_owned())
        .unwrap_or_default();
    for f in join {
        if !app.state::<Net>().model().is_room(account, &f.room) {
            let nick = if f.nick.is_empty() { &local } else { &f.nick };
            crate::rooms::join_quietly(app, account, &f.room, nick);
        }
    }
    if state.settings().favorite_rooms != before {
        let _ = app.emit("settings-changed", ());
    }
}

/// Po zapisie listy ulubionych z okna: zgodność wpisów i polecenia dla połączonych kont.
pub(crate) fn favorites_edited(app: &AppHandle, old: &[FavoriteRoom]) -> Result<Settings, String> {
    let state = app.state::<AppState>();
    let mut plan = Plan::default();
    let settings = state.edit_settings(|s| plan = edited(s, old))?;
    let accounts = app.state::<Net>().accounts();
    run(app, plan, &accounts);
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fav(room: &str, name: &str, synced: &[u32]) -> FavoriteRoom {
        FavoriteRoom {
            room: room.into(),
            name: name.into(),
            nick: String::new(),
            autojoin: true,
            synced: synced.to_vec(),
        }
    }

    fn bm(room: &str, name: &str) -> Bookmark {
        Bookmark {
            room: room.into(),
            name: name.into(),
            nick: String::new(),
            autojoin: true,
        }
    }

    #[test]
    fn merge_tells_added_here_from_removed_elsewhere() {
        let mut s = Settings {
            favorite_rooms: vec![
                fav("tu@m", "Tu", &[]),         // dodany w programie
                fav("tam@m", "Tam", &[1, 2]),   // usunięty na innym urządzeniu
                fav("zmiana@m", "Stara", &[1]), // zmieniony na innym urządzeniu
                fav("rowny@m", "Równy", &[]),   // już jest na serwerze, taki sam
            ],
            ..Default::default()
        };
        let server = [
            bm("zmiana@m", "Nowa"),
            bm("rowny@m", "Równy"),
            bm("nowy@m", "Nowy"),
        ];
        let plan = merge(&mut s, 1, &server);
        assert_eq!(plan.publish, [bm("tu@m", "Tu")]);
        assert_eq!(plan.retract, [(2, "tam@m".to_owned())]);
        assert_eq!(plan.join.len(), 1);
        assert_eq!(plan.join[0].room, "nowy@m");
        let rooms: Vec<(&str, &str, &[u32])> = s
            .favorite_rooms
            .iter()
            .map(|f| (f.room.as_str(), f.name.as_str(), f.synced.as_slice()))
            .collect();
        assert_eq!(
            rooms,
            [
                ("tu@m", "Tu", &[][..]),
                ("zmiana@m", "Nowa", &[1][..]),
                ("rowny@m", "Równy", &[1][..]),
                ("nowy@m", "Nowy", &[1][..]),
            ]
        );
        // Konto 2 jeszcze nie potwierdziło usunięcia.
        assert_eq!(s.removed_rooms[0].room, "tam@m");
        assert_eq!(s.removed_rooms[0].accounts, [2]);
        // Zapis z programu wrócił z serwera – wpis zgodny, nic więcej do wysłania.
        let plan = merge(
            &mut s,
            1,
            &[
                bm("tu@m", "Tu"),
                bm("zmiana@m", "Nowa"),
                bm("rowny@m", "Równy"),
                bm("nowy@m", "Nowy"),
            ],
        );
        assert_eq!(plan, Plan::default());
        assert_eq!(s.favorite_rooms[0].synced, [1]);
    }

    #[test]
    fn removal_waits_for_disconnected_accounts() {
        let old = vec![fav("kawa@m", "Kawa", &[1, 2]), fav("sok@m", "Sok", &[1])];
        let mut s = Settings {
            favorite_rooms: vec![fav("sok@m", "Sok!", &[1])],
            ..Default::default()
        };
        let plan = edited(&mut s, &old);
        assert_eq!(plan.publish, [bm("sok@m", "Sok!")]);
        assert_eq!(
            plan.retract,
            [(1, "kawa@m".to_owned()), (2, "kawa@m".to_owned())]
        );
        assert!(
            s.favorite_rooms[0].synced.is_empty(),
            "zmieniony – zgodność od nowa"
        );
        // Konto 2 łączy się później: zakładka jeszcze jest – usunięcie ponownie, bez importu.
        let plan = merge(&mut s, 2, &[bm("kawa@m", "Kawa")]);
        assert_eq!(plan.retract, [(2, "kawa@m".to_owned())]);
        assert!(!s.favorite_rooms.iter().any(|f| f.room == "kawa@m"));
        // Lista bez pokoju – usunięcie potwierdzone, wpis znika.
        merge(&mut s, 2, &[]);
        merge(&mut s, 1, &[bm("sok@m", "Sok!")]);
        assert!(s.removed_rooms.is_empty());
        // Ponowne dodanie usuniętego pokoju kasuje oczekujące usunięcie.
        let old = s.favorite_rooms.clone();
        s.removed_rooms = vec![RemovedRoom {
            room: "kawa@m".into(),
            accounts: vec![3],
        }];
        s.favorite_rooms.push(fav("kawa@m", "Kawa", &[]));
        let plan = edited(&mut s, &old);
        assert_eq!(plan.publish, [bm("kawa@m", "Kawa")]);
        assert!(s.removed_rooms.is_empty());
    }
}
