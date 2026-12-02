//! Suggested buttons for an app profile ("recipes"). When the user adds a profile for an
//! app, or asks for suggestions in an existing one, the editor fills it with what people
//! usually want for that app: Spotify gets playback and its volume, Discord mute/deafen
//! and its shortcuts, Teams/Zoom meeting controls and so on.
//!
//! A slot lists alternatives, best first. A plugin action is used only when the plugin is
//! installed and ready (Spotify's needs a finished sign-in), otherwise the built-in
//! fallback is used, so a suggested profile always works right away. Shortcuts are only
//! the apps' own defaults; while the profile is active the app is in the foreground, so
//! in-app shortcuts reach it.

use serde::Serialize;

use super::model::{Action, Button, MediaOp, VolumeOp, WindowOp};
use super::starters::{self, CHROMIUM_BROWSERS, FIREFOX, VSCODE};
use crate::keys::KeyCombo;
use crate::lang::Lang;

pub const SPOTIFY_PLUGIN: &str = "com.ntanis.essentials-for-spotify";

/// What the recipes need to know about installed plugins (a trait so tests need no host).
pub trait PluginEnv {
    /// A new button for the plugin action (title and icon from the plugin), or `None` when
    /// the plugin or the action is not installed.
    fn button(&self, plugin: &str, action: &str) -> Option<Button>;
    /// Whether the plugin is installed and needs no more setup.
    fn ready(&self, plugin: &str) -> bool;
    fn installed(&self, plugin: &str) -> bool;
}

/// No plugins at all (tests, or when the plugin host is not running).
pub struct NoPlugins;

impl PluginEnv for NoPlugins {
    fn button(&self, _: &str, _: &str) -> Option<Button> {
        None
    }
    fn ready(&self, _: &str) -> bool {
        false
    }
    fn installed(&self, _: &str) -> bool {
        false
    }
}

