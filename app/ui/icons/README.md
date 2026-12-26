# Ikony wbudowane Hejka IM

Domyślny zestaw ikon programu (zmienne `--hk-icon-<nazwa>`, nazwy z kontraktu skórek `app/ui/skin-contract.json`,
opis dla autorów – `docs/DODATKI.md`). Skórka może mieć własny zestaw (`skin.icon_set` – katalog) i podmieniać pojedyncze ikony (`skin.icons`);
brakujące biorą się stąd.

## Stany – grafika własna (GPL-3.0)

`frame-minimize.svg`, `frame-maximize.svg`, `frame-restore.svg` – przyciski własnej ramki okna, rysunek własny
Hejka IM (GPL-3.0), maska jak ikony akcji; „Zamknij” ramki to `close` (Phosphor).

`view-contacts.svg`, `view-rooms.svg` – ikony paska widoków („Kontakty”: osoba, „Czaty”: grupa osób), rysunek
własny Hejka IM (GPL-3.0), w swoich kolorach (32 px; wcześniej `app/ui/img/`).

`state-*.svg` – rysunek własny Hejka IM na wzór koloru i znaczka ikon stanów kompozycji Standard AQQ 3.0
(kula w kolorze stanu, znaczek: dymek, chmurka, zegar, minus, znak zapytania); bez kopiowania rysunku wzoru.

`state-unread.svg` (koperta – nieprzeczytana wiadomość zamiast ikony stanu kontaktu) i `view-notifications.svg`
(dzwonek z dymkiem – widok „Powiadomienia”) – rysunek własny Hejka IM (GPL-3.0). `microphone.svg` (mikrofon – nagranie wiadomości głosowej w oknie rozmowy) – też rysunek własny, w stylu ikon akcji (dwie warstwy, tło 20%).

## Akcje – Phosphor Icons, odmiana Duotone (MIT)

Źródło: <https://phosphoricons.com>, pakiet npm `@phosphor-icons/core` 2.1.1 (`assets/duotone/`), licencja MIT –
`LICENSE-phosphor`. Pliki bez zmian, tylko pod nazwami Hejki. Wstawiane jako maska (`mask-image`) w kolorze tekstu,
więc biorą barwę ze skórki; warstwa tła Duotone (krycie 20%) daje jaśniejszy odcień tego samego koloru.

| Hejka | Phosphor | Znaczenie |
|---|---|---|
| `emoticons` | `smiley` | Emotki (pasek rozmowy) |
| `call` | `phone` | Rozmowa głosowa |
| `call-video` | `video-camera` | Rozmowa wideo |
| `call-end` | `phone-disconnect` | Zakończ albo odrzuć rozmowę |
| `mic-off` | `microphone-slash` | Wycisz mikrofon w rozmowie |
| `camera` | `camera` | Zrób zdjęcie i wyślij do rozmówcy |
| `camera-off` | `video-camera-slash` | Wyłącz kamerę w rozmowie |
| `eraser` | `eraser` | Gumka – wyczyść okno rozmowy |
| `history` | `clock-counter-clockwise` | Historia rozmów |
| `attention` | `bell-ringing` | Poproś kontakt o uwagę (XEP-0224) |
| `contact-add` | `user-plus` | Dodaj do listy kontaktów |
| `rooms` | `users-three` | Pokoje rozmów, widok „Czaty” |
| `tab-list` | `tabs` | Lista zakładek okna rozmów |
| `typing-active` | `chat-circle` | Rozmówca aktywny w rozmowie |
| `typing-composing` | `chat-circle-dots` | Rozmówca pisze |
| `typing-paused` | `pause-circle` | Rozmówca przestał pisać |
| `typing-inactive` | `moon` | Rozmówca nieaktywny |
| `typing-gone` | `door-open` | Rozmówca zamknął rozmowę |
| `vcard` | `identification-card` | Wizytówka |
| `settings` | `gear` | Ustawienia |
| `console` | `terminal-window` | Konsola XML |
| `services` | `compass` | Przeglądarka usług |
| `transport` | `arrows-left-right` | Transporty (bramki do innych sieci) |
| `disconnect` | `plugs` | Rozłącz |
| `quit` | `power` | Zakończ program |
| `close` | `x` | Zamknij |
| `message` | `chat-text` | Wiadomość, rozmowa |
| `favorite` | `star` | Ulubione |
| `search` | `magnifying-glass` | Szukaj |
| `block` | `prohibit` | Zablokuj |
| `refresh` | `arrows-clockwise` | Odśwież |
| `edit` | `pencil-simple` | Zmień, edytuj |
| `copy` | `copy` | Kopiuj |
| `delete` | `trash` | Usuń |
| `up` | `arrow-up` | W górę |
| `down` | `arrow-down` | W dół |
| `open` | `folder-open` | Otwórz |
| `save` | `floppy-disk` | Zapisz |
| `help` | `question` | Pomoc |
| `about` | `info` | O programie |
| `addons` | `puzzle-piece` | Dodatki i wtyczki |
| `privacy` | `shield-check` | Prywatność, lista zablokowanych |
| `notice-info` | `info` | Komunikat: informacja |
| `notice-warning` | `warning` | Komunikat: ostrzeżenie |
| `notice-error` | `warning-circle` | Komunikat: błąd |
| `notice-wait` | `hourglass` | Komunikat: trwa działanie |
| `notice-secure` | `lock-simple` | Komunikat: połączenie szyfrowane, certyfikat |
| `notice-ok` | `check-circle` | Komunikat: gotowe |
| `account-add` | `user-circle-plus` | Dodaj konto |
| `advanced` | `wrench` | Zaawansowane |
| `command` | `lightning` | Komendy (Ad-Hoc) |
| `transfers` | `arrows-down-up` | Transfery plików |
| `avatar` | `user-circle` | Awatar |
| `system-look` | `app-window` | Wygląd systemowy |
| `room-add` | `plus-circle` | Utwórz (nowy pokój) |
| `room-list` | `list-bullets` | Lista (pokoi) |
| `sort` | `sort-ascending` | Sortowanie |
| `group-add` | `folder-simple-plus` | Dodaj grupę |
| `collapse` | `arrows-in-line-vertical` | Zwiń i rozwiń grupy |
| `import-export` | `swap` | Import i eksport |
| `mark-read` | `checks` | Oznacz jako przeczytane |
| `reopen` | `arrow-counter-clockwise` | Przywróć zamknięte |
| `timer` | `timer` | Ustawienia: automatyka |
| `language` | `translate` | Ustawienia: język |
| `notify` | `bell` | Powiadomienia |
| `keyboard` | `keyboard` | Skróty klawiaturowe |
| `link` | `link` | Powiązania, odnośniki |
| `account` | `user` | Konto |
| `proxy` | `globe-hemisphere-west` | Proxy, sieć |
| `skin` | `paint-brush` | Skórki |
| `sound` | `speaker-high` | Dźwięki |
| `settings-basic` | `sliders-horizontal` | Ustawienia: podstawowe (32 px) |
| `settings-accounts` | `users` | Ustawienia: obsługa kont (32 px) |
| `settings-look` | `palette` | Ustawienia: wygląd (32 px) |
