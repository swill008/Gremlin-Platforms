// SPDX-License-Identifier: GPL-3.0-only

//! The Scripts page's script host over the program's scripts owner
//! ([`gremlin_core::script_list::ScriptList`]): the adapter that gives [`ScriptHost`] its
//! answers, as `gremlin.ui.rust_install._ScriptsBackend` did over `profile.ScriptManager` and
//! the loaded `Script` objects (WIRE5-SCRIPTS).
//!
//! What the owner cannot know itself comes in through small ports: [`PhysicalLabels`] (the
//! label of a physical input, from the device facts the identifier objects read) and
//! `KeyLookup` / `IdentifierObjects` of the backend (the key tables, the identifier QObjects).

use std::sync::Arc;

use gremlin_core::event::InputType;
use gremlin_core::keys::Key;
use gremlin_core::references::IdKey;
use gremlin_core::script_list::{Class, ScriptError, ScriptList, Value};

use super::{KeyLookup, ScriptHost, ScriptRow};
use crate::main_window::device::{DeviceFacts, InputIdentifier};
use crate::main_window::MainError;
use crate::scripts_window::{Handle, Kind, Res, ScriptsError, Val, VarInfo};

/// The label of a physical input variable's input
/// (`input_identifier.label(input_identifier.make(guid, type, id))`).
pub trait PhysicalLabels: Send + Sync {
    /// "No input" for no device, else "<device> - <input>".
    fn label(&self, guid: Option<&str>, kind: InputType, id: i64) -> Res<String>;
}

/// [`PhysicalLabels`] over the device facts the identifier objects read.
pub struct DeviceLabels(Arc<dyn DeviceFacts + Send + Sync>);

impl DeviceLabels {
    pub fn new(facts: Arc<dyn DeviceFacts + Send + Sync>) -> Self {
        Self(facts)
    }
}

impl PhysicalLabels for DeviceLabels {
    fn label(&self, guid: Option<&str>, kind: InputType, id: i64) -> Res<String> {
        InputIdentifier::new(guid, Some(kind), Some(IdKey::Num(id)))
            .label(&*self.0)
            .map_err(from_main)
    }
}

/// `keyboard.key_from_code` over the program's key tables.
impl KeyLookup for gremlin_core::script_list::TableKeys {
    fn key_from_code(
        &self,
        scan_code: u32,
        is_extended: bool,
    ) -> Result<Key, gremlin_core::error::GremlinError> {
        gremlin_core::script_list::KeyFromCode::key_from_code(self, scan_code, is_extended)
    }
}

/// The script host of the Scripts page.
pub struct OwnerHost {
    list: ScriptList,
    labels: Arc<dyn PhysicalLabels>,
}

impl OwnerHost {
    pub fn new(list: ScriptList, labels: Arc<dyn PhysicalLabels>) -> Self {
        Self { list, labels }
    }

    /// The scripts the page shows.
    pub fn list(&self) -> &ScriptList {
        &self.list
    }
}

/// The scripts owner's error, as the variant for what happened.
fn fail(f: ScriptError) -> ScriptsError {
    match f {
        ScriptError::NotFound(t) => ScriptsError::NotFound(t),
        ScriptError::WrongType(t) => ScriptsError::WrongType(t),
        ScriptError::BadValue(t) => ScriptsError::BadValue(t),
        ScriptError::OutOfRange(t) => ScriptsError::OutOfRange(t),
        ScriptError::NoSuchPart(t) => ScriptsError::NoSuchPart(t),
        ScriptError::Refused(t) => ScriptsError::Refused(t),
        ScriptError::ProfileData(t) => ScriptsError::ProfileData(t),
        ScriptError::Keyboard(t) => ScriptsError::Keyboard(t),
    }
}

/// A main window device fact's error, by what happened.
fn from_main(e: MainError) -> ScriptsError {
    match e {
        MainError::NotFound(t) => ScriptsError::NotFound(t),
        MainError::WrongType(t) => ScriptsError::WrongType(t),
        MainError::BadValue(t) => ScriptsError::BadValue(t),
        MainError::OutOfRange(t) => ScriptsError::OutOfRange(t),
        MainError::NoSuchPart(t) => ScriptsError::NoSuchPart(t),
        MainError::Refused(t) => ScriptsError::Refused(t),
        MainError::ProfileData(t) => ScriptsError::ProfileData(t),
        MainError::Internal(t) | MainError::Call { text: t, .. } => ScriptsError::Internal(t),
    }
}

