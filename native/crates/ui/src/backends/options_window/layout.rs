// SPDX-License-Identifier: GPL-3.0-only

//! The Options window's layout and titles: a port of the data and the pure functions of
//! `settings_layout` (where each setting shows, its titles and shown words, which
//! row waits for another, the groups' order). The functions that read settings take the
//! settings as a closure, so this file has no owner of its own.

use crate::options_window::{DisplayGroup, Key, Section};

type Row = (&'static str, &'static str, &'static str);

/// `ENTRY_TITLES`: titles for entries whose key does not read well as a title.
const ENTRY_TITLES: &[(&str, &str)] = &[
    // The stored name keeps its spelling, so a saved number is not lost.
    ("favourites-shown", "Favorites shown"),
    ("mirror-pictures", "Mirror images"),
    ("gaming-only", "Gaming devices only"),
    ("ui-scale", "UI scale"),
    (
        "refresh-axis-on-activation",
        "Refresh axes when the profile starts",
    ),
    ("keep-days", "Days to keep changes"),
    ("max-megabytes", "Largest history file (MB)"),
    ("disable-windows-scaling", "Ignore Windows display scaling"),
    ("software-drawing", "Draw with the processor (software)"),
    ("gdi-text", "Draw text with Windows GDI (uses less memory)"),
    ("show-stubs", "Show devices without a module"),
    ("debug", "Diagnostic logs"),
    (
        "start-with-windows",
        "Start Gremlin-Platforms when Windows starts",
    ),
    ("log-level", "Diagnostic logs"),
    ("log-when-not-responding", "Log When Not Responding"),
    ("hidhide-on-start", "HidHide Start Automatically"),
    ("hidhide-start", "HidHide"),
    ("autorelease-no-arg", "Auto-release address-only messages"),
    ("pad-args", "Treat address-only messages as 1.0"),
    ("delay-presets", "Auto-release delay presets"),
    ("recovery-copies", "Keep recovery copies"),
    (
        "find-filters-pool",
        "Filter the pool to a control that isn't on the map",
    ),
    ("recovery-seconds", "Seconds between recovery copies"),
    (
        "no-profile-action",
        "When a program with no profile comes to the front",
    ),
    ("default-profile", "Default profile"),
    ("enable-auto-loading", "Load profiles automatically"),
    ("auto-loading", "Programs and their profiles"),
    ("resolution-mode", "Mode cycle resolution"),
    ("unbound", "No actions"),
    ("recent-colours", "Recent colors"),
    ("display-mode", "Input names"),
    ("action-list", "Actions offered"),
    ("action-priorities", "Actions offered"),
    ("voice-settings-pointer", "Voice"),
    (
        "show-whats-new-after-update",
        "Show What's New after an update",
    ),
];

/// `KEY_TITLES`: names that are only right for one group, by full key.
const KEY_TITLES: &[(&str, &str)] = &[
    // Voice Settings' stored values are not rows (the panel shows them); History names them.
    ("voice/general/engine", "Voice engine"),
    ("voice/general/voice", "Voice"),
    ("voice/general/speed", "Voice speed"),
    ("voice/general/volume", "Voice volume"),
    (
        "voice/general/online-confirmed",
        "Microsoft online confirmed",
    ),
    ("global/screen-saver-mode/enabled", "Screen Saver Mode"),
    ("global/screen-saver-mode/screen-saver-on", "Screen saver"),
    (
        "global/screen-saver-mode/screen-saver-wait-s",
        "Screen saver wait",
    ),
    (
        "global/screen-saver-mode/power-off-on",
        "Power off displays",
    ),
    (
        "global/screen-saver-mode/power-off-wait-s",
        "Power off wait",
    ),
    (
        "global/screen-saver-mode/hold-fullscreen",
        "Hold off during full-screen programs",
    ),
    (
        "global/screen-saver-mode/hold-controller",
        "Hold off while a game controller is in use",
    ),
    (
        "global/screen-saver-mode/controller-movement-pct",
        "Movement needed",
    ),
    ("global/screen-saver-mode/controller-hold-min", "Hold for"),
    ("global/screen-saver-mode/devices", "Saved Devices list"),
    ("global/screen-saver-mode/wake-pc", "Wake PC list"),
    ("global/vjoy/keep-alive", "Keep vJoy devices awake"),
    (
        "global/control/allow-other-programs",
        "Allow control from other programs",
    ),
    // Options › Logs (01 S248), by full key: the old `debug/trace/max-mb` keeps its own name.
    ("global/logs/max-mb", "Each log is up to (MB)"),
    ("global/logs/copies", "Older copies to keep of each log"),
    (
        "global/logs/trace-max-mb",
        "Trace file (trace.log) up to (MB)",
    ),
    ("global/logs/crash-dumps", "Crash dumps to keep"),
];

/// `LAYOUT`: the sidebar sections, their groups and the stored keys in each.
#[allow(
    clippy::type_complexity,
    reason = "the table as settings_layout.py has it"
)]
const LAYOUT: &[(&str, &[(&str, &[Row])])] = &[
    (
        "General",
        &[
            (
                "Startup and Tray",
                &[
                    ("global", "general", "check-for-updates"),
                    ("global", "general", "show-whats-new-after-update"),
                    ("global", "general", "minimize-to-tray"),
                    ("global", "general", "start-with-windows"),
                    ("global", "general", "hidhide-start"),
                ],
            ),
            (
                "Devices",
                &[
                    ("global", "general", "device-change-behavior"),
                    ("global", "general", "refresh-axis-on-activation"),
                    ("global", "general", "refresh-axis-on-mode-change"),
                ],
            ),
            ("vJoy", &[("global", "vjoy", "keep-alive")]),
            ("Control", &[("global", "control", "allow-other-programs")]),
            (
                "History",
                &[
                    ("global", "history", "keep-days"),
                    ("global", "history", "max-megabytes"),
                ],
            ),
        ],
    ),
    (
        "Interface",
        &[
            (
                "Display",
                &[
                    ("ui", "general", "dark-mode"),
                    ("ui", "general", "ui-scale"),
                    ("ui", "general", "disable-windows-scaling"),
                    ("ui", "general", "software-drawing"),
                    ("ui", "general", "gdi-text"),
                ],
            ),
            (
                "Inputs",
                &[
                    ("ui", "general", "display-mode"),
                    ("ui", "general", "input-highlighting"),
                ],
            ),
        ],
    ),
    (
        "Actions",
        &[
            ("Add Action Menu", &[("action", "general", "action-list")]),
            ("Macro", &[("action", "macro", "default-delay")]),
            (
                "Change Mode",
                &[("action", "change-mode", "resolution-mode")],
            ),
            ("Double Tap", &[("action", "double-tap", "duration")]),
            ("Smart Toggle", &[("action", "smart-toggle", "duration")]),
            ("Tempo", &[("action", "tempo", "duration")]),
            ("Axis Delta", &[("action", "axis-delta", "threshold")]),
            ("Play Sound", &[("action", "play-sound", "playback-mode")]),
            (
                "Text to Speech",
                &[("action", "text-to-speech", "voice-settings-pointer")],
            ),
        ],
    ),
    (
        "Voice Settings",
        &[("", &[("voice", "general", "voice-settings")])],
    ),
    (
        "Profiles",
        &[(
            "Auto-load",
            &[
                ("profile", "automation", "enable-auto-loading"),
                ("profile", "automation", "auto-loading"),
                ("profile", "automation", "no-profile-action"),
                ("profile", "automation", "default-profile"),
            ],
        )],
    ),
    (
        "Home",
        &[(
            "Cards",
            &[
                ("display", "status", "compact-view"),
                ("display", "status", "show-stubs"),
                ("display", "status", "reset-card-sizes"),
            ],
        )],
    ),
    (
        "Folders",
        &[
            ("", &[("global", "files", "data-folder")]),
            ("", &[("global", "files", "profiles-folder")]),
            ("", &[("global", "files", "modules-folder")]),
            ("", &[("global", "files", "scripts-folder")]),
            ("", &[("global", "files", "export-folder")]),
            ("", &[("global", "files", "history-folder")]),
            ("", &[("global", "files", "plugins-folder")]),
        ],
    ),
    // Every setting that affects log files, and only those (01 S248, picture 1b): the logs
    // folder, the Diagnostic logs level and Log When Not Responding keep their keys; the sizes,
    // copies and crash dumps kept are the `logs` group's.
    (
        "Logs",
        &[
            ("", &[("global", "files", "logs-folder")]),
            (
                "",
                &[
                    ("global", "general", "debug"),
                    ("global", "general", "log-when-not-responding"),
                ],
            ),
            ("", LOG_FILE_ROWS),
        ],
    ),
];

