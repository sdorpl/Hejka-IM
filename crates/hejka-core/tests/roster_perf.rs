//! Pomiar listy kontaktów i kopii ustawień (wynik na wyjściu, bez progów):
//! `cargo test --release -p hejka-core --test roster_perf -- --ignored --nocapture`.

use std::hint::black_box;
use std::time::Instant;

use hejka_core::account::AccountId;
use hejka_core::contact::{Availability, Contact, Subscription};
use hejka_core::roster::{RosterModel, SortKey, ViewOptions};
use hejka_core::settings::Settings;

const A: AccountId = AccountId(1);

/// Mediana z `n` przebiegów w milisekundach.
fn ms<R>(name: &str, n: usize, mut f: impl FnMut() -> R) {
    let mut t: Vec<f64> = (0..n)
        .map(|_| {
            let s = Instant::now();
            black_box(f());
            s.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    t.sort_by(f64::total_cmp);
    println!("{name:<44} {:>9.3} ms", t[t.len() / 2]);
}

fn contacts(n: usize) -> Vec<Contact> {
    (0..n)
        .map(|i| {
            Contact::new(
                format!("osoba.{}@example.org", (i * 7919) % n),
                Some(&format!("Łucja Żółw {}", (i * 31) % n)),
                [format!("Grupa {}", i % 12)],
                Subscription::Both,
                false,
            )
        })
        .collect()
}

#[test]
#[ignore = "pomiar, uruchamiany ręcznie"]
fn roster_perf() {
    for n in [1000, 3700, 10_000] {
        println!("kontakty: {n}");
        let list = contacts(n);
        let mut full = RosterModel::default();
        ms("pełna lista, pierwszy raz", 5, || {
            full = RosterModel::default();
            full.replace(A, list.clone());
        });
        ms("pełna lista, ponownie", 5, || {
            full.replace(A, list.clone())
        });
        ms("kontakty dodawane pojedynczo", 3, || {
            let mut r = RosterModel::default();
            for c in &list {
                r.upsert(A, c.clone());
            }
            r
        });
        ms("obecność każdego kontaktu", 5, || {
            for c in &list {
                full.set_presence(A, &c.jid, "dom", Availability::Available, "opis", 0);
            }
        });
        let opts = ViewOptions {
            show_offline: true,
            sort: &[SortKey::Status, SortKey::Name],
            ..ViewOptions::default()
        };
        ms("widok listy", 9, || full.view(&opts));
        ms("widok listy z szukajką", 9, || {
            full.view(&ViewOptions {
                filter: Some("zolw 9"),
                ..opts.clone()
            })
        });
    }
    let mut settings = Settings::default();
    for used in [false, true] {
        if used {
            // Dużo używany program: 100 zwiniętych grup, 300 oznaczonych kontaktów, 30 okien.
            settings.collapsed_groups = (0..100).map(|i| format!("Grupa {i}")).collect();
            settings.marks.vip = (0..300).map(|i| format!("osoba{i}@example.org")).collect();
            for i in 0..30 {
                settings
                    .windows
                    .insert(format!("okno-{i}"), Default::default());
            }
        }
        ms(
            &format!("1000 kopii ustawień (używane: {used})"),
            9,
            || {
                for _ in 0..1000 {
                    black_box(settings.clone());
                }
            },
        );
    }
}
