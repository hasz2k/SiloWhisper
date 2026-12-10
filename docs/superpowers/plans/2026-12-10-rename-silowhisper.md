# SiloWhisper Rename + Discoverability Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Everywhere a user or a search engine sees the product name, it reads "SiloWhisper", and the repo, README and releases are set up to rank for "offline / local AI transcription & meeting notes".

**Architecture:** Visible layer only (approach 3 from the spec). Internal names (`identifier`, `localStorage` keys, crate names, sidecar name, env vars) stay as they are and change gradually later. No new runtime code.

**Tech Stack:** Tauri 2, React/TypeScript (Vite), Rust, GitHub (`gh`), GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-12-10-rename-silowhisper-design.md`

## Global Constraints

- Product name, exact spelling: `SiloWhisper` (capital S and W, one word).
- Tagline, exact: `SiloWhisper — Local AI Transcription & Meeting Notes`
- Do NOT change: `"identifier": "pl.hasz2k.ai-transkrypt"`, any `ai-transkrypt.*` localStorage key, `name = "ai-transkrypt"` / `ai_transkrypt_lib` in `Cargo.toml`, `SIDECAR_NAME` / `ai-transkrypt-llama-server`, `AI_TRANSKRYPT_*` env vars, `"name"` in `package.json`.
- Old name mentioned exactly once in README: `(formerly AI-transkrypt)` / `(wcześniej AI-transkrypt)`, so people searching the old name still land here.
- Commits in English, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Branch: `feat/v0.4.5`.
- Anything outward-facing (GitHub repo rename, description, topics, posting to lists or sites) is done only after an explicit "yes" from the user for that step.

## Review Focus

1. A user upgrading from v0.4.0 must still see their downloaded models and settings: data lives in `app_data_dir()` (`model.rs:238`), which Tauri 2 builds from `identifier`, so `identifier` must be byte-identical after the change (Task 1 checks this with `git diff`).
2. On Linux .deb and Windows, a changed `productName` may install the new version next to the old one instead of replacing it: Task 5 checks this on each OS and documents removal of the old version if needed.
3. Old links (`github.com/hasz2k/AI-transkrypt/...`) in already-installed v0.4.0 apps must keep working after the repo rename: GitHub redirects them. Task 4 checks this with `curl -I`.
4. Badges and release links in README must not 404 after the rename (Task 2 and Task 4 check them).
5. The UI language switch must show "SiloWhisper" in both PL and EN, with no leftover "AI Transkrypt" (Task 1 grep).

---

### Task 1: App name in the UI and bundle

**Files:**
- Modify: `src-tauri/tauri.conf.json:3` (`productName`), `:15` (window `title`)
- Modify: `src/i18n.ts:5,33,101,129` (`appTitle`, `modelTitle` in PL and EN)
- Modify: `src/components/BetaBanner.tsx:20`, `src/components/TesterTools.tsx:32`: issue URLs → `https://github.com/hasz2k/SiloWhisper/issues` and `.../issues/new/choose`

- [ ] **Step 1:** Set `"productName": "SiloWhisper"`, window `"title": "SiloWhisper"`, the four i18n strings to `"SiloWhisper"` and both issue URLs to the new repo path.
- [ ] **Step 2: Verify no visible old name remains**
  Run: `grep -rn "AI Transkrypt\|AI-transkrypt" src src-tauri/tauri.conf.json`
  Expected: no output.
- [ ] **Step 3: Verify the identifier did not change**
  Run: `git diff src-tauri/tauri.conf.json | grep identifier`
  Expected: no output.
- [ ] **Step 4: Build check**
  Run: `npm run build && (cd src-tauri && cargo check)`
  Expected: both succeed.
- [ ] **Step 5: Commit** `feat: rename app to SiloWhisper in UI and bundle`

### Task 2: README for search engines and AI answers

**Files:** Modify: `README.md`

- [ ] **Step 1: Header.** H1 `SiloWhisper`. The line under it is the bold tagline `Local AI Transcription & Meeting Notes — 100% offline, private, on Windows, macOS and Linux`. Below that: `*(formerly AI-transkrypt)*`. Change badge and release links to `hasz2k/SiloWhisper`.
- [ ] **Step 2: First paragraph (English, 2–3 sentences).** Say what it is and for whom, with these phrases verbatim: `offline transcription`, `meeting notes`, `Whisper`, `local LLM`, `no cloud`. Add one line: `A private, offline alternative to Otter.ai, MacWhisper and Granola.`
- [ ] **Step 3: Add `### How does it compare?`.** Table with columns SiloWhisper / Otter.ai / MacWhisper / Granola and these rows: Works offline, Windows + macOS + Linux, Open source, AI summaries, Price. Only facts that can be checked on each product's public page, with a date in the table caption.
- [ ] **Step 4: Add `### FAQ`.** Short Q&A, the form AI answers quote: "Does SiloWhisper send my audio to the cloud?", "Which languages does it support?", "Does it work on Windows 11 / Apple Silicon / Linux?", "Is it free?" Answers must match the existing Features, Installation and License sections.
- [ ] **Step 5:** Replace all remaining "AI Transkrypt" with "SiloWhisper" in both the EN and PL sections ("Why AI Transkrypt?" → "Why SiloWhisper?" / "Dlaczego SiloWhisper?"). In the PL section put `(wcześniej AI-transkrypt)` once, under the PL heading.
- [ ] **Step 6: Verify**
  Run: `grep -c "AI Transkrypt\|AI-transkrypt" README.md`. Expected: `2` (only the two "formerly" lines).
  Run: `grep -o 'https://[^)" ]*' README.md | sort -u | xargs -n1 curl -s -o /dev/null -w '%{http_code} %{url_effective}\n' -L`. Expected: no 404 (repo links may 404 until Task 4; recheck them there).
