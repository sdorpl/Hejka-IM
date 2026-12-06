# Plan Hejka IM

Hejka IM to komunikator pisany od zera według AQQ 3.0.2.82, z zachowaniem odwzorowanym 1:1. Źródłem wiedzy jest
AQQ-RS (`../AQQ-RS/`): jego `docs/ANALIZA-AQQ.md` (zachowanie okien), `docs/PLAN.md` (inwentaryzacja 85 formularzy
3.0, kolejność, pułapki) i `target/analysis/` (DFM, `.lng`, REA). Wzorem wyglądu jest kompozycja Standard „2.6-modern”
z AQQ-RS. Etapy idą w kolejności sprawdzonej w AQQ-RS. Kryterium pierwszego wydania: XMPP nie gorszy niż w AQQ-RS
(etapy 1–5).

Oznaczenia: ✅ jest, ◐ częściowo, ☐ do zrobienia, ✖ pomijamy (powód w nawiasie).

## Decyzje (2026-12-06, pierwsza sesja)

- Pisane od zera. AQQ-RS służy za wzór i źródło wiedzy, nie za bazę kodu.
- Nazwa wszędzie: Hejka IM. Skrzynki `hejka-*`, binarka `hejka-im`, katalog danych `hejka-im`.
- Licencja GPL-3.0. Repo lokalne, bez `origin`.
- Stos: Rust + Tauri 2 (UI w HTML/CSS/JS), XMPP na `tokio-xmpp` + `xmpp-parsers` (MPL-2.0, zgodne z GPL-3.0).
  Tauri wybrano, bo skórki w HTML/CSS są najprostsze dla społeczności, a jeden kod działa na Linuksie, Windows
  i Androidzie.
- Wzorzec zachowania: AQQ 3.0.2.82. Wygląd: Standard „2.6-modern” z AQQ-RS.
- Zgodność z kompozycjami i skórkami AQQ nie jest wymagana, Hejka IM ma własny format skórek. Format wtyczek DLL
  AQQ też nie jest wymagany, wtyczki mają działać na każdej platformie.
- Gadu-Gadu dopiero po osiągnięciu zgodności XMPP (etap 9).
- Materiały analizy czytamy w miejscu, z `../AQQ-RS/target/analysis/`.

## Otwarte decyzje (użytkownika)

- ☐ Model wtyczek, rozstrzygany przed etapem 8. Kandydaci: WASM w piaskownicy (wszędzie, także Android), wtyczki
  JS w WebView, natywne `.so`/`.dll` z C ABI (bez Androida).
- ✅ Zależności etapu 0 zatwierdzone 2026-12-06 („zacznij etap 0”, zestaw jak w AQQ-RS): `tauri` 2, `tauri-build`,
  `serde`, `serde_json`, `tokio`, `tokio-xmpp` 6, `xmpp-parsers`, `tokio-rustls`/`rustls-native-certs`/`ring`,
  `sasl`, `base64`, `futures`, `chrono`, `tauri-plugin-notification`. Używane dziś: `tauri`, `serde`, `serde_json`.
- ☐ Grafiki interfejsu: Standard „2.6-modern” zawiera grafiki AQQ, których nie wolno rozpowszechniać. Przed
  pierwszym wydaniem trzeba je zastąpić własnymi albo wolnymi (np. zestaw ikon na zgodnej licencji).
- ☐ Gadu-Gadu: wersja protokołu (GG 11 / nowy protokół) i źródła opisu, decyzja przed etapem 9.

## Etap 0 – fundament ◐

- ✅ Workspace Cargo: `app` (`hejka-app`, Tauri 2, program `hejka-im`), `crates/hejka-core`, `crates/hejka-xmpp`.
  `hejka-theme` powstanie razem z pierwszym kodem, który go potrzebuje (etap 5).
- ✅ Katalog danych (`HEJKA_DATA_DIR` do testów), zapis atomowy (plik tymczasowy, `fsync`, `rename`, `fsync`
  katalogu). Uszkodzony albo za duży plik jest odkładany jako `*.uszkodzony-N` i zostają wartości domyślne. Plik
  nieodczytany z powodu błędu systemu plików jest chroniony przed zapisem.
- ✅ Model wielu kont (`accounts.json`, limit 32, stały identyfikator, walidacja JID, zasobu, hosta i portu) oraz
  hasła osobno (`secrets.json`, `0600`, `Debug` maskuje).
- ✅ Ustawienia (`settings.json`) z poprawianiem wartości z pliku. Rozmiar i położenie okna listy są zapamiętywane
  przy zamykaniu.
- ✅ Most UI ↔ rdzeń: komendy Tauri (`app_info`, `settings_get`/`settings_update`,
  `accounts_list`/`account_add`/`account_remove`, `notices_take`), nieznane pola odrzucane, logika w `state.rs`
  z testami. UI tylko przez `textContent`, CSP bez skryptów inline.
- ✅ Okno listy (wygląd według Standard „2.6-modern”, własne grafiki i ikona `app/icons/src/make_icon.py`): menu
  Program/Kontakty/Pomoc, karta „Ja”, pusta lista z „Dodaj konto”, okno nowego konta, „O programie”, pasek stanu,
  komunikaty o uszkodzonych plikach.
