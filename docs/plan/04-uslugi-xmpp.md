# Etap 4 – usługi XMPP ✅

Spis etapów: [PLAN.md](../PLAN.md)

`frmSearch` (XEP-0055), `frmServiceDisco` (XEP-0030), `frmChatEditor`, widok „Czaty”, `frmTransport`
(XEP-0077/0100), wersja programu (XEP-0092), ostatnia aktywność (XEP-0012), autoryzacje, wiadomość do zasobu,
„Daj mi znać”, VIP, zawsze widoczny, scalanie grup, `frmFindAction`.

- ✅ Usługi w `hejka-xmpp::session::services`: zapytania i odpowiedzi tylko od adresata, limity (1000 pozycji,
  500 właściwości, 500 wyników, 30 kolumn), formularze XEP-0004 i klasyczne. Program odpowiada na pytania
  o wersję, ostatnią aktywność i możliwości (`disco#info`). Serwer testowy: usługi domeny `search.` (katalog)
  i `gg.` (bramka z rejestracją), wersja serwera, zmiana hasła, ostatnia aktywność, przekazywanie IQ między
  klientami.
- ✅ Przeglądarka usług (`frmServiceDisco`, 657×424): adres, węzeł, lista usług, dane i właściwości, Cofnij/Dalej,
  Odśwież, Rejestruj, Wyszukaj, Dołącz, Dodaj do listy, Wizytówka (Program → Zaawansowane).
- ✅ Wyszukiwanie (`frmSearch`, 755×424): katalogi serwera, formularz, wyniki, Dodaj kontakt (Kontakty → Wyszukaj
  kontakty…).
- ✅ Transporty (`frmTransport`, 433×393): bramki serwera, formularz rejestracji, „Odłącz transport”
  (Program → Zaawansowane → Transporty).
- ✅ Wersja programu i ostatnia aktywność – menu kontaktu → Więcej; wynik w komunikacie.
- ✅ Autoryzacje – menu kontaktu → Więcej (od etapu 1: poproś, wyślij, cofnij).
- ✅ VIP, „Zawsze widoczny”, „Daj mi znać, gdy będzie dostępny” – menu kontaktu → Więcej.
- ✅ Scalanie grup – zmiana nazwy grupy na istniejącą pyta o scalenie.
- ✅ Ulubione pokoje: okno „Ulubione pokoje rozmów” (393×431), lista w menu Pokoje rozmów, wejście po połączeniu,
  „Dodaj do ulubionych…” w menu pokoju.
- ✅ Widok „Czaty” i `frmChatEditor`: pasek widoków z ikonami (Kontakty, Czaty) pod menu okna głównego; „Czaty”
  zastępuje kartę konta i listę kontaktów listą pokoi – serwery kont i serwery z edycji serwerów rozmów (domyślnie
  jix.im), pokoje z danymi z `disco#info` (stały, hasło, liczba osób – XEP-0128), filtr (Wszystkie | Własne | Stałe,
  Tymczasowe | Nie pokazuj pustych, Normalizuj nazwy), Dołącz, Utwórz, Odśwież. Na pasku nie ma ikon
  powiadomień i SMS – tych widoków program nie ma.
- ✅ Centrum akcji (`frmFindAction`, warstwa 385×348 nad oknem rozmów): tryby F1 Kontakty, F2 Szukaj (Google,
  Wikipedia, YouTube, Allegro, Ceneo; pusty tekst – strona główna), F3 Wlepki (Enter wkleja; menu Wklej, Wklej
  i wyślij, Usuń, Usuń wszystko; `notes.json`, do 100 po 4096 znaków); `Ctrl+T` – następny tryb, ←/→ przy pustym
  polu. Menu pola wpisywania: Wytnij, Kopiuj, Wklej, „Zapisz jako wlepkę”, „Znajdź w internecie”, „Wlepki…”.
  Sortowanie trybu Kontakty (menu „Sortowanie:”) – etap 11.
- ✅ Wiadomość do własnego zasobu – z menu zasobów na karcie „Ja” (etap 7).
