// SPDX-License-Identifier: GPL-3.0-only

//! The Device Mapping Editor's options: the option table,
//! the favourites, the side panels, the saved styles and the slot rules of `DeviceMapOptions`,
//! over the settings ([`Settings`]): the program's `Configuration` through the model's backend in
//! the app, a core [`Config`] in the tests. A slot raises where a setting is missing or the wrong
//! type; here that is an [`OptionError`] the model logs (RUST-H8-SLOT-RAISE): not found for an
//! unknown name, the settings' own text otherwise (refused).

use gremlin_core::config::{Config, PropertyType, Value};
use serde_json::{json, Map, Value as Json};

use super::pynum;

mod error;
pub use error::OptionError;

pub const SECTION: &str = "device-mapping-editor";

/// The groups in the order Options shows them.
pub const GROUPS: [&str; 7] = [
    "labels",
    "editing",
    "right-click",
    "recovery",
    "view",
    "colours",
    "library",
];

/// Headings that differ from the settings' own group title.
const GROUP_HEADINGS: [(&str, &str); 1] = [("right-click", "Right-click menu")];

pub const VIEW_GROUP: &str = "plane-view";
pub const FAVOURITES_KEY: &str = "favourites";
pub const PANELS_GROUP: &str = "panels";
pub const SIDE_PANELS_KEY: &str = "side-panels";
pub const PROPS_SPLIT_KEY: &str = "props-split";
pub const PRINT_AREA_SHOWN_KEY: &str = "print-area-shown";
pub const PROPS_SHOWN_KEY: &str = "props-shown";
pub const OPTIONS_GROUPS_WIDTH_KEY: &str = "options-groups-width";
pub const OPTIONS_GROUPS_WIDTH_MAX: i64 = 2000;
pub const PROPS_SPLIT_DEFAULT: f64 = 0.6;
pub const PROPS_SPLIT_MIN: f64 = 0.2;
pub const PROPS_SPLIT_MAX: f64 = 0.8;
pub const PRINT_AREA_SHOWN_DEFAULT: bool = false;
pub const PROPS_SHOWN_DEFAULT: bool = true;
/// Windows of their own, not editor panels: Reset Panels keeps their pin.
const RESET_KEEPS: [&str; 2] = ["shortcuts", "options"];
/// The Binding Flow Editor's panels and its Keyboard Shortcuts window's pin (2.1): the Device
/// Mapping Editor's Reset Panels keeps them.
pub const FLOW_PANELS: [&str; 3] = ["flow-setup", "flow-library", "flow-shortcuts"];
pub const STYLE_KINDS: [&str; 4] = ["chip", "shape", "line", "text"];
/// The Options pane's last group (`_PANE_GROUP`).
pub const PANE_GROUP: (&str, &str, &str) = ("global", "internal", "device-map-options-group");
/// The device the window was last on, `{name, guid}` (07 S2, gripe 74). Kept beside
/// [`PANE_GROUP`], outside the window's own section.
pub const LAST_DEVICE: (&str, &str, &str) = ("global", "internal", "device-map-last-device");

type Res<T> = Result<T, OptionError>;

/// The settings the options are kept in: the calls of `Configuration` these rules
/// make. Errors carry the settings' own text.
pub trait Settings {
    #[allow(clippy::too_many_arguments)]
    fn register(
        &self,
        section: &str,
        group: &str,
        name: &str,
        data_type: PropertyType,
        initial: Value,
        description: &str,
        properties: Map<String, Json>,
        expose: bool,
    ) -> gremlin_core::Result<()>;
    fn set(&self, section: &str, group: &str, name: &str, value: Value)
        -> gremlin_core::Result<()>;
    fn exists(&self, section: &str, group: &str, name: &str) -> bool;
    fn value(&self, section: &str, group: &str, name: &str) -> gremlin_core::Result<Value>;
    fn data_type(
        &self,
        section: &str,
        group: &str,
        name: &str,
    ) -> gremlin_core::Result<PropertyType>;
}

impl Settings for Config {
    fn register(
        &self,
        section: &str,
        group: &str,
        name: &str,
        data_type: PropertyType,
        initial: Value,
        description: &str,
        properties: Map<String, Json>,
        expose: bool,
    ) -> gremlin_core::Result<()> {
        Config::register(
            self,
            section,
            group,
            name,
            data_type,
            initial,
            description,
            properties,
            expose,
        )
    }
    fn set(
        &self,
        section: &str,
        group: &str,
        name: &str,
        value: Value,
    ) -> gremlin_core::Result<()> {
        Config::set(self, section, group, name, value)
    }
    fn exists(&self, section: &str, group: &str, name: &str) -> bool {
        Config::exists(self, section, group, name)
    }
    fn value(&self, section: &str, group: &str, name: &str) -> gremlin_core::Result<Value> {
        Config::value(self, section, group, name)
    }
    fn data_type(
        &self,
        section: &str,
        group: &str,
        name: &str,
    ) -> gremlin_core::Result<PropertyType> {
        Config::data_type(self, section, group, name)
    }
}

