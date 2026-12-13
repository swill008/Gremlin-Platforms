// SPDX-License-Identifier: GPL-3.0-only

//! The rules behind the Options window's list models (01 Options): the sections, groups and
//! settings it lists, its search, the Add Action menu's order, the profile auto-loading
//! rows, the text-to-speech voice choice and the running-process list. Moved from
//! `ConfigSectionModel`, `ConfigGroupModel`, `ConfigEntryModel`, `ActionSequenceOrdering`,
//! `ProfileAutoLoadingModel`, `TTSVoiceSelectionModel` (`gremlin/ui/option.py`) and
//! `ProcessListModel` (`gremlin/ui/util.py`). The settings themselves live in Python's
//! `Configuration` (the program's live configuration) and the option registry
//! (`MetaConfigOption`), the voices in `TTSManager` and the processes in `process_monitor`,
//! so reading and writing them comes through an [`OptionsBackend`] that Python installs once
//! (`set_options_window_backend` in `python.rs`). No Qt.

use std::sync::{Arc, Mutex};

/// A setting's key: (section, group, name).
pub type Key = (String, String, String);

/// The first Qt user role (`Qt::UserRole`).
pub const USER_ROLE: i32 = 256;

/// One display group of a section: its heading and the settings it lists, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DisplayGroup {
    /// The group's heading.
    pub title: String,
    /// The settings shown, in order.
    pub keys: Vec<Key>,
}

/// One section the Options window lists (Python `main_layout()`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Section {
    /// The section's name.
    pub title: String,
    /// Its display groups; `None` lists the stored groups of the section.
    pub groups: Option<Vec<DisplayGroup>>,
}

/// One group of an Options page (Python `_combined_groups`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupRow {
    /// The group's heading.
    pub heading: String,
    /// The settings to list; `None` lists every setting stored in the group.
    pub keys: Option<Vec<Key>>,
    /// The stored group name.
    pub stored: String,
}

/// A value that crosses between Python and the models (a setting, its text, its properties).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Value {
    /// Python `None`.
    #[default]
    None,
    /// A switch.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A decimal number.
    Float(f64),
    /// Text.
    Text(String),
    /// A list.
    List(Vec<Value>),
    /// A mapping, in the order Python gave it.
    Map(Vec<(String, Value)>),
}

impl Value {
    /// The text a search sees: `None` is empty (Python `value or ""`), text as it is.
    pub fn display(&self) -> String {
        match self {
            Value::None => String::new(),
            Value::Bool(b) => if *b { "True" } else { "False" }.to_string(),
            Value::Int(n) => n.to_string(),
            Value::Float(f) => f.to_string(),
            Value::Text(t) => t.clone(),
            Value::List(_) | Value::Map(_) => String::new(),
        }
    }
}

/// The roles of a `ConfigEntryModel` (`UserRole + 1`..).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryRole {
    /// The kind of setting.
    DataType,
    /// Its value.
    Value,
    /// Its description.
    Description,
    /// Its properties.
    Properties,
    /// Its shown name.
    Name,
    /// False while it has no effect.
    Enabled,
}

impl EntryRole {
    /// Every role, in role order, with the name QML sees.
    pub const ALL: [(EntryRole, &'static str); 6] = [
        (EntryRole::DataType, "data_type"),
        (EntryRole::Value, "value"),
        (EntryRole::Description, "description"),
        (EntryRole::Properties, "properties"),
        (EntryRole::Name, "name"),
        (EntryRole::Enabled, "enabled"),
    ];

    /// The Qt role id.
    pub fn id(self) -> i32 {
        USER_ROLE
            + match self {
                EntryRole::DataType => 1,
                EntryRole::Value => 2,
                EntryRole::Description => 3,
                EntryRole::Properties => 4,
                EntryRole::Name => 5,
                EntryRole::Enabled => 6,
            }
    }

    /// The role for a Qt role id.
    pub fn from_id(id: i32) -> Option<EntryRole> {
        EntryRole::ALL
            .iter()
            .map(|(r, _)| *r)
            .find(|r| r.id() == id)
    }

    /// The role's name (what the Python data function is asked for).
    pub fn name(self) -> &'static str {
        EntryRole::ALL
            .iter()
            .find(|(r, _)| *r == self)
            .map_or("", |(_, n)| n)
    }
}

