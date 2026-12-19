// SPDX-License-Identifier: GPL-3.0-only

//! What a profile piece points at (Python `gremlin/references.py`): the target shapes,
//! what a piece declares (`Reference`), the naming of devices and inputs, and the path
//! key of a profile file. The shapes live here only; [`crate::usages`] walks a profile
//! and asks each action what it uses (`usages/actions.rs`), so Search and Health read
//! the same rows.
//!
//! Python's `Reference` targets are tuples; [`Target`] is the same thing as an enum, and
//! [`Target::to_value`] writes it as the tuple (a JSON array) for the golden files.

use serde_json::{json, Map, Value};
use std::fmt;

use crate::event::{InputType, UUID_KEYBOARD, UUID_LOGICAL_DEVICE, UUID_VIRTUAL};
use crate::health::Facts;
use crate::modules::{guid_key, UUID_OSC};
use crate::profile_xml::Profile;

/// The roles a piece can declare (`ROLES`; the walker adds runs-in-mode, inherited and
/// uses-action itself).
pub const ROLES: [&str; 6] = [
    "sends-output",
    "reads-input",
    "checks-output",
    "checks-input",
    "switches-mode",
    "loads-profile",
];

/// An input type as its number (`type_int`: Python `InputType.value`).
pub fn type_number(input_type: InputType) -> i64 {
    match input_type {
        InputType::Keyboard => 1,
        InputType::JoystickAxis => 2,
        InputType::JoystickButton => 3,
        InputType::JoystickHat => 4,
        InputType::Mouse => 5,
        InputType::VirtualButton => 6,
        InputType::Invalid => 7,
    }
}

/// An input type's profile name from its number (the inverse of [`type_number`]).
pub fn type_name(number: i64) -> String {
    match number {
        1 => "key",
        2 => "axis",
        3 => "button",
        4 => "hat",
        5 => "mouse",
        6 => "virtual-button",
        _ => "invalid",
    }
    .to_owned()
}

/// A control id comparable whatever its form (`id_key`): a number, a key as
/// (scan code, extended), a number too wide for 64 bits (an axis saved as a UUID), or
/// text.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IdKey {
    Num(i64),
    Key(i64, bool),
    Wide(u128),
    Text(String),
}

impl IdKey {
    /// `id_key` of a number written as text; anything else stays text.
    pub fn from_text(text: &str) -> Self {
        // Python `int(value)`: any size; one beyond i64 is a `Wide` number.
        if let Some(number) = crate::pyfloat::PyInt::parse(text) {
            if let Some(n) = number.as_i64() {
                return Self::Num(n);
            }
            if let Ok(n) = number.text().parse::<u128>() {
                return Self::Wide(n);
            }
        }
        Self::Text(text.to_owned())
    }

    /// The Python value as JSON: a number, `[scan, extended]`, or text.
    pub fn to_value(&self) -> Value {
        match self {
            Self::Num(n) => json!(n),
            Self::Key(scan, ext) => json!([scan, ext]),
            Self::Wide(n) => json!(n.to_string()),
            Self::Text(t) => json!(t),
        }
    }

    /// Python's order of ids (`_id_order`): numbers, then keys, then text.
    pub fn order(&self) -> (u8, i128, i128, String) {
        match self {
            Self::Num(n) => (0, i128::from(*n), 0, String::new()),
            Self::Wide(n) => (0, i128::try_from(*n).unwrap_or(i128::MAX), 0, String::new()),
            Self::Key(scan, ext) => (1, i128::from(*scan), i128::from(*ext), String::new()),
            Self::Text(t) => (2, 0, 0, t.clone()),
        }
    }
}

impl fmt::Display for IdKey {
    /// Python's `str()` of the id.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Num(n) => write!(f, "{n}"),
            Self::Wide(n) => write!(f, "{n}"),
            Self::Key(scan, ext) => write!(f, "({scan}, {})", if *ext { "True" } else { "False" }),
            Self::Text(t) => f.write_str(t),
        }
    }
}

/// What a reference points at (the target shapes of `references.py`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// ("vjoy", device id, input type number, control number).
    Vjoy(i64, i64, i64),
    /// ("xbox", pad number, control value as text).
    Xbox(i64, String),
    /// ("input", device guid key, input type number, control id key).
    Input(String, i64, IdKey),
    /// ("mode", name).
    Mode(String),
    /// ("action", tag).
    Action(String),
    /// ("osc-out", OSC target id, address).
    OscOut(String, String),
    /// ("mouse", a `MouseButton` member's name or "Motion").
    Mouse(String),
    /// ("profile", path key).
    Profile(String),
}