fn gremlin<T>(r: gremlin_core::Result<T>) -> Res<T> {
    r.map_err(|e| OptionError::Refused(e.to_string()))
}

/// One row of the option table (`OPTIONS`): group, name, type, default, description,
/// properties.
pub struct OptionDef {
    pub group: &'static str,
    pub name: &'static str,
    pub kind: PropertyType,
    pub default: Value,
    pub description: &'static str,
    pub properties: Map<String, Json>,
    /// The Bool option this one hangs under (a sub-option, 01 S202): its row follows the
    /// parent's, one step in, and is on only while the parent is on.
    pub parent: Option<&'static str>,
}

fn props(v: Json) -> Map<String, Json> {
    v.as_object().cloned().unwrap_or_default()
}

fn def(
    group: &'static str,
    name: &'static str,
    kind: PropertyType,
    default: Value,
    description: &'static str,
    properties: Json,
) -> OptionDef {
    OptionDef {
        group,
        name,
        kind,
        default,
        description,
        properties: props(properties),
        parent: None,
    }
}

/// `o` as a sub-option of the option named `parent` (a Bool of the same group).
fn sub(parent: &'static str, mut o: OptionDef) -> OptionDef {
    o.parent = Some(parent);
    o
}

fn text(s: &str) -> Value {
    Value::Text(s.to_owned())
}

/// `OPTIONS`, in their order.
pub fn options() -> Vec<OptionDef> {
    use PropertyType as T;
    vec![
        def("labels", "01-chip-text", T::Selection, text("Name"),
            "What chips show. Name: the control's name, or the name you gave it. Action: what the control does in the profile, in the mode chosen under View › Labels mode. Name and action: both.",
            json!({"valid_options": ["Name", "Action", "Name and action"]})),
        def("labels", "02-description-first", T::Bool, Value::Bool(true),
            "When a control has a Description action, show its text instead of the text made from its other actions.",
            json!({})),
        def("labels", "03-several-actions", T::Selection, text("First"),
            "A control with several actions shows the first one's text, or all of them joined with +.",
            json!({"valid_options": ["First", "All"]})),
        def("labels", "04-unbound", T::Selection, text("Name"),
            "What a chip shows in Action mode when its control does nothing in that mode: its name, nothing, or a dash.",
            json!({"valid_options": ["Name", "Blank", "Dash"]})),
        def("editing", "01-undo-steps", T::Int, Value::Int(80),
            "How many steps Undo can go back while editing a map.",
            json!({"min": 20, "max": 500})),
        def("editing", "02-rotate-snap", T::Int, Value::Int(15),
            "Degrees per step when Shift is held while turning an item or drawing a line.",
            json!({"min": 1, "max": 90})),
        def("editing", "03-press-to-find", T::Bool, Value::Bool(true),
            "While editing, pressing a button or hat on the device selects its chip and scrolls to it. A control not on the map is shown in the pool.",
            json!({})),
        // Find axes only matters with Press to find on (D-07-FIND-POOL-PLACE).
        sub("03-press-to-find", def("editing", "04-find-axes", T::Bool, Value::Bool(false),
            "Press to find also reacts to an axis pushed past halfway.",
            json!({}))),
        def("editing", "05-mirror-pictures", T::Bool, Value::Bool(false),
            "Mirror Layout and Copy Device Map from Device also mirror images. Off, images only move, so text in them still reads.",
            json!({})),
        def("editing", "06-chip-only", T::Bool, Value::Bool(false),
            "Chip only: a chip added from the pool is placed on its own, with no leader and no hotspot. Add them later from the chip's menu (Leader \u{203A} Add Leader, Hotspot \u{203A} Hide Hotspot).",
            json!({})),
        sub("03-press-to-find", def("editing", "07-find-filters-pool", T::Bool, Value::Bool(false),
            "Press to find, for a control that isn't on the map: filter the pool to that control. Off, the pool keeps its filter, scrolls to the control's entry and lights it for about 2 seconds.",
            json!({}))),
        def("right-click", "01-favourites-shown", T::Int, Value::Int(5),
            "How many favorites the top of the right-click menu shows (0 turns them off). Add one with the \u{2606} on any command's row; remove it with its \u{d7}.",
            json!({"min": 0, "max": 15})),
        def("recovery", "01-recovery-copies", T::Bool, Value::Bool(true),
            "While you edit a map, keep a recovery copy of unsaved changes. After a crash, opening the device offers to restore them.",
            json!({})),
        def("recovery", "02-recovery-seconds", T::Int, Value::Int(60),
            "Seconds between recovery copies.",
            json!({"min": 10, "max": 600})),
        def("view", "02-rulers", T::Bool, Value::Bool(false),
            "Show rulers along the top and left of the map while editing. Drag out of a ruler to add a guide. Also in View › Rulers.",
            json!({})),
        def("view", "01-zoom-speed", T::Int, Value::Int(100),
            "How fast the mouse wheel zooms the map, in percent of the usual speed.",
            json!({"min": 25, "max": 300})),
        def("colours", "01-recent-colours", T::Int, Value::Int(10),
            "How many recent colors the color picker keeps.",
            json!({"min": 4, "max": 30})),
        def("colours", "02-print-area-color", T::String, text("#EF4444"),
            "The print area's frame, label and rubber band (View › Print Area Color...), as #RRGGBB.",
            json!({})),
    ]
}

