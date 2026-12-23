// SPDX-License-Identifier: GPL-3.0-only

//! The binding request a plugin's window hands to Gremlin, and Gremlin's preview and add
//! answers (15 S9, S10; CONTRACT.md section 3). The plugin never changes the profile itself:
//! the host checks the request here, then makes the binding through the profile's owner.
//!
//! ```json
//! { "input": {"device": "<guid>", "kind": "button|axis|hat", "id": 5, "direction": "north"},
//!   "mode": "Default", "replace": false, "note": "Landing Gear",
//!   "link": {"plugin": "elite-dangerous", "command": "LandingGearToggle"},
//!   "actions": [ {"type": "map-to-keyboard", "keys": [{"scanCode": 29, "extended": false}]},
//!                {"type": "map-to-vjoy", "vjoy": 1, "kind": "button", "id": 5} ] }
//! ```

use serde_json::{json, Map, Value};

use super::manifest::valid_plugin_id;

const MAX_DEVICE: usize = 200;
const MAX_NOTE: usize = 200;
const MAX_MODE: usize = 200;
const MAX_COMMAND: usize = 100;
const MAX_INPUT_ID: u64 = 4096;
const MAX_KEYS: usize = 8;
const MAX_ACTIONS: usize = 4;
const MAX_REQUEST_BYTES: usize = 256 * 1024;

/// The kind of a control (an input, or a vJoy output).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlKind {
    Button,
    Axis,
    Hat,
}

impl ControlKind {
    pub fn name(self) -> &'static str {
        match self {
            ControlKind::Button => "button",
            ControlKind::Axis => "axis",
            ControlKind::Hat => "hat",
        }
    }

    pub fn parse(name: &str) -> Option<ControlKind> {
        match name {
            "button" => Some(ControlKind::Button),
            "axis" => Some(ControlKind::Axis),
            "hat" => Some(ControlKind::Hat),
            _ => None,
        }
    }
}

/// The eight directions of a hat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HatDirection {
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

impl HatDirection {
    pub const ALL: [HatDirection; 8] = [
        HatDirection::North,
        HatDirection::NorthEast,
        HatDirection::East,
        HatDirection::SouthEast,
        HatDirection::South,
        HatDirection::SouthWest,
        HatDirection::West,
        HatDirection::NorthWest,
    ];

    /// The name used in JSON and in the profile's `vjoy-hat-direction` property.
    pub fn name(self) -> &'static str {
        match self {
            HatDirection::North => "north",
            HatDirection::NorthEast => "north-east",
            HatDirection::East => "east",
            HatDirection::SouthEast => "south-east",
            HatDirection::South => "south",
            HatDirection::SouthWest => "south-west",
            HatDirection::West => "west",
            HatDirection::NorthWest => "north-west",
        }
    }

    pub fn parse(name: &str) -> Option<HatDirection> {
        Self::ALL.into_iter().find(|d| d.name() == name)
    }
}

/// Which end of a vJoy axis a button holds (`axis-button-end`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonEnd {
    Upper,
    Lower,
}

impl ButtonEnd {
    pub fn name(self) -> &'static str {
        match self {
            ButtonEnd::Upper => "upper",
            ButtonEnd::Lower => "lower",
        }
    }

    pub fn parse(name: &str) -> Option<ButtonEnd> {
        match name {
            "upper" => Some(ButtonEnd::Upper),
            "lower" => Some(ButtonEnd::Lower),
            _ => None,
        }
    }
}

/// The control the binding is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputRef {
    pub device: String,
    pub kind: ControlKind,
    pub id: u32,
    /// Only for a hat input: one direction of it.
    pub direction: Option<HatDirection>,
}

/// One key of a Map to Keyboard: a scan code (Elite's keys are places on the keyboard).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress {
    pub scan_code: u16,
    pub extended: bool,
}

impl KeyPress {
    /// Ctrl, Shift, Alt and the Windows keys, left or right.
    pub fn is_modifier(self) -> bool {
        matches!(
            (self.scan_code, self.extended),
            (0x1D | 0x38, _) | (0x2A | 0x36, false) | (0x5B | 0x5C, true)
        )
    }
}

/// An action the binding gets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionRequest {
    /// Modifier keys first.
    MapToKeyboard { keys: Vec<KeyPress> },
    MapToVjoy {
        /// The vJoy device, 1 to 16.
        vjoy: u8,
        kind: ControlKind,
        id: u32,
        /// A hat output used from a button: the direction (05 S185).
        direction: Option<HatDirection>,
        /// An axis output used from a button: the end it holds (05 S186).
        button_end: Option<ButtonEnd>,
    },
}

