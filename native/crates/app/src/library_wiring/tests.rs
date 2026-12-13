// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library's owners over the test-mode program.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]
#![allow(clippy::disallowed_methods, reason = "tests wait in real time")]

use std::sync::Mutex;

use gremlin_core::device_pack::PackStore;
use gremlin_core::notices::Delivery;

use super::*;
use crate::program_screens::tests::world;

#[test]
fn the_store_lists_the_fake_stick_with_its_counts() {
    let w = world("lib-live");
    let library = w.install();
    let live = library.store.live_devices();
    assert!(
        live.iter().any(|d| !d.is_virtual && d.axis_count > 0),
        "the plugged-in fake stick: {live:?}"
    );
    w.finish();
}

#[test]
fn the_wires_read_the_output_modules_claims() {
    let w = world("lib-wires");
    let _library = w.install();
    let engine = w.runtime.engine().unwrap();
    let wires = ProgramWires {
        engine: Arc::downgrade(engine),
        owners: Arc::clone(&_library.owners),
    };
    // No output module claims vJoy 7, so nothing is allowed there; an unknown kind never is.
    assert!(!wires.vjoy_allows(7, "axis", 1));
    assert!(!wires.vjoy_allows(1, "knob", 1));
    assert_eq!(wires.vjoy_module_name(-1), "");
    w.finish();
}

#[test]
fn the_calendar_date_of_a_day_number_is_right() {
    assert_eq!(civil_from_days(0), (1970, 1, 1));
    assert_eq!(civil_from_days(19_723), (2024, 1, 1));
    assert_eq!(civil_from_days(-1), (1969, 12, 31));
}

#[test]
fn the_pack_window_announces_what_an_import_changed() {
    let w = world("lib-announce");
    let _library = w.install();
    let heard = Arc::new(Mutex::new(Vec::new()));
    for topic in [
        Topic::ConfigChanged,
        Topic::ProfileChanged,
        Topic::LogicalDeviceModified,
    ] {
        let heard = Arc::clone(&heard);
        w.notices.subscribe(
            topic,
            Delivery::Direct,
            Arc::new(move |_| heard.lock().unwrap().push(topic)),
        );
    }
    let os = ProgramPackOs {
        host: Arc::clone(&_library.host),
        store: Arc::clone(&_library.store),
        notices: Arc::clone(&w.notices),
        activity: Arc::new(ActivityLog::new()),
        desktop: Arc::new(crate::xbox_wiring::QuietDesktop),
    };
    os.announce(Changed::Undone {
        logical: true,
        osc: false,
    });
    let got = heard.lock().unwrap().clone();
    assert!(got.contains(&Topic::LogicalDeviceModified));
    assert!(got.contains(&Topic::ConfigChanged) && got.contains(&Topic::ProfileChanged));
    w.finish();
}

// ---- GAP-LIB: Forget, the divider and Move..., the pack's automatic copy -------------------

use gremlin_core::config::{PropertyType, Value as Setting};
use gremlin_core::fingerprint::plain_slug;
use gremlin_ui::backends::device_library::{LibraryOwners, SettingsChange};
use gremlin_ui::backends::device_pack::PackOwners;

const HIDDEN: (&str, &str, &str) = ("display", "status", "hidden-slugs");

/// Forget on a Device Library row forgets the device's Home card settings and records one
/// settings entry in History (Python: `device_forget.forget_device`). Fails on the old code:
/// `ProgramLibraryOs::forget` only logged an error, so the card stayed hidden and History held
/// nothing.
#[test]
fn forget_in_the_library_clears_the_cards_settings_and_records_history() {
    let w = world("lib-forget");
    let library = w.install();
    let (name, guid) = library.store.live_names().remove(0);
    let slug = plain_slug(&name);
    w.config
        .register(
            HIDDEN.0,
            HIDDEN.1,
            HIDDEN.2,
            PropertyType::String,
            Setting::Text(format!("{slug},other")),
            "Hidden Home cards.",
            serde_json::Map::new(),
            false,
        )
        .unwrap();
    library.library_owners.forget(&name, &guid);
    assert_eq!(
        w.config.value(HIDDEN.0, HIDDEN.1, HIDDEN.2).unwrap(),
        Setting::Text("other".to_owned()),
        "the device's card is no longer hidden; another device's stays"
    );
    let history = Arc::clone(&w.runtime.history().unwrap().history);
    assert!(
        !history.entries(Some("settings")).is_empty(),
        "forgetting is one settings entry in History"
    );
    w.finish();
}