/// What the models need from the Python side.
pub trait OptionsBackend: Send + Sync {
    /// The sections the window lists (`main_layout()`).
    fn sections(&self) -> Vec<Section>;
    /// The groups of a page: the display groups given, or the stored groups of the section.
    fn group_rows(&self, section: &str, groups: Option<&[DisplayGroup]>) -> Vec<GroupRow>;
    /// The settings of a group, hidden ones left out; `keys` given are used as they are.
    fn entry_keys(&self, section: &str, group: &str, keys: Option<&[Key]>) -> Vec<Key>;
    /// One role of one setting (`None` when Python raises).
    fn entry_value(&self, key: &Key, role: EntryRole) -> Value;
    /// A setting's description for the search ("" when it has none).
    fn entry_description(&self, key: &Key) -> String;
    /// The setting's title with its group's name where a name repeats
    /// (`entry_title(name, "section/group/name")`).
    fn full_title(&self, key: &Key) -> String;
    /// Search text as the search compares it: trimmed as JavaScript trims, lower case.
    fn search_text(&self, text: &str) -> String;
    /// Changes a setting; `None` when Python refused (not a stored setting).
    fn set_entry(&self, key: &Key, value: Value) -> Option<bool>;
    /// `settings_layout.change_setting` as the control API calls it: the owner's error is
    /// returned, not logged and swallowed as `set_entry` does. `Ok(false)`: not changed
    /// (a live writer refused).
    fn change_entry(
        &self,
        key: &Key,
        value: Value,
    ) -> Result<bool, gremlin_core::error::GremlinError>;
    /// `key` has a rule (`ENABLED_WHEN`) that names `changed` as the setting it depends on.
    fn depends_on(&self, key: &Key, changed: &Key) -> bool;
    /// The Add Action menu's actions in order, with whether each is offered.
    fn action_priorities(&self) -> Vec<(String, bool)>;
    /// Saves the Add Action menu's order and choice.
    fn set_action_priorities(&self, rows: &[(String, bool)]);
    /// The profile auto-loading rows: (profile, executable, enabled).
    fn auto_loading(&self) -> Vec<(String, String, bool)>;
    /// Saves the profile auto-loading rows.
    fn set_auto_loading(&self, rows: &[AutoLoad]);
    /// Starts the voice engine and lists the installed voices' names.
    fn voices(&self) -> Vec<String>;
    /// The saved voice's name ("" for the system's default).
    fn saved_voice(&self) -> String;
    /// Saves the voice ("" for the default) and tells the speech engine.
    fn set_voice(&self, name: &str);
    /// The names of the running processes (any order).
    fn processes(&self) -> Vec<String>;
}

/// One profile auto-loading row: (profile, executable, enabled).
pub type AutoLoad = (String, String, bool);

static BACKEND: Mutex<Option<Arc<dyn OptionsBackend>>> = Mutex::new(None);

