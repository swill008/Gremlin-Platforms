// SPDX-License-Identifier: GPL-3.0-only

//! The System row's line texts, screen comparison and clock jump rule (01 S228). None of these
//! exist on today's code (the module is new), so every test fails to compile there.

use super::*;

fn screen(name: &str, w: u32, h: u32, scale: u32) -> Screen {
    Screen {
        name: name.to_owned(),
        size: [w, h],
        scale,
    }
}

#[test]
fn a_changed_screen_line_names_size_and_scale_before_and_after() {
    let event = SystemEvent::ScreenChanged {
        name: r"\\.\DISPLAY2".to_owned(),
        before: ([2560, 1440], 150),
        after: ([3840, 2160], 150),
    };
    assert_eq!(
        line(&event),
        r"display \\.\DISPLAY2 changed: 2560x1440 at 150 % -> 3840x2160 at 150 %"
    );
}

#[test]
fn every_event_has_its_own_line() {
    let events = [
        SystemEvent::Sleep,
        SystemEvent::Wake,
        SystemEvent::DisplayOff,
        SystemEvent::DisplayOn,
        SystemEvent::Locked,
        SystemEvent::Unlocked,
        SystemEvent::RemoteStart,
        SystemEvent::RemoteEnd,
        SystemEvent::ScreenAdded {
            name: "D1".to_owned(),
            size: [1920, 1080],
            scale: 100,
        },
        SystemEvent::ScreenRemoved {
            name: "D1".to_owned(),
        },
        SystemEvent::ClockJump { seconds: 3.54 },
    ];
    let lines: Vec<String> = events.iter().map(line).collect();
    for (i, a) in lines.iter().enumerate() {
        assert!(!a.is_empty());
        for b in &lines[i + 1..] {
            assert_ne!(a, b);
        }
    }
    assert_eq!(lines[8], "display D1 added: 1920x1080 at 100 %");
    assert_eq!(lines[9], "display D1 removed");
    assert_eq!(lines[10], "clock jumped forward 3.5 s");
    assert_eq!(
        line(&SystemEvent::ClockJump { seconds: -10.0 }),
        "clock jumped back 10.0 s"
    );
}

#[test]
fn screen_lists_compare_by_name() {
    let before = vec![screen("D1", 1920, 1080, 100), screen("D2", 2560, 1440, 150)];
    assert!(diff_screens(&before, &before).is_empty());

    let after = vec![screen("D1", 1920, 1080, 100), screen("D2", 3840, 2160, 150)];
    assert_eq!(
        diff_screens(&before, &after),
        vec![SystemEvent::ScreenChanged {
            name: "D2".to_owned(),
            before: ([2560, 1440], 150),
            after: ([3840, 2160], 150),
        }]
    );

    let scale_only = vec![screen("D1", 1920, 1080, 125), screen("D2", 2560, 1440, 150)];
    assert_eq!(diff_screens(&before, &scale_only).len(), 1);

    let swapped = vec![screen("D1", 1920, 1080, 100), screen("D3", 1280, 720, 100)];
    assert_eq!(
        diff_screens(&before, &swapped),
        vec![
            SystemEvent::ScreenRemoved {
                name: "D2".to_owned()
            },
            SystemEvent::ScreenAdded {
                name: "D3".to_owned(),
                size: [1280, 720],
                scale: 100
            },
        ]
    );
}

#[test]
fn the_clock_jumps_only_past_two_seconds() {
    assert_eq!(clock_jump(10.0, 10.0), None);
    assert_eq!(clock_jump(11.9, 10.0), None);
    assert_eq!(clock_jump(10.0, 11.9), None);
    assert_eq!(clock_jump(13.0, 10.0), Some(3.0));
    assert_eq!(clock_jump(10.0, 20.0), Some(-10.0));
}
