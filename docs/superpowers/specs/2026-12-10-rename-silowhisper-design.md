# Zmiana nazwy: AI-transkrypt → SiloWhisper (projekt krótki)

Data: 2026-12-10 · Status: do akceptacji

## Po co
Nazwa „AI-transkrypt” (pisownia przez „k”) nie trafia w wyszukiwania spoza Polski (Google, GitHub, rekomendacje AI).
Nowa nazwa: **SiloWhisper**. W dniu decyzji wolne były silowhisper.com, .app i .io, na GitHubie nie było żadnych repozytoriów o tej nazwie i nie znaleziono produktu o tej nazwie.

## Cele
- Użytkownik i wyszukiwarki widzą wszędzie „SiloWhisper”: okno, aplikacja, README, dokumentacja, pliki wydań, repozytorium na GitHubie.
- Angielski tytuł repozytorium i README: `SiloWhisper — Local AI Transcription & Meeting Notes`, plus tematy (topics) z planu rozwoju.

## Poza zakresem (na razie)
- Wewnętrzne nazwy zostają: `identifier` (`pl.hasz2k.ai-transkrypt`), klucze `localStorage` (`ai-transkrypt.*`), crate `ai-transkrypt` / `ai_transkrypt_lib`, nazwa pliku serwera llama (`ai-transkrypt-llama-server`), pliki tymczasowe, zmienne testowe `AI_TRANSKRYPT_*`, nazwa pakietu w `package.json`.
- Rejestrację domeny robi użytkownik.

## Czego nie wolno zepsuć
- Użytkownik v0.4.0 po aktualizacji nie może stracić pobranych modeli, ustawień ani historii.

## Wybrane podejście
Rozważane były trzy drogi:
1. Zmiana tylko tego, co widać.
2. Pełna zmiana razem z identyfikatorem i przeniesieniem danych.
3. Droga 1 teraz, a wnętrze stopniowo.

**Użytkownik wybrał drogę 3.** Teraz zmieniamy tylko widoczną warstwę. Wewnętrzne nazwy zmieniamy stopniowo, przy okazji zmian, które i tak dotykają danego miejsca. Zmianę `identifier` robimy dopiero razem z kodem, który przeniesie dane (np. przy auto-update).

## Zakres pierwszego kroku (widoczna warstwa)
- `src-tauri/tauri.conf.json`: `productName` → `SiloWhisper`, tytuł okna → `SiloWhisper`.
- `src/i18n.ts`: `appTitle` i `modelTitle` (PL i EN) → `SiloWhisper`.
- README: tytuł H1 jak wyżej, opis po angielsku na górze, stara nazwa wspomniana raz („wcześniej: AI-transkrypt”).
- `docs/*.md`: nazwa produktu, nazwy plików wydań i linki do repozytorium.
- Nazwy plików wydań: od następnej wersji `silowhisper-<ver>-…` (tarball Linux, źródła, dmg). Artefakt w CI: `SiloWhisper-macOS-AppleSilicon`.
- Linki do zgłaszania błędów (`BetaBanner.tsx`, `TesterTools.tsx`) → nowy adres repozytorium.
- GitHub: zmiana nazwy repozytorium `hasz2k/AI-transkrypt` → `hasz2k/SiloWhisper`, opis i topics. Wymaga osobnego potwierdzenia użytkownika. GitHub przekierowuje stare adresy. Potem aktualizacja `git remote`.

## Ryzyka do sprawdzenia przy budowie
- Zmiana `productName` zmienia nazwę pakietu i katalog instalacji: `.app` na macOS, pakiet `.deb` na Linuksie, instalator na Windows. Dane zależą od `identifier`, więc powinny zostać. Na każdym systemie trzeba to sprawdzić (czy modele są widoczne po instalacji nowej wersji). Jeśli stara wersja nie zostanie zastąpiona, a zainstaluje się obok, napisać w notatkach do wydania, jak usunąć starą.
- Windows (MSI/NSIS): sprawdzić, czy aktualizacja zastępuje starą instalację, czy dodaje drugą.

## Decyzje pozostawione wykonawcy
- Dokładne brzmienie angielskiego opisu w README i lista topics (punkt wyjścia: plan rozwoju).
- Czy w README zostawić krótką sekcję po polsku.