/// Installs the Python side (at start-up); replaces an earlier one.
pub fn set_backend(backend: Arc<dyn OptionsBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, `None` before Python installs one.
pub fn backend() -> Option<Arc<dyn OptionsBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

// ---- search and lookup (ConfigSectionModel, ConfigGroupModel.matches) --------------------

/// Some setting of the page has the search text in its heading, name or description
/// (`needle` trimmed and lower case). As `ConfigGroup.qml`, "Other" only gathers, so its
/// heading never counts.
pub fn group_matches(
    b: &dyn OptionsBackend,
    section: &str,
    rows: &[GroupRow],
    needle: &str,
) -> bool {
    for row in rows {
        let heading = if row.heading == "Other" {
            ""
        } else {
            row.heading.as_str()
        };
        for key in b.entry_keys(section, &row.stored, row.keys.as_deref()) {
            let name = b.entry_value(&key, EntryRole::Name).display();
            let text = b.entry_description(&key);
            if format!("{heading} {name} {text}")
                .to_lowercase()
                .contains(needle)
            {
                return true;
            }
        }
    }
    false
}

/// The rows of the sections with a setting the search text finds, in order.
pub fn matching_sections(b: &dyn OptionsBackend, sections: &[Section], text: &str) -> Vec<i32> {
    let needle = b.search_text(text);
    if needle.is_empty() {
        return Vec::new();
    }
    sections
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let rows = b.group_rows("", s.groups.as_deref());
            group_matches(b, "", &rows, &needle)
        })
        .map(|(row, _)| row as i32)
        .collect()
}

/// One setting of the pages: (section row, group heading, on-screen label, History-style
/// label), in page order.
pub type SettingRow = (usize, String, String, String);

/// Every setting that has an on-screen label.
pub fn settings(b: &dyn OptionsBackend, sections: &[Section]) -> Vec<SettingRow> {
    let mut out = Vec::new();
    for (row, section) in sections.iter().enumerate() {
        for group in b.group_rows("", section.groups.as_deref()) {
            for key in b.entry_keys("", &group.stored, group.keys.as_deref()) {
                let label = b.entry_value(&key, EntryRole::Name).display();
                if !label.is_empty() {
                    out.push((row, group.heading.clone(), label, b.full_title(&key)));
                }
            }
        }
    }
    out
}

/// Every setting's on-screen label, once each, in page order.
pub fn setting_labels(b: &dyn OptionsBackend, sections: &[Section]) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for (_row, _group, label, _full) in settings(b, sections) {
        if !labels.contains(&label) {
            labels.push(label);
        }
    }
    labels
}

/// `[section row, group heading, on-screen label]` of the setting with this label (any case;
/// a repeated label such as "Duration" also by its group's name, "Tempo duration"), else
/// nothing.
pub fn find_setting(
    b: &dyn OptionsBackend,
    sections: &[Section],
    label: &str,
) -> Option<(usize, String, String)> {
    let needle = b.search_text(label);
    if needle.is_empty() {
        return None;
    }
    let all = settings(b, sections);
    for (row, group, shown, _full) in &all {
        if shown.to_lowercase() == needle {
            return Some((*row, group.clone(), shown.clone()));
        }
    }
    for (row, group, shown, full) in &all {
        if full.to_lowercase() == needle {
            return Some((*row, group.clone(), shown.clone()));
        }
    }
    None
}

// ---- the Add Action menu's order (ActionSequenceOrdering) --------------------------------

/// The new order after moving the row `source` to sit just before `target` (as shown before
/// the move); `None` when nothing changes or a row is out of range.
pub fn moved(rows: &[(String, bool)], source: i32, target: i32) -> Option<Vec<(String, bool)>> {
    let mut target = target;
    if source < target {
        // The rows below the source shift up once it is taken out.
        target -= 1;
    }
    if source == target {
        return None;
    }
    let source = usize::try_from(source).ok().filter(|s| *s < rows.len())?;
    let mut out = rows.to_vec();
    let item = out.remove(source);
    // Python list.insert: a negative index counts from the end, a large one appends.
    let at = if target < 0 {
        usize::try_from(out.len() as i64 + i64::from(target)).unwrap_or(0)
    } else {
        usize::try_from(target).unwrap_or(0).min(out.len())
    };
    out.insert(at, item);
    Some(out)
}

