// SPDX-License-Identifier: GPL-3.0-only

//! The action editors whose model is a table of properties over the action's fields: one
//! engine, one table per model (`MODELS`). Each row is a QML property with its notify signal
//! and the rule its setter follows in Python (`action_plugins/<tag>/model.py`). The few
//! slots that go beyond a property (Chain's sequences, Change Mode's target modes, Hat
//! Buttons' names) are [`SimpleEditor::call`]. Every edit also tells the program
//! (`ActionModel._report_edits`), so `emit` puts [`Effect::ActionsChanged`] before the
//! signal, as Python's slot order does.

use std::collections::BTreeMap;

use gremlin_actions::math::{
    clamp_curvature, clamp_output_range, sensitivity, GentleEnd, SensitivityShape,
};
use gremlin_core::py_repr::float_repr;

use super::{py_repr_str, Effect, Outcome, SlotError};

/// A field's value as the model reads and writes it. Equality is Python's: `1 == 1.0`.
#[derive(Clone, Debug)]
pub enum Val {
    F(f64),
    I(i64),
    S(String),
    B(bool),
    L(Vec<String>),
    /// Chain's `chain_sequences`: each sequence's action ids.
    LL(Vec<Vec<String>>),
}

impl PartialEq for Val {
    fn eq(&self, other: &Val) -> bool {
        match (self, other) {
            (Val::F(a), Val::F(b)) => a == b,
            (Val::I(a), Val::I(b)) => a == b,
            (Val::F(a), Val::I(b)) | (Val::I(b), Val::F(a)) => *a == *b as f64,
            (Val::S(a), Val::S(b)) => a == b,
            (Val::B(a), Val::B(b)) => a == b,
            (Val::L(a), Val::L(b)) => a == b,
            (Val::LL(a), Val::LL(b)) => a == b,
            _ => false,
        }
    }
}

