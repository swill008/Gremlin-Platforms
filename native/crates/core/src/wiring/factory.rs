// SPDX-License-Identifier: GPL-3.0-only

//! Building actions from a profile: the factory and the build context.

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use super::actions::{action_ids, Action, ActionSequence, Requests, UnknownAction};
use super::logical::LogicalDevice;
use super::BUILD_DEPTH_LIMIT;
use crate::error::{ErrorText, GremlinError, Result};
use crate::event::InputType;
use crate::health::Facts;
use crate::keys::{KeyLayout, KeyTables};
use crate::modules::{Claim, Kind};
use crate::output::{Key, OscRuntime, VJoyReader};
use crate::profile_xml::{Element, Profile};
use crate::sync::lock;

// ---- Building --------------------------------------------------------------------------

/// Builds one action from its library element. `Ok(None)`: the action is not finished and
/// is left out of the Run with one log line (05 Q3, `base_classes.is_unfinished`).
pub type ActionBuilder = fn(&Element, &BuildContext<'_>) -> Result<Option<Box<dyn Action>>>;

/// Called once at the start of every [`Wiring`] build, before any binding is built, with a
/// context of that build (the profile the wiring is built from). For parts of the app that
/// need what the builders reach (the Run's macro scheduler) without owning a binding.
pub type BuildHook = fn(&BuildContext<'_>);

/// The program's name for a device by the one naming rule (02 S151): its id, and the name the
/// profile being built stores for it ("" when none). Asked only while a Run is built.
pub type DeviceNamer = Arc<dyn Fn(&str, &str) -> String + Send + Sync>;

/// The action builders by tag (the `type` attribute). `root` is built in.
pub struct ActionFactory {
    builders: HashMap<String, ActionBuilder>,
    pub(super) build_hooks: Vec<BuildHook>,
    pub(super) keys: KeyService,
    /// Options > Action > Macro > Default delay, as the app reads it from the settings
    /// (`profile.options_macro_delay`, the fallback 0.05 when unreadable).
    options_macro_delay: f64,
    /// The output module's read-back of vJoy values (`output.vjoy_value`), for actions
    /// that ask outside an event (`waits_for_end`).
    vjoy_reader: Option<Arc<dyn VJoyReader>>,
    osc_runtime: Option<Arc<dyn OscRuntime>>,
    /// The program's device names ([`ActionFactory::set_device_namer`]); none: the names the
    /// profile stores.
    device_namer: Option<DeviceNamer>,
}

/// A keyboard with no keys beyond the built-in table: every other key is refused. The
/// default of a factory until the app sets the real layout.
pub(super) struct NullKeyLayout;

impl KeyLayout for NullKeyLayout {
    fn scan_to_virtual(&self, _: u32) -> u32 {
        0xFF
    }
    fn virtual_to_scan(&self, _: u32) -> u32 {
        0
    }
    fn vk_key_scan(&self, _: char) -> i16 {
        -1
    }
    fn to_unicode(&self, _: u32) -> Option<String> {
        None
    }
}

/// The keyboard layout service builders reach through [`BuildContext::keys`]: the key lookup
/// by code, with its tables (`g_scan_code_to_key`), which every key of a
/// profile is looked up through when the profile loads.
pub struct KeyService {
    tables: Mutex<KeyTables>,
    layout: Arc<dyn KeyLayout + Send + Sync>,
}

impl KeyService {
    pub fn new(layout: Arc<dyn KeyLayout + Send + Sync>) -> Self {
        Self {
            tables: Mutex::new(KeyTables::new()),
            layout,
        }
    }

    /// The key for a scan code and extended flag, with its virtual code: the built-in
    /// table first, then the layout.
    ///
    /// # Errors
    /// `KeyboardError` ("Invalid scan code specified: (<scan>, <True|False>)") when Windows
    /// has no virtual key for it.
    pub fn key_from_code(&self, scan_code: u32, extended: bool) -> Result<Key> {
        let found = lock(&self.tables).key_from_code(self.layout.as_ref(), scan_code, extended)?;
        Ok(Key {
            scan_code,
            extended,
            virtual_code: found.virtual_code(),
        })
    }

    /// A key's name on this layout ("A"; "" when it has none), as the References list names it.
    pub fn key_name(&self, scan_code: u32, extended: bool) -> String {
        lock(&self.tables)
            .key_from_code(self.layout.as_ref(), scan_code, extended)
            .map(|key| key.name().to_owned())
            .unwrap_or_default()
    }
}

impl Default for ActionFactory {
    fn default() -> Self {
        let mut factory = Self {
            builders: HashMap::new(),
            build_hooks: Vec::new(),
            keys: KeyService::new(Arc::new(NullKeyLayout)),
            options_macro_delay: 0.05,
            vjoy_reader: None,
            osc_runtime: None,
            device_namer: None,
        };
        factory.register("root", build_root);
        factory
    }
}

impl ActionFactory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers (or replaces) the builder for `tag`.
    pub fn register(&mut self, tag: &str, builder: ActionBuilder) {
        self.builders.insert(tag.to_owned(), builder);
    }

    /// Adds a hook run at the start of every Wiring build (see [`BuildHook`]).
    pub fn on_build(&mut self, hook: BuildHook) {
        self.build_hooks.push(hook);
    }

    /// The action types registered, sorted.
    pub fn tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = self.builders.keys().cloned().collect();
        tags.sort();
        tags
    }

    pub fn is_registered(&self, tag: &str) -> bool {
        self.builders.contains_key(tag)
    }

    /// Sets the keyboard layout the builders look keys up on (the app passes the real one;
    /// a new factory knows only the built-in keys). Starts a fresh key table.
    pub fn set_key_layout(&mut self, layout: Arc<dyn KeyLayout + Send + Sync>) {
        self.keys = KeyService::new(layout);
    }

    /// Sets the Options default macro delay (the Options value is read when the Run starts).
    pub fn set_options_macro_delay(&mut self, seconds: f64) {
        self.options_macro_delay = seconds;
    }

    /// Sets the read-back of vJoy values the output module gives (`output.vjoy_value`).
    pub fn set_vjoy_reader(&mut self, reader: Arc<dyn VJoyReader>) {
        self.vjoy_reader = Some(reader);
    }

    /// Sets OSC's rows for actions (`osc_persist.osc_rows()`): a Condition resolves its OSC
    /// input by uid.
    pub fn set_osc_runtime(&mut self, runtime: Arc<dyn OscRuntime>) {
        self.osc_runtime = Some(runtime);
    }

    /// Sets the program's device names: a Condition takes its References words with them
    /// when the Run is built (06 S196), so the input thread never looks a name up.
    pub fn set_device_namer(&mut self, namer: DeviceNamer) {
        self.device_namer = Some(namer);
    }

    /// A device's name while the Run is built: the program's ([`Self::set_device_namer`]),
    /// else `held`, the name the profile stores ("" when none).
    pub(super) fn device_name(&self, guid: &str, held: &str) -> String {
        match &self.device_namer {
            Some(namer) => namer(guid, held),
            None => held.to_owned(),
        }
    }
}

