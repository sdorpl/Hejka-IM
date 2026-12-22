# Etap 11 – nieprzeczytane i ostatnie rozmowy ◐

Spis etapów: [PLAN.md](../PLAN.md)

Plan 2026-12-08. Cel: nieprzeczytane wiadomości nie giną po zamknięciu okna rozmów albo programu, a ostatnie
rozmowy (z kontaktami i w pokojach) da się otworzyć z jednej listy – na komputerze i na Androidzie.

**Stan obecny.** Licznik nieprzeczytanych istnieje tylko w pamięci, przy otwartej zakładce
(`app/src/model.rs`, `Conversation::unread`; zerowany przez `mark_read` przy aktywacji zakładki). Ginie razem
z zakładką, oknem rozmów i programem, a ponad 64 zakładki zamykana jest najstarsza bez nieprzeczytanych. Lista
kontaktów nieprzeczytanych nie pokazuje. Archiwum zna rozmówców od ostatniej rozmowy (`Archive::peers`), ale
czyta przy tym całe pliki – na stałą listę jest za wolne. Na Androidzie usługa w tle pamięta 32 ostatnie
wiadomości tylko na potrzeby powiadomień.

**Wzór w AQQ 3.0** (`.lng`, DFM w `target/analysis/aqq3/`): panel zasobnika „Ostatnio zamknięte zakładki”
(`frmTray`, lista `btn`, dwuklik otwiera rozmowę; w AQQ-RS – 10 pozycji, `tray.rs`), sortowanie „Ostatnie
rozmowy” w trybie Kontakty Centrum akcji (`TfrmFindAction.lng` 0012), „Wczytaj ostatnią rozmowę” w menu podglądu
rozmowy (`frmSend`, `popWeb` → `aLoadLastConv`). Stałej listy nieprzeczytanych ani widoku ostatnich rozmów AQQ
nie ma – „Oznacz jako przeczytaną” (`TfrmMain.lng` 0159) dotyczy Centrum Powiadomień (etap 10). Części B i C są
więc **ponad AQQ** – odstępstwo do opisania w `docs/ANALIZA.md`, z opcją wyłączenia.

### A. Z AQQ 3.0 (zasada 1:1)

- ✅ **Ostatnio zamknięte zakładki:** (2026-12-09: model, menu zasobnika, menu listy zakładek i Kontakty →
  „Ostatnio zamknięte zakładki…”; 2026-12-10: menu kompaktowe ma tę pozycję z listy Kontakty – jedno źródło;
  lista otwiera się przy pozycji menu, nie w rogu okna – zrzut 53a) w modelu do 10 pozycji (konto, JID, rodzaj – rozmowa albo pokój), od
  najnowszej, bez powtórzeń; zamknięcie zakładki dopisuje, otwarcie rozmowy usuwa. Wejścia: menu zasobnika
  „Ostatnio zamknięte zakładki ▸” (zasobnik Hejki to menu systemowe, nie panel `frmTray`), menu listy zakładek
  okna rozmów, menu kompaktowe na Androidzie. Pokój otwiera się przez ponowne dołączenie z zapamiętanym
  pseudonimem.
- ✅ **Centrum akcji – sortowanie trybu Kontakty:** (2026-12-09; domyślnie „Stan”, jak dotąd) menu „Sortowanie:” Alfabetyczne, Stan, Ostatnie rozmowy
  (wybór zapamiętany w ustawieniach). Usuwa przybliżenie z etapu 4 („bez sortowania listy kontaktów”). „Ostatnie
  rozmowy” – według listy z części C, a bez niej (opcja wyłączona) – otwarte i ostatnio zamknięte zakładki, jak
  w AQQ-RS. „Sieć” i „Ulubione” – jak w AQQ-RS (alfabetycznie), dopóki nie będzie statystyk rozmów.
