//! Lista kontaktów GG 10 (`ContactBook` w XML) przysyłana przez serwer w odpowiedzi na
//! `USERLIST100` (format 2). Dane z sieci: prosty, odporny odczyt bez parsera XML – tylko
//! elementy potrzebne liście (numer, nazwa, grupy, kontakt zablokowany), z limitami.
//!
//! Odczyt w jednym przejściu przez tekst: wtyczka działa w interpreterze WASM z limitem
//! pracy na zdarzenie, a lista prawdziwego konta ma tysiące kontaktów – osobne przeszukiwanie
//! tekstu dla każdego pola kontaktu przekraczało ten limit.

use std::collections::{BTreeMap, BTreeSet};

use crate::text::unescape;

/// Najwięcej kontaktów odczytywanych z listy.
pub const MAX_CONTACTS: usize = 10_000;
/// Najwięcej grup listy.
pub const MAX_GROUPS: usize = 1_000;
/// Identyfikator grupy domyślnej („Pozostali”) – kontakty bez grupy.
const DEFAULT_GROUP: &str = "00000000-0000-0000-0000-000000000000";

/// Kontakt z listy na serwerze.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub uin: u32,
    pub name: String,
    pub groups: Vec<String>,
    /// Kontakt zablokowany (`FlagIgnored`) – nie trafia na listę, serwer go blokuje.
    pub ignored: bool,
}

/// Pola kontaktu zebrane w trakcie odczytu (grupy jeszcze jako identyfikatory).
#[derive(Default)]
struct Raw<'a> {
    uin: Option<&'a str>,
    show: Option<&'a str>,
    nick: Option<&'a str>,
    first: Option<&'a str>,
    groups: Vec<&'a str>,
    ignored: Option<&'a str>,
}

/// Znacznik: nazwa, zamykający (`</a>`), samozamykający (`<a/>`).
fn tag(inner: &str) -> (&str, bool, bool) {
    let closing = inner.starts_with('/');
    let selfclosing = inner.ends_with('/');
    let name = inner
        .trim_start_matches('/')
        .split(|c: char| c.is_ascii_whitespace() || c == '/')
        .next()
        .unwrap_or("");
    (name, closing, selfclosing)
}

