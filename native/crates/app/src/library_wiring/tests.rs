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
        osc_files: Arc::clone(w.runtime.osc_files().unwrap()) as Arc<dyn OscFilesOwner>,
    };
    // No output module claims vJoy 7, so nothing is allowed there; an unknown kind never is.
    assert!(!wires.vjoy_allows(7, "axis", 1));
    assert!(!wires.vjoy_allows(1, "knob", 1));
    assert_eq!(wires.vjoy_module_name(-1), "");
    w.finish();
}

/// An export through the program's own wires (not a test env): a keyboard condition and a
/// Send OSC action are written with the program's key layout and OSC file (spec 08 Device
/// Pack and 10 Device Library: an export / saved setup keeps its bindings). With no key
/// layout the condition failed to write and was dropped, and Send OSC kept a stale name.
#[test]
fn the_program_wires_write_keyboard_conditions_and_send_osc_names() {
    crate::test_registry::ensure_registry();
    use gremlin_core::device_zip::collect_wires;
    use gremlin_core::profile_model::{LoadContext, ProfileModel};

    let w = world("lib-wires-export");
    let library = w.install();
    let engine = w.runtime.engine().unwrap();
    let osc_files = Arc::clone(w.runtime.osc_files().unwrap()) as Arc<dyn OscFilesOwner>;
    let wires = ProgramWires {
        engine: Arc::downgrade(engine),
        owners: Arc::clone(&library.owners),
        osc_files: Arc::clone(&osc_files),
    };
    let target = osc_files.read_targets().unwrap().remove(0);
    let (id, name) = (
        target["id"].as_str().unwrap().to_owned(),
        target["name"].as_str().unwrap().to_owned(),
    );
    let text = format!(
        r#"<?xml version="1.0" ?>
<profile version="17">
    <inputs>
        <input>
            <device-id>11111111-2222-3333-4444-555555555555</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>5</input-id>
            <binding id="aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa">
                <behavior>button</behavior>
                <connect id="dddddddd-dddd-dddd-dddd-dddddddddddd" to="cccccccc-cccc-cccc-cccc-cccccccccccc"/>
            </binding>
        </input>
    </inputs>
    <settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings>
    <library>
        <action id="cccccccc-cccc-cccc-cccc-cccccccccccc" type="condition">
            <property type="string"><name>logical-operator</name><value>any</value></property>
            <condition>
                <property type="string"><name>condition-type</name><value>keyboard</value></property>
                <comparator>
                    <property type="string"><name>comparator-type</name><value>pressed</value></property>
                    <property type="bool"><name>is-pressed</name><value>True</value></property>
                </comparator>
                <input>
                    <property type="int"><name>scan-code</name><value>30</value></property>
                    <property type="bool"><name>is-extended</name><value>False</value></property>
                </input>
            </condition>
            <property type="string"><name>action-label</name><value>Condition</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
            <place x="220" y="40"/>
            <connect id="eeeeeeee-eeee-eeee-eeee-eeeeeeeeeeee" point="true" to="bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb"/>
        </action>
        <action id="bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb" type="send-osc">
            <property type="string"><name>target</name><value>{id}</value></property>
            <property type="string"><name>target-name</name><value>stale name</value></property>
            <property type="string"><name>address</name><value>/x</value></property>
            <property type="string"><name>action-label</name><value>Send OSC</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>press</value></property>
            <place x="440" y="40"/>
        </action>
    </library>
    <modes><mode>Default</mode></modes>
    <devices/>
</profile>"#
    );
    // The program's own action rules carry the write hooks (no rules: the XML is copied as is).
    // Every action carries its label and activation mode, as the program saves them: the
    // hooks read both (the old program's `from_xml`), and an action without them is left out.
    let context = LoadContext {
        rules: Some(Arc::new(gremlin_actions::validity::rules())),
        ..LoadContext::default()
    };
    let model = ProfileModel::load(&text, None, &context).unwrap();
    let out = collect_wires(&model, "11111111-2222-3333-4444-555555555555", None, &wires);
    let actions: Vec<&str> = out["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        actions.iter().any(|a| a.contains("type=\"condition\"")
            && a.contains("<name>scan-code</name><value>30</value>")),
        "the keyboard condition is written: {actions:?}"
    );
    // The boxes' connections and places go with them (16 S97).
    assert!(
        actions.iter().any(|a| a.contains("type=\"condition\"")
            && a.contains("point=\"true\"")
            && a.contains("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb")
            && a.contains("x=\"220\"")),
        "the condition's connection and place are written: {actions:?}"
    );
    let osc = actions
        .iter()
        .find(|a| a.contains("type=\"send-osc\""))
        .unwrap_or_else(|| panic!("the Send OSC action is written: {actions:?}"));
    assert!(
        osc.contains(&format!("<name>target-name</name><value>{name}</value>")),
        "the target's current name: {osc}"
    );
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
/// settings entry in History (the old program: `device_forget.forget_device`). Fails on the old code:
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
    let error = refused.unwrap_err();
    assert!(
        error
            .detail()
            .contains("is inside the Device Library's folder"),
        "{error}"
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

/// Export / Import Device's automatic copy goes through the Library's autosave (the old program:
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
            note.starts_with("The autosave couldn't be kept"),
            "the Library's own refusal: {note}"
        );
    }
    w.finish();
}

