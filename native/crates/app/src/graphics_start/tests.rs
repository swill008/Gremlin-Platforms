// SPDX-License-Identifier: GPL-3.0-only

//! The start's graphics choices (01 S221-S223, S246) over a fake Qt: the saved setting picks
//! software drawing, the two start switches reach the window filter, software drawing wins over
//! the shared device, the shared device asks for the basic render loop, GDI text is on by default
//! and reaches Qt's argument list only where no other platform is named, and each choice says so
//! in system.log. The settings come from the program's own registry; nothing is written (a
//! virtual clock never fires the deferred save).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::VirtualClock;
use log::Level;

use super::*;
use crate::log_capture::capture;

/// The calls a plan made, in order.
#[derive(Default)]
struct FakeQt {
    calls: Mutex<Vec<String>>,
}

impl GraphicsQt for FakeQt {
    fn use_software(&self) {
        self.calls.lock().unwrap().push("software".to_owned());
    }

    fn follow_windows(&self, release_hidden: bool, shared_device: bool) {
        self.calls.lock().unwrap().push(format!(
            "follow release={release_hidden} shared={shared_device}"
        ));
    }
}

fn calls_of(plan: &Plan) -> Vec<String> {
    let qt = FakeQt::default();
    apply(plan, &qt);
    qt.calls.into_inner().unwrap()
}

/// The program's settings, registered as at start.
fn config() -> Config {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "gremlin-graphics-start-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let config = Config::open(
        dir.join("configuration.json"),
        Arc::new(VirtualClock::starting_now()),
    );
    let here = dir.display().to_string();
    gremlin_core::settings_registry::register_with(&config, &here, &here).unwrap();
    config
}

fn flags(args: &[&str]) -> StartFlags {
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    StartFlags::read(&args, false)
}

fn set_software(config: &Config, on: bool) {
    let (section, group, name) = SOFTWARE_DRAWING;
    config.set(section, group, name, Value::Bool(on)).unwrap();
}

/// 01 S223: Draw with the processor (software) is a registered setting, off by default; at a
/// start where it is on, the program asks Qt for software drawing (and nothing else), and at a
/// start where it is off it asks for nothing. Fails on the old code: the setting was not
/// registered and no start step read it.
#[test]
fn the_setting_picks_software_drawing_at_the_next_start() {
    let config = config();
    let (section, group, name) = SOFTWARE_DRAWING;
    assert_eq!(
        config.value(section, group, name).unwrap(),
        Value::Bool(false)
    );
    let none = flags(&[]);
    assert!(calls_of(&plan(Some(&config), &none)).is_empty());

    // Switched on in Options: the next start reads it.
    set_software(&config, true);
    let next = plan(Some(&config), &none);
    assert!(next.software);
    assert_eq!(calls_of(&next), ["software"]);

    // No settings (a start that failed before they opened): Qt's own drawing.
    assert!(!plan(None, &none).software);
}

/// 01 S221, S222: each start switch reaches the window filter, both together in one call; with
/// neither, no filter is installed (off means off). Fails on the old code: the switches were not
/// read and there was no filter.
#[test]
fn the_start_switches_reach_the_window_filter() {
    let config = config();
    let release = plan(Some(&config), &flags(&["--release-hidden-graphics"]));
    assert_eq!(calls_of(&release), ["follow release=true shared=false"]);
    let shared = plan(Some(&config), &flags(&["--shared-graphics-device"]));
    assert_eq!(calls_of(&shared), ["follow release=false shared=true"]);
    let both = plan(
        Some(&config),
        &flags(&["--release-hidden-graphics", "--shared-graphics-device"]),
    );
    assert_eq!(calls_of(&both), ["follow release=true shared=true"]);
    assert!(calls_of(&plan(Some(&config), &flags(&[]))).is_empty());
}