fn val(value: Value) -> Val {
    match value {
        Value::Bool(b) => Val::Bool(b),
        Value::Int(i) => Val::Int(i),
        Value::Float(f) => Val::Float(f),
        Value::Text(t) => Val::Text(t),
    }
}

fn value(val: Val) -> Value {
    match val {
        Val::Bool(b) => Value::Bool(b),
        Val::Int(i) => Value::Int(i),
        Val::Float(f) => Value::Float(f),
        Val::Text(t) => Value::Text(t),
    }
}

fn kind(class: Class) -> Kind {
    match class {
        Class::Bool => Kind::Bool,
        Class::Float => Kind::Float,
        Class::Int => Kind::Int,
        Class::Keyboard => Kind::Keyboard,
        Class::LogicalDevice => Kind::LogicalDevice,
        Class::OscInput => Kind::OscInput,
        Class::Mode => Kind::Mode,
        Class::Selection => Kind::Selection,
        Class::String => Kind::String,
        Class::PhysicalInput => Kind::PhysicalInput,
        Class::VirtualInput => Kind::VirtualInput,
    }
}

impl ScriptHost for OwnerHost {
    fn script_count(&self) -> usize {
        self.list.script_count()
    }

    fn script(&self, row: usize) -> Option<ScriptRow> {
        self.list.script(row).map(|s| ScriptRow {
            path: s.path,
            name: s.name,
            load_error: s.load_error,
            starting: s.starting,
            variables: s.variables,
        })
    }

    fn kind(&self, var: Handle) -> Option<Kind> {
        self.list.class(var).map(kind)
    }

    fn add_script(&self, path: &str) -> Res<()> {
        self.list.add_script(path).map_err(fail)
    }

    fn index_of(&self, path: &str, name: &str) -> Res<i32> {
        self.list.index_of(path, name).map_err(fail)
    }

    fn remove_script(&self, path: &str, name: &str) -> Res<()> {
        self.list.remove_script(path, name).map_err(fail)
    }

    fn rename_script(&self, path: &str, old_name: &str, new_name: &str) -> Res<()> {
        self.list
            .rename_script(path, old_name, new_name)
            .map_err(fail)
    }

    fn on_started(&self, handler: Arc<dyn Fn() + Send + Sync>) {
        self.list.on_started(handler);
    }

    fn info(&self, var: Handle) -> Res<VarInfo> {
        let (description, name, tag, is_optional) = self.list.info(var).map_err(fail)?;
        Ok(VarInfo {
            description,
            name,
            tag: tag.to_owned(),
            is_optional,
        })
    }

    fn is_valid(&self, var: Handle) -> Res<bool> {
        self.list.is_valid(var).map_err(fail)
    }

    fn value(&self, var: Handle) -> Res<Val> {
        self.list.value(var).map(val).map_err(fail)
    }

    fn set_value(&self, var: Handle, new: Val) -> Res<()> {
        self.list.set_value(var, value(new)).map_err(fail)
    }

    fn range(&self, var: Handle) -> Res<(f64, f64)> {
        self.list.range(var).map_err(fail)
    }

    fn options(&self, var: Handle) -> Res<Vec<String>> {
        self.list.options(var).map_err(fail)
    }

    fn valid_types(&self, var: Handle) -> Res<Vec<InputType>> {
        self.list.valid_types(var).map_err(fail)
    }

    fn key_name(&self, var: Handle) -> Res<Option<String>> {
        Ok(self
            .list
            .key(var)
            .map_err(fail)?
            .map(|key| key.name().to_owned()))
    }

    fn set_key(&self, var: Handle, key: &Key) -> Res<()> {
        self.list.set_key(var, key.clone()).map_err(fail)
    }

    fn ld_label(&self, var: Handle) -> Res<String> {
        self.list.ld_label(var).map_err(fail)
    }

    fn ld_shown(&self, var: Handle) -> Res<(InputType, i64)> {
        self.list.ld_shown(var).map_err(fail)
    }

    fn ld_set(&self, var: Handle, input_type: InputType, input_id: i64) -> Res<()> {
        self.list.ld_set(var, input_type, input_id).map_err(fail)
    }

    fn osc_choices(&self, var: Handle) -> Res<Vec<(String, String)>> {
        self.list.osc_choices(var).map_err(fail)
    }

    fn osc_is_missing(&self, var: Handle) -> Res<bool> {
        self.list.osc_is_missing(var).map_err(fail)
    }

