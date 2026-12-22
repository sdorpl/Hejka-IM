//! Zbiorowe zarządzanie kontaktami (etap 12a): polecenie dla kontaktów zaznaczonych na liście
//! (Ctrl+klik, Shift+klik, Ctrl+A; na telefonie – tryb zaznaczania). Każdy kontakt – osobne
//! polecenie do sesji jego konta (jedna strofa na kontakt; sesja kolejkuje je jak pojedyncze
//! zmiany), blokowanie – jedna lista na konto. Wynik – podsumowanie z liczbą błędów.
//! Granica danych: do [`MAX_BATCH`] kontaktów, konta i adresy sprawdzane, nazwa grupy jak przy
//! pojedynczej zmianie.

use std::collections::BTreeMap;

use hejka_core::account::AccountId;
use hejka_core::contact::{self, Contact};
use hejka_core::roster::DEFAULT_GROUP;
use hejka_xmpp::Command;
use serde::Deserialize;
use tauri::{AppHandle, State};

use crate::model::STRANGERS;
use crate::net::{Net, account_id, bare_jid, group_name};
use crate::state::AppState;

/// Najwięcej kontaktów w jednym poleceniu.
pub const MAX_BATCH: usize = 500;

/// Kontakt z listy.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub account: u32,
    pub jid: String,
}

/// Polecenie dla zaznaczonych.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Op {
    Remove,
    /// Przenieś do grupy (jedyna grupa kontaktu).
    Move {
        group: String,
    },
    /// Kopiuj do grupy (dodatkowa grupa).
    Copy {
        group: String,
    },
    /// Usuń z grupy.
    Ungroup {
        group: String,
    },
    Block,
    Unblock,
    GrantAuth,
    RevokeAuth,
    RequestAuth,
}

/// Polecenie sesji dla jednego kontaktu (`None` – nic do zrobienia, np. kontakt już w grupie);
/// blokowanie obsługuje [`contacts_batch`] listą na konto. `contact` – wpis z listy (brak – kontaktu
/// już nie ma: zmiany grup pomijamy).
pub fn command_for(op: &Op, jid: &str, contact: Option<&Contact>) -> Option<Command> {
    let groups_of = |c: &Contact| -> Vec<String> {
        c.groups
            .iter()
            .filter(|g| *g != DEFAULT_GROUP && *g != STRANGERS)
            .cloned()
            .collect()
    };
    let update = |c: &Contact, groups: Vec<String>| Command::UpdateContact {
        jid: jid.to_owned(),
        name: c.name.clone(),
        groups: groups.into_iter().take(contact::MAX_GROUPS).collect(),
    };
    match op {
        Op::Remove => Some(Command::RemoveContact {
            jid: jid.to_owned(),
        }),
        Op::Move { group } => {
            let c = contact?;
            let target = if group == DEFAULT_GROUP {
                Vec::new()
            } else {
                vec![group.clone()]
            };
            (groups_of(c) != target).then(|| update(c, target))
        }
        Op::Copy { group } => {
            let c = contact?;
            let mut g = groups_of(c);
            if group == DEFAULT_GROUP || g.contains(group) {
                return None;
            }
            g.push(group.clone());
            Some(update(c, g))
        }
        Op::Ungroup { group } => {
            let c = contact?;
            let g = groups_of(c);
            g.contains(group)
                .then(|| update(c, g.iter().filter(|x| *x != group).cloned().collect()))
        }
        Op::GrantAuth | Op::RevokeAuth => Some(Command::Authorize {
            jid: jid.to_owned(),
            grant: *op == Op::GrantAuth,
        }),
        Op::RequestAuth => Some(Command::RequestAuthorization {
            jid: jid.to_owned(),
        }),
        Op::Block | Op::Unblock => None,
    }
}

