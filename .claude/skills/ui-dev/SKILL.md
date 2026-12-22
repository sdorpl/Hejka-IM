---
name: ui-dev
description: Budowanie i zmiana okien, widoków i stylów Hejka IM w app/ui/ – wzorcowe pliki, wspólne funkcje, zmienne kolorów, lista kroków dla nowego okna. Używaj przed pierwszą zmianą w app/ui/*.html, *.js lub *.css. Układ telefonu i różnice platform – mobile-shared-ui, komendy Rust – tauri-ipc.
---

# Okna i widoki (`app/ui/`)

Mapa zamiast odkrywania od nowa. Numery linii się zmieniają – szukaj nazw przez `rg`, nie czytaj całych
`chat.js`, `main.js`, `common.js` ani `main.css`.

## Wzór do naśladowania

- **Okno z listą:** `blocked.html` + `blocked.js` (Lit, `tr()`, układ telefonu `mobileLayout()`). Wiersze z przyciskami: `omemo.js`.
- **Okno w całości z Lit:** `ringing.js` + `ringing.css`.
- **Skrypty w HTML, w tej kolejności:** `i18n.js`, `views.js` (`defer`), `<script type="module" src="lit.js">`
  (przed `common.js`, który używa Lit), `common.js`, `mobile.js`, skrypt okna (`defer`). Arkusze: `main.css`, arkusz okna, `mobile.css`.
- **Reguły telefonu okna** (`.mobile`, `.touch-modern`) wpisuj do `mobile.css`, w sekcji pliku okna, nie do arkusza okna.
  Ogólny selektor (`#bar`, `#list`, `.side`) zawęź: `.mobile:where([data-hk-window="okno"]) #bar` – `:where` nie zmienia wagi.
- Jedna funkcja `render()` rysuje cały szablon ze stanu `view`; zdarzenie zmienia stan i woła `render()`.
  Listy przez `repeat` z trwałym kluczem (identyfikator, nie indeks). Kontener w HTML ma być pusty – Lit go nie czyści – i nie wolno mieszać w nim `replaceChildren` z `render`.
- Pojedynczy element poza widokiem (warstwa, pasek): `Hejka.node(html`…`)`. `h()` tylko dla drobnych części szablonów skórek.

## Gotowe części (nie pisz własnych)

| Potrzeba | Użyj |
|---|---|
| Komenda, zdarzenie, element | `Hejka.invoke`, `Hejka.listen`, `Hejka.$` |
| Błąd lub komunikat w oknie | `.catch(notice)` / `Hejka.notice` |
| Pytanie z polami, potwierdzenie | `Hejka.ask({title, fields, validate})`, `Hejka.confirm` |
| Menu kontekstowe, arkusz | `Hejka.popup(items, x, y)`, `Hejka.sheet` |
| Czas, awatar, nazwa konta | `Hejka.time` / `smartDate`, `avatarNode` / `fillAvatar`, `accountName` |
| Telefon: lista, akcja główna, komunikat z „Cofnij” | `Hejka.m.list`, `.primary`, `.snackbar` |
| Element skórki (kontakt, wiadomość, pokój…) | `Hejka.fragment()` – to kontrakt skórek, nie przepisuj na Lit |

## Wygląd

- Kolory tylko ze zmiennych `--hk-*` (`:root` w `main.css`): `bg`, `bg-deep`, `card`, `card-border`, `line`, `fg`, `muted`,
  `dim`, `accent`, `accent-muted`, `error`, `link`, `hover`, `pick`, `backdrop`. Kolor wpisany na stałe psuje skórki
  i jasny motyw systemowy (`system.css`). Nowa zmienna = wartość także w `system.css` i w kontrakcie skórek.
- Czcionka: `font: inherit` lub `--hk-font`. Odstępy wpisuje się w px – weź wartości z sąsiedniego okna.
- Wspólne klasy: `.button`, `.buttons`, `.row`, `.pick-list`, `.error`, `.empty`, w dialogach `label.check`.
- CSP blokuje style w kodzie i `<style>` – tylko pliki CSS i klasy (`classMap`).

## Teksty

- W JS każdy napis przez `tr("…{pole}…", { pole })`, liczby przez `trn`; klucz to dosłowny napis. W HTML zwykły polski tekst.
  Szczegóły: `docs/TLUMACZENIA.md`. Nazwa programu zawsze „Hejka IM”, bez odmiany.

## Zanim uznasz okno za gotowe

- Stany: wczytywanie, pusto, błąd, brak konta lub połączenia, bardzo długi tekst, dużo pozycji.
- Klawiatura: Enter i Esc, widoczny fokus, sensowna kolejność; ikona bez napisu ma `title` i `aria-label`.
- Ruch oszczędny i wyłączany przez `prefers-reduced-motion`.
- Najmniejszy rozmiar okna, wygląd systemowy jasny, tryb telefonu (jeśli okno tam jest).

## Nowe okno – kroki

1. Pliki `app/ui/<nazwa>.{html,js,css}` z `data-hk-window="<nazwa>"` w `<html>`.
2. Otwieranie w Ruście: wpis w `WINDOWS` (`app/src/services.rs`) albo własna komenda z `platform::Win` (wzór: `open_omemo`
   w `app/src/omemo.rs`); ramka w `app/src/platform.rs`.
3. Uprawnienia: `app/capabilities/default.json`, a dla okna z własną ramką także `frame.json`.
4. Kontrakt: `windows` w `app/ui/skin-contract.json`, potem `python3 -I tools/skin-contract-doc.py`.
5. Scenariusz w `tools/screenshots.sh`.

## Sprawdzanie, od najtańszego

1. `python3 -I tools/i18n.py check`; po zmianie kontraktu `python3 -I tools/skin-contract-doc.py --check` (nie ma go w bramce).
2. `cargo test -p hejka-app every_window_loads_i18n_first`, a przy nowym oknie także `window_frames_follow_the_pattern`.
3. Widoki wtyczek (`plugin-view.js`): `tools/view-preview/shot.sh` – bez budowania programu.
4. Skill `sprawdz-okno` raz, po zebraniu wszystkich poprawek – nie po każdej zmianie w CSS.
