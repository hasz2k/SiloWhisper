# Stan prac nad 0.4.5

Przeczytaj to na początku sesji, zaktualizuj na końcu.
Plan i lista kroków: `docs/PLAN.md`. Jak pracować na trzech systemach: `docs/WORKFLOW.md`.

**Na każdym systemie, na początku sesji:** sprawdź wtyczki Claude Code i doinstaluj brakujące według `docs/WORKFLOW.md`,
sekcja „Wtyczki Claude Code”. Tam jest też tabela, kiedy której użyć. Stan 2026-12-13: Linux ✅, macOS ⬜, Windows ⬜.

## Windows: beta 0.5.2-alpha.223 z Parakeetem i językami (2026-12-27)

Test 2026-12-27, ten sam komputer (Windows 10 Pro N 22H2, i5-7500, 16 GB, RX 5500 XT). Kod `82ebfea` z bundle'a
`WINDOWS-2026-12-26`, **bez zmian w kodzie**. `build-diarize.ps1` 44 s, nowy sidecar odpowiada „brak --input”;
`build-windows-beta.ps1` za pierwszym razem: `SiloWhisper Beta_0.5.2-alpha.223_x64-setup.exe` (31,75 MiB).

| Punkt | Wynik |
|---|---|
| Parakeet v3: pobranie w Ustawieniach (640 MB) | ✅ |
| Ta sama rozmowa (180,6 s mowy, PL) | ✅ Whisper Small na RX 5500 XT **18,8 s**; Parakeet na CPU **33,3 s** (drugi raz 24,8 s, model w pamięci systemu) |
| Jakość | Podobnie jak na Linuksie: Whisper lepiej trafia trudne słowa („oszukiwać”, „AI”), ale psuje końcówki („Życie wewnętrznego komputeru”, „jonder”, „stało jego”); Parakeet płynniejszy, myli rdzenie („Oszuwać”, „nabizałem”, „AJ”, „uczniać”) |
| Kropki w środku zdań | ✅ żadnej na 25 granicach fragmentów, także po pauzach 400–480 ms |
| Parakeet + mówcy, eksport SRT | ✅ mówcy 0 i 1; SRT 47 napisów, poprawny format, „Mówca 1/2:”, do 3:00,6. Drobne: zmiana mówcy w 56,9 s w środku zdania |
| Przerwanie Parakeeta | ✅ `ai-transkrypt-diarize` znika, brak wpisu „plik:” |
| Nazwa „Żółta gęś – próba nagrania.wav” | ✅ transkrypcja i SRT z tą samą nazwą |
| Języki: turecki przy Parakeecie | ✅ napis „Parakeet nie zna tego języka…”, w logu `ggml-small` (39,6 s w 4,3 s), w historii `tr`, poprawny turecki tekst |
| Usunięcie modelu Parakeet | ✅ 4 pliki znikają, reszta modeli zostaje; komunikat o braku modelu — ⚠️ **dwa razy** (uwaga 1) |
| Tłumaczenie na PL: wybór modelu | ✅ Bielik 4.5B (Q8_0), automatycznie, nie Qwen |
| Pytania z filmu przetłumaczone, nie odpowiedziane | ✅ „What started the inflation? What stops the inflation?” → „co zapoczątkowało inflację? Co hamuje inflację?” |
| Dopiski w tłumaczeniach | ✅ żadnych w 9 tłumaczeniach (3 sesje) |
| Silnik AI po „Zakończ zadanie” | ✅ `ai-transkrypt-llama-server` znika razem z programem (job object działa na Windows) |
| Silnik AI po zamknięciu okna krzyżykiem w trakcie tłumaczenia | ✅ znika |
| Qwen z plusami zamiast spacji | — nie wystąpiło (tłumaczył Bielik) |

**Uwagi na Linuksa (nie błędy Windowsa, nic tu nie poprawiano):**
1. **Podwójny komunikat „Brak modelu Parakeet”:** stałe ostrzeżenie (`App.tsx`, `parakeetInUse && !parakeetReady`) plus ten sam
   tekst jako błąd zadania po kliknięciu „Przepisz” (`throw new Error(t("parakeetMissing"))`). Poprawka: wyłączyć przycisk
   przepisywania, gdy brakuje modelu Parakeet (wtedy throw zostaje tylko jako zabezpieczenie).
2. **Napisy: zmyślony pierwszy kawałek przy języku „auto”:** Whisper uznał początek filmu za walijski (pewność 0,59):
   „Mae'r cyfnod yn ymdweud, mae'n gweithio'r cyfnod…”, a Bielik przepisał to bez tłumaczenia. Od drugiego kawałka „en”.
   Pomysł: przy „auto” odrzucać kawałek z pewnością < ~0,7 w języku spoza listy nagrania (walijskiego na niej nie ma).
3. **Redakcja:** 2827 → 2857 znaków (101%), „skrócenie: nie” — w normie, tylko do statystyki uwagi o wydłużaniu.
4. **Redakcja wydłużyła 4×** (w MSIX, Bielik 4.5B przez llama.cpp): 642 → 2577 znaków (399%). Na krótkim tekście Bielik
   dopisuje treść. Program ostrzega tylko przy skróceniu; dodać ostrzeżenie przy wydłużeniu > ~150%.

## Windows: Microsoft Store (MSIX), 0.5.2 (2026-12-27)

Commit `3308c79`. Nowy skrypt `scripts\build-windows-msix.ps1` (opis w nagłówku). Tauri 2 nie buduje MSIX, więc skrypt:
kompiluje z `SILOWHISPER_STORE=1` i `VITE_STORE=1` (bez własnego updatera: `STORE_BUILD` w `lib.rs`, `UpdateBanner.tsx`),
składa te same pliki co instalacja NSIS, pisze `AppxManifest.xml` (tożsamość z Partner Center, wersja `x.y.z.0`,
`runFullTrust` + `microphone`, ikony z `src-tauri/icons`) i pakuje `makeappx` z Windows SDK. `-TestSign` dodaje kopię
podpisaną lokalnym certyfikatem testowym (do `Add-AppxPackage`), `-PackOnly` pakuje bez kompilacji.
Paczka dla Sklepu jest bez podpisu (Sklep podpisuje sam). Instrukcja wysyłki i teksty: `WYDANIE-0.5.2/msstore/SKLEP-MS.md` na pendrivie.

**Ważne, znalezione w teście:** paczki MSIX **nie szukają DLL w `PATH`**. Silnik AI pokazał „nie znaleziono
llama-server-impl.dll”. Poprawka: w paczce biblioteki llama.cpp leżą obok `ai-transkrypt-llama-server.exe`,
a `llama_lib_dirs` sprawdza też folder programu (w NSIS go odfiltrowuje, bo tam tej DLL nie ma).

Test paczki `-test.msix` na Windows 10 (nazwa rodziny `mizycki.Silowhisperr_by0z5978r2n6c`, zgodna z Partner Center):

| Punkt | Wynik |
|---|---|
| Dane | Gdy `%APPDATA%\pl.hasz2k.ai-transkrypt` już istnieje, MSIX pisze i czyta tam (Parakeet pobrał się obok modeli wersji EXE); log w zwykłym `%LOCALAPPDATA%\…\logs\live.log` |
| Parakeet (moduł z `WindowsApps`) | ✅ 65,4 s mowy w 10,8 s |
| Mikrofon (uprawnienie w manifeście) | ✅ 21,5 s, Whisper Small na RX 5500 XT w 6,3 s |
| Whisper Medium | ✅ 43,2 s w 23,3 s |
| Asystent AI przez llama.cpp (Bielik) | ❌ przed poprawką DLL, ✅ po |
| Napisy na żywo z tłumaczeniem | ✅ (wolno z Medium + Bielik + redakcja naraz na jednej karcie: 7–8 s na tłumaczenie) |
| Zamknięcie okna w trakcie tłumaczenia | ✅ silnik AI znika (job object działa w paczce) |

Sprawdzone w dokumentacji i kodzie, bez zmian: zapis tylko do AppData i Temp (folder paczki jest tylko do odczytu),
rejestr tylko odczyt HKLM, program nie otwiera folderów danych w Eksploratorze. `unvirtualizedResources` celowo nie,
bo według Microsoftu jest dla wybranych gier. Nowy użytkownik ze Sklepu ma dane w folderze paczki i traci je przy odinstalowaniu.

**Loader Vulkana w paczce (commit `aa00f45`).** `silowhisper.exe` importuje `vulkan-1.dll` zwykłym importem (dumpbin),
więc bez sterownika Vulkan (maszyna wirtualna, testy certyfikacji) program w ogóle nie startował. Skrypt MSIX kopiuje
teraz loader z System32 (sprawdza podpis LunarG, „Vulkan Loader”, wersję ≥ 1.2) plus `THIRD-PARTY-vulkan-loader.txt`
(Apache 2.0). Bez sterownika ggml-vulkan nie rejestruje się (`ggml_backend_vk_reg` łapie wyjątek) i Whisper liczy na
procesorze. Sprawdzone w zainstalowanej paczce: program wczytuje `vulkan-1.dll` z `WindowsApps`, Whisper Small na
Vulkan0 (RX 5500 XT, log `using Vulkan0 backend`), vulkaninfo i `llama-server --list-devices` widzą 3 karty.
Instalator NSIS bez zmian (tam wymóg sterownika Vulkan opisany w README).

**Asystent przy „Automatycznie” dzieli model na karty** (llama-server bez `--device`, `devices.rs` `llama_args`):
na RX 5500 XT + GT 1030 liczyła głównie GT 1030; przy ręcznie wybranej karcie wszystko na niej. **Decyzja użytkownika:
zostawiamy** (biurowe komputery mają zwykle jedną kartę).

**Wysłane do certyfikacji 2026-12-27** (paczka z `aa00f45`, 67,8 MB, Windows.Desktop ≥ 10.0.17763, cena 0,
bez Xbox/Team/Mixed Reality). Oferty PL/EN/DE, funkcje produktu, uwagi dla certyfikacji i uzasadnienie `runFullTrust`:
`WYDANIE-0.5.2/msstore/SKLEP-MS.md`. Wymagania w formularzu: minimum karta ze sterownikiem Vulkan, zalecane Vulkan 1.2
i 4 GB VRAM, RAM 4/8 GB. Czeka: wynik certyfikacji (do 3 dni roboczych), potem „Publikuj teraz” razem z wydaniem 0.5.2.

## (zrobione 2026-12-27) Windows: do zrobienia, beta 0.5.2 z językami i Parakeetem (2026-12-26)

Gałąź `feat/v0.5.2`. Nowe od alfy .209 (testowanej na Windows):
- **Lista języków nagrania:** 17 języków + automatycznie.
- **Silnik Parakeet v3** do wyboru w Ustawieniach → Mowa na tekst → Silnik (640 MB, pobiera się z programu). Działa na procesorze
  w sidecarze `ai-transkrypt-diarize`, więc **na Windows trzeba najpierw uruchomić `scripts\build-diarize.ps1`**:
  `build-windows-beta.ps1` go nie przebudowuje, a ze starym sidecarem Parakeet zgłosi błąd.
- **Model AI do tłumaczenia:** najlepszy pobrany dla języka (Bielik przed Qwenem), bez dopisków w rodzaju „(noun)” (uwagi 2 i 3 niżej).

Parakeet na Linuksie i Macu działa od pobrania modelu do tekstu. Na dwóch prawdziwych rozmowach (po 2 min) Whisper Medium
lepiej trafiał w słowa, a Parakeet był bliżej tego, co padło (Whisper skracał). Domyślny zostaje Whisper.
Po teście alfy .216 doszły dwie poprawki:
- **Parakeet:** kropka w środku zdania po pauzie dłuższej niż sekunda (`9b1d662`); przepisywanie trwa ok. 15–30% dłużej.
- **Tłumaczenie na żywo:** Bielik odpowiadał na pytania i prośby z nagrania zamiast je przetłumaczyć (`7c2aa68`).

Po teście alfy .219 kolejne:
- **Tłumaczenie na żywo:** Bielik dopisywał „(bez tagów)”; zdanie idzie teraz w cudzysłowie (`967b4f6`).
- **Mac:** Parakeet i mówcy tylko na szybkich rdzeniach, o ok. 20–25% krócej (`709e698`).
- **Pamięć:** automat pomija model AI, który nie zmieści się obok Whispera. Na Macu z układem Apple dotyczy to też wyboru
  ręcznego: Bielik 4.5B i Whisper Medium zatrzymały M1 z 8 GB. Na Windows i Linuksie wybór ręczny działa jak dotąd.
- **Silnik AI (`ai-transkrypt-llama-server`) kończy się razem z programem**, także po wymuszonym zamknięciu. Na Windows robi
  to zadanie systemowe (job object); kod sprawdzony tylko kompilatorem. **Test na Windows:** włącz tłumaczenie na żywo,
  zakończ program w Menedżerze zadań i sprawdź, że `ai-transkrypt-llama-server` też zniknął.

Test alfy .222 (2026-12-26): Linux ✅ (Bielik + Medium, 7 tłumaczeń bez dopisków), Mac M1 8 GB ✅ (automatycznie Qwen, bez
zawieszenia, silnik AI znika po zamknięciu; Parakeet 75 s mowy w 10,1 s, wcześniej 89 s w 18–19 s).

