---
name: release-hosting
description: Publikacja paczek wydania Hejka IM i dodatków na darmowym hostingu (gofile.io, folder na wydanie + podfolder dodatki/), sumy SHA256 i lokalna kopia w ~/Nextcloud/Hejka-IM-wydania/. Używaj, gdy użytkownik prosi o wrzucenie wydania lub dodatku do pobrania.
disable-model-invocation: true
---

# Publikacja wydania (gofile.io)

Repo jest tylko lokalne (bez GitHuba) – paczki trafiają na gofile.io. Wysyłaj tylko na wyraźną prośbę.

1. **Lokalna kopia:** `~/Nextcloud/Hejka-IM-wydania/<wersja>/` – paczki z `target/dist/`, `SHA256SUMS`,
   `dodatki/` + `SHA256SUMS-dodatki`. Nazwy APK z architekturą (np. `…_android-arm.apk`, `…_android-x86_64.apk`).
2. **Wysyłka (konto gościa):**
   - pierwszy, mały plik bez autoryzacji na `https://upload.gofile.io/uploadfile` → z odpowiedzi `guestToken` i `parentFolder`;
   - kolejne pliki z `Authorization: Bearer <token>` i `--form-string folderId=<id>`;
   - podfolder: `POST https://api.gofile.io/contents/createFolder` (`parentFolderId`, `folderName=dodatki`).
3. **Weryfikacja:** porównaj md5 i rozmiar z odpowiedzi z lokalnymi plikami (skrypt ma to sprawdzać).
4. **Zapis:** token i **każdą** odpowiedź wysyłki (identyfikatory plików) do `<wersja>/GOFILE.txt` z `chmod 600`.
   Bez identyfikatorów nie da się potem usunąć złego pliku (listing folderu wymaga konta premium).
   Tokenu nie wypisuj w odpowiedzi ani w logach.
5. Poprawka pliku już wysłanego: wyślij nowy obok (+ `.sha256`) i opisz, który jest dobry.
6. Podaj użytkownikowi linki `https://gofile.io/d/<kod>` folderu wydania i `dodatki/`; zapisz je w pamięci (wydania).

Inne hosty (gdy gofile nie działa): temp.sh (3 dni, przyjmuje .apk), filebin.net (~6 dni, odrzuca .apk).
catbox.moe nie działa u użytkownika (DNS).
