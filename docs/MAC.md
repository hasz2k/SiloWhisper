# macOS: zadanie dla v0.4.0 (archiwum)

> Dotyczy v0.4.0, wydanej 2026-12-05. Bieżące zadania są w `docs/PLAN.md` i `docs/HANDOFF.md`.
> Kroki 1–4 niżej nadal opisują, jak sprawdzić kod i zbudować dmg; przy 0.4.5 zmień tylko gałąź i numer wersji.

> **ZROBIONE 2026-12-05.** Test i dmg 0.4.0 gotowe, wyniki i SHA-256 w `docs/HANDOFF.md`.
> Na Macu nie ma nic do zrobienia, chyba że kod zmieni się przed wydaniem
> (wtedy powtórz kroki 1–4 i podmień sumę w `docs/HANDOFF.md`).

Dla Claude na Macu (Apple Silicon). Cel: sprawdzić gałąź `feat/v0.4.0` na macOS
i zbudować `ai-transkrypt_0.4.0_aarch64.dmg`. **Nie rób wydania, tagu ani merge do `main`.**
Wydanie v0.4.0 pójdzie później naraz z paczkami z Linuxa i Windows.

## Stan na 2026-12-05
- Linux: paczki 0.4.0 zbudowane (deb, rpm, AppImage, pacman, tar.gz).
- Windows: działa na Windows 10 (transkrypcja na GPU, nagrywanie WASAPI, asystent AI), instalator zbudowany.
- macOS: ostatni test użytkownika 2026-12-03 (nagrywanie, transkrypcja, asystent AI działały).
  Od tamtej pory zmiany dotyczą głównie Windows, ale część trafia też na Maca (lista niżej).

## Co się zmieniło od testu na Macu (b5e4eca → teraz)
- `capture.rs`, `system.rs`: nowe gałęzie `#[cfg(target_os = "windows")]`. macOS powinien działać jak wcześniej,
  ale warunki `cfg` zostały przepisane, więc sprawdź pamięć RAM/VRAM na ekranie wyboru modeli.
- `App.tsx`, `i18n.ts`: przy pierwszej transkrypcji pod paskiem postępu pokazuje się komunikat,
  że pierwsza transkrypcja trwa dłużej (sterownik przygotowuje kod GPU). Pokazuje się na wszystkich systemach.
- `diagnostics.rs`: nowe pola dla Windows.
- `README.md`: opis 0.4.0 i instrukcja dla macOS.

## Krok 1: pobierz kod
```
git switch feat/v0.4.0
git pull --ff-only
npm ci
bash scripts/fetch-llama.sh
bash scripts/build-diarize.sh
```
Jeśli `pull` zgłosi błąd, zatrzymaj się. Nie używaj `--force`.

## Krok 2: sprawdzenie kodu
```
npm run build
cd src-tauri && cargo test && cd ..
```
Oba muszą przejść.

## Krok 3: test w trybie deweloperskim (`npm run tauri dev`) — zrobione
Użytkownik klika, Ty prowadzisz i zapisujesz wyniki.
- [x] Baner pokazuje wersję 0.4.0.
- [x] Ekran wyboru modeli: pokazuje sensowną ilość pamięci (na Apple Silicon RAM jest wspólny z GPU).
- [x] Transkrypcja pliku na Metal, np. `small`.
- [x] Komunikat o wolniejszej pierwszej transkrypcji: pojawia się przy pierwszej, znika przy kolejnych.
      Oceń, czy jego treść pasuje do macOS. Jeśli nie, zaproponuj użytkownikowi zmianę tekstu, nie zmieniaj sam.
- [x] Nagrywanie dźwięku systemowego (ScreenCaptureKit) i transkrypcja nagrania.
- [x] Asystent AI (llama-server na Metal): streszczenie działa i można je przerwać.
- [x] Eksport TXT, SRT, VTT i PDF (polskie znaki w PDF).
- [x] Raport diagnostyczny kopiuje się poprawnie.

## Krok 4: paczka
```
MACOSX_DEPLOYMENT_TARGET=13.0 CMAKE_OSX_DEPLOYMENT_TARGET=13.0 npm run tauri build
```
dmg będzie w `src-tauri/target/release/bundle/dmg/ai-transkrypt_0.4.0_aarch64.dmg`.
- [x] Zamontuj dmg, przeciągnij aplikację do `/Applications`, uruchom `xattr -cr /Applications/ai-transkrypt.app`.
- [x] Zainstalowana aplikacja: transkrypcja, nagrywanie i asystent AI działają tak samo jak w trybie deweloperskim.
- [x] Podaj użytkownikowi ścieżkę do dmg i sumę `shasum -a 256`.

## Na koniec
- Popraw błędy tylko na tej gałęzi, w osobnych commitach (po angielsku), i wypchnij je.
- Dopisz wynik w `docs/HANDOFF.md` (co działa, co nie, suma SHA-256 dmg) i wypchnij.
- Jeśli zmienisz biblioteki JS, zaktualizuj `package-lock.json` i `pnpm-lock.yaml`.
- Plik dmg nie trafia do repo. Użytkownik przeniesie go sam.
