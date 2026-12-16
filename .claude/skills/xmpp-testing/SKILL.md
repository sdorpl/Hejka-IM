---
name: xmpp-testing
description: Testowanie protokołu XMPP w crates/hejka-xmpp/ na lokalnym testserver oraz skryptami tools/xmpp-peer.py i tools/relay-peer.py. Używaj przy zmianach w XMPP.
---

# Testy XMPP (`hejka-xmpp`)

- **Nigdy nie używaj prawdziwych kont użytkownika** – testuj wyłącznie na osobnym katalogu danych i lokalnym `testserver`.
- **Wąskie testy w trakcie pracy:**
  ```bash
  cargo test -p hejka-xmpp <nazwa_testu>
  ```
- **Testy peer / relay:**
  - `tools/xmpp-peer.py` – lokalny peer XMPP do testów komunikacji.
  - `tools/relay-peer.py` – testy przez relay.
- **Sekrety:** hasła nie mogą trafiać do logów ani konsoli XML (zawsze maskuj).
- **Nowa strofa / wejście:** walidacja na granicy danych + test jednostkowy w tym samym commicie.
