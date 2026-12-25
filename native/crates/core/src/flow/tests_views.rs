// SPDX-License-Identifier: GPL-3.0-only

//! The editor's views and their `<views>` section (16 S55, D-16-VIEWS, View pass 89 a-99 a):
//! a view's record round-trips, the default writes nothing, the reader is tolerant (bad entries
//! left out, the Overview first, a view met twice kept once, the view shown kept), and a view's
//! id is "overview", "<device>/" or "<device>/<control>". Every test fails on the old code:
//! there were no views (`flow::views` did not exist, so none of this compiles there).

use super::views::*;
use crate::profile_xml::parse_element;

const DEVICE: &str = "11111111-1111-4111-8111-111111111111";

/// The contract's example (2.2), in this crate's spelling.
fn example() -> Views {
    Views {
        list: vec![
            ViewRecord {
                kind: ViewKind::Overview(Hidden {
                    devices: vec![DEVICE.to_owned()],
                    controls: vec![(DEVICE.to_owned(), "button 12".to_owned())],
                    modes: vec!["Combat".to_owned()],
                    unbound: true,
                    unbound_modes: vec!["Default".to_owned()],
                }),
                zoom: 100,
                pan: (0, 0),
                select: vec!["b3".to_owned()],
            },
            ViewRecord {
                kind: ViewKind::Control {
                    device: DEVICE.to_owned(),
                    control: "axis 1".to_owned(),
                },
                zoom: 150,
                pan: (-40, 12),
                select: vec!["b7".to_owned()],
            },
            ViewRecord::new(ViewKind::Device {
                device: DEVICE.to_owned(),
            }),
        ],
        current: 1,
    }
}

fn read(xml: &str) -> Views {
    views_of(Some(&parse_element(xml).unwrap()))
}

/// 16 S55: every part of a view is written and read back the same.
#[test]
fn views_round_trip_through_their_section() {
    let views = example();
    let element = views_element(&views).expect("not the default: written");
    assert_eq!(element.tag, SECTION);
    assert_eq!(element.attribute("current"), Some("1"));
    assert_eq!(views_of(Some(&element)), views);
    let text = crate::profile_model::actions::et_tostring(&element);
    assert!(
        text.contains(&format!(
            r#"<view kind="control" device="{DEVICE}" control="axis 1" zoom="150" x="-40" y="12">"#
        )),
        "{text}"
    );
    assert!(text.contains(r#"<hide unbound="all" />"#), "{text}");
    assert!(
        text.contains(r#"<hide unbound-mode="Default" />"#),
        "{text}"
    );
}

/// 16 S55: the default (the Overview alone, everything checked, no pan, no selection) writes no
/// section, and no section reads as the default.
#[test]
fn the_default_writes_nothing_and_no_section_reads_as_the_default() {
    assert!(Views::default().is_default());
    assert_eq!(views_element(&Views::default()), None);
    assert_eq!(views_of(None), Views::default());
    let mut panned = Views::default();
    panned.list[0].pan = (5, 0);
    assert!(!panned.is_default());
    assert!(views_element(&panned).is_some());
}

/// A view's id: "overview", "<device>/", "<device>/<control>".
#[test]
fn a_views_id_names_what_it_draws() {
    let ids: Vec<String> = example().list.iter().map(ViewRecord::id).collect();
    assert_eq!(
        ids,
        [
            "overview".to_owned(),
            format!("{DEVICE}/axis 1"),
            format!("{DEVICE}/")
        ]
    );
}

/// The reader is tolerant: a view of no known kind, a device view with no device and a control
/// view with no control are left out; the Overview moves first; a view met twice (its device in
/// another spelling) is kept once; a bad number reads as a new view's; the view shown stays the
/// same one.
#[test]
fn the_reader_keeps_only_whole_views_and_the_one_shown() {
    let views = read(&format!(
        r#"<views current="4">
            <view kind="window" zoom="100"/>
            <view kind="device" zoom="100"/>
            <view kind="control" device="{DEVICE}" control="axis 1" zoom="big" x="7"/>
            <view kind="overview" zoom="80"><hide mode="Combat"/><hide/><hide mode="Combat"/></view>
            <view kind="device" device="{DEVICE}"/>
            <view kind="control" device="{{{}}}" control="axis 1" zoom="300"/>
            <view kind="control" device="{DEVICE}"/>
        </views>"#,
        DEVICE.to_uppercase()
    ));
    let ids: Vec<String> = views.list.iter().map(ViewRecord::id).collect();
    assert_eq!(
        ids,
        [
            "overview".to_owned(),
            format!("{DEVICE}/axis 1"),
            format!("{DEVICE}/")
        ]
    );
    assert_eq!(views.current, 2, "the device view is still the one shown");
    assert_eq!(views.list[0].zoom, 80);
    let ViewKind::Overview(hidden) = &views.list[0].kind else {
        panic!("the Overview is first");
    };
    assert_eq!(hidden.modes, ["Combat"]);
    assert_eq!((views.list[1].zoom, views.list[1].pan), (ZOOM, (7, 0)));
}

/// No Overview in the file: one is put first. The view shown past the end is the last; one
/// that was left out is the Overview.
#[test]
fn the_overview_is_always_there_and_current_is_clamped() {
    let control = format!(r#"<view kind="control" device="{DEVICE}" control="axis 1"/>"#);
    let past = read(&format!(r#"<views current="9">{control}</views>"#));
    assert_eq!(past.list.len(), 2);
    assert!(matches!(past.list[0].kind, ViewKind::Overview(_)));
    assert_eq!(past.current, 1);
    let left_out = read(&format!(
        r#"<views current="1">{control}<view kind="nothing"/></views>"#
    ));
    assert_eq!(left_out.current, 0);
}

/// `Views::tidy` (the model's `set_views` uses it): duplicates go, the Overview is first, the
/// view shown is kept.
#[test]
fn tidy_makes_a_list_whole() {
    let device = ViewRecord::new(ViewKind::Device {
        device: DEVICE.to_owned(),
    });
    let mut views = Views {
        list: vec![device.clone(), device.clone()],
        current: 1,
    };
    views.tidy();
    assert_eq!(views.list.len(), 2);
    assert!(matches!(views.list[0].kind, ViewKind::Overview(_)));
    assert_eq!(views.list[1], device);
    assert_eq!(views.current, 1);
}
