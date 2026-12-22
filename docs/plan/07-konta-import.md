# Etap 7 – wiele kont, import/eksport, odnośniki ✅

Spis etapów: [PLAN.md](../PLAN.md)

- ✅ (z etapu 4) Odnośniki w rozmowie: adresy `http(s)://` i `www.` klikalne, otwierane w przeglądarce systemu
  (`tauri-plugin-opener`, tylko `http`/`https`, do 2048 znaków); końcowe znaki przestankowe poza odnośnikiem.

Wiele kont naraz (od etapu 0 model ma zakładać wiele kont, żeby nie migrować jak w AQQ-RS), `frmImpExp`,
`frmProgress`, `frmTaskManager`, powiązania `xmpp:`. Zależności zatwierdzone 2026-12-07: `tauri-plugin-dialog`,
`tauri-plugin-single-instance`, `tauri-plugin-deep-link`.

- ✅ Stan osobno dla konta: menu konta na pasku stanu – „Stan tego konta” ▸ i „Zmień opis tego konta…”; menu
  stanów karty „Ja” zostaje makrem dla wszystkich kont (i znosi stany wybrane osobno); autostan zmienia tylko
  połączone konta bez stanu wybranego osobno i nie łączy rozłączonych. Karta
  „Ja” i zasobnik pokazują stan zbiorczy – najbardziej dostępny z połączonych kont; karta – „konto (+N)”.
- ✅ Zasoby własnego konta (wzór `muResources`): inne połączenia kont (`hejka-xmpp` `Event::OwnResource`, do 32
  na konto) – „Zasoby: N połączenia” / „Brak zasobów.” na karcie „Ja”, menu z kontami i zasobami, wybór otwiera
  rozmowę z „konto/zasób”; wiadomości od innego połączenia konta – osobna zakładka „konto/zasób”. Serwer testowy
  rozsyła obecność między połączeniami jednego konta.
- ✅ Zasoby kontaktu jak w AQQ 3 (2026-12-13): priorytet obecności w `Event::Presence` i w modelu listy; dwuklik –
  otwarta rozmowa albo, przy kilku dostępnych zasobach, menu zasobów (ikona stanu, priorytet malejąco, pierwszy
  pogrubiony); menu kontaktu – podmenu „Wiadomość” z zasobami (i „Do kontaktu” – odstępstwo); zakładka
  „kontakt/zasób” wysyła na pełny adres, a wiadomości, stany pisania i potwierdzenia od zasobu trafiają do niej
  (`Command::ResourceChats`); archiwum wspólne z kontaktem. Testy: `hejka-core` (sortowanie), `hejka-xmpp`
  (dwa zasoby na serwerze testowym), `hejka-app`, zrzuty `tools/screenshots.sh zasoby`.
- ✅ Podmenu i pasek narzędzi w wąskich oknach (2026-12-13): podmenu menu podręcznego, które nie mieści się ani
  z prawej, ani z lewej (wąskie okno listy – np. zasoby w „Wiadomość”), otwiera się pod pozycją zamiast na menu
  (nie zakrywa jej napisu ani pozycji nad nią) i nie ma już pustego poziomego paska przewijania. Pasek narzędzi
  okna rozmów: gdy przyciski z napisami (skórka z napisami) się nie mieszczą, zostają same ikony – „Zadzwoń”
  nie jest ucięty (`chat.js`, klasa `tight`). Scenariusze zrzutów dostosowane do nowych pozycji menu (rozmowy
  głosowe w menu kontaktu, wyższe pozycje menu).
- ✅ Okna bez zbędnych pasków przewijania (2026-12-13): okna rozmowy audio/wideo, transferów, potwierdzeń
  doręczenia, awatara i źródeł powiadomień miały `<body>` o wysokości `100vh` – przy własnej ramce z cieniem
  (`html` z marginesem cienia) treść wychodziła poza okno; teraz `100%` jak pozostałe okna.
- ✅ Usunięcie konta z serwera (XEP-0077 `<remove/>`): Ustawienia → Konta → Usuń, opcja „także z serwera” z drugim
  potwierdzeniem; z programu konto znika po potwierdzeniu serwera, odmowa – komunikat.
- ✅ Adresy `xmpp:` (RFC 5122, akcje XEP-0147; `hejka-core::uri`, `app/src/links.rs`): odnośniki w rozmowie,
  argument uruchomienia, drugie uruchomienie (`tauri-plugin-single-instance` – adres trafia do działającego
  programu, bez argumentów pokazuje okno listy; z `HEJKA_DATA_DIR` osobny program), Android – intencja (`tauri-plugin-deep-link`). Rozmowa (treść
  `?message;body=` do pola wpisywania, nigdy wysyłana sama), `?join` – okno wejścia do pokoju, `?roster` /
  `?subscribe` – dodawanie kontaktu z nazwą i grupą, `?vcard`. Adres z uruchomienia czeka na połączenie konta.
  Ustawienia → Powiązania: ustawienie i zdjęcie programu jako obsługi `xmpp:` (Windows, Linux – tylko na życzenie,
  bo zmienia ustawienia systemu).
- ✅ Import i eksport kontaktów (wzór `frmImpExp`, 428×373; Kontakty → „Import i eksport…”): konto, zakładki Import
  (plik Hejka IM `.json`, plik CSV `jid,nazwa,grupy`, inne moje konto), Eksport (`.json`, CSV – okno „Zapisz jako”,
  zapis atomowy) i Inne (usuń kontakty bez autoryzacji, poproś ponownie o autoryzację); format i plan zmian –
  `hejka-core::contacts_io` (plik do 4 MB, do 10 000 kontaktów, CSV chroniony przed formułami arkusza). Zmiany
  przed wykonaniem pokazuje „Lista zadań” (wzór `frmTaskManager` z paskiem postępu `frmProgress`, 418×321):
  nowi – dodani z prośbą o autoryzację, znani – uzupełnieni o grupy i nazwę, reszta i własne konto pominięte;
  „Wykonaj” wysyła zmiany po kolei i sprawdza potwierdzenia serwera. Przybliżenie: Android – eksport do miejsc
  bez ścieżki (dostawcy treści) jeszcze nieobsługiwany (komunikat).
