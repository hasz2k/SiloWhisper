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
| 1 | Znaczniki czasu dla pojedynczych słów | ✅ | ✅ | ✅ | whisper-rs `token_timestamps`; potrzebne w krokach 4 i 8. Linux: test w aplikacji 2026-12-10 Windows: test 2026-12-13 |
| 2 | Słownik nazw i terminów (initial prompt) | ✅ | ✅ | ✅ | przycisk „📖 Słownik” obok języka, zapamiętywany w `localStorage`. Linux: test w aplikacji 2026-12-10 Windows: test 2026-12-13 |
| 3 | Eksport DOCX | ✅ | ✅ | ✅ | obok TXT/SRT/VTT/PDF, polskie znaki; własny zapis Office Open XML przez crate `zip`. Linux: test w aplikacji 2026-12-10 Windows: test 2026-12-13 |
| 4 | Historia transkrypcji z wyszukiwaniem | ✅ | ✅ | ✅ | lokalny SQLite (`history.sqlite3`) z FTS5, wyszukiwanie bez polskich znaków; domyślnie włączona. Linux: test w aplikacji 2026-12-11 Windows: test 2026-12-13 |
| 5 | Kolejka wielu plików | ✅ | ✅ | ✅ | dodanie wielu plików lub folderu, przerwanie kolejki; wyniki w liście i historii, bez automatycznego zapisu plików. Linux: test w aplikacji 2026-12-11 Windows: test 2026-12-13 |
| 6 | Nagrywanie mikrofonu i dźwięku systemowego naraz | ✅ | ✅ | ✅ | **osobny kod na każdy system**: PipeWire / ScreenCaptureKit / WASAPI Windows: test 2026-12-13 |
| 7 | Wycinanie ciszy (Silero VAD) | ✅ | ✅ | ✅ | dodane 2026-12-10 (decyzja użytkownika); whisper-rs 0.16 ma VAD z whisper.cpp, potrzebny mały model `ggml-silero`; mniej halucynacji na ciszy. Linux: test w aplikacji 2026-12-11 (próg 0,35, margines 300 ms; model w `resources/vad/`) Windows: test 2026-12-13 |
| 8 | Rozpoznawanie mówców (diaryzacja) | ✅ | ✅ | ✅ | lokalnie, bez Pythona: sherpa-onnx w osobnym programie (`sidecars/diarize`); modele pobierane przy pierwszym włączeniu; funkcja Pro (limit 3 min do włączenia z licencją). Linux: test w aplikacji 2026-12-11 (rozmowa 3 osób) Windows: test 2026-12-13 |
| 9 | Auto-aktualizacje | ✅ | ✅ | ✅ | Tauri updater z własną parą kluczy (`~/.tauri/silowhisper-updater.key`, tylko u właściciela); `latest.json` z GitHub Releases, później własna strona. Linux: test 2026-12-11 (dwa podpisane AppImage 0.4.90 → 0.4.91 z lokalnym serwerem). macOS: test 2026-12-13 (0.4.5-200 → 0.4.5). Windows: test 2026-12-13 (0.4.5-200 → 0.4.5). Do zrobienia: opis „Co nowego” w wersji PL/EN/DE (patrz „Inne”) |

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

## Po v0.4.5: kierunek rozwoju (dopisane 2026-12-10)

Najważniejsze funkcje z planu rozwoju użytkownika. Sam plan, z cenami i modelem sprzedaży, jest celowo poza repozytorium.
Kolejność jest wstępna; przed rozpoczęciem każdej funkcji użytkownik potwierdza zakres.

**Jakość i dostępność (najpierw):**
- **Wycinanie ciszy (Silero VAD)**: przeniesione do v0.4.5 jako krok 7 (decyzja użytkownika 2026-12-10).
- Test Windows 11 i karty NVIDIA (Vulkan), potem usunięcie ostrzeżeń z README.
- Paczka w AUR (Arch, CachyOS, Manjaro).

**Funkcje dla wersji Pro:**
- Rozpoznawanie mówców (krok 8 z v0.4.5) i asystent spotkań AI (Bielik / Qwen): podsumowanie, lista zadań, protokół.
- Szablony asystenta AI: protokół ze spotkania, wywiad, notatki z wykładu.
- Napisy na żywo (transkrypcja w trakcie nagrywania).
- Dyktowanie globalne Push-to-Talk: skrót klawiszowy, podyktowany tekst trafia do aktywnego okna
  (`tauri-plugin-global-shortcut`).
