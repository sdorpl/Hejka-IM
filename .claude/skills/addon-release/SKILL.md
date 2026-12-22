---
name: addon-release
description: Pakowanie i wydawanie dodatków Hejka IM (.hjk) – przykłady, skórki, GG, IRC, EMLAN, Discord – razem z wydaniem programu albo osobno. Używaj przy budowaniu paczek .hjk, podbijaniu wersji dodatku i wrzucaniu ich do folderu dodatki/.
---

# Wydanie dodatku (`.hjk`)

1. **Manifest `addon.json`** (opis: `docs/DODATKI.md`): `format`, `kind`, `id`, `name`, `version` (≤ 32 znaki).
   Podbij `version` przed wydaniem; nazwa paczki: `<id>-<wersja>.hjk`.
2. **Zgodność z programem:** jeśli dodatek używa funkcji nowszej wersji programu, sprawdza `host.version`
   w zdarzeniu `start` i działa łagodnie na starszym (opis w `../Hejka-IM-SDK/docs/WTYCZKI.md`). W notce wydania napisz,
   od której wersji programu działa nowa funkcja.
3. **Budowa:**
   - Zwykły katalog dodatku: `python3 -I tools/pack-addon.py <katalog> <id>-<wersja>.hjk`.
   - Dodatki sieci: GG – `../Hejka-GG/tools/build.sh <paczka.hjk>`, `tools/build-irc.sh`, `tools/build-emlan.sh`; Discord
     z `../Hejka-Discord`. Po budowie cofnij podbity `Cargo.lock` w repo dodatku. Commit dodatku – w jego repo.
4. **Test:** zainstaluj paczkę z pliku w oknie Dodatki na programie w wersji, z którą wydajesz
   (`tools/screenshots.sh --addon ../Hejka-GG` albo scenariusz `siec-wtyczki`, emulator – skill `phone-testing`).
   Sprawdzenie na konkretnym wydaniu: rozpakuj jego tar.gz do `/tmp` i podaj binarkę jako argument `tools/screenshots.sh`.
5. **Publikacja:** do folderu `dodatki/` wydania (skill `release-hosting`): paczka + `<paczka>.sha256`;
   dopisz wiersz do lokalnego `SHA256SUMS-dodatki`. Przy wydaniu programu folder `dodatki/` zawiera przykłady
   z poprzedniego wydania + najnowsze wersje dodatków sieci.
6. Nie commituj paczek `.hjk` do repozytorium programu (leżą w katalogu wydań).