/// The Logs page's rows of sizes and copies (01 S248), in the picture's order.
const LOG_FILE_ROWS: &[Row] = &[
    ("global", "logs", "max-mb"),
    ("global", "logs", "copies"),
    ("global", "logs", "trace-max-mb"),
    ("global", "logs", "crash-dumps"),
];

/// `GROUP_NOTES`: a line under a group's card, by the group's first row (01 S248).
const GROUP_NOTES: &[(Row, &str)] = &[(
    ("global", "logs", "max-mb"),
    "When a log is full, the oldest copy is deleted.",
)];

/// `SHOWN_CHOICES`: choices shown in other words than they are stored.
const SHOWN_CHOICES: &[(Row, &[(&str, &str)])] = &[
    (
        ("global", "general", "device-change-behavior"),
        &[("Disable", "Stop")],
    ),
    (
        ("profile", "automation", "no-profile-action"),
        &[
            ("stop", "Stop the profile"),
            ("keep", "Keep running"),
            ("default", "Load the default profile"),
        ],
    ),
];

/// `ENABLED_WHEN`: a row usable only while another setting holds one text value.
const ENABLED_WHEN: &[(Row, (Row, &str))] = &[(
    ("profile", "automation", "default-profile"),
    (("profile", "automation", "no-profile-action"), "default"),
)];

