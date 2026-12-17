---
name: xmpp-testing
description: Testowanie protokołu XMPP w crates/hejka-xmpp/ na lokalnym hejka-xmpp-testserver oraz skryptami tools/xmpp-peer.py i tools/relay-peer.py. Używaj przy zmianach w XMPP.
---

# Testy XMPP (`hejka-xmpp`)

- **Nigdy nie używaj prawdziwych kont użytkownika** – testuj wyłącznie na osobnym katalogu danych i lokalnym serwerze testowym.
- **Wąskie testy w trakcie pracy:**
  ```bash
  cargo test -p hejka-xmpp <nazwa_testu>
  ```
  W testach Rust: `TestServer` (`crates/hejka-xmpp/src/testserver.rs`), `TestServer::inject` wysyła klientowi dowolny element (testy granicy danych).
- **Serwer testowy jako program** (bez TLS, tylko 127.0.0.1, SASL PLAIN):
  ```bash
  cargo build --release -p hejka-xmpp --features testserver --bin hejka-xmpp-testserver
  target/release/hejka-xmpp-testserver --port 15299 [--domain hejka.test] [--user jan:jan] \
      [--contact jan:ola@hejka.test:Grupa] [--room narada:Tytuł] [--captcha]
  ```
- **Drugi klient:** `python3 -I tools/xmpp-peer.py PORT NAZWA HASŁO DOMENA [--message DO TEKST OPÓŹNIENIE] [--stay S] [--displayed] [--print-stanzas]`.
- **Wtyczka „Przekaźnik”:** `tools/relay-peer.py` (serwer testowy wtyczki z `crates/hejka-net-demo`).
- **Sekrety:** hasła nie mogą trafiać do logów ani konsoli XML (zawsze maskuj).
- **Nowa strofa / wejście:** walidacja na granicy danych + test jednostkowy w tym samym commicie.
