// SPDX-License-Identifier: GPL-3.0-only

//! Gripe batch 1, end to end on the real path (06 S38, S10, S12, 04 S23, S38, 05 S105, 07 S44,
//! 06 D1/D3): real profile XML through the window's open profile (`ProfileHost`), `MainRun`
//! and the engine on its input thread, the behaviour suite's Test Stick and fake vJoy, with
//! what the user sees read back (vJoy buttons and axes, the window's calls, the notices).
//! Load Profile goes through the real `BackendRules` over a real `RustBackendLink`.
//!
//! Each test says whether it fails on the code before batch 1 and why. They were written
//! without a build; the batch builder runs them against the pre-merge commit for the proof.
//! Every wait is bounded.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_core::config::Config;
use gremlin_core::event::InputType;
use gremlin_core::notices::{hub::Hub, Delivery, MainThread, Notice, NoticeHub, Topic};
use gremlin_core::owners::ConfigOwner;
use gremlin_core::profile_model::InputKey;
use gremlin_core::sync::lock;
use gremlin_ui::backends::main_backend::{
    MainPorts, ProfilePort, ProgramPort, Restored, RunPort, RustBackendLink,
};
use gremlin_ui::main_window::backend::{BackendRules, InputCommand, SaveIssue};
use gremlin_ui::main_window::hosts::{BackendLink, BackendObject};
use gremlin_ui::main_window::MainError;
use serde_json::{json, Map, Value};

use super::e2e::{Rig, PROFILE, STICK, WAIT};
use crate::profile_host::{ProfileHost, RestoreOutcome};

const LOAD_A: &str =
    include_str!("../../../../../../../test/behaviour/profiles/amore_load_profile.xml");
pub(super) const LOAD_B: &str =
    include_str!("../../../../../../../test/behaviour/profiles/amore_load_profile_b.xml");
const MERGE: &str = include_str!("../../../../../../../test/behaviour/profiles/merge_axis.xml");
const SCRIPT_PROFILE: &str =
    include_str!("../../../../../../../test/behaviour/profiles/script_callbacks.xml");
const FOLLOW_SCRIPT: &str =
    include_str!("../../../../../../../test/behaviour/scripts/follow_and_tick.py");

// ---- profile text -------------------------------------------------------------------------

const BOTH: &str =
    "<property type=\"activation-mode\"><name>activation-mode</name><value>both</value></property>";
const NONE: &str = "<property type=\"activation-mode\"><name>activation-mode</name><value>disallowed</value></property>";

/// Map to vJoy of vJoy 1 button `button` (not inverted).
fn vjoy_button(id: &str, button: u32) -> String {
    format!(
        "<action id=\"{id}\" type=\"map-to-vjoy\">\
         <property type=\"int\"><name>vjoy-device-id</name><value>1</value></property>\
         <property type=\"int\"><name>vjoy-input-id</name><value>{button}</value></property>\
         <property type=\"input_type\"><name>vjoy-input-type</name><value>button</value></property>\
         <property type=\"bool\"><name>button-inverted</name><value>False</value></property>\
         <property type=\"string\"><name>action-label</name><value>Map to vJoy</value></property>\
         {BOTH}</action>"
    )
}

/// A Smart Toggle over one child.
fn smart_toggle(id: &str, child: &str) -> String {
    format!(
        "<action id=\"{id}\" type=\"smart-toggle\"><connect id=\"{id}-link\" to=\"{child}\"/>\
         <property type=\"float\"><name>delay</name><value>0.2</value></property>\
         <property type=\"string\"><name>action-label</name><value>Smart Toggle</value></property>{NONE}</action>"
    )
}

/// A macro of one step, run on a press: vJoy 1 button `button` is set to `down`.
fn one_step_macro(id: &str, button: u32, down: bool) -> String {
    let value = if down { "True" } else { "False" };
    format!(
        "<action id=\"{id}\" type=\"macro\">\
         <property type=\"bool\"><name>is-exclusive</name><value>False</value></property>\
         <property type=\"bool\"><name>is-preemptive</name><value>False</value></property>\
         <property type=\"string\"><name>repeat-mode</name><value>Single</value></property>\
         <property type=\"int\"><name>repeat-count</name><value>1</value></property>\
         <property type=\"float\"><name>repeat-delay</name><value>0.1</value></property>\
         <macro-action type=\"vjoy\">\
         <property type=\"int\"><name>vjoy-id</name><value>1</value></property>\
         <property type=\"input_type\"><name>input-type</name><value>button</value></property>\
         <property type=\"int\"><name>input-id</name><value>{button}</value></property>\
         <property type=\"bool\"><name>value</name><value>{value}</value></property></macro-action>\
         <property type=\"activation-mode\"><name>activation-mode</name><value>press</value></property></action>"
    )
}

/// An input of the Test Stick: button `button` in `mode`, one binding start `start` connected to
/// the box `to`.
fn input(mode: &str, button: u32, start: &str, to: &str) -> String {
    format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>{mode}</mode>\
         <input-id>{button}</input-id><binding id=\"{start}\"><behavior>button</behavior>\
         <connect id=\"{start}-link\" to=\"{to}\"/></binding></input>"
    )
}