- Eksport gotowych raportów PDF/DOCX, eksport do Markdown (Obsidian) i Notion, przetwarzanie wsadowe.
- Podpisane paczki: Apple Developer ID (macOS, notaryzacja), podpis kodu dla Windows.

**Model Open Core:**
- Wersja darmowa: bez limitów transkrypcja plików, nagrywanie, eksport TXT/SRT/VTT, wycinanie ciszy.
- Funkcje Pro w osobnym, prywatnym module (crate `pro-engine` za cechą w Ruście). Bez licencji działają jako podgląd
  pierwszych 3 minut nagrania; limit egzekwuje kod w Ruście, nie interfejs.
- Licencja sprawdzana offline (podpisany token Ed25519 po jednorazowej aktywacji).
- Rdzeń na AGPL. W prywatnym module tylko zależności MIT/Apache/BSD. Przed przyjęciem cudzego kodu ustalić zgodę autorów (CLA).

**Następne wydanie po 0.4.5 (dopisane 2026-12-13):**
- Okno kolejki plików: przemyśleć układ, żeby było czytelniejsze i lepiej rozplanowane wizualnie (prośba użytkownika).
  Najpierw projekt do akceptacji, potem kod. Przy okazji poprawić licznik po wznowieniu
  („plik 1 z 25” zamiast „plik 3 z 27”, patrz „Odłożone” w `docs/HANDOFF.md`).
- Zależności paczek: program wymaga `libvulkan.so.1`, a `.deb` i `.rpm` deklarują tylko WebKit i GTK. Dopisać `libvulkan1` /
  `vulkan-loader` oraz narzędzia do nagrywania (`pactl`, `pw-record`) jako zależności zalecane.

**v0.5.0: natywna transkrypcja Apple na macOS (decyzja użytkownika 2026-12-12, najpierw próba):**
- Angielski i niemiecki na Macu: SpeechAnalyzer + SpeechTranscriber, bez pobierania modelu Whisper.
  Modele językowe dostarcza macOS (może je dociągnąć przy pierwszym użyciu).
- Polski: bez zmian, Whisper z pobieranym modelem (SpeechTranscriber nie obsługuje `pl`, sprawdzone na macOS 27.3).
- O silniku decyduje język wybrany **w programie**, nigdy język systemu macOS.
- Linux i Windows: bez zmian, Whisper dla wszystkich języków. Mówcy: nadal sherpa-onnx (Apple tego nie ma).
- Do zrobienia: dodać niemiecki do listy języków transkrypcji (teraz: polski, angielski, automatycznie).
- Propozycje do potwierdzenia: „automatycznie” i macOS starszy niż 26 zostają przy Whisperze.
- Próba przed wdrożeniem: te same nagrania EN i DE w obu silnikach; porównać błędy, szybkość,
  czasy słów (potrzebne do mówców i napisów) oraz działanie słownika nazw.

**Na później: Windows AI na Windows 11 (pomysł użytkownika 2026-12-13, opcjonalnie, tylko sprawdzić):**
- Sprawdzić, czy na Windows 11 da się zastąpić Whispera i pobierane modele (także model asystenta AI)
  silnikiem wbudowanym w Windows (Windows AI). Tak jak przy Apple: o silniku decyduje język wybrany w programie,
  Windows 10 i brak obsługi języka zostają przy Whisperze.
- Do ustalenia: czy jest polski, czy działa bez internetu, czy wymaga komputera Copilot+ (NPU), czy daje czasy słów
  (potrzebne do mówców i napisów) oraz jak wypada w porównaniu z Whisperem na tych samych nagraniach.

**Inne (kolejność nieustalona):**
- SRT/VTT: powtarzać podpis mówcy przy nakładających się napisach (gdy obie strony mówią naraz).
- Edytor transkrypcji: kliknięcie zdania odtwarza fragment nagrania, poprawianie tekstu.
- Pytania do transkrypcji (czat z nagraniem).
- **? Tłumaczenie nagrań audio i wideo na inny język** (pomysł użytkownika 2026-12-15, do rozważenia): transkrypcja,
  potem przekład tekstu i napisów SRT/VTT lokalnym modelem językowym (asystent AI). Do sprawdzenia: jakość przekładu
  modeli, które mieszczą się na zwykłym komputerze, zachowanie czasów napisów i nazw własnych, długie nagrania
  (przekład po fragmentach). Whisper umie sam tłumaczyć tylko na angielski (`translate`), co można dać jako szybką opcję.