pub(super) fn build_root(
    element: &Element,
    ctx: &BuildContext<'_>,
) -> Result<Option<Box<dyn Action>>> {
    // RootData._from_xml reads the ids of its first <actions> (action_plugins/root:86).
    let ids = element.child("actions").map(action_ids).unwrap_or_default();
    Ok(Some(Box::new(ActionSequence::new(ctx.build_ids(&ids)?))))
}

/// What a builder can reach while it builds: the profile, its children, the request queue.
pub struct BuildContext<'a> {
    pub(super) profile: &'a Profile,
    pub(super) factory: &'a ActionFactory,
    pub(super) requests: Requests,
    pub(super) logical: &'a LogicalDevice,
    pub(super) next_virtual: &'a Cell<u32>,
    pub(super) place: String,
    /// The bound input's device id, profile device name and input word ("{GUID}", "EVO R",
    /// "Button 5"), for a Change Mode's cause (04 S101); None outside a binding.
    pub(super) source: Option<(String, String, String)>,
    pub(super) depth: Cell<usize>,
    /// The input type the action under construction works as: the binding's behaviour, or
    /// what a container such as Axis Delta sets for its children (05 S164).
    pub(super) behavior: Cell<InputType>,
    /// The type each library action was first built as, across the whole Wiring build:
    /// a later binding of another type keeps the first (`Library._bound_types`).
    pub(super) bound: &'a RefCell<HashMap<String, InputType>>,
    /// The ids already logged for a type clash (once each).
    pub(super) clash_logged: &'a RefCell<HashSet<String>>,
    /// One shared value per type for the whole Wiring build (the singletons of a Run).
    pub(super) slots: &'a RefCell<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
}