/// The divider position of a Library window is kept in the window placement settings
/// (`global/internal/pane-splits`), so a restart finds it. Fails on the old code: it was kept
/// in a map in memory, so the setting never held it.
#[test]
fn the_librarys_divider_is_saved_in_the_placement_settings() {
    let w = world("lib-split");
    let library = w.install();
    library.library_owners.save_split("library", 0.37);
    assert!((library.library_owners.split_ratio("library", 0.5) - 0.37).abs() < 1e-9);
    let saved = w.config.value("global", "internal", "pane-splits").unwrap();
    let Setting::Text(text) = saved else {
        panic!("the divider setting is text: {saved:?}");
    };
    assert!(text.contains("\"library\": 0.37"), "{text}");
    w.finish();
}

/// Move... copies the Library into the new folder, remembers it in the folder setting, switches
/// the Library's files to it and removes the old own files; a folder inside the Library's is
/// refused. Fails on the old code: `move_folder` answered "cannot be moved here yet".
#[test]
fn moving_the_library_switches_its_folder() {
    let w = world("lib-move");
    crate::shell::start_steps::register_settings(&w.config, &w.folders).expect("registered");
    let library = w.install();
    let old = w.folders.library_dir();
    let list =
        br#"{"format": 1, "settings": {"keep": 5, "default_parts": ["setup"]}, "devices": []}"#;
    std::fs::write(old.join("library.json"), list).unwrap();
    let inside = old.join("inner");
    let refused = library.library_owners.set_settings(&SettingsChange {
        keep: None,
        default_parts: None,
        folder: Some(inside.display().to_string()),
    });
    let (kind, message) = refused.unwrap_err();
    assert_eq!(kind, "ValueError");
    assert!(
        message.contains("is inside the Device Library's folder"),
        "{message}"
    );

    let target = w.dir.join("moved library");
    library
        .library_owners
        .set_settings(&SettingsChange {
            keep: None,
            default_parts: None,
            folder: Some(target.display().to_string()),
        })
        .unwrap();
    assert_eq!(std::fs::read(target.join("library.json")).unwrap(), list);
    // The old own files are removed on a background thread (LIB-BG): wait for it.
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while old.join("library.json").exists() && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        !old.join("library.json").exists(),
        "the old own files are gone"
    );
    assert_eq!(
        library.library_owners.settings().folder,
        target.display().to_string()
    );
    // The setting remembers it, and the Library now writes there.
    assert_eq!(
        w.config
            .value("global", "files", "device-library-folder")
            .unwrap(),
        Setting::path(&target.display().to_string())
    );
    library
        .library_owners
        .set_settings(&SettingsChange {
            keep: Some(3),
            default_parts: None,
            folder: None,
        })
        .unwrap();
    let text = std::fs::read_to_string(target.join("library.json")).unwrap();
    assert!(text.contains("\"keep\": 3"), "{text}");
    w.finish();
}

/// Export / Import Device's automatic copy goes through the Library's autosave (Python:
/// `hardware_profile._autosave(name, guid, "pack", label, ...)`). Fails on the old code: the
/// answer was always the stub's "The automatic copy cannot be made here yet." and no copy was
/// made.
#[test]
fn the_pack_windows_automatic_copy_is_the_librarys_autosave() {
    let w = world("lib-autosave");
    let library = w.install();
    let (name, guid) = library.store.live_names().remove(0);
    let note = library
        .pack_owners
        .autosave(&name, &guid, "Autosave: before import");
    assert!(
        !note.contains("cannot be made here yet"),
        "the stub answered: {note}"
    );
    if note.is_empty() {
        let kept = library
            .host
            .library()
            .devices()
            .iter()
            .flat_map(|row| row.setups.iter())
            .any(|setup| setup.origin == "autosave");
        assert!(kept, "an autosave is in the Library");
    } else {
        assert!(
            note.starts_with("The autosave could not be kept"),
            "the Library's own refusal: {note}"
        );
    }
    w.finish();
}