/// `VIEW_SETTINGS`: (name, type, default, description, properties).
pub fn view_settings() -> Vec<OptionDef> {
    use PropertyType as T;
    vec![
        def(VIEW_GROUP, "bm-fg-faint", T::Bool, Value::Bool(true),
            "Background mode shows the foreground faintly (the banner's Show foreground faintly checkbox).",
            json!({})),
        def(VIEW_GROUP, "bm-bg-hidden", T::Bool, Value::Bool(false),
            "The Background row's eye: the background is hidden on screen.",
            json!({})),
        def(VIEW_GROUP, "bm-bg-opacity", T::Float, Value::Float(1.0),
            "The Background row's Opacity: how strongly the background shows on screen.",
            json!({"min": 0.0, "max": 1.0})),
        def(VIEW_GROUP, "bm-bg-hint-seen", T::Bool, Value::Bool(false),
            "Background mode's first-time line has been shown.",
            json!({})),
    ]
}

/// The name QML uses: without the ordering number (`re.sub(r"^[0-9]+-", "", name)`; ASCII
/// digits only is what `[0-9]` means).
pub fn key_of(name: &str) -> String {
    let digits = name.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 && name.as_bytes().get(digits) == Some(&b'-') {
        name[digits + 1..].to_owned()
    } else {
        name.to_owned()
    }
}

/// `register()`: every option; one already stored keeps its value.
pub fn register(cfg: &dyn Settings) -> Res<()> {
    for o in options() {
        gremlin(cfg.register(
            SECTION,
            o.group,
            o.name,
            o.kind,
            o.default,
            o.description,
            o.properties,
            true,
        ))?;
    }
    gremlin(cfg.register(
        SECTION,
        "internal",
        "styles",
        PropertyType::List,
        Value::Json(json!([])),
        "Saved Device Map styles: [{name, kind, fields}].",
        Map::new(),
        true,
    ))?;
    for o in view_settings() {
        gremlin(cfg.register(
            SECTION,
            VIEW_GROUP,
            o.name,
            o.kind,
            o.default,
            o.description,
            o.properties,
            false,
        ))?;
    }
    register_pane_group(cfg)?;
    register_panels(cfg)?;
    register_favourites(cfg)
}

fn register_favourites(cfg: &dyn Settings) -> Res<()> {
    gremlin(cfg.register(
        SECTION,
        "internal",
        FAVOURITES_KEY,
        PropertyType::List,
        Value::Json(json!([])),
        "Device Mapping Editor: the right-click menu's favorite command ids.",
        Map::new(),
        false,
    ))
}

fn register_panels(cfg: &dyn Settings) -> Res<()> {
    use PropertyType as T;
    let reg = |name: &str, kind, init, desc: &str, p: Json| {
        gremlin(cfg.register(
            SECTION,
            PANELS_GROUP,
            name,
            kind,
            init,
            desc,
            props(p),
            false,
        ))
    };
    reg(
        SIDE_PANELS_KEY,
        T::Dict,
        Value::Json(json!({})),
        "Device Mapping Editor side panels: {id: {width, pinned, open}}.",
        json!({}),
    )?;
    reg(
        PROPS_SPLIT_KEY,
        T::Float,
        Value::Float(PROPS_SPLIT_DEFAULT),
        "Device Mapping Editor: the Layers panel's share above the Properties panel.",
        json!({"min": PROPS_SPLIT_MIN, "max": PROPS_SPLIT_MAX}),
    )?;
    reg(
        PRINT_AREA_SHOWN_KEY,
        T::Bool,
        Value::Bool(PRINT_AREA_SHOWN_DEFAULT),
        "Device Mapping Editor: the print area's frame is shown (View › Show Print Area).",
        json!({}),
    )?;
    reg(
        PROPS_SHOWN_KEY,
        T::Bool,
        Value::Bool(PROPS_SHOWN_DEFAULT),
        "Device Mapping Editor: Properties shows under Layers (View › Properties).",
        json!({}),
    )?;
    reg(
        OPTIONS_GROUPS_WIDTH_KEY,
        T::Int,
        Value::Int(0),
        "Device Map Options: the group list's width (0 = fit the names).",
        json!({"min": 0, "max": OPTIONS_GROUPS_WIDTH_MAX}),
    )
}