- ✅ **„Wczytaj ostatnią rozmowę”** (2026-12-09; ustalenia – `docs/ANALIZA.md`) w menu podglądu rozmowy: dokłada nad bieżącymi wierszami poprzednią rozmowę
  z archiwum. Przed implementacją ustalić w REA (`aLoadLastConvExecute`, projekt 2.6, jeśli tam jest), co AQQ
  uważa za „rozmowę” (ostatni dzień archiwum czy ciąg wiadomości bez dłuższej przerwy) i ile wierszy dokłada;
  wynik do `docs/ANALIZA.md`.

### B. Trwałe nieprzeczytane (ponad AQQ)

- ✅ **Model:** dla każdej pary (konto, JID): liczba nieprzeczytanych, czas pierwszej i ostatniej z nich. Zapis
  w katalogu danych (wspólnie z indeksem z części C – `recent.json`, zapis atomowy), odczyt przy starcie; limity: do 1000 rozmówców, licznik do
  9999, JID walidowany, nieznane konto – pomijane. Uszkodzony plik nie jest nadpisywany: odkładany obok,
  program startuje z pustą listą i komunikatem.
- ✅ **Kiedy wiadomość jest przeczytana:** aktywna zakładka w aktywnym oknie (jak dziś `mark_read`); wysłanie
  odpowiedzi; kopia własnej wiadomości z innego urządzenia (carbons) – rozmowa przeczytana gdzie indziej.
  Zamknięcie okna rozmów albo programu i wyparcie zakładki ponad limit 64 **nie** zeruje licznika. Zamknięcie
  zakładki (decyzja 2026-12-08): oglądanej choć raz – przeczytane (jak AQQ); zamkniętej bez oglądania (np.
  „Zamknij wszystkie”, zamknięcie z listy zakładek) – licznik zostaje.
- ✅ **Otwarcie rozmowy z nieprzeczytanymi:** okno rozmowy dostaje z archiwum wszystkie nieprzeczytane wiadomości
  (najwyżej 500 – `MAX_LINES`), nie tylko „ostatnie N wiadomości”, z kreską „Nowe wiadomości” przed pierwszą
  nieprzeczytaną (część kontraktu skórek: klasa i pozycja szablonu). Bez zapisu rozmów w archiwum treść żyje
  tylko w pamięci – po ponownym uruchomieniu zostaje sam licznik.
- ◐ **Gdzie widać:** (2026-12-09: lista, grupy, tytuł, zasobnik; 2026-12-10: suma na karcie konta – miejsce `unread`
  szablonu `account`, zrzut 50; brak – plakietka Androida) kontakt na liście – znak nieprzeczytanej wiadomości zamiast ikony stanu (i licznik),
  grupa – suma w nagłówku; karta konta – suma; podpowiedź zasobnika („Hejka IM – Połączony – 3 nieprzeczytane”)
  i ikona zasobnika ze znakiem; tytuł okna listy; plakietka powiadomienia na Androidzie (usługa w tle bierze
  licznik z rdzenia zamiast własnych 32 wiadomości). Dźwięk i dymek bez zmian (jak dziś przy nowej wiadomości).
- ✅ **Pokoje:** licznik tylko wiadomości z wzmianką pseudonimu albo do mnie (prywatnych); pozostałe – sam znak
  „nowe” bez liczby, żeby ruchliwy pokój nie zalewał licznika (jak Gajim, Conversations).
- ✅ **Polecenia:** menu kontaktu i widoku Powiadomienia „Oznacz jako przeczytane”, Kontakty → „Oznacz wszystkie jako
  przeczytane”.

### C. Widok „Powiadomienia”: ostatnie rozmowy i zdarzenia (ponad AQQ)

- ✅ **Indeks w `hejka-core`** (`recent`, obok `archive`): na konto lista do 200 rozmów – JID, rodzaj (kontakt,
  pokój, wiadomość prywatna w pokoju), czas, kierunek i początek ostatniej wiadomości (do 120 znaków, bez znaków
  sterujących), liczba nieprzeczytanych z części B. Aktualizowany przy każdej wiadomości (`append` archiwum –
  bez czytania całych plików), zapis atomowy z opóźnieniem (kilka sekund, natychmiast przy zamknięciu programu).
  Brak albo uszkodzenie indeksu – odbudowa z końców plików archiwum w tle. Bez zapisu rozmów w archiwum indeks
  trzyma tylko JID i czas, bez treści. „Usuń” w Historii (całość rozmówcy) i usunięcie konta usuwają też wpis.
