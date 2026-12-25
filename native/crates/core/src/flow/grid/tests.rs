// SPDX-License-Identifier: GPL-3.0-only

//! The guides' layout entries and the grid rounding (16 S339, S340; D-16-NO-BANDS). Fail on the
//! old code: `flow::grid` did not exist.

use super::*;
use crate::profile_xml::parse_element;

#[test]
fn guides_read_and_write_as_layout_entries_in_the_order_made() {
    let guides = Guides::default()
        .added(Axis::X, 120)
        .added(Axis::Y, 300)
        .added(Axis::X, -40);
    assert_eq!(guides.xs, vec![120, -40]);
    assert_eq!(guides.ys, vec![300]);
    let elements = guide_elements(&guides);
    let text: Vec<String> = elements
        .iter()
        .map(crate::profile_model::actions::et_tostring)
        .collect();
    assert_eq!(
        text,
        vec![
            r#"<place guide="x" x="120" />"#,
            r#"<place guide="x" x="-40" />"#,
            r#"<place guide="y" y="300" />"#,
        ]
    );
    assert_eq!(guides_of(elements.iter()), guides);
}

#[test]
fn other_layout_entries_and_bad_guides_are_left_out() {
    let inputs = parse_element(
        r#"<inputs><place device="d" input-type="button" input-id="1" mode="Default" x="1" y="2"/>
           <place guide="x" x="8"/><place guide="z" x="9"/><place guide="y" y="ten"/>
           <place guide="y" x="7"/><input/><place guide="y" y=" 16 "/></inputs>"#,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let read = guides_of(inputs.elements());
    assert_eq!(
        read,
        Guides {
            xs: vec![8],
            ys: vec![16]
        }
    );
}

#[test]
fn a_guide_moves_and_goes_by_its_index() {
    let guides = Guides::default().added(Axis::Y, 10).added(Axis::Y, 20);
    assert_eq!(
        guides.moved(Axis::Y, 1, 64).map(|g| g.ys),
        Some(vec![10, 64])
    );
    assert_eq!(guides.moved(Axis::Y, 2, 64), None);
    assert_eq!(guides.moved(Axis::X, 0, 64), None);
    assert_eq!(guides.removed(Axis::Y, 0).map(|g| g.ys), Some(vec![20]));
    assert_eq!(guides.removed(Axis::X, 0), None);
    assert!(Guides::default().is_empty());
}

#[test]
fn on_grid_rounds_as_the_qml_copy_does() {
    let p = |x, y| Place { x, y };
    assert_eq!(on_grid(p(4, 12), Some(8)), p(8, 16), "a half goes up");
    assert_eq!(on_grid(p(3, 11), Some(8)), p(0, 8));
    assert_eq!(
        on_grid(p(-4, -5), Some(8)),
        p(0, -8),
        "Math.round(-0.5) is 0"
    );
    assert_eq!(on_grid(p(24, 132), Some(12)), p(24, 132));
    assert_eq!(on_grid(p(24, 132), Some(200)), p(0, 200));
    assert_eq!(on_grid(p(5, 7), None), p(5, 7), "Snap to Grid off");
    assert_eq!(on_grid(p(5, 7), Some(0)), p(5, 7));
    assert_eq!(on_grid(p(i32::MAX, 0), Some(400)).x, i32::MAX - 47);
}