/// Software drawing wins over the shared device (contract 4.6): with the setting on, the shared
/// switch is dropped and software drawing is asked for before the filter. Fails on the old code:
/// there was no plan.
#[test]
fn software_drawing_wins_over_the_shared_device() {
    let config = config();
    set_software(&config, true);
    let shared_only = plan(Some(&config), &flags(&["--shared-graphics-device"]));
    assert!(!shared_only.shared_device);
    assert_eq!(calls_of(&shared_only), ["software"]);
    let both = plan(
        Some(&config),
        &flags(&["--release-hidden-graphics", "--shared-graphics-device"]),
    );
    assert_eq!(
        calls_of(&both),
        ["software", "follow release=true shared=false"]
    );
}

/// 01 S222: the shared device asks for the basic render loop before the application is made (a
/// device context is safe on one thread only); the hidden-graphics switch alone and no switch
/// leave the render loop as it is. Fails on the old code: there was no render loop choice.
#[test]
fn only_the_shared_device_asks_for_the_basic_render_loop() {
    assert_eq!(
        render_loop(&flags(&["--shared-graphics-device"])),
        Some("basic")
    );
    assert_eq!(render_loop(&flags(&["--release-hidden-graphics"])), None);
    assert_eq!(render_loop(&flags(&[])), None);
}

/// Each choice in force is one system.log line: the switches as Warnings, software drawing as
/// Info, and a shared switch that software drawing overrode says it was not used. Nothing is
/// written for a start with no choice. Fails on the old code: there were no such lines.
#[test]
fn each_choice_says_so_in_system_log() {
    let config = config();
    let both = flags(&["--release-hidden-graphics", "--shared-graphics-device"]);
    let lines = capture(|| log_plan(&plan(Some(&config), &both), &both));
    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert!(lines
        .iter()
        .all(|l| l.target == "system" && l.level == Level::Warn));
    assert!(texts[0].contains("--release-hidden-graphics"));
    assert!(texts[1].contains("one shared graphics device"));

    set_software(&config, true);
    let lines = capture(|| log_plan(&plan(Some(&config), &both), &both));
    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts.len(), 3, "{texts:?}");
    assert_eq!(lines[0].level, Level::Info);
    assert!(texts[0].contains("Draw with the processor (software)"));
    assert!(texts[2].contains("--shared-graphics-device not used"));

    let none = flags(&[]);
    set_software(&config, false);
    assert!(capture(|| log_plan(&plan(Some(&config), &none), &none)).is_empty());
}

fn argv(args: &[&str]) -> Vec<String> {
    std::iter::once("gremlin.exe")
        .chain(args.iter().copied())
        .map(str::to_owned)
        .collect()
}

const GDI_ARGS: [&str; 2] = ["-platform", "windows:fontengine=gdi"];

/// 01 S246: Draw text with Windows GDI is a registered setting, on by default (also with no
/// settings at all); switched off in Options, the next start reads it as off. Fails on the old
/// code: the setting was not registered (`config.value` was an error) and no start step read it.
#[test]
fn gdi_text_is_on_by_default_and_read_at_the_next_start() {
    let config = config();
    let (section, group, name) = GDI_TEXT;
    assert_eq!(
        config.value(section, group, name).unwrap(),
        Value::Bool(true)
    );
    assert!(gdi_text(Some(&config)));
    assert!(gdi_text(None));
    config
        .set(section, group, name, Value::Bool(false))
        .unwrap();
    assert!(!gdi_text(Some(&config)));
}

/// 01 S246: with the setting on (its default) the start asks Qt for the Windows platform with
/// its GDI font database through Qt's own argument list; with it off the start asks for
/// nothing (DirectWrite, as before). Fails on the old code: the start never asked for
/// `fontengine=gdi`.
#[test]
fn the_start_asks_for_gdi_text_when_on_and_not_when_off() {
    let config = config();
    let start = argv(&["--start-minimized"]);
    let on = text_drawing(gdi_text(Some(&config)), &start, None);
    assert_eq!(on, TextDrawing::Gdi);
    assert_eq!(on.qt_args(), GDI_ARGS);

    let (section, group, name) = GDI_TEXT;
    config
        .set(section, group, name, Value::Bool(false))
        .unwrap();
    let off = text_drawing(gdi_text(Some(&config)), &start, None);
    assert_eq!(off, TextDrawing::DirectWrite);
    assert!(off.qt_args().is_empty());
    // Off stays off whatever else names the platform.
    assert_eq!(
        text_drawing(false, &start, Some("windows")),
        TextDrawing::DirectWrite
    );
}

