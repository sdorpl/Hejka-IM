# Etap 2 – archiwum, czaty MUC, wizytówka, prywatność, konsola ✅

Spis etapów: [PLAN.md](../PLAN.md)

`frmArch`, `frmChatJoin`, `frmChatCreate`, `frmChatConfig`, `frmVCard`, `frmPrivacy`, `frmBlocked`, `frmConsole`
(z maskowaniem haseł). Czas w archiwum od początku lokalny (w AQQ-RS lista była w UTC, a podgląd w czasie lokalnym).

- ✅ Archiwum (`hejka-core::archive`, na podstawie AQQ-RS): JSONL na rozmówcę w `archive/<konto>/`, indeks
  identyfikatorów, dopisywanie z `fsync`, usunięcie dnia przepisuje plik atomowo, uszkodzone i za długie wiersze
  pomijane, limit 64 MiB na rozmowę, dni w czasie lokalnym. Zapis rozmów (opcja „Zapisuj rozmowy w archiwum”),
  ostatnie wiadomości przy otwarciu rozmowy (opcja, domyślnie 10), „Zapisz wiadomość w archiwum” w wiadomości do
  grupy. Okno „Historia” (895×523): rozmówcy, dni, podgląd, wyszukiwarka z F2/F3, Odśwież, Usuń (dzień albo
  całość); wejścia: Kontakty → Archiwum, menu kontaktu, „Historia” w oknie rozmowy.
- ✅ Konsola XML (Program → Zaawansowane → Konsola XML): strofy obu kierunków wszystkich kont, tylko gdy okno
  jest otwarte; elementy `<password>` maskowane (logowanie SASL odbywa się przed sesją i nie trafia do konsoli);
  wysyłanie strof `message`/`presence`/`iq` (`jabber:client` dopisywane, limit 64 KiB, sprawdzane przed
  wysłaniem); Wstrzymaj, Wyczyść, najwyżej 2000 wpisów.
- ✅ Wizytówka (vcard-temp, XEP-0054): własna – edycja i zapis (Program → Moja wizytówka; elementy, których
  program nie zna, np. zdjęcie, zostają), kontaktu – podgląd (menu kontaktu → Wizytówka); zakładki Ogólne,
  Dom i praca, Opis; „Pobierz dane z serwera”. Pola oczyszczane i przycinane po obu stronach. Odpowiedzi IQ
  przyjmowane tylko od adresata zapytania (wszystkie zapytania, także lista kontaktów).
- ✅ Lista zablokowanych (XEP-0191): okno „Lista zablokowanych kontaktów” (Kontakty → Lista zablokowanych;
  Dodaj/Usuń, „OK” wysyła zmiany), „Zablokuj”/„Odblokuj” w menu kontaktu; lista pobierana po zalogowaniu
  (bez komunikatu, gdy serwer jej nie obsługuje), zmiany od serwera (także z innych zasobów) od razu w oknach.
  Puste „odblokuj” (= wszyscy) nie jest wysyłane.
- ✅ Pokoje rozmów (XEP-0045; `hejka-xmpp::session::muc`, odczyt `muc#user` i formularzy na podstawie AQQ-RS):
  Kontakty → Pokoje rozmów → „Dołącz do pokoju…” (265×273: pokój, pseudonim, hasło, ostatnie wiadomości
  z serwera – 20), „Utwórz nowy pokój…” (266×322: tożsamość, identyfikator `pokoj-NNNN`, pseudonim, serwer,
  „Pokaż ustawienia pokoju po jego utworzeniu”; nowy pokój bez ustawień dostaje domyślną konfigurację).
  Pokój to zakładka okna rozmów: temat, lista uczestników z rolami (menu: wiadomość prywatna, kopiowanie,
  przynależność i ban dla administratorów), przycisk „Pokój” (temat, zaproszenie, konfiguracja dla właściciela,
  opuść / dołącz ponownie); zamknięcie zakładki = wyjście. „Konfiguracja pokoju” (433×535): formularz
  XEP-0004 z serwera (pola nieznane programowi zostają), „Powiązania” (właściciele, administratorzy, członkowie,
  zbanowani – Dodaj/Usuń), „Zniszcz pokój”. Zaproszenia (bezpośrednie i przez pokój) – pytanie, potem okno
  dołączania z wypełnionym pokojem i hasłem. Wiadomości z pokoi w archiwum. Strofy przyjmowane tylko z pokoi,
  do których wchodzimy; limity: 100 pokoi, 2000 uczestników, 200 pól formularza, 5000 powiązań.
  Serwer testowy ma usługę pokoi (`--room`).
- ✖ „Otwórz kanał rozmowy w odrębnym oknie” i przycisk ulubionych pokoi w oknie dołączania – okno rozmów ma
  na razie jedno wystąpienie z zakładkami; ulubione pokoje razem z `frmChatEditor` i widokiem „Czaty” (etap 4).
- ✖ Listy prywatności (`frmPrivacy`, XEP-0016) – wycofywane z serwerów; blokowanie robi lista zablokowanych
  XEP-0191 (wyżej), a bez list prywatności nie ma też stanu „Niewidoczny” (etap 1).
- ✖ Tryby archiwum SMS / Transfery / YouTube / Dropbox / Linki, „Kompaktuj”, drukowanie – usługi i funkcje,
  których program nie ma; zapis do TXT/HTML – razem z oknem wyboru pliku (etap 6, przy przesyłaniu plików).
