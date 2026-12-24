// SPDX-License-Identifier: GPL-3.0-only

//! Building run objects from a profile: the factory and the build context. A builder builds
//! one box from its element; the engine builds every box once and joins them by their
//! connections (16 S10, [`graph`](super::graph)).

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use super::actions::{Action, Requests, UnknownAction};
use super::logical::LogicalDevice;
use crate::error::Result;
use crate::event::InputType;
use crate::health::Facts;
use crate::keys::{KeyLayout, KeyTables};
use crate::modules::{Claim, Kind};
use crate::output::{Key, OscRuntime, VJoyReader};
use crate::profile_xml::{Element, Profile};
use crate::sync::lock;
use crate::usages::ConditionWords;

// ---- Building --------------------------------------------------------------------------

/// Builds one box's run object from its element (its settings; it builds no other box).
/// `Ok(None)`: the box is not finished and is left out of the Run with one log line (05 Q3,
/// S99; `base_classes.is_unfinished`).
pub type ActionBuilder = fn(&Element, &BuildContext<'_>) -> Result<Option<Box<dyn Action>>>;

/// Called once at the start of every [`Wiring`] build, before any binding is built, with a
/// context of that build (the profile the wiring is built from). For parts of the app that
/// need what the builders reach (the Run's macro scheduler) without owning a binding.
pub type BuildHook = fn(&BuildContext<'_>);

/// The program's name for a device by the one naming rule (02 S151): its id, and the name the
/// profile being built stores for it ("" when none). Asked only while a Run is built.
pub type DeviceNamer = Arc<dyn Fn(&str, &str) -> String + Send + Sync>;

/// The action builders by tag (the `type` attribute). A guard compares its tags with the
/// action registry's (16 S47).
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
        Self {
            builders: HashMap::new(),
            build_hooks: Vec::new(),
            keys: KeyService::new(Arc::new(NullKeyLayout)),
            options_macro_delay: 0.05,
            vjoy_reader: None,
            osc_runtime: None,
            device_namer: None,
        }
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

    /// Sets the program's device names: a Condition takes its tests' words with them when the
    /// Run is built (06 S196, 16 S109), so the input thread never looks a name up.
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

/// What a builder can reach while it builds: the profile, the request queue, the Run's shared
/// values.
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
    /// The input type the box works as: what the connections that reach it bring (16 S6,
    /// 05 S164).
    pub(super) behavior: InputType,
    /// One shared value per type for the whole Wiring build (the singletons of a Run).
    pub(super) slots: &'a RefCell<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
}

impl BuildContext<'_> {
    /// The device id, the profile's device name and the input word of the first binding that
    /// reaches the box being built ("{GUID}", "EVO R", "Button 5"); None for a build hook. The id travels so the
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

    /// What is so when each condition of this Condition action is false, in the order it tests
    /// them ("Throttle Button 3 isn't held"; `usages::condition_tests` is their one owner), with
    /// the program's device names, and for each device a test reads, the same with it left out
    /// ("Button 3 isn't held"), as the chart's line has it for a binding of that device. The box
    /// is built once for every binding that reaches it (06 S198), so the Path row and
    /// `binding.explain` pick by the binding that ran ([`ConditionWords::for_binding`]; 16 S109,
    /// 06 S196).
    pub fn condition_words(&self, action: &Element) -> Vec<ConditionWords> {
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

    /// Builds a box through its kind's builder; an unknown kind gives an [`UnknownAction`]
    /// (16 S5). An unfinished box is logged once and left out.
    pub(super) fn build(&self, element: &Element) -> Result<Option<Box<dyn Action>>> {
        let tag = element.attribute("type").unwrap_or("unknown");
        let Some(builder) = self.factory.builders.get(tag) else {
            return Ok(Some(Box::new(UnknownAction {
                tag: tag.to_owned(),
            })));
        };
        let built = builder(element, self)?;
        if built.is_none() {
            log::warn!(
                target: "system",
                "not finished: {tag} on {} (left out of the running profile)",
                self.place
            );
        }
        Ok(built)
    }

    /// The input type the box being built works as (`data.behavior_type`, 05 S164): what the
    /// connections that reach it bring (16 S6).
    pub fn behavior(&self) -> InputType {
        self.behavior
    }
}

/// What a Condition's tests' words read, from the Run's build: the program's device names (the
/// profile's stored name when the app set none), this build's keyboard layout, OSC's rows and
/// the Logical Device. Those words ask nothing else, so the rest answers "nothing".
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
