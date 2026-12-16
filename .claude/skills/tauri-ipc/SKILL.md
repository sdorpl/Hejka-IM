---
name: tauri-ipc
description: Dodawanie i zmiana komend Tauri (app/src/ <-> app/ui/*.js). Używaj przy każdej nowej komendzie IPC, zdarzeniu mostu lub zmianie kontraktu między Rustem a JS.
---

# Komendy Tauri IPC (`app/src/` ↔ `app/ui/`)

1. **Granica danych:** każda nowa komenda Tauri, pole modelu lub wiadomość mostu musi mieć walidację wejścia po stronie Rusta (`app/src/`).
2. **Obsługa błędów:** zwracaj `Result<T, String>` (lub własny typ błędu), bez `.unwrap()` / `.expect()` na danych z UI.
3. **Test obowiązkowy:** w tym samym commicie dodaj test jednostkowy weryfikujący walidację i obsługę błędnych danych wejściowych.
4. **Uprawnienia:** sprawdź `app/capabilities/`, jeśli komenda wymaga nowych uprawnień.
5. **Weryfikacja:**
   ```bash
   cargo test -p hejka-app <nazwa_testu>
   ```