- Własna ikona aplikacji (teraz jest domyślna ikona Tauri).
- **Język niemiecki (na liście, decyzja użytkownika 2026-12-13):** README po niemiecku ✅; do zrobienia interfejs i język rozpoznawania.
- Wersje językowe: polska, angielska i niemiecka. Interfejs (`src/i18n.ts`: dojść `de`), strona
  i opis aktualizacji „Co nowego” w trzech językach (sekcje `[pl]`/`[en]`/`[de]` w `notes` z `latest.json`;
  aplikacja pokazuje swój język, a gdy go brak, angielski). Teraz `notes` pokazuje się bez względu na język aplikacji.

## Pomysły na następne wersje (dopisane 2026-12-20)

- **Parakeet v3 dla komputerów bez karty graficznej.** Na samym procesorze (i5-7500, 70 min nagrań czytanych) robi mniej błędów niż Whisper Small (PL 8,9% wobec 18,0%) i jest szybszy. Kawałki po 15–30 s. **W kodzie od 2026-12-26 (0.5.2)** jako wybór silnika w Ustawieniach; przed wydaniem sprawdzić rozmowy, hałas, Windows i Maca. Model przypięty do rewizji `1b9656b6` (autor podmienia pliki w `main`); nowy enkoder wypada jak poprzedni: PL 8,7%, DE 6,5%, EN 4,5% wobec 8,8 / 6,2 / 4,5.
- **Lektor po polsku, angielsku i niemiecku** (czytanie na głos transkrypcji i tłumaczeń, lokalnie). Wybrany po odsłuchu: Supertonic 3 (sherpa-onnx), głos 0 dla polskiego i niemieckiego, głos 5 dla angielskiego. Przed wdrożeniem: sprawdzić licencję OpenRAIL-M (lista zakazanych zastosowań musi trafić do warunków dla użytkowników).
- **Do sprawdzenia w następnych wydaniach, na wszystkie systemy (dopisane 2026-12-27):**
  - **Rozszerzenie Chrome:** np. nagrywanie lub transkrypcja dźwięku karty (Meet, YouTube) i przekazanie do programu na komputerze. Sprawdzić, co wolno rozszerzeniu (przechwytywanie dźwięku karty), jak rozmawia z programem lokalnie i czy działa w Edge.
  - **Bot spotkań:** program sam dołącza do spotkania (Meet, Teams, Zoom) i je nagrywa. Sprawdzić, czy da się to zrobić lokalnie, bez chmury (zasada programu), zasady platform wobec botów i obowiązek informowania uczestników o nagrywaniu. Łączy się z pomysłem kalendarza (auto-start nagrania).
  - **Funkcje edycji:** poprawianie transkrypcji w programie (tekst, mówcy, czasy), np. razem z odtwarzaczem „klik w słowo = dźwięk” i edytorem notatek.

### Oznaczanie treści z AI (wymóg, nie dodatek)

Podstawa: art. 50 rozporządzenia (UE) 2024/1689 (AI Act), stosowany od 2 sierpnia 2026. Okres przejściowy do 2 grudnia 2026 (art. 111 ust. 4, dodany rozporządzeniem (UE) 2026/1744) dotyczył tylko systemów z rynku sprzed 2 sierpnia 2026. Otwarty kod nie zwalnia z art. 50 (art. 2 ust. 12). W Polsce nadzór i kary: ustawa z 3 lipca 2026 r., Dz.U. 2026 poz. 1003. Interpretację potwierdzić z prawnikiem.

Lektor nie wychodzi bez:
- oznaczenia w pliku do odczytu maszynowego (art. 50 ust. 2): metadane w każdym zapisanym formacie i, jeśli to wykonalne, znak wodny w dźwięku, bo metadane łatwo usunąć;
- wyraźnej informacji w oknie przy odtwarzaniu i zapisie: „Głos wygenerowany przez AI”, po polsku, angielsku i niemiecku, dostępnej też dla czytników ekranu (art. 50 ust. 5);
- informacji w pomocy i warunkach, że użytkownik publikujący taki głos może sam mieć obowiązek ujawnienia tego (art. 50 ust. 4), oraz listy zakazów z licencji OpenRAIL-M.