impl Target {
    /// The Python tuple as a JSON array.
    pub fn to_value(&self) -> Value {
        match self {
            Self::Vjoy(d, t, c) => json!(["vjoy", d, t, c]),
            Self::Xbox(p, c) => json!(["xbox", p, c]),
            Self::Input(g, t, i) => json!(["input", g, t, i.to_value()]),
            Self::Mode(n) => json!(["mode", n]),
            Self::Action(t) => json!(["action", t]),
            Self::OscOut(t, a) => json!(["osc-out", t, a]),
            Self::Mouse(c) => json!(["mouse", c]),
            Self::Profile(p) => json!(["profile", p]),
        }
    }
}

/// `references.vjoy`.
pub fn vjoy(device: i64, input_type: InputType, control: i64) -> Target {
    Target::Vjoy(device, type_number(input_type), control)
}

/// `references.xbox`: the control value as text.
pub fn xbox(pad: i64, control: &str) -> Target {
    Target::Xbox(pad, control.to_owned())
}

/// `references.input_ref`.
pub fn input_ref(guid: &str, input_type: InputType, id: IdKey) -> Target {
    Target::Input(guid_key(guid), type_number(input_type), id)
}

/// `references.keyboard`: a key as an input.
pub fn keyboard(scan_code: i64, extended: bool) -> Target {
    input_ref(
        UUID_KEYBOARD,
        InputType::Keyboard,
        IdKey::Key(scan_code, extended),
    )
}

/// A Logical Device control as an input.
pub fn logical(input_type: InputType, id: i64) -> Target {
    input_ref(UUID_LOGICAL_DEVICE, input_type, IdKey::Num(id))
}

/// An OSC input as an input.
pub fn osc_input(input_type: InputType, id: i64) -> Target {
    input_ref(UUID_OSC, input_type, IdKey::Num(id))
}

/// `references.mode`.
pub fn mode(name: &str) -> Target {
    Target::Mode(name.to_owned())
}

/// `references.action`.
pub fn action(tag: &str) -> Target {
    Target::Action(tag.to_owned())
}

/// `references.osc_out`.
pub fn osc_out(target: &str, address: &str) -> Target {
    Target::OscOut(target.to_owned(), address.to_owned())
}

/// `references.mouse`: a `MouseButton` member's name ("Left", "WheelUp": the saved
/// "Wheel Up" without its space) or "Motion".
pub fn mouse(control: &str) -> Target {
    Target::Mouse(control.replace(' ', ""))
}

/// `references.path_key` (Windows `normcase(normpath(abspath(path)))`): a file path
/// comparable whatever its spelling; "" for no path.
pub fn path_key(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let mut text = path.replace('/', "\\");
    let absolute = text.starts_with("\\\\")
        || text.starts_with('\\')
        || (text.len() >= 2
            && text.as_bytes()[1] == b':'
            && text.as_bytes()[0].is_ascii_alphabetic());
    if !absolute {
        let cwd = std::env::current_dir()
            .map(|p| p.to_string_lossy().replace('/', "\\"))
            .unwrap_or_default();
        text = format!("{cwd}\\{text}");
    }
    // The prefix: "C:", a UNC "\\server\share", or nothing; then the root separator.
    let (prefix, rest) = if let Some(unc) = text.strip_prefix("\\\\") {
        let mut parts = unc.splitn(3, '\\');
        let server = parts.next().unwrap_or("");
        let share = parts.next().unwrap_or("");
        let after = parts.next().unwrap_or("");
        (format!("\\\\{server}\\{share}"), format!("\\{after}"))
    } else if text.len() >= 2 && text.as_bytes()[1] == b':' {
        (text[..2].to_owned(), text[2..].to_owned())
    } else {
        (String::new(), text)
    };
    let rooted = rest.starts_with('\\');
    let mut stack: Vec<&str> = Vec::new();
    for part in rest.split('\\') {
        match part {
            "" | "." => {}
            ".." => {
                if stack.last().is_some_and(|last| *last != "..") {
                    stack.pop();
                } else if !rooted {
                    stack.push("..");
                }
            }
            other => stack.push(other),
        }
    }
    let body = stack.join("\\");
    let joined = format!("{prefix}{}{body}", if rooted { "\\" } else { "" });
    let joined = if joined.is_empty() {
        ".".to_owned()
    } else {
        joined
    };
    joined.to_lowercase()
}

/// `references.profile`.
pub fn profile(path: &str) -> Target {
    Target::Profile(path_key(path))
}