/// Polecenie dla zaznaczonych kontaktów; wynik – opis do pokazania.
#[tauri::command]
pub fn contacts_batch(
    app: AppHandle,
    state: State<'_, AppState>,
    net: State<'_, Net>,
    targets: Vec<Target>,
    op: Op,
) -> Result<String, String> {
    if targets.is_empty() || targets.len() > MAX_BATCH {
        return Err(tr!("Zaznacz od 1 do {max} kontaktów", max = MAX_BATCH));
    }
    let op = match op {
        Op::Move { group } => Op::Move {
            group: group_name(&group)?,
        },
        Op::Copy { group } => Op::Copy {
            group: group_name(&group)?,
        },
        Op::Ungroup { group } => Op::Ungroup {
            group: group_name(&group)?,
        },
        other => other,
    };
    let mut list: Vec<(AccountId, String)> = Vec::new();
    for t in &targets {
        let pair = (account_id(&state, t.account)?, bare_jid(&t.jid)?);
        if !list.contains(&pair) {
            list.push(pair);
        }
    }
    let (mut done, mut failed, mut skipped) = (0usize, 0usize, 0usize);
    if matches!(op, Op::Block | Op::Unblock) {
        let mut by_account: BTreeMap<AccountId, Vec<String>> = BTreeMap::new();
        for (a, j) in list {
            by_account.entry(a).or_default().push(j);
        }
        for (a, jids) in by_account {
            // Sieć z wtyczki bez blokowania – pominięta.
            if crate::protocols::features_of(&app, a.0)
                .is_some_and(|f| !f.iter().any(|x| x == "blocking"))
            {
                skipped += jids.len();
                continue;
            }
            let n = jids.len();
            if net
                .send(
                    a,
                    Command::SetBlocked {
                        jids,
                        block: op == Op::Block,
                    },
                )
                .is_ok()
            {
                done += n;
            } else {
                failed += n;
            }
        }
    } else {
        for (a, jid) in list {
            let plugin = crate::protocols::features_of(&app, a.0).is_some();
            let entry = net.model().roster.get(a, &jid).cloned();
            // Nadawca spoza listy – usunięcie tylko lokalne, inne zmiany go nie dotyczą.
            if entry
                .as_ref()
                .is_some_and(|c| c.groups.iter().any(|g| g == STRANGERS))
            {
                if op == Op::Remove {
                    net.model().roster.remove(a, &jid);
                    done += 1;
                } else {
                    skipped += 1;
                }
                continue;
            }
            // Grupy kontaktów sieci z dodatków zmienia sieć – API wtyczek nie ma jeszcze edycji grup.
            if plugin && matches!(op, Op::Move { .. } | Op::Copy { .. } | Op::Ungroup { .. }) {
                skipped += 1;
                continue;
            }
            match command_for(&op, &jid, entry.as_ref()).map(|cmd| net.send(a, cmd)) {
                Some(Ok(())) => done += 1,
                Some(Err(_)) => failed += 1,
                None => skipped += 1,
            }
        }
    }
    let mut parts = vec![tr!("Wykonano dla kontaktów: {done}", done = done)];
    if skipped > 0 {
        parts.push(tr!(
            "pominięte (bez zmian albo sieć tego nie obsługuje): {skipped}",
            skipped = skipped
        ));
    }
    if failed > 0 {
        parts.push(tr!(
            "nie udało się (brak połączenia konta): {failed}",
            failed = failed
        ));
    }
    Ok(format!("{}.", parts.join("; ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hejka_core::contact::Subscription;

    fn c(groups: &[&str]) -> Contact {
        Contact::new(
            "ola@x".into(),
            Some("Ola"),
            groups.iter().map(|g| (*g).to_owned()),
            Subscription::Both,
            false,
        )
    }

    fn groups(cmd: Option<Command>) -> Option<Vec<String>> {
        match cmd {
            Some(Command::UpdateContact { groups, name, .. }) => {
                assert_eq!(name.as_deref(), Some("Ola"));
                Some(groups)
            }
            None => None,
            Some(other) => panic!("{other:?}"),
        }
    }

    #[test]
    fn group_changes_keep_name_and_skip_no_ops() {
        let g = |s: &str| s.to_owned();
        let praca = c(&["Praca", "Znajomi"]);
        let mv = |x: &str| Op::Move { group: g(x) };
        assert_eq!(
            groups(command_for(&mv("Rodzina"), "ola@x", Some(&praca))),
            Some(vec![g("Rodzina")])
        );
        assert_eq!(
            groups(command_for(&mv(DEFAULT_GROUP), "ola@x", Some(&praca))),
            Some(vec![])
        );
        assert_eq!(
            groups(command_for(&mv("Praca"), "ola@x", Some(&c(&["Praca"])))),
            None
        );
        let cp = Op::Copy {
            group: g("Rodzina"),
        };
        assert_eq!(
            groups(command_for(&cp, "ola@x", Some(&praca))),
            Some(vec![g("Praca"), g("Znajomi"), g("Rodzina")])
        );
        assert_eq!(
            groups(command_for(
                &Op::Copy { group: g("Praca") },
                "ola@x",
                Some(&praca)
            )),
            None
        );
        let un = Op::Ungroup { group: g("Praca") };
        assert_eq!(
            groups(command_for(&un, "ola@x", Some(&praca))),
            Some(vec![g("Znajomi")])
        );
        assert_eq!(groups(command_for(&un, "ola@x", Some(&c(&[])))), None);
        // Kontaktu już nie ma – zmian grup nie wysyłamy; usunięcie i autoryzacja – tak.
        assert!(command_for(&cp, "ola@x", None).is_none());
        assert!(matches!(
            command_for(&Op::Remove, "ola@x", None),
            Some(Command::RemoveContact { .. })
        ));
        assert!(matches!(
            command_for(&Op::RevokeAuth, "ola@x", None),
            Some(Command::Authorize { grant: false, .. })
        ));
        assert!(command_for(&Op::Block, "ola@x", Some(&praca)).is_none());
    }

    #[test]
    fn ops_from_window_are_strict() {
        let op: Op = serde_json::from_str(r#"{"op":"move","group":"Praca"}"#).unwrap();
        assert_eq!(
            op,
            Op::Move {
                group: "Praca".into()
            }
        );
        assert!(serde_json::from_str::<Op>(r#"{"op":"move"}"#).is_err());
        assert!(serde_json::from_str::<Op>(r#"{"op":"format_disk"}"#).is_err());
        assert!(serde_json::from_str::<Target>(r#"{"account":1,"jid":"a@b","x":1}"#).is_err());
    }
}
