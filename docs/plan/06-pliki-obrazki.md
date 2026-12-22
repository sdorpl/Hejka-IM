# Etap 6 – pliki i obrazki ✅

Spis etapów: [PLAN.md](../PLAN.md)

`frmTransfers`, `frmTransferAuth`, `frmDeliveryType` (HTTP File Upload XEP-0363, Jingle/SI), `frmPos`, awatary
(`frmAvatar`, `frmProfileAvatar`, vCard/PEP). Opis zachowania – `docs/ANALIZA.md` § „Pliki i awatary”. Bez nowych
zależności: własny klient HTTP/1.1 (`hejka-xmpp::http`, tokio + rustls), SHA-1 z `ring`.

- ✅ Wysyłanie plików przez serwer (HTTP File Upload, XEP-0363): usługa szukana w `disco#items` domeny konta (limit
  rozmiaru z formularza), przydział miejsca, `PUT` z nagłówkami przydziału (tylko `Authorization`, `Cookie`,
  `Expires`), wiadomość z adresem w treści i `jabber:x:oob` (XEP-0066). Okno rozmowy: „Wyślij plik” na pasku
  narzędzi, wklejony obrazek, pliki upuszczone na okno (do 100 MB; wzór `FileTransferDropLimit` odrzucał ponad 10 – od 0.9.10 do 50 w partii
  i kolejka: na serwer plików 2 wysyłki naraz, formami wtyczek 2 naraz – reszta czeka na liście transferów).
- ✅ Forma doręczenia (`frmDeliveryType`, 541×379) przy obrazkach: podgląd, poprzedni/następny plik, „Wyślij jako:”
  Obrazek (odnośnik z podglądem) / Plik / URL (sam adres tekstem) / Anuluj; obrazek ponad limit – tylko Plik i URL.
- ✅ Odbiór: wiadomość będąca samym odnośnikiem `http(s)` do pliku (ścieżka z rozszerzeniem spoza stron WWW, od 2026-12-19 – strony bez karty) – karta z nazwą pliku i „Pobierz” (do folderu odebranych:
  Pobrane/Hejka IM, na telefonie – systemowe Pobrane/Hejka IM, Android 7–9 – katalog danych/Odebrane; do 1 GB,
  wolna nazwa), obrazki z podglądem (do 8 MB,
  rodzaj po treści; opcja `transfers.image_previews`, domyślnie włączona – Ustawienia → Rozmowy).
- ✅ Obrazek w rozmowie (podgląd odnośnika, obrazek sieci wtyczki, odebrany plik) – kliknięcie otwiera go na całe okno
  (kliknięcie obrazka – rozmiar rzeczywisty; tło, ✕, Esc, Wstecz – zamyka); ⤓ na obrazku i w powiększeniu pobiera go
  do folderu odebranych (obrazki z pamięci programu – komenda `chat_file_save`, 2026-12-19).
- ✅ Kilka obrazków wysłanych razem (osobne wiadomości tej samej osoby, do 90 s jedna po drugiej, bez tekstu między nimi)
  – jeden dymek z pokazem slajdów (‹ ›, przesunięcie palcem, licznik, miniatury, ⤓ bieżącego obrazka; powiększenie
  z ‹ › i ←/→). ✅ Wysyłka kilku obrazków jedną wiadomością sieci (np. Discord) – program 0.9.10: funkcja
  `image-album` w `protocol.features` i zdarzenie `send-images` (2–10 obrazków naraz z okna „Forma doręczenia”,
  komenda `file_send_images`), jeden wiersz rozmowy z kilkoma znacznikami `{image:…}` – galeria; także odebrana
  wiadomość z kilkoma obrazkami (2026-12-19). Więcej obrazków – kolejka albumów (każdy do 10 obrazków i 4 MiB,
  wysyłane po kolei); odbiór do 10 obrazków w wiadomości (wcześniej 4), wtyczka dosyła resztę kolejnymi
  wiadomościami. ✅ Dodatki: GG 3.17.0, Discord 1.19.0 (niewydane).
  ✅ Galeria z kilkudziesięcioma obrazkami nie zawiesza okna (Linux, 25 obrazków, 2026-12-19): miniatury liczy
  program (komenda `image_thumb`, JPEG 160 px, najwyżej dwie naraz, poza wątkiem głównym, pamięć 256 miniatur),
  pasek ładuje je dopiero, gdy je pokazuje; `chat_image`/`chat_media` czytają pliki poza wątkiem głównym.
  Obrazek jeszcze w drodze – animacja ładowania (połysk w dymku, galerii i miniaturach, kółko w powiększeniu).
