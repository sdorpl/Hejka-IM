//! Przypięte rozmowy (etap 12e): grupa „Przypięte” na górze listy kontaktów – pokoje, kanały sieci z wtyczek
//! i kontakty. Kolejność i zwinięcie w ustawieniach; nazwy, stany i liczniki liczone tu z modelu, więc każde okno
//! pokazuje to samo i nie nadpisuje cudzych ustawień.

use std::collections::BTreeMap;

use hejka_core::account::AccountId;
use hejka_core::channels::Node;
use hejka_core::contact::Availability;
use hejka_core::settings::{MAX_PINNED, PinnedChat, Settings};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::model::{ConnState, Model};
use crate::net::{Net, account_id, bare_jid};
use crate::state::{AccountView, AppState};

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct PinnedView {
    account: u32,
    jid: String,
    room: bool,
    name: String,
    /// Skąd: serwer (przestrzeń) i sieć, usługa pokojów albo adres kontaktu; przy kilku kontach sieci – z kontem.
    place: String,
    availability: Availability,
    status: String,
    unread: u32,
    /// Wzmianki (kanał) albo nieprzeczytane ze wzmianką (pokój XMPP) – wyróżnione.
    mentions: u32,
    /// Pokój XMPP: nowe wiadomości bez wzmianki – sam znak, bez liczby.
    fresh: bool,
    muted: bool,
    /// Konto połączone.
    online: bool,
    /// Sieć podała drzewo kanałów, a tego kanału w nim nie ma.
    missing: bool,
}

#[derive(Debug, Serialize)]
pub struct PinnedList {
    collapsed: bool,
    items: Vec<PinnedView>,
}

/// Węzeł drzewa kanałów, do którego prowadzi adres pokoju sieci (`<id>@rooms.<domena>`).
fn node_of<'a>(tree: &'a [Node], jid: &str) -> Option<&'a Node> {
    let id = jid.split('@').next()?;
    tree.iter()
        .find(|n| n.kind.joinable() && n.id.eq_ignore_ascii_case(id))
}

/// Nazwa przestrzeni nad węzłem (rodzic zawsze stoi w drzewie przed dzieckiem, więc pętli nie ma).
fn space_of<'a>(tree: &'a [Node], node: &'a Node) -> Option<&'a str> {
    let mut at = node;
    while let Some(parent) = &at.parent {
        at = tree.iter().find(|n| n.id == *parent)?;
        if at.kind == hejka_core::channels::Kind::Space {
            return Some(&at.name);
        }
    }
    None
}

/// Czy adres jest pokojem sieci `domain`.
pub(crate) fn net_room(jid: &str, domain: &str) -> bool {
    jid.rsplit_once('@')
        .is_some_and(|(_, d)| d.strip_prefix("rooms.") == Some(domain))
}