**Na następną budowę, nie na Windows:**
- **Tłumaczenie:** odrzucać odpowiedź bez spacji. Qwen po ponowieniu dał „jest+zly+ze+twoje+…” i trafiło to na ekran. Lepiej
  zostawić oryginał. Jeśli na Windows przy Qwenie zobaczysz to samo, zapisz przykład. Słaba polszczyzna Qwena to nie błąd.
- **Mac:** zamknięcie programu z menu w trakcie napisów kończy się raportem o awarii (`abort` w sprzątaniu Metala przy `exit`,
  model Whisper jeszcze wczytany). Dane są zapisane. Pomysł: przy `RunEvent::Exit` zatrzymać napisy i na Macu wyjść przez `_exit`.

Polecenia asystenta (Zadania, Redakcja) zostają bez zmian: mocniejsze wersje zapętlały Bielika i wymyślały osoby odpowiedzialne.
Instalator `WYDANIE-0.5.2/windows` na pendrivie (z `9ec1938`) jest **nieaktualny**: pełny zbudować od nowa po testach bety.

## Windows: beta 0.5.2

Test 2026-12-26, Windows 10 Pro N 22H2, i5-7500, 16 GB, RX 5500 XT / GT 1030 / HD 630. Kod `0cb0c24` z bundle'a
`WINDOWS-2026-12-24`, **bez zmian w kodzie**. `build-windows-beta.ps1` (numer z package.json) zadziałał w PowerShellu za
pierwszym razem: `SiloWhisper Beta_0.5.2-alpha.209_x64-setup.exe`, kompilacja 7,5 min. Instalator i `live.log` w `wyniki/`.

| Punkt | Wynik |
|---|---|
| Statystyki w panelu, PDF i DOCX z nimi i bez | ✅ |
| PDF dłuższy niż strona: statystyki od „---” w całości na jednej stronie | ✅ (tekst przechodzi na str. 2, statystyki pod nim) |
| Najdłuższa wypowiedź ≤ czas mówienia | ✅ 0:09≤0:17, 0:54≤2:04, 0:32≤1:02 |
| Słowa kluczowe bez „mówi”, „said”, „first” itd. | ✅ |
| Segment z samym „[muzyka]” w tekście, ale nie w statystykach | ✅ Mówcy 2 i 5 (sama muzyka) pominięci, procenty = 100; tury mówcy łączą się ponad takim segmentem |
| Mówcy bez podanej liczby (próg 0,8) | ✅ dokument z narratorem: 3 mówiących, nie kilkunastu |
| Ostrzeżenie „Model skrócił tekst…” | ⚠️ logika ✅ (5 wpisów „skrócenie: nie”), napisu nie widać, bo Bielik 4.5B nie skracał: 10 280 znaków → 100% i 107% |
| Streszczenie bez ostrzeżenia; 3 użycia bez Pro, potem początek tekstu | ✅ (licznik w `usage.json` wyzerowany ręcznie do dalszych prób) |
| `live.log`: wpis „asystent: …” bez treści | ✅ |
| Napisy przy muzyce: brak „[Dzień dobry]”, w logu „pominięty niepewny dopisek” | ✅ 2 wpisy, zwykły tekst piosenki przechodzi |
| Tłumaczenie bez „(no quotes, no explanations)” | ✅ w 25 tłumaczeniach |
| Intel HD 630 | ✅ poprawny polski tekst (small, 79 s mowy w 27 s) |
| Test instalatora 0.5.1 | ⬜ nadal niezrobiony |

**Uwagi na Linuksa (nie błędy Windowsa, nic tu nie poprawiano):**
1. **Redakcja wydłuża tekst:** Bielik 4.5B dał 157% na krótkim tekście (2793 → 4300 znaków) i 107% na długim. Program ostrzega
   tylko przy skróceniu. Rozważyć ostrzeżenie także przy dużym wydłużeniu (dopisana treść).
2. **Tłumaczenie pojedynczego słowa:** Bielik na „Madden” odpowiedział `Madden (noun)\n\nTranslation: Madden (nazwisko)`.
   Ta sama rodzina co „(no quotes…)”: brać tylko pierwszą linię i wycinać „Translation:”, „(noun)” itp.
3. **Qwen 2.5 3B do tłumaczenia na polski jest zły** („Stracę z tego świata”, „próbaawska”, chińskie znaki mimo ponowienia).
   Przy „urządzenie AI automatycznie” wybrał się właśnie Qwen. Bielik 4.5B tłumaczy dobrze. Przy celu `pl` wybierać/polecać Bielika.
4. **Napisy: wykrywanie języka podwaja czas.** Medium na RX 5500 XT: język „auto” ok. 6,7 s na kawałek, gdy już „en” ok. 3,5 s.
   Pomysł: po kilku pewnych kawałkach zablokować wykryty język.
5. **Filtr dopisków przy śpiewie** wyciął 2 prawdziwe linijki w nutkach (`♪ Build a fire ♪`, pewność 0,52/0,54). Do planu „piosenki”.
6. **Słowa kluczowe:** nadal puste słowa „nich”, „jeśli”, „często”, „oczywiście”.
7. **Granica mówców w środku zdania:** „…W słońcu 1950 / Mówca 1: roku cztery…” (jak wcześniej, nie nowość).
8. Streszczenie Bielika dopisało punkt, którego nie ma w nagraniu („Brak technologii komunikacyjnych”), jakość modelu.

## Windows: pełna 0.5.1 po poprawkach

Test 2026-12-26 tym samym sprzętem. **Bez budowania:** zainstalowany oficjalny `SiloWhisper_0.5.1_x64-setup.exe` z wydania
(pendrive `WYDANIE-0.5.1/do-wydania`, SHA-256 `5670bd67a5aaa1c775e23fab78d6e40598ac748f66b3ba37b3370d5638f39481`, zgodny
z `SHA256SUMS.txt`) na lokalną 0.5.1 z `6f5d22a`. Instalacja na poprzednią wersję bez problemów, modele, historia i ustawienia zostały.
Zrzuty w `WYDANIE-0.5.1/windows/wyniki` na pendrivie.

| Punkt | Wynik |
|---|---|
| Okno ok. 1000×750, „Oba naraz”: nic nie wystaje z „Nagraj”, brak poziomego paska | ✅ |
| Napisy 1 min, duży tekst: przewija się tylko ramka, „Zatrzymaj” stale widać | ✅ |
| Asystent na krótkim tekście (967 znaków), streszczenie i redakcja kończą się same, bez pętli | ✅ (długi tekst sprawdzony w becie 0.5.2) |
| Ollama wyłączona, wybrana gemma4 z Ollamy: zapasowy Bielik 4.5B, nie Qwen | ✅ czytelny komunikat w Ustawieniach |
| Przecinek: „1,3 s”, „8,0 GB / 2,1 GB / 8,1 GB”; „Wolniej” raz przy „Tylko procesor” | ✅ |
| „Kup Pro” → `silowhisper.com/pl/pricing/` → kasa Stripe 69 zł (BLIK, karta, Google Pay, Klarna) | ✅ (nic nie kupiono) |
| Panel „Wersja darmowa 3/3” w wydaniu | ✅ |

Wydanie 0.5.1 nie zapisuje wpisów „asystent: …” w `live.log` (są dopiero w 0.5.2), więc punkt asystenta oceniony w oknie.

## Linux: poprawki po teście pełnej 0.5.1 (2026-12-20)

Uwagi z sekcji „Windows: pełna 0.5.1” niżej. Układ zmierzony w Chromium z podstawionymi danymi: pl, en, de; okna 1000×670, 1000×700, 1280×800.

1. ✅ „Oba naraz” mieści się w ramce „Nagraj” (przed poprawką wystawało o 34 px).
2. ✅ W trakcie napisów przewija się tylko ich ramka, „Zatrzymaj” zostaje na ekranie. Przyczyna: `flex: 1` daje bazę `0%`,
   która przy wysokości rodzica „auto” liczy się z treści; teraz `0px`. Przed startem i po Stop okno 1000×700 nadal przewija się
   o ok. 100 px, bo wraca ramka wyboru źródła.
3. ✅ Asystent: limit długości odpowiedzi i przerwanie, gdy ten sam fragment powtarza się co najmniej 4 razy z rzędu
   (`looped_tail` w `summarize.rs`). Powtórzenia z nagrania (refren) zostają. Sprawdzone testem na zdaniu z Windowsa;
   na prawdziwym Bieliku zapętlenia nie udało się odtworzyć (6 prób).
4. ✅ Zapasowy model asystenta po polsku to Bielik 4.5B, tak jak w napisach (wspólne `best_gguf`).
5. ⬜ Zapis wyniku asystenta w historii: odłożone na następną wersję (nowa funkcja, zmiana danych historii).
6. ✅ Przecinek w liczbach po polsku i niemiecku; jedno „Wolniej” przy „Tylko procesor”. Pamięć Intel HD 630 („8,1 GB”) bez zmian.

**Do sprawdzenia w prawdziwym oknie na każdym systemie:** punkty 1–4 w oknie 1000×700.

## Windows: pełna 0.5.1

Test 2026-12-20, Windows 10 Pro N 22H2, i5-7500, 16 GB, RX 5500 XT / GT 1030 / HD 630, skala ekranu 100%. Kod `6f5d22a`
z bundle'a, bez zmian w kodzie. Zrzuty w `wyniki/` na pendrivie `WINDOWS-2026-12-20`.

**Budowanie i instalacja**
- ✅ `npm ci` + `tauri build --bundles nsis` bez updatera, 8,6 min. `CMakeCache.txt`: oba `FLAGS_RELEASE` = `-MD -O2 -Ob2 -DNDEBUG`,
  `GGML_NATIVE=OFF` (whisper-rs-sys z kompilacji bety 180).
- Instalator `SiloWhisper_0.5.1_x64-setup.exe`, 32 740 905 B,
  SHA-256 `1BA1BF22C9C033F0764FF22D6EFC7D98800A9C7CF62E52C65C2BA6A0C71B441C`. Bez `.sig` (powstanie na Linuksie).
- ✅ Zainstalowany `/S` na 0.5.0 (`%LOCALAPPDATA%\SiloWhisper`), dane zostały. Beta 0.5.1-180 nietknięta.

**Sprawdzone w oknie**
- ✅ Cztery ekrany, czcionki, polskie znaki; pod nazwą samo „0.5.1”.
- ✅ Pliki: przeciągnięcie z Eksploratora, „Wybierz pliki”, „Dodaj folder” (bez duplikatów), kolejka z postępem, Anuluj
  („Przerwane” + komunikat o wznowieniu). Eksport TXT, DOCX, PDF, SRT, VTT: pliki poprawne (UTF-8, czasy, czcionka w PDF).
- ✅ Nagrywanie na ekranie Transkrypcja: mikrofon, system, oba naraz (osobne ścieżki, mówcy „Ja” i „System”, podpowiedź o słuchawkach).
- ✅ Napisy (small, RX): Whisper 1,1–2,2 s na kawałek; tłumaczenie Bielik na pl 1,2–4,2 s, pierwsze tłumaczenie po ok. 45 s (zimny start), ciepły start 5,3 s.
  Rozmiar A/A/A, „Pokazuj oryginał”, Zatrzymaj, „Przejdź do transkrypcji” (3 nagrania w kolejce, przepisane 5–8 s).
- ✅ Ustawienia: lista pokazuje zapisany wybór (`gemma4:e4b-it-qat · Ollama (niedostępny)`), ostrzeżenie z nazwą zapasowego
  modelu, podpowiedź „Ollama nie działa” + „Sprawdź ponownie”.
- ✅ Escape zamyka „Zarządzaj” i „Wpisz klucz Pro”.
- ✅ Asystent: wynik zostaje po Ustawieniach i powrocie przez pasek boczny. Przerwany wynik nie zużywa licznika.
- ✅ Limity (bez licencji): 3/3 → po dwóch nagraniach > 3 min z mówcami 1/3 → 0/3 („podgląd”). Czwarte: transkrypcja pełna,
  mówcy tylko w pierwszych 3 min, komunikat + „Kup Pro” (otwiera `silowhisper.com/cennik`) i „Mam klucz”; „Kup Pro” jest też
  w oknie klucza. Krótkie nagrania (< 3 min) i krótki tekst Asystenta (< 3000 znaków) słusznie nie zużywają licznika.
  Po teście `usage.json` usunięty (licznik od nowa).

**Uwagi do poprawienia na Linuksie (dla trzech systemów)**
1. Okno 1000×700 (to samo co 1250×875 przy skali 125%): w ramce „Nagraj” segment „Oba naraz” wystaje poza ramkę i jest poziomy
   pasek przewijania ekranu Transkrypcja. Napisy i Ustawienia mieszczą się.
2. Napisy: w trakcie sesji i po Stop przewija się cała strona, więc tytuł i przycisk „Zatrzymaj” uciekają poza ekran. Lepiej,
   żeby przewijała się tylko ramka napisów.
3. Asystent na bardzo krótkim tekście (3 zdania) zapętla się: Bielik powtarza „(zatrzymuje się, by podkreślić)” bez końca, aż do
   „Przerwij”. Potrzebny limit długości odpowiedzi albo wykrywanie powtórzeń; może ostrzeżenie przy bardzo krótkim tekście.