/// One thing a piece uses (`references.Reference`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub role: &'static str,
    pub target: Target,
    /// The words Search shows; "" on an action means the action's own Bindings text.
    pub text: String,
    pub not_found: bool,
    /// Names below the piece, e.g. ("Step 2",).
    pub where_: Vec<String>,
    /// The reason it can't be used (the cant_send text); it also makes it not found.
    pub why: String,
}

impl Reference {
    pub fn new(role: &'static str, target: Target) -> Self {
        Self {
            role,
            target,
            text: String::new(),
            not_found: false,
            where_: Vec::new(),
            why: String::new(),
        }
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    /// Not found: flagged, or a reason given (`Reference.missing`).
    pub fn missing(&self) -> bool {
        self.not_found || !self.why.is_empty()
    }
}

/// `references.in_step`: a macro step's reference as its macro declares it.
pub fn in_step(number: usize, mut reference: Reference) -> Reference {
    reference.text = format!("In a macro: {}", reference.text);
    reference.where_.insert(0, format!("Step {number}"));
    reference
}

/// `references.in_condition`: a condition's reference as its Condition action declares it.
pub fn in_condition(number: usize, mut reference: Reference) -> Reference {
    reference.text = format!("Condition: {}", reference.text);
    reference.where_.insert(0, format!("Condition {number}"));
    reference
}

/// Python `str.capitalize`.
fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect()
    })
}

/// `axis_names.long_name`.
pub fn axis_long_name(id: &IdKey) -> String {
    const LONG: [&str; 8] = [
        "X Axis",
        "Y Axis",
        "Z Axis",
        "X Rotation",
        "Y Rotation",
        "Z Rotation",
        "Slider 1",
        "Slider 2",
    ];
    match id {
        IdKey::Num(n) => usize::try_from(n - 1)
            .ok()
            .and_then(|i| LONG.get(i))
            .map_or_else(|| format!("Axis {n}"), |name| (*name).to_owned()),
        other => format!("Axis {other}"),
    }
}

