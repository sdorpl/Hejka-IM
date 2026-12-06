//! Stan sieciowy aplikacji niezależny od Tauri: lista kontaktów wszystkich kont, stany połączeń,
//! otwarte rozmowy i prośby o autoryzację. [`Model::apply`] zamienia zdarzenie połączenia na
//! zmiany stanu i listę zdarzeń dla okien ([`Ui`]) – dzięki temu całość ma testy bez okna.
//!
//! Grupa „Spoza listy” dla nadawców spoza listy kontaktów – na podstawie AQQ-RS
//! (`app/src/net.rs`, `STRANGERS`), MIT.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use hejka_core::account::AccountId;
use hejka_core::contact::{Availability, ChatState, Contact, Subscription};
use hejka_core::roster::RosterModel;
use hejka_xmpp::Event;
use serde::Serialize;

/// Grupa nadawców spoza listy kontaktów.
pub const STRANGERS: &str = "Spoza listy";
/// Najwięcej wiadomości trzymanych w pamięci jednej rozmowy (całość – w archiwum).
pub const MAX_LINES: usize = 500;
/// Najwięcej otwartych rozmów.
pub const MAX_CHATS: usize = 64;
/// Najwięcej czekających próśb o autoryzację.
pub const MAX_AUTH_REQUESTS: usize = 64;

/// Stan połączenia konta.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ConnState {
    #[default]
    Offline,
    Connecting,
    Retrying {
        reason: String,
        seconds: u64,
    },
    Online {
        jid: String,
    },
    AuthFailed {
        reason: String,
    },
}

/// Jeden wiersz rozmowy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ChatLine {
    pub id: u64,
    /// Czas w sekundach od 1970 (UTC); okno pokazuje czas lokalny.
    pub time: i64,
    pub incoming: bool,
    pub body: String,
    pub resource: String,
    /// Wiersz z archiwum (pokazany przy otwarciu rozmowy), nie z bieżącej sesji.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub history: bool,
}

/// Otwarta rozmowa (zakładka okna rozmów).
#[derive(Clone, Debug, Serialize)]
pub struct Conversation {
    pub account: u32,
    pub jid: String,
    pub lines: VecDeque<ChatLine>,
    pub unread: usize,
    pub typing: Option<ChatState>,
}

/// Zdarzenia dla okien.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ui {
    RosterChanged,
    AccountsChanged,
    /// Nowy wiersz w rozmowie; `open` – okno rozmów trzeba otworzyć.
    ChatLine {
        account: u32,
        jid: String,
        line: ChatLine,
        open: bool,
    },
    ChatState {
        account: u32,
        jid: String,
        state: ChatState,
    },
    AuthRequest {
        account: u32,
        jid: String,
    },
    Notice(String),
    /// Wizytówka (`jid` `None` – własna konta).
    VCard {
        account: u32,
        jid: Option<String>,
        card: Box<hejka_core::vcard::VCard>,
    },
    VCardSaved {
        account: u32,
    },
    /// Zmieniła się lista zablokowanych konta.
    BlocklistChanged {
        account: u32,
    },
    /// Strofa dla konsoli XML (hasła zamaskowane przez `hejka-xmpp`).
    Xml {
        account: u32,
        incoming: bool,
        xml: String,
    },
}

#[derive(Debug, Default)]
pub struct Model {
    pub roster: RosterModel,
    pub conn: BTreeMap<AccountId, ConnState>,
    /// Wybrany stan własny (dla wszystkich kont) i opis.
    pub own: (Availability, String),
    pub chats: Vec<Conversation>,
    pub auth_requests: VecDeque<(AccountId, String)>,
    /// Lista zablokowanych każdego konta (XEP-0191).
    pub blocked: BTreeMap<AccountId, BTreeSet<String>>,
    next_line: u64,
}

impl Model {
    fn chat_index(&self, account: AccountId, jid: &str) -> Option<usize> {
        self.chats
            .iter()
            .position(|c| c.account == account.0 && c.jid == jid)
    }

    /// Otwiera rozmowę (albo zwraca istniejącą). Ponad limit zamyka najstarszą bez nieprzeczytanych.
    pub fn open_chat(&mut self, account: AccountId, jid: &str) -> usize {
        if let Some(i) = self.chat_index(account, jid) {
            return i;
        }
        if self.chats.len() >= MAX_CHATS {
            let victim = self.chats.iter().position(|c| c.unread == 0).unwrap_or(0);
            self.chats.remove(victim);
        }
        self.chats.push(Conversation {
            account: account.0,
            jid: jid.to_owned(),
            lines: VecDeque::new(),
            unread: 0,
            typing: None,
        });
        self.chats.len() - 1
    }