/// Which plugin and which game command a binding came from (15 S10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub plugin: String,
    pub command: String,
}

impl Link {
    /// The value of the root action's `plugin-command` property: `plugin:command`.
    pub fn property_value(&self) -> String {
        format!("{}:{}", self.plugin, self.command)
    }

    /// Reads a `plugin-command` property value; `None` when it isn't a link.
    pub fn from_property(value: &str) -> Option<Link> {
        let (plugin, command) = value.split_once(':')?;
        if !valid_plugin_id(plugin) || !valid_command(command) {
            return None;
        }
        Some(Link {
            plugin: plugin.to_string(),
            command: command.to_string(),
        })
    }
}

fn valid_command(command: &str) -> bool {
    !command.is_empty()
        && command.chars().count() <= MAX_COMMAND
        && command
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

/// A request to add a binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingRequest {
    pub input: InputRef,
    /// The mode shown in Device Bindings; `None` = the current one.
    pub mode: Option<String>,
    /// Replace what the control does now, instead of adding beside it (15 S18).
    pub replace: bool,
    /// The binding's Note.
    pub note: String,
    pub link: Link,
    pub actions: Vec<ActionRequest>,
}

impl BindingRequest {
    /// Reads and checks a request (`previewBindings` / `addBindings` argument).
    pub fn parse(text: &str) -> Result<BindingRequest, String> {
        if text.len() > MAX_REQUEST_BYTES {
            return Err("The binding request is too big.".to_string());
        }
        let value: Value = serde_json::from_str(text)
            .map_err(|e| format!("The binding request is not JSON: {e}."))?;
        Self::from_value(&value)
    }

    pub fn from_value(value: &Value) -> Result<BindingRequest, String> {
        let obj = value
            .as_object()
            .ok_or("The binding request must be a JSON object.")?;
        let input = parse_input(obj.get("input").ok_or("The request has no \"input\".")?)?;
        let mode = match obj.get("mode") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) if s.is_empty() => None,
            Some(Value::String(s)) => {
                if s.chars().count() > MAX_MODE || s.chars().any(char::is_control) {
                    return Err("\"mode\" is not a mode name.".to_string());
                }
                Some(s.clone())
            }
            Some(_) => return Err("\"mode\" must be text.".to_string()),
        };
        let replace = match obj.get("replace") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => return Err("\"replace\" must be true or false.".to_string()),
        };
        let note = match obj.get("note") {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(s)) => {
                if s.chars().count() > MAX_NOTE || s.chars().any(char::is_control) {
                    return Err(format!("\"note\" is longer than {MAX_NOTE} characters."));
                }
                s.trim().to_string()
            }
            Some(_) => return Err("\"note\" must be text.".to_string()),
        };
        let link = parse_link(obj.get("link").ok_or("The request has no \"link\".")?)?;
        let actions = match obj.get("actions") {
            Some(Value::Array(items)) => items,
            _ => return Err("The request has no list of \"actions\".".to_string()),
        };
        if actions.is_empty() {
            return Err("The request has no actions.".to_string());
        }
        if actions.len() > MAX_ACTIONS {
            return Err(format!("The request has more than {MAX_ACTIONS} actions."));
        }
        let actions = actions
            .iter()
            .map(parse_action)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(BindingRequest {
            input,
            mode,
            replace,
            note,
            link,
            actions,
        })
    }

    /// The request as JSON (a plugin builds these; Gremlin hands them back in `linkedBindings`).
    pub fn to_value(&self) -> Value {
        let mut input = Map::new();
        input.insert("device".into(), json!(self.input.device));
        input.insert("kind".into(), json!(self.input.kind.name()));
        input.insert("id".into(), json!(self.input.id));
        if let Some(d) = self.input.direction {
            input.insert("direction".into(), json!(d.name()));
        }
        let mut out = Map::new();
        out.insert("input".into(), Value::Object(input));
        if let Some(mode) = &self.mode {
            out.insert("mode".into(), json!(mode));
        }
        out.insert("replace".into(), json!(self.replace));
        out.insert("note".into(), json!(self.note));
        out.insert(
            "link".into(),
            json!({"plugin": self.link.plugin, "command": self.link.command}),
        );
        out.insert(
            "actions".into(),
            Value::Array(self.actions.iter().map(action_value).collect()),
        );
        Value::Object(out)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.to_value()).unwrap_or_default()
    }
}

fn text_field<'a>(obj: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    match obj.get(key) {
        Some(Value::String(s)) => Ok(s),
        Some(_) => Err(format!("\"{key}\" must be text.")),
        None => Err(format!("\"{key}\" is missing.")),
    }
}

