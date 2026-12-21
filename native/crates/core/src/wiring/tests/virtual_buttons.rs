// SPDX-License-Identifier: GPL-3.0-only

//! Axis and hat as a button: ranges, directions and the release after a mode change.

use super::{axis, hat, profile, recorder, root, seen, wiring, MODES};
use crate::event::{AxisButtonDirection, HatDirection};
use crate::wiring::{Request, VirtualAxisButton};

#[test]
fn axis_as_button_presses_inside_the_range() {
    let vb = "<virtual-button><lower-limit>0.5</lower-limit><upper-limit>1.0</upper-limit>\
              <axis-button-direction>anywhere</axis-button-direction></virtual-button>";
    let p = profile(
        &[("axis", "Default", "1", "r1", vb)],
        &[root("r1", &["a1"]), recorder("a1", "vb", "both")],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(axis(1, 0.0)); // first value: nothing
    w.process_event(axis(1, 0.7)); // enters
    w.process_event(axis(1, 0.8)); // still inside
    w.process_event(axis(1, 0.1)); // leaves
    w.process_event(axis(1, -1.0));
    assert_eq!(seen(), ["vb true Native", "vb false Native"]);
}

#[test]
fn axis_inside_the_range_at_run_gives_no_press() {
    let mut b = VirtualAxisButton::new(-0.1, 0.1, AxisButtonDirection::Anywhere);
    assert!(b.update(0.0).is_empty());
    assert!(b.update(0.05).is_empty());
    assert!(b.update(0.5).is_empty());
    assert_eq!(b.update(0.0), [true]);
    assert_eq!(b.update(0.9), [false]);
    // A jump across the range presses and releases.
    assert_eq!(b.update(-0.9), [true, false]);
}

#[test]
fn axis_button_direction_limits_the_press() {
    let mut b = VirtualAxisButton::new(0.0, 0.5, AxisButtonDirection::Below);
    b.update(1.0);
    assert!(b.update(0.2).is_empty()); // moving down: "above" in Python's naming
    b.update(-1.0);
    assert_eq!(b.update(0.2), [true]); // moving up
}

#[test]
fn hat_as_button_and_its_release_after_a_mode_change() {
    let vb = "<virtual-button><hat-direction>north</hat-direction>\
              <hat-direction>north-east</hat-direction></virtual-button>";
    let p = profile(
        &[("hat", "Default", "1", "r1", vb)],
        &[root("r1", &["a1"]), recorder("a1", "hb", "both")],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(hat(1, HatDirection::North));
    w.process_event(hat(1, HatDirection::NorthEast)); // still pressed
    w.apply(Request::SwitchMode("Other".into()));
    // 06 S38c/S38d: the old mode's hat button lets go though Other binds nothing.
    w.process_event(hat(1, HatDirection::East));
    assert_eq!(seen(), ["hb true Native", "hb false Foreign"]);
    w.process_event(hat(1, HatDirection::North));
    assert!(seen().is_empty());
}