/// A whole profile.
fn profile(modes: &[&str], inputs: &[String], library: &[String]) -> String {
    let modes: String = modes.iter().map(|m| format!("<mode>{m}</mode>")).collect();
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs>{}</inputs>\
         <settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings>\
         <library>{}</library><modes>{modes}</modes><scripts/><devices/></profile>",
        inputs.concat(),
        library.concat()
    )
}

/// Buttons 1 and 2 of the Test Stick, in every mode of `modes`, both to vJoy 1 button 10.
fn two_inputs_one_button(modes: &[&str]) -> String {
    let mut inputs = Vec::new();
    let mut library = Vec::new();
    for (m, mode) in modes.iter().enumerate() {
        for button in [1_u32, 2] {
            let tag = format!("{m}{button}");
            inputs.push(input(mode, button, &format!("r{tag}"), &format!("v{tag}")));
            library.push(vjoy_button(&format!("v{tag}"), 10));
        }
    }
    profile(modes, &inputs, &library)
}

// ---- driving the Test Stick ----------------------------------------------------------------

impl Rig {
    /// One input of `device` ("Test Stick" or a plugged stick), then everything queued has run.
    fn send(&self, device: &str, kind: &str, id: u64, value: Value) {
        let args: Map<String, Value> = serde_json::from_value(json!({
            "device": device, "kind": kind, "id": id, "value": value
        }))
        .unwrap();
        self.engine.send_input(&args).unwrap();
        assert!(self.engine.wait_input(WAIT), "the input thread is stuck");
    }

    /// Test Stick button `id` pressed or let go.
    fn button(&self, id: u64, pressed: bool) {
        self.send("Test Stick", "button", id, json!(pressed));
    }

    /// The toolbar's mode pick, and the window hears it.
    fn mode(&self, name: &str) {
        self.run
            .input_call(&InputCommand::SwitchMode(name.to_owned()))
            .unwrap();
        self.heard();
    }

    /// Loads `text` in the window and starts the Run.
    fn run_of(&self, name: &str, text: &str) -> PathBuf {
        let path = self.window_load(name, text);
        self.activate(true);
        self.heard();
        path
    }
}

// ---- D1: two inputs on one vJoy button -------------------------------------------------------

/// D1: buttons 1 and 2 both go to vJoy button 10. Both held, one let go: still pressed; the
/// other let go: released. FAILS on the old code: the first release writes "released" to the
/// vJoy button whatever else holds it (`map_to_vjoy.rs` writes the value of each event).
#[test]
fn a_vjoy_button_held_by_two_inputs_lets_go_with_the_last() {
    let rig = Rig::new("g1-d1", PROFILE);
    rig.run_of("d1.xml", &two_inputs_one_button(&["Default"]));
    rig.button(1, true);
    rig.button(2, true);
    assert_eq!(rig.buttons(), json!([10]));
    rig.button(1, false);
    assert_eq!(rig.buttons(), json!([10]), "button 2 still holds it");
    rig.button(2, false);
    assert_eq!(rig.buttons(), json!([]), "the last one let go");
    // The other way round.
    rig.button(1, true);
    rig.button(2, true);
    rig.button(2, false);
    assert_eq!(rig.buttons(), json!([10]), "button 1 still holds it");
    rig.button(1, false);
    assert_eq!(rig.buttons(), json!([]));
    rig.activate(false);
    rig.heard();
}

/// D1: a release by an input that never pressed does not let go what another input holds.
/// FAILS on the old code (the release is written through as "released").
#[test]
fn a_release_by_an_input_that_never_held_the_button_changes_nothing() {
    let rig = Rig::new("g1-d1-unheld", PROFILE);
    rig.run_of("d1u.xml", &two_inputs_one_button(&["Default"]));
    rig.button(2, true);
    assert_eq!(rig.buttons(), json!([10]));
    rig.button(1, false);
    assert_eq!(rig.buttons(), json!([10]), "button 1 never held it");
    rig.button(2, false);
    assert_eq!(rig.buttons(), json!([]));
    rig.activate(false);
    rig.heard();
}

/// D1 across a mode change: both held in Default, the mode changes, each is let go in Other
/// (where both buttons are bound to vJoy 10 as well). The holds are per source, so the first
/// release leaves vJoy 10 pressed and the second lets it go. FAILS on the old code: the first
/// release writes "released".
#[test]
fn the_holds_survive_a_mode_change() {
    let rig = Rig::new("g1-d1-mode", PROFILE);
    rig.run_of("d1m.xml", &two_inputs_one_button(&["Default", "Other"]));
    rig.button(1, true);
    rig.button(2, true);
    assert_eq!(rig.buttons(), json!([10]));
    rig.mode("Other");
    rig.button(1, false);
    assert_eq!(rig.buttons(), json!([10]), "button 2 still holds it");
    rig.button(2, false);
    assert_eq!(rig.buttons(), json!([]));
    rig.activate(false);
    rig.heard();
}