4. Zapasowy model Asystenta przy niedziałającej Ollamie to Qwen 2.5 3B (słaby po polsku), a napisów Bielik. Ujednolicić na Bielika.
5. Wynik Asystenta znika po ponownym otwarciu pliku z Historii (`viewKey` w `App.tsx`); ewentualnie zapisywać go w historii.
6. Drobne: „3.5 s” / „2.2 s” z kropką w polskim oknie; przy „Tylko procesor” słowo „Wolniej” dwa razy (opis i plakietka);
   Intel HD 630 pokazuje „8.1 GB” (pamięć współdzielona), log mówi 128 MB VRAM; pasek boczny pokazuje „podgląd” do odświeżenia
   po zmianie `usage.json` (tylko przy ręcznym kasowaniu, nie problem dla klientów).

## Linux: poprawki i nowy wygląd 0.5.1 (2026-12-20)

Decyzja właściciela: wariant B z `docs/DESIGN.md` wchodzi do 0.5.1 na trzech systemach. Wersja w plikach: 0.5.1.

**Cztery punkty z testu bety 0.5.1-180 (niżej)**
1. ✅ Lista modeli AI pokazuje zapisany wybór (także niedostępny), a model zapasowy jest w ostrzeżeniu pod nią.
2. ✅ Cyrylica w tłumaczeniu jest wyłapywana tak jak znaki chińskie. Przy Qwen 2.5 3B i tłumaczeniu na polski program poleca Bielika.
3. ✅ Puste „urządzenie AI” w logu to wybór „Automatycznie”; log pisze teraz „automatycznie”.
4. Nie błąd: nagrania czekają w kolejce na „Transkrybuj”, a log pokazuje pięć plików przepisanych po jednym kliknięciu.

**Nowy wygląd**
- Pasek boczny i cztery ekrany: Transkrypcja, Napisy na żywo, Historia, Ustawienia. Ikony SVG, czcionki w paczce (OFL).
- Napisy włącza się na ich ekranie („Włącz napisy”); „Nagraj” na ekranie transkrypcji nagrywa bez napisów.
- Różnice wobec makiet: przy kartach nie ma czasów ani plakietki „Zalecana” (program nie zna szybkości karty),
  słownik został polem tekstowym, w kolejce jest procent bez „zostało ok. 2 min”.

**Do sprawdzenia w prawdziwym oknie na każdym systemie:** czcionki i odstępy, listy wyboru, okna (Escape), upuszczanie plików,
nagrywanie z trzech źródeł, napisy z tłumaczeniem i bez, rozmiar napisów, eksport, asystent AI, okno 1000×700.

## Windows: beta 0.5.1-180

Test 2026-12-20, Windows 10 Pro N 22H2, Core i5-7500 (4 rdzenie), 16 GB RAM, Claude + użytkownik. Kod `03a4e5d` z bundle'a.
`live.log` bety leży obok bundle'a w `wyniki/` (pendrive `WINDOWS-2026-12-19`).

**Budowanie**
- ✅ `npm ci`, potem `scripts\build-windows-beta.ps1` bez poprawek (11 min 40 s). Skrypt znalazł starą kompilację
  w nowym układzie (`C:\t\release\build\whisper-rs-sys\8b5ebe0ce935144d`, flagi `-nologo -MD -Brepro -W0`), wypisał
  „whisper.cpp was built without optimization, building it again” i po budowaniu kontrola przeszła.
- ✅ `CMakeCache.txt`: `CMAKE_C_FLAGS_RELEASE` i `CMAKE_CXX_FLAGS_RELEASE` = `-MD -O2 -Ob2 -DNDEBUG`, `GGML_NATIVE=OFF`.
- Instalator `SiloWhisper Beta_0.5.1-180_x64-setup.exe` (31,1 MiB, SHA-256 `4f462f59…eb5fb8`), zainstalowany `/S` na betę 172.

**Napisy na żywo: czas Whispera na kawałek (small, film TED, dźwięk systemowy, bez tłumaczenia)**

| Urządzenie | beta 172: auto / en | beta 180: auto / en | plik po nagraniu (beta 180) |
|---|---|---|---|
| Procesor | 98 s (auto) | **11,2–11,6 s / 5,7–6,3 s** | 86 s mowy w 33,8 s; 105 s w 50,9 s |
| RX 5500 XT | 2,1–2,4 s / 1,2–1,5 s | 2,05–2,18 s / 1,06–1,20 s | 149 s w 15,3 s |
| GT 1030 | 4,8–5,2 s / 2,6–2,9 s | 4,13–4,40 s / 2,37–2,76 s | 133 s w 30,5 s |

- ✅ Poprawka `/O2` działa: procesor ok. 16× szybciej, zgodnie z Linuksem (ok. 5 s). Karty bez pogorszenia (nawet trochę szybciej).
- Procesor a napisy: kawałki 2–10 s (średnio ok. 6,5 s), Whisper 6 s, co 2.–3. kawałek (wykrywanie języka) 11 s,
  więc napisy ledwo nadążają i opóźnienie powoli rośnie. Do transkrypcji pliku procesor jest dobry (2–3× szybciej niż nagranie).
- ✅ Pierwszy wiersz sesji opisuje komputer (system, 3 karty z VRAM, rdzenie, RAM).
- Przy tłumaczeniu (Bielik na tej samej karcie) Whisper na RX zwalnia: 1,1 → 1,5 s (en), 2,1 → 2,8 s (auto). Nadąża.

**Propozycja dopisku przy „Tylko procesor”** (`deviceCpu` w `src/i18n.ts`, teraz „(wolniej)”):
- pl: „Tylko procesor (wolniej; napisy na żywo mogą się opóźniać)”
- en: „Processor only (slower; live captions may lag behind)”
- de: „Nur Prozessor (langsamer; Live-Untertitel können sich verzögern)”
Uzasadnienie: na 4-rdzeniowym i5-7500 napisy są na granicy, a nie „nie działają”; na słabszym procesorze nie nadążą.
Wcześniejsza uwaga właściciela („bardzo wolno: transkrypcja tak, napisy na żywo raczej nie”) pochodziła z 98 s sprzed poprawki.

**Tłumaczenie (🌐 Tłumacz na: polski, RX 5500 XT)**
- ✅ „Wczytywanie modelu tłumaczenia: …” pojawia się i znika. Bielik 4.5B gotowy po 25,1 s (zimny start), potem 5,2–5,5 s.
  Kawałki zebrane w czasie wczytywania poszły razem (3 kawałki, 2,1 s) i tym razem pierwsze tłumaczenie jest po polsku.
- ✅ Stop w trakcie wczytywania: bez czerwonego błędu, w logu „tłumacz: przerwany przez Stop: Anulowano uruchamianie lokalnego silnika LLM.”
- ✅ Model z Ollamy (`qwen3.5:9b`), Ollama wyłączona: „ℹ Tłumaczy zapasowy model Bielik 4.5B v3.0 Instruct (Q8_0), bo Ollama
  nie odpowiada (wybrany model: qwen3.5:9b).” Zapasowy = Bielik, nie Qwen ✅. Do potwierdzenia: użytkownik wkleił komunikat
  dwa razy; nie wiadomo, czy na ekranie też był podwójny.
- ✅ Qwen 2.5 3B: chińskie „锻炼” złapane, „obce znaki, ponawiam”, potem „znowu obce znaki, zostaje oryginał”; do napisów nic nie trafiło.
- Jakość: Bielik dobry (drobne: „self-pity” → „samolubstwa”, „$2,000” w reklamie → „2000 złotych”). Qwen 2.5 3B na polski
  bardzo słaby: „Gratitude remplaces poczucie winy zjoyami” (francuski), „practicinga wdzięczności to jak moje humoru”.

**Do poprawienia na Linuksie**
1. ❌ **Lista modeli w Ustawieniach pokazuje inny model, niż tłumaczy napisy.** Wybór zapisany: `ollama:qwen3.5:9b`, Ollama
   wyłączona. Lista pokazuje model „w użyciu” z `check_llm_backend` (`summarize.rs:303`, `gguf_first = None`, więc pierwszy
   z listy: Qwen 2.5 3B), a napisy biorą `best_gguf("pl")` = Bielik (`translate.rs:199`). Użytkownik widzi „Qwen 2.5 3B”,
   tłumaczy Bielik, a ponowny wybór Qwena nic nie robi (ta sama wartość w `<select>`, brak `onChange`, `SettingsPanel.tsx:60–62, 169`).
   Obejście w teście: wybrać inny model, potem Qwena. Propozycja: lista pokazuje zapisany wybór (`activeLlmId`), a zapasowy
   model tylko w podpowiedzi pod nią; albo `check_llm_backend` dostaje ten sam `gguf_first` co napisy.
2. Zabezpieczenie przed obcymi znakami łapie tylko CJK. Qwen 3B wtrąca francuskie i angielskie słowa (łacinka); rozważyć
   ostrzeżenie przy Qwen 3B dla polskiego albo nie proponować go do pl. Cyrylica już zapisana w planie (log z Maca).
3. Po przełączaniu modeli w sesji z Qwenem log ma `urządzenie AI Some("")` (pusta wartość); model i tak ruszył na karcie. Sprawdzić skąd.
4. Obserwacja: dwie krótkie sesje z testu Stopu (3 s i 7 s) nie miały od razu wpisu „plik:”; trzy wpisy „plik:” (3,8 s, 6,7 s, 33,8 s
   mowy) pojawiły się dopiero po późniejszej sesji. Wygląda na opóźnioną kolejkę; sprawdzić w logu i kodzie kolejki.

**Inne z tej sesji:** na prośbę właściciela dodane serwery MCP Paddle (produkcja, OAuth) i Stripe, oba `--scope user`.
Na Linuksie zrobić to samo: `wyniki/DLA-LINUKSA.md` na pendrivie.

## Windows: napisy na żywo (2026-12-18)

Test 2026-12-19, Windows 10 Pro N 22H2, Claude + użytkownik. Karty: Radeon RX 5500 XT, GeForce GT 1030 (2 GB), Intel HD 630.
`live.log` z bety leży obok bundle'a w `wyniki/`. Uwaga: log obcina tekst do 120 znaków (oryginał od początku, tłumaczenie od końca).

**Kod i budowanie**
- ✅ Kod z bundle'a `51ee3a7`; `cargo test --lib` 161 OK / 10 ignorowanych, 0 ostrzeżeń; `npm run test:i18n` OK (pl, en, de).
- ✅ `npm run tauri dev` działa (Ustawienia i Napisy widać, brak „os error 32”). `capture_windows.rs` bez poprawek.
- ✅ `scripts/build-windows-beta.ps1` działa bez poprawek: beta 0.5.1-171, potem 0.5.1-172 (`962344c`). Osobne dane
  (`%APPDATA%\pl.hasz2k.ai-transkrypt.beta`), skrót na pulpicie z nową ikoną (silos), zwykłe 0.5.0 nietknięte.
- ⚠️ Ostrzeżenie kompilatora w release: `resample_to_16k` w `live/wav_tail.rs` nieużywane.

**Ustawienia**
- ✅ Lista „Urządzenie” pokazuje 3 karty i „Tylko procesor”; wybór zostaje po ponownym uruchomieniu.
- ✅ GGUF (Qwen 2.5 3B, Bielik 4.5B) działa na wybranej karcie; przy Ollamie pole urządzenia nieaktywne.
- ✅ NOWE `962344c` (zrobione na Windows na prośbę właściciela): gdy Ollama nie działa, jej modele znikały z listy bez słowa.
  Teraz jest podpowiedź „Ollama nie działa…” i przycisk „Sprawdź ponownie” (odświeża listę bez zamykania okna). Sprawdzone w becie 172.

**Napisy na żywo (model small, film TED, dźwięk systemowy), czas Whispera na kawałek**

| Urządzenie | dev: auto / en | beta: auto / en | 1. kawałek (beta) |
|---|---|---|---|
| RX 5500 XT | 2,1 s / 1,1–1,3 s | 2,1–2,4 s / 1,2–1,5 s | 5 s |
| GT 1030 | 4,5–4,9 s / 2,8 s | 4,8–5,2 s / 2,6–2,9 s | 14,5 s |
| Intel HD 630 | 39 s | 43 s | — |
| Procesor | 14,7 s / 7,8 s (gubi tekst) | ❌ 98 s na kawałek 6,8 s | — |

- ✅ Przycisk napisów widoczny, tekst po kilku sekundach; przy polu „Polski” i angielskim filmie napisy po angielsku.
- ✅ Stop szybki (także w trakcie pracy na procesorze); nagranie trafia do kolejki, pełna transkrypcja działa.
- ✅ Medium na RX: 7–8 s (auto) / 3,5–5 s (en) na 10 s kawałku, na granicy nadążania.
- ❌ **Procesor w becie (release) 98 s na kawałek 6,8 s, 100% CPU; w dev 14,7 s.** Dev = whisper z `GGML_NATIVE=ON` RelWithDebInfo,
  release = `NATIVE=OFF` (AVX2, FMA, F16C). Trop do sprawdzenia na Linuksie: `flash_attn(true)` z `51ee3a7`
  (`devices.rs::whisper_params`) włączone też dla procesora, a mierzone było tylko na karcie. Decyzja właściciela: nie badać dalej
  na Windows; przy „Tylko procesor” dopisać „bardzo wolno: transkrypcja tak, napisy na żywo raczej nie” (pl/en/de).