fn view(
    pinned: &[PinnedChat],
    accounts: &[AccountView],
    nets: &BTreeMap<u32, (String, String)>,
    m: &Model,
) -> Vec<PinnedView> {
    let now = crate::net::now();
    let mut out = Vec::new();
    for p in pinned {
        let Some(own) = accounts.iter().find(|a| a.id == p.account) else {
            continue; // konto usunięte
        };
        let a = AccountId(p.account);
        let net = nets.get(&p.account);
        let online = matches!(m.conn.get(&a), Some(ConnState::Online { .. }));
        let tree = m.channels.get(&a).map(Vec::as_slice).unwrap_or_default();
        let in_net = p.room && net.is_some_and(|(d, _)| net_room(&p.jid, d));
        let node = if in_net { node_of(tree, &p.jid) } else { None };
        // Adres kanału z wielkością liter sieci; pokoje i kontakty XMPP są zawsze małymi literami.
        let jid = match (node, p.jid.split_once('@')) {
            (Some(n), Some((_, domain))) => format!("{}@{domain}", n.id),
            _ if net.is_some() => m.known_jid(a, &p.jid),
            _ => p.jid.clone(),
        };
        let recent = m.recent.get(a, &jid);
        let known = if p.room {
            node.map(|n| n.name.clone())
        } else {
            Some(m.roster.display_name(a, &p.jid)).filter(|n| *n != p.jid)
        };
        let name = known
            .or_else(|| (!p.name.is_empty()).then(|| p.name.clone()))
            .unwrap_or_else(|| {
                if p.room {
                    crate::net::room_list_name(m, a, &p.jid, net)
                } else {
                    p.jid.clone()
                }
            });
        // Kilka kont tej samej sieci – konto rozróżnia wiersze.
        let network = |x: u32| nets.get(&x).map(|(d, _)| d.as_str());
        let twin = accounts
            .iter()
            .any(|x| x.id != own.id && network(x.id) == network(own.id));
        let mut place: Vec<String> = Vec::new();
        if let Some(space) = node.and_then(|n| space_of(tree, n)) {
            place.push(space.to_owned());
        }
        match net {
            Some((_, title)) => place.push(title.clone()),
            None if p.room => place.extend(p.jid.split_once('@').map(|(_, d)| d.to_owned())),
            None => place.push(p.jid.clone()),
        }
        if twin {
            place.push(own.jid.split('@').next().unwrap_or(&own.jid).to_owned());
        }
        let (availability, status) = if p.room {
            (Availability::Unavailable, String::new())
        } else {
            m.roster.presence(a, &p.jid)
        };
        let unread = recent.map_or(0, |r| r.unread);
        out.push(PinnedView {
            account: p.account,
            room: p.room,
            name,
            place: place.join(" · "),
            availability,
            status,
            unread: match node {
                Some(n) if n.muted => n.mentions,
                Some(n) => n.unread.max(n.mentions),
                None => unread,
            },
            mentions: match node {
                Some(n) => n.mentions,
                None if p.room => unread,
                None => 0,
            },
            fresh: node.is_none() && recent.is_some_and(|r| r.fresh && r.unread == 0),
            muted: node.is_some_and(|n| n.muted) || m.muted(a, &jid, now),
            jid,
            online,
            missing: in_net && online && !tree.is_empty() && node.is_none(),
        });
    }
    out
}

/// Przypina (na koniec listy) albo odpina rozmowę.
fn set(s: &mut Settings, chat: PinnedChat, on: bool) -> Result<(), String> {
    let chat = chat.clean().ok_or_else(|| tr!("Nieprawidłowy adres"))?;
    let at = s
        .pinned
        .iter()
        .position(|p| p.same(chat.account, &chat.jid));
    match (on, at) {
        (true, Some(_)) | (false, None) => {}
        (false, Some(i)) => {
            s.pinned.remove(i);
        }
        (true, None) if s.pinned.len() >= MAX_PINNED => {
            return Err(tr!(
                "Można przypiąć najwyżej {max} rozmów",
                max = MAX_PINNED
            ));
        }
        (true, None) => s.pinned.push(chat),
    }
    Ok(())
}

/// Przestawia przypiętą rozmowę przed `before` (brak – na koniec).
fn reorder(s: &mut Settings, chat: (u32, &str), before: Option<(u32, &str)>) {
    let Some(from) = s.pinned.iter().position(|p| p.same(chat.0, chat.1)) else {
        return;
    };
    if before.is_some_and(|b| s.pinned[from].same(b.0, b.1)) {
        return;
    }
    let item = s.pinned.remove(from);
    let to = before
        .and_then(|b| s.pinned.iter().position(|p| p.same(b.0, b.1)))
        .unwrap_or(s.pinned.len());
    s.pinned.insert(to, item);
}

/// Usunięte konto zabiera swoje przypięte (jego numer może dostać nowe konto).
pub fn forget_account(app: &AppHandle, account: u32) {
    let _ = app
        .state::<AppState>()
        .edit_settings(|s| s.pinned.retain(|p| p.account != account));
    let _ = app.emit("pinned-changed", ());
}

#[tauri::command]
pub fn pinned_list(app: AppHandle, state: State<'_, AppState>, net: State<'_, Net>) -> PinnedList {
    let nets = crate::net::account_nets(&app);
    let settings = state.settings();
    let accounts = state.accounts();
    PinnedList {
        collapsed: settings.pinned_collapsed,
        items: view(&settings.pinned, &accounts, &nets, &net.model()),
    }
}