/// 08 S61 / gripe 40: a missing vJoy driver is named when a file is opened. The world's vJoy
/// driver check always answered "no problem", so the note read "isn't set up" or nothing.
#[test]
fn a_missing_vjoy_driver_is_named_in_the_driver_notes() {
    use gremlin_core::device_pack::{driver_notes, PackWorld};
    use gremlin_core::test_drivers::{set, State};
    use std::collections::BTreeSet;

    let w = world("lib-vjoy-missing");
    let library = w.install();
    let engine = w.runtime.engine().unwrap();
    let world = ProgramWorld::new(
        engine,
        engine.xbox_bus(),
        Arc::clone(&library.owners),
        Arc::clone(w.runtime.osc_files().unwrap()) as Arc<dyn OscFilesOwner>,
    );
    set("vjoy", State::Missing);
    let (problem, hint) = world.vjoy_driver_problem();
    let notes = driver_notes(&world, &BTreeSet::from([1]), false);
    set("vjoy", State::Installed);
    assert_eq!(problem, "vJoy isn't installed or isn't running.");
    assert_eq!(hint, "Install vJoy, then restart the program.");
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].starts_with("vJoy isn't installed or isn't running."),
        "{notes:?}"
    );
    assert_eq!(world.vjoy_driver_problem().0, "");
    w.finish();
}

/// C3 (the lead: "the report says 'Added' only when it really is"): the Device Pack's save of a
/// damaged Logical Device file is a refusal with the store's own sentence, not a success, so the
/// import doesn't say "Added to the Logical Device" (core takes the made inputs back out). FAILS
/// on ea1c74c7f: the refusal (`Ok(false)`) was turned into `Ok(())`.
#[test]
fn a_refused_logical_device_save_is_a_refusal_with_the_stores_sentence() {
    use gremlin_core::device_pack::PackWorld;
    use gremlin_core::event::InputType;

    let w = world("lib-ld-refused");
    let library = w.install();
    let engine = w.runtime.engine().unwrap();
    let world = ProgramWorld::new(
        engine,
        engine.xbox_bus(),
        Arc::clone(&library.owners),
        Arc::clone(w.runtime.osc_files().unwrap()) as Arc<dyn OscFilesOwner>,
    );
    // This test damages the Logical Device's file on purpose.
    engine.rules_off();
    let path = library.owners.logical.file_path().unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "}{").unwrap();
    let (uid, _) = world
        .logical_create(InputType::JoystickButton, 7, None)
        .unwrap();
    assert_eq!(
        world.logical_save(),
        Err(gremlin_core::logical_device::damaged_file_sentence(&path))
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "}{",
        "never saved over"
    );
    world.logical_remove(&uid);
    w.finish();
}
