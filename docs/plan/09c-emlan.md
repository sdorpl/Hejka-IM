# Etap 9c – EmLan, czat w sieci lokalnej (dodatek, ponad AQQ) ◐

Spis etapów: [PLAN.md](../PLAN.md)

Zlecenie użytkownika 2026-12-14 („odczytaj proto-rs/emlan i napisz implementację dla Hejka IM”). AQQ 3.0 nie ma
sieci lokalnej – odstępstwo od zasady 1:1 z powodu prośby użytkownika. Wzór protokołu – EmLanProto z Mirandy NG
(rdzeń sans-I/O z `../proto-rs/crates/emlan`, przeniesiony do dodatku, bo proto-rs nie ma obszaru roboczego).
Dodatek „Sieć EmLan” – **osobne repozytorium `Hejka-EmLan`** (`emlan.wasm`, paczka z jego `tools/build.sh`, tu –
`tools/build-emlan.sh`). Opis – `docs/ANALIZA.md` § „Sieć EmLan”.

- ✅ Program: sieć lokalna w API 3 wtyczek protokołowych (`protocol.lan` – porty; `udp-bind`, `udp-send`,
  `tcp-listen`, zdarzenia `udp-data`, `socket-accepted`, `lan-error`; `socket-open` bez TLS do adresu IPv4 sieci
  lokalnej); tylko adresy prywatne, łącza lokalnego i pętli zwrotnej; instalator pokazuje porty. Testy
  `hejka-wasm` (`lan_*`) na prawdziwych gniazdach.
- ✅ Dodatek: wykrywanie komputerów (rozgłoszenia UDP, limit 22 s), lista kontaktów w danych dodatku
  (adres IPv4 jako identyfikator, wykryte dodawane same – ustawienie), stany z opisami („wiadomość
  nieobecności” EmLan), wiadomości z potwierdzeniem doręczenia, wyszukiwanie komputerów; testy klienta
  w symulowanej sieci i w wykonawcy programu z prawdziwym UDP (`tests/host.rs`).
- ✅ Pliki w obie strony (dodatek 1.1.0): każdy plik oferty EmLan to osobny transfer programu z pytaniem,
  wznawianie u odbiorcy; polecenia w menu Program → EmLan (komputery w sieci, odświeżenie, rozmowa z adresem
  IP) i w menu kontaktu (pobranie opisu); własne ikony stanów sieci i poleceń.
- ✅ Dodatek 1.3.0 (2026-12-22): „Komputery w sieci” jako widok od programu 0.9.20 – tabela odświeża się sama,
  menu wiersza (rozmowa, opis, dodanie do kontaktów); starszy program – okno dialogowe.
- ☐ Test okna i z Mirandą NG w prawdziwej sieci lokalnej; Android – odbiór rozgłoszeń przy uśpionym ekranie
  (blokada multicast Wi-Fi).

### Rozbudowa EmLan (zlecenie użytkownika 2026-12-14) ◐ (C ✅; A, B ☐)

EmLanProto nie ma szyfrowania, rozmów ani grup – to **rozszerzenia Hejki**, zgodne wstecz: nowe pola pakietu UDP
(kody od 32; Miranda pomija nieznane pola) i nowe ramki TCP tylko po ogłoszeniu możliwości w pakiecie stanu
(pole `caps`). Z Mirandą działa dalej czysty EmLan; między Hejkami – rozszerzenia. Kolejność: szyfrowanie
(fundament), konferencje, rozmowy. Każdy punkt: rdzeń w `src/proto/` (sans-I/O, testy na pakietach), klient,
test w symulowanej sieci i w wykonawcy programu.