/// D1: Stop and a new Run clear every hold. Both held, Stop (vJoy 10 let go), a new Run: one
/// press and release of button 1 presses and releases vJoy 10 (no stale hold of button 2 keeps
/// it). Passes on the old code (nothing counts there); it guards the new counter's reset.
#[test]
fn stop_and_a_new_run_clear_the_holds() {
    let rig = Rig::new("g1-d1-stop", PROFILE);
    let text = two_inputs_one_button(&["Default"]);
    rig.run_of("d1s.xml", &text);
    rig.button(1, true);
    rig.button(2, true);
    assert_eq!(rig.buttons(), json!([10]));
    rig.activate(false);
    rig.heard();
    assert_eq!(rig.buttons(), json!([]), "Stop lets go");
    rig.activate(true);
    rig.heard();
    rig.button(1, true);
    assert_eq!(rig.buttons(), json!([10]));
    rig.button(1, false);
    assert_eq!(rig.buttons(), json!([]), "no hold of the Run before");
    rig.activate(false);
    rig.heard();
}

/// D1: a macro step sets the vJoy button directly, so its release lets go at once, also while
/// two inputs hold it, and the later releases of those inputs change nothing. Passes on the old
/// code too (everything wrote directly); it pins what the new counter must not change.
#[test]
fn a_macro_release_lets_go_at_once() {
    let rig = Rig::new("g1-d1-macro", PROFILE);
    let mut inputs = Vec::new();
    let mut library = Vec::new();
    for button in [1_u32, 2] {
        inputs.push(input(
            "Default",
            button,
            &format!("r{button}"),
            &format!("v{button}"),
        ));
        library.push(vjoy_button(&format!("v{button}"), 10));
    }
    inputs.push(input("Default", 3, "r3", "m3"));
    library.push(one_step_macro("m3", 10, false));
    rig.run_of("d1x.xml", &profile(&["Default"], &inputs, &library));
    rig.button(1, true);
    rig.button(2, true);
    assert_eq!(rig.buttons(), json!([10]));
    rig.button(3, true);
    assert_eq!(rig.buttons(), json!([]), "the macro's release is at once");
    rig.button(3, false);
    rig.button(1, false);
    assert_eq!(
        rig.buttons(),
        json!([]),
        "the later release changes nothing"
    );
    rig.button(2, false);
    assert_eq!(rig.buttons(), json!([]));
    rig.activate(false);
    rig.heard();
}

/// Guard (passes on the old code): one button pressed and let go presses and releases its
/// vJoy button; a release with no press before it releases nothing and breaks nothing.
#[test]
fn a_plain_press_and_release_and_a_release_without_a_press() {
    let rig = Rig::new("g1-guard", PROFILE);
    rig.run_of("guard.xml", &two_inputs_one_button(&["Default"]));
    rig.button(1, false);
    assert_eq!(rig.buttons(), json!([]), "a release without a press");
    rig.button(1, true);
    assert_eq!(rig.buttons(), json!([10]));
    rig.button(1, false);
    assert_eq!(rig.buttons(), json!([]));
    rig.button(1, false);
    assert_eq!(rig.buttons(), json!([]), "a second release");
    rig.activate(false);
    rig.heard();
}

// ---- D3: Smart Toggle ---------------------------------------------------------------------------

/// D3: a Smart Toggle latched on in Default ignores the other mode. Tap (on), switch mode,
/// press and release the same button there (the toggle stays on), back, tap (off); on again at
/// Stop it is released. FAILS on the old code: the release in Other reaches the latched toggle
/// as a release after a mode change (06 S38) and lets it go.
#[test]
fn a_latched_smart_toggle_ignores_the_other_mode() {
    let rig = Rig::new("g1-d3", PROFILE);
    let text = profile(
        &["Default", "Other"],
        &[
            input("Default", 1, "rd", "st"),
            input("Other", 1, "ro", "v7"),
        ],
        &[
            vjoy_button("v1", 1),
            smart_toggle("st", "v1"),
            vjoy_button("v7", 7),
        ],
    );
    rig.run_of("d3.xml", &text);
    rig.button(1, true);
    rig.button(1, false);
    assert_eq!(rig.buttons(), json!([1]), "a tap latches it on");
    rig.mode("Other");
    rig.button(1, true);
    assert_eq!(rig.buttons(), json!([1, 7]));
    rig.button(1, false);
    assert_eq!(rig.buttons(), json!([1]), "the toggle stays on");
    rig.mode("Default");
    rig.button(1, true);
    rig.button(1, false);
    assert_eq!(rig.buttons(), json!([]), "a tap in its own mode ends it");
    rig.button(1, true);
    rig.button(1, false);
    assert_eq!(rig.buttons(), json!([1]), "on again");
    rig.activate(false);
    rig.heard();
    assert_eq!(rig.buttons(), json!([]), "Stop releases it");
}

// ---- 6: a script's release after a mode change ---------------------------------------------------

