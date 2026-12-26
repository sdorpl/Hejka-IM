//! Stany rozmów wspólne z siecią wtyczki (sekcja opisu `chat_state`, od 0.9.34): komendy okien – wyciszenie,
//! ukrycie na liście i usunięcie wiadomości tylko u siebie. Zmiana zostaje w programie dopiero, gdy konto jest
//! połączone i sieć ją dostaje; inaczej telefon i program pokazywałyby co innego.

use hejka_core::account::AccountId;
use hejka_core::archive::Amend;
use hejka_core::chat_state::FOREVER;
use hejka_xmpp::{ChatFlag, Command};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::net::{Net, account_id, now, peer_jid};
use crate::state::AppState;

/// Stan rozmowy innej niż zwykła.
#[derive(Debug, Serialize)]
pub struct FlagsView {
    account: u32,
    /// Adres małymi literami.
    jid: String,
    /// Wyciszona: do tej chwili (sekundy od 1970), -1 – na stałe, 0 – nie.
    muted: i64,
    archived: bool,
}

/// Wyciszone i ukryte rozmowy wszystkich kont.
#[tauri::command]
pub fn chat_flags(net: State<'_, Net>) -> Vec<FlagsView> {
    let m = net.model();
    m.chat_state
        .all()
        .map(|(a, jid, s)| FlagsView {
            account: a.0,
            jid: jid.to_owned(),
            muted: if s.is_muted(now()) { s.muted } else { 0 },
            archived: s.archived,
        })
        .collect()
}

/// Konto i adres z okna; sieć konta musi uzgadniać stan `state`.
fn target(
    app: &AppHandle,
    account: u32,
    jid: &str,
    state: &str,
) -> Result<(AccountId, String), String> {
    let id = account_id(&app.state::<AppState>(), account)?;
    let jid = peer_jid(jid)?;
    if !crate::protocols::shares(app, account, state) {
        return Err(tr!("Ta sieć tego nie obsługuje"));
    }
    Ok((id, jid))
}

fn valid_until(until: i64, now: i64) -> bool {
    until == 0 || until == FOREVER || until > now
}

/// Wycisza rozmowę do chwili `until` (sekundy od 1970; 0 – wyłącza wyciszenie, -1 – na stałe).
#[tauri::command]
pub fn chat_mute(app: AppHandle, account: u32, jid: String, until: i64) -> Result<(), String> {
    let (id, jid) = target(&app, account, &jid, "mute")?;
    let now = now();
    if !valid_until(until, now) {
        return Err(tr!("Nieprawidłowy czas wyciszenia"));
    }
    let net = app.state::<Net>();
    net.send(
        id,
        Command::SetChatFlag {
            to: jid.clone(),
            flag: ChatFlag::Muted(until),
        },
    )?;
    net.model().set_muted(id, &jid, until, now);
    crate::recent::touch(&app);
    Ok(())
}

/// Ukrywa rozmowę na liście do następnej wiadomości albo ją przywraca.
#[tauri::command]
pub fn chat_archive(app: AppHandle, account: u32, jid: String, on: bool) -> Result<(), String> {
    let (id, jid) = target(&app, account, &jid, "archive")?;
    let net = app.state::<Net>();
    net.send(
        id,
        Command::SetChatFlag {
            to: jid.clone(),
            flag: ChatFlag::Archived(on),
        },
    )?;
    net.model().set_archived(id, &jid, on);
    crate::recent::touch(&app);
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct HiddenView {
    account: u32,
    jid: String,
    room: bool,
    name: String,
    time: i64,
    unread: u32,
}

/// Rozmowy ukryte na liście, od najnowszej (te bez wiadomości w programie – na końcu).
#[tauri::command]
pub fn chats_hidden(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
) -> Vec<HiddenView> {
    let nets = crate::net::account_nets(&app);
    let accounts = state.accounts();
    let m = net.model();
    let mut out: Vec<HiddenView> = m
        .chat_state
        .all()
        .filter(|(_, _, s)| s.archived)
        .filter_map(|(a, jid, _)| {
            let own = accounts.iter().find(|x| x.id == a.0)?;
            let net = nets.get(&a.0);
            let jid = m.known_jid(a, jid);
            let room = net.is_some_and(|(d, _)| crate::pinned::net_room(&jid, d));
            let recent = m.recent.get(a, &jid);
            Some(HiddenView {
                account: a.0,
                room,
                name: if room {
                    crate::net::room_list_name(&m, a, &jid, net)
                } else {
                    crate::net::peer_name(&m, a, Some(&own.jid), &jid)
                },
                time: recent.map_or(0, |r| r.time),
                unread: recent.map_or(0, |r| r.unread),
                jid,
            })
        })
        .collect();
    out.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.name.cmp(&b.name)));
    out
}

/// Usuwa wiadomość tylko u siebie: z rozmowy, z archiwum i z innych programów tego konta.
#[tauri::command]
pub fn chat_hide_line(app: AppHandle, account: u32, jid: String, line: u64) -> Result<(), String> {
    let (id, jid) = target(&app, account, &jid, "hide")?;
    let net = app.state::<Net>();
    let l = net
        .model()
        .line(id, &jid, line)
        .filter(|l| !l.system && !l.ids.mid.is_empty())
        .ok_or_else(|| tr!("Nie można usunąć tej wiadomości"))?;
    net.send(
        id,
        Command::HideMessage {
            to: jid.clone(),
            id: l.ids.mid.clone(),
            sent: !l.incoming,
        },
    )?;
    crate::net::archive_amend(&app, id, &jid, l.incoming, &l.ids.mid, Amend::Hide);
    let ui = net.model().hide_message(id, &jid, l.incoming, &l.ids.mid);
    crate::net::emit(&app, ui);
    crate::recent::touch(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mute_times_are_checked() {
        for ok in [0, FOREVER, 101] {
            assert!(valid_until(ok, 100), "{ok}");
        }
        for bad in [-2, 1, 100, i64::MIN] {
            assert!(!valid_until(bad, 100), "{bad}");
        }
    }
}