/// The new order after reordering one kind of action among its own rows: `source` goes just
/// before the row `before` (-1: after the last); every other row keeps its place. `None`
/// when nothing changes.
pub fn moved_among(
    all: &[(String, bool)],
    rows: &[i32],
    source: i32,
    before: i32,
) -> Option<Vec<(String, bool)>> {
    if !rows.contains(&source) || source == before {
        return None;
    }
    let mut order: Vec<i32> = rows.iter().copied().filter(|r| *r != source).collect();
    let at = order
        .iter()
        .position(|r| *r == before)
        .unwrap_or(order.len());
    order.insert(at, source);
    if order == rows {
        return None;
    }
    let mut out = all.to_vec();
    for (slot, from) in rows.iter().zip(order.iter()) {
        let (slot, from) = (usize::try_from(*slot).ok()?, usize::try_from(*from).ok()?);
        *out.get_mut(slot)? = all.get(from)?.clone();
    }
    Some(out)
}

/// The order and choice a new install starts with: Map to vJoy, Macro and Response Curve
/// first, the rest by name, every one offered.
pub fn default_order(rows: &[(String, bool)]) -> Vec<(String, bool)> {
    const FIRST: [&str; 3] = ["Map to vJoy", "Macro", "Response Curve"];
    let names: Vec<&str> = rows.iter().map(|(n, _)| n.as_str()).collect();
    let mut rest: Vec<&str> = names
        .iter()
        .copied()
        .filter(|n| !FIRST.contains(n))
        .collect();
    rest.sort_unstable();
    FIRST
        .iter()
        .copied()
        .filter(|n| names.contains(n))
        .chain(rest)
        .map(|n| (n.to_string(), true))
        .collect()
}

// ---- the text-to-speech voice row (TTSVoiceSelectionModel) -------------------------------

/// Row 0 of the voice list: the system's default voice.
pub const DEFAULT_VOICE: &str = "(default)";