/// 6: a script holds vJoy 1 button 7 while Test Stick button 1 is held; the mode changes; the
/// button is let go. The script gets that release once: vJoy 7 is let go and the script's log
/// reads "pr" (one press, one release). FAILS on the old code: the script's callback does not
/// wait for the end of its input (`scripts.rs` `CallbackAction` has no `waits_for_end`), so the
/// release after the mode change never reaches it: vJoy 7 stays pressed and the log reads "p".
#[test]
fn a_script_gets_the_release_after_a_mode_change_once() {
    script_gets_the_release_once("g1-script6", &|| {});
}

/// The body of the test above: `before_run` is called just before the Run starts.
fn script_gets_the_release_once(tag: &str, before_run: &dyn Fn()) {
    let rig = Rig::new(tag, PROFILE);
    let log = rig.dir.join("script_log.txt");
    let script = rig.dir.join("follow.py");
    let source = FOLLOW_SCRIPT
        .replace(
            "from gremlin import types, user_script",
            &format!(
                "from gremlin import types, user_script\n\nLOG = {:?}\n",
                log.display().to_string()
            ),
        )
        .replace(
            "    vjoy[1].button(7).is_pressed = bool(event.is_pressed)",
            "    vjoy[1].button(7).is_pressed = bool(event.is_pressed)\n    with open(LOG, \"a\") as handle:\n        handle.write(\"p\" if event.is_pressed else \"r\")",
        );
    fs::write(&script, source).unwrap();
    let text = SCRIPT_PROFILE.replace("SCRIPT_PATH", &script.display().to_string());
    before_run();
    rig.run_of("script6.xml", &text);
    rig.button(1, true);
    assert_eq!(rig.buttons(), json!([7]));
    rig.mode("Second");
    rig.button(1, false);
    assert_eq!(rig.buttons(), json!([]), "the script let it go");
    assert_eq!(
        fs::read_to_string(&log).unwrap_or_default(),
        "pr",
        "one press, one release"
    );
    rig.activate(false);
    rig.heard();
}

/// 6: Runs of several engines starting together in one process (the test process has many) each
/// call their own script: a press reaches the script of the Run it came to, once. FAILS on the
/// old code: `scripts::ACTIVE`, which the wiring is built against, was one slot for the whole
/// process, so a Run built while another was starting got that Run's script (the press reached
/// the other script, and its own was never called).
#[test]
fn runs_starting_together_each_call_their_own_script() {
    for round in 0..4 {
        let together = Arc::new(std::sync::Barrier::new(3));
        let runs: Vec<_> = (0..3)
            .map(|n| {
                let together = Arc::clone(&together);
                std::thread::spawn(move || {
                    script_gets_the_release_once(&format!("g1-script6-{round}-{n}"), &|| {
                        together.wait();
                    });
                })
            })
            .collect();
        for run in runs {
            run.join().unwrap();
        }
    }
}

// ---- 22: a script that can't load ------------------------------------------------------------------

fn profile_with_script(path: &Path) -> String {
    profile(&["Default"], &[], &[]).replace(
        "<scripts/>",
        &format!(
            "<scripts><script id=\"412a8176-6f35-4a0c-959a-b6fd02541c78\">\
             <property type=\"path\"><name>path</name><value>{}</value></property>\
             <property type=\"string\"><name>name</name><value>Trim</value></property>\
             </script></scripts>",
            path.display()
        ),
    )
}

/// 22: a profile whose script is missing, or raises when it loads, doesn't start: the window
/// is told the Run failed, with a message that names the script's file and says it couldn't
/// load. FAILS on the old code: the script is skipped and the Run starts (`on_run_started
/// [true,""]`, 06 S10).
#[test]
fn a_profile_with_a_script_that_cant_load_does_not_start() {
    let rig = Rig::new("g1-script22", PROFILE);
    let missing = rig.dir.join("trim.py");
    let broken = rig.dir.join("broken.py");
    fs::write(&broken, "raise RuntimeError(\"boom\")\n").unwrap();
    for (path, name) in [(&missing, "trim.py"), (&broken, "broken.py")] {
        rig.window_load("s22.xml", &profile_with_script(path));
        rig.activate(true);
        let heard = rig.heard();
        assert!(
            !rig.engine.run_active() && !rig.run.is_running(),
            "no Run for {name}: {heard:?}"
        );
        let said = format!("Script '{name}' couldn't load");
        assert!(
            heard
                .iter()
                .any(|c| c.starts_with("on_run_started [false,") && c.contains(&said)),
            "the window was told: {heard:?}"
        );
        // The box's heading "Could not run the profile." is sent by the window's run events
        // (`a_run_that_fails_to_start_shows_pythons_error_message`); its details are this text.
    }
}

// ---- 1 and 24: Load Profile ----------------------------------------------------------------------

/// The ports of the main window over the rig's open profile (as `main_window.rs` makes them).
struct Profile(Arc<ProfileHost>);

use crate::main_window::issue;

