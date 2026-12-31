# Etap 1 – rdzeń: lista kontaktów, rozmowa, stany ✅

Spis etapów: [PLAN.md](../PLAN.md)

Wzory: okno główne `frmMain`, okno rozmowy `frmSend`, `frmSetState`, `frmAdd`, `frmAuth`, `frmSort`,
`frmSeekOnList`, `frmGroupMessage`, `frmAbout`, `frmSettings`. Zachowanie i odstępstwa – `docs/ANALIZA.md`.

- ✅ Połączenia kont w aplikacji (`app/src/net.rs`): łączenie przy starcie („Łącz przy starcie” i zapamiętane
  hasło), połącz/rozłącz konto z paska stanu, zdarzenia rdzenia → zdarzenia okien. Stan aplikacji (lista wielu
  kont, stany połączeń, rozmowy, prośby o autoryzację) w `app/src/model.rs` z testami, także z prawdziwym
  połączeniem do serwera testowego (`app/tests/model_live.rs`).
- ✅ `hejka-xmpp`: zmiany listy na serwerze (dodaj, nazwa, grupy, usuń), autoryzacje (prośba, zgoda,
  odmowa, cofnięcie, ponowna prośba; własny JID na liście – prośba od samego siebie przyjmowana sama,
  poprawka 2026-12-13), stany pisania (XEP-0085), odpowiedź `service-unavailable` na nieznane zapytania.
- ✅ Lista kontaktów: grupy „Nazwa (dostępni/wszyscy)” zwijane kliknięciem, kontakt w kilku grupach, „Spoza
  listy” dla obcych nadawców, opisy pod nazwą (opcja), sortowanie (stan, nazwa) i kolejność grup, pokazywanie
  niedostępnych, nawigacja klawiaturą (↑/↓, Enter, F2, Delete).
- ✅ Menu: Program (Ustawienia, Dodaj konto, Wyloguj), Kontakty (Dodaj kontakt, Wyślij wiadomość do…, Sortowanie,
  Znajdź na liście Ctrl+F, Pokaż niedostępnych, Dodaj grupę, Zwiń/rozwiń grupy, Odśwież), Pomoc (O programie);
  menu kontaktu (Wiadomość, Dodaj do listy – obcy, Zmień nazwę, Przenieś do / Skopiuj do z „Dodaj grupę”,
  Kopiuj identyfikator/opis/pseudonim, autoryzacja, Usuń – z grupy, gdy kontakt jest w kilku); menu grupy
  (Wyślij wiadomość grupie, Zmień nazwę, Sortowanie, Dodaj grupę, Usuń – „razem z kontaktami”).
- ✅ Stany: menu stanów (Połączony, Wolny | Oddalony, Nieobecny, Nie przeszkadzać | Rozłączony | Zmień opis…)
  dla wszystkich kont naraz; stan każdego konta na pasku stanu.
- ✅ Okna: dodawanie kontaktu, prośby o autoryzację (pasek nad listą), sortowanie, szukajka, wiadomość do grupy,
  zmiana nazwy, zmiana opisu, O programie. Od 2026-12-27 okno „O programie” ma też odnośniki (witryna, GitHub, nowości wersji, zgłoszenia) i licencje.
- ✅ Okno rozmów: jedno okno z zakładkami, Enter wysyła (Shift+Enter – nowy wiersz; opcja – Ctrl+Enter),
  stan pisania rozmówcy na pasku stanu, czas `gg:mm:ss`, nieprzeczytane w zakładce, lista zakładek, Ctrl+Tab,
  Ctrl+W, Gumka, tytuł „nazwa - JID - opis”. Zamknięcie okna zamyka rozmowy (rozmówca dostaje „zamknął”).
- ✅ Ustawienia (791×490): pulpit kategorii, Ogólne (opisy, niedostępni), Rozmowa (Enter, stany pisania,
  okno na wierzchu), Konta (dodaj, edycja – serwer, port, szyfrowanie, priorytet, zasób –, zapamiętane hasło,
  usuń, kolejność); OK / Anuluj / Zastosuj.
- ✅ Test okna `tools/screenshots.sh`: połączenie z serwerem testowym, lista, szukajka, rozmowa, ustawienia.
- ✅ Prawy przycisk na pustym miejscu listy otwierał menu przeglądarki (Wstecz / Dalej / Wczytaj ponownie) –
  zablokowane we wszystkich oknach (2026-12-08, `common.js`; zostaje w polach do pisania i przy zaznaczeniu).
- ✖ „Niewidoczny” w menu stanów – XMPP nie ma stanu niewidocznego bez list prywatności (XEP-0016/0126);
  wraca razem z prywatnością w etapie 2.
- ✅ Strona „Wygląd/Kompozycje” – w etapie 5 jako Skórki, Emotikony, Dźwięki.
- ✅ Zmiana hasła na serwerze (XEP-0077) – zrealizowana w etapie 3.
