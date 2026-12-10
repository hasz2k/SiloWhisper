# Plan rozwoju

Ustalone z użytkownikiem 2026-12-05, po wydaniu v0.4.0.
Gałąź robocza: `feat/v0.4.5`. Kolejność systemów: **Linux → macOS → Windows**.
Stan bieżący i to, kto co robi teraz, jest w `docs/HANDOFF.md`.

## v0.4.5: wszystko, czego brakowało w v0.4.0

Zaległość z v0.4.0 zamknięta 2026-12-10: nagrywanie z mikrofonu na macOS (cpal / CoreAudio, commit `1cee7ef`).
Teraz każdy system ma to, co miało działać w v0.4.0: dźwięk systemowy i mikrofon (osobno) na Linuxie, macOS i Windows.

Kolejność kroków wynika z zależności: najpierw to, na czym opierają się kolejne funkcje.

| # | Funkcja | Linux | macOS | Windows | Uwagi |
|---|---|---|---|---|---|
| 1 | Znaczniki czasu dla pojedynczych słów | 🔨 | ⬜ | ⬜ | whisper-rs `token_timestamps`; potrzebne w krokach 4 i 7. Linux: kod i testy gotowe, czeka na test w aplikacji |
| 2 | Słownik nazw i terminów (initial prompt) | ⬜ | ⬜ | ⬜ | pole w ustawieniach, zapamiętywane |
| 3 | Eksport DOCX | ⬜ | ⬜ | ⬜ | obok TXT/SRT/VTT/PDF, polskie znaki |
| 4 | Historia transkrypcji z wyszukiwaniem | ⬜ | ⬜ | ⬜ | lokalny SQLite z wyszukiwaniem pełnotekstowym (FTS) |
| 5 | Kolejka wielu plików | ⬜ | ⬜ | ⬜ | dodanie wielu plików lub folderu, przerwanie kolejki |
| 6 | Nagrywanie mikrofonu i dźwięku systemowego naraz | ⬜ | ⬜ | ⬜ | **osobny kod na każdy system**: PipeWire / ScreenCaptureKit / WASAPI |
| 7 | Rozpoznawanie mówców (diaryzacja) | ⬜ | ⬜ | ⬜ | lokalnie, bez Pythona; kandydat: sherpa-onnx |
| 8 | Auto-aktualizacje | ⬜ | ⬜ | ⬜ | Tauri updater z własną, darmową parą kluczy; na koniec |

Legenda: ⬜ nie zaczęte, 🔨 w trakcie, ✅ działa na tym systemie.

Każdy krok to osobne commity. Krok uznajemy za zrobiony na danym systemie, gdy działa w `npm run tauri dev`
i przechodzą `npm run build` oraz `cargo test`.

### Co robi każdy system
- **Linux** (główna maszyna): pisze kod kroków 1–8 jako pierwszy, z kodem wspólnym dla wszystkich systemów.
- **macOS**: po synchronizacji testuje kroki oznaczone na Linuxie jako ✅ i odhacza je w kolumnie macOS.
  Krok 6 wymaga kodu w `capture_macos.rs` (ScreenCaptureKit + mikrofon). Paczka: dmg, jak w `docs/MAC.md`.
- **Windows**: jak macOS. Krok 6 wymaga kodu w `capture_windows.rs` (WASAPI loopback + mikrofon).
  Przy okazji: zaległy test Windows 11 z `docs/WINDOWS.md` (mikrofon na Windows 10 ✅ 2026-12-10; Windows 11 odłożony na później).
- Jeśli na Macu lub Windows krok nie działa, popraw go na tej gałęzi albo opisz problem w `docs/HANDOFF.md`.
  Nie zaczynaj kroków, których Linux jeszcze nie oznaczył jako ✅, chyba że użytkownik tak zdecyduje.

## Później (kolejność nieustalona)
- Edytor transkrypcji: kliknięcie zdania odtwarza fragment nagrania, poprawianie tekstu.
- Szablony asystenta AI: protokół ze spotkania, wywiad, notatki z wykładu.
- Pytania do transkrypcji (czat z nagraniem).
- Eksport do Markdown (np. Obsidian).
- Podpisane paczki: Apple Developer ID (macOS), certyfikat dla Windows.
- Transkrypcja na żywo w trakcie nagrywania.
- Własna ikona aplikacji (teraz jest domyślna ikona Tauri).
- Wersja Pro w modelu Open Core: rdzeń na AGPL, funkcje Pro w osobnym, prywatnym module.
  Przed przyjęciem cudzego kodu ustalić zgodę autorów (CLA).

## Zasady wydania
- Wydanie dopiero, gdy wszystkie kroki działają na trzech systemach albo użytkownik zdecyduje inaczej.
- Wersja 0.4.5 w `package.json`, `src-tauri/Cargo.toml` i `src-tauri/tauri.conf.json`.
- Załączniki: deb, rpm, AppImage, `ai-transkrypt-<wersja>-linux-x86_64.tar.gz`, dmg, setup.exe
  oraz `ai-transkrypt-<wersja>-src.tar.gz` z tagu.
- Tarball dla Linuxa musi zawierać: `ai-transkrypt`, `ai-transkrypt-llama-server`,
  `resources/fonts/`, `resources/llama-libs/`.
- Opis wydania (macOS): na początku ostrzeżenie „przed instalacją zamknij i usuń `/Applications/ai-transkrypt.app`;
  modele i ustawienia zostaną; uprawnienie do nagrywania dźwięku systemowego może trzeba nadać od nowa”.
  Powód: test z 2026-12-10, obie aplikacje mają ten sam identifier i macOS otwiera starą (`docs/HANDOFF.md`).
- Opis wydania (Windows): ostrzeżenie „po instalacji SiloWhisper odinstaluj ai-transkrypt w Zainstalowanych aplikacjach;
  nie zaznaczaj usuwania danych aplikacji”. Powód: test z 2026-12-10, instalator nie usuwa starej wersji (`docs/HANDOFF.md`).
- Bez tagu, wydania ani merge do `main` bez polecenia użytkownika.