- ✅ Limity wysyłki sieci wtyczki i zmniejszanie obrazków (program 0.9.12, 2026-12-19): `send_limits.image`
  i `.file` (bajty, część opisu dodatku pomijana przez starszy program – zgodność wstecz) – obrazek ponad limit sieci program zmniejsza do niego przed wysłaniem (JPEG, `hejka_core::shrink`),
  plik ponad limit nie idzie formą „Plik”. GG 3.19.0 (niewydany): obrazek 1 MiB, plik 100 MiB. ✅ Okna nie stają
  przy wysyłaniu kilku plików (komendy plików poza wątkiem okien, upuszczone pliki w osobnym wątku).
  ☐ Sprawdzenie w działającym programie i na telefonie.
- ✅ Zdjęcia bez metadanych (2026-12-19, od 0.9.13): każdy wysyłany obrazek (wszystkie sieci i formy
  doręczenia) i własny awatar tracą EXIF (zostaje orientacja), XMP, IPTC i teksty PNG – `hejka_core::strip`,
  w `stage_bytes`. ◐ Drugi obraz doklejony w JPEG (MPF) – bez zmian. ☐ Sprawdzenie zdjęciem z telefonu.
- ✅ Obrazki doładowywane jak w kliencie GG (program 0.9.11, API wtyczek): wiadomość od razu, w miejscu obrazków
  kropla (zastępnik ładowania), obrazki podmieniane w tym samym wierszu, gdy przyjdą – `images_wait` w akcji
  `message`, znaczniki `{image-wait:…}`, akcja `message-images` (`images`, `missing` → „[obrazek niedostępny]”),
  zdarzenie modelu `ImagesFilled`, zmiana archiwum `Amend::Fill`; do 256 obrazków w wiadomości, bez limitu jednej
  akcji (2026-12-19). ✅ Dodatek GG 3.18.0 (niewydany): bez wstrzymywania wiadomości, odpowiedzi na prośby
  o obrazki kolejką z ograniczeniem tempa (biblioteka gadu) – wysłanie wielu obrazków nie zrywa połączenia.
- ✅ Poprawka: odebrany obrazek sieci z wtyczki pokazywał tekst `{media:…}`, gdy wiersz wyrysował się przed wczytaniem
  listy sieci (start, wtyczka uruchamiana od nowa) – znacznik rozpoznawany bez niej (2026-12-19).
- ✅ Transfery plików (`frmTransfers`, 450×563, Program → „Transfery plików”): lista z kierunkiem, stanem
  (Negocjacja, W trakcie, Zakończono, Przerwano, Błąd połączenia), postępem i prędkością; menu pozycji (Uruchom,
  Otwórz lokalizację pliku, Przerwij albo Usuń), „Folder odebranych”, „Usuń zakończone ▾” z „Zawsze usuwaj przy
  zamykaniu okna”, „Zamknij”, wiersz stanu. Dźwięki „Nowy transfer pliku” i „Zakończony transfer pliku”. Zakończenie
  programu z trwającymi transferami pyta o ich przerwanie (wzór `ExitWithTransfers`).
- ✅ Awatary kontaktów: skrót z obecności (XEP-0153) i powiadomienia PEP (XEP-0084, `+notify` w możliwościach
  XEP-0115), pobranie z PEP albo wizytówki, pamięć `avatars/` (plik na skrót, sprawdzony SHA-1, do 256 KB, PNG, JPEG,
  GIF, WebP) – tylko dla kontaktów z listy i własnych kont. Widać je na liście (opcje „Dostosuj wygląd”: zawsze,
  tylko zaznaczony, wcale; ukrywanie pustych), na karcie „Ja”, w wizytówce i w szablonach skórek (miejsce `avatar`).