#[tauri::command]
pub fn pinned_set(
    app: AppHandle,
    state: State<'_, AppState>,
    account: u32,
    jid: String,
    room: bool,
    name: String,
    on: bool,
) -> Result<(), String> {
    // Odpiąć można też rozmowę konta, którego już nie ma.
    if on {
        account_id(&state, account)?;
    }
    let chat = PinnedChat {
        account,
        jid: bare_jid(&jid)?,
        room,
        name,
    };
    let to = chat.jid.clone();
    let was = is_pinned(&state, account, &to);
    let mut result = Ok(());
    state.edit_settings(|s| result = set(s, chat, on))?;
    result?;
    let _ = app.emit("pinned-changed", ());
    // Sieć z `chat_state: ["pin"]` dostaje zmianę (od 0.9.34); konto rozłączone – przypięcie zostaje tylko tu.
    if was != on && crate::protocols::shares(&app, account, "pin") {
        let flag = hejka_xmpp::ChatFlag::Pinned(on);
        let _ = app.state::<Net>().send(
            AccountId(account),
            hejka_xmpp::Command::SetChatFlag { to, flag },
        );
    }
    Ok(())
}

fn is_pinned(state: &AppState, account: u32, jid: &str) -> bool {
    let s = state.settings();
    s.pinned.iter().any(|p| p.same(account, jid))
}

/// Przypięcie zmienione w innym kliencie sieci (akcja `chat-pin`, od 0.9.34) – bez zdarzenia z powrotem.
/// Ponad limit przypiętych – pominięte.
pub fn from_network(app: &AppHandle, account: AccountId, jid: &str, on: bool) {
    let state = app.state::<AppState>();
    if is_pinned(&state, account.0, jid) == on {
        return;
    }
    let nets = crate::net::account_nets(app);
    let net = nets.get(&account.0);
    let room = net.is_some_and(|(d, _)| net_room(jid, d));
    let name = {
        let net_state = app.state::<Net>();
        let m = net_state.model();
        if room {
            crate::net::room_list_name(&m, account, jid, net)
        } else {
            m.roster.display_name(account, jid)
        }
    };
    let chat = PinnedChat {
        account: account.0,
        jid: jid.to_owned(),
        room,
        name,
    };
    let mut result = Ok(());
    let saved = state.edit_settings(|s| result = set(s, chat, on));
    if let Err(e) = saved.map(|_| ()).and(result) {
        eprintln!("Hejka IM: przypięcie z sieci pominięte: {e}");
        return;
    }
    let _ = app.emit("pinned-changed", ());
}

/// Rozmowa wskazana przez okno (kolejność przypiętych).
#[derive(Debug, serde::Deserialize)]
pub struct PinnedRef {
    account: u32,
    jid: String,
}

#[tauri::command]
pub fn pinned_move(
    app: AppHandle,
    state: State<'_, AppState>,
    item: PinnedRef,
    before: Option<PinnedRef>,
) -> Result<(), String> {
    state.edit_settings(|s| {
        reorder(
            s,
            (item.account, &item.jid),
            before.as_ref().map(|b| (b.account, b.jid.as_str())),
        );
    })?;
    let _ = app.emit("pinned-changed", ());
    Ok(())
}