impl BuildContext<'_> {
    /// The device id, the profile's device name and the input word of the binding being
    /// built ("{GUID}", "EVO R", "Button 5"); None for a build hook. The id travels so the
    /// app can show the user's own name for the device (04 S102) without the input thread
    /// reading aliases.
    pub fn input_names(&self) -> Option<(&str, &str, &str)> {
        self.source
            .as_ref()
            .map(|(id, device, input)| (id.as_str(), device.as_str(), input.as_str()))
    }

    /// The Options default macro delay ([`ActionFactory::set_options_macro_delay`]).
    pub fn options_macro_delay(&self) -> f64 {
        self.factory.options_macro_delay
    }

    /// The vJoy read-back the app set, if any ([`ActionFactory::set_vjoy_reader`]).
    pub fn vjoy_reader(&self) -> Option<Arc<dyn VJoyReader>> {
        self.factory.vjoy_reader.clone()
    }

    /// OSC's rows the app set, if any ([`ActionFactory::set_osc_runtime`]).
    pub fn osc_runtime(&self) -> Option<Arc<dyn OscRuntime>> {
        self.factory.osc_runtime.clone()
    }

    /// The References list's words for each condition of this Condition action, in the order
    /// it tests them ("Condition: Throttle Button 3"; the References list is their one owner),
    /// with the program's device names: what the Path row and `binding.explain` name a false
    /// condition by (06 S196).
    pub fn condition_words(&self, action: &Element) -> Vec<String> {
        crate::usages::actions::condition_words(&BuildFacts(self), action, Some(self.profile))
    }

    /// The one `T` of this wiring, made on first ask: what is kept once for
    /// a Run (`MacroManager()`). Builders and build hooks of one wiring see the same one.
    pub fn slot<T: Default + Send + Sync + 'static>(&self) -> Arc<T> {
        let mut slots = self.slots.borrow_mut();
        let any = slots
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Arc::new(T::default()) as Arc<dyn Any + Send + Sync>)
            .clone();
        drop(slots);
        any.downcast::<T>()
            .unwrap_or_else(|_| unreachable!("slot keyed by its own type"))
    }

    pub fn profile(&self) -> &Profile {
        self.profile
    }

    /// The Logical Device the Run uses (a shared handle: clone it to keep it).
    pub fn logical_device(&self) -> &LogicalDevice {
        self.logical
    }

    /// A new identifier for a virtual button (`CallbackObject.c_next_virtual_identifier`,
    /// shared with the axis and hat buttons of the bindings).
    pub fn next_virtual_id(&self) -> u32 {
        let id = self.next_virtual.get();
        self.next_virtual.set(id + 1);
        id
    }

    /// The keyboard layout service: `key_from_code` as a profile load uses it.
    pub fn keys(&self) -> &KeyService {
        &self.factory.keys
    }

    /// A handle for asking the wiring to change mode or pause (Change Mode, Pause / Resume).
    pub fn requests(&self) -> Requests {
        self.requests.clone()
    }

    /// Builds an action element through its tag's builder; an unknown tag gives an
    /// [`UnknownAction`].
    pub fn build(&self, element: &Element) -> Result<Option<Box<dyn Action>>> {
        let tag = element.attribute("type").unwrap_or("unknown");
        let Some(builder) = self.factory.builders.get(tag) else {
            return Ok(Some(Box::new(UnknownAction {
                tag: tag.to_owned(),
            })));
        };
        let depth = self.depth.get();
        if depth >= BUILD_DEPTH_LIMIT {
            // UNLOGGED: Rust-only depth limit.
            return Err(GremlinError::Profile(ErrorText::unlogged(format!(
                "Actions on {} nest deeper than {BUILD_DEPTH_LIMIT}",
                self.place
            ))));
        }
        self.depth.set(depth + 1);
        let built = builder(element, self);
        self.depth.set(depth);
        let built = built?;
        if built.is_none() {
            log::warn!(
                target: "system",
                "not finished: {tag} on {} (left out of the running profile)",
                self.place
            );
        }
        Ok(built)
    }

    /// The input type the action being built works as (`data.behavior_type`, 05 S164): the
    /// binding's behaviour, or the one a container gave its children.
    pub fn behavior(&self) -> InputType {
        self.behavior.get()
    }

    /// Builds these library actions in order as `behavior`, then puts the previous
    /// behaviour back (`child_behavior`: Axis Delta and Hat Buttons hold button actions).
    pub fn build_ids_as(
        &self,
        ids: &[String],
        behavior: InputType,
    ) -> Result<Vec<Box<dyn Action>>> {
        let before = self.behavior.replace(behavior);
        let built = self.build_ids(ids);
        self.behavior.set(before);
        built
    }

    /// Builds the library action with this id as the current behaviour; an action an
    /// earlier binding built as another type keeps that type and is logged once
    /// (`Library.bind_behavior`).
    pub fn build_id(&self, id: &str) -> Result<Option<Box<dyn Action>>> {
        // A child the profile doesn't have is left out (05 S67); a binding's own root is not
        // (`build_binding_root`).
        if self.profile.action(id).is_none() {
            log::warn!(
                target: "system",
                "{}: the action {id} is missing from the profile and is left out.",
                self.place
            );
            return Ok(None);
        }
        let wanted = self.behavior.get();
        let first = *self
            .bound
            .borrow_mut()
            .entry(id.to_owned())
            .or_insert(wanted);
        if first == wanted {
            return self.build_id_unbound(id);
        }
        if self.clash_logged.borrow_mut().insert(id.to_owned()) {
            log::warn!(
                target: "system",
                "Action '{id}' is used by inputs of different types; at {} it keeps working as {}.",
                self.place,
                first.name()
            );
        }
        let before = self.behavior.replace(first);
        let built = self.build_id_unbound(id);
        self.behavior.set(before);
        built
    }

    /// A binding's root action: not entered in the first-type map (the root is bound
    /// itself without it).
    pub(super) fn build_binding_root(&self, id: &str) -> Result<Option<Box<dyn Action>>> {
        self.build_id_unbound(id)
    }

    fn build_id_unbound(&self, id: &str) -> Result<Option<Box<dyn Action>>> {
        let element = self.profile.action(id).ok_or_else(|| {
            GremlinError::profile(format!("{}: no library action {id}", self.place))
        })?;
        self.build(element)
    }

    /// Builds these library actions in order, leaving out unfinished ones.
    pub fn build_ids(&self, ids: &[String]) -> Result<Vec<Box<dyn Action>>> {
        let mut built = Vec::new();
        for id in ids {
            if let Some(action) = self.build_id(id)? {
                built.push(action);
            }
        }
        Ok(built)
    }
}

