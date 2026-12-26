//! Komendy okna archiwum („Historia”). Dni liczone w czasie lokalnym. Argumenty z okna są
//! sprawdzane: konto musi istnieć, identyfikator i dzień mieć poprawną postać.
//!
//! Komendy czytające pliki archiwum są `async` (poza wątkiem okien – duże archiwum nie zatrzymuje
//! programu), więc odpowiedzi mogą przyjść w innej kolejności niż prośby: okno odrzuca spóźnione.
//! Odczyt archiwum czeka na zlecone wcześniej zapisy ([`Net::archive`]), więc nigdy z blokadą modelu.

use std::collections::HashMap;

use chrono::Local;
use hejka_core::account::AccountId;
use hejka_core::archive::{self, Entry, Hit, Kind};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::model::Model;
use crate::net::Net;
use crate::state::AppState;

/// Rozmówca w archiwum z nazwą z listy kontaktów.
#[derive(Serialize)]
pub struct PeerView {
    account: u32,
    account_jid: String,
    jid: String,
    name: String,
    kind: Kind,
    count: usize,
    last_time: i64,
}

#[derive(Serialize)]
pub struct HitView {
    account: u32,
    jid: String,
    name: String,
    entry: Entry,
}

/// Wpis dnia z cytatem wiadomości, na którą odpowiada.
#[derive(Serialize)]
pub struct DayEntry {
    #[serde(flatten)]
    entry: Entry,
    #[serde(skip_serializing_if = "Option::is_none")]
    quote: Option<EntryQuote>,
}

/// Cytowana wiadomość; `id` 0 – nie ma jej w archiwum, jest najwyżej to, co podał nadawca odpowiedzi.
#[derive(Default, Serialize)]
pub struct EntryQuote {
    id: u64,
    time: i64,
    incoming: bool,
    sender: String,
    text: String,
    retracted: bool,
    moderated: Option<String>,
}

fn with_quotes(entries: Vec<Entry>, found: &HashMap<String, Entry>) -> Vec<DayEntry> {
    let quote = |e: &Entry| match found.get(&e.reply_to) {
        Some(q) => EntryQuote {
            id: q.id,
            time: q.time,
            incoming: q.incoming,
            sender: q.sender.clone(),
            text: hejka_core::sticker::as_text(&q.body)
                .chars()
                .take(crate::model::QUOTE_LEN)
                .collect(),
            retracted: q.retracted,
            moderated: q.moderated.clone(),
        },
        None => EntryQuote {
            text: crate::model::Quote::sender_text(&e.reply_text, &e.body),
            ..EntryQuote::default()
        },
    };
    entries
        .into_iter()
        .map(|entry| DayEntry {
            quote: (!entry.reply_to.is_empty() && !entry.retracted).then(|| quote(&entry)),
            entry,
        })
        .collect()
}

/// Nazwa rozmówcy jak w oknie rozmowy (`net::peer_name`); pokój – nazwa z listy albo JID.
fn peer_label(model: &Model, id: AccountId, own: &str, jid: &str, kind: Kind) -> String {
    match kind {
        Kind::Room => model.roster.display_name(id, jid),
        Kind::Chat => crate::net::peer_name(model, id, Some(own), jid),
    }
}

fn account(state: &AppState, id: u32) -> Result<AccountId, String> {
    let id = AccountId(id);
    state
        .account_ids()
        .contains(&id)
        .then_some(id)
        .ok_or_else(|| tr!("Nie ma takiego konta"))
}

/// Identyfikator rozmówcy z archiwum: jak w pliku indeksu, więc tylko limit i bez znaków sterujących.
fn peer(jid: &str) -> Result<&str, String> {
    if jid.is_empty() || jid.len() > 3071 || jid.chars().any(char::is_control) {
        return Err(tr!("Nieprawidłowy identyfikator"));
    }
    Ok(jid)
}

fn day(day: &str) -> Result<&str, String> {
    archive::is_day(day)
        .then_some(day)
        .ok_or_else(|| tr!("Nieprawidłowa data"))
}

#[tauri::command(async)]
pub fn archive_peers(
    state: State<'_, AppState>,
    net: State<'_, Net>,
) -> Result<Vec<PeerView>, String> {
    let mut out = Vec::new();
    for view in state.accounts() {
        let id = AccountId(view.id);
        let peers = net
            .archive(&state, |ar| ar.peers(id))
            .map_err(|e| e.to_string())?;
        let model = net.model();
        for p in peers {
            out.push(PeerView {
                account: view.id,
                account_jid: view.jid.clone(),
                name: peer_label(&model, id, &view.jid, &p.jid, p.kind),
                jid: p.jid,
                kind: p.kind,
                count: p.count,
                last_time: p.last_time,
            });
        }
    }
    out.sort_by_key(|p| std::cmp::Reverse(p.last_time));
    Ok(out)
}