- ✅ **Widok „Powiadomienia” – centrum powiadomień** (2026-12-09; inne zdarzenia bez „pliku przychodzącego”
  i „wiadomości od nieznajomego” – zob. `docs/ANALIZA.md`) (decyzja 2026-12-08) na pasku widoków okna głównego, obok
  Kontaktów i Czatów. Nazwa jak widok powiadomień AQQ (`TfrmMain.lng` 0143); źródła Centrum Powiadomień z etapu
  10 (RSS/IMAP) trafią później do tego samego widoku. Ikona widoku ma **licznik nieodczytanych zdarzeń**.
  Rozmowa z nowymi wiadomościami liczy się jako jedno zdarzenie (liczba wiadomości stoi przy jej wierszu), więc
  licznik nie skacze przy każdej wiadomości. Licznik pokazują też podpowiedź i ikona zasobnika oraz plakietka
  na Androidzie (część B).
  - **Rozmowy** (z indeksu): wiersz – ikona stanu albo pokoju, nazwa, początek ostatniej wiadomości („Ja: …” dla
    wysłanej), czas (dziś „gg:mm”, wczoraj „wczoraj”, starsze – data), liczba nieprzeczytanych; nieprzeczytane
    pogrubione i na górze.
  - **Inne zdarzenia** (zapisywane, do 200, starsze niż 30 dni usuwane): prośba o autoryzację (dziś pasek nad
    listą – zostaje, zdarzenie jest dodatkowe), cofnięcie autoryzacji, plik przychodzący i odebrany, zaproszenie
    do pokoju, „Daj mi znać” (kontakt dostępny), wiadomość od nieznajomego (gdy włączone ich blokowanie), błąd
    połączenia konta; ✅ komunikaty okna głównego zamiast pasków (2026-12-14, 0.9.3, prośba użytkownika – rodzaj
    `notice`, scenariusz `powiadomienia`, zrzut 50a). Zdarzenie jest przeczytane po kliknięciu, po obsłużeniu w innym miejscu (np. autoryzacja
    zatwierdzona z paska) albo po „Oznacz wszystkie jako przeczytane”. Dymek i dźwięk – bez zmian.
  - Przełącznik u góry „Wszystkie / Nieprzeczytane”. Klik albo Enter wykonuje zdarzenie (otwiera rozmowę – pokój
    przez ponowne dołączenie –, okno autoryzacji, transfery), ↑/↓, Delete – „Usuń z widoku” (archiwum zostaje).
    Menu: Otwórz, Oznacz jako przeczytane, Historia, Wizytówka, Usuń z widoku | Oznacz wszystkie jako
    przeczytane, Usuń wszystko z widoku (napisy jak w AQQ – `TfrmMain.lng` 0138/0140).
  - Wiele kont – wspólna lista z nazwą konta przy wierszu, gdy kont jest więcej niż jedno. Konta GG (dodatek) –
    tak samo, przez wspólny model rozmów i zdarzeń; wtyczki – źródła powiadomień (API 3, etap 8 punkt 7, 2026-12-10).
- ✅ **Skórki:** (2026-12-09: szablon `event`, miejsce szkieletu `events` nieobowiązkowe – skórki bez niego
  dostają widok za „Czatami”) nowa część kontraktu `events` (`app/ui/skin-contract.json`, szablon wiersza rozmowy i zdarzenia,
  klasy `.unread`, `.room`, `.out`, `.event-<rodzaj>`, licznik na ikonie widoku), wystylowana w skórce wbudowanej
  i przykładowych; dokumentacja kontraktu (`tools/skin-contract-doc.py`).
