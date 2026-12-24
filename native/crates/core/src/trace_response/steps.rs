// SPDX-License-Identifier: GPL-3.0-only

//! The list of every timed step ([`STEPS`]), split out of its parent for the file size
//! limit. A pure move: the parent re-exports it.

use super::Part::{
    DeviceAnswers as A, DeviceMaps as M, Devices as D, ListsCards as L, LiveLog as G,
    ProfilesFiles as F, WindowsPages as W,
};
use super::{step, Part, Step, FIGURE_ID};

/// Every timed step, in one place. Opening and leaving a device's map first.
pub const STEPS: &[Step] = &[
    // The whole actions (QML brackets).
    step(
        "window.map_editor_open",
        W,
        "Open the Device Mapping Editor",
    ),
    step(
        "window.map_editor_switch",
        W,
        "Leave a device's map and open another",
    ),
    step(
        "window.map_editor_blank",
        W,
        "Leave a device's map for an empty editor",
    ),
    step("window.map_editor_offer_recovery", W, "Offer unsaved edits"),
    // loadLive and what it does (QML brackets).
    step("map.load_live", M, "Load the map"),
    step("map.parse", M, "Read the map's text"),
    step("map.hydrate", M, "Give the map's pictures their addresses"),
    step("map.apply_ui", M, "Apply the saved view and grid"),
    step(
        "card.swap",
        M,
        "Destroy the old map card and create the new one",
    ),
    step("card.create", M, "Create the map card"),
    step(
        "window.first_paint",
        W,
        "Show the loaded map (main thread side, to the second frame)",
    ),
    // The backend calls the map makes (Rust).
    step("map.set_device", M, "Tell the map which device it is"),
    step("map.profile_modes", M, "List the profile's modes"),
    step("map.chips", M, "Find the controls' chips"),
    step("map.chips_key", M, "Check whether the chips changed"),
    step("map.action_labels", M, "Name the actions of the controls"),
    step("map.device_controls", M, "List the device's controls"),
    step("map.saved_layouts", M, "List the saved layouts"),
    step(
        "map.mapped_reload",
        M,
        "Find what the device's controls are mapped to",
    ),
    step("map.photo_url", M, "Find the device's photo"),
    step("map.photo_adjust", M, "Adjust a photo"),
    step("map.picture_url", M, "Find a picture's address"),
    step("map.picture_aspect", M, "Measure a picture"),
    step("map.picture_size", M, "Read a picture's size"),
    step("map.cancel_edit", M, "Drop the edit folder"),
    // Files.
    step("file.module_read", F, "Read the module file"),
    step(
        "file.recover_edit",
        F,
        "Look for an edit that never finished",
    ),
    step("file.load_recovery", F, "Read the kept unsaved edit"),
    step("file.clear_recovery", F, "Remove the kept unsaved edit"),
    // Devices.
    step("dev.list", D, "List the devices"),
    step("dev.list_rows", D, "Read the device list"),
    step(
        "dev.hardware_key",
        D,
        "Ask what the device reports about itself",
    ),
    step(
        "dev.watched_vjoy",
        D,
        "Find the vJoy devices the device sends to",
    ),
    step(
        "dev.vjoy_state",
        D,
        "Read the vJoy devices' state (takes the output module's lock)",
    ),
    step("dev.pair_guid", D, "Pair the card with the device"),
    step("dev.vjoy_poll", D, "Poll the vJoy devices"),
    step("dev.live_value", D, "Read a live input value"),
    step("dev.plugged_in", D, "Ask whether the device is plugged in"),
    step(
        "dev.axis_positions",
        D,
        "Read the stick's own axis positions",
    ),
    step("dev.mapped_rows", D, "List the device's mapped inputs"),
    step("dev.input_refs", A, "Read what an input's bindings send"),
    step(
        "dev.output_modules",
        A,
        "Find the output module that drives each vJoy",
    ),
    step(
        "map.usages_batch",
        L,
        "Find what every control is mapped to",
    ),
    // Every other window and page (01 S205): the one owner of each, so a new window or
    // page is timed without anyone remembering it.
    step("window.open", W, "Open a window"),
    step("window.compile", W, "Load the window's QML file"),
    step(
        "window.create",
        W,
        "Create the window and run its start-up code",
    ),
    step("window.show", W, "Show the window"),
    step("window.first_frame", W, "First paint of a window"),
    step("page.switch", W, "Switch the main window's page"),
    step("page.first_frame", W, "First paint of a page"),
    step(
        "start.first_frame",
        W,
        "Start the program, to the main window's first paint",
    ),
    step(
        "start.second_copy",
        W,
        "Check for a second copy of the program",
    ),
    step(
        "start.build_app",
        W,
        "Build the program, its engine and its main window",
    ),
    step(
        "start.services",
        W,
        "Start OSC, Screen Saver Mode and the control API",
    ),
    step("list.library", W, "Build the Device Library's list"),
    step("list.history", W, "Build the History list"),
    step("list.health", W, "Build the Health list"),
    step("list.search_index", W, "Build the Search index"),
    step("list.search_open", W, "Index the open profile again"),
    step("list.scripts", W, "List the profile's scripts"),
    step("list.xbox_page", L, "Build the Xbox page"),
    step("list.bindings_rows", L, "Build the Device Bindings rows"),
    step("list.home_cards", L, "Build the Home cards"),
    step("list.vjoy_picker", L, "List the vJoy devices for a picker"),
    step("list.hidhide_rows", L, "Build the HidHide rows"),
    step("list.live_log_load", G, "Load the Live Log's lines"),
    step("list.live_log_draw", G, "Show the Live Log's lines"),
    step("list.live_log_refresh", G, "Refresh the Live Log's lines"),
    // Profiles and files.
    step("profile.load", F, "Load a profile"),
    step(
        "profile.read",
        F,
        "Read the profile file into a new profile",
    ),
    step("profile.read_file", F, "Read the profile's file"),
    step("profile.parse", F, "Read the profile's text"),
    step("profile.adopt", F, "Make the loaded profile the open one"),
    step(
        "profile.recovery_check",
        F,
        "Look for an unsaved copy of the profile",
    ),
    step("profile.save", F, "Save the profile"),
    step("profile.write", F, "Check the profile and write its file"),
    step("profile.history", F, "Record the save in History"),
    step(
        "profile.save_other",
        F,
        "Save the other files with the profile",
    ),
    step("file.autosave", F, "Keep an unsaved copy of the profile"),
    step("file.module_load", F, "Read a module file to change it"),
    step("file.module_write", F, "Write a module file"),
    step("pack.import", F, "Import a device pack"),
    step("pack.export_build", F, "Build a device pack"),
    step("pack.export_write", F, "Write and check a device pack"),
    step("run.start", F, "Start the profile"),
    step("run.stop", F, "Stop the profile"),
    step("run.scripts_load", F, "Load the scripts for the profile"),
    step("run.build", F, "Build the profile's wiring"),
    step(
        "run.open_outputs",
        F,
        "Open the output devices for the profile",
    ),
    step("run.initial_values", F, "Write the vJoy initial values"),
    // Devices.
    step("dev.scan", D, "Scan the devices"),
    step("dev.scan_list", D, "Ask the driver for the joysticks"),
    step("dev.vjoy_list", D, "List the vJoy devices"),
    step(
        "dev.facts_snapshot",
        A,
        "Make the device answers for one window build",
    ),
    step("dev.joystick_list", A, "List the joysticks"),
    step("dev.vjoy_layout", A, "Read a vJoy device's layout"),
    step("dev.process_list", L, "List the running programs"),
    step("dev.driver_version", D, "Read a driver's version"),
    step("dev.hidhide_query", D, "Ask HidHide"),
    step("dev.ssm_switch", D, "Screen Saver Mode switches devices"),
    // The program's start (01 S230): the one figure, then the steps from the logs opening on.
    step(
        FIGURE_ID,
        Part::Startup,
        "process start until the logs opened",
    ),
    step("startup.settings", Part::Startup, "settings read"),
    step("startup.qt_app", Part::Startup, "Qt application made"),
    step("startup.devices", Part::Startup, "devices found"),
    step("startup.drivers", Part::Startup, "output drivers opened"),
    step("startup.qml_engine", Part::Startup, "QML engine made"),
    step("startup.main_window", Part::Startup, "main window loaded"),
    step(
        "startup.first_frame",
        Part::Startup,
        "main window's first frame",
    ),
    step("startup.profile", Part::Startup, "profile loaded"),
    step(
        "startup.services",
        Part::Startup,
        "control API, OSC and plugins started",
    ),
    step("startup.run", Part::Startup, "Profile started"),
    // A window or page open's steps (01 S229).
    step(
        "open.command",
        Part::CallsPerWindowOpen,
        "command to component",
    ),
    step("open.create", Part::CallsPerWindowOpen, "window made"),
    step("open.first_frame", Part::CallsPerWindowOpen, "first frame"),
];
