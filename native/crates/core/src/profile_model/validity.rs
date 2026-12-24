// SPDX-License-Identifier: GPL-3.0-only

//! What makes a library action unfinished (its validity and its feedback): the rules live
//! with the action types, in the actions crate, which
//! registers them here the way it registers builders with the `ActionFactory`. The core
//! only asks: [`ActionRules::errors`] gives the error messages of one action's data
//! (Warnings never make an action invalid, so they are not asked for).

use std::collections::HashMap;
use std::fmt;

use crate::device_zip::OscResolved;
use crate::event::InputType;
use crate::keys::Key;
use crate::profile_xml::Element;

/// The error messages of one action's XML data, first error first; empty: finished.
pub type ValidityRule = fn(&Element) -> Vec<String>;

/// One action type's rule, with the name shown for it (used by the "<action>: <first error>" text
/// of a save that leaves actions out).
#[derive(Clone, Copy)]
struct Entry {
    name: &'static str,
    rule: ValidityRule,
}

/// What a new action's defaults take from the rest of the program (the OSC file, the
/// Logical Device, the vJoy devices).
#[derive(Debug, Clone, Default)]
pub struct CreateEnv {
    /// OSC's first target (id, name); None: the reply target.
    pub osc_target: Option<(String, String)>,
    /// The Logical Device's first control of the type: (number, uid); None: number 1 and a
    /// new uid.
    pub logical_first: Option<(i64, String)>,
    /// The first vJoy output device and its first axis number; None: no vJoy output, and a
    /// Map to vJoy can't be created (`MapToVjoyData.can_create`).
    pub vjoy_first: Option<(i64, Option<i64>)>,
    /// Options > Action defaults (`Configuration().value("action", <tag>, ..)`): None reads as
    /// the setting's own default.
    pub defaults: ActionDefaults,
}

/// The Options > Action defaults a new action starts from.
#[derive(Debug, Clone, Copy, Default)]
pub struct ActionDefaults {
    /// `action/axis-delta/threshold`.
    pub axis_delta_threshold: Option<f64>,
    /// `action/double-tap/duration`.
    pub double_tap_duration: Option<f64>,
    /// `action/tempo/duration`.
    pub tempo_duration: Option<f64>,
    /// `action/smart-toggle/duration`.
    pub smart_toggle_duration: Option<f64>,
}

/// What a template gets to make a new action.
pub struct CreateCtx<'a> {
    /// The shown name of the action type: the new action's label.
    pub name: &'static str,
    pub behavior: InputType,
    /// The profile's first mode (Change Mode's first target).
    pub first_mode: &'a str,
    pub env: &'a CreateEnv,
    new_id: &'a mut dyn FnMut() -> String,
}

impl<'a> CreateCtx<'a> {
    pub fn new(
        name: &'static str,
        behavior: InputType,
        first_mode: &'a str,
        env: &'a CreateEnv,
        new_id: &'a mut dyn FnMut() -> String,
    ) -> Self {
        Self {
            name,
            behavior,
            first_mode,
            env,
            new_id,
        }
    }

    /// A new id, drawn at the points the plugin draws it.
    pub fn next_id(&mut self) -> String {
        (self.new_id)()
    }
}