- ☐ **A. Szyfrowanie end-to-end między Hejkami.**
  - Tożsamość: para kluczy X25519 + Ed25519 komputera, trzymana w danych dodatku (WASM nie ma bezpiecznego
    magazynu – decyzja użytkownika: dane wtyczki albo nowa usługa programu „sekret wtyczki” w magazynie haseł).
    Klucz publiczny ogłaszany w pakiecie stanu; pierwsze spotkanie – TOFU, zmiana klucza – ostrzeżenie w oknie
    rozmowy i stan „niezweryfikowany”.
  - Weryfikacja: polecenie „Zweryfikuj komputer…” – okno wtyczki z odciskiem (grupy cyfr) do porównania głosem;
    zweryfikowane – znaczek kontaktu (`contact-badge`, kłódka).
  - Wiadomości: sesja Noise `IK` po TCP (handshake raz na połączenie) albo – dla krótkich wiadomości UDP –
    koperta ChaCha20-Poly1305 z kluczem z X25519 i licznikiem (ochrona przed powtórzeniem); pliki – w tym samym
    kanale Noise. Ustawienie „Wymagaj szyfrowania” (bez niego – jawny tekst tylko do Mirandy, z oznaczeniem).
  - Biblioteki zamiast własnej kryptografii (zasada projektu): `snow` (Noise, Apache-2.0/MIT) albo
    `x25519-dalek` + `chacha20poly1305` + `ed25519-dalek` (RustCrypto/dalek, BSD-3/Apache/MIT) – sprawdzić budowę
    do `wasm32-unknown-unknown` i losowość (`getrandom` przez entropię od programu, jak `hejka-proto/entropy.rs`).
  - Program: wskaźnik szyfrowania w oknie rozmowy dla wtyczek – dziś tylko XMPP/OMEMO; nowe pole akcji `message`
    (`encrypted: true`) i stan rozmowy (API 3, mała zmiana w `hejka-wasm` i oknie rozmowy).
- ☐ **B. Konferencje (`rooms`).**
  - Pokój bez serwera: identyfikator losowy (`pokoj-<16 znaków>@emlan`), lista uczestników (adresy IP) u każdego;
    założyciel zaprasza (`room-invitation` u odbiorcy), zmiany listy rozsyła każdy uczestnik (wersja listy,
    ostatnia wygrywa).
  - Wiadomości: wysyłane każdemu uczestnikowi osobno (unicast UDP z potwierdzeniem, jak 1:1) – w sieci lokalnej
    bez multicastu (rozgłoszenia bywają filtrowane, multicast niepewny w Wi-Fi); po A – szyfrowane osobno dla
    każdego (do ~20 osób wystarczy; większe – klucz grupowy rozsyłany w kanałach 1:1 i zmieniany przy wyjściu).
  - Obecność w pokoju z obecności komputerów (niedostępny > 22 s – wychodzi z listy obecnych, nie z pokoju);
    pokoje zapamiętane w danych dodatku i wznawiane po połączeniu.
  - Program: istniejące API `rooms` (room-joined/participant/message, zaproszenia) – bez zmian.
- ✅ **C. Rozmowy audio/video** (dodatek EmLan 1.2.0, 2026-12-14; API `calls` programu 0.9.4 – `Hejka-EmLan/src/calls.rs`;
  sygnalizacja w polu pakietu EmLan `MCODE_HEJKA_CALL`, jawnie – kanału Noise z A jeszcze nie ma).
  - Sygnalizacja przez EmLan (TCP, po A – w kanale Noise): oferta/odpowiedź SDP i kandydaci ICE, dzwonienie,
    odrzucenie, rozłączenie – odpowiedniki stanów Jingle z etapu 10.
  - Media robi program – ta sama ścieżka co rozmowy XMPP (WebRTC okna rozmowy; Linux – GStreamer `webrtcbin`):
    tylko kandydaci lokalni (host), bez STUN/TURN; DTLS-SRTP szyfruje media niezależnie od A, odcisk DTLS
    przesyłany w kanale Noise wiąże rozmowę z tożsamością komputera.
  - **Nowe API wtyczek** (warunek): `call-*` – wtyczka przekazuje sygnalizację, program prowadzi okno rozmowy,
    urządzenia i media (`protocol.features`: `calls`); wspólne z przyszłymi sieciami wtyczek (np. GG, Discord).
    Projekt API przed kodem dodatku; okno rozmowy audio/wideo – to samo co dla XMPP.
  - Rozmowy grupowe (po B) – na później: siatka połączeń do ~4 osób, większe wymagałyby miksera w jednym z komputerów.
