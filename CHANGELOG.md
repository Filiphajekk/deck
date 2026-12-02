# Changelog

Co se mění mezi verzemi Deckless. Každá verze je na GitHubu v [Releases](https://github.com/Filiphajekk/deck/releases) i se staženým instalátorem; aplikace si odtud bere aktualizace.

What changes between Deckless versions. Every version is in GitHub [Releases](https://github.com/Filiphajekk/deck/releases) with its installer; the app takes its updates from there.

<!-- New changes go under "Unreleased" (Czech and English). `npm run release -- <version>`
     turns that section into the release notes and starts a new empty one. -->

## Unreleased

## 1.1.0 – 2026-12-02

### Česky

- Opraveno: tlačítko Setup u pluginu Spotify otevřelo v češtině prázdnou stránku, která se nikdy nenačetla. Pluginům se teď hlásí jazyk, kterému rozumí (stejně jako Stream Deck), takže průvodce nastavením funguje.
- Nový profil pro aplikaci se rovnou naplní tlačítky, která se k ní hodí: Spotify dostane přehrávání a hlasitost, Discord ztlumení mikrofonu, ohluchnutí a své zkratky, Teams a Zoom ovládání schůzky, dále Slack, VLC, prohlížeče a VS Code. U ostatních aplikací nabídne hlasitost (když hrají zvuk) a práci s oknem.
- Tlačítko „Navrhnout tlačítka“ v profilu doplní do volných míst, co k aplikaci ještě chybí. Když je pro aplikaci v obchodě plugin (třeba Spotify), nabídne ho rovnou nainstalovat.

### English

- Fixed: the Setup button of the Spotify plugin opened a blank page that never loaded when Deckless was in Czech. Plugins are now told a language they understand (like on a Stream Deck), so the setup guide works.
- A new app profile now starts with buttons that suit the app: playback and volume for Spotify, mute, deafen and shortcuts for Discord, meeting controls for Teams and Zoom, plus Slack, VLC, browsers and VS Code. Other apps get their volume (when they play sound) and window controls.
- "Suggest buttons" in a profile fills empty slots with what is still missing for the app. When the store has a plugin for the app (e.g. Spotify), it offers to install it right there.

## 1.0.1 – 2026-11-28

### Česky

- Obchod s pluginy má 69 pluginů místo 39. Nově třeba Discord (ztlumení mikrofonu a ohlušení přes Lazy Deck), TeamSpeak 5, Claude Code, YouTube Music, Last.fm, Voicemeeter, Twitch, Toggl, Clockify, Obsidian a hry: Steam, Helldivers 2, iRacing, Microsoft Flight Simulator. Pro Claude je nová kategorie AI.
- Každý plugin v obchodě byl před zařazením automaticky otestovaný: instalace, spuštění, tlačítka i jejich nastavení.
- Pluginy napsané v C# fungují bez instalace .NET. Když ho Windows nemají, Deckless si ho sám stáhne a ověří, stejně jako Node.js.
- Opraveno: tlačítka některých pluginů (např. Spotify) ukazovala rozbité ikony.
- Opraveno: novější pluginy odmítaly některé funkce (např. přihlašovací údaje), protože se jim Deckless hlásil jako starý Stream Deck.
- Názvy akcí pluginů jsou česky nebo anglicky, pokud je plugin nabízí (dřív třeba německy).

### English

- The plugin store has 69 plugins instead of 39. New ones include Discord (mute and deafen via Lazy Deck), TeamSpeak 5, Claude Code, YouTube Music, Last.fm, Voicemeeter, Twitch, Toggl, Clockify, Obsidian and games: Steam, Helldivers 2, iRacing, Microsoft Flight Simulator. There is a new AI category for Claude.
- Every plugin in the store was tested automatically before it was added: install, start, keys and their settings.
- Plugins written in C# work without installing .NET. When Windows does not have it, Deckless downloads and verifies it by itself, like Node.js.
- Fixed: keys of some plugins (e.g. Spotify) showed broken icons.
- Fixed: newer plugins refused some features (e.g. sign-in data) because Deckless reported itself as an old Stream Deck.
- Plugin action names are shown in Czech or English when the plugin has them (before, e.g. in German).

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