Odpowiedzi asystenta AI są oznaczane w oknie, przy zapisie i kopiowaniu (od wersji po 0.5.1, `src/lib/aiLabel.ts`). Tłumaczeń napisów nie da się zapisać; jeśli to dojdzie, oznaczać je tak samo. Samej transkrypcji nie oznaczamy: nie zmienia sensu wypowiedzi (wyjątek w art. 50 ust. 2).

## Zasady wydania
- Wydanie dopiero, gdy wszystkie kroki działają na trzech systemach albo użytkownik zdecyduje inaczej.
- Wersja 0.4.5 w `package.json`, `src-tauri/Cargo.toml` i `src-tauri/tauri.conf.json`.
- Paczki Linux i Windows buduje GitHub (`.github/workflows/packages.yml`, push na gałąź `release/<wersja>`), nie komputer z CachyOS:
  paczki z CachyOS wymagają glibc 2.43 i nie ruszą np. na Debianie 13 i Ubuntu 24.04. `GGML_NATIVE=OFF`, żeby program działał
  na każdym procesorze z AVX2, a nie tylko na takim jak na serwerze. GitHub nie ma klucza podpisu: pliki `.sig` powstają
  u właściciela (`npx tauri signer sign`) po pobraniu i sprawdzeniu paczek. Dmg powstaje na Macu.
  Wydanie 0.4.5: instalator Windows powstaje na Windows użytkownika (decyzja 2026-12-13), paczka z GitHuba to zapas.
- Załączniki: deb, rpm, AppImage, `silowhisper-<wersja>-linux-x86_64.tar.gz`, dmg, setup.exe
  oraz `silowhisper-<wersja>-src.tar.gz` z tagu.
- Tarball dla Linuxa musi zawierać: `silowhisper`, `ai-transkrypt-llama-server`, `ai-transkrypt-diarize`,
  `resources/fonts/`, `resources/llama-libs/`, `resources/vad/`.
- **Aktualizacje (od 0.4.5):** każdy `tauri build` musi mieć klucz podpisu:
  `TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.tauri/silowhisper-updater.key)"`,
  `TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat ~/.tauri/silowhisper-updater.pass)"` (na GitHubie: sekrety repozytorium
  o tych nazwach). Klucz jest tylko u właściciela; jego utrata = koniec automatycznych aktualizacji dla zainstalowanych kopii.
  Obok paczek powstają pliki `.sig` (deb, rpm, AppImage, `.app.tar.gz`, setup.exe). Zebrać wszystkie paczki z `.sig`
  do jednego katalogu, uruchomić `python3 scripts/make-latest-json.py <wersja> <katalog> --notes "…" > latest.json`
  i wgrać do wydania paczki, pliki `.sig`, `SiloWhisper.app.tar.gz` i `latest.json` bez zmiany nazw.
  Aplikacja czyta `https://github.com/hasz2k/SiloWhisper/releases/latest/download/latest.json`, więc wydanie musi być
  oznaczone jako „Latest” (nie pre-release). Wersje bez aktualizatora (≤ 0.4.0) trzeba zaktualizować ręcznie.
- Opis wydania (macOS): na początku ostrzeżenie „przed instalacją zamknij i usuń `/Applications/ai-transkrypt.app`;
  modele i ustawienia zostaną; uprawnienie do nagrywania dźwięku systemowego może trzeba nadać od nowa”.
  Powód: test z 2026-12-10, obie aplikacje mają ten sam identifier i macOS otwiera starą (`docs/HANDOFF.md`).
- Opis wydania (Windows): ostrzeżenie „po instalacji SiloWhisper odinstaluj ai-transkrypt w Zainstalowanych aplikacjach;
  nie zaznaczaj usuwania danych aplikacji”. Powód: test z 2026-12-10, instalator nie usuwa starej wersji (`docs/HANDOFF.md`).
- Bez tagu, wydania ani merge do `main` bez polecenia użytkownika.