fn register_pane_group(cfg: &dyn Settings) -> Res<()> {
    gremlin(cfg.register(
        PANE_GROUP.0,
        PANE_GROUP.1,
        PANE_GROUP.2,
        PropertyType::String,
        text(GROUPS[0]),
        "Device Mapping Editor: the Options pane's group last shown.",
        Map::new(),
        false,
    ))
}

fn register_last_device(cfg: &dyn Settings) -> Res<()> {
    gremlin(cfg.register(
        LAST_DEVICE.0,
        LAST_DEVICE.1,
        LAST_DEVICE.2,
        PropertyType::Dict,
        Value::Json(json!({})),
        "Device Mapping Editor: the device it was last on, {name, guid}.",
        Map::new(),
        false,
    ))
}

/// A setting's value as JSON (what code reading it sees).
pub fn json_of(v: &Value) -> Json {
    match v {
        Value::Text(s) | Value::Path(s) => Json::String(s.clone()),
        Value::Int(i) => json!(i),
        Value::Float(f) => serde_json::Number::from_f64(*f).map_or(Json::Null, Json::Number),
        Value::Bool(b) => Json::Bool(*b),
        Value::Hat(h) => Json::String(h.name().to_owned()),
        Value::Json(j) => j.clone(),
    }
}

/// A JSON value as a setting value of the registered type (the object is passed on and
/// the settings check its type).
fn value_for(kind: PropertyType, v: &Json) -> Value {
    match (kind, v) {
        (_, Json::Bool(b)) => Value::Bool(*b),
        (PropertyType::Float, Json::Number(n)) if n.is_f64() => {
            Value::Float(n.as_f64().unwrap_or(0.0))
        }
        (_, Json::Number(n)) if n.is_i64() => Value::Int(n.as_i64().unwrap_or(0)),
        (_, Json::Number(n)) => Value::Float(n.as_f64().unwrap_or(0.0)),
        (_, Json::String(s)) => Value::Text(s.clone()),
        (_, other) => Value::Json(other.clone()),
    }
}

fn read(cfg: &dyn Settings, group: &str, name: &str) -> Res<Json> {
    gremlin(cfg.value(SECTION, group, name)).map(|v| json_of(&v))
}

// --- favourites --------------------------------------------------------------------------

/// `favourites()`: the stored ids, empty and repeated ones dropped, in the order added.
pub fn favourites(cfg: &dyn Settings) -> Res<Vec<String>> {
    register_favourites(cfg)?;
    let raw = read(cfg, "internal", FAVOURITES_KEY)?;
    let mut out: Vec<String> = Vec::new();
    for item in raw.as_array().map_or(&[][..], Vec::as_slice) {
        let cmd = if pynum::truthy(Some(item)) {
            gremlin_core::py_repr::value_str(item)
        } else {
            String::new()
        };
        if !cmd.is_empty() && !out.contains(&cmd) {
            out.push(cmd);
        }
    }
    Ok(out)
}

fn store_favourites(cfg: &dyn Settings, ids: &[String]) -> Res<()> {
    register_favourites(cfg)?;
    gremlin(cfg.set(SECTION, "internal", FAVOURITES_KEY, Value::Json(json!(ids))))
}

/// `toggle_favourite`: adds at the end, or removes when there; false for no id.
pub fn toggle_favourite(cfg: &dyn Settings, cmd: &str) -> Res<bool> {
    if cmd.is_empty() {
        return Ok(false);
    }
    let mut ids = favourites(cfg)?;
    if let Some(at) = ids.iter().position(|c| c == cmd) {
        ids.remove(at);
    } else {
        ids.push(cmd.to_owned());
    }
    store_favourites(cfg, &ids)?;
    Ok(true)
}

/// `remove_favourite`: false when it was not a favourite.
pub fn remove_favourite(cfg: &dyn Settings, cmd: &str) -> Res<bool> {
    let mut ids = favourites(cfg)?;
    let Some(at) = ids.iter().position(|c| c == cmd) else {
        return Ok(false);
    };
    ids.remove(at);
    store_favourites(cfg, &ids)?;
    Ok(true)
}

/// `DeviceMapOptions._get_favourites_shown`: how many the right-click menu shows, 0..15
/// (5 when the setting can't be read as a whole number).
pub fn favourites_shown(cfg: &dyn Settings) -> i64 {
    let Ok(v) = value(cfg, "favourites-shown") else {
        return 5;
    };
    // Whole numbers and whole-number text.
    let n = match &v {
        Json::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f.trunc() as i64)),
        Json::Bool(b) => Some(i64::from(*b)),
        Json::String(s) => gremlin_core::pytext::strip(s)
            .replace('_', "")
            .parse::<i64>()
            .ok(),
        _ => None,
    };
    n.map_or(5, |n| n.clamp(0, 15))
}

