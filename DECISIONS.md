# Decisions

Decisions made where the spec left room (one sentence each, newest at the bottom of each section).

## Phase 0
- Tauri is pinned to 2.x (crates.io already offers 3.0 alpha; the spec requires Tauri 2).
- TypeScript is pinned to 5.9 because typescript-eslint does not support TS 7 yet.
- The editor window is created on demand and destroyed on close to keep idle memory low; the overlay is created once at startup and only shown/hidden.
- Closing the editor does not quit the app; only "Quit" in the tray does.
- When launched with `--autostart` (login) the editor is not opened; a manual launch opens it.
- Data directory can be overridden with env `DECKLESS_DATA_DIR` so tests never touch the real `%APPDATA%`.
- Logs rotate daily and keep 7 files.
- App icon is an original SVG (8 segments around a centre, `assets/app-icon.svg`) rendered by `tauri icon`.
- In-app drag & drop in the editor uses pointer events, because Tauri's native file drop (needed for installing plugins) disables HTML5 drag & drop on Windows.

## Phase 1
- The overlay window is click-through and never receives input; all hit testing (angle-based radial slices, grid cells, arrows, clicks) is done in Rust from the low-level hooks, so the webview can never take focus.
- Clicks inside the panel are swallowed by the mouse hook; a click outside closes the panel and is passed through to the app below.
- Releasing any modifier of the trigger combination also ends a "hold" (users rarely release Space first).
- Before sending keystrokes, the engine waits up to 400 ms for the user to release physically held modifiers and then releases any that are still down, so Ctrl+A is not turned into Ctrl+Shift+A.
- After a swallowed trigger containing Win or Alt, an unassigned key (VK 0xE8) is injected so that Start / the menu bar do not open.
- Win+L is detected in hotkey actions and executed with `LockWorkStation`.
- Line breaks in `typeText` are sent as Enter and tabs as Tab; everything else as KEYEVENTF_UNICODE.
- Radial arrow navigation works like a d-pad: the held arrows form a direction (Up+Right = top-right slice).
- Esc closes the panel, Backspace / right click / the centre go one folder level up (or close at top level).
- In grid layout, folder pages reserve slot 0 (top-left) for "Back".
- In hold mode, releasing over a folder opens it and the panel switches to tap mode.
- Opening uses a ≤ 100 ms CSS animation; closing without an action fades out for 90 ms before the window hides; running an action hides the panel immediately (SPEC 4.5).
- Real background blur of the desktop is not possible reliably with a transparent WebView2 window (and acrylic is rectangular), so the panel uses translucency only.
- A failed action briefly (1.2 s) re-shows the panel non-interactively with a red "!" on the button; the UIPI hint is shown the same way, once.
- Elevated targets are detected (token elevation of the foreground process) and reported as a UIPI error instead of silently dropping keys.
- A hook watchdog compares `GetLastInputInfo` with the last event the hook saw and reinstalls the hooks if Windows silently removed them.
- Buttons store explicit icons/titles for both states (`stateB`); the backend only decides which state is active.
- The panel shows a curated set of ~210 Lucide icons instead of the full set to keep the overlay bundle small.
- `windows` crate 0.62 is used (same version as Tauri) to avoid duplicate builds and HWND type mismatches.
- `command` actions use `std::process::Command` (CreateProcessW underneath) with `CREATE_NO_WINDOW` when hidden.

## Phase 2
- The overlay has a small gear button (bottom-right outside the ring / top-right corner of the grid) that opens the editor (SPEC 3.2); it is hit-tested in Rust like the slots.
- Icons from executables are extracted at 256 px with `PrivateExtractIconsW` (fallback `SHGetFileInfoW`), scaled to ≤ 144 px and stored in the profile as a data URL, so the overlay never extracts icons at runtime; extraction results are cached on disk by path + mtime.
- Custom images are scaled to fit 144×144 and stored as PNG data URLs; SVG stays vector; animated GIFs keep only the first frame.
- The editor preview uses the backend's `panel_geometry` so it matches the overlay exactly, and is scaled down with CSS when the window is small.
- Empty top-level slots in app profiles show the default profile's buttons faded when "fill from default" is on.
- Clicking an action in the palette places it into the selected empty slot (or the first free one) as an alternative to dragging.
- "Try it" sends keystrokes to the window that was in the foreground before the editor (focus is restored to it first).
- Changing a layout that would drop buttons asks for confirmation and reports how many buttons are lost.
- Each profile can be exported to `<name>.deckless.json`; importing always creates a new profile with fresh ids. "Export everything" writes one JSON with config + all profiles.
- "Run as administrator" relaunches through the normal UAC prompt (`ShellExecuteEx` verb `runas`) at start; the new instance waits for the old one to exit (`--wait-pid`) so single-instance does not hand over to it. With autostart this means a UAC prompt at sign-in, which is the honest way (no UAC bypass).
- Vitest runs with its own config without Vite plugins; on this machine it must be started from PowerShell/cmd (Git Bash working-directory form breaks Vitest 5).
- All binaries (app, tests, examples) embed an app manifest with Common Controls v6 via `build.rs`, otherwise test binaries crash with STATUS_ENTRYPOINT_NOT_FOUND.

