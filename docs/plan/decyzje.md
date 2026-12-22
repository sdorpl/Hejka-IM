# Decyzje (2026-12-06, pierwsza sesja)

Spis etapów: [PLAN.md](../PLAN.md)

- Pisane od zera. AQQ-RS służy za wzór i źródło wiedzy, nie za bazę kodu.
- Nazwa wszędzie: Hejka IM. Skrzynki `hejka-*`, binarka `hejka-im`, katalog danych `hejka-im`.
- Licencja GPL-3.0. Repo lokalne, bez `origin`.
- Stos: Rust + Tauri 2 (UI w HTML/CSS/JS), XMPP na `tokio-xmpp` + `xmpp-parsers` (MPL-2.0, zgodne z GPL-3.0).
  Tauri wybrano, bo skórki w HTML/CSS są najprostsze dla społeczności, a jeden kod działa na Linuksie, Windows
  i Androidzie.
- Wzorzec zachowania: AQQ 3.0.2.82. Wygląd: Standard „2.6-modern” z AQQ-RS.
- Zgodność z kompozycjami i skórkami AQQ nie jest wymagana, Hejka IM ma własny format skórek. Format wtyczek DLL
  AQQ też nie jest wymagany, wtyczki mają działać na każdej platformie.
- Gadu-Gadu dopiero po osiągnięciu zgodności XMPP (etap 9).
- Materiały analizy czytamy w miejscu, z `../AQQ-RS/target/analysis/`.
