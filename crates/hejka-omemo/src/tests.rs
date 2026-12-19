use super::*;

/// Dwa urządzenia: Ala zakłada sesję z pakietu Bartka, wymiana w obie strony.
#[test]
fn two_devices_talk_both_ways() {
    let mut ala = Omemo::generate();
    let mut bartek = Omemo::generate();
    let b = bartek.bundle();
    assert_eq!(b.pre_keys.len(), PREKEYS);
    assert_eq!(b.identity_key.len(), 33);
    ala.start_session("bartek@x", bartek.device_id(), &b)
        .unwrap();
    assert!(ala.has_session("bartek@x", bartek.device_id()));

    let e = ala
        .encrypt(
            &[("bartek@x".into(), bartek.device_id())],
            Some("cześć 👋".as_bytes()),
        )
        .unwrap();
    assert_eq!(e.iv.len(), 12);
    assert!(e.keys[0].prekey);
    // Wersja wiadomości 3 (X3DH, bez Kyber) w górnych bitach pierwszego bajtu – tylko je sprawdzają
    // Conversations (Java), Dino (libsignal-protocol-c) i Gajim (omemo-dr); 4 by odrzuciły.
    assert_eq!(e.keys[0].data[0] >> 4, 3);
    let d = bartek.decrypt("ala@x", &e).unwrap();
    assert_eq!(d.plaintext.as_deref(), Some("cześć 👋".as_bytes()));
    assert!(d.trusted);
    assert!(d.bundle_changed, "zużyty klucz wstępny zastąpiony");
    assert_eq!(bartek.bundle().pre_keys.len(), PREKEYS);
    assert_eq!(d.fingerprint, ala.fingerprint());

    // Odpowiedź – już zwykła wiadomość Signal, i druga strona też przestaje wysyłać wstępne.
    let r = bartek
        .encrypt(&[("ala@x".into(), ala.device_id())], Some(b"hej"))
        .unwrap();
    assert!(!r.keys[0].prekey);
    assert_eq!(r.keys[0].data[0] >> 4, 3);
    let d = ala.decrypt("bartek@x", &r).unwrap();
    assert_eq!(d.plaintext.as_deref(), Some(&b"hej"[..]));
    assert!(!d.bundle_changed);
    let e2 = ala
        .encrypt(&[("bartek@x".into(), bartek.device_id())], Some(b"druga"))
        .unwrap();
    assert!(!e2.keys[0].prekey);
    assert_eq!(
        bartek.decrypt("ala@x", &e2).unwrap().plaintext.as_deref(),
        Some(&b"druga"[..])
    );
}

#[test]
fn state_survives_save_and_load() {
    let mut ala = Omemo::generate();
    let mut bartek = Omemo::generate();
    ala.start_session("bartek@x", bartek.device_id(), &bartek.bundle())
        .unwrap();
    let e = ala
        .encrypt(&[("bartek@x".into(), bartek.device_id())], Some(b"1"))
        .unwrap();
    bartek.decrypt("ala@x", &e).unwrap();

    let mut ala = Omemo::load(&ala.save()).unwrap();
    let mut bartek = Omemo::load(&bartek.save()).unwrap();
    let e = ala
        .encrypt(&[("bartek@x".into(), bartek.device_id())], Some(b"2"))
        .unwrap();
    assert_eq!(
        bartek.decrypt("ala@x", &e).unwrap().plaintext.as_deref(),
        Some(&b"2"[..])
    );
    assert!(Omemo::load(b"{}").is_err());
    assert!(Omemo::load(b"nie json").is_err());
}

#[test]
fn key_transport_and_wrong_recipient() {
    let mut ala = Omemo::generate();
    let mut bartek = Omemo::generate();
    let mut cezary = Omemo::generate();
    ala.start_session("bartek@x", bartek.device_id(), &bartek.bundle())
        .unwrap();
    let e = ala
        .encrypt(&[("bartek@x".into(), bartek.device_id())], None)
        .unwrap();
    assert!(e.payload.is_none());
    assert_eq!(bartek.decrypt("ala@x", &e).unwrap().plaintext, None);
    assert_eq!(cezary.decrypt("ala@x", &e), Err(Error::NotForUs));
    // Ta sama wiadomość drugi raz (archiwum serwera) – rozpoznana jako duplikat.
    assert_eq!(bartek.decrypt("ala@x", &e), Err(Error::Duplicate));
    // Bez sesji z nikim – błąd zamiast pustej wiadomości.
    assert!(cezary.encrypt(&[("ala@x".into(), 7)], Some(b"x")).is_err());
}

#[test]
fn tampered_payload_is_rejected() {
    let mut ala = Omemo::generate();
    let mut bartek = Omemo::generate();
    ala.start_session("bartek@x", bartek.device_id(), &bartek.bundle())
        .unwrap();
    let mut e = ala
        .encrypt(&[("bartek@x".into(), bartek.device_id())], Some(b"tajne"))
        .unwrap();
    e.payload.as_mut().unwrap()[0] ^= 1;
    assert!(bartek.decrypt("ala@x", &e).is_err());
}

#[test]
fn legacy_layout_16_byte_iv_and_key() {
    use aes_gcm::aead::Aead;
    let key = [7u8; 16];
    let iv = [9u8; 16];
    let ct = Aes128Gcm16::new_from_slice(&key)
        .unwrap()
        .encrypt(aes_gcm::Nonce::<U16>::from_slice(&iv), &b"stary"[..])
        .unwrap();
    // Klucz 16 B, znacznik w treści.
    assert_eq!(open_payload(&key, &iv, &ct).unwrap(), b"stary");
    // Klucz 32 B (klucz + znacznik), treść bez znacznika.
    let (body, tag) = ct.split_at(ct.len() - 16);
    let mut m = key.to_vec();
    m.extend_from_slice(tag);
    assert_eq!(open_payload(&m, &iv, body).unwrap(), b"stary");
    assert!(open_payload(&[1; 20], &iv, body).is_err());
    assert!(open_payload(&m, &[0; 8], body).is_err());
}

#[test]
fn btbv_trust_rules() {
    let mut ala = Omemo::generate();
    let b1 = Omemo::generate();
    let b2 = Omemo::generate();
    ala.start_session("b@x", b1.device_id(), &b1.bundle())
        .unwrap();
    ala.start_session("b@x", b2.device_id(), &b2.bundle())
        .unwrap();
    assert!(ala.trusted("b@x", b1.device_id()) && ala.trusted("b@x", b2.device_id()));
    assert!(ala.set_trust("b@x", b1.device_id(), Trust::Verified));
    // Jest sprawdzone urządzenie – niesprawdzone przestaje być zaufane.
    assert!(!ala.trusted("b@x", b2.device_id()));
    assert!(ala.set_trust("b@x", b2.device_id(), Trust::Untrusted));
    let list = ala.devices("b@x");
    assert_eq!(list.len(), 2);
    assert!(
        list.iter()
            .any(|d| d.device == b1.device_id() && d.trusted && d.session)
    );
    assert!(!ala.set_trust("b@x", 1, Trust::Verified));
    assert_eq!(fingerprint(&[5, 0xab, 0xcd]), "abcd");
}