- ◐ **Android:** (2026-12-10: `chat.start_view` – auto/Kontakty/Powiadomienia, test ustawień; stuknięcie
  w powiadomienie systemowe przełącza okno główne na „Powiadomienia” i otwiera rozmowę – test `Taps`; ☐ sprawdzenie
  na telefonie) opcja „Widok po uruchomieniu: Kontakty / Powiadomienia”, domyślnie Powiadomienia (decyzja
  2026-12-08; na komputerach domyślnie Kontakty, jak AQQ – odstępstwo do opisania w `docs/ANALIZA.md`); stuknięcie
  w powiadomienie systemowe otwiera rozmowę albo zdarzenie, Wstecz wraca do widoku Powiadomienia.
- ✅ **Ustawienia → Rozmowa:** (2026-12-09: trzy opcje; 2026-12-10: rodzaje zdarzeń w Ustawienia → Powiadomienia –
  `notify.events`, wyłączone ukryte i bez licznika, testy w `hejka-core::events` i `model.rs`, zrzut 44)
  widok Powiadomienia” (domyślnie włączone), „Liczba ostatnich rozmów” (10–200, domyślnie 50); Ustawienia →
  Powiadomienia: które rodzaje zdarzeń trafiają do widoku i do licznika.

### D. Granice danych, testy, kolejność

- Nowe wejścia (każde z walidacją i testem w tym samym commicie): pliki `unread.json` i indeks `recent` (obce
  dane: JID, długości, liczby, czasy w przyszłości przycinane do „teraz”), plik zdarzeń `events.json` (rodzaj
  z zamkniętej listy, długości, wiek), komendy Tauri `events_list`, `events_remove`, `events_clear`,
  `unread_mark_read`, `unread_mark_all_read`, `closed_tabs_list`, `chat_load_previous`, nowe pola ustawień
  (zakresy, `sanitize`). Treść i nazwy w widoku i szablonach – ze znakami ucieczki.
- Testy: `hejka-core` – indeks (dopisywanie, limit, odbudowa z archiwum, uszkodzony plik, usuwanie rozmówcy
  i konta); `app/src/model.rs` – kiedy licznik rośnie i się zeruje (zakładka, okno, carbons, wyparcie ponad
  limit, pokój ze wzmianką i bez), trwałość po ponownym utworzeniu modelu; `app/tests/model_live.rs` – wiadomość
  przy zamkniętym oknie rozmów → licznik po restarcie; zdarzenia – każdy rodzaj trafia do widoku i licznika,
  obsłużenie gdzie indziej je odczytuje, limit i wiek. Zrzuty: nowy scenariusz `powiadomienia` (widok, licznik na
  ikonie, przełącznik, znak na liście, kreska „Nowe wiadomości”, menu zasobnika), rozszerzony `drugi-klient`
  (sortowanie Centrum akcji).
- Kolejność commitów: (1) `hejka-core::recent` + trwałe nieprzeczytane z testami; (2) model i komendy, ostatnio
  zamknięte zakładki, znak na liście i w zasobniku; (3) widok „Powiadomienia” z rozmowami i część kontraktu
  skórek; (4) inne zdarzenia w widoku; (5) Centrum akcji – sortowanie, „Wczytaj ostatnią rozmowę” (po REA);
  (6) Android – widok startowy i plakietka; przy każdym – `docs/ANALIZA.md` i stan tutaj.
- Zależności z etapu 8b: wiadomości pobrane z archiwum serwera (MAM, część C) liczą się jako nieprzeczytane, gdy
  są nowsze od ostatnio przeczytanej; stan „przeczytane” między urządzeniami – znaczniki XEP-0333 i synchronizacja
  XEP-0490 (Message Displayed Synchronization) jako rozszerzenie części C etapu 8b; do tego czasu stan
  przeczytania jest lokalny dla urządzenia.

**Decyzje użytkownika (2026-12-08):** (1) zamknięcie zakładki – według propozycji (część B); (2) widok
„Powiadomienia” na pasku widoków – centrum powiadomień z licznikiem nieodczytanych zdarzeń (część C);
(3) widok startowy na Androidzie – Powiadomienia.