- ⚠️ Kawałek 3 s rozpoznany jako walijski („y gallwn ni'n ddweud”); kawałek 640 ms dał `[BLANK_AUDIO]` po 3,6 s pracy.
- ⚠️ Granica kawałka tnie słowa i zdania (np. „…a sex…” | „…cess.” zamiast „success”; „…but eventually realize.” | „She can't.”).
  Tłumaczenie dostaje pół zdania, więc tłumaczy gorzej. Do sprawdzenia: doklejanie niedokończonego zdania do następnego kawałka.
- ⚠️ Sesja „de” miała w logu dwa „koniec” z kawałkami pomiędzy (do wyjaśnienia).

**Mikrofon + dźwięk systemowy**
- ✅ Dwa źródła transkrybowane osobno, zdania się nie mieszają (small, film + mikrofon: 1,3–2,4 s, nadąża).
- ✅ Cisza (film zatrzymany, 40 s): zero kawałków, nic nie zmyśla.
- ❌ Medium w tym trybie na RX 5500 nie nadąża (9,9–19 s na 10 s kawałku, opóźnienie rośnie). Small wystarcza.

**Tłumaczenie**

| Model | Gdzie | Czas | Jakość (pl) |
|---|---|---|---|
| Bielik 4.5B Q8 (GGUF) | RX | 0,9–1,5 s | dobra, dużo lepsza niż Qwen |
| gemma4:e4b (Ollama) | RX | 1. 23,4 s (wczytywanie z pendrive'a), potem 1–2 s | dobra (jeden błąd: „captain” → „kapitału”) |
| qwen3.5:9b (Ollama) | RX | brak tłumaczeń w ~1 min sesji | — (za długie wczytywanie, za duży obok Whispera) |
| Qwen 2.5 3B Q4 (GGUF) | RX | 0,3–3,8 s | ❌ słaba: w 14 parach 3 dobre, 4 znośne, 7 złych |

- ✅ Najpierw szary oryginał, potem tłumaczenie; czas w stopce. Niemiecki (Qwen 2.5 3B) lepszy niż polski.
- ❌ **Qwen 2.5 3B wtrąca chińskie znaki i angielskie słowa** („Jak rozwiązać sznury, które je牢你？”, „Nie wierź w一切都你思考的…”,
  „w spite jej zdolności”), zmienia sens („unfulfilled” → „niepełnosprawność”) i rodzaj („on” zamiast „ona”).
- ⚠️ Pierwsze tłumaczenie (2 kawałki zebrane podczas startu modelu) bywa po angielsku.
- ⚠️ Gdy wczytywanie modelu trwa dłużej niż sesja, nie ma żadnego tłumaczenia, komunikatu ani wpisu w logu (Stop przerywa czekanie po cichu).
- ✅ Po Stop llama-server znika (sprawdzone dwa razy); model w Ollamie zostaje w pamięci ok. 5 min, to normalne.
- ⚠️ Ollama wyłączona przy wybranym modelu z Ollamy: program po cichu bierze zapasowy GGUF (tu Qwen 2.5 3B), komunikatu
  „Tłumaczenie niedostępne” nie ma. **Decyzja właściciela: zapasowy model zostaje**, ale z informacją. Sam komunikat (bez Ollamy
  i bez GGUF) nie był sprawdzany na Windows; zrobić test automatyczny.

**Do zrobienia na Linuksie przed 0.5.1 (kolejność zatwierdzona przez właściciela 2026-12-19)**
1. ✅ Procesor (2026-12-19): główna przyczyna to whisper.cpp bez `/O2` w wersji release na MSVC (crate `cmake` nadpisuje flagi;
   dotyczy też wydanego 0.5.0). Na Linuksie, small, 6,8 s dźwięku: 60 s bez optymalizacji, 4,8 s z nią. `flash_attn` na
   procesorze dokłada 30%, więc jest już tylko dla kart. Flagi: `docs/WINDOWS.md`, pilnuje ich `src-tauri/build.rs`.
   **Do sprawdzenia na Windows:** nowa beta i czas na procesorze (na Linuksie w release ok. 5 s na kawałek).
   Zostaje dopisek przy „Tylko procesor” (pl/en/de): treść ustalić po tym pomiarze.
2. ✅ Informacja pod ramką napisów, gdy tłumaczy zapasowy model: nazwa, powód i wybrany model (2026-12-19, sprawdzić w becie).
   Sytuacja bez Ollamy i bez modeli ma test automatyczny (`no_backend_without_ollama_and_models`).
3. ✅ Zapasowy model według języka: do polskiego Bielik 4.5B, jeśli jest pobrany (2026-12-19).
4. ✅ Znaki CJK w tłumaczeniu: jedno ponowienie z ostrzejszym poleceniem, a po drugim błędzie zostaje oryginał (2026-12-19).
5. ✅ „Wczytywanie modelu tłumaczenia…” podczas startu modelu (Ollama wczytuje go od razu, nie przy pierwszym zdaniu);
   Stop w tym czasie nie pokazuje błędu, a log podaje, ile kawałków zostało bez tłumaczenia (2026-12-19).
6. ✅ `live.log`: pełny tekst w becie, w zwykłym wydaniu tylko liczba znaków (prywatność). Dochodzi opis komputera, czas wczytania
   modelu i czas transkrypcji pliku (2026-12-19).
7. ✅ Usunięte nieużywane `resample_to_16k` (2026-12-19).
8. Potem test bety na Linuksie, wersja 0.5.1, paczki Linux i macOS, podpisy, `latest.json`, archiwa, opis; instalator Windows
   z ostatecznego commita (GitHub CI albo krótka sesja Windows).

## Panel ustawień i wybór karty (2026-12-18)

- Przycisk „⚙ Ustawienia” zamiast „Modele AI”: silnik (Mac), modele, urządzenie (automatycznie, karta, procesor), wycinanie ciszy,
  słownik, język programu. Projekt: `docs/superpowers/specs/2026-12-18-panel-ustawien-design.md`.
- Kod: `src-tauri/src/commands/devices.rs`, `src/components/SettingsPanel.tsx`.
- Pomiar napisów na żywo (model small, kawałki 6–10 s): RX 5500 XT 0,3–0,4 s, GT 1030 3,5–7 s, Intel HD 630 5,5–8 s, procesor ok. 10 s (nie nadąża).
- Stop czeka na wątek napisów najwyżej 2 s (na procesorze trwało to 7 s).
- Test właściciela (beta 0.5.1-169): z językiem „Polski” i angielskim filmem Whisper sam „tłumaczył”. Napisy na żywo zawsze
  rozpoznają teraz język same; pole języka dotyczy tylko pełnej transkrypcji.
- Ta sama beta zamknęła się (SIGABRT, wyjątek C++) przy medium na GT 1030; prawdopodobnie brak pamięci karty (1994 z 2048 MiB),
  nie odtworzone. Program ostrzega teraz o za małej pamięci (`check_device_memory`), a napisy na żywo wtedy nie startują.
- Szybkość (2026-12-18): „flash attention” włączone (medium na RX 5500: 59 → 35 s dla 4 min nagrania, WER bez zmian; polski na medium
  nieporównany), wykrywanie ciszy na 1 wątku zamiast 4 (4 rdzenie: 53 → 0,9 s na minutę dźwięku), język napisów na żywo
  rozpoznawany na początku, a potem co 4. kawałek (`LangTracker`).
- Własna ikona (silos z falą dźwięku): źródło `docs/icon.svg`, pliki z `npm run tauri icon` w `src-tauri/icons/`.
- Bety: `scripts/build-linux-beta.sh` (AppImage), `scripts/build-windows-beta.ps1` (NSIS, jeszcze nieuruchomiony na Windows).
- Mac: zainstalowana beta 0.5.0-165 zostaje bez zmian; panel trafi tam w wersji finalnej (decyzja właściciela).

## Wydanie 0.4.5: stan (2026-12-13)

- [x] Wersja 0.4.5, README, scalenie `main`, limit rozpoznawania mówców wyłączony, budowanie paczek Linux i Windows na GitHubie
      (`.github/workflows/packages.yml`; próbna budowa całości na Linuksie przeszła, na GitHubie jeszcze nieuruchomiona).
- [x] Paczki Linux z GitHuba (przebieg 49129478550, commit `83d0ad1`, kod programu jak w `49c9f3b`): glibc najwyżej 2.38, AppImage i tar.gz
      uruchamiają się na CachyOS, serwer AI widzi obie karty. Leżą w `/mnt/dysk-sda/SiloWhisper-0.4.5-wydanie`.
- [x] Test użytkownika na Linuksie (AppImage): transkrypcja, rozpoznawanie mówców z własnymi imionami, nagranie „Ja”/„System” i eksport SRT ✅
      (numeracja i kolejność poprawne, podpis przy każdej zmianie mówcy, napisy nakładają się tylko, gdy obie strony mówią naraz).
      Asystent AI (streszczenie) ✅. Debian i Ubuntu: nie uruchamiano.
- [x] Zapasowy instalator Windows z GitHuba (ten sam przebieg): `/mnt/dysk-sda/SiloWhisper-0.4.5-wydanie/zapas-windows-z-githuba`, nieuruchamiany.
- [x] Paczka na Macu z `49c9f3b`: dmg i `.app.tar.gz` w `~/SiloWhisper-0.4.5-release` (kopia na Linuksie: `/mnt/dysk-sda/SiloWhisper-0.4.5-wydanie`).
      Test użytkownika ✅. Aktualizacja (krok 9) ✅: 0.4.5-200 → 0.4.5 przez lokalny serwer i klucz testowy, po niej aplikacja identyczna z wydaniem.
      dmg SHA-256 `5135de87a887ea2cf5bea910dd8fc11f97f0578e23ad87b50628522b5d75bacc`.
- [x] Instalator Windows z `1e88dc9` (kod programu jak w `49c9f3b`): test użytkownika i aktualizacja ✅, patrz „Windows: wyniki 0.4.5”.
      Plik na pendrivie w `WYDANIE-0.4.5/windows/`, SHA-256 `cae1c0c0c8504698e1c6e994d6b3a69619d085084c3269979d8404cd8f23deeb`.
- [x] Test aktualizacji (krok 9) na trzech systemach: Linux 2026-12-11 (0.4.90 → 0.4.91), macOS i Windows 2026-12-13 (0.4.5-200 → 0.4.5).
- [ ] Eksport SRT z nagrania „Ja”/„System” na Macu: brak osobnego potwierdzenia (Linux i Windows ✅).
- [x] Podpisy `.sig` (sprawdzone kluczem publicznym z `tauri.conf.json`), `latest.json` i opis wydania: `/mnt/dysk-sda/SiloWhisper-0.4.5-wydanie`.
- [ ] Merge do `main`, tag, tarball źródeł z tagu, wydanie (po zgodzie użytkownika). Potem AUR (`silowhisper-bin` z tar.gz).

## Windows: ZACZNIJ TU (2026-12-13, paczka do wydania 0.4.5)

Cel: zbudować na Windows instalator 0.4.5, sprawdzić go i aktualizację, a gotowy plik zanieść na pendrivie na Linuksa.
Stamtąd użytkownik wyśle wydanie na GitHub razem z paczkami Linux i macOS.

**Zasady:** użytkownik nie zna Windowsa: jedno polecenie naraz, zawsze mów, w którym PowerShellu. Po polsku.
Nie rób wydania, tagu, merge do `main` ani `git push`. **Nie zmieniaj kodu programu.** Paczki Linux i macOS powstały z `49c9f3b`
(późniejsze commity to tylko dokumentacja); poprawka w kodzie oznacza budowanie wszystkich paczek od nowa, więc opisz błąd i zapytaj.
Nie proś o klucz podpisu właściciela i nie szukaj go: zostaje na Linuksie, tam powstanie prawdziwy `.sig`.
Na Windows paczka instalacyjna i aktualizacyjna to **ten sam plik** `SiloWhisper_0.4.5_x64-setup.exe`.

Ścieżki: kod `C:\dev\SiloWhisper`, budowanie `C:\t`, pendrive `D:` (sprawdź literę), `$P = "D:\WINDOWS-2026-12-13"`.
Wszystkie polecenia w **jednym** zwykłym PowerShellu (nie administratora), bo zmienne znikają po zamknięciu okna.
Gdy PowerShell blokuje `npm`/`npx`, użyj `npm.cmd`/`npx.cmd`.

1. **Kod.** `git status` ma być czysty (pliki nieśledzone zostaw), potem:
   ```powershell
   cd C:\dev\SiloWhisper
   $P = "D:\WINDOWS-2026-12-13"
   git switch feat/v0.4.5
   git fetch "$P\SiloWhisper.bundle" feat/v0.4.5
   git merge --ff-only FETCH_HEAD
   Select-String '"version"' package.json    # ma być 0.4.5
   ```
   Sprawdź wolne miejsce na `C:` (około 10 GB). Gdy brakuje, zaproponuj usunięcie `C:\t\debug`.
2. **Przygotowanie.** `GGML_NATIVE=OFF` jest konieczne: inaczej whisper.cpp kompiluje się pod ten jeden procesor.
   Sama zmienna nie wystarczy, bo cargo użyje starej kompilacji, dlatego `cargo clean`:
   ```powershell
   $env:CARGO_TARGET_DIR = "C:\t"
   $env:GGML_NATIVE = "OFF"
   $env:CMAKE_C_FLAGS_RELEASE = "-MD -O2 -Ob2 -DNDEBUG"
   $env:CMAKE_CXX_FLAGS_RELEASE = $env:CMAKE_C_FLAGS_RELEASE
   npm ci
   powershell -ExecutionPolicy Bypass -File scripts\fetch-llama.ps1
   powershell -ExecutionPolicy Bypass -File scripts\build-diarize.ps1
   cd src-tauri; cargo clean --release -p whisper-rs-sys; cd ..
   ```
3. **Instalator do wydania:**
   ```powershell
   [IO.File]::WriteAllText("C:\t\bez-podpisu.json", '{"bundle":{"createUpdaterArtifacts":false}}')
   npm run tauri build -- --config C:\t\bez-podpisu.json
   Get-ChildItem C:\t\release\build -Recurse -Filter CMakeCache.txt | Where-Object FullName -like '*whisper-rs-sys*\out\build\CMakeCache.txt' | Select-String '^GGML_NATIVE:'
   New-Item -ItemType Directory -Force C:\t\wydanie | Out-Null
   Copy-Item C:\t\release\bundle\nsis\SiloWhisper_0.4.5_x64-setup.exe C:\t\wydanie\
   Get-FileHash C:\t\wydanie\SiloWhisper_0.4.5_x64-setup.exe
   ```
   Musi być `GGML_NATIVE…=OFF`. Przy `ON` nie idź dalej. Zapisz SHA-256. Tego pliku już nie buduj od nowa.
4. **Starsza wersja testowa** (`0.4.5-200` jest niższa niż `0.4.5`), z jednorazowym kluczem i lokalnym serwerem:
   ```powershell
   $T = "C:\t\test-aktualizacji"
   Copy-Item "$P\test-aktualizacji" $T -Recurse -Force
   npx tauri signer generate --ci -p test -w "$T\test.key"
   node "$T\aktualizacja.mjs" config "$T\test.key.pub" 0.4.5-200 "$T\test.json"
   npm run tauri build -- --config "$T\test.json"
   npx tauri signer sign -f "$T\test.key" -p test C:\t\wydanie\SiloWhisper_0.4.5_x64-setup.exe
   ```
   Powstają `C:\t\release\bundle\nsis\SiloWhisper_0.4.5-200_x64-setup.exe` i **testowy** plik `.sig` obok instalatora do wydania.
5. **Test aktualizacji.** W drugim PowerShellu uruchom serwer (okno ma zostać otwarte):
   ```powershell
   node C:\t\test-aktualizacji\aktualizacja.mjs serwer C:\t\wydanie\SiloWhisper_0.4.5_x64-setup.exe 0.4.5
   ```
   - [ ] Użytkownik zamyka SiloWhisper, instaluje `0.4.5-200` (na zainstalowaną 0.4.5-106) i uruchamia.
   - [ ] Widać pasek „Dostępna nowa wersja 0.4.5”, a „Co nowego” pokazuje „Test aktualizacji Windows”.
   - [ ] „Zainstaluj i uruchom ponownie”: pobieranie, instalacja, program sam startuje.
   - [ ] W Zainstalowanych aplikacjach jest wersja 0.4.5 (jedna pozycja SiloWhisper), pasek aktualizacji zniknął.
   - [ ] Modele, ustawienia, historia i licencja zostały.
   Po aktualizacji zainstalowany jest dokładnie ten plik, który pójdzie na GitHub. Zatrzymaj serwer (Ctrl+C).
6. **Krótki test 0.4.5** (z menu Start):
   - [ ] Transkrypcja pliku po polsku.
   - [ ] „Mikrofon + dźwięk systemowy”, 20 s: w tekście „Ja” i „System”, po Stop słuchawki wracają do stereo.
   - [ ] Rozpoznawanie mówców na nagraniu **dłuższym niż 3 minuty**: bez licencji działa do końca (limit wyłączony w 0.4.5).
         Użytkownik ma licencję: usuń ją na czas testu tylko za jego zgodą i po upewnieniu się, że ma klucz pod ręką.
   - [ ] Eksport SRT i DOCX, polskie znaki. Asystent AI: krótkie streszczenie.
7. **Na pendrive.** Testowy `.sig` nie może tam trafić:
   ```powershell
   $W = "D:\WYDANIE-0.4.5\windows"
   New-Item -ItemType Directory -Force $W | Out-Null
   Copy-Item C:\t\wydanie\SiloWhisper_0.4.5_x64-setup.exe $W
   Get-FileHash "$W\SiloWhisper_0.4.5_x64-setup.exe" | Format-List | Out-File "$W\SHA256.txt" -Encoding ascii
   Remove-Item C:\t\test-aktualizacji -Recurse
   Remove-Item C:\t\wydanie\*.sig
   ```
   SHA-256 ma być taka sama jak w punkcie 3.
8. **Koniec.** Wyniki (✅/❌, uwagi, SHA-256) dopisz w `docs/HANDOFF.md` pod „Windows: wyniki 0.4.5”, krok 9 w `docs/PLAN.md`, commit
   (bez push), potem `git bundle create D:\WYDANIE-0.4.5\windows\SiloWhisper.bundle feat/v0.4.5`.
   Skopiuj do `D:\WYDANIE-0.4.5\windows\` nowe pliki pamięci i nowe lekcje pomocnika. Przypomnij o bezpiecznym wysunięciu pendrive'a.

**Gdy coś nie działa:** pasek aktualizacji się nie pokazuje → czy okno serwera wypisało `/latest.json`? Jeśli nie, uruchomiona jest inna
wersja programu. Błąd podpisu → `.sig` zrobiono dla innego pliku albo innym kluczem; powtórz ostatnie polecenie z punktu 4.

## Windows: wyniki 0.5.0 (2026-12-15/16, Windows 10 Pro N 22H2, Claude + użytkownik)

- ✅ Kod z bundla: `feat/v0.5.0` = `1165f75`, bez zmian w kodzie programu.
- ✅ `cargo test`: 126 OK, 7 ignorowanych (instrukcja podawała 127; różnica tylko w liczbie). `npm run test:i18n`: pl, en, de OK.
- ✅ Instalator `SiloWhisper_0.5.0_x64-setup.exe` (32 640 197 B), `GGML_NATIVE=OFF`.
  SHA-256 `7A0CE8D1DCFC94D536CF6A92937CE27182055A46929CE62C3C1D99EB1F2FAC25` (ta sama po kopii na pendrive).
- ✅ Aktualizacja 0.5.0-200 → 0.5.0 przez lokalny serwer i klucz testowy: pasek z wersją i opisem, instalacja, jedna pozycja
  SiloWhisper 0.5.0 w systemie, dane zostały. Testowy `.sig` i katalog testu usunięte.
- ✅ Transkrypcja (Whisper Medium, WER tym samym skryptem co na Macu): PL pl1 10,7% (Mac 10,6%), EN en1 2,4% (Mac/Apple 2,6%),
  DE de3 10,6% (Mac/Apple 15,3%), DE de1-sterntaler 9,3%. SRT w `WYDANIE-0.5.0/windows/wyniki/`.
- ✅ Interfejs DE: wszystko po niemiecku. Brak pola „Silnik”, brak plakietki „Wersja darmowa”, licencja „🔑 Pro”.
- ✅ Mówcy en1 (`en1-mowca.srt`): poprawnie; samotne słowa („Edwards.”, „burst.” 0,08 s, „brook.”, „seam.”) po pauzach lektora
  >1 s, czyli dozwolony wyjątek; bez mówców ten sam podział Whispera. Pomysł na później: doklejać bardzo krótkie końcówki.
- ✅ „Mikrofon + dźwięk systemowy” ze słuchawkami Bluetooth JBL TUNE510BT (mikrofonu USB nie było): „Ja” i „System” w SRT
  (`mikrofon-system-jbl.srt`), po Stop słuchawki wracają do stereo.
  Uwaga: pierwsze próby (wyjście domyślne i wybrane JBL Stereo) kończyły się „Nie można odczytać formatu urządzenia: Failed to get
  mix format … -2004287480” (`0x88890008`, `capture_windows.rs` `pick_device`). Windows kończył wtedy aktualizację; po niej działa.
  Kod nagrywania bez zmian od 0.4.5, więc przyczyna najpewniej po stronie Windows. Na później: komunikat mógłby radzić
  ponowne podłączenie słuchawek, a przy błędzie warto spróbować jeszcze raz po krótkiej chwili.
- ✅ Niskie okno z kolejką plików: lista się nie zgniata.
- ✅ Asystent AI: streszczenie po polsku. Przy 8-sekundowym nagraniu model dopisał punkty, których w nagraniu nie było
  (normalne dla tak krótkiego tekstu, nie blokuje).
- ⬜ `.webm` nie sprawdzono (opcjonalne, brak pliku).
- ⚠️ Do następnej wersji: raport diagnostyczny zawsze po polsku (napisy na sztywno w `diagnostics.rs`, bez i18n).

## Windows: wyniki 0.4.5 (2026-12-13, Windows 10 Pro N 22H2, Claude + użytkownik)

- ✅ Kod z bundla: `feat/v0.4.5` = `1e88dc9`, `package.json` 0.4.5.
- ✅ Instalator `SiloWhisper_0.4.5_x64-setup.exe` (32 610 780 B), `GGML_NATIVE:BOOL=OFF` w `CMakeCache.txt` whisper-rs-sys.
  SHA-256 `CAE1C0C0C8504698E1C6E994D6B3A69619D085084C3269979D8404CD8F23DEEB` (ta sama po podpisie testowym i po kopii na pendrive).
- ✅ Aktualizacja (krok 9): 0.4.5-200 (na 0.4.5-106) → 0.4.5 przez lokalny serwer i jednorazowy klucz testowy. Pasek „Dostępna nowa wersja 0.4.5”,
  „Co nowego”, instalacja i ponowny start; serwer zapisał `/latest.json` i pobranie instalatora. W systemie jedna pozycja SiloWhisper 0.4.5.
  Modele, ustawienia, historia i licencja zostały. Po aktualizacji zainstalowany jest dokładnie plik do wydania.
- ✅ Test 0.4.5 z menu Start: transkrypcja pliku po polsku, „Mikrofon + dźwięk systemowy” („Ja”/„System”, słuchawki wracają do stereo),
  eksport SRT i DOCX z polskimi znakami, streszczenie asystenta AI.
- ✅ Rozpoznawanie mówców na nagraniu dłuższym niż 3 min, **z licencją** (decyzja użytkownika: licencji nie usuwano). Bez licencji nie sprawdzono.
- Klucz testowy i testowy `.sig` usunięte; na pendrivie tylko instalator, `SHA256.txt`, bundle, pamięć i lekcje. Prawdziwy `.sig` robi Linux.

## Linux: powrót z Windows (2026-12-13, zrobione)

Praca wraca na Linuksa. Kod przyszedł z Windows w pliku `SiloWhisper.bundle` na pendrivie TRANSKRYPT
(folder `LINUX-2026-12-13`, opis w `INSTRUKCJA.txt`), bo commitów jeszcze nie wysłano na GitHub.
1. Pobierz gałąź z pliku (`git fetch <pendrive>/LINUX-2026-12-13/SiloWhisper.bundle feat/v0.4.5`, potem `git merge --ff-only FETCH_HEAD`)
   i zapytaj użytkownika o zgodę na `git push`. Sprawdź „Check” na GitHubie na trzech systemach.
2. Poprawka napisów SRT/VTT (`b4c0207`) dotyczy też Linuksa i macOS: sprawdzić eksport nagrania „Ja”/„System” w aplikacji.
3. Dalej: krok 9 (aktualizacje) na macOS i Windows albo sprawy z listy „Odłożone” niżej. Decyduje użytkownik.

## NOWE 2026-12-13: Windows ma kroki 1–8

Windows 10 (RX 5500 XT), słuchawki Bluetooth JBL TUNE510BT i soundbar; mikrofonu USB nie było, więc go nie sprawdzono.
Kroki 1–8 działają w zainstalowanej aplikacji (instalator NSIS, wersja 0.4.5-106). Krok 9 (aktualizacje) później, razem z macOS.
- **Mikrofon + dźwięk systemowy** (`b46be0e`): słuchawki Bluetooth nie grają stereo przy otwartym mikrofonie, więc na czas
  nagrania domyślne wyjście Windows przełącza się na zestaw słuchawkowy tego samego urządzenia (`audio_route_windows.rs`,
  nieudokumentowany `IPolicyConfig`, dopasowanie po ContainerId), a po Stop wraca. Sprawdzone: film słychać, stereo wraca.
- **Model ciszy w instalatorze** (`8b6092c`): `tauri.windows.conf.json` wymienia zasoby ręcznie i brakowało `resources/vad`.
  Wersja deweloperska też go nie ma (`C:\t\debug\resources\vad` trzeba skopiować ręcznie), więc VAD tam po cichu się wyłącza.
- **SRT/VTT z dwóch ścieżek** (`b4c0207`): napisy układane po czasie, podpis „Ja”/„System” przy każdej zmianie mówcy
  (dotyczy wszystkich systemów).
- Wycinanie ciszy na samym dźwięku systemowym z pauzami: bez VAD napisy „[muzyka]” w pauzach i zgubione słowa, z VAD poprawnie.
  W nagraniu mieszanym cisza jest wycinana zawsze, niezależnie od przełącznika.

**Odłożone (wszystkie systemy):** zamknięcie aplikacji w trakcie nagrania mieszanego nie przywraca wyjścia (Linux tak samo);
licznik kolejki po wznowieniu pokazuje „plik 1 z 25” zamiast „plik 3 z 27”; zmyślony tekst Whispera z szumu mikrofonu w ścieżce
„Ja”; bardzo krótkie napisy (0,02 s) z czasów słów długiego segmentu; test Windows 11 i mikrofonu USB.

## Windows: instrukcja z 2026-12-12 (zrobione)

Linux ma wszystkie kroki v0.4.5. macOS ma kroki 1–8 (użytkownik, Beta 0.4.5-101); zostały aktualizacja (krok 9) i eksport VTT/PDF.
**Teraz kolej na Windows.** Użytkownik nie zna Windowsa: podawaj po jednym poleceniu do wklejenia i mów, w którym PowerShellu
(zwykły czy administratora). Odpowiadaj po polsku. Przeglądy rób lokalnym pomocnikiem (`helper`), bez `/100x`.
Nie rób wydania, tagu ani merge do `main`. Przed `git push` zapytaj użytkownika.

1. **Kod i narzędzia** (`C:\dev\SiloWhisper`, `CARGO_TARGET_DIR=C:\t`):
   `git status` (ma być czysto), `git pull --ff-only`, `npm ci`,
   `powershell -ExecutionPolicy Bypass -File scripts\fetch-llama.ps1`,
   `powershell -ExecutionPolicy Bypass -File scripts\build-diarize.ps1` (nowe od v0.4.5: rozpoznawanie mówców),
   `npm run build`, `cd src-tauri; cargo test; cd ..`. Wszystko musi przejść.
   Sprawdź też wynik na GitHubie (Actions, „Check”, zadanie Windows); poprawka ścieżki modułu mówców to `01bde0e`.
2. **Napisz nagrywanie mikrofonu i dźwięku systemowego naraz** w `src-tauri/src/commands/capture_windows.rs`. Wzór: `capture_macos.rs`.
   - Wydziel z `start_system_capture` funkcję, która nagrywa jedno źródło do podanego pliku, i użyj jej dwa razy.
     Sesja: jedno nagranie albo dwa (mikrofon + system) z plikami `silowhisper-mix-mic-<czas>.wav` i `silowhisper-mix-sys-<czas>.wav`.
   - Najpierw mikrofon, potem dźwięk systemowy: otwarcie mikrofonu Bluetooth przełącza słuchawki w tryb zestawu słuchawkowego,
     a domyślne wyjście może się wtedy zmienić. Wyjście wybrane przez użytkownika (`system_id`) ma być użyte.
   - Błąd drugiego źródła zatrzymuje pierwsze i usuwa jego plik. Sprawdź, że mikrofon to wejście, a system to wyjście.
   - Stop: zamknij oba pliki w tej samej chwili (mikser wyrównuje ścieżki do końca), potem zatrzymaj strumienie,
     wywołaj `mix_wav_files(mic, sys, ai_transkrypt_capture.wav)`. Surowe pliki usuń tylko po udanym miksie.
   - `silence_keepalive` zostaje przy dźwięku systemowym: bez niego loopback gubi ciszę i ścieżki się rozjadą.
   - Ustaw `MIX_SUPPORTED = true`. Osobna transkrypcja z podpisami „Ja” i „System” działa wtedy bez dalszych zmian (kod wspólny).
3. **Testy z użytkownikiem** (`npm run tauri dev`), słuchawki na uszach, język polski:
   - [ ] „Mikrofon + dźwięk systemowy”, 20 s: użytkownik mówi w trakcie filmu. W tekście są „Ja” i „System”.
         Mikrofon USB i Bluetooth (JBL); film nie pauzuje, po nagraniu słuchawki wracają do jakości muzycznej.
   - [ ] Sam dźwięk systemowy i sam mikrofon nadal działają, także zaraz po nagraniu mieszanym.
   - [ ] Kolejka 2–3 plików i folder, anulowanie i wznowienie; słownik; historia z wyszukiwaniem po ponownym uruchomieniu.
   - [ ] Wycinanie ciszy (w logu `[vad] mowa …`), rozpoznawanie mówców na rozmowie dwóch osób.
   - [ ] Eksport SRT, VTT, DOCX, PDF i TXT: polskie znaki, podpisy mówców. Nakładające się napisy „Ja”/„System” w SRT nie były jeszcze sprawdzane.
4. **Instalator:** `npm run tauri build`. Paczki aktualizacji wymagają klucza podpisu, którego celowo nie ma na Windows:
   do testu wyłącz je przez `-- --config` z `{"bundle":{"createUpdaterArtifacts":false}}`. Zainstaluj i powtórz pierwszy test.
   Test samej aktualizacji (krok 9) robimy później, wspólnie z Linuksem.
5. **Koniec:** ✅/❌ w kolumnie Windows w `docs/PLAN.md`, uwagi w tej sekcji, commit, zgoda użytkownika, `git push`.

## NOWE 2026-12-10: kierunek rozwoju po v0.4.5

Wycinanie ciszy (Silero VAD) weszło do v0.4.5 jako **krok 7**; diaryzacja to teraz krok 8, auto-aktualizacje krok 9.
W `docs/PLAN.md` jest nowa sekcja „Po v0.4.5: kierunek rozwoju”: AUR, Push-to-Talk,
napisy na żywo, asystent spotkań, model Open Core. Nic z tego jeszcze nie zaczynaj, dalej obowiązują kroki v0.4.5.

## NOWE 2026-12-10: v0.4.0 kompletne na wszystkich systemach

Na macOS działa już nagrywanie z mikrofonu (cpal / CoreAudio, commit `1cee7ef`, test na iMacu M1: wbudowany mikrofon
i dźwięk systemowy ✅). Tego brakowało z v0.4.0. Teraz Linux, macOS i Windows nagrywają dźwięk systemowy i mikrofon
(osobno). Na Linuxie nic z tym nie trzeba robić: dalej krok 1 z `docs/PLAN.md`.

## NOWE 2026-12-10: zmiana nazwy na SiloWhisper — test aktualizacji (Linux, potem macOS)

Aplikacja nazywa się teraz **SiloWhisper** (dawniej AI-transkrypt). Projekt: `docs/superpowers/specs/2026-12-10-rename-silowhisper-design.md`,
plan: `docs/superpowers/plans/2026-12-10-rename-silowhisper.md` (to jest zadanie 5 z planu).
Zmieniono tylko to, co widać: `productName` i tytuł okna (`tauri.conf.json`), nagłówki (`i18n.ts`), README i linki.
**Celowo NIE zmieniono** `identifier` (`pl.hasz2k.ai-transkrypt`), kluczy `localStorage`, nazw crate'ów ani sidecara.
Dzięki temu modele i ustawienia z v0.4.0 mają zostać. To trzeba teraz potwierdzić na prawdziwej instalacji.
Repozytorium na GitHubie nazywa się od 2026-12-10 `hasz2k/SiloWhisper` (stare adresy przekierowują). Na Macu i Windows raz wykonaj:
`git remote set-url origin https://github.com/hasz2k/SiloWhisper.git`

**Po teście Maca (2026-12-10, Linux):** zmieniono jeszcze plik programu na `silowhisper` (`mainBinaryName`, w `.app`: `Contents/MacOS/silowhisper`)
i teksty próśb o uprawnienia w `Info.plist` (były „AI-transkrypt wymaga…”). Nie trzeba powtarzać testu teraz. Przy budowie dmg przed wydaniem
sprawdź tylko, że aplikacja startuje, okno uprawnień mówi „SiloWhisper” i nagrywanie działa.

### macOS: ✅ SKOŃCZONE 2026-12-10. Nic tu już nie rób
Instrukcja zostaje tylko dla porządku. Wyniki są niżej, w sekcji „macOS: wyniki”.

#### macOS: co było do zrobienia (Claude na Macu prowadzi, użytkownik klika)
Nie rób wydania, tagu ani merge do `main`.
1. Kod: `git fetch && git switch feat/v0.4.5 && git pull --ff-only && npm ci && bash scripts/fetch-llama.sh && bash scripts/build-diarize.sh`.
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

### macOS: wyniki (2026-12-10, iMac M1, Claude + użytkownik)
- ✅ Kroki 1–2: `npm run build` OK, `cargo test` 36 OK (1 ignored).
- ✅ Krok 3: `SiloWhisper_0.4.0_aarch64.dmg` (18,7 MiB,
  SHA-256 `a246433caee5cf4063f04d2411d7afc0f06f5d5e5e922513052f920d398cd02b`), w środku `SiloWhisper.app`.
  `CFBundleName`/`CFBundleDisplayName` = SiloWhisper, `CFBundleExecutable` = `ai-transkrypt`, identifier bez zmian.
- ✅ Krok 4: stara `ai-transkrypt.app` 0.4.0 w `/Applications`, modele `small`, `medium`, `qwen2.5-3b` pobrane.
- ✅ Nazwa „SiloWhisper” w Docku, na pasku menu i w tytule okna (potwierdził użytkownik).
- ✅ Modele widoczne bez ponownego pobierania, kreator się nie pokazał, model i język zostały
  (użytkownik; klucze `localStorage` z v0.4.0 nietknięte).
- ✅ Transkrypcja działa (potwierdził użytkownik).
- ✅ Nagrywanie dźwięku systemowego działa (nagranie 35 s z 10:56). Uprawnienie „Nagrywanie ekranu i dźwięku”
  trzeba było nadać od nowa.
- ❌ / ⚠️ **Dwie aplikacje w `/Applications`** (`ai-transkrypt.app` i `SiloWhisper.app`) z tym samym identifierem
  `pl.hasz2k.ai-transkrypt` mylą macOS. Ikona w Docku, Spotlight i przycisk „Zakończ i otwórz ponownie” w oknie uprawnień
  otwierały **starą** `ai-transkrypt.app` (macOS otwiera aplikację po identifierze, nie po ścieżce). Gdy jedna kopia działa,
  otwarcie drugiej tylko przełącza na tę pierwszą. Po zamknięciu starej i otwarciu `SiloWhisper.app` po ścieżce wszystko działało.
  Kodu nie zmieniono. Użytkownik wybrał (a), zrobione: ostrzeżenie w README (EN i PL) i punkt w zasadach wydania w `docs/PLAN.md`. Opcje były: (a) w README i opisie wydania napisać „najpierw usuń starą ai-transkrypt.app”,
  albo (b) zostawić nazwę pliku `.app` jak dawniej, a „SiloWhisper” pokazywać tylko w interfejsie.
- ✅ Stara `ai-transkrypt.app` usunięta (przez użytkownika). Potem `open -b pl.hasz2k.ai-transkrypt` otwiera
  `SiloWhisper.app`, a modele (`small`, `medium`, `qwen2.5-3b`) są nadal w `~/Library/Application Support/pl.hasz2k.ai-transkrypt/models`.
  Czyli po usunięciu starej kopii aktualizacja działa w pełni.

### macOS: ponowne sprawdzenie po zmianie `mainBinaryName` (2026-12-10, po commitach Linuxa `c90debf`, `d248386`)
- ✅ dmg przebudowany: `SiloWhisper_0.4.0_aarch64.dmg`,
  SHA-256 `61959107ff9b3547a5d84a144a75b8adb44ce63a6ec38acd8395aaf5bd34a524`.
  W `.app`: `Contents/MacOS/silowhisper` i `ai-transkrypt-llama-server`; `CFBundleExecutable=silowhisper`, identifier bez zmian.
- ✅ Aplikacja startuje, modele są na liście (potwierdził użytkownik).
- ✅ macOS znowu poprosił o uprawnienie „Nagrywanie ekranu i dźwięku” (zmienił się plik programu). Po nadaniu
  „Zakończ i otwórz ponownie” otworzyło `SiloWhisper.app` (stara `ai-transkrypt.app` była już usunięta).
- ✅ Nagrywanie dźwięku systemowego i transkrypcja działają (użytkownik; nagranie z 11:16).
- Teksty próśb o uprawnienia w `Info.plist` to „SiloWhisper wymaga…”. Przed wydaniem na macOS nie trzeba już nic sprawdzać
  w tej sprawie, chyba że znowu zmieni się `mainBinaryName`, identifier albo `Info.plist`.

### Linux: wyniki (2026-12-10)
- ✅ v0.4.0 (tarball z wydania) uruchomiona na istniejących danych: modele widoczne, język przestawiony na English, transkrypcja OK.
- ✅ SiloWhisper AppImage na tych samych danych działa (modele i ustawienia zostały).
- ❌→🔧 Użytkownik widział starą nazwę (prawdopodobnie nazwa pliku programu `ai-transkrypt` na pasku zadań). Poprawka: `mainBinaryName: silowhisper`.
  Po przebudowie: `/usr/bin/silowhisper`, `.desktop`: `Name=SiloWhisper`, `Exec=silowhisper`. ✅ Użytkownik potwierdził: pasek zadań KDE pokazuje „SiloWhisper”.
- ✅ Raport diagnostyczny z AppImage: modele i Bielik widoczne, llama-server na Vulkan (RX 5500 XT). Nagłówek raportu poprawiony na SiloWhisper (`d248386`).
- ✅ **Linux: test aktualizacji zakończony 2026-12-10.**
- 🔧 Paczka .deb nazywa się teraz `silo-whisper`, a stara `ai-transkrypt`. Obie miały `/usr/bin/ai-transkrypt-llama-server`, więc apt by odmówił.
  Dodano `Provides/Conflicts/Replaces: ai-transkrypt` (deb) i `Provides/Obsoletes: ai-transkrypt` (rpm). Sprawdzone w zbudowanych paczkach.

### Windows: co zrobić (Claude na Windows prowadzi, użytkownik klika) — NOWE 2026-12-10
Sytuacja: **nowy Windows 10 Pro N 22H2 na SSD** (USB, BIOSTAR 120 GB). Stary Windows z v0.4.0 jest na HDD (Hitachi), podłączonym jako drugi dysk.
Użytkownik nie zna Windowsa: dawaj polecenia do wklejenia, po jednym kroku, i mów, w którym PowerShellu (zwykły czy administratora).
Środowisko i dane przeniósł skrypt `migruj.ps1` z pendrive'a TRANSKRYPT (`SiloWhisper-migracja-windows\POLECENIA-WINDOWS.txt`).
Folder `CARGO_TARGET_DIR` to `C:\t` (krótka ścieżka, inaczej whisper.cpp się nie zbuduje). Lokalny helper: Ollama `qwen3.5:9b`.
Nie rób wydania, tagu ani merge do `main`.

1. Sprawdź: `git status` (gałąź `feat/v0.4.5`), `npm ci`, `powershell -ExecutionPolicy Bypass -File scripts\fetch-llama.ps1`,
   `powershell -ExecutionPolicy Bypass -File scripts\build-diarize.ps1`,
   `npm run build`, `cd src-tauri; cargo test; cd ..`. Muszą przejść.
2. **Stara wersja:** zainstaluj `ai-transkrypt_0.4.0_x64-setup.exe` z pendrive'a (SmartScreen: „Więcej informacji” → „Uruchom mimo to”).
   Uruchom. Dane z HDD są już skopiowane do `%APPDATA%\pl.hasz2k.ai-transkrypt` i `%LOCALAPPDATA%\pl.hasz2k.ai-transkrypt`.
   - [ ] Modele (`small`, Qwen 2.5 3B, Bielik) są widoczne bez pobierania. Kreatora nie ma albo jest z gotowymi modelami.
   - [ ] Transkrypcja krótkiego pliku działa (Vulkan). Zamknij aplikację.
3. **Nowa wersja:** `npm run tauri build`. Oczekiwany instalator: `C:\t\release\bundle\nsis\SiloWhisper_0.4.0_x64-setup.exe`
   (zapisz dokładną nazwę i SHA-256: `Get-FileHash <plik>`). Zainstaluj go i uruchom. Sprawdź:
   - [ ] „SiloWhisper” w tytule okna, na pasku zadań i w menu Start.
   - [ ] Modele i ustawienia z kroku 2 zostały (bez kreatora, ten sam model i język).
   - [ ] Transkrypcja działa. Nagrywanie dźwięku systemowego (WASAPI) działa.
   - [ ] **Mikrofon** (zaległy test z v0.4.0): nagranie z mikrofonu i transkrypcja.
   - [ ] Ustawienia → Aplikacje → Zainstalowane aplikacje: czy są **dwie** pozycje (ai-transkrypt i SiloWhisper)?
         Jeśli tak: odinstaluj starą ai-transkrypt i sprawdź, że SiloWhisper nadal startuje i widzi modele.
         Wtedy dopisz w README (EN i PL, sekcja Windows) ostrzeżenie jak dla macOS i punkt w `docs/PLAN.md` do opisu wydania.
   - [ ] Raport diagnostyczny zaczyna się od „=== SiloWhisper — Raport diagnostyczny ===”.
4. Wyniki (✅/❌ + uwagi) zapisz tu pod „Windows: wyniki”, commit `docs: Windows SiloWhisper upgrade test results`, `git push`.
   Jeśli coś nie działa, nie poprawiaj kodu sam: opisz objaw i wróć do użytkownika.

### Windows: wyniki (2026-12-10, nowy Windows 10 Pro N 22H2 na SSD, Claude + użytkownik)
- ✅ Krok 1: `npm ci`, `fetch-llama.ps1` (llama b12843, Vulkan0: RX 5500 XT), `npm run build` OK, `cargo test` 36 OK (1 ignored).
  Na świeżym systemie brakowało CMake w PATH (winget zainstalował go jako paczkę przenośną; nowe okno PowerShell go widzi).
- ✅ Krok 2: ai-transkrypt v0.4.0 z pendrive'a na danych skopiowanych z HDD: modele widoczne bez pobierania, transkrypcja działa.
- ✅ Krok 3: `C:\t\release\bundle\nsis\SiloWhisper_0.4.0_x64-setup.exe` (24,51 MiB,
  SHA-256 `07F95A38903B0E11C2C18E97A088EDB1FAD2670DDAFB29205B897A758BAA86C5`). Instaluje się do `%LOCALAPPDATA%\SiloWhisper`
  (stara: `%LOCALAPPDATA%\ai-transkrypt`).
- ✅ „SiloWhisper” w tytule okna, na pasku zadań i w menu Start (użytkownik).
- ✅ Modele i ustawienia zostały, bez kreatora (użytkownik).
- ✅ Transkrypcja pliku i nagrywanie dźwięku systemowego (WASAPI) działają (użytkownik).
- ✅ Mikrofon (zaległy test z v0.4.0): słuchawki USB, źródło „Mikrofon”, nagranie przetranskrybowane (użytkownik).
  Raport diagnostyczny pokazał „mikrofon: brak”, bo powstał przy odłączonych słuchawkach (raport pokazuje domyślne
  urządzenie wejściowe w chwili generowania). Notka w README zmieniona na „działa”.
- ✅ Słuchawki z mikrofonem na Bluetooth: nagrywanie z mikrofonu i transkrypcja działają (użytkownik).
  Raport z podłączonymi słuchawkami: „wyjście: Słuchawki (JBL TUNE510BT Stereo); mikrofon: Zestaw słuchawkowy
  (JBL TUNE510BT Hands-Free AG Audio)”, czyli raport poprawnie pokazuje mikrofon, gdy jest podłączony.
- Decyzja użytkownika (2026-12-10): Windows 11 testujemy później (skoro działa 10, powinien działać 11).
  Teraz wracamy na Linuksa i rozwijamy funkcje 0.4.5.
- ⚠️ W Zainstalowanych aplikacjach były **dwie** pozycje (ai-transkrypt 0.4.0 i SiloWhisper 0.4.0), bo to dwa osobne katalogi instalacji.
  Stara odinstalowana (bez usuwania danych aplikacji). Potem SiloWhisper startuje i widzi modele ✅.
  Dopisano ostrzeżenie w README (EN i PL, sekcja Windows) i punkt w zasadach wydania w `docs/PLAN.md`.
- ✅ Raport diagnostyczny zaczyna się od „=== SiloWhisper — Raport diagnostyczny ===”. Vulkan na RX 5500 XT, modele small, Qwen 2.5 3B, Bielik.
- ✅ **Windows: test aktualizacji zakończony 2026-12-10** (razem z mikrofonem).

## Gdzie jesteśmy (2026-12-05)
- v0.4.0 wydane (tag `v0.4.0`, `main`). Gałąź `feat/v0.4.0` usunięta.
- Gałąź robocza: `feat/v0.4.5`, utworzona z `main`.
- Etap: krok 1 (znaczniki czasu słów), Linux ✅ 2026-12-10.
  - Zrobione 2026-12-05: `TranscriptSegment.words` (`TranscriptWord`: start_ms, end_ms, text, p) w `transcribe.rs`,
    składanie tokenów w słowa (`group_words`, bajty łączone przed UTF-8) i `collect_segments`.
  - Napisy SRT/VTT: segmenty dłuższe niż 84 znaki są dzielone według czasów słów (`subtitle_cues` w `export.rs`).
  - Testy: `cargo test` 36 OK. Test na prawdziwym modelu (`small`, polskie nagranie) jest oznaczony `#[ignore]`:
    `AI_TRANSKRYPT_TEST_MODEL=<ggml-small.bin> AI_TRANSKRYPT_TEST_WAV=<plik.wav> cargo test real_model -- --ignored --nocapture`
  - ✅ 2026-12-10 test w `npm run tauri dev`: nagranie 3 min (dźwięk systemowy), eksport SRT i VTT. 34 napisy po 4–8 s,
    najdłuższy 80 znaków (limit 84), czasy w SRT i VTT identyczne. Krok 1 na Linuxie zrobiony.
  - Na macOS i Windows: przetranskrybuj kilkuminutowe nagranie, wyeksportuj SRT/VTT i sprawdź, że napisy są krótkie
    (do 84 znaków) i zgrane z mową; potem ✅ w `docs/PLAN.md`.

- Krok 2 (słownik nazw), Linux ✅ 2026-12-10:
  - `build_initial_prompt` w `transcribe.rs`: pozycje rozdzielone przecinkiem, średnikiem lub nową linią, bez powtórzeń
    i znaków NUL, do 400 znaków; trafia do Whispera jako `initial_prompt`. Pusty słownik = bez zmian w transkrypcji.
  - Interfejs: przycisk „📖 Słownik” obok wyboru języka, pole tekstowe, klucz `ai-transkrypt.vocabulary` w `localStorage`.
  - `cargo test` 40 OK. ✅ Test w `npm run tauri dev` (użytkownik): nazwisko „Grzegorz Brzęczyszczykiewicz-Żółkiewski”
    poprawne ze słownikiem, słownik został po ponownym uruchomieniu; w logu Whispera słownik widać jako `[_PREV_]`.
  - Na macOS i Windows: wpisz w słownik trudne nazwisko z nagrania, przetranskrybuj, uruchom aplikację ponownie
    i sprawdź, że słownik został; potem ✅ w `docs/PLAN.md`.

- Krok 3 (eksport DOCX), Linux ✅ 2026-12-10:
  - `export_docx.rs`: plik budowany ręcznie (ZIP z `[Content_Types].xml`, `.rels`, `styles.xml`, `document.xml`),
    A4, Calibri 11 pt, język pl-PL, jedna linia tekstu = jeden akapit. Nowa zależność: `zip` (tylko `deflate`).
  - Przycisk „Eksport DOCX” obok PDF. `cargo test` 44 OK.
  - Przykładowy plik bez aplikacji: `AI_TRANSKRYPT_DOCX_OUT=/tmp/test.docx cargo test write_sample_docx -- --ignored`.
  - ✅ Test w `npm run tauri dev` (użytkownik): plik otwiera się, wygląda dobrze, polskie znaki i akapity OK.
  - Na macOS i Windows: eksport DOCX po transkrypcji i otwarcie w Pages / Wordzie; potem ✅ w `docs/PLAN.md`.

- Krok 4 (historia transkrypcji), Linux ✅ 2026-12-11:
  - `history.rs`: baza `history.sqlite3` w katalogu danych aplikacji (obok `models/`), tabela `transcripts`
    + indeks FTS5 `transcripts_fts` ze „złożonym” tekstem (małe litery, ą→a, ł→l…), schemat w `PRAGMA user_version`.
    Komendy `history_add/list/get/delete/clear`. Nowa zależność: `rusqlite` (`bundled`, SQLite wkompilowany).
  - Interfejs: przycisk „🕘 Historia” w nagłówku, wyszukiwanie, otwieranie wpisu, usuwanie i czyszczenie z potwierdzeniem
    w oknie (bez `window.confirm`), przełącznik „zapisuj historię” (domyślnie włączony, klucz `ai-transkrypt.history-enabled`).
  - Każda udana transkrypcja zapisuje się sama. `cargo test` 56 OK.
  - ✅ Test w `npm run tauri dev` (użytkownik, 2026-12-11): wyniki zapisują się i otwierają z historii.
  - Na macOS i Windows: kilka transkrypcji, wyszukanie bez polskich znaków, otwarcie wpisu, ponowne uruchomienie (wpisy zostają).

- Krok 5 (kolejka wielu plików), Linux ✅ 2026-12-11:
  - `queue.rs`: komenda `expand_media_paths` zamienia upuszczone/wybrane pliki i foldery na listę plików audio/wideo
    (folder bez podfolderów, sortowanie po nazwie, bez powtórzeń). 4 testy, `cargo test` 61 OK.
  - Interfejs: wybór wielu plików, przycisk „📁 Dodaj folder”, przeciąganie wielu plików i folderów, lista kolejki
    (`QueueList.tsx`) ze statusem każdego pliku. Pliki idą po kolei; błąd jednego pliku nie zatrzymuje kolejki.
    „Anuluj” przerywa kolejkę: bieżący plik dostaje status „przerwane”, reszta czeka, „Transkrybuj” wznawia.
    Kliknięcie gotowego pliku pokazuje jego transkrypcję i eksport. Każdy wynik trafia do historii (krok 4).
    Nagranie z mikrofonu/systemu dopisuje się do kolejki. Bez automatycznego zapisu plików (decyzja użytkownika).
  - ✅ Test w `npm run tauri dev` (użytkownik, 2026-12-11): 3 pliki w dwóch językach, każdy wynik na liście i w historii,
    klik w gotowy plik pokazuje właściwą transkrypcję; nagranie z mikrofonu Bluetooth działa.
  - Na macOS i Windows: kolejka 2–3 plików, folder, anulowanie i wznowienie; potem ✅ w `docs/PLAN.md`.

- Krok 6 (mikrofon + dźwięk systemowy naraz), Linux ✅ 2026-12-11:
  - Źródło „🎙+🔊 Mikrofon + dźwięk systemowy”: osobno wybierane wyjście i mikrofon. Dwa procesy `pw-record`,
    po zatrzymaniu `capture_mix.rs` wyrównuje głośność każdej ścieżki (RMS 3000, wzmocnienie ≤ 8) i miksuje,
    wyrównując do końca (mikrofon Bluetooth startuje później). W logu `[mix]` długość i głośność obu ścieżek.
  - Słuchawki Bluetooth: przed nagraniem karta przełączana na mSBC (`headset-head-unit`, 16 kHz; sam WirePlumber
    wybierał CVSD 8 kHz), po nagraniu profil wraca. Wybrane wyjście staje się na czas nagrywania domyślnym,
    strumienie (np. film) są na nie przenoszone i potem wracają na swoje wyjścia. Kolejność ma znaczenie:
    najpierw profil, potem przeniesienie (inaczej przeglądarka pauzuje film); przy stopie odwrotnie.
  - Nagrania mają nazwy `nagranie-RRRR-MM-DD_GG-MM-SS.wav` (wcześniej jedna nazwa nadpisywana w kolejce).
  - `cargo test` 71 OK; test ręczny z wirtualnym wyjściem: `cargo test mixed_capture_records_system_audio -- --ignored`.
  - Test użytkownika 2026-12-11 (JBL TUNE510BT + soundbar): film i głos w transkrypcji, film nie pauzuje.
    Dźwięk w słuchawkach rwie się w trybie z mikrofonem (stara karta Intel 7260 + dwa urządzenia BT), nagranie OK.
  - macOS: działa w `capture_macos.rs` (ScreenCaptureKit + mikrofon). Windows: na razie „niedostępne”
    (`MIX_SUPPORTED = false`), do zrobienia w `capture_windows.rs` (WASAPI loopback + mikrofon); mikser jest wspólny.
  - **Uwaga dla macOS i Windows: słuchawki Bluetooth z mikrofonem.** Na Linuxie trzeba było ręcznie wymusić profil
    z mikrofonem 16 kHz (mSBC), czekać na odtworzenie wyjścia słuchawek przy zmianie profilu i przenosić strumienie
    w odpowiedniej kolejności (inaczej przeglądarka pauzowała film). Na macOS i Windows system sam przełącza słuchawki
    na tryb „zestaw słuchawkowy” (HFP) po otwarciu mikrofonu, ale nie wiemy jeszcze, jak zachowa się przy tym
    przechwytywanie dźwięku systemowego. Sprawdzić na każdym systemie:
    1. czy film grający w słuchawkach nie pauzuje i nie przerywa się po starcie nagrywania mieszanego,
    2. czy ścieżka dźwięku systemowego nie jest cicha po przełączeniu słuchawek na HFP (w logu `[mix] … rms`),
    3. jaką jakość ma mikrofon (macOS zwykle 16 kHz przy AirPods/nowszych słuchawkach, 8 kHz przy starszych),
    4. czy po zatrzymaniu słuchawki wracają do jakości muzycznej (A2DP),
    5. głośność mikrofonu w miksie: mikrofon BT był ~4× cichszy od filmu, wyrównanie głośności w `capture_mix.rs`
       powinno działać tak samo, ale warto zajrzeć do logu `[mix]`.
  - **Osobna transkrypcja ścieżek (2026-12-12):** z miksu Whisper zapisuje tylko jeden z dwóch głosów naraz (test na Macu:
    zdanie użytkownika zginęło w 3 z 3 nagrań, choć na ścieżce mikrofonu było czyste). Mikser zapisuje więc obok nagrania
    `<nazwa>.mic.track` i `<nazwa>.system.track` (WAV 16 kHz, ta sama oś czasu), a `transcribe.rs` przepisuje je osobno,
    zawsze z wykrywaniem mowy, i składa według czasu (`merge_tracks`). Mówca 0 to „Ja”, 1 to „System”; przy rozpoznawaniu
    mówców dzielony jest tylko dźwięk systemowy. Bez plików `.track` transkrypcja idzie z samego nagrania, jak dawniej.
    Wspólne dla Linuksa i macOS. Test na prawdziwych plikach: `cargo test separate_tracks_from_files -- --ignored`.

- Licencje Pro (po v0.4.5, pierwszy krok Open Core), Linux ✅ 2026-12-11:
  - Klucz `SW1.<base64url(JSON)>.<base64url(Ed25519)>`; JSON: v, id, name, email, edition "pro", issued. Dożywotnia,
    bez przypięcia do komputera, sprawdzana offline (`src-tauri/src/commands/license.rs`, `PUBLIC_KEY_HEX`).
  - Narzędzie właściciela `tools/license` (`keygen`, `pubkey`, `issue --name --email`, `verify`); klucz prywatny
    `~/.silowhisper/license-signing.key` tylko u właściciela (kopia zapasowa!).
  - Bez licencji rozpoznawanie mówców obejmuje 180 s (`diarize::FREE_LIMIT_SECS`); aplikacja to pokazuje.
  - Okno „🔑 Licencja” (`LicensePanel.tsx`): status, aktywacja, usunięcie. Licencja w `license.txt` w katalogu danych.
  - Sędzia Claude (Sonnet): brak błędów (podrobienie, panika, klucz w keygen). Test użytkownika: darmowa, Pro, podróbka odrzucona.

- Krok 9 (auto-aktualizacja), Linux ✅ 2026-12-11:
  - `tauri-plugin-updater` + `tauri-plugin-process`; `createUpdaterArtifacts: true`; endpoint
    `https://github.com/hasz2k/SiloWhisper/releases/latest/download/latest.json`; klucz publiczny w `tauri.conf.json`.
  - `src/components/UpdateBanner.tsx`: sprawdza przy starcie, „Zainstaluj i uruchom ponownie” (zablokowane w trakcie
    pracy), „Co nowego” (rozwija `notes`), „Później”. Linux: deb/rpm przez `pkexec`, AppImage podmienia plik; tarball bez
    aktualizacji. Windows: `installMode: passive`.
  - Każdy `tauri build` potrzebuje `TAURI_SIGNING_PRIVATE_KEY` i `…_PASSWORD` (sekrety w CI). `scripts/make-latest-json.py`
    składa `latest.json`. Procedura: `docs/PLAN.md` → „Zasady wydania”.
  - Test: dwa podpisane AppImage (0.4.90 → 0.4.91) z `--config` wskazującym lokalny serwer
    (`dangerousInsecureTransportProtocol`): pobranie, podpis, podmiana i restart działają; „Co nowego” pokazuje opis.
  - **macOS/Windows:** sprawdzić tak samo (dwie wersje, lokalny `latest.json`); na macOS paczka `SiloWhisper.app.tar.gz`.

- Krok 8 (rozpoznawanie mówców), Linux ✅ 2026-12-11:
  - Osobny program `sidecars/diarize` (sherpa-onnx 2.0.4, własny Cargo.lock), budowany przez
    `scripts/build-diarize.sh` / `.ps1` do `src-tauri/binaries/ai-transkrypt-diarize-<triple>` (poza repo, ~32 MB).
    Powód: gotowe statyczne biblioteki sherpa-onnx w jednym pliku z whisper.cpp kończą się
    `free(): invalid pointer` (różne kopie `std::regex`). Osobny proces da się też przerwać („Anuluj”).
  - Modele (pyannote segmentation 3.0, MIT, 6 MB + 3D-Speaker ERes2Net, Apache-2.0, 40 MB) pobierane przy pierwszym
    włączeniu „👥 Mówcy” (`diar-segmentation`, `diar-embedding` w `model.rs`).
  - `diarize.rs`: `run` (plik f32 → sidecar → wiersze `P`/`T`/`DONE`), `split_by_speaker` (dzieli segmenty po słowach),
    `snap_to_sentences` (dociąga zmianę mówcy do granicy zdania). Diaryzacja idzie na nagraniu sprzed VAD.
  - PRO: `free_limit_secs()` w `diarize.rs` zwraca `None`; tu włączyć limit 3 min razem z licencją.
  - Frontend: przełącznik, liczba mówców (puste = auto), pola na imiona; etykiety w widoku, TXT/PDF/DOCX
    (`src/lib/speakers.ts`), SRT/VTT (`labeled_cues` w `export.rs`, etykieta tylko przy zmianie mówcy).
  - Test użytkownika: rozmowa 3 osób (189 s), 3 mówców wykrytych automatycznie, granice po poprawkach dobre.
  - **Windows:** sidecar linkowany z `+crt-static` (`sidecars/diarize/.cargo/config.toml`, biblioteki w wariancie MT);
    sprawdzić, że się buduje i rozpoznaje mówców. **macOS:** sprawdzić build i podpis sidecara w .dmg.

- Krok 7 (wycinanie ciszy, Silero VAD), Linux ✅ 2026-12-11:
  - `vad.rs`: model `resources/vad/ggml-silero-v5.1.2.bin` (MIT, 0,9 MB, w repo mimo `*.bin` w `.gitignore`).
    Własne wycinanie ciszy (`compact`) i przeliczanie czasów (`map_ms`): VAD wbudowany w whisper.cpp przelicza tylko
    segmenty, a słowa zostawiłby na osi „bez ciszy”. Próg 0,35, margines 300 ms (domyślne 0,5 gubiło krótkie słowa).
    Poniżej 5% ciszy nagranie idzie bez zmian. Brak mowy: komunikat „Nie wykryto mowy…”. Log `[vad] mowa X s z Y s`.
  - Przełącznik „✂ Wycinaj ciszę” obok „Słownik”, domyślnie włączony (`ai-transkrypt.vad-enabled`).
  - Testy ręczne: `cargo test real_model_vad -- --ignored`, `vad_segments_for_file`, `real_model_file_with_vad`.
  - Test użytkownika: nagranie z pauzami, te same słowa z VAD i bez, czasy SRT dokładniejsze z VAD.
  - Na macOS i Windows: model jest w paczce (`resources/vad/*` w `tauri.conf.json`); sprawdzić, że w logu jest
    `[vad] mowa …` (a nie `[vad] pominięty`) i że SRT nagrania z pauzami ma właściwe czasy.
  - Na później (pomysł z testu): dzielić napisy SRT/VTT na dłuższych pauzach między słowami (teraz napis = segment
    Whispera i potrafi trwać ~26 s mimo przerw).

## Stan systemów
| System | Co teraz |
|---|---|
| Linux | ✅ 2026-12-10 test aktualizacji do SiloWhisper zakończony. **Tu wracamy (2026-12-10).** Krok 1 ✅ (2026-12-10). Krok 2 ✅ (2026-12-10). Krok 3 ✅ (2026-12-10). Krok 4 ✅ i krok 5 ✅ (2026-12-11). Kroki 6–9 ✅ (2026-12-11): v0.4.5 na Linuxie kompletne. Następne: licencje (stały dostęp Pro właściciela), potem macOS i Windows |
| macOS | ✅ skończone 2026-12-10: test aktualizacji do SiloWhisper zrobiony, wyniki wyżej. Nic do zrobienia do następnego testu przed wydaniem. Mikrofon przez cpal działa od 2026-12-10 |
| Windows | ✅ 2026-12-10 test aktualizacji do SiloWhisper zakończony, mikrofon (USB i Bluetooth) działa. Windows 11 odłożony na później (decyzja użytkownika). Nic do zrobienia do następnego testu przed wydaniem |

## Znane problemy
- Windows: za długa ścieżka przy budowaniu. Rozwiązanie: `CARGO_TARGET_DIR=C:\t`.
- Windows 11 nie był jeszcze testowany (odłożone na później; mikrofon na Windows 10 działa od 2026-12-10).
- macOS: ✅ ROZWIĄZANE 2026-12-10. Brakowało nagrywania z mikrofonu (wbudowany w iMac). Dodane przez cpal (CoreAudio)
  w `capture_macos.rs`: źródła „domyślny mikrofon” + urządzenia wejściowe; dźwięk systemowy dalej przez ScreenCaptureKit.
  Test na iMacu M1 (paczka `.app`, `npm run tauri build -- --bundles app`): macOS pyta o zgodę, nagranie z wbudowanego
  mikrofonu przetranskrybowane (mowa i dźwięk z głośników innego komputera) (użytkownik).
  Dźwięk systemowy (ScreenCaptureKit) po zmianie też działa (użytkownik).
- macOS: `hdiutil create` raz zgłosił „Resource busy” przy tworzeniu dmg.
  Ponowienie `npm run tauri build -- --bundles dmg` pomogło.
- macOS: przy aktualizacji z v0.4.0 stara `ai-transkrypt.app` zostaje obok `SiloWhisper.app` i macOS może otworzyć starą
  (ten sam identifier). Rozwiązanie: usunąć starą. Ostrzeżenie jest w README, a w `docs/PLAN.md` jest punkt do opisu wydania.
- Workflow `build-macos.yml` w GitHub Actions nie działa od 2026-11-30. dmg budujemy lokalnie na Macu.

## Historia
- v0.4.0 (2026-12-05): Linux, macOS (M1) i Windows 10 przetestowane. Wyniki z Maca i sumy SHA-256 są w historii gita
  tego pliku (commit `c42de99`).