## Phase 3
- The active profile follows the foreground app continuously (WinEvent hook), not only when the panel opens; a manual `switchProfile` stays until the foreground app changes.
- Starter profiles: one "Browser" profile for all installed Chromium browsers (Chrome, Edge, Brave, Opera share the same default shortcuts) and a separate Firefox profile (private window is Ctrl+Shift+P there).
- The OBS starter profile is only offered when the OBS connection works; it gets record/stream/replay buttons plus up to five scene buttons.
- The OBS client connects lazily (first OBS action, or at start when a profile contains OBS buttons), keeps one connection, reconnects with exponential backoff (1 s → 30 s) and tracks record/stream/mute state from events for live button states.
- OBS was not installed on the build machine, so the OBS client is verified against a mock obs-websocket v5 server in an integration test (handshake with SHA-256 auth, scene switch, record toggle + RecordStateChanged event).
- "Now playing" is read on a background thread every 2 s (only when a profile has such a button); the panel just reads the cache so WinRT never delays opening.
- `audioDevice` uses `IPolicyConfig` (CLSID 870af99c-…, IID f8679f50-…, `SetDefaultEndpoint` is the 11th method) for all three roles; verified by switching the real default output and back.

## Phase 4
- The plugin host reports Stream Deck application version 6.8.0 to plugins (they compare it with their minimum version) and one virtual device `DECKLESS-VIRTUAL-0` of type 0.
- Plugins without a `UUID` in the manifest (SDK v1) take it from the folder name `<uuid>.sdPlugin`; manifests listing OS platforms without Windows are incompatible; extension-less code paths are tried as `<name>.exe`.
- Node plugins run with the system `node.exe` found on PATH (`CREATE_NO_WINDOW`); stdout/stderr go to `logs\plugin-<uuid>.log`.
- HTML plugins run in a hidden Tauri webview; Property Inspectors are shown in an iframe in the editor. Both are served by a `deckplugin://` URI scheme that injects the `connectElgatoStreamDeckSocket(...)` call (parameters URI-encoded in the query string).
- `showAlert` reuses the red "!" flash of failed actions; `showOk` and `switchToProfile` (bundled Stream Deck profiles) are logged and otherwise ignored.
- `systemDidWakeUp` is detected from a jump of the wall clock (> 30 s over a 2 s sleep) instead of a power-broadcast window.
- Two-state plugin actions toggle their state after keyUp unless the manifest sets `DisableAutomaticStates`, like the original app.
- `setImage` SVG data URLs that are not base64 are re-encoded to base64 so they work in `<img>`.
- Plugin buttons on the visible page stay "appeared" while the overlay is hidden; opening a folder in the panel switches the visible page, closing returns to the top page.
- The test plugin fixture uses the WebSocket client built into Node.js 22+, so it needs no npm packages.
- Plugin processes are assigned to a job object with KILL_ON_JOB_CLOSE so they never outlive the app.
- Phases 2–4 were developed together (shared commands/modules) and committed in one commit; the acceptance results per phase are in PROGRESS.md.
- WebView2 extra flags (`--in-process-gpu`, `--renderer-process-limit=1`) did not lower memory in a measurement, so Tauri's default browser arguments are kept.
- `README.md` is in English and links to the Czech `README.cs.md` (requested by the user; the spec asked for a Czech README, which is kept).
- Plugins whose `manifest.json` starts with the `ELGATO` header (encrypted; Elgato's own Marketplace plugins such as Discord) are rejected with a clear message. Decrypting them would mean getting around Elgato's protection, which the spec forbids. Manifests in UTF-16 or with a BOM are decoded.

## Plugin store (added on request after phase 5)
- The store catalog (40 open-source plugins with Windows support, verified with `scripts/store-check.mjs`) is bundled with the app, so browsing works offline.
- This is the only network access outside localhost and only happens when the user clicks Install: the latest release is looked up via the GitHub API, with a verified pinned download as fallback (the unauthenticated API allows 60 requests per hour). Downloads are limited to github.com and 300 MB.
- Plugins are never re-hosted in this repository; they are downloaded from their authors' releases and keep their own licences.
- When a release has several `.streamDeckPlugin` files the Windows one is preferred (name contains "win", else not "mac").
- Found while checking the store: ZIPs packed on Windows use `\` in entry names, and C# plugins give their exe without an extension (`com.barraider.delayedtext`); both are now handled like in the Stream Deck app.

## Stability fixes after user reports (app "crashing" with plugins)
- Windows logged the app as hung (AppHangB1), not crashed: plugin-related commands ran on the UI thread and decoded all plugin icons on every call (~0.64 s for two plugins), and a crash-looping plugin made the editor request the list repeatedly. All plugin/file/process commands now run on worker threads, plugin images are cached once per file, the editor shares one debounced plugin list, and the `deckplugin://` scheme is served asynchronously.
- The overlay uses `SWP_ASYNCWINDOWPOS` / `ShowWindowAsync`, so the controller never blocks on the UI thread.
- `logs\crash.log` is written synchronously on panics and unhandled native exceptions, and a watchdog logs when the UI thread stops responding (the normal log is asynchronous and loses its last lines on a hard exit).
- The community Discord plugin (fredemmott, archived) was removed from the store: it crashes on start (access violation inside the plugin) and needs a self-made Discord developer app. Elgato's own Discord plugin is encrypted, so there is no working Discord plugin; the built-in Microphone action covers muting.
- Plugin connections carry an id so a closing socket of an old process cannot drop the new connection, process generations are global, quitting kills plugins without waiting (with a 3 s fallback exit), and logs are flushed on exit.
- Root cause of the remaining freezes: when a Property Inspector socket closed, the host held its lock inside an `if let` and `send_to` locked it again (parking_lot locks are not re-entrant). The host deadlocked and with it the overlay, the editor and quitting. Lock results are now bound before use; a regression test reproduces the deadlock. Quit starts a lock-free fallback that calls TerminateProcess after 3 s.

## Plugins without installing anything (requested by the user)
- Node plugins no longer need a Node.js installed by the user (deviation from SPEC 7.2, which said "use `node` from the system"). Like the Stream Deck app, each plugin runs on the Node major its manifest asks for: pinned releases 20, 22, 24 and 26 (store plugins ask for 20, 24 and 26), downloaded from nodejs.org on first use, verified against SHA-256 values pinned in `sdk_host/node_runtime.rs`, and kept in `%APPDATA%\Deckless\runtimes\node-<version>`. Only `node.exe` and `LICENSE` are extracted.
- A Node on PATH with the same major is used without downloading. If the download fails (offline), a Node on PATH of any version is used as a fallback; without one the plugin shows "Download failed", and Restart or pressing one of its buttons retries.
- The download runs on its own thread and reports progress to the Plugins tab (`plugins:runtime`); several plugins waiting for the same runtime share one download. The folder appears only after verification, so a cut-off download is never used; leftovers and runtimes of older pinned versions are removed when the host starts.
- HTTPS downloads (store and Node.js) verify certificates with Windows (`rustls-platform-verifier`) and honour the Windows proxy. With Mozilla's root list, which ureq uses by default, downloads failed with "invalid peer certificate: UnknownIssuer" on this PC (antivirus HTTPS inspection), although browsers worked.
- The test plugin's manifest now asks for Node 24: it uses the WebSocket client built into Node 22+, so on Node 20 it never connected.

## Stability (same request)
- Installed plugins are started on a background thread, so a slow plugin start never delays the tray and the overlay at app start.
- HTML plugins have no process to watch, so a lost connection of their page now counts as a crash: the page is restarted with the same limit as processes (3 times per minute, then Error). Each start gets its own window label, because the window of the crashed run may still be closing.
- Title/image/state updates that do not change anything are not passed on (many plugins repeat them every second).
- A WebSocket client that does not register within 30 s is disconnected.
- Plugin logs over 5 MB are moved to `plugin-<uuid>.old.log` when the plugin starts.

## Versions, releases and in-app updates (requested by the user)
- Versions are released only when the user says so. Changes since the last version are collected under `## Unreleased` in `CHANGELOG.md` (Czech and English); `npm run release -- <x.y.z>` turns them into the release notes. Numbering is semver, the first public version is 1.0.0.
- Releases live on GitHub Releases (all old versions stay downloadable). Each release has `Deckless_<v>_x64-setup.exe`, its `.sig`, `latest.json` and a copy named `Deckless-Setup.exe`, so `releases/latest/download/Deckless-Setup.exe` is a stable download link. The installer is no longer committed to the repository (it grew the history by ~4 MB per build); README and `install.ps1` link to the latest release.
- Updates use the official `tauri-plugin-updater` (signed with minisign). The private key is `%USERPROFILE%\.deckless-release\updater.key`, outside the repository, without a password (single maintainer; the key file itself is the secret). Losing it means installed apps cannot be updated anymore, so it must be backed up.
- The app checks `releases/latest/download/latest.json` 20 s after start and every 6 hours (release builds, setting "Check for updates automatically", on by default). It never installs by itself: it shows a bar in the editor; "Update" downloads, verifies the signature first (a bad one is reported and nothing is closed), closes hooks/plugins and runs the installer in passive mode, which restarts the new version.
- Releases are built locally by the script (the toolchain and the key are on this PC), not in GitHub Actions: the script can be run and checked here with `--dry-run`, and the key never has to leave the PC. `examples/verify_update.rs` checks a release folder the same way the app does (signature valid, modified installer rejected).
- The updater's HTTP client (reqwest + rustls-platform-verifier) trusts the Windows certificate store, so it works with antivirus HTTPS inspection like the other downloads.

## More plugins, all tested (requested by the user)
- Store plugins are verified by `examples/plugin_bench.rs` before they are added: real download and install into a scratch data folder, start (including the runtime download), registration, all key actions shown, every action pressed that cannot affect this PC, up to four Property Inspectors opened and connected, button images decoded, plugin log scanned. HTML plugins and inspectors run in headless Edge, served by `plugin_bench_serve.mjs` (headless Edge reset connections to a hand-written server). `openUrl` is recorded instead of opening a browser. Actions whose UUID or name suggests a side effect (launching, windows, audio, typing, power…) are never pressed; a German-named plugin once slipped past an English-only list and opened Steam, so app launching words in several languages are on it.
- Accepted: plugins that pass, have a release with Windows code and an open licence (or a clear custom one such as iRaceDeck's non-commercial licence). Left out: plugins without a licence, plugins that crash (YouTube Music Controller without the app, EffectMC), macOS-only ones, and Rust+ (pairing needs Node.js and Chrome installed). Lazy Deck covers Discord: it mutes Discord's own audio session, so no Discord developer app is needed.
- The host reports Stream Deck 7.1.0 (was 6.8.0): the official SDK refuses secrets (6.9), resources and message ids (7.1) below their version and plugins then fail in setup steps. The host answers `getSecrets` (empty: there is no Marketplace), `getResources`/`setResources` (kept per button for the run) and echoes the `id` of get-requests.
- `setImage` may carry a path relative to the plugin folder (SDK: `action.setImage("imgs/on")`); it was turned into a broken data URL. Paths are now loaded from the plugin folder (cached), which fixed e.g. the Spotify keys.
- Plugin and action names are localized from `<lang>.json` with `en.json` as fallback, like the Stream Deck app.
- C# plugins that are framework-dependent .NET apps (`<exe>.runtimeconfig.json`) get the .NET they need: if Windows lacks that major, the official runtime zips (plus the Windows Desktop runtime when needed) are downloaded from Microsoft, checked against SHA-512 values pinned in `sdk_host/dotnet_runtime.rs`, merged into `%APPDATA%\Deckless\runtimes\dotnet` and the plugin starts with `DOTNET_ROOT` (and `DOTNET_ROLL_FORWARD=Major` for majors that are not pinned). Star Citizen and Command Sender needed .NET 8.
- The bench is not run automatically (it downloads ~70 plugins and runtimes); run it before changing the catalog: `cargo run --release --example plugin_bench -- catalog`.

## Suggested app profiles (requested by the user)
- Plugins see only languages the Stream Deck app has (de, en, es, fr, ja, ko, zh_CN, zh_TW), anything else is reported as `en`. Deckless's own UI language for plugin names (`<lang>.json`) is unchanged.
- Suggestions are fixed recipes per exe, not guesses from the network or an AI: only the apps' default shortcuts, which reach the app because the profile is active only while it is in the foreground.
- A recipe slot lists alternatives: a plugin action only when the plugin is installed and ready (Essentials for Spotify is ready once its global settings hold a `refreshToken`), otherwise a built-in fallback, so a suggested profile works right away. An installed but not signed-in Spotify plugin gets its Setup button first.
- Discord uses its own default keybinds (Ctrl+Shift+M / Ctrl+Shift+D) instead of Lazy Deck: they toggle Discord's real mute/deafen and work outside voice channels too.
- Unknown apps get window helpers, plus their own volume when they have an audio session right now.