- ✅ `tools/screenshots.sh` + `tools/xtest.py`: test okna na Xvfb (dodanie konta, hasło tylko w `secrets.json`).
- ✅ `hejka-xmpp`: połączenie jednego konta jako zadanie tokio (polecenia → zdarzenia). Łączenie jest własne
  (`connect.rs`), bo domyślne w `tokio-xmpp` 6 ponawia bez końca i nie podaje przyczyny. Własne zgłasza
  „łączę” i „ponawiam za N s (powód)” z czekaniem 1 s … 60 s i limitem 30 s na próbę, a po odrzuceniu hasła
  kończy bez ponawiania. STARTTLS, Direct TLS albo bez szyfrowania (tylko serwer lokalny). Lista kontaktów,
  zmiany listy (tylko od własnego serwera), obecność z opisem, wiadomości, ping. Dane z sieci są oczyszczane
  (`hejka-core::contact`: limity długości, znaki sterujące, najwyżej 10 000 kontaktów, 64 KiB treści).
  Autoryzacje, własne zasoby, czaty grupowe – etap 1 i dalej.
- ✅ Serwer testowy (`hejka-xmpp` z cechą `testserver`, program `hejka-xmpp-testserver`): SASL PLAIN, wiązanie
  zasobu, lista, obecność, wiadomości, `inject` do testów granicy danych. Testy integracyjne
  `crates/hejka-xmpp/tests/session.rs`.
- ☐ Połączenie w aplikacji (komendy, stan konta w oknie) – na początku etapu 1.
- ☐ `tools/build-linux.sh` (bramka, wydanie, pakiety, test okna) i budowa na Androida.

## Etap 1 – rdzeń: lista kontaktów, rozmowa, stany ☐

`frmMain` (lista kontaktów, menu Program/Kontakty/Pomoc, menu kontaktu i grupy, stany), `frmSend` (zakładki, pasek
narzędzi, stany pisania), `frmSetState`, `frmAdd`, `frmAuth`, `frmSort`, `frmSeekOnList`, `frmGroupMessage`,
`frmAbout`, `frmSettings`: pulpit, Ogólne, Rozmowa, Konta, Wygląd.

## Etap 2 – archiwum, czaty MUC, wizytówka, prywatność, konsola ☐

`frmArch`, `frmChatJoin`, `frmChatCreate`, `frmChatConfig`, `frmVCard`, `frmPrivacy`, `frmBlocked`, `frmConsole`
(z maskowaniem haseł). Czas w archiwum od początku lokalny (w AQQ-RS lista była w UTC, a podgląd w czasie lokalnym).

## Etap 3 – konto, nowa rozmowa, powiadomienia ☐

`frmNewConv`, `frmAdvAccount` (zasób, priorytet, serwer, port, SRV), zmiana hasła (XEP-0077), `frmSSLCert`,
zapamiętane opisy, zasobnik i dymki (`frmTray`, `frmInfoAlert`, `frmShortInfo`, `frmTooltip`), `frmFindDialog`,
ustawienia: Proxy, Bezpieczeństwo, Skróty klawiaturowe.

## Etap 4 – usługi XMPP ☐

`frmSearch` (XEP-0055), `frmServiceDisco` (XEP-0030), `frmChatEditor`, widok „Czaty”, `frmTransport`
(XEP-0077/0100), wersja programu (XEP-0092), ostatnia aktywność (XEP-0012), autoryzacje, wiadomość do zasobu,
„Daj mi znać”, VIP, zawsze widoczny, scalanie grup, `frmFindAction`.

## Etap 5 – wygląd, emotikony, dźwięki, automatyka ☐

- ☐ Własny format skórek (HTML/CSS + opis), udokumentowany dla autorów i z walidacją przy wczytywaniu. Domyślna
  skórka według Standard „2.6-modern”.
- ☐ Emotikony, dźwięki, automatyczny stan „zaraz wracam” / „niedostępny”, ukrywanie niedostępnych.

## Etap 6 – pliki i obrazki ☐

`frmTransfers`, `frmTransferAuth`, `frmDeliveryType` (HTTP File Upload XEP-0363, Jingle/SI), `frmPos`, awatary
(`frmAvatar`, `frmProfileAvatar`, vCard/PEP).

## Etap 7 – wiele kont, import/eksport, odnośniki ☐

Wiele kont naraz (od etapu 0 model ma zakładać wiele kont, żeby nie migrować jak w AQQ-RS), `frmImpExp`,
`frmProgress`, `frmTaskManager`, powiązania `xmpp:`.

## Etap 8 – wtyczki i paczki dodatków ☐

Model wtyczek według otwartej decyzji. Paczki dodatków (skórki, emotikony, wtyczki) z walidacją: limity rozmiaru
i liczby plików, ścieżki bez wyjścia poza katalog. Okna: menedżer wtyczek, `frmInstallAddon`, `frmFix`. SDK dla
społeczności z przykładową wtyczką.

## Etap 9 – Gadu-Gadu ☐

Drugi protokół w rdzeniu (konto GG, lista, stany, wiadomości), według decyzji o wersji protokołu.

## Etap 10 – multimedia (opcjonalnie) ☐

Rozmowy głosowe i wideo (Jingle), Centrum Powiadomień (RSS/IMAP).

## Android ☐

Od etapu 0 jeden kod: różnice okien w `app/src/platform.rs`, widoki w jednym WebView, usługa pierwszoplanowa dla
połączenia w tle, powiadomienia. Wnioski z AQQ-RS w `../AQQ-RS/docs/PLAN.md` § Android i
`../AQQ-RS/packaging/android/README.md`.

## Pomijane ✖

Jak w AQQ-RS (§ „Pomijane”): martwe serwery AQQ (konto administracyjne, staż, migracja z aqq.eu, aktualizacje,
katalog dodatków, pomoc, SMS), zewnętrzne serwisy (Dropbox, portale, YouTube), okna Windows/VCL bez odpowiednika.