impl ProfilePort for Profile {
    fn snapshot(&self) -> Result<String, MainError> {
        self.0.snapshot_text().map_err(issue)
    }
    fn mode_names(&self) -> Vec<String> {
        self.0.mode_names()
    }
    fn path(&self) -> Option<String> {
        self.0.profile_path().map(|p| p.display().to_string())
    }
    fn set_path(&self, path: &str) {
        self.0.set_profile_path(Some(PathBuf::from(path)));
    }
    fn has_unsaved_changes(&self) -> bool {
        self.0.has_unsaved_changes()
    }
    fn characters_replaced(&self) -> bool {
        self.0.characters_replaced()
    }
    fn looks_unsaved(&self) -> bool {
        self.0.looks_unsaved()
    }
    fn save(&self, path: &str) -> Result<(), SaveIssue> {
        self.0.save(Path::new(path)).map_err(|e| match e {
            crate::profile_host::SaveIssue::Incomplete { message, failed } => {
                SaveIssue::Incomplete { message, failed }
            }
            crate::profile_host::SaveIssue::Failed { class, text } => {
                SaveIssue::Failed { class, text }
            }
        })
    }
    fn create_pending(&self) {
        self.0.create_pending();
    }
    fn read_pending(&self, path: &str) -> Result<(), MainError> {
        self.0.read_pending(Path::new(path)).map_err(issue)
    }
    fn adopt_pending(&self) {
        self.0.adopt_pending();
    }
    fn open_new(&self) {
        self.0.open_new();
    }
    fn mark_clean(&self) {
        self.0.mark_clean();
    }
    fn load_warnings(&self) -> Vec<String> {
        self.0.load_warnings()
    }
    fn recovery_saved(&self, path: &str) {
        self.0.recovery_saved(Some(path));
    }
    fn recovery_forget_session(&self) {
        self.0.recovery_forget_session();
    }
    fn recovery_offer_for(&self, path: Option<&str>) -> Option<Value> {
        self.0
            .recovery_offer_for(path)
            .map(|offer| json!({"path": offer.path, "name": offer.name, "savedAt": offer.saved_at}))
    }
    fn discard_recovery(&self, path: Option<&str>) {
        self.0.discard_recovery(path);
    }
    fn read_recovery(&self, fpath: &str) -> Restored {
        match self.0.read_recovery(fpath) {
            RestoreOutcome::Refused => Restored::Refused,
            RestoreOutcome::Unreadable => Restored::Unreadable,
            RestoreOutcome::Restored => Restored::Done,
        }
    }
    fn adopt_restored(&self) {
        self.0.adopt_restored();
    }
    fn cant_send_bindings(&self) -> Result<Vec<Value>, MainError> {
        Ok(Vec::new())
    }
    fn binding_device_name(&self, guid: &str) -> String {
        self.0.connected_name(guid).unwrap_or_default()
    }
    fn unfinished_actions(&self) -> Result<Vec<String>, MainError> {
        Ok(self.0.unfinished_actions())
    }
    fn unfinished_boxes(&self) -> Result<Vec<String>, MainError> {
        Ok(self.0.unfinished_boxes())
    }
}

/// The program facts the rules ask for; the engine follows the open profile as the program's
/// does (`AppProgram::profile_changed`).
struct Program {
    dir: PathBuf,
    config: Arc<Config>,
    profile: Arc<ProfileHost>,
    engine: Arc<crate::test_mode::Engine>,
}

impl ProgramPort for Program {
    fn is_main_thread(&self) -> bool {
        true
    }
    fn thread_name(&self) -> String {
        String::new()
    }
    fn version(&self) -> String {
        String::new()
    }
    fn release_name(&self) -> String {
        String::new()
    }
    fn executable(&self) -> String {
        String::new()
    }
    fn profile_regex(&self, path: &str) -> Option<String> {
        gremlin_core::config::get_profile_with_regex(&self.config, path)
            .ok()
            .flatten()
    }
    fn health_broken_count(&self) -> i32 {
        0
    }
    fn ui_scale(&self) -> i32 {
        100
    }
    fn program_folder(&self) -> String {
        self.dir.display().to_string()
    }
    fn data_folder(&self) -> String {
        self.dir.display().to_string()
    }
    fn profiles_dir(&self) -> PathBuf {
        self.dir.join("profiles")
    }
    fn scripts_dir(&self) -> PathBuf {
        self.dir.join("scripts")
    }
    fn open_folder(&self, _folder: &str) {}
    fn set_restart_on_exit(&self, _restart: bool) {}
    fn qml_debug_on(&self) -> bool {
        false
    }
    fn qml_debug_restart_refusal(&self) -> String {
        String::new()
    }
    fn set_next_start_qml_debug(&self, _on: bool) {}
    fn refresh_audio(&self) {}
    fn trace_screen_saver(&self, _text: &str) {}
    fn persist_log(&self, _text: &str) {}
    fn script_path_contains(&self, _folder: &str) -> bool {
        false
    }
    fn script_path_insert(&self, _folder: &str) {}
    fn profile_changed(&self) {
        if let Ok(text) = self.profile.snapshot_text() {
            self.engine
                .follow_open_profile(text, self.profile.profile_path());
        }
    }
    fn logical_unsaved(&self) -> bool {
        false
    }
    fn osc_unsaved(&self) -> bool {
        false
    }
    fn reload_logical_device(&self) -> Vec<String> {
        Vec::new()
    }
    fn reload_osc_device(&self) -> Vec<String> {
        Vec::new()
    }
    fn discard_pending_layouts(&self) {}
}

