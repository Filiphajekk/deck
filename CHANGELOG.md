# Changelog

Co se mění mezi verzemi Deckless. Každá verze je na GitHubu v [Releases](https://github.com/Filiphajekk/deck/releases) i se staženým instalátorem; aplikace si odtud bere aktualizace.

What changes between Deckless versions. Every version is in GitHub [Releases](https://github.com/Filiphajekk/deck/releases) with its installer; the app takes its updates from there.

<!-- New changes go under "Unreleased" (Czech and English). `npm run release -- <version>`
     turns that section into the release notes and starts a new empty one. -->

## Unreleased

## 1.0.0 – 2026-11-28

### Česky

První vydaná verze.

- Panel tlačítek u kurzoru myši (kruh nebo mřížka) na klávesovou zkratku nebo tlačítko myši: zkratky, psaní textu, média, hlasitost aplikací, výstupní zařízení, okna, OBS, vícekrokové akce a přepínače.
- Profily pro jednotlivé aplikace, které se přepínají podle okna v popředí, a startovní profily pro prohlížeče a OBS.
- Editor s náhledem panelu, přetahováním akcí, ikonami (i z programů), složkami, importem a exportem.
- Pluginy pro Stream Deck: instalace ze souboru nebo z vestavěného obchodu se 39 open-source pluginy, nastavení pluginu přímo v editoru.
- Pluginy v Node.js fungují bez instalace Node.js: aplikace si sama stáhne a ověří verzi, kterou plugin potřebuje, a ukáže průběh.
- Stabilita: pluginy, které padají, se samy restartují a při opakovaných pádech se zastaví, start aplikace nečeká na pluginy, stahování funguje i s antivirem, který kontroluje HTTPS.
- Aktualizace přímo v aplikaci: v Nastavení → Aktualizace, nebo z lišty, která se objeví, když vyjde nová verze.

### English

First released version.

- Button panel at the mouse cursor (ring or grid) on a hotkey or mouse button: shortcuts, typing text, media, per-app volume, output device, windows, OBS, multi-step actions and toggles.
- Per-app profiles that follow the foreground window, and starter profiles for browsers and OBS.
- Editor with a panel preview, drag and drop, icons (also from programs), folders, import and export.
- Stream Deck plugins: install from a file or from the built-in store with 39 open-source plugins, plugin settings right in the editor.
- Node.js plugins work without installing Node.js: the app downloads and verifies the version the plugin needs and shows the progress.
- Stability: crashing plugins restart by themselves and stop after repeated crashes, app start does not wait for plugins, downloads work with antivirus HTTPS inspection.
- In-app updates: Settings → Updates, or the bar that appears when a new version is out.

