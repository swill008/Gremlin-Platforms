// SPDX-License-Identifier: GPL-3.0-only

//! Every setter fires the change hook (01 S146, T23).

use super::*;

/// Every setter of the Trace tab's settings runs the `on_change` hooks, so an open tab
/// redraws for a change from anywhere (the API, Save Diagnostics' countdown). Fails on the old
/// code: device and control selections, Out-of-step, HidHide, Screen Saver Mode, Response Times,
/// OSC, the axis rate and Keep tracing on stayed silent.
#[test]
fn every_setter_fires_the_change_hook() {
    let (t, clock, dir) = make("hooks");
    let config = config_in(&dir, &clock);
    t.attach_config(config);
    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    t.on_change(move || {
        seen.fetch_add(1, Ordering::SeqCst);
    });
    let silent = |name: &str, run: &dyn Fn()| {
        let before = count.load(Ordering::SeqCst);
        run();
        assert!(
            count.load(Ordering::SeqCst) > before,
            "{name} stayed silent"
        );
    };
    silent("set_tick", &|| t.set_tick(DEV, Kind::Axis, 1, true));
    silent("set_device", &|| t.set_device(DEV, true));
    silent("set_device_all", &|| t.set_device_all(DEV, false));
    silent("set_oos", &|| t.set_oos(DEV, true));
    silent("set_hidhide", &|| t.set_hidhide(true));
    silent("set_screen_saver", &|| t.set_screen_saver(true));
    silent("set_window", &|| t.set_window(true));
    silent("set_timing", &|| t.set_timing(true));
    silent("set_response", &|| {
        t.set_response(ResponsePart::ALL[0], true)
    });
    silent("set_response_all", &|| t.set_response_all(true));
    silent("set_osc", &|| t.set_osc(OscArea::Inputs, true));
    silent("set_osc_all", &|| t.set_osc_all(true));
    silent("set_memory", &|| t.set_memory(MemoryPart::ALL[0], true));
    silent("set_memory_all", &|| t.set_memory_all(true));
    silent("set_qt_category", &|| {
        t.set_qt_category(QtCategory::ALL[0], true)
    });
    silent("set_qt_categories_all", &|| t.set_qt_categories_all(true));
    silent("set_row", &|| t.set_row(Row::ALL[0], true));
    silent("set_axis_rate", &|| {
        assert_eq!(t.set_axis_rate(2.0), "");
    });
    silent("set_keep_on", &|| t.set_keep_on(true));
    // The same through the category names the API uses.
    for category in t.categories() {
        silent(&category.name, &|| {
            assert!(t.set_category(&category.name, !category.ticked));
        });
    }
}

/// A new setter cannot stay silent: every `pub fn set_*` of the files that hold the Trace tab's
/// settings ends with `run_hooks` (the Qt rules flag, which is no tab setting, and `set_category`, which calls the others, are
/// left out).
#[test]
fn no_setter_is_written_without_the_change_hook() {
    for (file, source) in [
        ("switches.rs", include_str!("../switches.rs")),
        ("rows.rs", include_str!("../rows.rs")),
        ("storage.rs", include_str!("../storage.rs")),
    ] {
        for part in source.split("pub fn set_").skip(1) {
            let name: String = part.chars().take_while(|c| *c != '(').collect();
            if name == "qt_rules_outside" || name == "category" {
                continue;
            }
            // The body runs to the next public function (or the end of the impl).
            let body = part.split("\n    pub fn ").next().unwrap_or(part);
            assert!(
                body.contains("run_hooks"),
                "{file}: set_{name} does not run the change hooks"
            );
        }
    }
}