// --- side panels -------------------------------------------------------------------------

/// `side_panel_default`.
pub fn side_panel_default(panel_id: &str) -> Map<String, Json> {
    let (width, pinned, open) = match panel_id {
        "chips" => (260, true, true),
        "layers" => (300, false, false),
        // The Binding Flow Editor's panels open pinned (approved pictures 03, 04, 05, 07).
        "flow-setup" => (260, true, true),
        "flow-library" => (300, true, true),
        _ => (260, false, false),
    };
    props(json!({"width": width, "pinned": pinned, "open": open}))
}

/// `_clean_side`: {width, pinned, open} from raw over base (the default when None).
pub fn clean_side(
    panel_id: &str,
    raw: &Json,
    base: Option<&Map<String, Json>>,
) -> Map<String, Json> {
    let mut out = base
        .cloned()
        .unwrap_or_else(|| side_panel_default(panel_id));
    let Some(raw) = raw.as_object() else {
        return out;
    };
    if let Some(w) = raw.get("width") {
        let width = pynum::float_of(w).and_then(pynum::round_to_json);
        if let Some(width) = width.filter(pynum::json_positive) {
            out.insert("width".into(), width);
        }
    }
    for flag in ["pinned", "open"] {
        if let Some(v) = raw.get(flag).filter(|v| !v.is_null()) {
            out.insert(flag.into(), Json::Bool(pynum::truthy(Some(v))));
        }
    }
    out
}

fn panels_ready(cfg: &dyn Settings) -> Res<()> {
    register_panels(cfg)
}

pub fn side_panel_state(cfg: &dyn Settings, panel_id: &str) -> Res<Map<String, Json>> {
    panels_ready(cfg)?;
    let stored = read(cfg, PANELS_GROUP, SIDE_PANELS_KEY)?;
    let raw = stored.get(panel_id).cloned().unwrap_or(Json::Null);
    Ok(clean_side(panel_id, &raw, None))
}

/// `set_side_panel_state`: merges state into the panel's; false when nothing changed.
pub fn set_side_panel_state(cfg: &dyn Settings, panel_id: &str, state: &Json) -> Res<bool> {
    if panel_id.is_empty() {
        return Ok(false);
    }
    let now = side_panel_state(cfg, panel_id)?;
    let new = clean_side(panel_id, state, Some(&now));
    if new == now {
        return Ok(false);
    }
    let stored = read(cfg, PANELS_GROUP, SIDE_PANELS_KEY)?;
    let mut rows = stored.as_object().cloned().unwrap_or_default();
    rows.insert(panel_id.to_owned(), Json::Object(new));
    gremlin(cfg.set(
        SECTION,
        PANELS_GROUP,
        SIDE_PANELS_KEY,
        Value::Json(Json::Object(rows)),
    ))?;
    Ok(true)
}

/// `_clamp_split`.
pub fn clamp_split(raw: &Json) -> f64 {
    match pynum::float_of(raw) {
        Some(share) if !share.is_nan() => share.clamp(PROPS_SPLIT_MIN, PROPS_SPLIT_MAX),
        _ => PROPS_SPLIT_DEFAULT,
    }
}

pub fn props_split(cfg: &dyn Settings) -> Res<f64> {
    panels_ready(cfg)?;
    Ok(clamp_split(&read(cfg, PANELS_GROUP, PROPS_SPLIT_KEY)?))
}

/// `set_props_split`: keeps the share clamped to 0.2..0.8; false when nothing changed.
pub fn set_props_split(cfg: &dyn Settings, share: &Json) -> Res<bool> {
    if pynum::float_of(share).is_none() {
        return Ok(false);
    }
    let new = clamp_split(share);
    if new == props_split(cfg)? {
        return Ok(false);
    }
    gremlin(cfg.set(SECTION, PANELS_GROUP, PROPS_SPLIT_KEY, Value::Float(new)))?;
    Ok(true)
}

fn flag(cfg: &dyn Settings, name: &str) -> Res<bool> {
    panels_ready(cfg)?;
    Ok(pynum::truthy(Some(&read(cfg, PANELS_GROUP, name)?)))
}

fn set_flag(cfg: &dyn Settings, name: &str, shown: &Json) -> Res<bool> {
    let new = pynum::truthy(Some(shown));
    if new == flag(cfg, name)? {
        return Ok(false);
    }
    gremlin(cfg.set(SECTION, PANELS_GROUP, name, Value::Bool(new)))?;
    Ok(true)
}

pub fn print_area_shown(cfg: &dyn Settings) -> Res<bool> {
    flag(cfg, PRINT_AREA_SHOWN_KEY)
}
pub fn set_print_area_shown(cfg: &dyn Settings, shown: &Json) -> Res<bool> {
    set_flag(cfg, PRINT_AREA_SHOWN_KEY, shown)
}
pub fn props_shown(cfg: &dyn Settings) -> Res<bool> {
    flag(cfg, PROPS_SHOWN_KEY)
}
pub fn set_props_shown(cfg: &dyn Settings, shown: &Json) -> Res<bool> {
    set_flag(cfg, PROPS_SHOWN_KEY, shown)
}