/// `PICKER_KINDS`: file rows whose chooser remembers its own kind's folder.
const PICKER_KINDS: &[(Row, &str)] = &[(("profile", "automation", "default-profile"), "profile")];

/// `HIDDEN`: stored values that are not settings to show.
const HIDDEN: &[Row] = &[
    ("action", "general", "action-priorities"),
    ("voice", "general", "engine"),
    ("voice", "general", "voice"),
    ("voice", "general", "speed"),
    ("voice", "general", "volume"),
    ("voice", "general", "online-confirmed"),
    ("global", "general", "hidhide-on-start"),
    ("global", "files", "device-library-folder"),
    ("global", "screen-saver-mode", "enabled"),
    ("global", "screen-saver-mode", "screen-saver-on"),
    ("global", "screen-saver-mode", "screen-saver-wait-s"),
    ("global", "screen-saver-mode", "power-off-on"),
    ("global", "screen-saver-mode", "power-off-wait-s"),
    ("global", "screen-saver-mode", "hold-fullscreen"),
    ("global", "screen-saver-mode", "hold-controller"),
    ("global", "screen-saver-mode", "controller-movement-pct"),
    ("global", "screen-saver-mode", "controller-hold-min"),
    ("global", "screen-saver-mode", "devices-wait-s"),
    ("global", "screen-saver-mode", "devices"),
    ("global", "screen-saver-mode", "wake-pc"),
];

/// `OWN_WINDOW`: sections with a window of their own.
const OWN_WINDOW: &[&str] = &["device-mapping-editor"];

/// `HOME_OF`: the sidebar section an unplaced setting's stored section belongs to.
const HOME_OF: &[(&str, &str)] = &[
    ("global", "General"),
    ("ui", "Interface"),
    ("action", "Actions"),
    ("voice", "Voice Settings"),
    ("profile", "Profiles"),
    ("display", "Home"),
];

/// `GROUP_TITLES`.
const GROUP_TITLES: &[(&str, &str)] = &[
    ("colours", "colors"),
    ("recovery", "recovery copies"),
    ("right-click", "right-click menu"),
];

/// `GROUP_ORDER`: others follow by name, at 50.
const GROUP_ORDER: &[(&str, i32)] = &[
    ("general", 0),
    ("files", 1),
    ("input-names", 2),
    ("labels", 10),
    ("editing", 11),
    ("right-click", 12),
    ("recovery", 13),
    ("view", 14),
    ("export", 15),
    ("colours", 16),
    ("library", 17),
];

fn same(row: Row, key: &Key) -> bool {
    row.0 == key.0 && row.1 == key.1 && row.2 == key.2
}

fn owned(row: Row) -> Key {
    (row.0.to_owned(), row.1.to_owned(), row.2.to_owned())
}

/// `key in HIDDEN`.
pub fn is_hidden(key: &Key) -> bool {
    HIDDEN.iter().any(|row| same(*row, key))
}

