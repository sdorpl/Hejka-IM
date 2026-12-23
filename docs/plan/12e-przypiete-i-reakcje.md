# 12e – przypięte pokoje i widżet reakcji ◐ (zlecenie użytkownika 2026-12-23)

Spis etapów: [PLAN.md](../PLAN.md)

Makieta (klikalna, komputer i telefon): `docs/projekt/przypiete-i-reakcje.html`.

**Decyzje**

- ✅ Użytkownik, 2026-12-23: wariant **A2** – grupa „Przypięte” na górze listy kontaktów i pełny pasek pięciu reakcji
  przy dymku.
- Przyjęte propozycje z makiety (użytkownik nie wskazał inaczej): przypinać można pokoje i kontakty; licznik kanałów
  sieci – wszystkie nowe, wzmianki na czerwono, wyciszone bez licznika; reakcje w pokojach XMPP – osobny punkt później;
  telefon – mały widżet przy ostatniej odebranej wiadomości.

**P – przypięte** ✅ (2026-12-23)

- ✅ P1 Rdzeń: `Settings::pinned` (konto, adres, pokój czy kontakt, ostatnio znana nazwa; do 50, kolejność użytkownika)
  i `pinned_collapsed`; komendy `pinned_list`, `pinned_set`, `pinned_move`, `pinned_collapse` (`app/src/pinned.rs`).
  Nie `favorite_rooms`: ta lista jest wspólna dla kont i zapisuje się jako zakładki na serwerach XMPP (XEP-0402), więc
  kanały Discorda trafiłyby na serwer XMPP. Usunięcie konta zabiera jego przypięte.
- ✅ P2 „Przypnij” / „Odepnij”: „⋯” i menu „Pokój” w nagłówku rozmowy, menu kontaktu, menu pokoju i kanału w „Czaty”,
  „Moje”, drzewie kanałów i szufladzie. Bez rozmów prywatnych z pokoju i konferencji z zaproszenia – nie ma do czego wracać.
- ✅ P3 Widok (`app/ui/pinned.js`, Lit, wspólny dla komputera i telefonu): nazwa, serwer i sieć, licznik.
- ✅ P4 Otwarcie jednym kliknięciem (`recent_open`); konto rozłączone albo kanał usunięty – wiersz przygaszony.
- ✅ P5 Kolejność: przeciąganie myszą, Alt+↑/↓, menu („Przenieś wyżej/niżej”, także telefon); zwinięcie zapamiętane.

**R – widżet reakcji** ✅ (2026-12-23)

- ✅ R1 Komputer: pasek `chat-quick.js` z pięcioma reakcjami przy samej treści wiadomości, także w skórkach z wierszem na
  całą szerokość; bez miejsca – nad prawym rogiem. „Popraw” i „Wycofaj” zostają przy własnych wiadomościach.
- ✖ R2 Nowy interfejs telefonu: widżet pod ostatnią odebraną wiadomością – był w 0.9.24, usunięty na zlecenie
  użytkownika 2026-12-23; zastąpił go R5.
- ✅ R3 Klawiatura: Alt+R – pasek przy ostatniej odebranej, strzałki, Enter, Esc.
- ✅ R4 Tylko tam, gdzie reakcje działają (`reactable`).
- ✅ R5 „☺+” zawsze widoczne w każdym dymku (komputer i telefon), większe; na telefonie większe też same reakcje
  (zlecenie użytkownika 2026-12-23). ☐ Sprawdzenie na telefonie.

**Zostało**

- ✅ Reakcje w pokojach XMPP (XEP-0444 w MUC; 2026-12-23, etap 8b część D).
- ◐ Sprawdzenie na telefonie i z prawdziwym kontem Discord: ✅ „Przypnij” w menu kanału, widżet reakcji widoczny (usunięty, R5);
  ☐ samo przypięcie, grupa „Przypięte”, wysłanie reakcji.
