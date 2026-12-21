// SPDX-License-Identifier: GPL-3.0-only

//! Calibration read from the input module and older data, and the reload triggers.

use std::fs;
use std::sync::{Arc, Mutex};

use serde_json::json;

use super::{stick, temp_folder, write_module, STICK};
use crate::event::{InputId, InputType};
use crate::modules::{
    default_calibration, read_modules, stored_guid_key, CalibrationFallback, Calibrations,
    ConnectedDevice, Curve, GateSources, InputModules,
};
use crate::sync::lock;

// util.with_center_calibration / no_center_calibration; calibration.curve_problem
#[test]
fn curves_calibrate_as_python_does() {
    assert_eq!(default_calibration(0), 0.0);
    assert_eq!(default_calibration(32767), 1.0);
    assert_eq!(default_calibration(-32768), -1.0);
    assert_eq!(default_calibration(99_999), 1.0);
    let centre = Curve {
        low: -1000,
        center_low: -100,
        center_high: 100,
        high: 1000,
        with_center: true,
    };
    assert_eq!(centre.apply(50), 0.0);
    assert_eq!(centre.apply(-550), -0.5);
    assert_eq!(centre.apply(550), 0.5);
    let slider = Curve {
        low: 0,
        center_low: 0,
        center_high: 0,
        high: 1000,
        with_center: false,
    };
    assert_eq!(slider.apply(250), -0.5);
    assert_eq!(slider.apply(-5), -1.0);
    assert_eq!(
        Curve::from_value(&json!([10, 0, 0, 5, true])),
        None,
        "low not below high"
    );
    assert_eq!(Curve::from_value(&json!([0, 50, 10, 100, 1])), None);
    assert_eq!(
        Curve::from_value(&json!([0, 50, 10, 100, false])).map(|c| c.with_center),
        Some(false)
    );
    assert_eq!(Curve::from_value(&json!([0, 1, 2])), None);
}

// calibration.values_for_device: the module file wins, else the fallback, else default;
// Keyboard / OSC files are not calibrated.
#[test]
fn calibration_comes_from_the_sticks_input_module() {
    let folder = temp_folder("calibration");
    write_module(
        &folder,
        "Test Stick",
        json!({"device": "Test Stick", "boundGuidLocal": stored_guid_key(STICK),
               "calibration": {"1": [-1000, -100, 100, 1000, true], "2": [5, 0, 0, 1, true]}}),
        Some(&stored_guid_key(STICK)),
    );
    let modules = read_modules(&folder);
    let fallback: CalibrationFallback = Arc::new(|_, axis| {
        (axis == 3).then_some(Curve {
            low: 0,
            center_low: 0,
            center_high: 0,
            high: 100,
            with_center: false,
        })
    });
    let curves = Calibrations::build(&modules, &[stick()], Some(fallback));
    assert_eq!(curves.apply(STICK, 1, 550), 0.5);
    // A bad curve in the file is dropped: the default.
    assert_eq!(curves.apply(STICK, 2, 32767), 1.0);
    assert_eq!(curves.apply(STICK, 3, 75), 0.5);
    assert_eq!(curves.apply(STICK, 4, -32768), -1.0);
    let inputs = InputModules::new();
    inputs.reload(
        &folder,
        &GateSources {
            sticks: vec![stick()],
            ..GateSources::default()
        },
        None,
    );
    assert_eq!(inputs.calibrate(STICK, 1, -550), -0.5);
    let _ = fs::remove_dir_all(&folder);
}

