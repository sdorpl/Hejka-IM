---
name: mobile-shared-ui
description: Wspólne UI dla desktopu (Linux, Windows, macOS) i Androida w app/ui/ oraz różnice platform w Tauri 2 (app/src/platform.rs, app/capabilities/). Używaj przy zmianach layoutu, nawigacji, responsywności, okien i uprawnień.
---

# Wspólne UI Desktop + Android

Wzorce okien, wspólne funkcje i kolory: skill `ui-dev`. Tu tylko telefon i różnice platform.

## Platformy (Tauri 2)

- `crates/` bez zależności od OS; różnice okien i platform tylko w `app/src/platform.rs`.
- Uprawnienia Tauri: `app/capabilities/`. Kod Androida (Kotlin): `packaging/android/*.kt`.
- Desktop ma wiele okien, Android jedno – okna to „widoki” na stosie (`views_*` w rdzeniu). JS sprawdza tryb
  okna, nie zakłada multi-window. Systemowe Wstecz = `window.__hejkaBack()`.
- Nawigacja widoków tylko w `app/ui/views.js` (wczytywany przed `common.js`): w stronie `HejkaView` (`inFrame`,
  `tell`, `ownBar`, `snackAfterClose`, `onBack`, `back`, `writeFresh`), w oknie głównym `HejkaViews.host`.
  Bez nowych `window.parent.*` i `postMessage` w plikach okien.
- Szablony: Lit (`<script type="module" src="lit.js">` przed skryptem okna, `Lit.html` + `Lit.render` do DOM okna,
  bez Shadow DOM i `unsafeHTML`). **Obowiązkowo w każdym nowym oknie i widoku** (zasada z `CLAUDE.md`); `h()` tylko
  w starych oknach do czasu ich przepisania (lista w `docs/plan/12d-widoki-telefonu.md`, R8).
- Kompilacja: `cargo check -p hejka-app`.

## Nowe UI telefonu (decyzje użytkownika – nie pytaj ponownie)

- Nowe układy telefonu **wyłącznie** pod `html.touch-modern` (opcja `touch.modern`, domyślnie wyłączona).
  Domyślne UI telefonu i wygląd na PC bez zmian.
- Pasek widoków na dole; menu kompaktowe jako rozwijane sekcje; bez „pociągnij, by odświeżyć”
  na liście kontaktów (mają je tylko widoki wtyczek z `refresh`, `Hejka.touch.pull`);
  przesunięcie kontaktu w prawo = Napisz, w lewo = wizytówka.
- Ustawienia na telefonie zapisują się od razu (bez OK/Zastosuj). Wstecz na dnie stosu = ekran główny,
  połączenie zostaje; wyjście tylko przez „Zakończ”.
- „Czaty” = przełącznik „Moje | Przeglądaj”; archiwum = jedna przewijana historia z nagłówkami dat.
- Plan przepisania widoków: `docs/plan/12d-widoki-telefonu.md`. Komponenty układu telefonu (R0): `app/ui/mobile.js` (`Hejka.m`:
  `view`/`push`/`pop`, `list`, `primary`, `ask`, `snackbar`; R1: `form` – K4, `pickContact` – K6, `layer`;
  kreator K8 w `forms.js`) + `mobile.css` (dołączony w każdym oknie – pytania `Hejka.ask` są arkuszami); okno dołącza oba pliki i buduje układ
  w `mobileLayout()` przez `Hejka.m.whenActive(...)`. Zrzuty: scenariusz `telefon-widoki`.

## Zasady

1. Jedna baza `app/ui/` – bez osobnych widoków HTML/JS dla Androida; responsywny CSS, safe-area, klasy platformowe.
2. Cele dotyku min. 44 px; nic tylko pod `:hover` lub prawym przyciskiem (akcje kontekstowe także pod dotyk).
3. W ramkach widoków CSP blokuje inline `<style>` – style w plikach CSS.
4. Testy po zmianie:
   - Desktop: `tools/screenshots.sh <scenariusz>` (skill `screenshots`; scenariusze telefonu np. `telefon`, `telefon-okna`).
   - Android: emulator x86_64 – skill `phone-testing`.