/// The line under a group's card, by its rows (01 S248), else "".
pub fn group_note(keys: &[Key]) -> &'static str {
    keys.first()
        .and_then(|first| GROUP_NOTES.iter().find(|(row, _)| same(*row, first)))
        .map_or("", |(_, note)| *note)
}

/// `GROUP_ORDER.get(name, 50)`.
pub fn group_order(name: &str) -> i32 {
    GROUP_ORDER
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(50, |(_, order)| *order)
}

/// `GROUP_TITLES.get(name, name)`: a group's heading when its stored key is spelled differently.
pub fn group_heading(name: &str) -> String {
    GROUP_TITLES
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(name, |(_, title)| title)
        .to_owned()
}

/// `group_title(name)`: a group's heading as Options shows it ("colours" -> "Colors"):
/// `str(GROUP_TITLES.get(name, name)).capitalize()`.
pub fn group_title(name: &str) -> String {
    capitalize(&group_heading(name))
}

/// `ENABLED_WHEN.get(key)`: the setting the row waits for and the text it must hold.
pub fn enabled_when(key: &Key) -> Option<(Key, &'static str)> {
    ENABLED_WHEN
        .iter()
        .find(|(row, _)| same(*row, key))
        .map(|(_, (other, wanted))| (owned(*other), *wanted))
}

/// `PICKER_KINDS.get(key)`.
pub fn picker_kind(key: &Key) -> Option<&'static str> {
    PICKER_KINDS
        .iter()
        .find(|(row, _)| same(*row, key))
        .map(|(_, kind)| *kind)
}

/// `shown_choice` for a text: the choice in the words Options shows.
pub fn shown_choice(key: &Key, stored: &str) -> String {
    SHOWN_CHOICES
        .iter()
        .find(|(row, _)| same(*row, key))
        .and_then(|(_, choices)| choices.iter().find(|(s, _)| *s == stored))
        .map_or(stored, |(_, shown)| shown)
        .to_owned()
}

/// Whether the key has shown words (`key in SHOWN_CHOICES`).
pub fn has_shown_choices(key: &Key) -> bool {
    SHOWN_CHOICES.iter().any(|(row, _)| same(*row, key))
}

/// `stored_choice` for a text: the stored value of a choice shown in other words.
pub fn stored_choice(key: &Key, shown: &str) -> String {
    SHOWN_CHOICES
        .iter()
        .find(|(row, _)| same(*row, key))
        .and_then(|(_, choices)| choices.iter().find(|(_, text)| *text == shown))
        .map_or(shown, |(stored, _)| stored)
        .to_owned()
}

/// Capitalizes the first letter and lowercases the rest.
fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => {
            gremlin_core::pytext::upper(first.encode_utf8(&mut [0; 4]))
                + &gremlin_core::pytext::lower(chars.as_str())
        }
        None => String::new(),
    }
}

/// `re.sub(r"^[0-9]+-", "", name)`.
fn without_number_prefix(name: &str) -> &str {
    let digits = name.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 && name.as_bytes().get(digits) == Some(&b'-') {
        &name[digits + 1..]
    } else {
        name
    }
}

/// `re.sub(r"[_-]+", " ", text)`.
fn spaced(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_run = false;
    for c in text.chars() {
        if c == '_' || c == '-' {
            if !in_run {
                out.push(' ');
            }
            in_run = true;
        } else {
            out.push(c);
            in_run = false;
        }
    }
    out
}

/// The name on a row of the Options page (01 S45): the real name where `KEY_TITLES` has one
/// ("Keep vJoy devices awake"), else `entry_title(name, "")`. A repeated name gets no group
/// prefix here: the group heading above the row says it.
pub fn row_name(key: &Key) -> String {
    let full = format!("{}/{}/{}", key.0, key.1, key.2);
    match KEY_TITLES.iter().find(|(k, _)| *k == full) {
        Some((_, title)) => (*title).to_owned(),
        None => entry_title(&key.2, ""),
    }
}