#[tauri::command]
pub fn pinned_collapse(
    app: AppHandle,
    state: State<'_, AppState>,
    collapsed: bool,
) -> Result<(), String> {
    state.edit_settings(|s| s.pinned_collapsed = collapsed)?;
    let _ = app.emit("pinned-changed", ());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hejka_core::account::TlsMode;
    use hejka_core::recent::{Bump, Note, RecentKind};

    fn account(id: u32, jid: &str) -> AccountView {
        AccountView {
            id,
            jid: jid.into(),
            resource: String::new(),
            priority: 0,
            host: None,
            port: None,
            auto_connect: false,
            tls: TlsMode::default(),
            protocol: None,
            has_password: false,
        }
    }

    fn pin(account: u32, jid: &str, room: bool) -> PinnedChat {
        PinnedChat {
            account,
            jid: jid.into(),
            room,
            name: "zapamiętana".into(),
        }
    }

    fn tree() -> Vec<Node> {
        let caps = ["spaces", "mentions", "mute"].map(String::from);
        hejka_core::channels::parse(
            &serde_json::json!([
                { "id": "s1", "kind": "space", "name": "Serwer" },
                { "id": "k1", "kind": "category", "parent": "s1", "name": "Teksty" },
                { "id": "Aa1", "kind": "channel", "parent": "k1", "name": "ogólny", "unread": 7, "mentions": 2 },
                { "id": "c2", "kind": "channel", "parent": "k1", "name": "cichy", "unread": 9, "muted": true },
            ]),
            &caps,
        )
        .unwrap()
    }

    #[test]
    fn channels_take_name_place_and_counts_from_the_tree() {
        let accounts = [account(1, "ja@siec"), account(2, "ja@x.pl")];
        let nets = BTreeMap::from([(1, ("siec".to_owned(), "Sieć".to_owned()))]);
        let pins = [
            pin(1, "aa1@rooms.siec", true),
            pin(1, "c2@rooms.siec", true),
            pin(1, "nie-ma@rooms.siec", true),
            pin(9, "ktos@x.pl", false),
        ];
        let mut m = Model::default();
        // Rozłączone konto: nazwa zapamiętana, nic nie jest „usunięte”.
        let off = view(&pins, &accounts, &nets, &m);
        assert_eq!(off.len(), 3, "bez konta, którego nie ma");
        assert!(off.iter().all(|v| !v.online && !v.missing));
        assert_eq!(off[0].name, "zapamiętana");

        m.conn.insert(
            AccountId(1),
            ConnState::Online {
                jid: "ja@siec/r".into(),
            },
        );
        m.channels.insert(AccountId(1), tree());
        let on = view(&pins, &accounts, &nets, &m);
        assert_eq!(on[0].name, "ogólny");
        assert_eq!(on[0].jid, "Aa1@rooms.siec", "adres jak w sieci");
        assert_eq!(on[0].place, "Serwer · Sieć");
        assert_eq!((on[0].unread, on[0].mentions), (7, 2));
        assert_eq!(
            (on[1].unread, on[1].muted),
            (0, true),
            "wyciszony bez licznika"
        );
        assert!(on[2].missing && !on[0].missing);
    }

    #[test]
    fn jabber_rooms_and_contacts_count_from_recent() {
        let accounts = [account(1, "ja@x.pl"), account(2, "drugi@y.pl")];
        let mut m = Model::default();
        let note = |bump, kind| Note {
            kind,
            time: 5,
            outgoing: false,
            body: Some("hej"),
            sender: "",
            bump,
        };
        let a = AccountId(1);
        m.recent
            .note(a, "ola@x.pl", note(Bump::Count, RecentKind::Chat));
        m.recent
            .note(a, "kawa@muc.x", note(Bump::Mark, RecentKind::Room));
        let pins = [pin(1, "ola@x.pl", false), pin(1, "kawa@muc.x", true)];
        let v = view(&pins, &accounts, &BTreeMap::new(), &m);
        assert_eq!((v[0].unread, v[0].mentions, v[0].fresh), (1, 0, false));
        assert_eq!((v[1].unread, v[1].fresh), (0, true));
        assert_eq!(v[1].place, "muc.x · ja", "dwa konta Jabber – z kontem");
    }

    #[test]
    fn pinning_checks_address_limit_and_repeats() {
        let mut s = Settings::default();
        assert!(set(&mut s, pin(1, "bez-malpy", true), true).is_err());
        set(&mut s, pin(1, "Kawa@muc.x", true), true).unwrap();
        set(&mut s, pin(1, "kawa@muc.x", true), true).unwrap();
        assert_eq!(s.pinned.len(), 1);
        for i in 1..MAX_PINNED {
            set(&mut s, pin(1, &format!("p{i}@x.pl"), false), true).unwrap();
        }
        assert!(set(&mut s, pin(1, "za-duzo@x.pl", false), true).is_err());
        set(&mut s, pin(1, "KAWA@muc.x", true), false).unwrap();
        assert_eq!(s.pinned.len(), MAX_PINNED - 1);
        set(&mut s, pin(1, "nieznany@x.pl", false), false).unwrap();
    }

    #[test]
    fn order_changes_only_for_known_chats() {
        let mut s = Settings {
            pinned: ["a@x", "b@x", "c@x"].map(|j| pin(1, j, false)).into(),
            ..Settings::default()
        };
        let order = |s: &Settings| {
            s.pinned
                .iter()
                .map(|p| p.jid.split('@').next().unwrap_or_default().to_owned())
                .collect::<String>()
        };
        reorder(&mut s, (1, "c@x"), Some((1, "a@x")));
        assert_eq!(order(&s), "cab");
        reorder(&mut s, (1, "c@x"), None);
        assert_eq!(order(&s), "abc");
        reorder(&mut s, (1, "a@x"), Some((1, "a@x")));
        reorder(&mut s, (1, "obcy@x"), Some((1, "a@x")));
        assert_eq!(order(&s), "abc");
        reorder(&mut s, (1, "a@x"), Some((1, "obcy@x")));
        assert_eq!(order(&s), "bca", "nieznany cel – na koniec");
    }
}