#[tauri::command(async)]
pub fn archive_days(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
) -> Result<Vec<String>, String> {
    let id = self::account(&state, account)?;
    let jid = peer(&jid)?;
    net.archive(&state, |ar| ar.days(id, jid, &Local))
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn archive_day(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    account: u32,
    jid: String,
    day: String,
) -> Result<Vec<DayEntry>, String> {
    let id = self::account(&state, account)?;
    let (jid, day) = (peer(&jid)?, self::day(&day)?);
    net.archive(&state, |ar| {
        let entries = ar.day(id, jid, day, &Local)?;
        let found = ar.find_messages(id, jid, entries.iter().map(|e| e.reply_to.as_str()))?;
        Ok(with_quotes(entries, &found))
    })
    .map_err(|e: hejka_core::store::StoreError| e.to_string())
}

#[tauri::command(async)]
pub fn archive_search(
    state: State<'_, AppState>,
    net: State<'_, Net>,
    query: String,
    account: Option<u32>,
    jid: Option<String>,
) -> Result<Vec<HitView>, String> {
    let query: String = query.chars().take(256).collect();
    let jid = jid.as_deref().map(peer).transpose()?;
    let ids = match account {
        Some(a) => vec![self::account(&state, a)?],
        None => state.account_ids(),
    };
    let jids: Vec<(AccountId, String)> = state
        .accounts()
        .into_iter()
        .map(|a| (AccountId(a.id), a.jid))
        .collect();
    let mut out = Vec::new();
    for id in ids {
        let own = jids
            .iter()
            .find(|(a, _)| *a == id)
            .map(|(_, j)| j.as_str())
            .unwrap_or_default();
        let hits: Vec<Hit> = net
            .archive(&state, |ar| ar.search(id, &query, jid))
            .map_err(|e| e.to_string())?;
        let model = net.model();
        out.extend(hits.into_iter().map(|h| HitView {
            account: id.0,
            name: peer_label(&model, id, own, &h.jid, h.entry.kind),
            jid: h.jid,
            entry: h.entry,
        }));
    }
    out.sort_by_key(|h| std::cmp::Reverse(h.entry.time));
    out.truncate(archive::MAX_RESULTS);
    Ok(out)
}

/// Usuwa rozmowę (`day` – tylko ten dzień).
#[tauri::command(async)]
pub fn archive_delete(
    app: AppHandle,
    account: u32,
    jid: String,
    day: Option<String>,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let net = app.state::<Net>();
    let id = self::account(&state, account)?;
    let jid = peer(&jid)?;
    let day = day.as_deref().map(self::day).transpose()?;
    net.archive(&state, |ar| match day {
        Some(d) => ar.delete_day(id, jid, d, &Local),
        None => ar.delete_peer(id, jid),
    })
    .map_err(|e| e.to_string())?;
    // Cała rozmowa usunięta – znika też z listy ostatnich rozmów.
    if day.is_none() {
        net.model().remove_recent(id, jid);
        crate::recent::touch(&app);
    }
    Ok(())
}

/// Okno „Historia” (895×523, najmniej 780×500 – jak we wzorze); z rozmówcą – od razu jego archiwum.
#[tauri::command]
pub async fn open_archive(
    app: AppHandle,
    account: Option<u32>,
    jid: Option<String>,
) -> Result<(), String> {
    let target = match (account, jid) {
        (Some(a), Some(j)) => {
            let state = app.state::<AppState>();
            Some((self::account(&state, a)?.0, peer(&j)?.to_owned()))
        }
        _ => None,
    };
    if crate::platform::is_open(&app, "archive") {
        if let Some((account, jid)) = target {
            let _ = app.emit("archive-select", ArchiveTarget { account, jid });
        }
    } else if let Some((account, jid)) = target {
        // Nowe okno odbierze rozmówcę po załadowaniu (`archive_take_target`).
        app.state::<Net>().set_archive_target(account, jid);
    }
    crate::platform::open(
        &app,
        crate::platform::Win {
            label: "archive",
            title: &tr!("Archiwum"),
            url: "archive.html".into(),
            size: (895.0, 523.0),
            min_size: (780.0, 500.0),
        },
        true,
    )?;
    Ok(())
}

#[derive(Clone, Serialize)]
pub struct ArchiveTarget {
    pub account: u32,
    pub jid: String,
}

/// Rozmówca do zaznaczenia przy otwarciu okna (okno mogło jeszcze nie słuchać zdarzeń).
#[tauri::command]
pub fn archive_take_target(net: State<'_, Net>) -> Option<ArchiveTarget> {
    net.take_archive_target()
        .map(|(account, jid)| ArchiveTarget { account, jid })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_checked() {
        assert!(peer("ola@hejka.test").is_ok());
        assert!(peer("").is_err());
        assert!(peer("a\nb").is_err());
        assert!(peer(&"x".repeat(4000)).is_err());
        assert!(day("2026-12-06").is_ok());
        assert!(day("../../etc").is_err());
    }

    #[test]
    fn day_entries_carry_quotes() {
        let entry = |id: u64, body: &str, to: &str, text: &str| Entry {
            id,
            time: 5,
            incoming: true,
            kind: Kind::Chat,
            sender: String::new(),
            body: body.into(),
            sid: String::new(),
            mid: format!("m{id}"),
            edited: false,
            retracted: false,
            moderated: None,
            encrypted: false,
            reply_to: to.into(),
            reply_text: text.into(),
            rooms: Vec::new(),
            expires: None,
        };
        let found = HashMap::from([("m1".to_owned(), entry(1, "Kiedy?", "", ""))]);
        let day = with_quotes(
            vec![
                entry(1, "Kiedy?", "", ""),
                entry(2, "jutro", "m1", "podane"),
                entry(3, "tak", "obca", "podane"),
                entry(4, "↪ Ewa: Kto?\nja", "obca", ""),
            ],
            &found,
        );
        let quotes: Vec<_> = day
            .iter()
            .map(|e| e.quote.as_ref().map(|q| (q.id, q.text.as_str())))
            .collect();
        assert_eq!(
            quotes,
            [
                None,
                Some((1, "Kiedy?")),
                Some((0, "podane")),
                Some((0, "Ewa: Kto?"))
            ]
        );
    }
}