/// `entry_title(name, key)`: an option's name as Options shows it; `key` ("section/group/name",
/// for History) puts a repeated name's group first ("Tempo duration").
pub fn entry_title(name: &str, key: &str) -> String {
    if let Some((_, title)) = KEY_TITLES.iter().find(|(k, _)| *k == key) {
        return (*title).to_owned();
    }
    let shown = without_number_prefix(name);
    let mut title = ENTRY_TITLES
        .iter()
        .find(|(n, _)| *n == shown)
        .map_or_else(|| capitalize(&spaced(shown)), |(_, t)| (*t).to_owned());
    let group = if key.is_empty() {
        String::new()
    } else {
        repeated_name_group(key)
    };
    if !group.is_empty() {
        // "Duration" -> "Tempo duration"; "UI scale" keeps its capitals.
        let mut chars = title.chars();
        let two_capitals = chars.next().is_some_and(char::is_uppercase)
            && chars.next().is_some_and(char::is_uppercase);
        if !two_capitals {
            title = match title.chars().next() {
                Some(first) => {
                    gremlin_core::pytext::lower(first.encode_utf8(&mut [0; 4]))
                        + &title[first.len_utf8()..]
                }
                None => title,
            };
        }
        title = format!("{group} {title}");
    }
    title
}

/// The Options group title of a setting whose name repeats in `LAYOUT` (Double Tap, Smart
/// Toggle and Tempo each have a "duration"), else "".
fn repeated_name_group(key: &str) -> String {
    let parts: Vec<&str> = key.splitn(3, '/').collect();
    let [section, group, name] = parts.as_slice() else {
        return String::new();
    };
    let count = LAYOUT
        .iter()
        .flat_map(|(_, groups)| groups.iter())
        .flat_map(|(_, keys)| keys.iter())
        .filter(|k| k.2 == *name)
        .count();
    if count < 2 {
        return String::new();
    }
    for (_, groups) in LAYOUT {
        for (title, keys) in *groups {
            if keys
                .iter()
                .any(|k| k.0 == *section && k.1 == *group && k.2 == *name)
            {
                return (*title).to_owned();
            }
        }
    }
    String::new()
}

/// What JavaScript's `String.trim()` removes.
const JS_SPACE: &[char] = &[
    ' ', '\t', '\n', '\u{b}', '\u{c}', '\r', '\u{a0}', '\u{1680}', '\u{2000}', '\u{2001}',
    '\u{2002}', '\u{2003}', '\u{2004}', '\u{2005}', '\u{2006}', '\u{2007}', '\u{2008}', '\u{2009}',
    '\u{200a}', '\u{2028}', '\u{2029}', '\u{202f}', '\u{205f}', '\u{3000}', '\u{feff}',
];

/// `js_trim`.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(JS_SPACE)
}

/// `main_layout()`: `LAYOUT` plus the registered settings it does not place (under "Other"),
/// minus settings that are not registered. `available` is every setting that can show, hidden
/// ones already out.
pub fn main_layout(available: &std::collections::BTreeSet<Key>) -> Vec<Section> {
    let placed: std::collections::BTreeSet<Key> = LAYOUT
        .iter()
        .flat_map(|(_, groups)| groups.iter())
        .flat_map(|(_, keys)| keys.iter())
        .map(|row| owned(*row))
        .collect();
    let mut out = Vec::new();
    for (title, groups) in LAYOUT {
        let mut shown: Vec<DisplayGroup> = groups
            .iter()
            .map(|(heading, keys)| DisplayGroup {
                title: (*heading).to_owned(),
                keys: keys
                    .iter()
                    .map(|row| owned(*row))
                    .filter(|k| available.contains(k))
                    .collect(),
            })
            .collect();
        let extra: Vec<Key> = available
            .iter()
            .filter(|k| {
                !placed.contains(*k)
                    && !OWN_WINDOW.contains(&k.0.as_str())
                    && HOME_OF
                        .iter()
                        .find(|(s, _)| *s == k.0)
                        .map_or("General", |(_, home)| home)
                        == *title
            })
            .cloned()
            .collect();
        if !extra.is_empty() {
            shown.push(DisplayGroup {
                title: "Other".to_owned(),
                keys: extra,
            });
        }
        shown.retain(|g| !g.keys.is_empty());
        if !shown.is_empty() {
            out.push(Section {
                title: (*title).to_owned(),
                groups: Some(shown),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::entry_title;
    use crate::options_window::OLD_TITLES;

    /// `OLD_TITLES` names the label the row shows now; renaming the row again without the table
    /// would leave the old words finding nothing.
    #[test]
    fn the_old_title_of_refresh_axes_points_at_the_title_shown_now() {
        let now = entry_title("refresh-axis-on-activation", "");
        assert_eq!(now, "Refresh axes when the profile starts");
        assert!(OLD_TITLES
            .iter()
            .any(|(old, new)| *old == "Refresh axes when Run starts" && *new == now));
    }
}