/// The row of the saved voice: its place in the list of installed voices (row 0 is the
/// default one), or 0 when none is saved or the saved one is no longer installed.
pub fn voice_row(voices: &[String], saved: &str) -> usize {
    if saved.is_empty() {
        return 0;
    }
    voices
        .iter()
        .skip(1)
        .position(|v| v == saved)
        .map_or(0, |p| p + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(rows: &[(&str, bool)]) -> Vec<(String, bool)> {
        rows.iter().map(|(n, v)| (n.to_string(), *v)).collect()
    }

    fn names(rows: &[(String, bool)]) -> Vec<&str> {
        rows.iter().map(|(n, _)| n.as_str()).collect()
    }

    #[test]
    fn move_puts_the_row_before_the_target() {
        let rows = pairs(&[("a", true), ("b", true), ("c", true), ("d", true)]);
        // Down: to just before row 3 (as shown before the move).
        assert_eq!(names(&moved(&rows, 0, 3).unwrap()), ["b", "c", "a", "d"]);
        // Up: to just before row 1.
        assert_eq!(names(&moved(&rows, 3, 1).unwrap()), ["a", "d", "b", "c"]);
        // To the end (target one past the last row).
        assert_eq!(names(&moved(&rows, 0, 4).unwrap()), ["b", "c", "d", "a"]);
    }

    #[test]
    fn move_to_its_own_place_changes_nothing() {
        let rows = pairs(&[("a", true), ("b", true), ("c", true)]);
        assert!(moved(&rows, 1, 1).is_none());
        assert!(moved(&rows, 1, 2).is_none());
        // Out of range: nothing is written (Python raised IndexError).
        assert!(moved(&rows, 7, 0).is_none());
        assert!(moved(&rows, -1, 0).is_none());
    }

    #[test]
    fn move_among_keeps_other_kinds_in_place() {
        let rows = pairs(&[
            ("a", true),
            ("b", true),
            ("c", true),
            ("d", true),
            ("e", true),
        ]);
        // The kind owns rows 0, 2 and 4; row 4 goes before row 0.
        let out = moved_among(&rows, &[0, 2, 4], 4, 0).unwrap();
        assert_eq!(names(&out), ["e", "b", "a", "d", "c"]);
        // -1: after the last of its kind.
        let out = moved_among(&rows, &[0, 2, 4], 0, -1).unwrap();
        assert_eq!(names(&out), ["c", "b", "e", "d", "a"]);
    }

    #[test]
    fn move_among_ignores_what_changes_nothing() {
        let rows = pairs(&[("a", true), ("b", true), ("c", true)]);
        assert!(
            moved_among(&rows, &[0, 2], 1, 0).is_none(),
            "not of the kind"
        );
        assert!(moved_among(&rows, &[0, 2], 2, 2).is_none(), "onto itself");
        assert!(
            moved_among(&rows, &[0, 2], 0, 2).is_none(),
            "already before it"
        );
        assert!(moved_among(&rows, &[0, 2], 2, -1).is_none(), "already last");
    }

    #[test]
    fn defaults_put_three_first_and_offer_every_action() {
        let rows = pairs(&[
            ("Zeta", false),
            ("Macro", false),
            ("Alpha", true),
            ("Response Curve", true),
            ("Map to vJoy", false),
        ]);
        let out = default_order(&rows);
        assert_eq!(
            names(&out),
            ["Map to vJoy", "Macro", "Response Curve", "Alpha", "Zeta"]
        );
        assert!(out.iter().all(|(_, shown)| *shown));
        // A first-three name that is not installed is not invented.
        let out = default_order(&pairs(&[("Beta", true), ("Macro", true)]));
        assert_eq!(names(&out), ["Macro", "Beta"]);
    }

    #[test]
    fn voice_row_finds_the_saved_voice_after_the_default_row() {
        let voices: Vec<String> = [DEFAULT_VOICE, "Anna", "Bob"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(voice_row(&voices, "Bob"), 2);
        assert_eq!(voice_row(&voices, "Anna"), 1);
        assert_eq!(voice_row(&voices, ""), 0);
        assert_eq!(voice_row(&voices, "Gone"), 0);
        // The default row's own name is never a saved voice.
        assert_eq!(voice_row(&voices, DEFAULT_VOICE), 0);
    }

    #[test]
    fn entry_roles_have_the_python_ids_and_names() {
        let ids: Vec<i32> = EntryRole::ALL.iter().map(|(r, _)| r.id()).collect();
        assert_eq!(ids, [257, 258, 259, 260, 261, 262]);
        assert_eq!(EntryRole::from_id(261), Some(EntryRole::Name));
        assert_eq!(EntryRole::from_id(7), None);
        assert_eq!(EntryRole::Name.name(), "name");
        assert_eq!(EntryRole::DataType.name(), "data_type");
    }

    /// A backend over a fixed layout: two sections, one stored setting each.
    struct Fake;

    fn key(s: &str, g: &str, n: &str) -> Key {
        (s.into(), g.into(), n.into())
    }

    impl OptionsBackend for Fake {
        fn sections(&self) -> Vec<Section> {
            vec![
                Section {
                    title: "General".into(),
                    groups: Some(vec![DisplayGroup {
                        title: "Window".into(),
                        keys: vec![key("ui", "general", "ui-scale")],
                    }]),
                },
                Section {
                    title: "Actions".into(),
                    groups: Some(vec![
                        DisplayGroup {
                            title: "Other".into(),
                            keys: vec![key("action", "tempo", "duration")],
                        },
                        DisplayGroup {
                            title: "Tempo".into(),
                            keys: vec![key("action", "tempo", "02-slow-down")],
                        },
                    ]),
                },
            ]
        }
        fn group_rows(&self, _section: &str, groups: Option<&[DisplayGroup]>) -> Vec<GroupRow> {
            groups
                .unwrap_or_default()
                .iter()
                .map(|g| GroupRow {
                    heading: g.title.clone(),
                    keys: Some(g.keys.clone()),
                    stored: g.title.clone(),
                })
                .collect()
        }
        fn entry_keys(&self, _s: &str, _g: &str, keys: Option<&[Key]>) -> Vec<Key> {
            keys.map(<[Key]>::to_vec).unwrap_or_default()
        }
        fn entry_value(&self, key: &Key, role: EntryRole) -> Value {
            match (role, key.2.as_str()) {
                (EntryRole::Name, "ui-scale") => Value::Text("UI scale".into()),
                (EntryRole::Name, "duration") => Value::Text("Duration".into()),
                (EntryRole::Name, "02-slow-down") => Value::Text("Slow down".into()),
                _ => Value::None,
            }
        }
        fn entry_description(&self, key: &Key) -> String {
            match key.2.as_str() {
                "ui-scale" => "Scale the program UI".into(),
                _ => String::new(),
            }
        }
        fn full_title(&self, key: &Key) -> String {
            match key.2.as_str() {
                "duration" => "Tempo duration".into(),
                _ => self.entry_value(key, EntryRole::Name).display(),
            }
        }
        fn search_text(&self, text: &str) -> String {
            text.trim().to_lowercase()
        }
        fn set_entry(&self, _key: &Key, _value: Value) -> Option<bool> {
            Some(true)
        }
        fn change_entry(
            &self,
            _key: &Key,
            _value: Value,
        ) -> Result<bool, gremlin_core::error::GremlinError> {
            Ok(true)
        }
        fn depends_on(&self, _key: &Key, _changed: &Key) -> bool {
            false
        }
        fn action_priorities(&self) -> Vec<(String, bool)> {
            Vec::new()
        }
        fn set_action_priorities(&self, _rows: &[(String, bool)]) {}
        fn auto_loading(&self) -> Vec<AutoLoad> {
            Vec::new()
        }
        fn set_auto_loading(&self, _rows: &[AutoLoad]) {}
        fn voices(&self) -> Vec<String> {
            Vec::new()
        }
        fn saved_voice(&self) -> String {
            String::new()
        }
        fn set_voice(&self, _name: &str) {}
        fn processes(&self) -> Vec<String> {
            Vec::new()
        }
    }

    #[test]
    fn search_finds_sections_by_name_and_description() {
        let sections = Fake.sections();
        assert_eq!(matching_sections(&Fake, &sections, " Scale "), [0]);
        assert_eq!(matching_sections(&Fake, &sections, "slow"), [1]);
        assert_eq!(matching_sections(&Fake, &sections, "duration"), [1]);
        assert!(matching_sections(&Fake, &sections, "   ").is_empty());
        assert!(matching_sections(&Fake, &sections, "nothing like it").is_empty());
    }

    #[test]
    fn the_other_group_heading_is_never_searched() {
        let sections = Fake.sections();
        assert!(matching_sections(&Fake, &sections, "other").is_empty());
        // A real heading is searched.
        assert_eq!(matching_sections(&Fake, &sections, "tempo"), [1]);
    }

    #[test]
    fn labels_are_listed_once_in_page_order() {
        let sections = Fake.sections();
        assert_eq!(
            setting_labels(&Fake, &sections),
            ["UI scale", "Duration", "Slow down"]
        );
    }

    #[test]
    fn find_setting_matches_the_label_then_the_full_title() {
        let sections = Fake.sections();
        assert_eq!(
            find_setting(&Fake, &sections, " ui SCALE "),
            Some((0, "Window".into(), "UI scale".into()))
        );
        assert_eq!(
            find_setting(&Fake, &sections, "tempo duration"),
            Some((1, "Other".into(), "Duration".into()))
        );
        assert_eq!(find_setting(&Fake, &sections, ""), None);
        assert_eq!(find_setting(&Fake, &sections, "no such setting"), None);
    }
}