/// The names the user gave the controls of a module file (`claim.friendly`).
pub fn friendly_names(doc: &Map<String, Value>) -> Map<String, Value> {
    doc.get("claim")
        .and_then(|claim| claim.get("friendly"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// One of those names by its key ("button:3", "key:30", "osc:<uid>"); "" when it has none.
pub fn friendly_name(names: &Map<String, Value>, key: &str) -> String {
    match names
        .get(key)
        .filter(|v| crate::device_zip::truthy(Some(*v)))
    {
        Some(Value::String(name)) => name.trim().to_owned(),
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

/// The name of a control by its kind and number; a map chip's "btn" is a button.
pub fn control_friendly(names: &Map<String, Value>, kind: &str, number: i64) -> String {
    let kind = if kind == "btn" { "button" } else { kind };
    friendly_name(names, &format!("{kind}:{number}"))
}

/// An axis as a message about a module file or pack names it: the user's own name in the
/// file's claim, else the one axis table's ("X Axis"; 02 S150, D-GG6-WORDS).
pub fn axis_name_in(doc: &Map<String, Value>, number: i64) -> String {
    let own = control_friendly(&friendly_names(doc), "axis", number);
    if own.is_empty() {
        numbered_axis(has_numbered_axes(doc), number)
    } else {
        own
    }
}

/// OSC's and the Logical Device's axes are named by type and number ("Axis 1").
pub fn has_numbered_axes(doc: &Map<String, Value>) -> bool {
    doc.contains_key("inputs") || doc.contains_key(crate::logical_store::KEY)
}

fn numbered_axis(numbered: bool, number: i64) -> String {
    if numbered {
        format!("Axis {number}")
    } else {
        axis_long_name(&IdKey::Num(number))
    }
}

/// A device's control as a message names it: "X Axis", "Button 3"; the axes of OSC and the
/// Logical Device stay "Axis 1". `kind` as the profile stores it ("axis"), any case.
pub fn control_word(device_id: &str, kind: &str, id: &str) -> String {
    let word = capitalize(kind);
    match (word.as_str(), id.trim().parse::<i64>()) {
        ("Axis", Ok(number)) => {
            let key = guid_key(device_id);
            let numbered = [UUID_OSC, UUID_LOGICAL_DEVICE]
                .iter()
                .any(|own| guid_key(own) == key);
            numbered_axis(numbered, number)
        }
        _ => format!("{word} {id}"),
    }
}

/// `common.input_to_ui_string`: "X Axis", "Button 3", a key's name; None when it raises
/// (a key the layout has no name for, an id of the wrong form).
pub fn input_to_ui_string(facts: &dyn Facts, input_type: InputType, id: &IdKey) -> Option<String> {
    match input_type {
        InputType::JoystickAxis => Some(axis_long_name(id)),
        InputType::Keyboard => match id {
            IdKey::Key(scan, ext) => {
                let name = facts.key_name(u32::try_from(*scan).ok()?, *ext);
                (!name.is_empty()).then_some(name)
            }
            _ => None,
        },
        other => Some(format!("{} {id}", capitalize(other.name()))),
    }
}

/// `references.input_label` with no device: an input as the program shows it
/// ("Button 3", "X Axis").
pub fn input_label(facts: &dyn Facts, input_type: InputType, id: &IdKey) -> String {
    input_to_ui_string(facts, input_type, id).unwrap_or_else(|| {
        let class = match input_type {
            InputType::Keyboard => "Keyboard",
            InputType::JoystickAxis => "JoystickAxis",
            InputType::JoystickButton => "JoystickButton",
            InputType::JoystickHat => "JoystickHat",
            InputType::Mouse => "Mouse",
            InputType::VirtualButton => "VirtualButton",
            InputType::Invalid => "Invalid",
        };
        format!("InputType.{class} {id}")
    })
}

/// The built-in inputs' fixed names (02 S151 step 1), any guid form; None for a device.
pub fn builtin_name(guid: &str) -> Option<&'static str> {
    let key = guid_key(guid);
    [
        (UUID_KEYBOARD, "Keyboard"),
        (UUID_VIRTUAL, "Virtual button"),
        (UUID_OSC, "OSC"),
        (UUID_LOGICAL_DEVICE, "Logical Device"),
    ]
    .into_iter()
    .find(|(id, _)| guid_key(id) == key)
    .map(|(_, name)| name)
}

/// `references.device_name`: a device's shown name by the one rule (02 S151). A built-in
/// input has its fixed name; any other device is named by `Facts::device_name`, given the
/// name `held` (the profile holding the binding; None when there is none) stored for it;
/// "Unnamed device" when the facts know nothing (a test fake).
pub fn device_name(facts: &dyn Facts, guid: &str, held: Option<&Profile>) -> String {
    if let Some(name) = builtin_name(guid) {
        return name.to_owned();
    }
    let key = guid_key(guid);
    let stored = held
        .and_then(|profile| {
            profile
                .devices
                .iter()
                .find(|device| guid_key(&device.device_id) == key)
        })
        .map_or("", |device| device.device_name.trim());
    let shown = facts.device_name(guid, stored);
    crate::modules::or_unnamed(shown.trim())
}

/// `os.path.basename` as Windows' `ntpath` splits it.
pub fn basename(path: &str) -> String {
    let tail = path.rsplit(['\\', '/']).next().unwrap_or("").to_owned();
    if tail.len() >= 2 && tail.as_bytes()[1] == b':' && !path.contains(['\\', '/']) {
        return tail[2..].to_owned();
    }
    tail
}

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn id_text_is_read_as_python_int() {
        assert_eq!(IdKey::from_text("\u{ff14}\u{ff12}"), IdKey::Num(42));
        assert_eq!(IdKey::from_text(" 1_0 "), IdKey::Num(10));
        assert_eq!(
            IdKey::from_text("9223372036854775808"),
            IdKey::Wide(9_223_372_036_854_775_808)
        );
        assert_eq!(IdKey::from_text("1__0"), IdKey::Text("1__0".to_owned()));
    }
}

#[cfg(test)]
mod parity_tests;

#[cfg(test)]
mod axis_word_tests {
    use super::*;

    /// 02 S150 (D-GG6-WORDS): the user's name, else the table's; OSC and the Logical Device
    /// keep type and number, and a number past 8 has no name.
    #[test]
    fn an_axis_in_a_message_has_its_shown_name() {
        let doc = json!({"claim": {"friendly": {"axis:3": " Throttle ", "axis:4": " "}}});
        let doc = doc.as_object().cloned().unwrap_or_default();
        assert_eq!(axis_name_in(&doc, 3), "Throttle");
        assert_eq!(axis_name_in(&doc, 4), "X Rotation");
        assert_eq!(axis_name_in(&doc, 9), "Axis 9");
        let osc = json!({"inputs": []});
        let osc = osc.as_object().cloned().unwrap_or_default();
        assert_eq!(axis_name_in(&osc, 1), "Axis 1");
        assert_eq!(control_word("a-stick", "axis", "7"), "Slider 1");
        assert_eq!(control_word("a-stick", "button", "7"), "Button 7");
        assert_eq!(control_word(UUID_OSC, "axis", "1"), "Axis 1");
        assert_eq!(control_word(UUID_LOGICAL_DEVICE, "axis", "1"), "Axis 1");
    }
}