/// The Backend object's own signals, unheard: the rules' notices go through the hub.
struct Object;

impl BackendObject for Object {
    fn js_callable(&self, _: &str) -> bool {
        false
    }
    fn js_call_list(&self) -> gremlin_ui::main_window::backend::JsResult {
        gremlin_ui::main_window::backend::JsResult::default()
    }
    fn js_call_run(&self, _: &str, _: &str) -> gremlin_ui::main_window::backend::JsResult {
        gremlin_ui::main_window::backend::JsResult::default()
    }
    fn emit_own(&self, _: &str, _: &[String]) {}
    fn emit_ui(&self, _: &str) {}
    fn set_ui_mode(&self, _: &str) {}
    fn call(&self, _: &str, _: &Value) -> Value {
        json!({"ok": null})
    }
}

/// The main window over a Run of profile A (button 2 is its Load Profile): the rules of the
/// Backend over a real link, and what the user was shown.
pub(super) struct Window {
    rig: Rig,
    link: RustBackendLink,
    rules: BackendRules,
    shown: Arc<Mutex<Vec<String>>>,
    a_path: PathBuf,
    pub(super) b_path: PathBuf,
}

impl Window {
    pub(super) fn new(tag: &str) -> Self {
        let rig = Rig::new(tag, PROFILE);
        let b_path = rig.dir.join("b.xml");
        let a_text = LOAD_A.replace("__B_PATH__", &b_path.display().to_string());
        let a_path = rig.window_load("a.xml", &a_text);
        let hub: Arc<dyn NoticeHub> =
            Arc::new(Hub::new(rig.engine.main_thread() as Arc<dyn MainThread>));
        let shown: Arc<Mutex<Vec<String>>> = Arc::default();
        for topic in [Topic::ShowError, Topic::ShowNotification] {
            let sink = Arc::clone(&shown);
            hub.subscribe(
                topic,
                Delivery::Direct,
                Arc::new(move |notice: &Notice| match notice {
                    Notice::ShowError { message, details } => {
                        lock(&sink).push(format!("error: {message} {details}"));
                    }
                    Notice::ShowNotification { title, text } => {
                        lock(&sink).push(format!("notice: {title}: {text}"));
                    }
                    _ => {}
                }),
            );
        }
        let link = RustBackendLink::new(MainPorts {
            profile: Arc::new(Profile(Arc::clone(&rig.host.host))),
            run: Arc::clone(&rig.run) as Arc<dyn RunPort>,
            program: Arc::new(Program {
                dir: rig.dir.clone(),
                config: Arc::clone(&rig.config),
                profile: Arc::clone(&rig.host.host),
                engine: Arc::clone(&rig.engine),
            }),
            config: Arc::clone(&rig.config) as Arc<dyn ConfigOwner>,
            notices: hub,
            facts: gremlin_ui::main_window::hosts::facts(),
        });
        rig.activate(true);
        rig.heard();
        Self {
            rig,
            link,
            rules: BackendRules::new(),
            shown,
            a_path,
            b_path,
        }
    }

    /// The window's part of a Load Profile press: `Backend.run_profile(path)`.
    fn run_profile(&self, path: &Path) {
        let _ = self
            .rules
            .run_profile(&mut *self.link.host(&Object), &path.display().to_string())
            .expect("run_profile");
        self.rig.heard();
    }

    /// File › Load Profile… of `path` (`Backend.loadProfile`).
    pub(super) fn load_profile(&self, path: &Path) {
        self.rules
            .load_profile(&mut *self.link.host(&Object), &path.display().to_string())
            .expect("load_profile");
        self.rig.heard();
    }

    pub(super) fn shown(&self) -> Vec<String> {
        lock(&self.shown).clone()
    }

    /// The Run of A goes on, and A is still the open profile.
    fn assert_a_goes_on(&self, what: &str) {
        assert!(self.rig.engine.run_active(), "{what}: the Run went on");
        assert!(self.rig.run.is_running(), "{what}: the window's Run");
        assert_eq!(
            self.rig.host.host.profile_path().as_deref(),
            Some(self.a_path.as_path()),
            "{what}: A is still open"
        );
    }
}

/// 24: Load Profile to a file that isn't there: the error shows and the Run goes on. Passes on
/// the old code too (the file is looked for before anything stops); it pins the order.
#[test]
fn load_profile_to_a_missing_file_keeps_the_run() {
    let w = Window::new("g1-load-missing");
    w.run_profile(&w.rig.dir.join("nothing_here.xml"));
    w.assert_a_goes_on("missing file");
    assert!(
        w.shown().iter().any(|s| s.starts_with("error:")),
        "the error shows: {:?}",
        w.shown()
    );
}

