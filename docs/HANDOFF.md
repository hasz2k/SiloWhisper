# Stan prac nad 0.4.5

Przeczytaj to na początku sesji, zaktualizuj na końcu.
Plan i lista kroków: `docs/PLAN.md`. Jak pracować na trzech systemach: `docs/WORKFLOW.md`.

## NOWE 2026-12-10: zmiana nazwy na SiloWhisper — test aktualizacji (Linux, potem macOS)

Aplikacja nazywa się teraz **SiloWhisper** (dawniej AI-transkrypt). Projekt: `docs/superpowers/specs/2026-12-10-rename-silowhisper-design.md`,
plan: `docs/superpowers/plans/2026-12-10-rename-silowhisper.md` (to jest zadanie 5 z planu).
Zmieniono tylko to, co widać: `productName` i tytuł okna (`tauri.conf.json`), nagłówki (`i18n.ts`), README i linki.
**Celowo NIE zmieniono** `identifier` (`pl.hasz2k.ai-transkrypt`), kluczy `localStorage`, nazw crate'ów ani sidecara.
Dzięki temu modele i ustawienia z v0.4.0 mają zostać. To trzeba teraz potwierdzić na prawdziwej instalacji.
Repozytorium na GitHubie nadal nazywa się `AI-transkrypt`. Zmiana nazwy repozytorium czeka na zgodę użytkownika, więc nie rób jej.

### macOS: co zrobić (Claude na Macu prowadzi, użytkownik klika)
Nie rób wydania, tagu ani merge do `main`.
1. Kod: `git fetch && git switch feat/v0.4.5 && git pull --ff-only && npm ci && bash scripts/fetch-llama.sh`.
2. Sprawdzenie: `npm run build` oraz `cd src-tauri && cargo test && cd ..`. Oba muszą przejść.
3. Paczka: `MACOSX_DEPLOYMENT_TARGET=13.0 CMAKE_OSX_DEPLOYMENT_TARGET=13.0 npm run tauri build`.
   Oczekiwany plik: `src-tauri/target/release/bundle/dmg/SiloWhisper_0.4.0_aarch64.dmg` (wersja nie jest jeszcze podbita).
   Zapisz dokładną nazwę pliku i nazwę `.app` w środku.
4. Warunek wstępny: w `/Applications` jest stara `ai-transkrypt.app` (v0.4.0) z pobranym co najmniej jednym modelem.
   Jeśli jej nie ma, zainstaluj `ai-transkrypt_0.4.0_aarch64.dmg` z wydania v0.4.0, pobierz model `tiny` i zamknij aplikację.
5. Zainstaluj nowy dmg (`SiloWhisper.app` do `/Applications`, potem `xattr -cr /Applications/SiloWhisper.app`) i uruchom. Sprawdź:
   - [ ] W Docku, na pasku menu i w tytule okna widać „SiloWhisper”.
   - [ ] Pobrany wcześniej model jest na liście bez ponownego pobierania.
   - [ ] Kreator pierwszego uruchomienia się NIE pokazuje, a wybrany model i język interfejsu zostały (dane w `localStorage`).
   - [ ] Transkrypcja pliku działa.
   - [ ] Nagrywanie dźwięku systemowego działa. Uprawnienie „Nagrywanie ekranu i dźwięku” może trzeba nadać od nowa,
         bo zmieniła się nazwa `.app`. Zapisz, czy było potrzebne.
   - [ ] W `/Applications` są teraz dwie aplikacje (`ai-transkrypt.app` i `SiloWhisper.app`)? Zapisz to. Starą można usunąć
         dopiero po sprawdzeniu powyższych punktów. Po usunięciu uruchom SiloWhisper jeszcze raz: model ma nadal być widoczny.
6. Wyniki zapisz w tej sekcji (✅/❌ przy każdym punkcie plus uwagi), zrób commit `docs: macOS SiloWhisper upgrade test results` i `git push`.
   Jeśli coś nie działa, nie poprawiaj kodu sam: opisz objaw i wróć do użytkownika.

### Linux: wyniki
- (do uzupełnienia)

## Gdzie jesteśmy (2026-12-05)
- v0.4.0 wydane (tag `v0.4.0`, `main`). Gałąź `feat/v0.4.0` usunięta.
- Gałąź robocza: `feat/v0.4.5`, utworzona z `main`.
- Etap: krok 1 (znaczniki czasu słów), Linux 🔨.
  - Zrobione 2026-12-05: `TranscriptSegment.words` (`TranscriptWord`: start_ms, end_ms, text, p) w `transcribe.rs`,
    składanie tokenów w słowa (`group_words`, bajty łączone przed UTF-8) i `collect_segments`.
  - Napisy SRT/VTT: segmenty dłuższe niż 84 znaki są dzielone według czasów słów (`subtitle_cues` w `export.rs`).
  - Testy: `cargo test` 36 OK. Test na prawdziwym modelu (`small`, polskie nagranie) jest oznaczony `#[ignore]`:
    `AI_TRANSKRYPT_TEST_MODEL=<ggml-small.bin> AI_TRANSKRYPT_TEST_WAV=<plik.wav> cargo test real_model -- --ignored --nocapture`
  - Zostało na Linuxie: test w `npm run tauri dev` (transkrypcja, eksport SRT/VTT długiego nagrania), potem ✅ w `docs/PLAN.md`.

## Stan systemów
| System | Co teraz |
|---|---|
| Linux | krok 1: test w aplikacji, potem krok 2 (słownik nazw) |
| macOS | test aktualizacji do SiloWhisper (sekcja „NOWE 2026-12-10” wyżej), po teście Linuxa |
| Windows | nic do zrobienia. Czeka jak macOS. Zaległe: test mikrofonu i Windows 11 (`docs/WINDOWS.md`) |

## Znane problemy
- Windows: za długa ścieżka przy budowaniu. Rozwiązanie: `CARGO_TARGET_DIR=C:\t`.
- Windows: mikrofon i Windows 11 nie były jeszcze testowane.
- macOS: `hdiutil create` raz zgłosił „Resource busy” przy tworzeniu dmg.
  Ponowienie `npm run tauri build -- --bundles dmg` pomogło.
- Workflow `build-macos.yml` w GitHub Actions nie działa od 2026-11-30. dmg budujemy lokalnie na Macu.

## Historia
- v0.4.0 (2026-12-05): Linux, macOS (M1) i Windows 10 przetestowane. Wyniki z Maca i sumy SHA-256 są w historii gita
  tego pliku (commit `c42de99`).
