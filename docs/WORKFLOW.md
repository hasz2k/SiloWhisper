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

## Wtyczki Claude Code (Linux, macOS, Windows)
Zestaw ma być taki sam na każdym systemie. Na początku sesji sprawdź `claude plugin list`.
Jeśli czegoś z listy brakuje, zainstaluj to (polecenia są te same w bash, zsh i PowerShell), a potem uruchom Claude Code ponownie:
```
claude plugin marketplace add anthropics/claude-plugins-official
claude plugin marketplace add anthropics/skills
claude plugin marketplace add anthropics/knowledge-work-plugins
claude plugin marketplace add nextlevelbuilder/ui-ux-pro-max-skill
claude plugin install rust-analyzer-lsp@claude-plugins-official
claude plugin install typescript-lsp@claude-plugins-official
claude plugin install example-skills@anthropic-agent-skills
claude plugin install design@knowledge-work-plugins
claude plugin install product-management@knowledge-work-plugins
claude plugin install ui-ux-pro-max@ui-ux-pro-max-skill
rustup component add rust-analyzer
npm install -g typescript-language-server typescript
```
Na Linuksie, gdy npm nie ma prawa zapisu do `/usr`, dodaj do ostatniego polecenia `--prefix ~/.local`.

Używaj ich, gdy zadanie tego wymaga, bez czekania na prośbę:
| Zadanie | Wtyczka lub skill |
|---|---|
| Zmiany w `src-tauri`, `sidecars` (Rust) | `rust-analyzer-lsp`: definicje, użycia, błędy typów |
| Zmiany w `src` (TypeScript, React) | `typescript-lsp` |
| Wygląd okna, układ, nowy ekran | `design:design-critique` |
| Styl, kolory, czcionki okna albo strony SiloWhisper | `ui-ux-pro-max` (lokalna baza stylów, palet, czcionek) |
| Teksty przycisków, błędów i pustych stanów (PL, EN, DE) | `design:ux-copy` |
| Kontrast, klawiatura, czytnik ekranu | `design:accessibility-review` |
| Test interfejsu w przeglądarce (`npm run dev`, bez funkcji Tauri) | `example-skills:webapp-testing` |
| Ikona aplikacji, grafika | `example-skills:canvas-design` |
| Opis nowej funkcji przed kodem | `product-management:write-spec` |
| Kolejność prac, plan „Pro”, porównanie z konkurencją | `product-management:roadmap-update`, `product-management:competitive-brief` |

- Nie instaluj całych katalogów: to ponad 440 wtyczek, a każda zajmuje kontekst w każdej sesji.
- Konektory z `design` i `product-management` (Slack, Figma, Notion i inne) nie są potrzebne. Nie loguj się do nich bez prośby użytkownika.
- `ui-ux-pro-max` (od 2026-12-20, wersja 2.15.0) ma też skille `design`, `brand`, `banner-design`, `slides`: ich generator logo i tła z Pexels łączą się z siecią, więc uruchamiaj je tylko na prośbę użytkownika. Paczki npm `ui-ux-pro-max-cli` nie instaluj, wtyczka wystarcza.
- `security-guidance` pominięto celowo: po każdej turze wysyła zmiany do Opusa i zużywa limit planu.
- `anthropics/claude-quickstarts` to nie wtyczki, tylko przykładowe programy na płatnym API Claude. Kopia do wglądu:
  `git clone --depth 1 https://github.com/anthropics/claude-quickstarts` w katalogu domowym, nigdy w repozytorium projektu.

### Serwery MCP (każdy system, od 2026-12-20)
Zasięg `user`, czyli działają w każdym projekcie. Po dodaniu użytkownik loguje się w Claude Code przez `/mcp` (przeglądarka):
```
claude mcp add --scope user --transport http paddle-live https://mcp.paddle.com/mcp
claude mcp add --scope user --transport http stripe https://mcp.stripe.com/
```
Paddle to produkcja z prawdziwymi klientami: tylko odczyt, a zwrot, zmiana ceny czy anulowanie wyłącznie po wyraźnej zgodzie użytkownika.

## Zasady w kodzie
- Kod jednego systemu oznaczaj `#[cfg(target_os = "...")]` albo trzymaj w osobnym pliku.
- Każda zmiana musi przejść `npm run build` i `cargo test` (w `src-tauri`).
- Po `git push` GitHub sprawdza wszystkie trzy systemy (`.github/workflows/check.yml`).
- Po zmianie bibliotek JS zaktualizuj oba pliki: `package-lock.json` (npm) i `pnpm-lock.yaml` (build macOS).