    fn osc_uid(&self, var: Handle) -> Res<Option<String>> {
        self.list.osc_uid(var).map_err(fail)
    }

    fn set_osc_uid(&self, var: Handle, uid: &str) -> Res<()> {
        self.list.set_osc_uid(var, uid).map_err(fail)
    }

    fn physical_label(&self, var: Handle) -> Res<String> {
        let (guid, input_type, id) = self.list.physical(var).map_err(fail)?;
        self.labels.label(guid.as_deref(), input_type, id)
    }

    fn set_physical(&self, var: Handle, guid: &str, input_type: InputType, id: i64) -> Res<()> {
        self.list
            .set_physical(var, guid, input_type, id)
            .map_err(fail)
    }

    fn virtual_type(&self, var: Handle) -> Res<InputType> {
        self.list.virtual_type(var).map_err(fail)
    }

    fn set_virtual_type(&self, var: Handle, input_type: InputType) -> Res<()> {
        self.list.set_virtual_type(var, input_type).map_err(fail)
    }

    fn virtual_input_id(&self, var: Handle) -> Res<i64> {
        self.list.virtual_input_id(var).map_err(fail)
    }

    fn set_virtual_input_id(&self, var: Handle, id: i64) -> Res<()> {
        self.list.set_virtual_input_id(var, id).map_err(fail)
    }

    fn vjoy_id(&self, var: Handle) -> Res<i64> {
        self.list.vjoy_id(var).map_err(fail)
    }

    fn set_vjoy_id(&self, var: Handle, id: i64) -> Res<()> {
        self.list.set_vjoy_id(var, id).map_err(fail)
    }
}

#[cfg(test)]
mod tests {
    use gremlin_core::references::IdKey;

    use super::*;
    use crate::main_window::device::DeviceInfo;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    struct Facts {
        broken: bool,
    }

    impl DeviceFacts for Facts {
        fn osc_label(&self, _: InputType, id: i64) -> Result<String, MainError> {
            Ok(format!("/osc/{id}"))
        }
        fn shown_name(&self, guid: &str) -> Result<String, MainError> {
            if self.broken {
                return Err(MainError::BadValue("no such device".to_owned()));
            }
            Ok(format!("Device {}", &guid[..4]))
        }
        fn input_label(&self, _: InputType, id: &IdKey, _: &str) -> Result<String, MainError> {
            Ok(format!("Input {id}"))
        }
        fn device_info(&self, _: &str) -> Result<DeviceInfo, MainError> {
            Ok(DeviceInfo::default())
        }
        fn load_mapping(&self, _: &str) -> Result<(), MainError> {
            Ok(())
        }
    }

    #[test]
    fn a_physical_input_is_labelled_by_the_device_facts_and_none_is_no_input() {
        let labels = DeviceLabels::new(Arc::new(Facts { broken: false }));
        assert_eq!(
            labels.label(Some(STICK), InputType::JoystickAxis, 3),
            Ok("Device 1111 - Input 3".to_owned())
        );
        assert_eq!(
            labels.label(None, InputType::JoystickAxis, 3),
            Ok("No input".to_owned())
        );
    }

    #[test]
    fn a_fact_that_fails_comes_back_as_what_happened_and_its_text() {
        let labels = DeviceLabels::new(Arc::new(Facts { broken: true }));
        let error = labels
            .label(Some(STICK), InputType::JoystickButton, 1)
            .unwrap_err();
        assert_eq!(error, ScriptsError::BadValue("no such device".to_owned()));
    }

    #[test]
    fn values_and_kinds_cross_the_host_unchanged() {
        for v in [
            Value::Bool(true),
            Value::Int(-3),
            Value::Float(0.25),
            Value::Text("x".into()),
        ] {
            assert_eq!(value(val(v.clone())), v);
        }
        let order = [
            Class::Bool,
            Class::Float,
            Class::Int,
            Class::Keyboard,
            Class::LogicalDevice,
            Class::OscInput,
            Class::Mode,
            Class::Selection,
            Class::String,
            Class::PhysicalInput,
            Class::VirtualInput,
        ];
        let names: Vec<&str> = order.iter().map(|c| kind(*c).model_name()).collect();
        assert_eq!(names[0], "BoolVariableModel");
        assert_eq!(names[4], "LogicalDeviceModel");
        assert_eq!(names[10], "VirtualInputVariableModel");
        let error = fail(ScriptError::NotFound("k".to_owned()));
        assert_eq!(error, ScriptsError::NotFound("k".to_owned()));
    }
}
