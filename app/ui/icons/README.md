# Ikony wbudowane Hejka IM

Domyślny zestaw ikon programu (zmienne `--hk-icon-<nazwa>`, nazwy z kontraktu skórek `app/ui/skin-contract.json`,
opis dla autorów – `docs/DODATKI.md`). Skórka może mieć własny zestaw (`skin.icon_set` – katalog) i podmieniać pojedyncze ikony (`skin.icons`);
brakujące biorą się stąd.

Od 0.9.34 zestaw jest kolorowy (decyzja użytkownika 2026-12-26). Plik z samym `currentColor` program rysuje jako
maskę w kolorze tekstu (przyciski ramki), każdy inny – jako obrazek w swoich kolorach.

W wyglądzie systemowym (bez skórki) zamiast kolorowych działa zestaw jednobarwny w kolorze tekstu: Phosphor
Duotone (MIT) z `docs/przyklady/rozana/ikony` (`icons::mono()` w `hejka-theme`); stany zostają kolorowe.

## Stany i ramka – grafika własna (GPL-3.0)

`frame-minimize.svg`, `frame-maximize.svg`, `frame-restore.svg` – przyciski własnej ramki okna, jednobarwne.

`state-*.svg` – rysunek własny Hejka IM na wzór koloru i znaczka ikon stanów kompozycji Standard AQQ 3.0
(kula w kolorze stanu, znaczek: dymek, chmurka, zegar, minus, znak zapytania); bez kopiowania rysunku wzoru.
`state-unread.svg` – koperta: nieprzeczytana wiadomość zamiast ikony stanu kontaktu.

## Akcje i pasek widoków – Flat Color Icons (MIT)

Źródło: <https://github.com/icons8/flat-color-icons> (Icons8), pakiet npm `@iconify-json/flat-color-icons` 1.2.3,
licencja MIT – `LICENSE-flat-color-icons`. Pliki pod nazwami Hejki; w kilku ciemne kolory są rozjaśnione, żeby były
widoczne na ciemnym tle (`settings`, `advanced`, `call`, `camera`, `vcard`, `block`, `rooms`, `account`, `refresh`, `search`, `sort`, `timer`, `up`, `down`, pałąki kłódek),
kilka jest złożonych z dwóch ikon. „Własna” – rysunek Hejka IM (GPL-3.0) w tym samym stylu: pole 48×48, płaskie plamy
koloru, bez obrysu.

Pasek widoków: `view-contacts` – `businessman`, `view-rooms` – `conference-call`, `view-notifications` – własna (dzwonek).