fn number_field(obj: &Map<String, Value>, key: &str, min: u64, max: u64) -> Result<u32, String> {
    let n = match obj.get(key) {
        Some(v) => v
            .as_u64()
            .ok_or_else(|| format!("\"{key}\" must be a whole number."))?,
        None => return Err(format!("\"{key}\" is missing.")),
    };
    if n < min || n > max {
        return Err(format!("\"{key}\" must be from {min} to {max}."));
    }
    u32::try_from(n).map_err(|_| format!("\"{key}\" is too big."))
}

fn parse_direction(obj: &Map<String, Value>) -> Result<Option<HatDirection>, String> {
    match obj.get("direction") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => HatDirection::parse(s).map(Some).ok_or_else(|| {
            format!("\"{s}\" is not a hat direction (north, north-east, east, south-east, south, south-west, west, north-west).")
        }),
        Some(_) => Err("\"direction\" must be text.".to_string()),
    }
}

fn parse_input(value: &Value) -> Result<InputRef, String> {
    let obj = value.as_object().ok_or("\"input\" must be an object.")?;
    let device = text_field(obj, "device")?.to_string();
    if device.is_empty()
        || device.chars().count() > MAX_DEVICE
        || device.chars().any(char::is_control)
    {
        return Err("\"device\" is not a device id.".to_string());
    }
    let kind_name = text_field(obj, "kind")?;
    let kind = ControlKind::parse(kind_name)
        .ok_or_else(|| format!("\"{kind_name}\" is not a control kind (button, axis, hat)."))?;
    let id = number_field(obj, "id", 1, MAX_INPUT_ID)?;
    let direction = parse_direction(obj)?;
    if direction.is_some() && kind != ControlKind::Hat {
        return Err("Only a hat input has a \"direction\".".to_string());
    }
    Ok(InputRef {
        device,
        kind,
        id,
        direction,
    })
}

fn parse_link(value: &Value) -> Result<Link, String> {
    let obj = value.as_object().ok_or("\"link\" must be an object.")?;
    let plugin = text_field(obj, "plugin")?;
    if !valid_plugin_id(plugin) {
        return Err("The link's \"plugin\" is not a plugin id.".to_string());
    }
    let command = text_field(obj, "command")?;
    if !valid_command(command) {
        return Err("The link's \"command\" is not a command id.".to_string());
    }
    Ok(Link {
        plugin: plugin.to_string(),
        command: command.to_string(),
    })
}

fn parse_action(value: &Value) -> Result<ActionRequest, String> {
    let obj = value.as_object().ok_or("An action must be an object.")?;
    match text_field(obj, "type")? {
        "map-to-keyboard" => parse_keyboard(obj),
        "map-to-vjoy" => parse_vjoy(obj),
        other => Err(format!(
            "\"{other}\" is not an action a plugin may ask for."
        )),
    }
}

fn parse_keyboard(obj: &Map<String, Value>) -> Result<ActionRequest, String> {
    let list = match obj.get("keys") {
        Some(Value::Array(list)) => list,
        _ => return Err("Map to Keyboard needs a list of \"keys\".".to_string()),
    };
    if list.is_empty() {
        return Err("Map to Keyboard needs at least one key.".to_string());
    }
    if list.len() > MAX_KEYS {
        return Err(format!("Map to Keyboard may have at most {MAX_KEYS} keys."));
    }
    let mut keys: Vec<KeyPress> = Vec::new();
    for item in list {
        let k = item.as_object().ok_or("A key must be an object.")?;
        let scan = number_field(k, "scanCode", 1, 0xFF)?;
        let extended = match k.get("extended") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => return Err("\"extended\" must be true or false.".to_string()),
        };
        keys.push(KeyPress {
            scan_code: scan as u16,
            extended,
        });
    }
    // Modifiers first: no modifier after a key that isn't one.
    let mut seen_plain = false;
    for k in &keys {
        if k.is_modifier() {
            if seen_plain {
                return Err("Modifier keys must come before the other keys.".to_string());
            }
        } else {
            seen_plain = true;
        }
    }
    Ok(ActionRequest::MapToKeyboard { keys })
}

