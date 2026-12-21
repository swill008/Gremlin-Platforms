// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use gremlin_core::sync::lock;

struct Plain(Mutex<LogicalRows>);

impl RowsAccess for Plain {
    fn read<R>(&self, f: impl FnOnce(&LogicalRows) -> R) -> R {
        f(&lock(&self.0))
    }
    fn edit<R>(&self, f: impl FnOnce(&mut LogicalRows) -> R) -> R {
        f(&mut lock(&self.0))
    }
}

fn rows() -> Arc<Plain> {
    let n = Arc::new(AtomicU64::new(0));
    let ids = Arc::new(move || format!("{:032x}", n.fetch_add(1, Ordering::SeqCst) + 1));
    Arc::new(Plain(Mutex::new(LogicalRows::new(ids, Default::default()))))
}

fn with_controls() -> (Arc<Plain>, AppLogicalInputs<Plain>) {
    let plain = rows();
    {
        let mut rows = lock(&plain.0);
        rows.create(
            InputType::JoystickButton,
            Some(3),
            None,
            "Fire",
            "",
            Some("b3"),
        )
        .unwrap();
        rows.create(
            InputType::JoystickAxis,
            Some(2),
            None,
            "",
            "Wing",
            Some("a2"),
        )
        .unwrap();
        rows.update(
            Ref::Ident(Ident::new(InputType::JoystickAxis, 2)),
            InputValue::Axis(0.25),
        )
        .unwrap();
    }
    (Arc::clone(&plain), AppLogicalInputs(plain))
}

#[test]
fn a_control_is_found_by_its_uid_or_its_number_with_its_value_now() {
    let (_, inputs) = with_controls();
    let by_uid = inputs.by_uid("a2").unwrap();
    assert_eq!(
        (
            by_uid.input_type.as_str(),
            by_uid.input_id,
            by_uid.group.as_str()
        ),
        ("JoystickAxis", 2, "Wing")
    );
    assert_eq!(by_uid.state, LogicalState::Axis(0.25));
    let by_number = inputs.by_identifier("JoystickButton", 3).unwrap();
    assert_eq!(
        (
            by_number.uid.as_str(),
            by_number.user_label.as_str(),
            by_number.state
        ),
        ("b3", "Fire", LogicalState::Button(false))
    );
    assert!(inputs.by_uid("nope").is_none());
    assert!(inputs.by_identifier("JoystickButton", 4).is_none());
    assert!(inputs.by_identifier("Keyboard", 3).is_none());
}

#[test]
fn a_variable_starts_from_the_first_control_of_its_types_and_makes_one_when_none_is_there() {
    let (plain, inputs) = with_controls();
    let both = ["JoystickButton".to_owned(), "JoystickAxis".to_owned()];
    // `inputs_of_type`'s order: the type's name first, so the axis.
    assert_eq!(inputs.first_or_create(&both).unwrap().uid, "a2");
    assert_eq!(lock(&plain.0).inputs_of_type(&[]).len(), 2);
    let made = inputs.first_or_create(&["JoystickHat".to_owned()]).unwrap();
    assert_eq!(
        (made.input_type.as_str(), made.input_id),
        ("JoystickHat", 1)
    );
    assert_eq!(lock(&plain.0).inputs_of_type(&[]).len(), 3);
    // The next ask finds it.
    assert_eq!(
        inputs
            .first_or_create(&["JoystickHat".to_owned()])
            .unwrap()
            .uid,
        made.uid
    );
    assert!(inputs.first_or_create(&["Keyboard".to_owned()]).is_none());
}