/// What a [`WriteHook`] reads outside the action: the live files and the keyboard layout
/// that reading and writing an action ask (the Logical Device, OSC's file, `keyboard`).
/// Every answer defaults to "nothing there" (an empty Logical Device and OSC file, and no
/// key: `keyboard.key_from_code` raises).
pub trait WriteEnv {
    /// `LogicalDevice().identifier_of_uid(uid)`: the control's current (type word, number).
    fn logical_identifier_of_uid(&self, _uid: &str) -> Option<(String, i64)> {
        None
    }
    /// `LogicalDevice().uid_of(type, number)`.
    fn logical_uid_of(&self, _kind: &str, _number: i64) -> Option<String> {
        None
    }
    /// `osc_persist.resolve_osc_reference(uid, type, number)`.
    fn osc_resolve(&self, _uid: Option<&str>, _kind: &str, _number: i64) -> OscResolved {
        OscResolved::default()
    }
    /// The name of the OSC target with this id (`send_osc._name_of(id, _targets())`);
    /// None when the id is not a target.
    fn osc_target_name(&self, _id: &str) -> Option<String> {
        None
    }
    /// `keyboard.key_from_code(scan_code, is_extended)`; None when it raises.
    fn key_from_code(&self, _scan_code: u32, _is_extended: bool) -> Option<Key> {
        None
    }
    /// `keyboard.key_from_name(name)`; None when it raises.
    fn key_from_name(&self, _name: &str) -> Option<Key> {
        None
    }
}

/// A [`WriteEnv`] that has nothing: the defaults.
pub struct NoWriteEnv;

impl WriteEnv for NoWriteEnv {}

/// What a [`WriteHook`] may ask about the library the action is in (a missing child fails the
/// action's load) and the
/// world around it.
pub struct WriteCtx<'a> {
    pub env: &'a dyn WriteEnv,
}

/// What [`ActionRules::write`] makes of an action.
#[derive(Debug, Clone, PartialEq)]
pub enum Written {
    /// No writer is registered for the type: the caller keeps the XML as it is.
    Unknown,
    /// The action is left out: it is unfinished (its rule finds an error, 08 S124).
    Dropped,
    /// A finished action of a known kind whose settings can't be read or written (its load
    /// fails, or its `action-label` or `activation-mode` is missing or bad): no node is
    /// written, and the caller keeps its XML exactly as it is (16 S5), as for an unknown kind.
    Unreadable,
    /// The action written: the node, `action-label` and `activation-mode`
    /// last.
    Node(Element),
}

/// An action type's write hook: what reading and then writing make of the
/// action's XML (the node before `action-label` and `activation-mode`, which
/// [`ActionRules::write`] adds). `None`: it could not be loaded or written.
pub type WriteHook = fn(&Element, &WriteCtx<'_>) -> Option<Element>;

/// Makes a new action of one type with its defaults; None: it can't be created here.
/// The template draws its ids itself, in the order the old program drew them.
pub type Template = fn(&mut CreateCtx<'_>) -> Option<Element>;

/// The rules by action tag (the `type` attribute). A tag without a rule is finished (an
/// unknown action only has a warning).
#[derive(Clone, Default)]
pub struct ActionRules {
    entries: HashMap<String, Entry>,
    templates: HashMap<String, Template>,
    writers: HashMap<String, WriteHook>,
}

impl fmt::Debug for ActionRules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut tags: Vec<&String> = self.entries.keys().collect();
        tags.sort();
        f.debug_struct("ActionRules").field("tags", &tags).finish()
    }
}

impl ActionRules {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers how an action of `tag` writes itself.
    pub fn register_writer(&mut self, tag: &str, hook: WriteHook) {
        self.writers.insert(tag.to_owned(), hook);
    }

    /// The tags with a write hook, sorted.
    pub fn writer_tags(&self) -> Vec<&str> {
        let mut tags: Vec<&str> = self.writers.keys().map(String::as_str).collect();
        tags.sort_unstable();
        tags
    }