fn parse_vjoy(obj: &Map<String, Value>) -> Result<ActionRequest, String> {
    let vjoy = number_field(obj, "vjoy", 1, 16)? as u8;
    let kind_name = text_field(obj, "kind")?;
    let kind = ControlKind::parse(kind_name)
        .ok_or_else(|| format!("\"{kind_name}\" is not a control kind (button, axis, hat)."))?;
    let max_id = match kind {
        ControlKind::Button => 128,
        ControlKind::Axis => 8,
        ControlKind::Hat => 4,
    };
    let id = number_field(obj, "id", 1, max_id)?;
    let direction = parse_direction(obj)?;
    if direction.is_some() && kind != ControlKind::Hat {
        return Err("Only a vJoy hat has a \"direction\".".to_string());
    }
    let button_end = match obj.get("buttonEnd") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(
            ButtonEnd::parse(s)
                .ok_or_else(|| format!("\"{s}\" is not an end of an axis (upper, lower)."))?,
        ),
        Some(_) => return Err("\"buttonEnd\" must be text.".to_string()),
    };
    if button_end.is_some() && kind != ControlKind::Axis {
        return Err("Only a vJoy axis has a \"buttonEnd\".".to_string());
    }
    Ok(ActionRequest::MapToVjoy {
        vjoy,
        kind,
        id,
        direction,
        button_end,
    })
}

fn action_value(action: &ActionRequest) -> Value {
    match action {
        ActionRequest::MapToKeyboard { keys } => json!({
            "type": "map-to-keyboard",
            "keys": keys.iter().map(|k| json!({"scanCode": k.scan_code, "extended": k.extended})).collect::<Vec<_>>(),
        }),
        ActionRequest::MapToVjoy {
            vjoy,
            kind,
            id,
            direction,
            button_end,
        } => {
            let mut m = Map::new();
            m.insert("type".into(), json!("map-to-vjoy"));
            m.insert("vjoy".into(), json!(vjoy));
            m.insert("kind".into(), json!(kind.name()));
            m.insert("id".into(), json!(id));
            if let Some(d) = direction {
                m.insert("direction".into(), json!(d.name()));
            }
            if let Some(e) = button_end {
                m.insert("buttonEnd".into(), json!(e.name()));
            }
            Value::Object(m)
        }
    }
}

/// Gremlin's answer to `previewBindings`: what the control does now and what will be added.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PreviewAnswer {
    pub ok: bool,
    /// What the control does now; empty when nothing.
    pub now: String,
    /// e.g. "Map to Keyboard: Left Control + L".
    pub will_add: Vec<String>,
    /// vJoy outputs that will be selected in the vJoy output module, e.g. "vJoy 1 Button 5".
    pub will_select: Vec<String>,
    /// Why it can't be done; empty when it can.
    pub refused: String,
}

impl PreviewAnswer {
    /// A refusal: `ok` is false and the reason is the sentence for the user.
    pub fn refused(reason: &str) -> PreviewAnswer {
        PreviewAnswer {
            ok: false,
            refused: reason.to_string(),
            ..PreviewAnswer::default()
        }
    }

    pub fn to_value(&self) -> Value {
        json!({
            "ok": self.ok,
            "now": self.now,
            "willAdd": self.will_add,
            "willSelect": self.will_select,
            "refused": self.refused,
        })
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.to_value()).unwrap_or_default()
    }

    /// Reads an answer back (tests, and a plugin window's own checks). `ok` and the lists
    /// must have their types; a missing list is empty.
    pub fn from_value(value: &Value) -> Result<PreviewAnswer, String> {
        let obj = value.as_object().ok_or("The answer must be an object.")?;
        let ok = obj
            .get("ok")
            .and_then(Value::as_bool)
            .ok_or("The answer has no \"ok\".")?;
        let text = |key: &str| -> Result<String, String> {
            match obj.get(key) {
                None | Some(Value::Null) => Ok(String::new()),
                Some(Value::String(s)) => Ok(s.clone()),
                Some(_) => Err(format!("\"{key}\" must be text.")),
            }
        };
        let list = |key: &str| -> Result<Vec<String>, String> {
            match obj.get(key) {
                None | Some(Value::Null) => Ok(Vec::new()),
                Some(Value::Array(items)) => items
                    .iter()
                    .map(|i| {
                        i.as_str()
                            .map(str::to_string)
                            .ok_or_else(|| format!("\"{key}\" must be a list of text."))
                    })
                    .collect(),
                Some(_) => Err(format!("\"{key}\" must be a list.")),
            }
        };
        Ok(PreviewAnswer {
            ok,
            now: text("now")?,
            will_add: list("willAdd")?,
            will_select: list("willSelect")?,
            refused: text("refused")?,
        })
    }
}

/// Gremlin's answer to `addBindings`: the preview's fields and whether Undo can take it back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddAnswer {
    pub preview: PreviewAnswer,
    pub undo: bool,
}

impl AddAnswer {
    pub fn to_value(&self) -> Value {
        let mut value = self.preview.to_value();
        if let Value::Object(map) = &mut value {
            map.insert("undo".into(), json!(self.undo));
        }
        value
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.to_value()).unwrap_or_default()
    }
}