- ✅ Własny awatar: „Dostosuj swoje awatary” (`frmProfileAvatar`, 431×319, Program menu; Zmień/Usuń/Zamknij) i edytor
  (`frmAvatar`, 745×568; menu konta → „Zmień awatar…”, wizytówka): wczytanie zdjęcia, przesuwanie, skala, Wycentruj,
  Przybornik (Brak, Sepia, Manualna korekta: jasność, kontrast, nasycenie; rotacja), JPG/PNG 96×96 do 100 KB; zapis
  do PEP (dane i metadane) i do wizytówki (`PHOTO`), skrót w obecności.
  Przybliżenia: bez „Moje obrazy”, „Auto korekta”, „Naświetlenie”, „Zapisz plik jako…”, ramki przed zapisem
  i „Ustaw jako awatar oryginalny plik”.
- ✅ Bezpośrednie przesyłanie plików (2026-12-13): wysyłanie Jingle (XEP-0234) przez IBB (XEP-0261/0047) –
  „Bezpośrednio” w „Formie doręczenia”, samo, gdy serwer nie ma HTTP File Upload albo plik jest ponad jego limit;
  odbiór Jingle przez IBB i SOCKS5 (XEP-0260/0065, z pośrednikiem nadawcy) oraz starszego SI (XEP-0096) z IBB;
  zgoda w oknie głównym (wzór `frmTransferAuth`), lista „Transfery plików”, skrót pliku sprawdzany. Testy
  `hejka-xmpp/tests/jingle.rs`, scenariusz zrzutów `pliki`. Odstępstwa (bez własnych kandydatów SOCKS5, bez
  wysyłania SI) – `docs/ANALIZA.md`.
- ✅ Obrazki i wiadomości głosowe bez pytania (2026-12-19): propozycja Jingle/SI od kontaktu z autoryzacją
  (subskrypcja „to”/„both”) z rozszerzeniem obrazka albo nagrania i do 16 MB przyjmowana od razu; opcja
  `transfers.auto_accept_media` (domyślnie włączona) w Ustawieniach → Rozmowy → „Obrazki i pliki od kontaktów”
  (tam też `transfers.image_previews`).
- ✅ Szybsze przyjmowanie plików do wysłania (2026-12-19): kopia tymczasowa bez `fsync`, po 4 pliki naraz
  (upuszczone – wątki programu, wybrane/wklejone – równoległe `file_stage`); okno „Forma doręczenia” bez
  kilkusekundowego „myślenia” przy kilku zdjęciach.
- ✅ Szybsze przyjmowanie wielu plików na Androidzie (2026-12-21): okno wysyła bajty pliku jako base64
  (`Hejka.fileBody`, `{ "b64": … }` w `invoke_bytes`) zamiast obiektu JSON „indeks → bajt” (~10 bajtów JSON na bajt
  pliku – przy 30 zdjęciach ponad 1 GB tekstu); dotyczy też awatara, importu kontaktów i paczek dodatków.
- ✅ Szybsza wysyłka wielu plików (2026-12-20): rodzaj pliku przed wysyłką na serwer plików rozpoznawany
  z pierwszych 16 bajtów (wcześniej program czytał cały plik, do 100 MiB); odświeżanie okien w trakcie
  transferów najwyżej co 250 ms łącznie dla wszystkich (wcześniej osobno dla każdej wysyłki, a pliki sieci
  wtyczek i Jingle – po każdym MiB); okno rozmowy i „Transfery plików” łączą kolejne pobrania listy.
  Test `file_head_reads_only_the_start`.
- ✅ Zbiorcze przyjmowanie plików (2026-12-19): kilka propozycji plików (XMPP i sieci wtyczek, od jednego albo wielu
  kontaktów) – jedno pytanie w oknie głównym z zaznaczaniem („Przyjmij wszystkie” / „Przyjmij zaznaczone” /
  „Odrzuć wszystkie”), dymek „N plików od rozmówcy” w oknie rozmowy (komputer i telefon), pasek i zaznaczanie
  (Ctrl/Shift) w „Transferach plików”. Komenda `plugin_file_answer_many` (do 200 pozycji, tylko czekające na
  odpowiedź; test `bulk_answer_takes_only_pending_offers`).
- ✖ Przechwytywanie ekranu (`frmPos`): WebView nie ma przenośnego dostępu do ekranu (Wayland, Android) – zamiast
  tego wklejanie obrazka ze schowka.
- ✖ Wysyłka przez chmurę (Dropbox, OneDrive w `frmDeliveryType`) – usługi zewnętrzne z kontami użytkownika.
  Zamiast tego od 0.9.10 formy doręczenia wtyczek (`plugin.upload`, np. wtyczka „Gofile”) – niżej, „Forma
  doręczenia plików wtyczki”.
