//! Lista kontaktów GG 10 (`ContactBook` w XML) przysyłana przez serwer w odpowiedzi na
//! `USERLIST100` (format 2). Dane z sieci: prosty, odporny odczyt bez parsera XML – tylko
//! elementy potrzebne liście (numer, nazwa, grupy, kontakt zablokowany), z limitami.

use crate::text::unescape;

/// Najwięcej kontaktów odczytywanych z listy.
pub const MAX_CONTACTS: usize = 10_000;
/// Najwięcej grup listy.
pub const MAX_GROUPS: usize = 1_000;
/// Identyfikator grupy domyślnej („Pozostali”) – kontakty bez grupy.
const DEFAULT_GROUP: &str = "00000000-0000-0000-0000-000000000000";

/// Kontakt z listy serwera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub uin: u32,
    pub name: String,
    pub groups: Vec<String>,
    /// Kontakt zablokowany (`FlagIgnored`) – nie trafia na listę, serwer go blokuje.
    pub ignored: bool,
}

/// Treść kolejnych elementów `<tag>…</tag>` (bez zagnieżdżeń tego samego znacznika).
fn elements<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        match after.chars().next() {
            Some('>') | Some(' ') | Some('\t') | Some('\r') | Some('\n') | Some('/') => {}
            _ => {
                rest = after;
                continue;
            }
        }
        let Some(gt) = after.find('>') else { break };
        if after[..gt].ends_with('/') {
            out.push("");
            rest = &after[gt + 1..];
            continue;
        }
        let body = &after[gt + 1..];
        let Some(end) = body.find(&close) else { break };
        out.push(&body[..end]);
        rest = &body[end + close.len()..];
    }
    out
}

fn first(xml: &str, tag: &str) -> Option<String> {
    elements(xml, tag)
        .into_iter()
        .next()
        .map(|v| unescape(v.trim()))
}

/// Odczyt listy w formacie GG 10. Wpisy bez poprawnego numeru są pomijane.
pub fn parse(xml: &str) -> Vec<Entry> {
    let mut groups: Vec<(String, String)> = Vec::new();
    for g in elements(xml, "Group").into_iter().take(MAX_GROUPS) {
        if let (Some(id), Some(name)) = (first(g, "Id"), first(g, "Name")) {
            groups.push((id, name));
        }
    }
    let mut out: Vec<Entry> = Vec::new();
    for c in elements(xml, "Contact") {
        if out.len() >= MAX_CONTACTS {
            break;
        }
        let Some(uin) = first(c, "GGNumber").and_then(|n| parse_uin(&n)) else {
            continue;
        };
        if out.iter().any(|e| e.uin == uin) {
            continue;
        }
        let name = ["ShowName", "NickName", "FirstName"]
            .iter()
            .filter_map(|t| first(c, t))
            .find(|n| !n.is_empty())
            .unwrap_or_default();
        let mut names = Vec::new();
        for id in elements(c, "GroupId") {
            let id = unescape(id.trim());
            if id == DEFAULT_GROUP {
                continue;
            }
            if let Some((_, n)) = groups.iter().find(|(gid, _)| *gid == id)
                && !n.is_empty()
                && !names.contains(n)
            {
                names.push(n.clone());
            }
        }
        let ignored = first(c, "FlagIgnored").is_some_and(|v| v.eq_ignore_ascii_case("true"));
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

    const BOOK: &str = r#"<ContactBook><Groups>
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
        assert_eq!(
            elements("<Groups><GroupId>1</GroupId></Groups>", "Group").len(),
            0
        );
        assert_eq!(elements("<a x='1'>v</a><a/>", "a"), vec!["v", ""]);
        assert!(parse("<Contact><GGNumber>1").is_empty());
    }

    #[test]
    fn uins() {
        assert_eq!(parse_uin(" 42 "), Some(42));
        assert_eq!(parse_uin("0"), None);
        assert_eq!(parse_uin("4294967296"), None);
        assert_eq!(parse_uin("-1"), None);
    }
}
