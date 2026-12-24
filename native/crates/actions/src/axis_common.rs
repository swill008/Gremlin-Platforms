// SPDX-License-Identifier: GPL-3.0-only

//! What the axis actions share: reading another axis's current value and reading typed `<property>` values.

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::normalize_guid;
use gremlin_core::profile_xml::Element;
use gremlin_core::pyfloat::python_float;
use gremlin_core::wiring::{property_text, ActionContext, ControlId};

use crate::props::bad_value;

/// An axis as the profile names it (`axis1-axis`: an Int or a UUID property).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AxisRef {
    pub device_guid: String,
    pub axis: AxisId,
}

/// The axis's id on its device: a number, or a UUID (a Logical Device control).
pub type AxisId = ControlId;

/// `inputs.axis_value` through the context's input state (an axis the input module does
/// not claim, or an unplugged stick's, reads centred there; a Logical Device axis reads
/// the Run's Logical Device).
pub fn axis_value(ctx: &ActionContext<'_>, axis: &AxisRef) -> f64 {
    ctx.inputs().axis_value(&axis.device_guid, &axis.axis)
}

/// A required property: the text, or a ProfileError.
pub fn required(element: &Element, name: &str) -> Result<String> {
    property_text(element, name)
        .ok_or_else(|| GremlinError::profile(format!("A property named '{name}' is missing.")))
}

/// A Float property (`float(text)`).
pub fn float_property(element: &Element, name: &str) -> Result<f64> {
    let text = required(element, name)?;
    python_float(&text).ok_or_else(|| bad_value(name, Some(&text), "float"))
}

/// An Int property (`int(text)`) with a default when the property is missing.
pub fn int_property(element: &Element, name: &str, default: i64) -> Result<i64> {
    match property_text(element, name) {
        None => Ok(default),
        Some(text) => text
            .trim()
            .parse()
            .map_err(|_| bad_value(name, Some(&text), "int")),
    }
}

/// A Bool property (`util.parse_bool`), with a default when the property is missing.
pub fn bool_property(element: &Element, name: &str, default: bool) -> Result<bool> {
    let Some(text) = property_text(element, name) else {
        return Ok(default);
    };
    match text.to_lowercase().as_str() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(GremlinError::profile(format!(
            "Invalid bool type/value used: {text}"
        ))),
    }
}

fn parse_uuid(name: &str, text: &str) -> Result<String> {
    let guid = normalize_guid(text);
    let ok = guid.len() == 36
        && guid.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        });
    if ok {
        Ok(guid)
    } else {
        Err(bad_value(name, Some(text), "uuid"))
    }
}

/// An axis read from `<prefix>-guid` and `<prefix>-axis` (Merge Axis, Dual Axis Deadzone).
pub fn axis_ref(element: &Element, prefix: &str) -> Result<AxisRef> {
    let guid_name = format!("{prefix}-guid");
    let device_guid = parse_uuid(&guid_name, &required(element, &guid_name)?)?;
    let axis_name = format!("{prefix}-axis");
    let id = required(element, &axis_name)?;
    let axis = match gremlin_core::pyfloat::python_int(&id).and_then(|n| u32::try_from(n).ok()) {
        Some(index) => AxisId::Index(index),
        None => AxisId::Uuid(parse_uuid(&axis_name, &id)?),
    };
    Ok(AxisRef { device_guid, axis })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::profile_xml::parse_element;

    #[test]
    fn axes_read_as_a_number_or_a_uuid() {
        let e = parse_element(
            "<action><property type=\"uuid\"><name>a-guid</name><value>{7E570001-0001-7E57-7E57-000000000001}</value></property>\
             <property type=\"int\"><name>a-axis</name><value>3</value></property>\
             <property type=\"uuid\"><name>b-guid</name><value>7e570001-0001-7e57-7e57-000000000001</value></property>\
             <property type=\"uuid\"><name>b-axis</name><value>7e570001-0001-7e57-7e57-0000000000ff</value></property></action>",
        )
        .unwrap();
        let a = axis_ref(&e, "a").unwrap();
        assert_eq!(a.device_guid, "7e570001-0001-7e57-7e57-000000000001");
        assert_eq!(a.axis, AxisId::Index(3));
        assert!(matches!(axis_ref(&e, "b").unwrap().axis, AxisId::Uuid(_)));
        assert!(axis_ref(&e, "c").is_err());
    }
}

/// Shared scaffolding of the axis action tests: small inline profiles (version 17) driven through the
/// real wiring, outputs read back from the recording fake.
#[cfg(test)]
pub(crate) mod harness {
    use gremlin_core::error::Result;
    use gremlin_core::event::{Event, InputId, InputType, InputValue, Value};
    use gremlin_core::output::{Outputs, Recorder, VJoyWrite, Write};
    use gremlin_core::profile_xml::Element;
    use gremlin_core::wiring::{
        property_text, Action, ActionContext, ActionFactory, BuildContext, InputStateTable,
        LogicalDevice, Wiring,
    };

