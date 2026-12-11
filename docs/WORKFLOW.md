# Jedna gałąź, trzy systemy

Wersja 0.4.5 powstaje na gałęzi `feat/v0.4.5`. Kolejność prac: **Linux → macOS → Windows**.
Co robić: `docs/PLAN.md`. Stan bieżący: `docs/HANDOFF.md`.
Kod przenosimy tylko przez Git. Nie kopiujemy folderu projektu między systemami.

## Zaczynasz pracę
```
git fetch
git switch feat/v0.4.5
git pull --ff-only
npm ci
```
Jeśli `pull` zgłosi błąd, zatrzymaj się. Nie używaj `--force`.

## Kończysz pracę
```
git add -A
git commit -m "wip: co zrobione"
git push
```
Zawsze wypychaj zmiany, zanim przełączysz system. Potem dopisz stan w `docs/HANDOFF.md`.

## Pierwszy raz na danym systemie
| System | llama-server | Rozpoznawanie mówców | Uruchomienie |
|---|---|---|---|
| Linux, macOS | `bash scripts/fetch-llama.sh` | `bash scripts/build-diarize.sh` | `npm run tauri dev` |
| Windows | `powershell -ExecutionPolicy Bypass -File scripts\fetch-llama.ps1` | `powershell -ExecutionPolicy Bypass -File scripts\build-diarize.ps1` | `npm run tauri dev` |

## Zasady w kodzie
- Kod jednego systemu oznaczaj `#[cfg(target_os = "...")]` albo trzymaj w osobnym pliku.
- Każda zmiana musi przejść `npm run build` i `cargo test` (w `src-tauri`).
- Po `git push` GitHub sprawdza wszystkie trzy systemy (`.github/workflows/check.yml`).
- Po zmianie bibliotek JS zaktualizuj oba pliki: `package-lock.json` (npm) i `pnpm-lock.yaml` (build macOS).