impl Val {
    /// Python's `repr` of the value (the golden files' text).
    pub fn text(&self) -> String {
        match self {
            Val::F(v) => float_repr(*v),
            Val::I(v) => v.to_string(),
            Val::S(v) => py_repr_str(v),
            Val::B(v) => if *v { "True" } else { "False" }.to_owned(),
            Val::L(v) => format!(
                "[{}]",
                v.iter()
                    .map(|s| py_repr_str(s))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Val::LL(v) => format!(
                "[{}]",
                v.iter()
                    .map(|l| Val::L(l.clone()).text())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

/// What a lookup does with a name it does not know.
#[derive(Clone, Copy, Debug)]
pub enum Unknown {
    /// `GremlinError(message)`; `{value}` is the name.
    Error(&'static str),
    /// The default name, after a warning (`{value!r}` is the name's repr) when given.
    Default(&'static str, Option<&'static str>),
}

/// How a property's setter works.
#[derive(Clone, Copy, Debug)]
pub enum Rule {
    /// `if value != field: field = value; emit`.
    Plain,
    /// The same with `str(value)`: no difference for text.
    Str,
    /// Not one of these: `GremlinError(message)` ({value}); else plain.
    OneOf(&'static [&'static str], &'static str),
    /// Not one of these: ignored; else plain (Axis Sensitivity's shape).
    Guarded(&'static [&'static str]),
    /// An enum kept by name: `lookup(value)`, then compared with the current one.
    EnumLookup(&'static [&'static str], Unknown),
    /// Change Mode's type, an enum kept by name: the raw value is compared first; a new type
    /// resets the target modes (`ChangeModeData.change_type`).
    ChangeType(&'static [&'static str], &'static str),
    /// Axis Sensitivity's curvature: clamped to the nearest allowed whole number; the
    /// signal always goes out.
    Curvature,
    /// Axis Sensitivity's output range, the same.
    OutputRange,
    /// An enum kept by its lower-case stored name (`InputType.to_enum`, `AxisMode.to_enum`):
    /// the value is lower-cased first; an unknown one is `GremlinError(message)`.
    LowerEnum(&'static [&'static str], &'static str),
    /// Map to Xbox's trigger range: "upper", else "full".
    TriggerRange,
    /// Dual Axis Deadzone's inner limit: at most `outer - 0.01` (rounded to 4 places);
    /// the signal always goes out.
    InnerDeadzone,
    /// The outer limit: at least `inner + 0.01`; the signal always goes out.
    OuterDeadzone,
    /// Change Mode's target modes, replaced as a whole when they differ; the data checks the
    /// count for the type first.
    Modes,
    /// No setter.
    ReadOnly,
}

/// What a setter does after the notify signal.
#[derive(Clone, Copy, Debug)]
pub enum After {
    /// Another signal of the model, emitted at once.
    Signal(&'static str),
    /// `signal.inputItemChanged.emit(enumeration_index)`: the input's button redraws.
    Item,
}

/// One QML property.
#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub qml: &'static str,
    pub field: &'static str,
    pub signal: &'static str,
    pub rule: Rule,
    pub after: &'static [After],
}

const fn p(qml: &'static str, field: &'static str, signal: &'static str, rule: Rule) -> Prop {
    pa(qml, field, signal, rule, &[])
}

const fn pa(
    qml: &'static str,
    field: &'static str,
    signal: &'static str,
    rule: Rule,
    after: &'static [After],
) -> Prop {
    Prop {
        qml,
        field,
        signal,
        rule,
        after,
    }
}

/// One editor's table.
#[derive(Clone, Copy, Debug)]
pub struct ModelSpec {
    /// The action's tag with underscores (the plugin folder).
    pub name: &'static str,
    pub props: &'static [Prop],
    /// Notify signals of read-only properties that count as edits for the program.
    pub notifies: &'static [&'static str],
}

const INVALID_ACTIVATE_ON: &str = "Received invalid activateOn value {value}";
const SHAPES: &[&str] = &["center", "one-end"];
const GENTLE_ENDS: &[&str] = &["start", "end"];

/// Every table-driven editor.
/// Map to vJoy's `vjoy-hat-direction` (05 S185): not set (""), or one of the eight
/// directions as the profile stores them.
pub const VJOY_HAT_DIRECTIONS: &[&str] = &[
    "",
    "north",
    "north-east",
    "east",
    "south-east",
    "south",
    "south-west",
    "west",
    "north-west",
];

pub const MODELS: &[ModelSpec] = &[
    ModelSpec {
        name: "axis_delta",
        props: &[p(
            "changeThreshold",
            "change_threshold",
            "changed",
            Rule::Plain,
        )],
        notifies: &[],
    },
    ModelSpec {
        name: "smart_toggle",
        props: &[p("delay", "delay", "changed", Rule::Plain)],
        notifies: &[],
    },
    ModelSpec {
        name: "load_profile",
        props: &[p(
            "profile_filename",
            "profile_filename",
            "fileChanged",
            Rule::Str,
        )],
        notifies: &[],
    },
    ModelSpec {
        name: "description",
        props: &[p(
            "description",
            "description",
            "descriptionChanged",
            Rule::Str,
        )],
        notifies: &[],
    },
    ModelSpec {
        name: "pause_resume",
        props: &[p(
            "operation",
            "operation",
            "changed",
            Rule::EnumLookup(
                &["Pause", "Resume", "Toggle"],
                Unknown::Default(
                    "Pause",
                    Some("Pause and Resume: unknown operation {value!r}, using Pause"),
                ),
            ),
        )],
        notifies: &[],
    },
    ModelSpec {
        name: "split_axis",
        props: &[p(
            "splitValue",
            "split_value",
            "splitValueChanged",
            Rule::Plain,
        )],
        notifies: &[],
    },
    ModelSpec {
        name: "double_tap",
        props: &[
            p("threshold", "threshold", "thresholdChanged", Rule::Plain),
            p(
                "activateOn",
                "activate_on",
                "activateOnChanged",
                Rule::OneOf(&["exclusive", "combined"], INVALID_ACTIVATE_ON),
            ),
        ],
        notifies: &[],
    },
    ModelSpec {
        name: "tempo",
        props: &[
            p("threshold", "threshold", "thresholdChanged", Rule::Plain),
            p(
                "activateOn",
                "activate_on",
                "activateOnChanged",
                Rule::OneOf(&["press", "release"], INVALID_ACTIVATE_ON),
            ),
        ],
        notifies: &[],
    },
    ModelSpec {
        name: "play_sound",
        props: &[
            p(
                "soundFilename",
                "sound_filename",
                "soundFilenameChanged",
                Rule::Str,
            ),
            p(
                "soundVolume",
                "sound_volume",
                "soundVolumeChanged",
                Rule::Plain,
            ),
        ],
        notifies: &[],
    },
    ModelSpec {
        name: "run_command",
        props: &[
            p("executable", "executable", "executableChanged", Rule::Str),
            p("arguments", "arguments", "argumentsChanged", Rule::Str),
        ],
        notifies: &[],
    },
    ModelSpec {
        name: "text_to_speech",
        props: &[
            p("text", "text", "textChanged", Rule::Plain),
            p("queueMode", "queue_mode", "queueModeChanged", Rule::Plain),
            p(
                "playbackRate",
                "playback_rate",
                "playbackRateChanged",
                Rule::Plain,
            ),
            p(
                "playbackVolume",
                "playback_volume",
                "playbackVolumeChanged",
                Rule::Plain,
            ),
            p(
                "playbackPitch",
                "playback_pitch",
                "playbackPitchChanged",
                Rule::Plain,
            ),
        ],
        notifies: &[],
    },
    ModelSpec {
        name: "map_to_mouse",
        props: &[
            p(
                "mode",
                "mode",
                "changed",
                Rule::EnumLookup(
                    &["Button", "Motion"],
                    Unknown::Error("Unknown MapToMouseMode: {value}"),
                ),
            ),
            p("button", "button", "changed", Rule::ReadOnly),
            p("direction", "direction", "changed", Rule::Plain),
            p("minSpeed", "min_speed", "changed", Rule::Plain),
            p("maxSpeed", "max_speed", "changed", Rule::Plain),
            p(
                "timeToMaxSpeed",
                "time_to_max_speed",
                "changed",
                Rule::Plain,
            ),
        ],
        notifies: &[],
    },
    ModelSpec {
        name: "axis_sensitivity",
        props: &[
            p("shape", "shape", "changed", Rule::Guarded(SHAPES)),
            p(
                "gentleEnd",
                "gentle_end",
                "changed",
                Rule::Guarded(GENTLE_ENDS),
            ),
            p("curvature", "curvature", "changed", Rule::Curvature),
            p("outputRange", "output_range", "changed", Rule::OutputRange),
        ],
        notifies: &[],
    },
    ModelSpec {
        name: "dual_axis_deadzone",
        props: &[
            p(
                "innerDeadzone",
                "inner_deadzone",
                "modelChanged",
                Rule::InnerDeadzone,
            ),
            p("label", "label", "modelChanged", Rule::Plain),
            p(
                "outerDeadzone",
                "outer_deadzone",
                "modelChanged",
                Rule::OuterDeadzone,
            ),
        ],
        notifies: &[],
    },
    ModelSpec {
        name: "change_mode",
        props: &[
            p(
                "changeType",
                "change_type",
                "modelChanged",
                Rule::ChangeType(
                    &["Switch", "Cycle", "Previous", "Unwind", "Temporary"],
                    "Switch",
                ),
            ),
            p("targetModes", "target_modes", "modelChanged", Rule::Modes),
        ],
        notifies: &[],
    },
    ModelSpec {
        name: "chain",
        props: &[
            p("timeout", "timeout", "changed", Rule::Plain),
            p("chainCount", "chain_sequences", "changed", Rule::ReadOnly),
        ],
        notifies: &[],
    },
    ModelSpec {
        name: "hat_buttons",
        props: &[p("buttonCount", "button_count", "changed", Rule::ReadOnly)],
        notifies: &[],
    },
    ModelSpec {
        name: "map_to_vjoy",
        props: &[
            pa(
                "vjoyDeviceId",
                "vjoy_device_id",
                "vjoyDeviceIdChanged",
                Rule::Plain,
                &[After::Item],
            ),
            pa(
                "vjoyInputId",
                "vjoy_input_id",
                "vjoyInputIdChanged",
                Rule::Plain,
                &[After::Item],
            ),
            pa(
                "vjoyInputType",
                "vjoy_input_type",
                "inputTypeChanged",
                Rule::LowerEnum(
                    &[
                        "axis",
                        "button",
                        "hat",
                        "key",
                        "mouse",
                        "virtual-button",
                        "invalid",
                    ],
                    "Invalid type in lookup",
                ),
                &[After::Item],
            ),
            p(
                "axisMode",
                "axis_mode",
                "axisModeChanged",
                Rule::LowerEnum(&["absolute", "relative"], "Invalid AxisMode in lookup"),
            ),
            p(
                "axisScaling",
                "axis_scaling",
                "axisScalingChanged",
                Rule::Plain,
            ),
            p(
                "buttonInverted",
                "button_inverted",
                "buttonInvertedChanged",
                Rule::Plain,
            ),
            // 05 S185: a hat output's direction from a button; "" not set.
            p(
                "vjoyHatDirection",
                "vjoy_hat_direction",
                "vjoyHatDirectionChanged",
                Rule::OneOf(VJOY_HAT_DIRECTIONS, "Invalid HatDirection in lookup"),
            ),
            // 05 S186: an Absolute axis output's end from a button; "" not set.
            p(
                "axisButtonEnd",
                "axis_button_end",
                "axisButtonEndChanged",
                Rule::OneOf(&["", "upper", "lower"], "Invalid axis end '{value}'"),
            ),
        ],
        notifies: &[],
    },
    ModelSpec {
        name: "map_to_xbox",
        props: &[
            pa(
                "xboxDeviceId",
                "xbox_device_id",
                "xboxDeviceIdChanged",
                Rule::Plain,
                &[
                    After::Signal("targetChoicesChanged"),
                    After::Signal("cantSendTextChanged"),
                    After::Item,
                ],
            ),
            pa(
                "buttonInverted",
                "button_inverted",
                "buttonInvertedChanged",
                Rule::Plain,
                &[After::Item],
            ),
            pa(
                "triggerRange",
                "trigger_range",
                "triggerRangeChanged",
                Rule::TriggerRange,
                &[After::Item],
            ),
        ],
        // targetChoices notifies with targetChoicesChanged; cantSendText is display-only.
        notifies: &["targetChoicesChanged"],
    },
    ModelSpec {
        name: "merge_axis",
        props: &[
            p("label", "label", "modelChanged", Rule::Plain),
            p(
                "operation",
                "operation",
                "modelChanged",
                Rule::LowerEnum(
                    &[
                        "average",
                        "minimum",
                        "maximum",
                        "sum",
                        "bidirectional",
                        "closest-to-center",
                        "maximum-deflection",
                    ],
                    "MergeOperation: invalid value in lookup '{value}'",
                ),
            ),
        ],
        notifies: &[],
    },
    ModelSpec {
        name: "map_to_logical_device",
        props: &[
            p(
                "logicalInputType",
                "logical_input_type",
                "logicalInputIdentifierChanged",
                Rule::ReadOnly,
            ),
            p(
                "axisMode",
                "axis_mode",
                "axisModeChanged",
                Rule::LowerEnum(&["absolute", "relative"], "Invalid AxisMode in lookup"),
            ),
            p(
                "axisScaling",
                "axis_scaling",
                "axisScalingChanged",
                Rule::Plain,
            ),
            p(
                "buttonInverted",
                "button_inverted",
                "buttonInvertedChanged",
                Rule::Plain,
            ),
        ],
        notifies: &[],
    },
    ModelSpec {
        name: "root",
        props: &[],
        notifies: &[],
    },
];

/// Fields a model's rules read or write beyond its properties' (read from Python with
/// them: Map to Logical Device compares the control's number).
pub fn rule_fields(name: &str) -> &'static [&'static str] {
    match name {
        "map_to_logical_device" => &["logical_input_id"],
        _ => &[],
    }
}

/// The spec of a model by plugin name.
pub fn spec_of(name: &str) -> Option<&'static ModelSpec> {
    MODELS.iter().find(|m| m.name == name)
}

/// Merge Axis's `operationList`: (shown name, stored name), in the order the editor shows
/// them (sorted by the shown name).
pub const MERGE_OPERATIONS: [(&str, &str); 7] = [
    ("Average", "average"),
    ("Bidirectional", "bidirectional"),
    ("Closest to Center", "closest-to-center"),
    ("Maximum", "maximum"),
    ("Maximum Deflection", "maximum-deflection"),
    ("Minimum", "minimum"),
    ("Sum", "sum"),
];

/// Dual Axis Deadzone's `_MIN_GAP`.
const MIN_GAP: f64 = 0.01;

/// Python's `round(value, 4)`.
fn round4(value: f64) -> f64 {
    format!("{value:.4}").parse().unwrap_or(value)
}

/// Hat Buttons' `name_lookup`.
fn hat_name(count: i64, index: i64) -> Option<&'static str> {
    Some(match (count, index) {
        (4, 0) | (8, 0) => "North",
        (4, 1) => "East",
        (4, 2) => "South",
        (4, 3) => "West",
        (8, 1) => "North-East",
        (8, 2) => "East",
        (8, 3) => "South-East",
        (8, 4) => "South",
        (8, 5) => "South-West",
        (8, 6) => "West",
        (8, 7) => "North-West",
        _ => return None,
    })
}