/// 24: Load Profile to a damaged file: the error shows and the current Run goes on. FAILS on the
/// old code: `load_profile_file` stops the Run (`activate_gremlin(false)`) before it reads, then
/// opens the old profile again, so the Run is gone.
#[test]
fn load_profile_to_a_damaged_file_keeps_the_run() {
    let w = Window::new("g1-load-damaged");
    fs::write(&w.b_path, "<profile version=\"17\"><inputs><input>").unwrap();
    w.run_profile(&w.b_path.clone());
    w.assert_a_goes_on("damaged file");
    assert!(
        w.shown().iter().any(|s| s.starts_with("error:")),
        "the error shows: {:?}",
        w.shown()
    );
}

/// 1: Load Profile over unsaved changes waits: nothing is loaded, the Run goes on, the edit is
/// still there and the "Load Profile Waited" notice shows. FAILS on the old code: the file
/// replaces the open profile and the edit is lost (`Backend.run_profile` asks nothing).
#[test]
fn load_profile_over_unsaved_changes_waits() {
    let w = Window::new("g1-load-unsaved");
    fs::write(&w.b_path, LOAD_B).unwrap();
    let key = InputKey::new(STICK, InputType::JoystickButton, 1, "Default");
    // An edit is refused while a profile runs: edit while stopped, then Run again.
    w.rig.activate(false);
    w.rig.heard();
    w.rig
        .host
        .host
        .with_open(|model| {
            let start = model.input(&key).expect("the input").bindings[0].id.clone();
            model.remove_start(&start)
        })
        .unwrap();
    w.rig.activate(true);
    w.rig.heard();
    assert!(w.rig.host.host.has_unsaved_changes());
    w.run_profile(&w.b_path.clone());
    w.assert_a_goes_on("unsaved changes");
    assert!(
        w.rig.host.host.has_unsaved_changes(),
        "the edit was not thrown away"
    );
    assert!(
        w.shown()
            .iter()
            .any(|s| s.starts_with("notice: Load Profile Waited")),
        "the notice shows: {:?}",
        w.shown()
    );
}

// ---- 25: an input that names a missing action ----------------------------------------------------

/// 25: a profile whose Button 3 holds a link to an action the library doesn't have opens, says how many
/// actions were left out and which, and runs the rest (button 1 still maps to vJoy 5). FAILS on
/// the old code: the load fails ("missing child action", 04 S23) and nothing opens.
#[test]
fn a_profile_with_a_missing_action_opens_and_runs_the_rest() {
    let rig = Rig::new("g1-missing", PROFILE);
    let text = profile(
        &["Default"],
        &[
            input("Default", 1, "r1", "v1"),
            input("Default", 3, "r3", "ghost"),
        ],
        &[vjoy_button("v1", 5)],
    );
    let path = rig.host.dir.0.join("missing.xml");
    fs::write(&path, &text).unwrap();
    rig.run.run_direct(&InputCommand::Stop).unwrap();
    let warnings = match rig.host.host.load(&path) {
        Ok(warnings) => warnings,
        Err(error) => panic!("the profile did not open: {error}"),
    };
    let said = warnings
        .iter()
        .chain(rig.host.host.load_warnings().iter())
        .any(|w| {
            w.contains(
                "1 connection to a box this profile doesn't have was left out: Button 3 (Default).",
            )
        });
    assert!(said, "{warnings:?} / {:?}", rig.host.host.load_warnings());
    rig.engine.follow_open_profile(
        rig.host.host.snapshot_text().unwrap(),
        rig.host.host.profile_path(),
    );
    rig.activate(true);
    rig.heard();
    assert!(rig.engine.run_active());
    rig.button(1, true);
    assert_eq!(rig.buttons(), json!([5]), "the rest runs");
    rig.button(1, false);
    rig.button(3, true);
    rig.button(3, false);
    assert_eq!(rig.buttons(), json!([]));
    rig.activate(false);
    rig.heard();
}

// ---- 5: Merge Axis and an unplugged stick ----------------------------------------------------------

