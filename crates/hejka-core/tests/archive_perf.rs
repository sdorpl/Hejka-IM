//! Pomiar archiwum na dużych danych (wynik na wyjściu, bez progów):
//! `cargo test --release -p hejka-core --test archive_perf -- --ignored --nocapture`.
//! Katalog danych: `HEJKA_PERF_DIR` (dysk, nie tmpfs) albo katalog tymczasowy systemu.

use std::fmt::Write as _;
use std::time::Instant;

use hejka_core::account::AccountId;
use hejka_core::archive::{Amend, Archive, Edge, Kind, Message};

const A: AccountId = AccountId(1);

/// Mediana z `n` przebiegów w milisekundach.
fn ms<R>(name: &str, n: usize, mut f: impl FnMut() -> R) {
    let mut t: Vec<f64> = (0..n)
        .map(|_| {
            let s = Instant::now();
            std::hint::black_box(f());
            s.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    t.sort_by(f64::total_cmp);
    println!(
        "{name:<44} {:>9.2} ms  (najdłużej {:.2})",
        t[t.len() / 2],
        t[t.len() - 1]
    );
}

fn message(body: &str, time: i64) -> Message<'_> {
    Message {
        kind: Kind::Chat,
        incoming: true,
        sender: "dom",
        body,
        time,
        sid: "",
        mid: "",
        encrypted: false,
        reply_to: "",
        reply_text: "",
        rooms: &[],
        expires: None,
    }
}

#[test]
#[ignore = "pomiar, uruchamiany ręcznie"]
fn archive_perf() {
    let base = std::env::var_os("HEJKA_PERF_DIR").map_or_else(std::env::temp_dir, Into::into);
    let dir = base.join(format!("hejka-archive-perf-{}", std::process::id()));
    let acc = dir.join("1");
    std::fs::create_dir_all(&acc).unwrap();
    let words =
        "tak nie jutro spotkanie projekt wersja może dzisiaj wieczorem zdjęcie kolejny termin";
    let words: Vec<&str> = words.split(' ').collect();
    // 200 rozmów po 5000 wpisów i jedna po 250 000 (blisko limitu 64 MiB).
    let mut total = 0;
    let mut file = |jid: &str, count: usize| {
        let mut s = String::new();
        for i in 0..count {
            let body: Vec<&str> = (0..12)
                .map(|k| words[(i * 7 + k * k) % words.len()])
                .collect();
            writeln!(
                s,
                "{{\"id\":{},\"time\":{},\"incoming\":{},\"kind\":\"chat\",\"sender\":\"dom\",\"body\":\"{} {i}\",\"sid\":\"s{i}\",\"mid\":\"m{i}\"}}",
                i + 1,
                1_700_000_000 + i as i64 * 300,
                i % 3 != 0,
                body.join(" ")
            )
            .unwrap();
        }
        total += s.len();
        std::fs::write(acc.join(format!("{jid}.jsonl")), s).unwrap();
    };
    for p in 0..200 {
        file(&format!("osoba{p}@x"), 5000);
    }
    file("duza@x", 250_000);
    println!("dane: {} MiB", total >> 20);
    let open = || Archive::new(&dir);

    ms("lista rozmówców, pierwszy raz", 1, || {
        open().peers(A).unwrap()
    });
    ms("lista rozmówców, po ponownym uruchomieniu", 3, || {
        open().peers(A).unwrap()
    });
    let ar = open();
    ms("lista rozmówców, kolejny raz", 3, || ar.peers(A).unwrap());
    for (name, jid) in [("5 tys.", "osoba7@x"), ("250 tys.", "duza@x")] {
        ms(&format!("ostatnie 50 ({name})"), 5, || {
            ar.recent(A, jid, 50).unwrap()
        });
        let r = ar.recent(A, jid, 50).unwrap();
        let edge = Edge {
            time: r[0].time,
            incoming: r[0].incoming,
            sid: r[0].sid.clone(),
            mid: r[0].mid.clone(),
            same_time: 1,
        };
        ms(&format!("starsza strona 50 ({name})"), 5, || {
            ar.page_before(A, jid, Some(&edge), 50).unwrap()
        });
        ms(&format!("ostatnia rozmowa ({name})"), 5, || {
            ar.conversation_before(A, jid, Some(r[0].time), 500)
                .unwrap()
        });
        ms(&format!("dni ({name})"), 3, || {
            ar.days(A, jid, &chrono::Utc).unwrap()
        });
        ms(&format!("jeden dzień ({name})"), 3, || {
            ar.day(A, jid, "2023-11-20", &chrono::Utc).unwrap()
        });
        let (mid, incoming) = (r[40].mid.clone(), r[40].incoming);
        ms(&format!("poprawka ({name})"), 3, || {
            ar.amend(A, jid, incoming, &mid, Amend::Edit("poprawione"))
                .unwrap()
        });
    }
    ms("szukanie w całości, rzadkie", 3, || {
        ar.search(A, "poprawione", None).unwrap()
    });
    ms("szukanie w całości, częste", 3, || {
        ar.search(A, "zdjęcie", None).unwrap()
    });
    let mut t = 1_900_000_000;
    ms("dopisanie wiadomości (z fsync)", 50, || {
        t += 60;
        ar.append(A, "osoba9@x", message("nowa wiadomość", t))
            .unwrap();
        ar.sync().unwrap();
    });
    ms("strona 100 wiadomości z jednym fsync", 5, || {
        for _ in 0..100 {
            t += 60;
            ar.append(A, "osoba9@x", message("nowa wiadomość", t))
                .unwrap();
        }
        ar.sync().unwrap();
    });
    ms("zapis skorowidzów", 1, || ar.save_indexes().unwrap());
    ms("pierwsze dopisanie po uruchomieniu (250 tys.)", 3, || {
        t += 60;
        open()
            .append(A, "duza@x", message("nowa wiadomość", t))
            .unwrap()
    });
    std::fs::remove_dir_all(&dir).unwrap();
}