    /// The XML the action this XML loads as writes.
    pub fn write(&self, action: &Element, ctx: &WriteCtx<'_>) -> Written {
        let Some(hook) = action.attribute("type").and_then(|t| self.writers.get(t)) else {
            return Written::Unknown;
        };
        if !self.is_valid(action) {
            return Written::Dropped;
        }
        // A finished box whose settings can't be read is kept as written, never dropped (16 S5).
        let Some(mut node) = hook(action, ctx) else {
            return Written::Unreadable;
        };
        // `AbstractActionData.from_xml` reads both first (a missing or bad one fails the
        // load), `to_xml` appends them last.
        let Some(label) = crate::action_write::read_string(action, "action-label") else {
            return Written::Unreadable;
        };
        let Some(mode) = crate::action_write::read_activation_mode(action) else {
            return Written::Unreadable;
        };
        node.children.push(crate::profile_xml::Node::Element(
            crate::action_write::property_node("string", "action-label", &label),
        ));
        node.children.push(crate::profile_xml::Node::Element(
            crate::action_write::property_node("activation-mode", "activation-mode", mode),
        ));
        // The box's place, connections and lane come last, once for every kind (3.1: after the
        // settings, label and mode), so a hook writes settings only.
        let mut written = crate::flow::with_settings(action, &node);
        written.attributes = node.attributes;
        Written::Node(written)
    }

    /// A finished box of a known kind whose settings its write hook can't load (16 S5): what
    /// Health lists and the Binding Flow Editor marks. Only the settings count: the hook reads
    /// the box under a well-formed id (the Run takes any id), and a box missing only its
    /// `action-label` or `activation-mode` is not one ([`Self::write`] still keeps it as
    /// written).
    pub fn settings_unreadable(&self, action: &Element, ctx: &WriteCtx<'_>) -> bool {
        let Some(hook) = action.attribute("type").and_then(|t| self.writers.get(t)) else {
            return false;
        };
        if !self.is_valid(action) {
            return false;
        }
        let mut probe = action.clone();
        probe.set_attribute("id", "00000000-0000-4000-8000-000000000000");
        hook(&probe, ctx).is_none()
    }

    /// Registers (or replaces) the rule of `tag`; `name` is the action type's shown name.
    pub fn register(&mut self, tag: &str, name: &'static str, rule: ValidityRule) {
        self.entries.insert(tag.to_owned(), Entry { name, rule });
    }

    /// Registers how a new action of `tag` is made.
    pub fn register_template(&mut self, tag: &str, template: Template) {
        self.templates.insert(tag.to_owned(), template);
    }

    /// A new action of this type (None: the type has no template, or can't be created).
    pub fn create(
        &self,
        tag: &str,
        behavior: InputType,
        first_mode: &str,
        env: &CreateEnv,
        new_id: &mut dyn FnMut() -> String,
    ) -> Option<Element> {
        let template = self.templates.get(tag)?;
        let name = self.name_of(tag)?;
        template(&mut CreateCtx::new(name, behavior, first_mode, env, new_id))
    }

    /// The tags with a rule, sorted.
    pub fn tags(&self) -> Vec<&str> {
        let mut tags: Vec<&str> = self.entries.keys().map(String::as_str).collect();
        tags.sort_unstable();
        tags
    }

    /// The shown name of an action type: the registry's (`action_registry`, 16 S16), else the
    /// name its rule was registered with (None: neither knows the tag).
    pub fn name_of(&self, tag: &str) -> Option<&'static str> {
        crate::action_registry::get(tag)
            .map(|declaration| declaration.name)
            .or_else(|| self.entries.get(tag).map(|e| e.name))
    }

    /// Every error of this action.
    pub fn errors(&self, action: &Element) -> Vec<String> {
        action
            .attribute("type")
            .and_then(|tag| self.entries.get(tag))
            .map(|e| (e.rule)(action))
            .unwrap_or_default()
    }

    /// No error in the action's feedback.
    pub fn is_valid(&self, action: &Element) -> bool {
        self.errors(action).is_empty()
    }

    /// "<name>: <first error>" for an unfinished action; the name is the box's own ([`super::box_name_or`]; the rules' name when no registry is installed).
    pub fn unfinished_text(&self, action: &Element) -> Option<String> {
        let errors = self.errors(action);
        let first = errors.first()?;
        Some(format!(
            "{}: {first}",
            super::box_name_or(action, |tag| {
                self.name_of(tag)
                    .map_or_else(|| tag.to_owned(), str::to_owned)
            })
        ))
    }
}