/// 5: Merge Axis (average, through a curve that gives -x/2) of Test Stick axis 1 and axis 1 of
/// a second stick; both at 1.0 gives vJoy axis 1 = -0.5. The second stick is unplugged: the
/// output is worked out again at once with that axis centred (average 0.5, curve -0.25), with no
/// further input. FAILS on the old code: the output stays -0.5 until the next movement.
#[test]
fn unplugging_a_merged_stick_works_the_output_out_again_at_once() {
    let rig = Rig::new("g1-merge", PROFILE);
    let plugged = rig
        .engine
        .plug(
            &serde_json::from_value(
                json!({"name": "Second Stick", "axes": 2, "buttons": 4, "hats": 0}),
            )
            .unwrap(),
        )
        .unwrap();
    let guid = plugged["device"]
        .as_str()
        .unwrap()
        .trim_matches(['{', '}'])
        .to_lowercase();
    // The second stick's input module claims its axes: an unclaimed axis reads centred.
    let folder = rig.dir.join("modules").join("Second Stick");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("module.json"),
        json!({"kind": "control.hardware", "device": "Second Stick", "direction": "source",
               "boundGuidLocal": guid,
               "claim": {"axes": [1, 2], "buttons": [1, 2, 3, 4], "hats": [], "keys": [],
                         "friendly": {}},
               "nodes": []})
        .to_string(),
    )
    .unwrap();
    fs::write(
        folder.join("device.json"),
        json!({"format": 1, "id": guid, "name": "Second Stick"}).to_string(),
    )
    .unwrap();
    let mut text = MERGE.to_owned();
    // Input 2 becomes axis 1 of the second stick; the merge reads axis 1 of it as its second.
    let at = text.find("<input-id>2</input-id>").unwrap();
    let device = text[..at].rfind(STICK).unwrap();
    text.replace_range(device..device + STICK.len(), &guid);
    text = text.replacen("<input-id>2</input-id>", "<input-id>1</input-id>", 1);
    // The converter split the shared Merge Axis into one box per place (16 S307): every copy
    // reads axis 1 of the second stick as its second axis, as the one shared box did.
    let mut from = 0;
    let mut copies = 0;
    while let Some(found) = text[from..].find("<name>axis2-guid</name>") {
        let name = from + found;
        let value = name + text[name..].find(STICK).unwrap();
        text.replace_range(value..value + STICK.len(), &guid);
        let name = value + text[value..].find("<name>axis2-axis</name>").unwrap();
        let value = name + text[name..].find("<value>2</value>").unwrap();
        text.replace_range(value..value + "<value>2</value>".len(), "<value>1</value>");
        from = value;
        copies += 1;
    }
    assert!(copies > 0, "no Merge Axis in the profile");
    rig.run_of("merge.xml", &text);

    let axis = || -> f64 {
        assert!(rig.engine.wait_input(WAIT));
        rig.engine.vjoy_out.read()["1"]["axes"]["1"]
            .as_f64()
            .unwrap_or(0.0)
    };
    // The merge sits on the second stick's binding: it is worked out when that moves, last.
    rig.send("Test Stick", "axis", 1, json!(1.0));
    rig.send("Second Stick", "axis", 1, json!(1.0));
    assert!((axis() + 0.5).abs() < 0.01, "both at 1.0: {}", axis());

    rig.engine
        .unplug(&serde_json::from_value(json!({"device": "Second Stick"})).unwrap())
        .unwrap();
    // The device scan of the runtime tells the engine the stick is gone (`devices.rs`, one
    // `let_go` per vanished stick; this rig has no scan, so it makes that call itself).
    crate::runtime::devices::HotPlugSink::let_go(
        &crate::test_mode::EngineHotPlug(Arc::downgrade(&rig.engine)),
        plugged["device"].as_str().unwrap(),
    );
    assert!(rig.engine.wait_input(WAIT));
    assert!(
        (axis() + 0.25).abs() < 0.01,
        "unplugged: centred, worked out with no further input: {}",
        axis()
    );
    rig.activate(false);
    rig.heard();
}

// ---- 112: Undo and Redo after a mode is renamed --------------------------------------------------------

/// 112: a binding in mode "Other" is changed; the mode is renamed; Undo and Redo (put_input,
/// as the Device Bindings page's steps do it, with the step's key following the rename) put the
/// binding back under the new name: one input at that place, in "Renamed", none in "Other".
/// FAILS on the old code: `put_input` takes the mode from the stored copy, so Undo puts the
/// binding under the old, no longer existing name and Redo leaves a second copy.
#[test]
fn undo_and_redo_put_the_binding_under_the_renamed_mode() {
    let rig = Rig::new("g1-rename", PROFILE);
    let text = profile(
        &["Default", "Other"],
        &[input("Other", 1, "r1", "v1")],
        &[vjoy_button("v1", 5)],
    );
    rig.window_load("rename.xml", &text);
    let old = InputKey::new(STICK, InputType::JoystickButton, 1, "Other");
    let new = InputKey::new(STICK, InputType::JoystickButton, 1, "Renamed");
    let (before, after) = rig.host.host.with_open(|model| {
        let before = model.input_snapshot(&old).expect("the binding");
        model.set_action_name(&old, "Changed").unwrap();
        let after = model.input_snapshot(&old).expect("the changed binding");
        model.rename_mode("Other", "Renamed").unwrap();
        (before, after)
    });
    let places = |rig: &Rig| -> Vec<String> {
        rig.host.host.with_open(|model| {
            model
                .inputs()
                .filter(|i| i.input_type == "button" && i.input_id.trim() == "1")
                .map(|i| i.mode.clone())
                .collect()
        })
    };
    assert_eq!(places(&rig), ["Renamed"], "the rename moved the binding");
    // Undo: the step's key follows the rename; it puts the binding as it was before.
    rig.host
        .host
        .with_open(|model| model.put_input(&new, Some(&before), false))
        .unwrap();
    assert_eq!(
        places(&rig),
        ["Renamed"],
        "Undo: one binding, in the new mode"
    );
    // Redo.
    rig.host
        .host
        .with_open(|model| model.put_input(&new, Some(&after), false))
        .unwrap();
    assert_eq!(
        places(&rig),
        ["Renamed"],
        "Redo: one binding, in the new mode"
    );
}
