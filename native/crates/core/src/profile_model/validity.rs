// SPDX-License-Identifier: GPL-3.0-only

//! What makes a library action unfinished (Python `AbstractActionData.is_valid` and
//! `user_feedback`): the rules live with the action types, in the actions crate, which
//! registers them here the way it registers builders with the `ActionFactory`. The core
//! only asks: [`ActionRules::errors`] gives the error messages of one action's data
//! (Warnings never make an action invalid, so they are not asked for).

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::device_zip::OscResolved;
use crate::event::InputType;
use crate::keys::Key;
use crate::profile_xml::Element;

/// The error messages of one action's XML data, first error first; empty: finished.
pub type ValidityRule = fn(&Element) -> Vec<String>;

/// One action type's rule, with the name Python shows for it (`AbstractActionData.name`,
/// used by the "<action>: <first error>" text of a save that leaves actions out).
#[derive(Clone, Copy)]
struct Entry {
    name: &'static str,
    rule: ValidityRule,
}

/// What a new action's defaults take from the rest of the program (Python reads them from
/// singletons: the OSC file, the Logical Device, the vJoy devices).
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

/// What a template gets to make a new action (Python `cls.create(DataCreationMode.Create,
/// behavior)`).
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

    /// A new id, as Python's `uuid.uuid4()` is drawn at the points the plugin draws it.
    pub fn next_id(&mut self) -> String {
        (self.new_id)()
    }
}

/// What a [`WriteHook`] reads outside the action: the live files and the keyboard layout
/// that Python's `_from_xml` / `_to_xml` ask (the Logical Device, OSC's file, `keyboard`).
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

/// What a [`WriteHook`] may ask about the library the action is in (Python reads the
/// children through `library.get_action`; a missing one fails the action's load) and the
/// world around it.
pub struct WriteCtx<'a> {
    /// Whether the library holds an action with this id (any spelling of the uuid).
    pub has_action: &'a dyn Fn(&str) -> bool,
    pub env: &'a dyn WriteEnv,
}

/// What [`ActionRules::write`] makes of an action.
#[derive(Debug, Clone, PartialEq)]
pub enum Written {
    /// No writer is registered for the type: the caller keeps the XML as it is.
    Unknown,
    /// Python leaves the action out: unfinished (`is_valid` false), it fails to load, or
    /// `_to_xml` raises.
    Dropped,
    /// Python's `to_xml()` of the action: the node, `action-label` and `activation-mode`
    /// last.
    Node(Element),
}

/// An action type's write hook: what Python's `_from_xml` then `_to_xml` make of the
/// action's XML (the node before `action-label` and `activation-mode`, which
/// [`ActionRules::write`] adds). `None`: Python could not load or write it.
pub type WriteHook = fn(&Element, &WriteCtx<'_>) -> Option<Element>;

/// Makes a new action of one type with its defaults; None: it can't be created here (Python
/// `can_create` is false). The template draws its ids itself, in Python's order.
pub type Template = fn(&mut CreateCtx<'_>) -> Option<Element>;

/// The rules by action tag (the `type` attribute). A tag without a rule is finished (Python's
/// `UnknownActionData` only has a warning).
#[derive(Clone, Default)]
pub struct ActionRules {
    entries: HashMap<String, Entry>,
    templates: HashMap<String, Template>,
    writers: HashMap<String, WriteHook>,
    /// Python `ActionProperty.ReuseByDefault`.
    reuse: HashSet<String>,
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

    /// Registers how an action of `tag` writes itself (Python `_from_xml` then `_to_xml`).
    pub fn register_writer(&mut self, tag: &str, hook: WriteHook) {
        self.writers.insert(tag.to_owned(), hook);
    }

    /// The tags with a write hook, sorted.
    pub fn writer_tags(&self) -> Vec<&str> {
        let mut tags: Vec<&str> = self.writers.keys().map(String::as_str).collect();
        tags.sort_unstable();
        tags
    }

    /// Python `AbstractActionData.to_xml()` of the action this XML loads as.
    pub fn write(&self, action: &Element, ctx: &WriteCtx<'_>) -> Written {
        let Some(hook) = action.attribute("type").and_then(|t| self.writers.get(t)) else {
            return Written::Unknown;
        };
        if !self.is_valid(action) {
            return Written::Dropped;
        }
        let Some(mut node) = hook(action, ctx) else {
            return Written::Dropped;
        };
        // `AbstractActionData.from_xml` reads both first (a missing or bad one fails the
        // load), `to_xml` appends them last.
        let Some(label) = crate::action_write::read_string(action, "action-label") else {
            return Written::Dropped;
        };
        let Some(mode) = crate::action_write::read_activation_mode(action) else {
            return Written::Dropped;
        };
        node.children.push(crate::profile_xml::Node::Element(
            crate::action_write::property_node("string", "action-label", &label),
        ));
        node.children.push(crate::profile_xml::Node::Element(
            crate::action_write::property_node("activation-mode", "activation-mode", mode),
        ));
        Written::Node(node)
    }

    /// Registers (or replaces) the rule of `tag`; `name` is the action type's shown name.
    pub fn register(&mut self, tag: &str, name: &'static str, rule: ValidityRule) {
        self.entries.insert(tag.to_owned(), Entry { name, rule });
    }

    /// Registers how a new action of `tag` is made (Python `cls.create`).
    pub fn register_template(&mut self, tag: &str, template: Template) {
        self.templates.insert(tag.to_owned(), template);
    }

    /// Marks an action type that `Library.create` hands back an action of when an input
    /// already uses one (Python `ActionProperty.ReuseByDefault`, Merge Axis).
    pub fn register_reuse_by_default(&mut self, tag: &str) {
        self.reuse.insert(tag.to_owned());
    }

    pub fn reuses_by_default(&self, tag: &str) -> bool {
        self.reuse.contains(tag)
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

    /// The shown name of an action type (None: no rule registered for it).
    pub fn name_of(&self, tag: &str) -> Option<&'static str> {
        self.entries.get(tag).map(|e| e.name)
    }

    /// Every error of this action (Python `user_feedback` entries of type Error).
    pub fn errors(&self, action: &Element) -> Vec<String> {
        action
            .attribute("type")
            .and_then(|tag| self.entries.get(tag))
            .map(|e| (e.rule)(action))
            .unwrap_or_default()
    }

    /// Python `is_valid`: no error in the action's feedback.
    pub fn is_valid(&self, action: &Element) -> bool {
        self.errors(action).is_empty()
    }

    /// "<name>: <first error>" for an unfinished action (Python `unfinished_actions`).
    pub fn unfinished_text(&self, action: &Element) -> Option<String> {
        let errors = self.errors(action);
        let first = errors.first()?;
        let tag = action.attribute("type").unwrap_or_default();
        let name = self.name_of(tag).unwrap_or(tag);
        Some(format!("{name}: {first}"))
    }
}
