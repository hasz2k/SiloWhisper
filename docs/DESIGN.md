# Nowy wygląd SiloWhisper: wariant B (decyzja 2026-12-20)

Właściciel wybrał **wariant B: morski i pomarańczowy** (propozycja wtyczki `ui-ux-pro-max`). Od tej wersji ten wygląd
obowiązuje na **macOS, Linuksie i Windows**. Projekt graficzny (płótno, prywatne): https://claude.ai/artifact/U4GRZdaTyq8aTqiwmgHkqA
Źródła makiet: `docs/design/*.dc.html` (Main, Napisy, Ustawienia, Przyciski). To wzór wyglądu, nie kod do skopiowania.

## Kolory (tryb ciemny, `src/App.css` → `:root`)
| Token | Wartość | Użycie |
|---|---|---|
| `--bg` | `#0f172a` | tło okna |
| `--side` | `#0c1322` | pasek boczny |
| `--card` | `#111827` | karty |
| `--raised` | `#1e293b` | pola, przyciski zwykłe, aktywny segment |
| `--border` | `#334155` | ramki |
| `--text` | `#f8fafc` | tekst |
| `--dim` | `#cbd5e1` | tekst pomocniczy (kontrast ≥ 4,5:1) |
| `--primary` | `#0d9488` | przycisk główny, przełącznik wł. (tekst na nim czarny `#000`) |
| `--ptext` | `#5eead4` | aktywna pozycja menu, linki, postęp |
| `--soft` | `rgba(20,184,166,.15)` | tło aktywnej pozycji i informacji |
| `--rec` | `#ea580c` | Nagraj / Zatrzymaj (tekst czarny) |
| `--ok` / `--warn` | `#34d399` / `#fbbf24` | Gotowe / Wolniej |
| `--ring` | `#14b8a6` | obwódka fokusu z klawiatury (2 px, odstęp 2 px) |

## Czcionki
Plus Jakarta Sans 400/500/600/700 (tekst), JetBrains Mono (czasy). Program działa offline: czcionki dołączyć do paczki
(pliki woff2 w `src/assets`), nie ładować z Google Fonts. Tekst podstawowy 15 px, interlinia 1,5.

## Układ
- Pasek boczny 248 px: logo, menu (Transkrypcja, Napisy na żywo, Historia, Ustawienia), na dole karta silnika
  („Wszystko lokalnie, offline”, model i urządzenie) i karta licencji. Zastępuje przyciski w nagłówku.
- Transkrypcja: obok siebie „Upuść pliki” i „Nagraj” (wybór Mikrofon / Dźwięk systemu / Oba naraz jako segmenty);
  pod spodem pasek opcji (Język, przełączniki Mówcy i Wycinaj ciszę) z przyciskiem „Transkrybuj N plików” po prawej;
  kolejka z plakietkami stanu i paskiem postępu; tekst z przełącznikiem „Tekst / Z czasem”, Kopiuj, Eksport (menu), Asystent AI.
- Napisy na żywo: osobny ekran, duże napisy na prawie czarnym tle, oryginał mały nad tłumaczeniem, starsze linie wygaszone;
  informacja o zapasowym modelu i wczytywaniu jako pasek nad napisami; rozmiar napisów A/A/A; licznik i „Zatrzymaj”.
- Ustawienia: osobny ekran z kartami. Urządzenie jako lista wyboru z opisem czasu i plakietką (Zalecana, Wolniej);
  „Tylko procesor: wolniej; napisy na żywo mogą się opóźniać”. Lista modeli AI pokazuje **zapisany wybór**,
  a zapasowy model tylko w ostrzeżeniu pod nią (poprawka błędu 1 z HANDOFF „Windows: beta 0.5.1-180”).

## Przyciski i kontrolki
- Hierarchia: **główny** (wypełniony `--primary`, jeden na ekran), **zwykły** (`--raised` + ramka), **cichy** (bez tła;
  „Wyczyść” nie jest czerwony), **nagrywanie** (pigułka `--rec`). Czerwony/pomarańczowy tylko dla Nagraj i Zatrzymaj.
- Wysokość 44 px (min. 40 w paskach narzędzi), zaokrąglenie 10 px, przejście 150 ms, `prefers-reduced-motion` wyłącza animacje.
- „wł./wył.” w tekście zastępuje przełącznik (`role="switch"`, `aria-checked`); wybór jednej z opcji: segmenty (`aria-pressed`).
- Ikony SVG (styl Lucide), **bez emoji** w przyciskach i etykietach (dziś: 🎙, 🔊, 📝, 👥, 🕘, 🔑, ✨).
- Przyciski z samą ikoną mają `aria-label`.

## Kolejność wdrożenia (na Linuksie, potem test na Macu i Windows)
1. Tokeny kolorów i czcionki (offline) w `App.css`. 2. Przyciski, przełączniki, segmenty, plakietki, bez emoji.
3. Pasek boczny i ekrany (Transkrypcja, Napisy, Ustawienia, Historia). 4. Teksty pl/en/de w `src/i18n.ts` (`npm run test:i18n`).
5. Zrzuty ekranu na 3 systemach i porównanie z płótnem.
