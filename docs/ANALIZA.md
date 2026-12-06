# Analiza – ustalenia własne Hejka IM

Zachowanie okien i funkcji wzoru opisuje `docs/ANALIZA-AQQ.md` w AQQ-RS. Tu – tylko różnice, uzupełnienia i
decyzje własne, okno po oknie. Stan funkcji – `docs/PLAN.md`.

## Lista kontaktów (wzór: okno główne `frmMain`)

- **Stan łączny.** Ikona stanu w karcie „Ja” pokazuje wybrany stan, gdy choć jedno konto jest połączone; gdy żadne
  nie jest połączone, a któreś się łączy – miga „Łączenie…”, inaczej „Rozłączony”. Menu stanów obejmuje wszystkie konta (jak makro
  stanów wzoru). Wybór stanu przy rozłączonym koncie je łączy; „Rozłączony” i „Wyloguj” rozłączają wszystkie.
- **Pasek stanu** – ikona stanu każdego konta (jak we wzorze); kliknięcie daje menu konta (Połącz, Rozłącz,
  Ustawienia konta). Podpowiedź pokazuje stan połączenia z przyczyną („Ponowna próba za N s (powód)”).
- **Opis** wpisuje się klikiem w wiersz pod nazwą w karcie „Ja” albo „Zmień opis…” w menu stanów.
- **Prośby o autoryzację** – zamiast osobnego okna (`frmAuth`) pasek nad listą z „Autoryzuj”/„Odrzuć”; prośby
  nie giną, gdy użytkownik ich nie zauważy, i nie zasłaniają rozmowy. „Autoryzuj” dodaje też kontakt do listy
  (gdy go tam nie ma).
- **„Spoza listy”** – nadawca spoza listy trafia do tej grupy na koncie, na które napisał; „Usuń” zdejmuje go
  tylko lokalnie, „Dodaj do listy kontaktów…” otwiera okno dodawania z wpisanym identyfikatorem.
- **Grupy puste** (dodane bez kontaktów) i kolejność grup są w `settings.json` – serwer XMPP nie przechowuje
  pustych grup. Zmiana nazwy grupy wysyła na serwer zmianę każdego jej kontaktu.
- **Szukajka** – pole na dole listy; otwiera ją Ctrl+F albo zwykłe pisanie na liście. Klawisze jak we wzorze
  (↑/↓, Enter, Esc, Backspace przy jednym znaku, F2, Delete na końcu tekstu).
- **Sortowanie** – klucze: stan i nazwa (sieć – gdy będzie druga sieć, etap 9); kolejność grup z „Dodaj” (z grup
  istniejących) i „Usuń”.

## Okno rozmów (wzór: okno rozmowy `frmSend`)

- Jedno okno z zakładkami, domyślnie 460×336. Nowa wiadomość otwiera okno, a gdy opcja „Nowa wiadomość pokazuje
  okno rozmowy na wierzchu” jest włączona – także je aktywuje.
- Stan pisania wysyłamy: „pisze” przy pierwszym znaku, „przestał pisać” po 5 s bez zmian albo po skasowaniu
  tekstu, „aktywny” razem z wiadomością, „zamknął rozmowę” przy zamknięciu zakładki lub okna.
- Rozmowa przechowuje w pamięci ostatnie 500 wierszy, otwartych rozmów jest najwyżej 64 (ponad limit zamykana
  jest najstarsza bez nieprzeczytanych). Archiwum – etap 2.
- Pasek narzędzi na razie: Gumka (czyści okno). Pozostałe przyciski wzoru przychodzą z funkcjami (etapy 2–6).

## Ustawienia (wzór: `frmSettings`)

- Opcje stron czekają na OK/Zastosuj; zmiany kont zapisują się od razu (osobne okna edycji, jak we wzorze).
- Edycja połączonego konta je rozłącza – nowe dane obowiązują od następnego połączenia.
- Szyfrowanie: STARTTLS (domyślnie), TLS bezpośrednio (XEP-0368) albo bez szyfrowania – to ostatnie tylko
  z serwerem na tym komputerze (`localhost`, adres pętli zwrotnej); dla innych serwerów zapis jest odrzucany.

## Archiwum (wzór: `frmArch`)

- Pliki: `archive/<numer konta>/<rozmówca>.jsonl` (wiersz = wiadomość: czas UTC, kierunek, rodzaj, nadawca,
  treść) i `peers.json` (nazwa pliku → identyfikator). Własny, czytelny format zamiast bazy wzoru.
- Dni i godziny w czasie lokalnym (lista dni i podgląd tak samo).
- Wyszukiwarka szuka w całym archiwum (treść i nadawca), najwyżej 1000 wyników od najnowszych; F2/F3 i Enter
  przechodzą między wynikami. „Usuń” usuwa wybrany dzień, a przy jednym dniu – całą rozmowę.
- Rozmowa otwarta po raz pierwszy w sesji pokazuje ostatnie wiadomości z archiwum przygaszone (opcja w Rozmowie).

## Konsola XML (wzór: `frmConsole`)

- Pokazuje strofy po przetworzeniu przez parser (taki sam XML, bez nieistotnych odstępów), nie surowe bajty
  strumienia; nagłówki strumienia i negocjacja (TLS, SASL) nie są widoczne – hasło logowania nie może do niej trafić.
- Strofy idą do okna tylko, gdy konsola jest otwarta (przy zamkniętej – bez kosztu). Hasła w `<password>`
  zastąpione gwiazdkami.