| Hejka | Flat Color | Znaczenie |
|---|---|---|
| `emoticons` | własna | Emotki (pasek rozmowy) |
| `call` | `phone` | Rozmowa głosowa |
| `call-video` | `video-call` | Rozmowa wideo |
| `call-end` | `end-call` | Zakończ albo odrzuć rozmowę |
| `mic-off` | własna | Wycisz mikrofon w rozmowie |
| `camera` | `camera` | Zrób zdjęcie i wyślij do rozmówcy |
| `camera-off` | `video-call` + własne przekreślenie | Wyłącz kamerę w rozmowie |
| `eraser` | własna | Gumka – wyczyść okno rozmowy |
| `history` | `clock` | Historia rozmów |
| `attention` | `advertising` | Poproś kontakt o uwagę (XEP-0224) |
| `contact-add` | `businessman` + `plus` | Dodaj do listy kontaktów |
| `rooms` | `conference-call` | Pokoje rozmów, widok „Czaty” |
| `tab-list` | własna | Lista zakładek okna rozmów |
| `typing-active` | `comments` | Rozmówca aktywny w rozmowie |
| `typing-composing` | `sms` | Rozmówca pisze |
| `typing-paused` | własna | Rozmówca przestał pisać |
| `typing-inactive` | własna | Rozmówca nieaktywny |
| `typing-gone` | własna | Rozmówca zamknął rozmowę |
| `vcard` | `business-contact` | Wizytówka |
| `settings` | `settings` | Ustawienia |
| `console` | `command-line` | Konsola XML |
| `services` | `globe` | Przeglądarka usług |
| `transport` | własna | Transporty (bramki do innych sieci) |
| `disconnect` | własna | Rozłącz |
| `quit` | własna | Zakończ program |
| `close` | własna | Zamknij |
| `message` | `comments` | Wiadomość, rozmowa |
| `favorite` | własna | Ulubione |
| `search` | `search` | Szukaj |
| `block` | `cancel` | Zablokuj |
| `refresh` | `refresh` | Odśwież |
| `edit` | własna | Zmień, edytuj |
| `copy` | własna | Kopiuj |
| `delete` | `full-trash` | Usuń |
| `up` | `up` | W górę |
| `down` | `down` | W dół |
| `open` | `opened-folder` | Otwórz |
| `save` | własna | Zapisz |
| `help` | `faq` | Pomoc |
| `about` | `about` | O programie |
| `addons` | `puzzle` | Dodatki i wtyczki |
| `privacy` | `privacy` | Prywatność, lista zablokowanych |
| `notice-info` | `info` | Komunikat: informacja |
| `notice-warning` | własna | Komunikat: ostrzeżenie |
| `notice-error` | `high-priority` | Komunikat: błąd |
| `notice-wait` | własna | Komunikat: trwa działanie |
| `notice-secure` | `lock` | Komunikat: połączenie szyfrowane, certyfikat |
| `notice-ok` | `ok` | Komunikat: gotowe |
| `account-add` | `manager` + `plus` | Dodaj konto |
| `advanced` | `support` | Zaawansowane |
| `command` | `flash-on` | Komendy (Ad-Hoc) |
| `transfers` | `up` + `down` | Transfery plików |
| `avatar` | `portrait-mode` | Awatar |
| `system-look` | `template` | Wygląd systemowy |
| `room-add` | `conference-call` + `plus` | Utwórz (nowy pokój) |
| `room-list` | `list` | Lista (pokoi) |
| `sort` | `alphabetical-sorting-az` | Sortowanie |
| `group-add` | `folder` + `plus` | Dodaj grupę |
| `collapse` | własna | Zwiń i rozwiń grupy |
| `import-export` | `import` + `export` | Import i eksport |
| `mark-read` | `checkmark` ×2 | Oznacz jako przeczytane |
| `reopen` | `undo` | Przywróć zamknięte |
| `timer` | `alarm-clock` | Ustawienia: automatyka |
| `language` | własna | Ustawienia: język |
| `notify` | własna | Powiadomienia |
| `keyboard` | własna | Skróty klawiaturowe |
| `link` | `link` | Powiązania, odnośniki |
| `account` | `businessman` | Konto |
| `proxy` | `org-unit` | Proxy, sieć |
| `skin` | własna | Skórki |
| `sound` | `speaker` | Dźwięki |
| `settings-basic` | własna | Ustawienia: podstawowe (32 px) |
| `settings-accounts` | `collaboration` | Ustawienia: obsługa kont (32 px) |
| `settings-look` | własna | Ustawienia: wygląd (32 px) |
| `microphone` | własna | Nagranie wiadomości głosowej, mikrofon w rozmowie |

## Znaki jednobarwne (`glyph/`) – Phosphor Icons, odmiana Duotone (MIT)

Na kolorowym tle (kółka dzwonienia i rozmowy, przyciski akcentu na telefonie, „Zamknij” ramki) kolorowa ikona
ginie, dlatego te akcje mają też znak rysowany jako maska: zmienna `--hk-glyph-<nazwa>`, atrybut `data-glyph` obok
`data-icon`. Gdy skórka podmienia ikonę, znaku nie ma i używana jest jej ikona.
Źródło: <https://phosphoricons.com>, npm `@phosphor-icons/core` 2.1.1, `glyph/LICENSE-phosphor`; `microphone` własny.

| Znak | Phosphor |
|---|---|
| `call` | `phone` |
| `call-video` | `video-camera` |
| `call-end` | `phone-disconnect` |
| `mic-off` | `microphone-slash` |
| `microphone` | własny |
| `camera-off` | `video-camera-slash` |
| `sound` | `speaker-high` |
| `close` | `x` |
| `contact-add` | `user-plus` |
| `room-add` | `plus-circle` |
| `rooms` | `users-three` |
| `save` | `floppy-disk` |
| `search` | `magnifying-glass` |
| `avatar` | `user-circle` |
| `block` | `prohibit` |
| `group-add` | `folder-simple-plus` |
| `notify` | `bell` |
