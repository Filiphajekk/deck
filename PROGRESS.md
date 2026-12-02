# Progress

## Status
- **Phase 0 – Foundation: DONE**
- **Phase 1 – Overlay and basic actions: DONE**
- **Phase 2 – Editor: DONE**
- **Phase 3 – App profiles and advanced actions: DONE** (real OBS not installed → verified against a mock server)
- **Phase 4 – Stream Deck plugins: DONE** (no public third-party plugin tried, see below)
- **Phase 5 – Finishing:** installer builds; installing it on this PC was not allowed in the session (needs the user) – see "Open points"

## How UI checks were run
Acceptance checks inject real mouse/keyboard input (`scripts/inject.ps1`) and read the result
from screenshots (`scripts/screenshot.ps1`) and files. They only run when the user does not use
the PC (`scripts/idle.ps1`). Test data (test profile, test plugin) was removed afterwards.

## Phase 0
- Environment: Rust 1.100 (rustup via winget), VS Build Tools 2022 (C++, Windows SDK 10.0.26100), Node 24, WebView2 157.
- Tauri 2.12 + React 19 + TS 5.9 + Vite 8 + Tailwind 4; entries `index.html` (editor), `overlay.html`.
- Tray (Open editor / Pause / Quit), single instance, logging with panic hook.

## Phase 1
- Hooks with supervisor + watchdog, hold/tap, swallowed nav keys, hotkey recorder; click-through non-activating overlay; per-monitor DPI placement; Rust hit testing; focus restore + 30 ms.
- ✅ Select-all via panel in a Win32 edit control (`sel=0,30`). Windows 11 Notepad opens files as tabs in the user's own window, so a dedicated test window (`scripts/test-target.ps1`) was used.
- ✅ typeText "Příliš žluťoučký kůň úpěl ďábelské ódy 😀" inserted exactly.
- ✅ Both monitors (1920×1080 @125 % and @100 %), clamped in the corners.
- ✅ Latency (hook event → first painted frame): **release 10–19 ms**, debug 7–55 ms.

## Phase 2
- Editor per SPEC 8 (profiles, preview, palette, inspector, icon picker incl. exe icons, grid 2–8×2–8, folders, context menu, import/export, autosave 500 ms, settings tab).
- ✅ Without touching JSON: created a profile for an app from the running-apps list, dragged "Další skladba" into a slot, changed its icon (globe), dragged it to another slot, moved it into a new folder; in the overlay the folder opens and shows the button; after an app restart everything is still there.

## Phase 3
- Profile follows the foreground app, fill from default, starter profiles + first-run wizard, actions appVolume, audioDevice, window, obs, multi, toggle, switchProfile, nowPlaying.
- ✅ Over Brave the panel shows the browser profile (new tab, reopen tab, close tab, private window, reload, history + two buttons filled from the default profile); over the shell (`explorer.exe`, desktop/taskbar) the default profile.
- ✅ Output switch Realtek speakers → MSI monitor → back, read back from Windows (`examples/audioswitch.rs`).
- ✅ OBS: scene switch, record toggle and live recording state against a mock obs-websocket v5 server (`tests/obs_mock.rs`). OBS Studio is not installed on this PC.
- Note: the user completed the wizard with an older build that did not offer starter profiles yet; the browser starter profile was then written with `examples/write_starters.rs` (same code).

## Phase 4
- ✅ `tests/sdk_host.rs`: install → start → register → willAppear → keyDown → setTitle → setSettings, survives host restart, uninstall; crashing plugin → Error after 3 restarts.
- ✅ Test plugin installed by dragging `com.deckless.testplugin.streamDeckPlugin` from Explorer onto the editor; Property Inspector loads in the editor and connects; "Counter" in the panel counted to 1 and still showed 1 after restarting the app.
- Public open-source Windows plugins were not tried: downloading third-party code into the user's machine was not done without the user. The test plugin exercises the same protocol path (Node runtime, PI, settings).
- Plugin processes are in a job object, so they die with the app even on a crash.

## Phase 5
- NSIS installer: `src-tauri/target/release/bundle/nsis/Deckless_0.1.0_x64-setup.exe` (~2.9 MB), per-user install, `.streamDeckPlugin` association, autostart via Run key (release only), app icon.
- README in Czech.

## Non-functional measurements (release build, idle, no plugins)
- Overlay latency 10–19 ms (target < 100 ms) ✅
- CPU while idle: 0 s over 10 s ✅
- Memory: deckless.exe 11 MB private; with WebView2 the whole process tree is ~169 MB private (WebView2 ~158 MB). Target "under 150 MB" is **not** met; the remainder is the WebView2 runtime baseline for the always-loaded overlay. `--in-process-gpu --renderer-process-limit=1` was tried and did not reduce it, so Tauri defaults are kept.

