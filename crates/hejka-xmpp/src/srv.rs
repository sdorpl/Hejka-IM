//! Wybór serwera konta z rekordów SRV (XEP-0368): `_xmpps-client` (TLS od początku) i `_xmpp-client`
//! (STARTTLS) razem, według wspólnych priorytetów i wag (RFC 2782). `tokio-xmpp` czyta naraz tylko jeden
//! rodzaj i bierze rekordy w kolejności z odpowiedzi.

use std::time::Duration;

use hickory_resolver::TokioResolver;
use hickory_resolver::proto::rr::RData;

/// Najdłuższy odczyt rekordów; potem – jak bez rekordów.
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(8);
/// Najwięcej branych pod uwagę rekordów jednego rodzaju i prób w jednym połączeniu.
const MAX_RECORDS: usize = 32;
const MAX_TARGETS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Record {
    priority: u16,
    weight: u16,
    port: u16,
    /// Nazwa bez końcowej kropki; pusta (w DNS „.”) – usługi nie ma.
    host: String,
}

/// Serwer do wypróbowania; `direct` – TLS od początku, inaczej STARTTLS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub host: String,
    pub port: u16,
    pub direct: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Plan {
    /// Rekordów nie ma (albo nie udało się ich odczytać): domena konta na porcie domyślnym, STARTTLS.
    Domain,
    /// Po kolei, do pierwszego działającego.
    Targets(Vec<Target>),
    /// Domena wprost ogłasza brak usługi – z jej adresem łączyć się nie wolno (XEP-0368 §5).
    Off,
}

/// Plan połączenia z serwerem domeny `domain`.
pub(crate) async fn lookup(domain: &str) -> Plan {
    let Ok(resolver) = TokioResolver::builder_tokio().and_then(|b| b.build()) else {
        return Plan::Domain;
    };
    let (direct, starttls) = tokio::join!(
        records(&resolver, "_xmpps-client._tcp", domain),
        records(&resolver, "_xmpp-client._tcp", domain),
    );
    plan(&direct, &starttls, random)
}

async fn records(resolver: &TokioResolver, service: &str, domain: &str) -> Vec<Record> {
    let name = format!("{service}.{}.", domain.trim_end_matches('.'));
    let Ok(Ok(found)) = tokio::time::timeout(LOOKUP_TIMEOUT, resolver.srv_lookup(name)).await
    else {
        return Vec::new();
    };
    found
        .answers()
        .iter()
        .filter_map(|r| match &r.data {
            RData::SRV(s) => Some(Record {
                priority: s.priority,
                weight: s.weight,
                port: s.port,
                host: s.target.to_ascii().trim_end_matches('.').to_owned(),
            }),
            _ => None,
        })
        .take(MAX_RECORDS)
        .collect()
}

/// Liczba losowa od 0 do `max` włącznie.
fn random(max: u32) -> u32 {
    use ring::rand::SecureRandom;
    let mut b = [0u8; 8];
    // Bez losowości – zawsze pierwszy rekord grupy; połączenie i tak dojdzie do skutku.
    let _ = ring::rand::SystemRandom::new().fill(&mut b);
    u32::try_from(u64::from_le_bytes(b) % (u64::from(max) + 1)).unwrap_or(0)
}