enum Alt {
    /// Used when the plugin is installed and ready.
    Plugin(&'static str, &'static str),
    /// The plugin's setup button, only while the plugin is installed but not ready.
    Setup(&'static str, &'static str),
    /// Used unless the plugin is ready (the plugin's own buttons cover it then).
    UnlessReady(&'static str, Button),
    Builtin(Button),
}

impl Alt {
    fn covers(&self, action: &Action) -> bool {
        match (self, action) {
            (
                Alt::Plugin(p, a) | Alt::Setup(p, a),
                Action::Plugin {
                    plugin_uuid,
                    action_uuid,
                },
            ) => plugin_uuid == p && action_uuid == a,
            (Alt::UnlessReady(_, b) | Alt::Builtin(b), action) => same_action(&b.action, action),
            _ => false,
        }
    }
}

/// Compares actions ignoring the parts a user typically tweaks (volume step).
fn same_action(a: &Action, b: &Action) -> bool {
    match (a, b) {
        (
            Action::AppVolume {
                exe: e1, op: o1, ..
            },
            Action::AppVolume {
                exe: e2, op: o2, ..
            },
        ) => e1 == e2 && o1 == o2,
        (Action::Volume { op: o1, .. }, Action::Volume { op: o2, .. }) => o1 == o2,
        _ => a == b,
    }
}

type Slot = Vec<Alt>;

struct Recipe {
    slots: Vec<Slot>,
    /// Store catalog id and UUID of a plugin that makes the profile better.
    store_plugin: Option<(&'static str, &'static str)>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub buttons: Vec<Button>,
    /// Store catalog id of a plugin worth installing for this app (not installed yet).
    pub store_plugin: Option<String>,
    /// True when the app is known; false for the generic suggestion.
    pub known: bool,
}

fn t(lang: Lang, cs: &str, en: &str) -> String {
    match lang {
        Lang::Cs => cs.into(),
        Lang::En => en.into(),
    }
}

fn hk(ctrl: bool, shift: bool, alt: bool, key: &str) -> Action {
    Action::hotkey(KeyCombo::new(ctrl, shift, alt, false, key))
}

fn b(title: String, icon: &str, action: Action) -> Alt {
    Alt::Builtin(Button::new(&title, icon, action))
}

fn app_volume(exe: &str, op: VolumeOp) -> Action {
    Action::AppVolume {
        exe: exe.into(),
        op,
        step: 10,
    }
}

/// Volume down / up / mute of the app itself (only its own audio session).
fn volume_slots(lang: Lang, exe: &str) -> Vec<Slot> {
    vec![
        vec![b(
            t(lang, "Hlasitost −", "Volume −"),
            "volume-1",
            app_volume(exe, VolumeOp::Down),
        )],
        vec![b(
            t(lang, "Hlasitost +", "Volume +"),
            "volume-2",
            app_volume(exe, VolumeOp::Up),
        )],
        vec![b(
            t(lang, "Ztlumit", "Mute"),
            "volume-x",
            app_volume(exe, VolumeOp::MuteToggle),
        )],
    ]
}

// Action UUIDs of Essentials for Spotify.
const SPOTIFY_SETUP: &str = "com.ntanis.essentials-for-spotify.setup-button";
const SPOTIFY_PLAY: &str = "com.ntanis.essentials-for-spotify.play-pause-button";
const SPOTIFY_PREV: &str = "com.ntanis.essentials-for-spotify.previous-song-button";
const SPOTIFY_NEXT: &str = "com.ntanis.essentials-for-spotify.next-song-button";
const SPOTIFY_LIKE: &str = "com.ntanis.essentials-for-spotify.like-unlike-button";
const SPOTIFY_SHUFFLE: &str = "com.ntanis.essentials-for-spotify.shuffle-button";

fn spotify(lang: Lang) -> Recipe {
    let p = SPOTIFY_PLUGIN;
    let media = |cs: &str, en: &str, icon: &str, op: MediaOp| {
        Alt::Builtin(Button::new(&t(lang, cs, en), icon, Action::Media { op }))
    };
    let mut slots = vec![
        vec![Alt::Setup(p, SPOTIFY_SETUP)],
        vec![
            Alt::Plugin(p, SPOTIFY_PLAY),
            media("Přehrát/pauza", "Play/pause", "play", MediaOp::PlayPause),
        ],
        vec![
            Alt::Plugin(p, SPOTIFY_PREV),
            media("Předchozí", "Previous", "skip-back", MediaOp::Previous),
        ],
        vec![
            Alt::Plugin(p, SPOTIFY_NEXT),
            media("Další", "Next", "skip-forward", MediaOp::Next),
        ],
        vec![Alt::Plugin(p, SPOTIFY_LIKE)],
        vec![Alt::Plugin(p, SPOTIFY_SHUFFLE)],
        vec![Alt::UnlessReady(
            p,
            Button::new(
                &t(lang, "Co hraje", "Now playing"),
                "music",
                Action::NowPlaying {},
            ),
        )],
    ];
    slots.extend(volume_slots(lang, "spotify.exe"));
    Recipe {
        slots,
        store_plugin: Some(("spotify", p)),
    }
}

fn discord(lang: Lang, exe: &str) -> Recipe {
    // Discord's default keybinds work while Discord is focused and toggle its real
    // mute/deafen, which then also shows in Discord itself.
    let mut slots = vec![
        vec![b(
            t(lang, "Ztlumit mikrofon", "Mute mic"),
            "mic-off",
            hk(true, true, false, "M"),
        )],
        vec![b(
            t(lang, "Ohluchnout", "Deafen"),
            "headphones",
            hk(true, true, false, "D"),
        )],
        vec![b(
            t(lang, "Rychlé přepnutí", "Quick switcher"),
            "search",
            hk(true, false, false, "K"),
        )],
        vec![b(
            t(lang, "Přijmout hovor", "Answer call"),
            "phone",
            hk(true, false, false, "Enter"),
        )],
        vec![b(
            t(lang, "Nahrát soubor", "Upload file"),
            "upload",
            hk(true, true, false, "U"),
        )],
    ];
    slots.extend(volume_slots(lang, exe));
    Recipe {
        slots,
        store_plugin: None,
    }
}

fn teams(lang: Lang, exe: &str) -> Recipe {
    let mut slots = vec![
        vec![b(
            t(lang, "Ztlumit mikrofon", "Mute mic"),
            "mic-off",
            hk(true, true, false, "M"),
        )],
        vec![b(
            t(lang, "Kamera", "Camera"),
            "video",
            hk(true, true, false, "O"),
        )],
        vec![b(
            t(lang, "Sdílet obrazovku", "Share screen"),
            "screen-share",
            hk(true, true, false, "E"),
        )],
        vec![b(
            t(lang, "Zvednout ruku", "Raise hand"),
            "flag",
            hk(true, true, false, "K"),
        )],
        vec![b(
            t(lang, "Zavěsit", "Hang up"),
            "phone-off",
            hk(true, true, false, "H"),
        )],
        vec![b(
            t(lang, "Přijmout s videem", "Accept with video"),
            "phone",
            hk(true, true, false, "A"),
        )],
    ];
    slots.extend(volume_slots(lang, exe).into_iter().take(2));
    Recipe {
        slots,
        store_plugin: None,
    }
}

fn zoom(lang: Lang) -> Recipe {
    let alt = |key: &str| hk(false, false, true, key);
    let slots = vec![
        vec![b(
            t(lang, "Ztlumit mikrofon", "Mute mic"),
            "mic-off",
            alt("A"),
        )],
        vec![b(t(lang, "Kamera", "Camera"), "video", alt("V"))],
        vec![b(
            t(lang, "Sdílet obrazovku", "Share screen"),
            "screen-share",
            alt("S"),
        )],
        vec![b(t(lang, "Zvednout ruku", "Raise hand"), "flag", alt("Y"))],
        vec![b(t(lang, "Chat", "Chat"), "message-square", alt("H"))],
        vec![b(t(lang, "Účastníci", "Participants"), "users", alt("U"))],
        vec![b(t(lang, "Nahrávat", "Record"), "circle-dot", alt("R"))],
        vec![b(
            t(lang, "Ukončit schůzku", "End meeting"),
            "phone-off",
            alt("Q"),
        )],
    ];
    Recipe {
        slots,
        store_plugin: None,
    }
}

fn slack(lang: Lang) -> Recipe {
    let slots = vec![
        vec![b(
            t(lang, "Rychlé přepnutí", "Quick switcher"),
            "search",
            hk(true, false, false, "K"),
        )],
        vec![b(
            t(lang, "Nepřečtené", "All unreads"),
            "inbox",
            hk(true, true, false, "A"),
        )],
        vec![b(
            t(lang, "Vlákna", "Threads"),
            "message-circle",
            hk(true, true, false, "T"),
        )],
        vec![b(
            t(lang, "Zmínky", "Mentions"),
            "at-sign",
            hk(true, true, false, "M"),
        )],
        vec![b(
            t(lang, "Přímé zprávy", "Direct messages"),
            "message-square",
            hk(true, true, false, "K"),
        )],
        vec![b(
            t(lang, "Označit přečtené", "Mark all read"),
            "check",
            hk(false, true, false, "Escape"),
        )],
        vec![b(
            t(lang, "Zpět", "Back"),
            "arrow-left",
            hk(false, false, true, "Left"),
        )],
    ];
    Recipe {
        slots,
        store_plugin: None,
    }
}

fn vlc(lang: Lang) -> Recipe {
    let key = |k: &str| hk(false, false, false, k);
    let slots = vec![
        vec![b(
            t(lang, "Přehrát/pauza", "Play/pause"),
            "play",
            key("Space"),
        )],
        vec![b(t(lang, "Předchozí", "Previous"), "skip-back", key("P"))],
        vec![b(t(lang, "Další", "Next"), "skip-forward", key("N"))],
        vec![b(
            t(lang, "Celá obrazovka", "Fullscreen"),
            "maximize",
            key("F"),
        )],
        vec![b(
            t(lang, "Hlasitost −", "Volume −"),
            "volume-1",
            hk(true, false, false, "Down"),
        )],
        vec![b(
            t(lang, "Hlasitost +", "Volume +"),
            "volume-2",
            hk(true, false, false, "Up"),
        )],
        vec![b(t(lang, "Ztlumit", "Mute"), "volume-x", key("M"))],
        vec![b(
            t(lang, "Snímek", "Snapshot"),
            "camera",
            hk(false, true, false, "S"),
        )],
    ];
    Recipe {
        slots,
        store_plugin: None,
    }
}

fn from_buttons(buttons: Vec<Button>) -> Recipe {
    Recipe {
        slots: buttons.into_iter().map(|b| vec![Alt::Builtin(b)]).collect(),
        store_plugin: None,
    }
}

/// For apps without a recipe: window helpers, plus the app's own volume when it plays
/// sound (games, players), which is what an app profile is most often made for.
fn generic(lang: Lang, exe: &str, plays_audio: bool) -> Recipe {
    let mut slots = Vec::new();
    if plays_audio {
        slots.extend(volume_slots(lang, exe));
    }
    let win = |op: WindowOp| Action::Window { op };
    slots.push(vec![b(
        t(lang, "Na další monitor", "Next monitor"),
        "monitor-up",
        win(WindowOp::NextMonitor),
    )]);
    slots.push(vec![b(
        t(lang, "Vždy navrchu", "Always on top"),
        "pin",
        win(WindowOp::TopmostToggle),
    )]);
    slots.push(vec![b(
        t(lang, "Minimalizovat", "Minimize"),
        "minimize",
        win(WindowOp::Minimize),
    )]);
    Recipe {
        slots,
        store_plugin: None,
    }
}

fn recipe(lang: Lang, exe: &str) -> Option<Recipe> {
    Some(match exe {
        "spotify.exe" => spotify(lang),
        "discord.exe" | "discordptb.exe" | "discordcanary.exe" => discord(lang, exe),
        "ms-teams.exe" | "teams.exe" => teams(lang, exe),
        "zoom.exe" => zoom(lang),
        "slack.exe" => slack(lang),
        "vlc.exe" => vlc(lang),
        e if e == FIREFOX => {
            from_buttons(starters::browser_buttons(lang, hk(true, true, false, "P")))
        }
        e if CHROMIUM_BROWSERS.contains(&e) => {
            from_buttons(starters::browser_buttons(lang, hk(true, true, false, "N")))
        }
        e if e == VSCODE => from_buttons(starters::vscode_buttons(lang)),
        _ => return None,
    })
}

/// Buttons suggested for `exe`, at most `max`, leaving out what `existing` already does.
/// `plays_audio` tells the generic suggestion whether the app has its own audio session.
pub fn suggest(
    lang: Lang,
    exe: &str,
    plays_audio: bool,
    plugins: &dyn PluginEnv,
    existing: &[Action],
    max: usize,
) -> Suggestion {
    let exe = exe.trim().to_ascii_lowercase();
    let known = recipe(lang, &exe);
    let is_known = known.is_some();
    let r = known.unwrap_or_else(|| generic(lang, &exe, plays_audio));
    let mut buttons = Vec::new();
    for slot in r.slots {
        if buttons.len() >= max {
            break;
        }
        if slot
            .iter()
            .any(|alt| existing.iter().any(|a| alt.covers(a)))
        {
            continue;
        }
        let pick = slot.into_iter().find_map(|alt| match alt {
            Alt::Plugin(p, a) if plugins.ready(p) => plugins.button(p, a),
            Alt::Setup(p, a) if plugins.installed(p) && !plugins.ready(p) => plugins.button(p, a),
            Alt::UnlessReady(p, b) if !plugins.ready(p) => Some(b),
            Alt::Builtin(b) => Some(b),
            _ => None,
        });
        buttons.extend(pick);
    }
    let store_plugin = r
        .store_plugin
        .filter(|(_, uuid)| !plugins.installed(uuid))
        .map(|(id, _)| id.to_string());
    Suggestion {
        buttons,
        store_plugin,
        known: is_known,
    }
}

/// Whether Essentials for Spotify has finished its sign-in (it keeps a refresh token in
/// its global settings once the Spotify login went through).
pub fn spotify_signed_in(global: &serde_json::Value) -> bool {
    global
        .get("refreshToken")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|s| !s.is_empty())
}