    pub fn close_chat(&mut self, account: AccountId, jid: &str) {
        if let Some(i) = self.chat_index(account, jid) {
            self.chats.remove(i);
        }
    }

    /// Usuwa wszystko, co dotyczy usuniętego konta.
    pub fn forget_account(&mut self, account: AccountId) {
        self.roster.remove_account(account);
        self.conn.remove(&account);
        self.chats.retain(|c| c.account != account.0);
        self.auth_requests.retain(|(a, _)| *a != account);
        self.blocked.remove(&account);
    }

    pub fn mark_read(&mut self, account: AccountId, jid: &str) {
        if let Some(i) = self.chat_index(account, jid) {
            self.chats[i].unread = 0;
        }
    }

    /// Dopisuje wiersz do rozmowy (otwiera ją w razie potrzeby).
    pub fn push_line(
        &mut self,
        account: AccountId,
        jid: &str,
        incoming: bool,
        body: String,
        resource: String,
        time: i64,
    ) -> (ChatLine, bool) {
        let was_open = self.chat_index(account, jid).is_some();
        let i = self.open_chat(account, jid);
        self.next_line += 1;
        let line = ChatLine {
            id: self.next_line,
            time,
            incoming,
            body,
            resource,
            history: false,
        };
        let chat = &mut self.chats[i];
        if chat.lines.len() >= MAX_LINES {
            chat.lines.pop_front();
        }
        chat.lines.push_back(line.clone());
        if incoming {
            chat.unread += 1;
            chat.typing = None;
        }
        (line, !was_open)
    }

    /// Wstawia na początek pustej rozmowy wiersze z archiwum `(czas, przychodzący, treść)`.
    /// Rozmowa, która ma już wiersze, zostaje bez zmian.
    pub fn add_history(&mut self, account: AccountId, jid: &str, lines: Vec<(i64, bool, String)>) {
        let Some(i) = self.chat_index(account, jid) else {
            return;
        };
        if !self.chats[i].lines.is_empty() {
            return;
        }
        for (time, incoming, body) in lines.into_iter().take(MAX_LINES) {
            self.next_line += 1;
            let line = ChatLine {
                id: self.next_line,
                time,
                incoming,
                body,
                resource: String::new(),
                history: true,
            };
            self.chats[i].lines.push_back(line);
        }
    }

    /// Stan wszystkich kont razem: najwyższy stan połączonych kont („makro” stanów).
    pub fn any_online(&self) -> bool {
        self.conn
            .values()
            .any(|c| matches!(c, ConnState::Online { .. }))
    }