/// What a Condition's References words read, from the Run's build: the program's device names
/// (the profile's stored name when the app set none), this build's keyboard layout, OSC's rows
/// and the Logical Device. Those words ask nothing else, so the rest answers "nothing".
struct BuildFacts<'a, 'b>(&'a BuildContext<'b>);

impl Facts for BuildFacts<'_, '_> {
    fn plugged(&self, _: &str, _: &str) -> bool {
        false
    }

    fn device_name(&self, guid: &str, held: &str) -> String {
        self.0.factory.device_name(guid, held)
    }

    fn vjoy_off(&self, _: u32) -> bool {
        false
    }

    fn vjoy_claim(&self, _: u32) -> Claim {
        Claim::default()
    }

    fn vjoy_driver_ids(&self, _: u32, _: Kind) -> BTreeSet<u32> {
        BTreeSet::new()
    }

    fn xbox_pad_count(&self) -> u32 {
        0
    }

    fn xbox_pad_label(&self, _: u32) -> String {
        String::new()
    }

    fn xbox_available(&self) -> bool {
        false
    }

    fn osc_target_ids(&self) -> Vec<String> {
        Vec::new()
    }

    fn osc_output_enabled(&self) -> bool {
        false
    }

    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        let (input_type, id) = self
            .0
            .factory
            .osc_runtime
            .as_ref()?
            .identifier_of_uid(uid)?;
        Some((input_type, i64::from(id)))
    }

    fn file_accessible(&self, _: &str) -> bool {
        false
    }

    fn logical(&self) -> LogicalDevice {
        self.0.logical.clone()
    }

    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        self.0.factory.keys.key_name(scan_code, extended)
    }
}