- Wysyłanie: wybór konta, Ctrl+Enter albo „Wyślij”; strofa bez `xmlns` dostaje `jabber:client`. Błędna strofa –
  komunikat, połączenie trwa.

## Wizytówka (wzór: `frmVCard`)

- Zakładki: Ogólne (pseudonim, pełne imię i nazwisko, imię, drugie imię, nazwisko, telefon komórkowy, Jabber ID,
  strona WWW, zawód, data urodzenia, adresy e-mail – jeden w wierszu), Dom i praca, Opis. Zakładki Ustawienia,
  Metakontakty i Notatka wzoru dotyczą funkcji z dalszych etapów (awatar – etap 6, prywatność – w tym etapie,
  metakontakty – etap 7) i przyjdą z nimi.
- Wizytówka kontaktu – tylko do odczytu („Zamknij”); własna – „OK” zapisuje na serwerze i zamyka okno po
  potwierdzeniu. Przy kilku kontach wybór konta własnej wizytówki w nagłówku okna.
- Brak wizytówki na serwerze (błąd „item-not-found”) – puste pola bez komunikatu.

## Lista zablokowanych (wzór: `frmBlocked`)

- Zamiast list prywatności wzoru (XEP-0016, wycofywane z serwerów) blokowanie robi lista zablokowanych
  XEP-0191. Można zablokować konto (`nazwa@serwer`) albo cały serwer (sama domena).
- Zmiany w oknie są zbierane i wysyłane dopiero po „OK” (jak we wzorze); „Anuluj” i Esc je porzucają.

## Pokoje rozmów (wzór: `frmChatJoin`, `frmChatCreate`, `frmChatConfig`)

- Pokój jest zakładką wspólnego okna rozmów (we wzorze opcja „w odrębnym oknie” – u nas jeszcze nie). Tytuł
  okna „Pokój <adres>”, nad wiadomościami temat, z prawej uczestnicy (moderatorzy, uczestnicy, goście; własny
  pseudonim wyróżniony). Nadawca wiersza to pseudonim; dwuklik w uczestnika – wiadomość prywatna
  (`pokój/pseudonim`).
- Adres pokoju sprowadzamy do małych liter (pokój odsyła go po nodeprep), żeby zakładka pasowała do zdarzeń.
  Identyfikator nowego pokoju do 64 znaków, hasło do 256.
- Nowy pokój: gdy „Pokaż ustawienia…” jest włączone, po wejściu (kod 201) otwiera się „Konfiguracja pokoju”;
  gdy wyłączone – program od razu zatwierdza domyślną konfigurację, żeby pokój nie został zablokowany.
- „Konfiguracja pokoju”: „OK” wysyła wprowadzone zmiany powiązań i formularz, a okno zamyka się po
  potwierdzeniu serwera; „Anuluj” i Esc zamykają okno bez wysyłania zmian. „Zniszcz pokój” pyta
  o potwierdzenie i opcjonalny powód.
- Wyjście z pokoju, wyrzucenie, ban, zniszczenie pokoju i rozłączenie zostawiają zakładkę z komunikatem
  („Nie jesteś w tym pokoju”); „Pokój → Dołącz ponownie” wchodzi znowu z tym samym pseudonimem.

## Dodatki, skórki, emotikony, dźwięki (wzór: `frmInstallAddon`, `tsEmots`, `frmGraphic`, `tsSounds`, `tsAuto`)

- Paczka `.hjk` zastępuje `.aqq`, ale ma własny format (`addon.json`, `docs/DODATKI.md`), zgodności z paczkami
  AQQ nie ma (decyzja 2026-12-06). Instalator pokazuje rodzaj, nazwę, wersję, autora, licencję, identyfikator,
  plik, liczbę plików i rozmiar, opis oraz wersję, którą zastąpi; „Włącz po instalacji” domyślnie zaznaczone.
  Enter instaluje, Esc anuluje; zamknięcie okna porzuca paczkę. Gdy zapis się nie uda, paczka zostaje
  w instalatorze.
- Okno instalatora otwierane z wiersza poleceń powstaje dopiero po starcie pętli zdarzeń – utworzone w trakcie
  `setup` zostawało puste (WebKitGTK).
- Skórka działa we wszystkich oknach naraz (zdarzenie `skin-changed`). Zmienne nakładane na `:root`, arkusz –
  jako arkusz konstruowany, bo CSP okien (`style-src 'self'`) nie pozwala na `<style>`; obrazki tylko `data:`.
- Emotki: wyzwalacze ze wszystkich włączonych zestawów, przy powtórce wygrywa zestaw wyżej; dopasowanie od
  najdłuższego wyzwalacza wewnątrz słów, słowa wyglądające na adres (`http(s)://`, `www.`, `xmpp:`) bez zmian;
  „Restrykcyjnie” – emotka tylko między odstępami albo znakami interpunkcji. Okno wyboru (wzór 362×208) jest
  warstwą o wysokości 208 px nad polem wpisywania, na całą szerokość okna; zamyka je wybór, Esc, kliknięcie poza
  nią i ponowne „Emotki”.
- Dźwięki gra okno listy (zawsze otwarte). Domyślnie wyciszone „Wysłana wiadomość” i „Wysłana wiadomość
  w pokoju”. Dla pokoju „przychodząca” to wiadomość innego uczestnika, „wysłana” – odtwarzana przy wysłaniu
  (kopia od pokoju nie gra drugi raz).
- Automatyka sprawdza bezczynność co 10 s; okna zgłaszają aktywność najwyżej co 5 s. Zmiana dotyczy wszystkich
  kont naraz (jak menu stanów) i tylko, gdy któreś konto jest połączone.