/// Readiness of plugins that need a setup step before their buttons do anything.
pub fn plugin_ready(plugin: &str, global_settings: &serde_json::Value) -> bool {
    match plugin {
        SPOTIFY_PLUGIN => spotify_signed_in(global_settings),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    struct Fake {
        installed: HashSet<&'static str>,
        ready: HashSet<&'static str>,
    }

    impl PluginEnv for Fake {
        fn button(&self, plugin: &str, action: &str) -> Option<Button> {
            self.installed(plugin).then(|| {
                Button::new(
                    action,
                    "puzzle",
                    Action::Plugin {
                        plugin_uuid: plugin.into(),
                        action_uuid: action.into(),
                    },
                )
            })
        }
        fn ready(&self, plugin: &str) -> bool {
            self.ready.contains(plugin)
        }
        fn installed(&self, plugin: &str) -> bool {
            self.installed.contains(plugin)
        }
    }

    fn types(s: &Suggestion) -> Vec<&'static str> {
        s.buttons.iter().map(|b| b.action.type_name()).collect()
    }

    #[test]
    fn spotify_without_plugin_uses_builtin_and_recommends_store() {
        let s = suggest(Lang::En, "Spotify.exe", false, &NoPlugins, &[], 8);
        assert!(s.known);
        assert_eq!(s.store_plugin.as_deref(), Some("spotify"));
        assert_eq!(
            types(&s),
            [
                "media",
                "media",
                "media",
                "nowPlaying",
                "appVolume",
                "appVolume",
                "appVolume"
            ]
        );
    }

    #[test]
    fn spotify_plugin_not_signed_in_gets_setup_first() {
        let env = Fake {
            installed: [SPOTIFY_PLUGIN].into(),
            ready: HashSet::new(),
        };
        let s = suggest(Lang::Cs, "spotify.exe", false, &env, &[], 8);
        assert_eq!(s.store_plugin, None);
        assert_eq!(s.buttons.len(), 8);
        assert!(matches!(
            &s.buttons[0].action,
            Action::Plugin { action_uuid, .. } if action_uuid == SPOTIFY_SETUP
        ));
        // Playback works right away through media keys until the sign-in is done.
        assert_eq!(
            s.buttons[1].action,
            Action::Media {
                op: MediaOp::PlayPause
            }
        );
    }

    #[test]
    fn spotify_signed_in_uses_plugin_buttons() {
        let env = Fake {
            installed: [SPOTIFY_PLUGIN].into(),
            ready: [SPOTIFY_PLUGIN].into(),
        };
        let s = suggest(Lang::En, "spotify.exe", false, &env, &[], 8);
        assert_eq!(
            types(&s),
            [
                "plugin",
                "plugin",
                "plugin",
                "plugin",
                "plugin",
                "appVolume",
                "appVolume",
                "appVolume"
            ]
        );
    }

    #[test]
    fn existing_buttons_are_not_suggested_again() {
        let existing = [
            hk(true, true, false, "M"),
            Action::AppVolume {
                exe: "discord.exe".into(),
                op: VolumeOp::Up,
                step: 3,
            },
        ];
        let s = suggest(Lang::En, "discord.exe", false, &NoPlugins, &existing, 8);
        assert_eq!(s.buttons.len(), 6);
        assert!(!s
            .buttons
            .iter()
            .any(|b| existing.iter().any(|e| same_action(&b.action, e))));
        // A plugin play/pause covers the media-key fallback of the same slot.
        let env = Fake {
            installed: [SPOTIFY_PLUGIN].into(),
            ready: HashSet::new(),
        };
        let existing = [Action::Plugin {
            plugin_uuid: SPOTIFY_PLUGIN.into(),
            action_uuid: SPOTIFY_PLAY.into(),
        }];
        let s = suggest(Lang::En, "spotify.exe", false, &env, &existing, 8);
        assert!(!s.buttons.iter().any(|b| b.action
            == Action::Media {
                op: MediaOp::PlayPause
            }));
    }

    #[test]
    fn respects_slot_limit() {
        let s = suggest(Lang::En, "zoom.exe", false, &NoPlugins, &[], 4);
        assert_eq!(s.buttons.len(), 4);
    }

    #[test]
    fn unknown_app_gets_volume_only_when_it_plays_audio() {
        let quiet = suggest(Lang::En, "game.exe", false, &NoPlugins, &[], 8);
        assert!(!quiet.known);
        assert_eq!(types(&quiet), ["window", "window", "window"]);
        let loud = suggest(Lang::En, "game.exe", true, &NoPlugins, &[], 8);
        assert_eq!(loud.buttons.len(), 6);
        assert_eq!(
            loud.buttons[0].action,
            app_volume("game.exe", VolumeOp::Down)
        );
    }

    #[test]
    fn browsers_reuse_starter_buttons() {
        let s = suggest(Lang::En, "firefox.exe", false, &NoPlugins, &[], 8);
        assert_eq!(s.buttons[3].action, hk(true, true, false, "P"));
    }

    #[test]
    fn spotify_sign_in_detection() {
        assert!(!spotify_signed_in(
            &serde_json::json!({ "connectorPort": 6545 })
        ));
        assert!(!spotify_signed_in(
            &serde_json::json!({ "refreshToken": null })
        ));
        assert!(spotify_signed_in(
            &serde_json::json!({ "refreshToken": "abc" })
        ));
        assert!(plugin_ready("com.lazydeck.plugin", &serde_json::json!({})));
    }
}