fn plan(direct: &[Record], starttls: &[Record], mut random: impl FnMut(u32) -> u32) -> Plan {
    if direct.is_empty() && starttls.is_empty() {
        return Plan::Domain;
    }
    let mut left: Vec<(&Record, bool)> = direct
        .iter()
        .map(|r| (r, true))
        .chain(starttls.iter().map(|r| (r, false)))
        .filter(|(r, _)| !r.host.is_empty() && r.host.len() <= 253 && r.port != 0)
        .collect();
    // W grupie najpierw waga 0 (RFC 2782) – inaczej prawie nigdy nie byłaby wylosowana.
    left.sort_by_key(|(r, _)| (r.priority, r.weight != 0));
    let mut out: Vec<Target> = Vec::new();
    while let Some((first, _)) = left.first()
        && out.len() < MAX_TARGETS
    {
        let group = left
            .iter()
            .take_while(|(r, _)| r.priority == first.priority)
            .count();
        let sum = left[..group].iter().map(|(r, _)| u32::from(r.weight)).sum();
        let pick = random(sum);
        let mut run = 0;
        let i = left[..group]
            .iter()
            .position(|(r, _)| {
                run += u32::from(r.weight);
                run >= pick
            })
            .unwrap_or(0);
        let (r, direct) = left.remove(i);
        let target = Target {
            host: r.host.clone(),
            port: r.port,
            direct,
        };
        if !out.contains(&target) {
            out.push(target);
        }
    }
    if out.is_empty() {
        Plan::Off
    } else {
        Plan::Targets(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(priority: u16, weight: u16, host: &str) -> Record {
        Record {
            priority,
            weight,
            port: 5222,
            host: host.into(),
        }
    }

    /// Nazwy w kolejności prób; TLS od początku – z „!”.
    fn order(direct: &[Record], starttls: &[Record], random: impl FnMut(u32) -> u32) -> String {
        match plan(direct, starttls, random) {
            Plan::Targets(t) => t
                .iter()
                .map(|t| format!("{}{}", t.host, if t.direct { "!" } else { "" }))
                .collect::<Vec<_>>()
                .join(" "),
            p => format!("{p:?}"),
        }
    }

    #[test]
    fn both_kinds_share_priorities_and_weights() {
        let direct = [rec(5, 1, "a"), rec(20, 1, "d")];
        let starttls = [rec(10, 1, "b"), rec(0, 1, "z")];
        assert_eq!(order(&direct, &starttls, |_| 0), "z a! b d!");
        // Ten sam priorytet: los 0..=suma wag wskazuje rekord z obu rodzajów naraz.
        let (direct, starttls) = ([rec(1, 30, "a")], [rec(1, 70, "b"), rec(1, 0, "c")]);
        assert_eq!(order(&direct, &starttls, |_| 0), "c a! b");
        assert_eq!(order(&direct, &starttls, |_| 30), "a! b c");
        assert_eq!(order(&direct, &starttls, |max| max), "b a! c");
        let mut seen = Vec::new();
        order(&direct, &starttls, |max| {
            seen.push(max);
            0
        });
        assert_eq!(seen, [100, 100, 70]);
    }

    #[test]
    fn missing_records_and_service_switched_off() {
        let (none, off) = ([], [rec(0, 0, "")]);
        assert_eq!(plan(&none, &none, |_| 0), Plan::Domain);
        assert_eq!(order(&none, &[rec(0, 0, "b")], |_| 0), "b");
        assert_eq!(order(&[rec(0, 0, "a")], &none, |_| 0), "a!");
        // „.” przy jednym rodzaju – zostaje drugi; przy obu (albo jedynym) – bez łączenia z domeną.
        assert_eq!(order(&off, &[rec(0, 0, "b")], |_| 0), "b");
        assert_eq!(order(&[rec(0, 0, "a")], &off, |_| 0), "a!");
        assert_eq!(plan(&off, &none, |_| 0), Plan::Off);
        assert_eq!(plan(&off, &off, |_| 0), Plan::Off);
    }

    #[test]
    fn list_is_bounded_and_without_repeats() {
        let many: Vec<Record> = (0..40)
            .map(|i| rec(i, u16::MAX, &format!("h{i}")))
            .collect();
        let Plan::Targets(t) = plan(&many, &many, |max| max) else {
            panic!()
        };
        assert_eq!(t.len(), MAX_TARGETS);
        assert_eq!(order(&[], &[rec(0, 1, "a"), rec(0, 1, "a")], |_| 0), "a");
        assert!((0..100).all(|_| random(3) <= 3) && random(0) == 0);
    }
}
