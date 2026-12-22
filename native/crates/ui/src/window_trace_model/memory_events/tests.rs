// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn run(
    steps: impl FnOnce(&mut HeldCloses, &mut Vec<(MemoryEvent, String)>),
) -> Vec<(MemoryEvent, String)> {
    let mut held = HeldCloses::default();
    let mut lines = Vec::new();
    steps(&mut held, &mut lines);
    lines
}

fn send(
    held: &mut HeldCloses,
    on: bool,
    kind: &str,
    label: &str,
    out: &mut Vec<(MemoryEvent, String)>,
) {
    dispatch(held, on, kind, label, &mut |e, l| {
        out.push((e, l.to_owned()))
    });
}

// Fails on the old code: no event routing existed, a page load wrote nothing.
#[test]
fn a_known_key_is_written_with_its_label() {
    let lines = run(|h, out| {
        send(h, true, "page-loaded", "Home", out);
        send(h, true, "window-opened", "Device Mapping Editor", out);
        send(h, true, "tray-out", "", out);
    });
    assert_eq!(
        lines,
        [
            (MemoryEvent::PageLoaded, "Home".to_owned()),
            (
                MemoryEvent::WindowOpened,
                "Device Mapping Editor".to_owned()
            ),
            (MemoryEvent::TrayOut, String::new()),
        ]
    );
}

// Fails on the old code: an unknown key was not a thing; it must do nothing.
#[test]
fn an_unknown_key_does_nothing() {
    let lines = run(|h, out| send(h, true, "page-exploded", "Home", out));
    assert!(lines.is_empty());
}

// Off means off: nothing written and nothing held while the tracer is off.
#[test]
fn nothing_is_written_or_held_while_tracing_is_off() {
    let lines = run(|h, out| {
        send(h, false, "page-loaded", "Home", out);
        send(h, false, "window-closed", "Options", out);
        assert!(h.take().is_empty());
    });
    assert!(lines.is_empty());
}

// Decision 12: the close line comes after the release it asked for.
#[test]
fn a_close_is_written_after_the_release_that_ran() {
    let lines = run(|h, out| {
        send(h, true, "window-closed", "Options", out);
        assert!(out.is_empty(), "held, not written yet");
        after_release(h, true, &mut |e, l| out.push((e, l.to_owned())));
    });
    assert_eq!(lines, [(MemoryEvent::WindowClosed, "Options".to_owned())]);
}

// A skipped release drops the held close (it is not carried to the next one).
#[test]
fn a_skipped_release_drops_the_held_close() {
    let lines = run(|h, out| {
        send(h, true, "window-closed", "Options", out);
        after_release(h, false, &mut |e, l| out.push((e, l.to_owned())));
        after_release(h, true, &mut |e, l| out.push((e, l.to_owned())));
    });
    assert!(lines.is_empty());
}

// Several closes before one release: all written in order; the held list is bounded.
#[test]
fn closes_before_one_release_are_all_written_in_order_and_bounded() {
    let lines = run(|h, out| {
        for n in 0..(HELD_MAX + 3) {
            send(h, true, "window-closed", &format!("w{n}"), out);
        }
        after_release(h, true, &mut |e, l| out.push((e, l.to_owned())));
    });
    assert_eq!(lines.len(), HELD_MAX);
    assert_eq!(lines[0].1, "w3");
    assert_eq!(lines[HELD_MAX - 1].1, format!("w{}", HELD_MAX + 2));
}