/// 01 S246: the font option goes with the Windows platform (`windows:fontengine=gdi`, also for a
/// test copy on a named screen, which has no platform variable), never replaces the off-screen
/// platform (a test copy with no screen, a `-platform offscreen` argument, a fallback list that
/// starts with it), and a platform named outside the program (the variable or a `-platform`
/// argument) wins. Fails on the old code: there was no such choice.
#[test]
fn gdi_text_goes_with_windows_and_leaves_offscreen_and_outside_platforms_alone() {
    let start = argv(&[]);
    // No platform named: the Windows platform with the GDI font database.
    let gdi = text_drawing(true, &start, None);
    assert_eq!(gdi.qt_args(), GDI_ARGS);
    assert!(GDI_TEXT_PLATFORM.starts_with("windows:"));
    // An empty variable is no platform (Qt ignores it).
    assert_eq!(text_drawing(true, &start, Some("")), TextDrawing::Gdi);

    // Off-screen stays off-screen: nothing is added.
    for (args, env) in [
        (argv(&[]), Some("offscreen")),
        (argv(&[]), Some("OffScreen")),
        (argv(&[]), Some("offscreen;minimal")),
        (argv(&["-platform", "offscreen"]), None),
        (argv(&["--platform", "offscreen"]), Some("windows")),
    ] {
        let choice = text_drawing(true, &args, env);
        assert_eq!(choice, TextDrawing::OffScreen, "{args:?} {env:?}");
        assert!(choice.qt_args().is_empty());
    }

    // A platform set outside the program wins.
    let outside = text_drawing(true, &start, Some("windows:dpiawareness=1"));
    assert_eq!(
        outside,
        TextDrawing::Outside("windows:dpiawareness=1".to_owned())
    );
    assert!(outside.qt_args().is_empty());
    assert_eq!(
        text_drawing(true, &start, Some("windows")),
        TextDrawing::Outside("windows".to_owned())
    );
    let argument = text_drawing(true, &argv(&["-platform", "windows"]), None);
    assert_eq!(
        argument,
        TextDrawing::PlatformArgument("windows".to_owned())
    );
    assert!(argument.qt_args().is_empty());
}

/// 01 S246: GDI text says so in system.log (Info), an off-screen copy says it is not used
/// (Info), a platform named outside says it wins (Warning, naming it, as S219 does for
/// `QT_LOGGING_RULES`), and the setting off writes nothing. Fails on the old code: there were no
/// such lines.
#[test]
fn each_text_drawing_choice_says_so_in_system_log() {
    let one = |choice: TextDrawing| {
        let lines = capture(|| log_text_drawing(&choice));
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0].target, "system");
        lines[0].clone()
    };
    let gdi = one(TextDrawing::Gdi);
    assert_eq!(gdi.level, Level::Info);
    assert!(gdi
        .text
        .contains("Draw text with Windows GDI (uses less memory) is on"));
    assert!(gdi.text.contains("windows:fontengine=gdi"));

    let off_screen = one(TextDrawing::OffScreen);
    assert_eq!(off_screen.level, Level::Info);
    assert!(off_screen
        .text
        .contains("not used: the program runs off-screen"));

    let outside = one(TextDrawing::Outside("windows".to_owned()));
    assert_eq!(outside.level, Level::Warn);
    assert!(outside
        .text
        .contains("QT_QPA_PLATFORM=windows is set outside the program and wins"));

    let argument = one(TextDrawing::PlatformArgument("windows".to_owned()));
    assert_eq!(argument.level, Level::Warn);
    assert!(argument.text.contains("-platform argument (windows)"));

    assert!(capture(|| log_text_drawing(&TextDrawing::DirectWrite)).is_empty());
}
