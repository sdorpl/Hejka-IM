---
name: theme-skin-dev
description: Praca nad skórkami (.hjk), kontraktem skórek i crates/hejka-theme/. Używaj przy zmianach w motywach, podglądach i dokumentacji skórek.
---

# Skórki i motywy (`hejka-theme`)

- **Testy w trakcie pracy:**
  ```bash
  cargo test -p hejka-theme
  ```
- **Podglądy i kontrakt skórek:**
  - `tools/skin-previews.sh` – generowanie podglądów skórek.
  - `tools/skin-contract-doc.py` – dokumentacja kontraktu skórek.
- **Zasady bezpieczeństwa:**
  - Skórki i kompozycje są danymi obcymi – wymagają walidacji i limitów.
  - Treści w HTML kompozycji zawsze ze znakami ucieczki; bez `eval`.
  - Awaria skórki/kompozycji nie może zamykać okna aplikacji.
- Po zmianach w wyglądzie sprawdź zrzut ekranu wybranego okna (`tools/screenshots.sh <scenariusz>`).