/// One editor over its action's fields.
pub struct SimpleEditor {
    spec: &'static ModelSpec,
    data: BTreeMap<String, Val>,
    /// `shared_state.current_profile.modes.first_mode` (Change Mode's "add").
    pub first_mode: String,
    /// The binding's input item's enumeration index (`inputItemChanged`'s argument).
    pub enumeration_index: i64,
    /// Fields whose list Python changed in place (the same list object kept).
    in_place: Vec<String>,
    out: Vec<Effect>,
}

fn f(v: &Val) -> f64 {
    match v {
        Val::F(x) => *x,
        Val::I(x) => *x as f64,
        _ => f64::NAN,
    }
}

fn s(v: &Val) -> String {
    match v {
        Val::S(x) => x.clone(),
        other => other.text(),
    }
}

impl SimpleEditor {
    pub fn new(spec: &'static ModelSpec, data: BTreeMap<String, Val>) -> Self {
        SimpleEditor {
            spec,
            data,
            first_mode: String::new(),
            enumeration_index: 0,
            in_place: Vec::new(),
            out: Vec::new(),
        }
    }

    pub fn data(&self) -> &BTreeMap<String, Val> {
        &self.data
    }

    /// The fields whose list the last calls changed in place (Python kept the list object:
    /// a write-back changes the data's own list, which counts no edit by itself).
    pub fn in_place_fields(&self) -> &[String] {
        &self.in_place
    }