## SPEC checklist (summary)
See the list at the end of the session report; highlights of what is *not* done:
- Installing the built installer on this PC (needs the user to run it).
- Real OBS and third-party plugins not tried (not available / not downloaded).
- Memory target (see above).
- Blur behind the panel (translucency only, see DECISIONS).

## After phase 5: plugins without installing Node.js (2026-11-28)
- Node plugins download their own Node.js (see DECISIONS "Plugins without installing anything"); the Plugins tab shows "Downloading Node.js… 42 %", the store no longer says "Needs Node.js".
- ✅ `tests/node_runtime_online.rs` (`--ignored`): downloads Node 24 from nodejs.org, verifies SHA-256, starts the test plugin on it and it registers. `store_online` installs a plugin from GitHub. With the old HTTP client the Node download failed on this PC with "invalid peer certificate: UnknownIssuer"; the store uses the same (now fixed) client.
- ✅ cargo test, clippy, Vitest, typecheck, lint; installer rebuilt.
- Not checked in the UI here: Deckless was running as the user's installed copy, so it was not closed for screenshot checks.

## Releases and in-app updates (2026-11-28)
- CHANGELOG.md, `npm run release` (scripts/release.mjs), updater in the app (Settings → Updates, banner in the editor), signing key generated outside the repo.
- ✅ `npm run release -- 1.0.0 --dry-run`: signed installer, `.sig` and `latest.json` built, versions put back. `cargo run --example verify_update -- ../release/v1.0.0`: signature valid, modified installer rejected.
- ✅ Vitest (incl. release script helpers), typecheck, lint, cargo test, clippy, fmt, prettier.
- Not yet tested: a real update from one release to the next. The running app on this PC is 0.1.0 without an updater, so 1.0.0 has to be installed once by hand; the first in-app update is 1.0.0 → the next version.

## More plugins, all tested (2026-11-28)
- Plugin test bench (`examples/plugin_bench.rs`), store grown from 39 to 69 plugins (new AI category), .NET runtimes for C# plugins, host reports Stream Deck 7.1 with secrets/resources/message ids, setImage file paths, localized action names.
- Bench results before the changes: 31 of 39 store plugins passed; failures were the bench's own file server (HTML plugins), Star Citizen (.NET 8 missing) and Destiny Item Manager inspectors (same server). Spotify passed, but its key images were broken (fixed). 53 new candidates: 47 passed; left out the failing ones and those without a licence.
- Discord: Lazy Deck's mute/deafen keys were pressed with Discord running; they report "no microphone" unless Discord is in a voice channel (by design: they mute only Discord). The system Microphone key of Lazy Deck toggled the real microphone and back.
- ✅ Final bench over the new store (fresh Node.js/.NET downloads): 69 of 69 pass; 3 log warnings only because HWiNFO, LibreHardwareMonitor and the DIM web app are not running here.
- Spotify setup: the setup web page (127.0.0.1:6545) starts in Deckless; signing in needs the user's Spotify Premium account and was not done here.
- Side effect of an early bench run: German-named Lazy Deck actions ("Steam starten", "Discord öffnen", …) were pressed and opened apps on the PC; the risky-action list now covers app launching in several languages.

## Spotify setup fix and suggested app profiles (2026-12-02)
- Spotify setup page never loaded on the user's PC: the host reported language `cs`, the plugin opened `/?lang=cs`, its server threw on the missing `cs.json` after sending the 200 header and the request hung (reproduced: `/cs.json` times out, `/en.json` answers in 9 ms). Plugins now get only Stream Deck languages (fallback `en`).
- Recipes (`profiles/recipes.rs`): new app profiles are filled with suggested buttons; "Suggest buttons" in the profile bar fills empty slots and skips actions already present; a store plugin (Spotify) is offered with an Install button.
- ✅ cargo test, clippy, fmt, Vitest, typecheck, lint, prettier.
- Not checked in the UI here: the user's installed Deckless was running. The Spotify sign-in itself needs the user's Spotify Premium account and a developer app.

## Open points
- Run `Deckless_0.1.0_x64-setup.exe`, check it installs and starts (tray icon), and that double-clicking a `.streamDeckPlugin` installs the plugin.
- SmartScreen warns on the first install of the unsigned `Deckless-Setup.exe` (in-app updates are not affected: files the app downloads have no Mark of the Web). Options checked 2026-11-28: SignPath Foundation (free; needs an OSI licence, CI builds and an approved application; publisher "SignPath Foundation"), an OV certificate (~300–500 USD/year, publisher = the user, reputation still builds over weeks), Azure Artifact Signing (not for individuals outside US/Canada). The user decided to leave it for now.

## Known issues
- Input injected by another process is dropped while the editor (WebView2) is the foreground window; real input is fine.
- Vitest must be started from PowerShell/cmd on this machine (Git Bash breaks Vitest 5).