    pub use crate::testkit::{connects, root, STICK};

    pub fn prop(kind: &str, name: &str, value: &str) -> String {
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    }

    /// A box of `tag` with the activation mode every action carries, then `body`: its settings,
    /// then its connections (build them with [`connects`]).
    pub fn action(id: &str, tag: &str, body: &str) -> String {
        format!(
            "<action id=\"{id}\" type=\"{tag}\">{}{body}</action>",
            prop("activation-mode", "activation-mode", "both")
        )
    }

    /// A test box writing the value it gets to vJoy 1 axis (or button) `n`.
    pub fn out(id: &str, kind: &str, n: u32) -> String {
        action(
            id,
            "test-out",
            &(prop("string", "kind", kind) + &prop("int", "n", &n.to_string())),
        )
    }

    struct Out {
        axis: bool,
        n: u32,
    }

    impl Action for Out {
        fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
            match value.current {
                InputValue::Axis(v) if self.axis => {
                    ctx.outputs.write_vjoy(1, VJoyWrite::Axis(self.n, v))
                }
                InputValue::Button(p) if !self.axis => {
                    ctx.outputs.write_vjoy(1, VJoyWrite::Button(self.n, p))
                }
                _ => false,
            }
        }
    }

    fn build_out(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Out {
            axis: property_text(e, "kind").as_deref() == Some("axis"),
            n: property_text(e, "n")
                .and_then(|t| t.parse().ok())
                .unwrap_or(1),
        })))
    }

    /// Registers the test box `test-out`.
    pub fn register_out(factory: &mut ActionFactory) {
        factory.register("test-out", build_out);
    }

    /// A profile with axis inputs 1.. of the stick (the start of each is the id in `roots`) and the library
    /// (the starts made with [`root`] and the boxes).
    pub fn try_wiring(
        register: fn(&mut ActionFactory),
        roots: &[&str],
        library: &[String],
    ) -> Result<(Wiring, Recorder, InputStateTable)> {
        try_wiring_ld(register, roots, library, LogicalDevice::default())
    }

    /// [`try_wiring`] with this Logical Device.
    pub fn try_wiring_ld(
        register: fn(&mut ActionFactory),
        roots: &[&str],
        library: &[String],
        logical: LogicalDevice,
    ) -> Result<(Wiring, Recorder, InputStateTable)> {
        let numbers: Vec<String> = (1..=roots.len()).map(|n| n.to_string()).collect();
        let inputs: Vec<crate::testkit::In<'_>> = roots
            .iter()
            .zip(&numbers)
            .map(|(root, n)| (STICK, "axis", n.as_str(), *root))
            .collect();
        let profile = crate::testkit::profile(&inputs, library);
        let mut factory = ActionFactory::new();
        register(&mut factory);
        register_out(&mut factory);
        let mut w = crate::testkit::strict(Wiring::build_with_logical_device(
            &profile, &factory, logical,
        ))?;
        let (outputs, rec) = Outputs::recording();
        w.set_outputs(outputs);
        let sticks = InputStateTable::new();
        w.set_input_state(Box::new(sticks.clone()));
        w.start("Default");
        Ok((w, rec, sticks))
    }

    /// [`try_wiring`] that must build, with the stick state the actions read.
    pub fn wiring_with(
        register: fn(&mut ActionFactory),
        roots: &[&str],
        library: &[String],
    ) -> (Wiring, Recorder, InputStateTable) {
        try_wiring(register, roots, library).unwrap()
    }

    /// [`wiring_with`] without the state.
    pub fn wiring(
        register: fn(&mut ActionFactory),
        roots: &[&str],
        library: &[String],
    ) -> (Wiring, Recorder) {
        let (w, rec, _) = wiring_with(register, roots, library);
        (w, rec)
    }

    pub fn axis(id: u32, v: f64) -> Event {
        Event::new(
            InputType::JoystickAxis,
            InputId::Index(id),
            STICK,
            InputValue::Axis(v),
        )
    }

    /// Moves axis `id` to `v` and returns what vJoy 1 axes got, in order.
    pub fn move_axis(w: &mut Wiring, rec: &Recorder, id: u32, v: f64) -> Vec<(u32, f64)> {
        rec.take();
        w.process_event(axis(id, v));
        rec.take()
            .into_iter()
            .filter_map(|write| match write {
                Write::VJoy(1, VJoyWrite::Axis(n, v)) => Some((n, v)),
                _ => None,
            })
            .collect()
    }
}