/// Odczyt listy w formacie GG 10. Wpisy bez poprawnego numeru są pomijane, powtórzone numery
/// – też (zostaje pierwszy).
pub fn parse(xml: &str) -> Vec<Entry> {
    let mut groups: BTreeMap<String, String> = BTreeMap::new();
    let mut group: Option<(Option<&str>, Option<&str>)> = None;
    let mut contact: Option<Raw> = None;
    let mut raws: Vec<Raw> = Vec::new();
    let mut pos = 0;
    while let Some(lt) = xml[pos..].find('<') {
        let start = pos + lt + 1;
        let Some(gt) = xml[start..].find('>') else {
            break; // ucięty znacznik – koniec odczytu
        };
        let inner = &xml[start..start + gt];
        pos = start + gt + 1;
        let (name, closing, selfclosing) = tag(inner);
        // Treść elementu: tekst do następnego znacznika (pola listy nie mają zagnieżdżeń).
        let text = || {
            let end = xml[pos..].find('<').map_or(xml.len(), |i| pos + i);
            &xml[pos..end]
        };
        match (name, closing) {
            ("Contact", false) if !selfclosing => contact = Some(Raw::default()),
            ("Contact", true) => {
                if let Some(c) = contact.take()
                    && raws.len() < MAX_CONTACTS * 2
                {
                    raws.push(c);
                }
            }
            ("Group", false) if !selfclosing && contact.is_none() => group = Some((None, None)),
            ("Group", true) => {
                if let Some((Some(id), Some(n))) = group.take()
                    && groups.len() < MAX_GROUPS
                {
                    groups
                        .entry(unescape(id.trim()))
                        .or_insert_with(|| unescape(n.trim()));
                }
            }
            (_, false) if !selfclosing => {
                if let Some(c) = &mut contact {
                    match name {
                        "GGNumber" => c.uin = c.uin.or(Some(text())),
                        "ShowName" => c.show = c.show.or(Some(text())),
                        "NickName" => c.nick = c.nick.or(Some(text())),
                        "FirstName" => c.first = c.first.or(Some(text())),
                        "GroupId" if c.groups.len() < 64 => c.groups.push(text()),
                        "FlagIgnored" => c.ignored = c.ignored.or(Some(text())),
                        _ => {}
                    }
                } else if let Some((id, n)) = &mut group {
                    match name {
                        "Id" => *id = id.or(Some(text())),
                        "Name" => *n = n.or(Some(text())),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    let mut out: Vec<Entry> = Vec::new();
    for c in raws {
        if out.len() >= MAX_CONTACTS {
            break;
        }
        let Some(uin) = c.uin.and_then(parse_uin) else {
            continue;
        };
        if !seen.insert(uin) {
            continue;
        }
        let name = [c.show, c.nick, c.first]
            .into_iter()
            .flatten()
            .map(|n| unescape(n.trim()))
            .find(|n| !n.is_empty())
            .unwrap_or_default();
        let mut names: Vec<String> = Vec::new();
        for id in c.groups {
            let id = unescape(id.trim());
            if id == DEFAULT_GROUP {
                continue;
            }
            if let Some(n) = groups.get(&id)
                && !n.is_empty()
                && !names.contains(n)
            {
                names.push(n.clone());
            }
        }
        let ignored = c
            .ignored
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"));
        out.push(Entry {
            uin,
            name,
            groups: names,
            ignored,
        });
    }
    out
}

/// Numer GG: same cyfry, od 1 do 4294967295.
pub fn parse_uin(s: &str) -> Option<u32> {
    let s = s.trim();
    if s.is_empty() || s.len() > 10 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u32>().ok().filter(|n| *n != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOK: &str = r#"<?xml version="1.0"?><ContactBook><Groups>
<Group><Id>00000000-0000-0000-0000-000000000000</Id><Name>Pozostali</Name><IsExpanded>true</IsExpanded></Group>
<Group><Id>g-1</Id><Name>Praca &amp; dom</Name></Group>
</Groups><Contacts>
<Contact><Guid>a</Guid><GGNumber>12345</GGNumber><ShowName>Ala &lt;3</ShowName><Groups><GroupId>g-1</GroupId><GroupId>00000000-0000-0000-0000-000000000000</GroupId></Groups><FlagNormal>true</FlagNormal></Contact>
<Contact><Guid>b</Guid><GGNumber>678</GGNumber><ShowName/><NickName>Bob</NickName><Groups/></Contact>
<Contact><Guid>c</Guid><GGNumber>abc</GGNumber><ShowName>Zły</ShowName></Contact>
<Contact><Guid>d</Guid><GGNumber>999</GGNumber><ShowName>Spam</ShowName><FlagIgnored>true</FlagIgnored></Contact>
<Contact><Guid>e</Guid><GGNumber>12345</GGNumber><ShowName>Powtórka</ShowName></Contact>
</Contacts></ContactBook>"#;

    #[test]
    fn parses_book() {
        let list = parse(BOOK);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].uin, 12345);
        assert_eq!(list[0].name, "Ala <3");
        assert_eq!(list[0].groups, vec!["Praca & dom".to_owned()]);
        assert_eq!(list[1].name, "Bob");
        assert!(list[1].groups.is_empty());
        assert!(list[2].ignored);
    }

    #[test]
    fn exact_tags_only() {
        // „Groups” i „GroupId” to nie „Group”; atrybuty i znaczniki samozamykające.
        let xml = "<Groups><GroupId>1</GroupId></Groups><Contact x='1'><GGNumber>7</GGNumber>\
                   <Groups><GroupId>1</GroupId></Groups></Contact><Contact/>";
        let list = parse(xml);
        assert_eq!(list.len(), 1);
        assert!(list[0].groups.is_empty());
        assert!(parse("<Contact><GGNumber>1").is_empty());
        assert_eq!(
            parse("<Contact><GGNumber>1</GGNumber></Contact><Contact><GGN").len(),
            1
        );
        assert!(parse("<<<>>><").is_empty());
    }

    /// Grupy podane po kontaktach też są przypisane.
    #[test]
    fn groups_after_contacts() {
        let xml = "<Contacts><Contact><GGNumber>5</GGNumber><Groups><GroupId>x</GroupId></Groups>\
                   </Contact></Contacts><Groups><Group><Id>x</Id><Name>Rodzina</Name></Group></Groups>";
        assert_eq!(parse(xml)[0].groups, vec!["Rodzina".to_owned()]);
    }

    #[test]
    fn limits() {
        let mut xml = String::new();
        for i in 1..=(MAX_CONTACTS as u32 + 5) {
            xml.push_str(&format!("<Contact><GGNumber>{i}</GGNumber></Contact>"));
        }
        assert_eq!(parse(&xml).len(), MAX_CONTACTS);
    }

    #[test]
    fn uins() {
        assert_eq!(parse_uin(" 42 "), Some(42));
        assert_eq!(parse_uin("0"), None);
        assert_eq!(parse_uin("4294967296"), None);
        assert_eq!(parse_uin("-1"), None);
    }
}