// calibration._as_tuple / values_for_device: the module's curve, else the older data's,
// else the default; a curve is looked up as str(int(axis)).
// HANG-FIX: the older data's curve is read once per (device, axis), not per event or per
// watch poll (the old program's `calibration.py` caches them; its reach is any device and axis).
// Fails on the old code: `curve` called the fallback on every call (one Config read each).
#[test]
fn the_older_data_is_read_once_per_device_and_axis() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let older: CalibrationFallback = Arc::new(move |_, axis| {
        counted.fetch_add(1, Ordering::SeqCst);
        (axis == 1).then_some(Curve {
            low: 0,
            center_low: 0,
            center_high: 0,
            high: 100,
            with_center: false,
        })
    });
    let base = temp_folder("cal-once");
    let inputs = InputModules::new();
    inputs.reload(
        &base,
        &GateSources {
            sticks: vec![stick()],
            ..GateSources::default()
        },
        Some(older),
    );
    let other = "7e570001-0001-7e57-7e57-0000000000ff";
    assert_eq!(calls.load(Ordering::SeqCst), 0, "nothing is read at build");
    for _ in 0..50 {
        assert_eq!(inputs.calibrate(STICK, 1, 50), 0.0);
        assert_eq!(inputs.calibrated(STICK, 1, 100), 1.0);
        assert_eq!(inputs.calibrated(STICK, 2, 32767), 1.0);
        // A device that is not a connected stick has the fallback too (the old program's reach).
        assert_eq!(inputs.calibrated(other, 1, 100), 1.0);
    }
    assert_eq!(
        calls.load(Ordering::SeqCst),
        3,
        "one call per (device, axis)"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn calibration_order_is_module_then_older_data_then_default() {
    let base = temp_folder("cal-order");
    write_module(
        &base,
        "Test Stick",
        json!({"device": "Test Stick", "boundGuidLocal": stored_guid_key(STICK),
               "calibration": {"01": [0, 10, 10, 100, true], "2": [0, 10, 10, 100, true],
                               "3": [0, 10, 10, 100, "x"], "4": [0, 200, 200, 100, true]}}),
        Some(&stored_guid_key(STICK)),
    );
    let older: CalibrationFallback = Arc::new(|_, axis| {
        (axis != 6).then_some(Curve {
            low: 0,
            center_low: 0,
            center_high: 0,
            high: 1000,
            with_center: false,
        })
    });
    let curves = Calibrations::build(&read_modules(&base), &[stick()], Some(older));
    // "01" is not axis 1: the older data's curve.
    assert_eq!(curves.apply(STICK, 1, 500), 0.0);
    assert_eq!(curves.apply(STICK, 2, 100), 1.0);
    // A truthy "x" is with centre; an unusable curve (centre outside) is dropped.
    assert_eq!(curves.apply(STICK, 3, 100), 1.0);
    assert_eq!(curves.apply(STICK, 4, 500), 0.0);
    // No usable curve anywhere: the default.
    assert_eq!(curves.apply(STICK, 6, 32767), 1.0);
    let _ = fs::remove_dir_all(&base);
}

// The gate and curves reload on config, profile and device changes (the signals).
#[test]
fn the_reload_triggers_read_the_files_and_devices_again() {
    let base = temp_folder("triggers");
    write_module(
        &base,
        "Test Stick",
        json!({"device": "Test Stick", "claim": {"buttons": [2]}}),
        Some(&stored_guid_key(STICK)),
    );
    let modules = InputModules::new();
    assert!(
        !modules.on_config_changed(),
        "nothing to read before configure"
    );
    let plugged = Arc::new(Mutex::new(Vec::<ConnectedDevice>::new()));
    let seen = plugged.clone();
    modules.configure(
        &base,
        Arc::new(move || GateSources {
            sticks: lock(&seen).clone(),
            ..GateSources::default()
        }),
        None,
    );
    let button = InputId::Index(2);
    assert!(!modules.allows(STICK, InputType::JoystickButton, &button));
    lock(&plugged).push(stick());
    assert!(modules.on_device_change());
    assert!(modules.allows(STICK, InputType::JoystickButton, &button));
    write_module(
        &base,
        "Test Stick",
        json!({"device": "Test Stick", "claim": {"buttons": [3]}}),
        Some(&stored_guid_key(STICK)),
    );
    assert!(modules.on_config_changed());
    assert!(!modules.allows(STICK, InputType::JoystickButton, &button));
    assert!(modules.allows(STICK, InputType::JoystickButton, &InputId::Index(3)));
    assert!(modules.on_profile_changed());
    let _ = fs::remove_dir_all(&base);
}

// event_handler.axis_value (D-02-Q7): an axis that hasn't moved is read from the driver
// once; one that has is not.
#[test]
fn an_axis_that_has_not_moved_is_read_from_the_driver_once() {
    let modules = InputModules::new();
    assert!(!modules.axis_seen(STICK, 1));
    assert_eq!(modules.first_axis_read(STICK, 1, || 32767), Some(1.0));
    assert_eq!(
        modules.first_axis_read(STICK, 1, || panic!("asked twice")),
        None
    );
    assert_eq!(modules.calibrate(STICK, 2, 0), 0.0);
    assert_eq!(
        modules.first_axis_read(STICK, 2, || panic!("moved already")),
        None
    );
    modules.forget_seen();
    assert!(!modules.axis_seen(STICK, 1));
}
