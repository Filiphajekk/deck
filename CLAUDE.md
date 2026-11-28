# Deckless – notes for Claude Code

- Spec: [SPEC.md](SPEC.md) (Czech). Progress / where to continue: [PROGRESS.md](PROGRESS.md). Decisions: [DECISIONS.md](DECISIONS.md). Ideas outside the spec: [IDEAS.md](IDEAS.md).
- Work phase by phase (SPEC 11); update PROGRESS.md after each bigger step, commit after each phase.
- Windows only. Code, comments and commits in English; UI texts in `src/i18n/{cs,en}.json`.

## Toolchain
Rust is installed via rustup in `%USERPROFILE%\.cargo\bin` (add to PATH in Git Bash: `export PATH="$HOME/.cargo/bin:$PATH"`).

## Commands
- Dev run: `npm run tauri dev`
- Release build + NSIS installer: `npm run tauri build`; `npm run installer` also copies it to `Deckless-Setup.exe` in the root (git-ignored; downloads come from GitHub Releases now)
- Publish a version: `npm run release -- <x.y.z>` (`--dry-run` first). See "Versions and releases".
- Plugin test bench (before changing the store catalog; downloads every plugin): `cd src-tauri && cargo run --release --example plugin_bench -- catalog` (or `<candidates.json>`, `--only id,id`). Writes `plugin-bench-report.json`. A plugin goes into the store only when it passes.
- Rust tests: `cd src-tauri && cargo test`
- Rust lint: `cd src-tauri && cargo clippy --all-targets -- -D warnings`
- Frontend: `npm test` (Vitest), `npm run typecheck`, `npm run lint`, `npm run format:check`
  - Run Vitest from PowerShell or cmd: started from Git Bash on this machine every suite fails with "Cannot read properties of undefined (reading 'config')" (path form of the working directory), while PowerShell works.
- Screenshot helper for UI checks: `powershell -File scripts/screenshot.ps1 -Out shot.png`

## Versions and releases
- The user decides when a version is released. Never release, tag or bump the version on your own.
- After every change a user would notice (feature, fix, behaviour, store content), add a short bullet under `## Unreleased` in [CHANGELOG.md](CHANGELOG.md), in both `### Česky` and `### English`, written for users (what changed for them, not file names). This section is the record of "what changed since the last version".
- When the user says to release ("vydej novou verzi" etc.): show the Unreleased notes and the proposed number (patch = fixes only, minor = new features, major = big breaking change), and after their OK run `npm run release -- <x.y.z> --dry-run`, then `npm run release -- <x.y.z>`. The script bumps versions, moves Unreleased into the version, builds and signs, commits "Release vX", tags, pushes and creates the GitHub release with `latest.json`; installed apps then offer the update.
- The updater signing key is `%USERPROFILE%\.deckless-release\updater.key` (no password), its public half is in `tauri.conf.json` > `plugins.updater.pubkey`. Never commit or print the private key. If it is lost, installed apps cannot be updated anymore (users would have to reinstall a build with a new key).

## Layout
- `src-tauri/src/` – Rust backend, one module per SPEC 3.1 area.
- `src/editor/` – editor window (React), `src/overlay/` – overlay panel, `src/components/` shared (PanelView), `src/types/` TS mirrors of Rust types.
- Data at runtime: `%APPDATA%\Deckless` (override with env `DECKLESS_DATA_DIR`).