/// `options_groups_width`: the Options window's group list width, 0 when never dragged.
pub fn options_groups_width(cfg: &dyn Settings) -> Res<i64> {
    panels_ready(cfg)?;
    let raw = read(cfg, PANELS_GROUP, OPTIONS_GROUPS_WIDTH_KEY)?;
    Ok(pynum::float_of(&raw)
        .and_then(pynum::round_half_even)
        .map_or(0, |w| w.clamp(0, OPTIONS_GROUPS_WIDTH_MAX)))
}

/// `set_options_groups_width`; false when nothing changed or the width is no number.
pub fn set_options_groups_width(cfg: &dyn Settings, width: &Json) -> Res<bool> {
    let Some(new) = pynum::float_of(width).and_then(pynum::round_half_even) else {
        return Ok(false);
    };
    let new = new.clamp(0, OPTIONS_GROUPS_WIDTH_MAX);
    if new == options_groups_width(cfg)? {
        return Ok(false);
    }
    gremlin(cfg.set(
        SECTION,
        PANELS_GROUP,
        OPTIONS_GROUPS_WIDTH_KEY,
        Value::Int(new),
    ))?;
    Ok(true)
}

/// `reset_panels`: the side panels, the divider and Properties back to their defaults; the
/// Keyboard Shortcuts and Options windows' pins, the print area's frame, the group list width
/// and the favourites stay.
pub fn reset_panels(cfg: &dyn Settings) -> Res<()> {
    panels_ready(cfg)?;
    let stored = read(cfg, PANELS_GROUP, SIDE_PANELS_KEY)?;
    let kept: Map<String, Json> = stored
        .as_object()
        .map(|m| {
            m.iter()
                .filter(|(k, _)| {
                    RESET_KEEPS.contains(&k.as_str()) || FLOW_PANELS.contains(&k.as_str())
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default();
    gremlin(cfg.set(
        SECTION,
        PANELS_GROUP,
        SIDE_PANELS_KEY,
        Value::Json(Json::Object(kept)),
    ))?;
    gremlin(cfg.set(
        SECTION,
        PANELS_GROUP,
        PROPS_SPLIT_KEY,
        Value::Float(PROPS_SPLIT_DEFAULT),
    ))?;
    gremlin(cfg.set(
        SECTION,
        PANELS_GROUP,
        PROPS_SHOWN_KEY,
        Value::Bool(PROPS_SHOWN_DEFAULT),
    ))
}

/// Another editor's Reset Panels (16 S59): only these panels' entries go back to their
/// defaults; every other panel, and the divider and Properties, stay.
pub fn reset_side_panels(cfg: &dyn Settings, ids: &[&str]) -> Res<()> {
    panels_ready(cfg)?;
    let stored = read(cfg, PANELS_GROUP, SIDE_PANELS_KEY)?;
    let kept: Map<String, Json> = stored
        .as_object()
        .map(|m| {
            m.iter()
                .filter(|(k, _)| !ids.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default();
    gremlin(cfg.set(
        SECTION,
        PANELS_GROUP,
        SIDE_PANELS_KEY,
        Value::Json(Json::Object(kept)),
    ))
}

// --- saved styles ------------------------------------------------------------------------

fn s_str<'a>(s: &'a Json, key: &str) -> &'a str {
    s.get(key).and_then(Json::as_str).unwrap_or("")
}

/// `styles()`: the saved styles, by kind then lower-cased name (stable).
pub fn styles(cfg: &dyn Settings) -> Res<Vec<Json>> {
    register(cfg)?;
    let raw = read(cfg, "internal", "styles")?;
    let mut out: Vec<Json> = raw
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|s| {
            s.is_object()
                && s.get("kind")
                    .and_then(Json::as_str)
                    .is_some_and(|k| STYLE_KINDS.contains(&k))
                && {
                    let n = s.get("name");
                    pynum::truthy(n) && !gremlin_core::pytext::strip(&name_text(n)).is_empty()
                }
                && s.get("fields").is_some_and(Json::is_object)
        })
        .cloned()
        .collect();
    out.sort_by_cached_key(|s| {
        (
            s_str(s, "kind").to_owned(),
            gremlin_core::pytext::lower(&name_text(s.get("name"))),
        )
    });
    Ok(out)
}

/// `str(s.get("name") or "")`.
fn name_text(n: Option<&Json>) -> String {
    if pynum::truthy(n) {
        n.map_or_else(String::new, gremlin_core::py_repr::value_str)
    } else {
        String::new()
    }
}

fn store_styles(cfg: &dyn Settings, rows: Vec<Json>) -> Res<()> {
    register(cfg)?;
    gremlin(cfg.set(
        SECTION,
        "internal",
        "styles",
        Value::Json(Json::Array(rows)),
    ))
}

/// `save_style`: keeps a look under a name; one of the same name and kind is replaced.
pub fn save_style(cfg: &dyn Settings, name: &str, kind: &str, fields: &Json) -> Res<bool> {
    gremlin_core::module_file_io::begin_save();
    let clean = gremlin_core::pytext::strip(name);
    if clean.is_empty() || !STYLE_KINDS.contains(&kind) {
        return Ok(false);
    }
    if fields.as_object().is_none_or(Map::is_empty) {
        return Ok(false);
    }
    let mut rows: Vec<Json> = styles(cfg)?
        .into_iter()
        .filter(|s| !(s_str(s, "kind") == kind && s.get("name") == Some(&json!(clean))))
        .collect();
    rows.push(json!({"name": clean, "kind": kind, "fields": fields}));
    store_styles(cfg, rows)?;
    Ok(true)
}

pub fn delete_style(cfg: &dyn Settings, name: &str, kind: &str) -> Res<bool> {
    let rows = styles(cfg)?;
    let kept: Vec<Json> = rows
        .iter()
        .filter(|s| !(s_str(s, "kind") == kind && s.get("name") == Some(&json!(name))))
        .cloned()
        .collect();
    if kept.len() == rows.len() {
        return Ok(false);
    }
    store_styles(cfg, kept)?;
    Ok(true)
}

pub fn rename_style(cfg: &dyn Settings, name: &str, kind: &str, new_name: &str) -> Res<bool> {
    let clean = gremlin_core::pytext::strip(new_name).to_owned();
    let mut rows = styles(cfg)?;
    if clean.is_empty()
        || rows
            .iter()
            .any(|s| s_str(s, "kind") == kind && s.get("name") == Some(&json!(clean)))
    {
        return Ok(false);
    }
    for s in &mut rows {
        if s_str(s, "kind") == kind && s.get("name") == Some(&json!(name)) {
            s["name"] = json!(clean);
            store_styles(cfg, rows)?;
            return Ok(true);
        }
    }
    Ok(false)
}

// --- option values -----------------------------------------------------------------------

/// `_entry(key)`: the (group, name) an option has, by its QML name.
pub fn entry(key: &str) -> Option<(String, String)> {
    for o in options() {
        if key_of(o.name) == key {
            return Some((o.group.to_owned(), o.name.to_owned()));
        }
    }
    view_settings()
        .into_iter()
        .find(|o| o.name == key)
        .map(|o| (VIEW_GROUP.to_owned(), o.name.to_owned()))
}

/// `value(key)`: an option's current value by its QML name; `OptionError::NotFound` for an unknown one.
pub fn value(cfg: &dyn Settings, key: &str) -> Res<Json> {
    let (group, name) = entry(key).ok_or_else(|| OptionError::NotFound(key.to_owned()))?;
    if !cfg.exists(SECTION, &group, &name) {
        register(cfg)?;
    }
    read(cfg, &group, &name)
}

/// `set_value(key, new)`.
pub fn set_value(cfg: &dyn Settings, key: &str, new: &Json) -> Res<()> {
    let (group, name) = entry(key).ok_or_else(|| OptionError::NotFound(key.to_owned()))?;
    if !cfg.exists(SECTION, &group, &name) {
        register(cfg)?;
    }
    let kind = gremlin(cfg.data_type(SECTION, &group, &name))?;
    gremlin(cfg.set(SECTION, &group, &name, value_for(kind, new)))
}

/// The slot `DeviceMapOptions.set(key, value)`: an unknown key is ignored (false); the
/// background opacity is clamped to 0..1 (an unreadable number is ignored). True when the
/// model must then emit `configChanged`.
pub fn set_slot(cfg: &dyn Settings, key: &str, new: &Json) -> Res<bool> {
    if entry(key).is_none() {
        return Ok(false);
    }
    let mut new = new.clone();
    if key == "bm-bg-opacity" {
        let Some(f) = pynum::float_of(&new) else {
            return Ok(false);
        };
        // NaN stays NaN.
        let clamped = if f.is_nan() { f } else { f.clamp(0.0, 1.0) };
        new = serde_json::Number::from_f64(clamped).map_or(Json::Null, Json::Number);
    }
    set_value(cfg, key, &new)?;
    Ok(true)
}

/// `DeviceMapOptions.values`: every registered option by its QML name, in table order.
pub fn values(cfg: &dyn Settings) -> Vec<(String, Json)> {
    let mut out: Vec<(String, Json)> = Vec::new();
    let mut put = |key: String, v: Json| {
        if let Some(slot) = out.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = v;
        } else {
            out.push((key, v));
        }
    };
    for o in options() {
        if cfg.exists(SECTION, o.group, o.name) {
            if let Ok(v) = read(cfg, o.group, o.name) {
                put(key_of(o.name), v);
            }
        }
    }
    for o in view_settings() {
        if cfg.exists(SECTION, VIEW_GROUP, o.name) {
            if let Ok(v) = read(cfg, VIEW_GROUP, o.name) {
                put(o.name.to_owned(), v);
            }
        }
    }
    out
}

/// `DeviceMapOptions.groups`: [{key, title}] in order; `group_title` is the settings' own.
pub fn groups(group_title: &dyn Fn(&str) -> String) -> Vec<Json> {
    GROUPS
        .iter()
        .map(|g| {
            let title = GROUP_HEADINGS
                .iter()
                .find(|(k, _)| k == g)
                .map_or_else(|| group_title(g), |(_, t)| (*t).to_owned());
            json!({"key": g, "title": title})
        })
        .collect()
}

/// `DeviceMapOptions.entries`: every option for the Options pane, in (group, name) order.
pub fn entries(entry_title: &dyn Fn(&str) -> String) -> Vec<Json> {
    let mut rows = options();
    rows.sort_by_key(|o| {
        (
            GROUPS
                .iter()
                .position(|g| *g == o.group)
                .unwrap_or(usize::MAX),
            o.name,
        )
    });
    // A sub-option goes right after its parent (kept in name order among its siblings).
    let mut placed: Vec<&OptionDef> = Vec::with_capacity(rows.len());
    for o in rows.iter().filter(|o| o.parent.is_none()) {
        placed.push(o);
        placed.extend(
            rows.iter()
                .filter(|c| c.parent == Some(o.name) && c.group == o.group),
        );
    }
    placed
        .iter()
        .map(|o| {
            let key = key_of(o.name);
            let shown = match o.kind {
                PropertyType::Bool => "bool",
                PropertyType::Int => "int",
                PropertyType::Selection => "choice",
                _ if key.ends_with("-color") => "color",
                _ => "text",
            };
            let mut row = json!({
                "group": o.group,
                "key": key,
                "title": entry_title(o.name),
                "kind": shown,
                "description": o.description,
                "choices": o.properties.get("valid_options").cloned().unwrap_or_else(|| json!([])),
                "min": o.properties.get("min").cloned().unwrap_or_else(|| json!(0)),
                "max": o.properties.get("max").cloned().unwrap_or_else(|| json!(100_000)),
            });
            // Only a sub-option has the key: the QML name of its parent.
            if let (Some(p), Some(map)) = (o.parent, row.as_object_mut()) {
                map.insert("parent".to_owned(), json!(key_of(p)));
            }
            row
        })
        .collect()
}

/// `_get_pane_group`: the group last shown (the first when stored value is unknown).
pub fn pane_group(cfg: &dyn Settings) -> Res<String> {
    register_pane_group(cfg)?;
    let v = json_of(&gremlin(cfg.value(
        PANE_GROUP.0,
        PANE_GROUP.1,
        PANE_GROUP.2,
    ))?);
    let s = if pynum::truthy(Some(&v)) {
        gremlin_core::py_repr::value_str(&v)
    } else {
        String::new()
    };
    Ok(if GROUPS.contains(&s.as_str()) {
        s
    } else {
        GROUPS[0].to_owned()
    })
}

/// `_set_pane_group`: false (nothing set, no `changed`) for a group that does not exist.
pub fn set_pane_group(cfg: &dyn Settings, group: &str) -> Res<bool> {
    if !GROUPS.contains(&group) {
        return Ok(false);
    }
    register_pane_group(cfg)?;
    gremlin(cfg.set(
        PANE_GROUP.0,
        PANE_GROUP.1,
        PANE_GROUP.2,
        Value::Text(group.to_owned()),
    ))?;
    Ok(true)
}

/// The device the window was last on: `(name, guid)`, both empty when none was kept.
pub fn last_device(cfg: &dyn Settings) -> Res<(String, String)> {
    register_last_device(cfg)?;
    let v = json_of(&gremlin(cfg.value(
        LAST_DEVICE.0,
        LAST_DEVICE.1,
        LAST_DEVICE.2,
    ))?);
    let text = |k: &str| {
        v.get(k)
            .and_then(Json::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    Ok((text("name"), text("guid")))
}

/// Keeps the device the window is on; false when it is the one kept or has no name.
pub fn set_last_device(cfg: &dyn Settings, name: &str, guid: &str) -> Res<bool> {
    if name.is_empty() || last_device(cfg)? == (name.to_owned(), guid.to_owned()) {
        return Ok(false);
    }
    gremlin(cfg.set(
        LAST_DEVICE.0,
        LAST_DEVICE.1,
        LAST_DEVICE.2,
        Value::Json(json!({"name": name, "guid": guid})),
    ))?;
    Ok(true)
}

#[cfg(test)]
mod tests;