    /// Zdarzenie połączenia konta → zmiany stanu i zdarzenia dla okien.
    pub fn apply(&mut self, account: AccountId, ev: Event, now: i64) -> Vec<Ui> {
        let mut ui = Vec::new();
        match ev {
            Event::Connecting => {
                self.conn.insert(account, ConnState::Connecting);
                self.roster.account_offline(account);
                ui.extend([Ui::AccountsChanged, Ui::RosterChanged]);
            }
            Event::Retrying { reason, retry_in } => {
                self.conn.insert(
                    account,
                    ConnState::Retrying {
                        reason,
                        seconds: retry_in.as_secs(),
                    },
                );
                ui.push(Ui::AccountsChanged);
            }
            Event::AuthFailed { reason } => {
                self.conn.insert(
                    account,
                    ConnState::AuthFailed {
                        reason: reason.clone(),
                    },
                );
                ui.extend([Ui::AccountsChanged, Ui::Notice(reason)]);
            }
            Event::Online { jid } => {
                self.conn.insert(account, ConnState::Online { jid });
                ui.push(Ui::AccountsChanged);
            }
            Event::Closed => {
                // Odrzucone hasło zostaje widoczne do następnej próby.
                if !matches!(self.conn.get(&account), Some(ConnState::AuthFailed { .. })) {
                    self.conn.insert(account, ConnState::Offline);
                }
                self.roster.account_offline(account);
                ui.extend([Ui::AccountsChanged, Ui::RosterChanged]);
            }
            Event::Roster(list) => {
                // Nadawcy spoza listy zostają w swojej grupie, dopóki nie trafią na listę.
                let strangers: Vec<Contact> = self
                    .roster
                    .members(STRANGERS)
                    .into_iter()
                    .filter(|(a, c)| *a == account && !list.iter().any(|l| l.jid == c.jid))
                    .map(|(_, c)| c)
                    .collect();
                let mut all = list;
                all.extend(strangers);
                self.roster.replace(account, all);
                ui.push(Ui::RosterChanged);
            }
            Event::RosterChanged { jid, contact } => {
                match contact {
                    Some(c) => self.roster.upsert(account, c),
                    None => {
                        self.roster.remove(account, &jid);
                    }
                }
                ui.push(Ui::RosterChanged);
            }
            Event::Presence {
                jid,
                resource,
                availability,
                status,
            } => {
                if self
                    .roster
                    .set_presence(account, &jid, &resource, availability, &status)
                {
                    ui.push(Ui::RosterChanged);
                }
            }
            Event::Message {
                from,
                resource,
                body,
                truncated,
            } => {
                if self.roster.get(account, &from).is_none() {
                    let c = Contact::new(
                        from.clone(),
                        None,
                        [STRANGERS.to_owned()],
                        Subscription::None,
                        false,
                    );
                    self.roster.upsert(account, c);
                    ui.push(Ui::RosterChanged);
                }
                let (line, open) = self.push_line(account, &from, true, body, resource, now);
                ui.push(Ui::ChatLine {
                    account: account.0,
                    jid: from,
                    line,
                    open,
                });
                if truncated {
                    ui.push(Ui::Notice(
                        "Otrzymana wiadomość była za długa i została skrócona".into(),
                    ));
                }
            }
            Event::ChatState { from, state, .. } => {
                if let Some(i) = self.chat_index(account, &from) {
                    self.chats[i].typing = Some(state);
                    ui.push(Ui::ChatState {
                        account: account.0,
                        jid: from,
                        state,
                    });
                }
            }
            Event::AuthorizationRequest { from } => {
                let key = (account, from.clone());
                if !self.auth_requests.contains(&key) {
                    if self.auth_requests.len() >= MAX_AUTH_REQUESTS {
                        self.auth_requests.pop_front();
                    }
                    self.auth_requests.push_back(key);
                    ui.push(Ui::AuthRequest {
                        account: account.0,
                        jid: from,
                    });
                }
            }
            Event::AuthorizationRevoked { from } => {
                let name = self.roster.display_name(account, &from);
                ui.push(Ui::Notice(format!(
                    "{name} odrzucił(a) albo cofnął(-ęła) autoryzację"
                )));
            }
            Event::Error(text) => ui.push(Ui::Notice(text)),
            Event::VCard { jid, card } => ui.push(Ui::VCard {
                account: account.0,
                jid,
                card,
            }),
            Event::VCardSaved => ui.push(Ui::VCardSaved { account: account.0 }),
            Event::Blocklist(list) => {
                self.blocked.insert(account, list.into_iter().collect());
                ui.push(Ui::BlocklistChanged { account: account.0 });
            }
            Event::BlocklistChanged {
                blocked,
                unblocked,
                all,
            } => {
                let set = self.blocked.entry(account).or_default();
                if all {
                    set.clear();
                }
                for j in unblocked {
                    set.remove(&j);
                }
                set.extend(blocked);
                ui.push(Ui::BlocklistChanged { account: account.0 });
            }
            Event::Xml { incoming, xml } => ui.push(Ui::Xml {
                account: account.0,
                incoming,
                xml,
            }),
        }
        ui
    }

