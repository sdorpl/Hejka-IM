# Kopia `tokio-xmpp` 6.0.0

Źródło: https://gitlab.com/xmpp-rs/xmpp-rs (skrzynka `tokio-xmpp` 6.0.0 z crates.io), licencja MPL-2.0 –
także dla zmian w tym katalogu (https://mozilla.org/MPL/2.0/).

Zmiany dla szybkiego logowania (XEP-0388, XEP-0386, XEP-0484), których biblioteka nie ma:

- `xmlstream/xmpp.rs`: `XmppStreamElement` rozumie elementy SASL2 i cechy strumienia wysłane bez jego restartu;
- `stanzastream/`: łącznik dostaje prośbę o wznowienie poprzedniej sesji (`sm::Resume`), a w `Connection::established`
  może oddać sesję wznowioną albo związaną już podczas logowania;
- `Cargo.toml`: bez przykładów, zależności z crates.io.

Reszta jak w oryginale. Gdy `tokio-xmpp` dostanie własną obsługę SASL2, wracamy do wydania z crates.io.
Testy oryginału: `cargo test --manifest-path vendor/tokio-xmpp/Cargo.toml --no-default-features --features ring,starttls,insecure-tcp`.