- [ ] **Step 7: Commit** `docs: rename README to SiloWhisper and add comparison and FAQ`

### Task 3: Docs, CI artifact and release file names

**Files:**
- Modify: `docs/PLAN.md`, `docs/MAC.md`, `docs/WINDOWS.md`, `docs/HANDOFF.md` (product name and repo URL only; keep `AI_TRANSKRYPT_*` env vars and `ai-transkrypt-llama-server`)
- Modify: `.github/workflows/build-macos.yml:51`: artifact `SiloWhisper-macOS-AppleSilicon`
- Modify: the release memory notes (`release-includes-source-tarball.md`, `release-includes-linux-tarball.md`): from the next release, files are named `silowhisper-<ver>-src.tar.gz` and `silowhisper-<ver>-linux-x86_64.tar.gz`

- [ ] **Step 1:** Apply the renames above.
- [ ] **Step 2: Verify**
  Run: `grep -rn "AI Transkrypt\|github.com/hasz2k/AI-transkrypt" docs .github`
  Expected: no output (files under `docs/superpowers/` may mention the old name as history).
- [ ] **Step 3: Commit** `docs: use SiloWhisper name in docs and CI artifacts`

### Task 4: GitHub repository (outward-facing: needs the user's "yes" first)

- [ ] **Step 1:** Ask the user: "Rename the GitHub repo hasz2k/AI-transkrypt to hasz2k/SiloWhisper and replace its description and topics?" Wait for yes.
- [ ] **Step 2:** `gh repo rename SiloWhisper`, then `git remote set-url origin https://github.com/hasz2k/SiloWhisper.git`.
- [ ] **Step 3:** Description, exact: `SiloWhisper — Local AI Transcription & Meeting Notes. 100% offline Whisper + local LLM summaries for Windows, macOS and Linux. Private alternative to Otter, MacWhisper and Granola.` Homepage: `https://silowhisper.com` only once the domain is registered and serves a page; until then leave it empty.
- [ ] **Step 4:** Replace the topics with these 20 (GitHub allows at most 20): `offline-transcription`, `speech-to-text`, `transcription`, `meeting-notes`, `whisper`, `whisper-cpp`, `llama-cpp`, `local-llm`, `local-first`, `offline-ai`, `privacy`, `tauri`, `rust`, `desktop-app`, `windows`, `macos`, `linux`, `granola-alternative`, `otter-alternative`, `macwhisper-alternative`.
- [ ] **Step 5: Verify**
  Run: `curl -sI https://github.com/hasz2k/AI-transkrypt/issues | head -3`. Expected: `301` redirecting to `/hasz2k/SiloWhisper/issues`.
  Run: `gh repo view --json name,description,repositoryTopics`. Expected: the values above.
  Recheck the README links from Task 2 Step 6. Expected: no 404.

### Task 5: Upgrade check on each OS (with the next test build)

- [ ] **Step 1: Linux.** With v0.4.0 installed and a model downloaded, install the new build. Expected: the model is visible without downloading again and the setup wizard does not appear. Record whether `dpkg -l | grep -i -e transkrypt -e silowhisper` shows one package or two.
- [ ] **Step 2:** Same check on Windows (installed programs list) and macOS (the `.app` in Applications). The Mac is a separate machine: push the branch and test there.
- [ ] **Step 3:** If any OS shows two installs, add an "Upgrading from AI-transkrypt" section to README (EN and PL) with the exact uninstall command or step for that OS, then commit `docs: explain upgrading from AI-transkrypt`.

### Task 6: Discoverability checklist (outward-facing: each item only on the user's "yes")

Not code. Save it as `docs/PROMOTION.md` (commit `docs: add SiloWhisper promotion checklist`), with each item as a checkbox:

- [ ] **Domain:** the user registers `silowhisper.com` (`.app` optional). Later, a one-page site: tagline as `<h1>`, download buttons, FAQ copied from README, `llms.txt`. Separate project.
- [ ] **Social preview image** (1280×640) on GitHub: name and tagline. Depends on the app icon TODO.
- [ ] **15-second GIF** at the top of README: record → transcript → AI summary (from the development plan).
- [ ] **Release titles:** `SiloWhisper vX.Y.Z — <main change>`. The first release notes say "formerly AI-transkrypt".
- [ ] **Listings:** AlternativeTo (listed as an alternative to Otter.ai, MacWhisper and Granola), Product Hunt launch, and pull requests to awesome lists (check that each exists and accepts apps first: awesome-tauri, awesome-whisper and similar).
- [ ] **Communities:** Show HN; r/LocalLLaMA, r/selfhosted, r/privacy (check each forum's self-promotion rules first); Polish sites (Wykop, 4programmers, Bielik community), where Bielik support is the angle.