    /// The editor's table.
    pub fn spec(&self) -> &'static ModelSpec {
        self.spec
    }

    fn run<T>(&mut self, body: impl FnOnce(&mut Self) -> Result<T, SlotError>) -> Outcome<T> {
        self.out.clear();
        let result = body(self);
        if let Err(SlotError {
            logged: Some(message),
            ..
        }) = &result
        {
            self.out.push(Effect::Log("ERROR", message.clone()));
        }
        Outcome {
            effects: std::mem::take(&mut self.out),
            result,
        }
    }

    /// A signal as Python delivers it: the program's notice first (the signal notifies a
    /// property), then whoever listens.
    /// A property's notify signal, then what its setter does after it.
    fn emit_prop(&mut self, prop: Prop) {
        self.emit(prop.signal);
        for after in prop.after {
            match after {
                After::Signal(name) => self.emit(name),
                After::Item => self.out.push(Effect::ItemChanged(self.enumeration_index)),
            }
        }
    }

    fn emit(&mut self, signal: &'static str) {
        if self.spec.props.iter().any(|p| p.signal == signal)
            || self.spec.notifies.contains(&signal)
        {
            self.out.push(Effect::ActionsChanged);
        }
        // Map to Logical Device's control picker follows the identifier (connected in the
        // model's constructor, before any listener).
        if self.spec.name == "map_to_logical_device" && signal == "logicalInputIdentifierChanged" {
            self.out.push(Effect::Signal("picker.changed"));
        }
        self.out.push(Effect::Signal(signal));
    }

    fn prop(&self, qml: &str) -> Option<Prop> {
        self.spec.props.iter().copied().find(|p| p.qml == qml)
    }

    /// A property's value as QML reads it (Chain's count is the number of sequences).
    pub fn get(&self, qml: &str) -> Option<Val> {
        let prop = self.prop(qml)?;
        let value = self.data.get(prop.field)?.clone();
        Some(match (qml, value) {
            ("chainCount", Val::LL(l)) => Val::I(l.len() as i64),
            // `MouseButton.to_string`: the shown name of the button kept by enum name.
            ("button", Val::S(name)) => Val::S(
                match name.as_str() {
                    "WheelUp" => "Wheel Up",
                    "WheelDown" => "Wheel Down",
                    other => other,
                }
                .to_owned(),
            ),
            (_, v) => v,
        })
    }

    /// `model.<qml> = value`.
    pub fn set(&mut self, qml: &str, value: Val) -> Outcome {
        self.run(|e| {
            let Some(prop) = e.prop(qml) else {
                return Err(SlotError::new(
                    "AttributeError",
                    format!("property {qml} can't be set"),
                ));
            };
            e.apply(prop, value)
        })
    }

    /// Axis Sensitivity's `graphValues`: the output at x = -1..1 in 101 steps.
    pub fn graph_values(&self) -> Vec<f64> {
        const SAMPLES: i32 = 101;
        let curvature = f(&self.current("curvature"));
        let range = f(&self.current("output_range"));
        let shape = if s(&self.current("shape")) == "one-end" {
            SensitivityShape::OneEnd
        } else {
            SensitivityShape::Center
        };
        let end = if s(&self.current("gentle_end")) == "end" {
            GentleEnd::End
        } else {
            GentleEnd::Start
        };
        let last = f64::from(SAMPLES - 1);
        (0..SAMPLES)
            .map(|i| {
                sensitivity(
                    -1.0 + 2.0 * f64::from(i) / last,
                    curvature,
                    range,
                    shape,
                    end,
                )
            })
            .collect()
    }

    /// Every data field is an `EditNoted` attribute: setting one to another value than it
    /// has is a counted edit (`gremlin.edits`), before whatever signal follows.
    /// A list the data owns, changed in place by the model: no attribute is set, so no edit
    /// is counted (Chain notes its own with `note_edit()`).
    fn put_in_place(&mut self, field: &str, value: Val) {
        if !self.in_place.iter().any(|f| f == field) {
            self.in_place.push(field.to_owned());
        }
        self.data.insert(field.to_owned(), value);
    }

    fn set_field(&mut self, field: &str, value: Val) {
        // A NaN set over a NaN is the same float object in the golden's generator, so
        // Python's `old is value` check sees no edit; `NaN != NaN` alone would.
        let nan_over_nan =
            |old: &Val| matches!((old, &value), (Val::F(a), Val::F(b)) if a.is_nan() && b.is_nan());
        if self
            .data
            .get(field)
            .is_some_and(|old| *old != value && !nan_over_nan(old))
        {
            self.out.push(Effect::EditNoted);
        }
        self.data.insert(field.to_owned(), value);
    }

    fn current(&self, field: &str) -> Val {
        self.data
            .get(field)
            .cloned()
            .unwrap_or(Val::S(String::new()))
    }

    fn apply(&mut self, prop: Prop, value: Val) -> Result<(), SlotError> {
        let field = prop.field;
        match prop.rule {
            Rule::ReadOnly => {
                return Err(SlotError::new(
                    "AttributeError",
                    format!("property '{}' of object has no setter", prop.qml),
                ))
            }
            Rule::Plain | Rule::Str => {
                let value = if matches!(prop.rule, Rule::Str) {
                    Val::S(s(&value))
                } else {
                    value
                };
                if value != self.current(field) {
                    self.set_field(field, value);
                    self.emit_prop(prop);
                }
            }
            Rule::OneOf(allowed, message) => {
                let name = s(&value);
                if !allowed.contains(&name.as_str()) {
                    return Err(SlotError::gremlin(message.replace("{value}", &name)));
                }
                if value != self.current(field) {
                    self.set_field(field, value);
                    self.emit_prop(prop);
                }
            }
            Rule::Guarded(allowed) => {
                let name = s(&value);
                if allowed.contains(&name.as_str()) && value != self.current(field) {
                    self.set_field(field, value);
                    self.emit_prop(prop);
                }
            }
            Rule::EnumLookup(names, unknown) => {
                let name = s(&value);
                let found = if names.contains(&name.as_str()) {
                    name
                } else {
                    match unknown {
                        Unknown::Error(message) => {
                            return Err(SlotError::gremlin(message.replace("{value}", &name)))
                        }
                        Unknown::Default(default, warning) => {
                            if let Some(text) = warning {
                                let repr = py_repr_str(&name);
                                self.out
                                    .push(Effect::Log("WARNING", text.replace("{value!r}", &repr)));
                            }
                            default.to_owned()
                        }
                    }
                };
                if Val::S(found.clone()) != self.current(field) {
                    self.set_field(field, Val::S(found));
                    self.emit_prop(prop);
                }
            }
            Rule::ChangeType(names, default) => {
                let name = s(&value);
                if Val::S(name.clone()) != self.current(field) {
                    let found = if names.contains(&name.as_str()) {
                        name
                    } else {
                        default.to_owned()
                    };
                    if Val::S(found.clone()) != self.current(field) {
                        // `ChangeModeData.change_type`: the modes follow the type.
                        let modes = match found.as_str() {
                            "Switch" | "Temporary" => vec![self.first_mode.clone()],
                            _ => Vec::new(),
                        };
                        self.set_field("target_modes", Val::L(modes));
                    }
                    self.set_field(field, Val::S(found));
                    self.emit_prop(prop);
                }
            }
            Rule::Modes => {
                if value != self.current(field) {
                    let Val::L(modes) = &value else {
                        return Ok(());
                    };
                    self.check_modes(modes.len())?;
                    self.set_field(field, value);
                    self.emit_prop(prop);
                }
            }
            Rule::LowerEnum(names, message) => {
                let lowered = s(&value).to_lowercase();
                if !names.contains(&lowered.as_str()) {
                    return Err(SlotError::gremlin(message.replace("{value}", &lowered)));
                }
                if Val::S(lowered.clone()) != self.current(field) {
                    self.set_field(field, Val::S(lowered));
                    self.emit_prop(prop);
                }
            }
            Rule::TriggerRange => {
                let kept = if s(&value) == "upper" {
                    "upper"
                } else {
                    "full"
                };
                if Val::S(kept.to_owned()) != self.current(field) {
                    self.set_field(field, Val::S(kept.to_owned()));
                    self.emit_prop(prop);
                }
            }
            Rule::Curvature | Rule::OutputRange => {
                let clamped = if matches!(prop.rule, Rule::Curvature) {
                    clamp_curvature(f(&value))
                } else {
                    clamp_output_range(f(&value))
                };
                if Val::I(clamped) != self.current(field) {
                    self.set_field(field, Val::I(clamped));
                }
                self.emit_prop(prop);
            }
            Rule::InnerDeadzone => {
                let outer = f(&self.current("outer_deadzone"));
                let limit = round4(outer - MIN_GAP);
                let mut v = f(&value);
                if limit < v {
                    v = limit;
                }
                if Val::F(v) != self.current(field) {
                    self.set_field(field, Val::F(v));
                }
                self.emit_prop(prop);
            }
            Rule::OuterDeadzone => {
                let inner = f(&self.current("inner_deadzone"));
                let limit = round4(inner + MIN_GAP);
                let mut v = f(&value);
                if limit > v {
                    v = limit;
                }
                if Val::F(v) != self.current(field) {
                    self.set_field(field, Val::F(v));
                }
                self.emit_prop(prop);
            }
        }
        Ok(())
    }

    /// A slot beyond the properties; the result is the slot's return value.
    pub fn call(&mut self, slot: &str, args: &[Val]) -> Outcome<Option<Val>> {
        let index = |n: usize| match args.get(n) {
            Some(Val::I(i)) => *i,
            _ => 0,
        };
        self.run(|e| match (e.spec.name, slot) {
            ("chain", "addSequence") => {
                let mut seqs = e.sequences();
                seqs.push(Vec::new());
                e.put_in_place("chain_sequences", Val::LL(seqs));
                e.out.push(Effect::NoteEdit);
                e.emit("changed");
                Ok(None)
            }
            ("chain", "removeSequence") => {
                let i = index(0);
                let mut seqs = e.sequences();
                if i < 0 || i as usize >= seqs.len() {
                    return Err(SlotError::gremlin(format!(
                        "Index {i} invalid as chain container"
                    )));
                }
                let removed = seqs.remove(i as usize);
                e.put_in_place("chain_sequences", Val::LL(seqs));
                e.out.push(Effect::NoteEdit);
                e.out.push(Effect::Backend("library.release", removed.join(",")));
                e.emit("changed");
                e.out.push(Effect::Backend("binding.sync_data", String::new()));
                Ok(None)
            }
            ("change_mode", "addTargetMode") => {
                let mut modes = e.modes();
                modes.push(e.first_mode.clone());
                // The list is the data's own: the change stays when the setter refuses it.
                e.put_in_place("target_modes", Val::L(modes.clone()));
                e.check_modes(modes.len())?;
                // The same list set back on the data: a counted edit once the setter agrees.
                e.out.push(Effect::EditNoted);
                e.emit("modelChanged");
                Ok(None)
            }
            ("change_mode", "deleteTargetMode") => {
                let i = index(0);
                let mut modes = e.modes();
                if i >= modes.len() as i64 {
                    return Err(SlotError::gremlin(format!(
                        "Attempting to remove mode at index {i} when only {} entries exist.",
                        modes.len()
                    )));
                }
                // Python's `del modes[i]`: a negative index counts from the end.
                let at = if i < 0 { i + modes.len() as i64 } else { i };
                if at < 0 {
                    return Err(SlotError::new(
                        "IndexError",
                        "list assignment index out of range",
                    ));
                }
                modes.remove(at as usize);
                e.put_in_place("target_modes", Val::L(modes.clone()));
                e.check_modes(modes.len())?;
                e.out.push(Effect::EditNoted);
                e.emit("modelChanged");
                Ok(None)
            }
            ("change_mode", "setTargetMode") => {
                let mode = match args.first() {
                    Some(v) => s(v),
                    None => String::new(),
                };
                let i = index(1);
                let mut modes = e.modes();
                if i >= modes.len() as i64 {
                    return Err(SlotError::gremlin(format!(
                        "Attempting to change the value of mode at index {i} when only {} entries exist.",
                        modes.len()
                    )));
                }
                let at = if i < 0 { i + modes.len() as i64 } else { i };
                if at < 0 {
                    return Err(SlotError::index_text("list index out of range"));
                }
                if modes[at as usize] != mode {
                    modes[at as usize] = mode;
                    e.put_in_place("target_modes", Val::L(modes.clone()));
                    e.check_modes(modes.len())?;
                    e.out.push(Effect::EditNoted);
                    e.emit("modelChanged");
                }
                Ok(None)
            }
            ("map_to_mouse", "updateInputs") => {
                // The recorded mouse buttons (by enum name): only the first is kept; none
                // (Esc held) keeps the current one.
                if let Some(Val::L(names)) = args.first() {
                    if let Some(first) = names.first() {
                        e.set_field("button", Val::S(first.clone()));
                        e.emit("changed");
                    }
                }
                Ok(None)
            }
            ("map_to_logical_device", "setLogicalInputIdentifier") => {
                // `logicalInputIdentifier = InputIdentifier(logical device, type, id)`.
                let kind = match args.first() {
                    Some(v) => s(v),
                    None => String::new(),
                };
                let id = index(1);
                let same = Val::S(kind.clone()) == e.current("logical_input_type")
                    && Val::I(id) == e.current("logical_input_id");
                if !same {
                    e.set_field("logical_input_id", Val::I(id));
                    e.set_field("logical_input_type", Val::S(kind));
                    e.emit("logicalInputIdentifierChanged");
                }
                Ok(None)
            }
            ("hat_buttons", "buttonName") => {
                let count = match e.current("button_count") {
                    Val::I(c) => c,
                    _ => 0,
                };
                let i = index(0);
                match hat_name(count, i) {
                    Some(name) => Ok(Some(Val::S(name.to_owned()))),
                    None => {
                        e.out.push(Effect::Log(
                            "WARNING",
                            format!("Invalid button name lookup in HatButtons: ({count}, {i})"),
                        ));
                        Err(SlotError::new("KeyError", format!("({count}, {i})")))
                    }
                }
            }
            _ => Err(SlotError::new(
                "AttributeError",
                format!("no slot {slot} on {}", e.spec.name),
            )),
        })
    }

    /// `ChangeModeData.target_modes` setter's check of the number of modes.
    fn check_modes(&self, count: usize) -> Result<(), SlotError> {
        let kind = s(&self.current("change_type"));
        if count > 0 && (kind == "Previous" || kind == "Unwind") {
            return Err(SlotError::gremlin("Too many modes for change type"));
        }
        if count != 1 && (kind == "Switch" || kind == "Temporary") {
            return Err(SlotError::gremlin(
                "Incorrect number of modes for change type",
            ));
        }
        Ok(())
    }

    fn sequences(&self) -> Vec<Vec<String>> {
        match self.data.get("chain_sequences") {
            Some(Val::LL(l)) => l.clone(),
            _ => Vec::new(),
        }
    }

    fn modes(&self) -> Vec<String> {
        match self.data.get("target_modes") {
            Some(Val::L(l)) => l.clone(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
