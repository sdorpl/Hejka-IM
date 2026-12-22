# Etap 3 – konto, nowa rozmowa, powiadomienia ✅

Spis etapów: [PLAN.md](../PLAN.md)

`frmNewConv`, `frmAdvAccount` (zasób, priorytet, serwer, port, SRV), zmiana hasła (XEP-0077), `frmSSLCert`,
zapamiętane opisy, zasobnik i dymki (`frmTray`, `frmInfoAlert`, `frmShortInfo`, `frmTooltip`), `frmFindDialog`,
ustawienia: Proxy, Bezpieczeństwo, Skróty klawiaturowe.

- ✅ Nowa rozmowa – Kontakty → „Wyślij wiadomość do…” (od etapu 1); konto – zasób, priorytet, serwer, port, TLS
  w edycji konta, bez serwera – rekord SRV (od etapu 1).
- ✅ Certyfikaty (`hejka-xmpp::transport`, na podstawie AQQ-RS `tls_proxy.rs`): własny łącznik TLS (STARTTLS
  i TLS bezpośrednio) z weryfikacją certyfikatami systemu; certyfikat odrzucony – okno „Weryfikacja certyfikatu”
  (456×284: serwer, wystawiono dla, wystawca, ważność, numer seryjny, odcisk SHA-256, powód), „Mimo to połącz”
  (w tej sesji), „Dodaj certyfikat do zaufanych” (ustawienia), „Anuluj”; zaufanie według odcisku certyfikatu.
- ✅ Proxy: HTTP `CONNECT`, SOCKS 5 (z loginem, RFC 1928/1929), SOCKS 4a; limit czasu 20 s; hasło proxy
  w `secrets.json`. Ustawienia → Proxy.
- ✅ Zmiana hasła na serwerze (XEP-0077): Ustawienia → Konta → „Zmień hasło na serwerze…”; zapamiętane hasło
  zmienia się po potwierdzeniu serwera.
- ✅ Bezpieczeństwo: zaufane certyfikaty (Usuń, Wyczyść listę), zapamiętane opisy (archiwizacja, czyszczenie).
  Skróty klawiaturowe – strona z listą skrótów okien.
- ✅ Zapamiętane opisy (`frmSetState`): lista w oknie „Zmień opis”, „Automatycznie archiwizuj nowe opisy”, do 20.
- ✅ Dymki (`frmInfoAlert`, 340×130): nowa wiadomość przy nieaktywnym oknie rozmów, prośba o autoryzację, kontakt
  dostępny („Daj mi znać” – zawsze, pozostali – opcja); czas 1–60 s, kliknięcie otwiera rozmowę, dźwięk
  „Okno powiadomienia”. Ustawienia → Powiadomienia. Miejsce – prawy dolny róg ekranu jak we wzorze; na Waylandzie
  przez layer-shell (`app/src/layer_shell.rs`, ANALIZA „Dymek w rogu ekranu na Waylandzie”).
- ✅ Podpowiedź kontaktu (`frmTooltip`): warstwa po najechaniu – nazwa, adres, stan, opis, zasoby, autoryzacja.
- ✅ Szukanie w rozmowie (`frmFindDialog`): `Ctrl+F`, `F3`/`Shift+F3`, całe wyrazy, wielkość liter, kierunek.
- ✅ Zasobnik (`frmTray`, tylko komputery; `app/src/tray.rs`): ikona z podpowiedzią stanu („Hejka IM – Połączony”),
  lewy przycisk pokazuje albo chowa listę, menu: Pokaż/ukryj listę, Stan ▸, Zmień opis…, Zakończ. Program →
  Zakończ. Ustawienia → Ogólne: „Zamknięcie okna listy chowa je do zasobnika” – **domyślnie wyłączone**
  (odstępstwo od AQQ: nie każdy pulpit Linuksa pokazuje ikony w zasobniku, a schowane okno bez ikony byłoby nie do
  przywrócenia). Brak zasobnika – komunikat, program działa bez niego. `frmShortInfo` (krótka informacja) –
  zastąpiona dymkiem (`frmInfoAlert`).
- ✖ Hasło profilu i blokada „Zabezpiecz”, skróty globalne całego systemu (`Ctrl+Shift+F1/L/F2/F12`) – kod
  osobny dla każdego systemu; autologowanie – „Łącz przy starcie” w koncie (od etapu 1).