    /// Usuwa odpowiedzianą prośbę o autoryzację.
    pub fn take_auth_request(&mut self, account: AccountId, jid: &str) -> bool {
        let before = self.auth_requests.len();
        self.auth_requests
            .retain(|(a, j)| !(*a == account && j == jid));
        before != self.auth_requests.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const A: AccountId = AccountId(1);

    fn contact(jid: &str) -> Contact {
        Contact::new(
            jid.into(),
            None,
            Vec::<String>::new(),
            Subscription::Both,
            false,
        )
    }

    #[test]
    fn blocklist_is_tracked_per_account() {
        let mut m = Model::default();
        m.apply(
            A,
            Event::Blocklist(vec!["a@x.pl".into(), "b@x.pl".into()]),
            0,
        );
        m.apply(
            A,
            Event::BlocklistChanged {
                blocked: vec!["c@x.pl".into()],
                unblocked: vec!["a@x.pl".into()],
                all: false,
            },
            0,
        );
        let list: Vec<_> = m.blocked[&A].iter().cloned().collect();
        assert_eq!(list, ["b@x.pl", "c@x.pl"]);
        m.apply(
            A,
            Event::BlocklistChanged {
                blocked: vec![],
                unblocked: vec![],
                all: true,
            },
            0,
        );
        assert!(m.blocked[&A].is_empty());
        m.forget_account(A);
        assert!(!m.blocked.contains_key(&A));
    }

    #[test]
    fn history_goes_only_into_empty_chat() {
        let mut m = Model::default();
        m.open_chat(A, "ola@x.pl");
        m.add_history(
            A,
            "ola@x.pl",
            vec![(1, true, "stara".into()), (2, false, "moja".into())],
        );
        let c = &m.chats[0];
        assert_eq!(c.lines.len(), 2);
        assert!(c.lines.iter().all(|l| l.history));
        assert_eq!(c.unread, 0);
        m.add_history(A, "ola@x.pl", vec![(3, true, "druga".into())]);
        assert_eq!(m.chats[0].lines.len(), 2);
        let (line, _) = m.push_line(A, "ola@x.pl", true, "nowa".into(), String::new(), 4);
        assert!(!line.history && line.id > 2);
        m.add_history(A, "nie@ma.pl", vec![(1, true, "x".into())]);
        assert_eq!(m.chats.len(), 1);
    }

    #[test]
    fn connection_states() {
        let mut m = Model::default();
        assert_eq!(
            m.apply(A, Event::Connecting, 0),
            [Ui::AccountsChanged, Ui::RosterChanged]
        );
        let retry = Event::Retrying {
            reason: "x".into(),
            retry_in: Duration::from_secs(4),
        };
        m.apply(A, retry, 0);
        assert_eq!(
            m.conn[&A],
            ConnState::Retrying {
                reason: "x".into(),
                seconds: 4
            }
        );
        m.apply(
            A,
            Event::Online {
                jid: "a@b/c".into(),
            },
            0,
        );
        assert!(m.any_online());
        m.apply(
            A,
            Event::AuthFailed {
                reason: "złe hasło".into(),
            },
            0,
        );
        m.apply(A, Event::Closed, 0);
        assert_eq!(
            m.conn[&A],
            ConnState::AuthFailed {
                reason: "złe hasło".into()
            }
        );
        assert!(!m.any_online());
    }

    #[test]
    fn messages_open_chats_and_strangers() {
        let mut m = Model::default();
        m.apply(A, Event::Roster(vec![contact("ola@x")]), 0);
        let ev = Event::Message {
            from: "ola@x".into(),
            resource: "Dom".into(),
            body: "Hej".into(),
            truncated: false,
        };
        let ui = m.apply(A, ev, 100);
        let Ui::ChatLine { open, line, .. } = &ui[0] else {
            panic!("{ui:?}")
        };
        assert!(*open && line.incoming && line.time == 100);
        assert_eq!(m.chats[0].unread, 1);
        m.mark_read(A, "ola@x");
        assert_eq!(m.chats[0].unread, 0);

        // Nieznany nadawca: grupa „Spoza listy”, zostaje po odświeżeniu listy z serwera.
        let ev = Event::Message {
            from: "obcy@y".into(),
            resource: String::new(),
            body: "?".into(),
            truncated: true,
        };
        let ui = m.apply(A, ev, 1);
        assert!(ui.contains(&Ui::RosterChanged));
        assert!(ui.iter().any(|u| matches!(u, Ui::Notice(_))));
        m.apply(A, Event::Roster(vec![contact("ola@x")]), 2);
        assert_eq!(m.roster.members(STRANGERS).len(), 1);
        // Gdy trafi na listę – znika z „Spoza listy”.
        m.apply(
            A,
            Event::Roster(vec![contact("ola@x"), contact("obcy@y")]),
            3,
        );
        assert!(m.roster.members(STRANGERS).is_empty());
    }

    #[test]
    fn chat_limits_and_states() {
        let mut m = Model::default();
        for i in 0..(MAX_LINES + 10) {
            m.push_line(A, "ola@x", false, format!("{i}"), String::new(), 0);
        }
        assert_eq!(m.chats[0].lines.len(), MAX_LINES);
        assert_eq!(m.chats[0].lines[0].body, "10");
        for i in 0..(MAX_CHATS + 5) {
            m.open_chat(A, &format!("u{i}@x"));
        }
        assert_eq!(m.chats.len(), MAX_CHATS);
        // Stan pisania tylko dla otwartej rozmowy.
        let st = |from: &str| Event::ChatState {
            from: from.into(),
            resource: String::new(),
            state: ChatState::Composing,
        };
        assert!(m.apply(A, st("nikt@x"), 0).is_empty());
        let jid = m.chats.last().unwrap().jid.clone();
        assert_eq!(m.apply(A, st(&jid), 0).len(), 1);
        m.close_chat(A, &jid);
        assert!(m.chat_index(A, &jid).is_none());
    }

    #[test]
    fn authorization_requests_are_deduplicated_and_limited() {
        let mut m = Model::default();
        let req = |j: &str| Event::AuthorizationRequest { from: j.into() };
        assert_eq!(m.apply(A, req("ola@x"), 0).len(), 1);
        assert!(m.apply(A, req("ola@x"), 0).is_empty());
        for i in 0..100 {
            m.apply(A, req(&format!("u{i}@x")), 0);
        }
        assert_eq!(m.auth_requests.len(), MAX_AUTH_REQUESTS);
        let (a, j) = m.auth_requests.back().cloned().unwrap();
        assert!(m.take_auth_request(a, &j));
        assert!(!m.take_auth_request(a, &j));
    }
}
