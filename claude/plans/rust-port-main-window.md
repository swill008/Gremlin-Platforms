# MAINWIN-STUDY: TMP-83 and TMP-661, the main window's stand-ins and the real engine

Read-only study. Started 23:31, written 23:37 (about 6 min; no timing data for this kind, HOOKS-STUDY took 4 min).
Code read: worktree `...\scratchpad\wt\j3` (branch fu21-j3, HEAD fab7ec2c5; another agent has an uncommitted edit in
`app/src/test_mode/screens.rs`, and `app/src/test_mode.rs` line numbers moved by about 14 while I read, so its
numbers below are from the last read and may drift). Python: `git show 23a1a322:gremlin/ui/backend.py`,
`gremlin/mode_manager.py`, `gremlin/code_runner.py`, `gremlin/control_api.py`. Nothing was built or run, so
"fails today" statements are from reading, not from a run (labelled).

Paths below: `app/src/...` means `native/crates/app/src/...`; `core/src/...` and `ui/src/...` likewise.

---

## 0. What the situation really is (corrections to the TMP-83 text)

TMP-83's text is partly out of date. Verified in `app/src/main_window.rs` (all `todo(` / `not_built(` calls):

Already real (no longer stand-ins):
- History's record of a save (`NoHistory` deleted), the edit lock (`program_screens.rs:466` `ProgramEditLock` over
  `engine.run_active()`), the Logical Device and OSC unsaved/reload (`main_window.rs:305-331` over `program_owners`),
  the Device Bindings layouts' discard (`main_window.rs:333` over `HeldSlot`), the Input Tester's launch
  (`main_window.rs:604` over the real `TesterLink`). The lead's "layouts" item is done.
- The "scripts step" (`AppProgram::profile_changed`, `main_window.rs:298-303`) is an empty body with a comment, no
  log line. It is a stand-in in effect (see 1.8).

Still stand-ins (this is the complete list as of HEAD):
1. `NoRun` (`main_window.rs:156-210`): the whole `RunPort`.
2. `NoFacts` (`main_window.rs:405-452`): identifier and device facts, Logical Device inputs.
3. `AppProgram::health_broken_count` (249): always 0.
4. `AppProgram::refresh_audio` (283): only logs.
5. `AppProgram::profile_changed` (298): scripts step, nothing.
6. `AppProfile::cant_send_bindings` (140): error.
7. `AppDevices::input_devices` (362): leaves out vJoy devices read as inputs; `AppDevices::shown_name` (385): the
   unplugged-name branch answers "".
8. `install_program_types` (648-676): the `Gremlin.Profile` models' port is not installed (`todo` at 657).
9. `AppTools::run_mapper` (806): the Auto Mapping Tool's mapper does not exist anywhere in Rust.
10. Beyond main_window.rs: `AppProfileQmlPort::{rename_running_mode, drop_running_mode, follow_editor}`
    (`app/src/profile_port.rs`, TMP-661); `TMP-319` in `app/src/modules_world.rs:197` (`cant_send_bindings` returns
    empty and `vjoy_in_use_elsewhere` is false: same missing owner as item 6); the control API's `profile.load` /
    `run.start` over the engine's own copy (`shell/profile_calls.rs:155`, `test_mode.rs` `register_calls`).

An important consequence found while reading (from reading, not from a run): `Backend::load_profile_file` starts with
`self.activate_gremlin(host, false)?` (`ui/src/main_window/backend.rs:1041`). With `NoRun`, `input_is_running()` is false
so `to_input` calls `run_direct(Stop)`, which is `not_built("Run")` and returns an error (`main_window.rs:188`). So in the
Rust program today the window's `load_profile` (and with it the control API's `profile.load`, File > Open, auto-load)
appears to fail before it reads the file. The "loads the file twice" description is what happens once that is fixed.
Please treat this as unverified until someone runs `profile.load` on the real build.

Spec check needed first (Change control): `claude/program-map/04-profile-modes.md` S49 says "It should allow mode edits
while running, show the running note, and keep the running profile working with the new names", S44/S46 say a rename
or delete moves the running mode stack and lookup and the stored last mode, S52 is the start mode, S54 is the toolbar
switching the running mode. TMP-661's note "Edits are refused while a Run is on, so only the stored last mode misses a
rename" contradicts S49 (the `profile_qml::modes::rename_mode` path does not check the edit lock:
`ui/src/profile_qml/modes.rs:125-134`). Where code differs from the spec it is a gap, so the running stack, the Run's
lookup and the running Cycle must follow a rename or delete. See question 1.

---

## 1. Each stand-in: now, Python, and the Rust owner that exists

### 1.1 The Run (`NoRun`, `main_window.rs:156-210`; trait `RunPort` at `ui/src/backends/main_backend.rs:98-125`)

| RunPort method | Answers now | Python (23a1a322) | Rust owner that can answer |
|---|---|---|---|
| `is_running` | false | `runner.is_running()` (backend.py:678) | `Engine::run_active()` (`test_mode.rs` ~1885, reads `RunState.running`) |
| `paused` | false | `not EventHandler().process_callbacks` (674) | `RunState.paused`, set in `Engine::after` (~1153-1160) from `wiring.is_active()` |
| `current_mode` | first mode of the open profile, logs "mode manager" | `ModeManager().current.name` (1187) | running: `RunState.mode` (set in `after`); stopped: the mode manager (3) |
| `reset_modes` | same as current_mode | `ModeManager().reset()` = `resolve_start_mode(profile)` on a fresh stack (mode_manager.py:313-322, 150-171) | mode manager (3): startup mode, else Last Active, else `top_listed_mode` (`core/src/profile_model/modes.rs:119`) |
| `input_is_running` / `input_is_inline` | false / false | `input_thread.is_running()/is_inline()` | `InputThread::is_running` / `is_inline` (`core/src/input_thread.rs:304-308`), `Engine.input` field |
| `input_call(Start/Stop/SwitchMode)` | `not_built` error | `_to_input(run_control.start/stop/_switch_mode)`, `input_thread.call`, no wait (backend.py:204) | `Engine.input.call(...)` (the same call `on_input` uses, `test_mode.rs` ~1406) onto `start_here` / `stop_here` / a new `switch_mode` |
| `run_direct` | `not_built` error | runs `fn(*args)` on this thread before the input thread exists | the engine starts its input thread inside `Engine::over`, so this is the same as `input_call` waiting (`call_wait`) |
| `hold/release/suspend_highlight` | its own private `Vec` (`held`) | `shared_state` holds (backend.py:213) | the program's real `HighlightHolds` (`app/src/listener_host.rs:124-170`, made at `shell/program.rs:364`). Today there are two separate hold lists, so Listen, Record and Calibration holds never suspend the window's highlight |
| `devices_switching` | false | `device_disable.devices_switching()` | `DeviceDisabler::switching()` (`core/src/screen_saver/disabler.rs:350`) via `engine.screen_saver()` (`ssm.rs`) |
| `should_process` | false, logs | `joystick_change_monitor.should_process(event)` (backend.py:502, `device_helpers.JoystickInputSignificant`) | the rule already exists inside `ui/src/input_listener/relay.rs:112,41` (`State.seen`, 5 s reset, 0.33 step) but private to `InputListener`; needs extracting (4, piece C) |

Two more gaps in the same area, not in the table because they are not RunPort methods:
- Nothing feeds the window's input highlight. Python connects `EventListener().joystick_event` to `Backend._highlight_input`
  (backend.py:~468). The Backend has the rule (`ui/src/main_window/backend.rs:628`, call name `highlight_input`,
  `ui/src/backend_model.rs:737`) but `grep` finds no caller in `app/`. The feed exists: `ListenBus::joystick`
  (`app/src/listener_host.rs:75-80`, `Engine::listen_bus()`).
  Also `HighlightEvent` has no `value`, and `should_process()` takes no event, so Python's significance check
  (needs `event.value`) cannot be done through the current contract.
- Nothing calls the Backend back when the Run starts, stops or the mode changes. Python: `runStarted` / `runStopped`
  queued to `_on_run_started` / `_on_run_stopped` / `_on_mode_changed` (backend.py:454-458, 560-565, 726-744). Rust has the
  entry points (`Installed::call("on_run_started", [ok, error])`, `"on_run_stopped"`, `"on_mode_changed", [name]`,
  `ui/src/backend_model.rs:698-731`, `Installed::call` at `main_backend.rs:903`) but nobody calls them. Without
  them the toolbar would stay on "Starting" and `activityChanged` would not fire after a Run.

### 1.2 Health (`health_broken_count`, `main_window.rs:249`)

Python: `health.broken_count()` = `counts(rows of the open profile)["notFound"]` (health.py:308) and
`health.on_changed(self._healthPoked.emit)` queued to `healthChanged` (backend.py:486, 391-394).
Rust owners: `HealthResults` (`ui/src/backends/health.rs:130-190`: `results()`, `counts(rows)`, `on_changed(callback)`,
`invalidate()`), built in `search_health.rs:~485` (`HealthResults::new(index, facts)`) and handed only to the Health
window's backend, not kept. `core::health::broken_count(rows)` / `broken_count_of(profile, facts)`
(`core/src/health.rs:1065-1079`) is the same rule and is what the control API's `state.health` uses
(`test_mode.rs` ~1469 `Engine::state`, through `health_facts()`).
Needed: keep the `HealthResults` and the `SearchIndex` of `search_health::install` reachable (a `program_health()`
accessor like `program_owners::program()`), then `count = results.counts(open rows)["notFound"]`, and
`results.on_changed(cb)` posts to the main thread and calls `installed.emit("healthChanged")`
(`main_backend.rs:910`). Note `HealthResults::counts` takes `Arc<SearchRow>`; the open rows are those with
`source == "open"` in `index.rows()` (as `broken_count` filters).

### 1.3 Facts (`NoFacts`, `main_window.rs:405-452`)

Not a Run matter, but it is the same TMP-83 and it breaks the Scripts page too: `scripts_wiring::InstalledFacts`
(`scripts_wiring.rs:96-130`) reads `hosts::facts().identifier()`, which is `NoFacts`, so Scripts' input labels raise
"not built" today.

| NoFacts method | Python | Rust owner |
|---|---|---|
| `osc_label(type, id)` | `osc_persist.osc_label` | OSC rows: `OscDevice::by_number(type, id)` (`core/src/osc_device.rs:159`) via `program_owners::program().osc` |
| `shown_name(guid)` | `device_aliases.shown_name` | `DeviceList::shown_name` (`runtime/devices.rs:329`; alias on top: `alias_port`) |
| `input_label(type, id, guid)` | `references.input_label` with the device database name | `core::references::input_label(facts, type, id)` (`core/src/references.rs:370`) plus `device_names::program()` (`AppInputNames::input_name`, `device_names.rs:107`) |
| `device_info(guid)` | `hardware.device_info` | `DeviceList::device_by_guid` (`runtime/devices.rs:309`) mapped to `FactsInfo` (`ui/src/main_window/device.rs:28`); unknown device = `ValueError` |
| `load_mapping(guid)` | `DeviceDatabase().get_mapping` | `AppInputNames::mapping_of` (`device_names.rs:90`) |
| `mapped_input_label`, `input_description` | `references.input_label(mapping=)`, profile item `action_name` | same as `input_label`; description from the open profile via `ProfileHost::with_open` |
| `LogicalFacts` (`label_count`, `inputs_of_type`) | `LogicalDevice()` | `LogicalDeviceRows::inputs_of_type` / `labels_of_type` (`core/src/logical_device.rs:182`, `core/src/logical_rows.rs:410,428`) via `program_owners::program().logical` |

`AppDevices::input_devices` (362): vJoy devices the profile marks as inputs: `ProfileHost::with_open` gives the
settings, `Settings::vjoy_inputs()` (`core/src/profile_model/settings.rs:124`) gives the ids (the engine already does this
in `Engine::profile_changed`, `test_mode.rs` ~1591). `AppDevices::shown_name`'s unplugged branch (385) should just call
`DeviceList::shown_name`, which already does "driver name, else the name the open profile stored" (`devices.rs:329-352`).

### 1.4 Scripts step (`AppProgram::profile_changed`, 298)

Python `_profile_change_handler`: `user_script.forget_other_scripts(self.profile.scripts.scripts)` (backend.py:529), and
`Script.from_xml` starts each script's load when the profile is read. Rust: the Scripts page list follows the profile
by itself (`scripts_wiring::follow_profile`, `scripts_wiring.rs:146`), and the Run's scripts are the engine's
(`scripts::load` in `start_here`). What is missing is the engine's "load at profile load" pass:
`scripts::begin_profile_load(profile, user_folder, layout)` (`app/src/scripts.rs:147`) is called only from
`Engine::open_here` (the file-reading path), so with the one profile it would never run for a profile opened in the
window. Owner: the new `Engine::follow_open_profile` (2.4), called from `AppProgram::profile_changed`.

### 1.5 Cant-send check (`AppProfile::cant_send_bindings`, 140; also TMP-319)

Python `output.cant_send_bindings(loaded)` per load (backend.py:266-293, notice "Open Profile"), and the module cards'
red line. Rust: no owner lists the bindings; `core::health` has the rule "output isn't found" (`not_found(rows)`,
used by `broken_count`, `core/src/health.rs:1065`) and `core/src/output_devices.rs` has `vjoy_cant_send_words`.
Whether `cant_send_bindings` and Health's `notFound` are one rule needs a check in the Python source by the builder
(I did not verify it). If they are, one owner (`CantSend` over the open profile rows and `EngineFacts`) answers the
window's load notice, TMP-319's cards and the Health count.

### 1.6 Audio refresh (`refresh_audio`, 283)

Python `AudioPlayer().refresh()` re-reads the setting `action/play-sound/playback-mode`. Rust: `SoundPlayer::set_playback_mode`
(`core/src/output.rs:199,408`), `Hosts::real` reads the setting once at start (`runtime/hosts.rs:260-267`), and
`Engine::host()` (`test_mode.rs`) gives the sound host. `refresh_audio` = read the setting, call
`engine.host().sound().set_playback_mode(mode)`.

### 1.7 The `Gremlin.Profile` models' port (`main_window.rs:657`)

`AppProfileQmlPort` is already built by `editor_install::install_program` (`editor_install.rs:104-124`), which
returns it, and `shell/program.rs:578` drops it (`let _profile_qml_port =`). One line there:
`gremlin_ui::profile_qml::install(port)` (`ui/src/profile_qml.rs:157`), and delete the `todo` at `main_window.rs:657`.
Order: `install_program_types` runs before the editors are installed; `profile_qml::install` only stores the port
(read lazily through `profile_qml::port()`), so the order does not matter.

### 1.8 The Auto Mapping Tool's mapper (`run_mapper`, 806)

Python `AutoMappingTool.generate_module_mappings`: not ported anywhere (`ui/src/backends/auto_mapping.rs` is only
the two lists). A full port of Python logic, independent of the engine. Not part of the smallest set; see question 2.

### 1.9 The control API (`shell/profile_calls.rs`)

- `profile.load` (`profile_calls.rs:~120-157`): refuses on unsaved, calls the window's `load_profile` (read #1, the
  ProfileHost), then `p.engine.profile_load(args)` (line 156, comment "The Run reads its own copy ... until the Run is
  wired") = `Engine::open_here`: `fs::read_to_string` + `profile_xml::read` (read #2), `stop_here`, `profile_changed`,
  `scripts::begin_profile_load`, stores `RunState{path, profile, mode = startup_mode}`.
- `run.start` / `run.stop` stay the engine's own (`test_mode.rs` `register_calls` ~2474-2480): `Engine::run_start` =
  `on_input(start_here)` from the engine's copy of the file. Python's control API did
  `backend.activate_gremlin(run)` on the main thread and waited for `runStartHandled` / `runStopHandled`
  (control_api.py:953-1040), so the window's toolbar, `activityChanged` and the Run's snapshot all matched. The Rust
  `state` call reports `mode`, `paused`, `health` from the engine's copy (`Engine::state`).
- Today an edit in the window (a changed binding) is never run: `start_here` clones `RunState.profile`, the file
  as last read by `open_here`. That is the real gap behind "the Run and the window must share one profile".

---

## 2. The Run: Python, Rust, and the `MainRun` adapter

### 2.1 Python

`Backend.activate_gremlin(True)` on the main thread (backend.py:689-720): hold highlight "run"; `profile_snapshot(self.profile)`
(code_runner.py:875, a copy by text, scripts list shared); `_starting = True`; `_to_input(run_control.start, snapshot,
ui_state.currentMode)`. `RunControl.start` on the input thread (code_runner.py:914): `runner.start(snapshot, mode)`
(which calls `ModeManager().start_run(mode)`), then `runStarted(ok, error)`. Stop: `_to_input(run_control.stop)` then
`runStopped`. The active mode is `ModeManager().current`; `mode_changed` is emitted on the input thread and queued to
`Backend._on_mode_changed` which sets `ui_state.currentMode`. The Run uses the snapshot taken at Run (edits apply at the
next Run, answer 6a).

### 2.2 Rust Engine (`app/src/test_mode.rs`, the one engine of the program)

- Start: `start_here` (~1269): needs `RunState.profile` (its own `profile_xml::Profile`), picks `startup_mode(&profile)`
  (220: startup-mode element else first mode; no Last Active), reloads OSC rows, builds `scripts::load`, `Wiring::build_with_logical_device`,
  `output.run_started`, `wiring.start(&mode)`, `RunState.running = true`, sets the input handler, starts OSC, writes initial values,
  `feedback.start`. Stop: `stop_here` (1234). Both run on the input thread through `on_input` (`input.call_wait`, limit `RUN_WAIT`).
- Mode: the `ModeStack` is inside `Wiring` (`core/src/wiring.rs:1575`, built at Run start with `known` = the profile's modes).
  There is no stack while stopped. `Engine::after` (~1153) copies `wiring.current_mode()` to `RunState.mode`; there is no
  outward notice of a mode change except `feedback.mode_changed()`.
- Edit lock's Run scope: `Engine::run_active()` reads `RunState.running`; `ProgramEditLock` (`program_screens.rs:470`),
  `ProgramProfileEnv::editing_locked` (`search_health.rs:263`) and `AppProfileQmlPort::run_active` all read it.
- Load Profile action: `Engine::load_requested` (~1221) does `open_here(path)` then `start_here()` inside the engine
  (the file read again, unsaved edits of the window ignored). Python hands this to the main thread (`Backend.run_profile`,
  backend.py:722; spec 04 row 104 "waits if unsaved ...").

### 2.3 Why the control API and the window do not share one Run

Two profiles: `ProfileHost` (a `ProfileModel`, edited by the pages, saved by the window) and the engine's
`RunState.profile` (`profile_xml::Profile`, read from the file by `open_here`). Two entry points to a Run: the control API
(the engine's `run_start`) and the toolbar (`NoRun`, which does nothing). `profile.load` therefore loads twice (once per
profile type) and `run.start` runs the file, not what the window shows.

### 2.4 The smallest design: `MainRun` + three small engine entry points

Contract (new file `app/src/test_mode/main_run.rs`, a child module of `test_mode`, so it can use `Engine`'s private
fields without editing the 4,500-line parent much):

```rust
/// What the engine reports to the main window (all called on the input thread; MainRun posts to the main thread).
pub(crate) trait RunEvents: Send + Sync {
    fn started(&self, ok: bool, error: &str);   // RunControl.runStarted
    fn stopped(&self);                          // RunControl.runStopped
    fn mode_changed(&self, name: &str);         // ModeManager.mode_changed
    fn load_profile(&self, path: &str);         // Load Profile action: Backend.run_profile on the main thread
}
impl Engine {
    pub(crate) fn set_run_events(&self, events: Arc<dyn RunEvents>);
    /// RunControl.start: input thread. Parses the snapshot text (profile_xml::read), sets RunState.profile/path,
    /// runs start_here with this mode (start_here gets a `mode: &str` argument; its own startup_mode() stays only for
    /// the headless test mode), then events.started(ok, last_error).
    pub(crate) fn run_snapshot(&self, snapshot: &str, path: Option<&Path>, mode: &str);
    /// RunControl.stop + events.stopped().
    pub(crate) fn run_stop(&self);                      // (the existing run_stop name is the control API's; rename that one)
    /// _switch_mode(name): input thread; ModeStack.switch_to(Mode(name, current)) when running; nothing when stopped.
    pub(crate) fn switch_mode(&self, name: &str);
    /// Profile change (Backend.profile_changed -> AppProgram::profile_changed): parse snapshot text, call
    /// self.profile_changed(&profile) (vJoy as input, modules, cant-send), scripts::begin_profile_load(...),
    /// store the copy for the engine's other readers (Save Diagnostics, Trace tab: open_profile()).
    pub(crate) fn follow_open_profile(&self, snapshot: &str, path: Option<&Path>);
    pub(crate) fn input_is_running(&self) -> bool;       // self.input.is_running()
}
```

`MainRun` (new file `app/src/main_run.rs`, `impl RunPort`), fields: `Weak<Engine>`, `Arc<dyn MainPost>` (the engine's
`MainJobs`), the Backend address (`Installed.backend`, set after `main_backend::install` because `MainPorts` is built
before it: use a `OnceLock<usize>`), the program's `HighlightHolds`, the mode manager (3), the `Significance` (4C).
Mapping:
- `is_running` = `engine.run_active()`; `paused` = new `engine.run_paused()` (RunState.paused); `input_is_running` =
  `engine.input_is_running()`; `input_is_inline` = false.
- `input_call(Start{snapshot, mode})` = `engine.input.call(|| engine.run_snapshot(snapshot, path, mode))` (no wait, as Python);
  `Stop` = `input.call(run_stop)`; `SwitchMode(n)` = `input.call(switch_mode)`. `run_direct` = the same with `call_wait`
  (RUN_WAIT) because the engine's input thread is always up in the real program.
- `RunEvents::started(ok, err)` = `main.post(|| installed.call("on_run_started", [ok, err]))`; `stopped` =
  `on_run_stopped`; `mode_changed(name)` = `on_mode_changed [name]`; `load_profile(path)` = `run_profile [path]`
  (main-thread Backend call; it already stops, loads, runs and respects unsaved).
- `current_mode` = running: `engine.state.mode`; stopped: `ModeManager::stopped_mode()`. `reset_modes` = `ModeManager::reset()`.
- `hold/release/suspend_highlight` = the program's `HighlightHolds`, reached by a static set inside
  `listener_host::install` (a `program_holds()` accessor), so `shell/program.rs:364` needs no change. This replaces the private `held` Vec.
- `devices_switching` = `engine.screen_saver()` switching; `should_process(event)` = the shared `Significance` (4C).

The feed to the highlight (a second small piece in `main_run.rs`): `engine.listen_bus().connect(Wants{joystick:true}, sink)`;
the sink posts to the main thread `installed.call("highlight_input", [guid, type, id, synthetic, value])`.

How the control API and the window share one Run (changes in `shell/profile_calls.rs`):
- `profile.load`: delete line 155-156. The window's `load_profile` already ends in `profile_changed`, which calls
  `engine.follow_open_profile` (reading nothing from disk). So the file is read once, by `ProfileHost::load`.
- `run.start` / `run.stop`: register in `profile_calls::register` (the second registration replaces the engine's, the
  same trick `state` and `profile.load` use) calling the window's `activate_gremlin(true/false)` and waiting for
  `runStartHandled` / `runStopHandled` with the 120 s limit, exactly Python's `_run_set` (control_api.py:998-1040).
  The engine's own `run.start/stop` stay only for the headless test mode (TMP-38).
- `Engine::load_requested` calls `events.load_profile(path)` instead of `open_here` + `start_here` when events are
  set. `open_here`, the engine's `profile_load` and `RunState.profile`'s file reading then exist only for the headless test
  mode; they get a TMP-38 marker (they are already `TEMP (TMP-38)` territory) and go with it at the J3 switch.
- `Engine::state()`: `profile`, `profile_name`, `unsaved` already come from the window (`profile_calls.rs:101-107`);
  `mode`, `paused`, `run` stay the engine's; `health` should come from the Health count (1.2) instead of re-computing
  from the engine's copy.

Threading checks the builder must keep: `run_snapshot` and `follow_open_profile` run on the input thread (they touch
`wiring`, `scripts`); `ProfileHost::snapshot_text` is read on the main thread (Backend's `profile_snapshot`, as Python:
the copy is taken on main); `installed.call` only on the main thread; no unbounded waits (`call_wait` with `RUN_WAIT`).

---

## 3. The mode manager (TMP-661)

### 3.1 Python behaviour (mode_manager.py, `ModeManager` singleton)

- Stack of `Mode(name, previous, is_temporary)`, changed on the input thread, `current` published whole; persists while stopped
  (the toolbar pick while stopped changes it: `_switch_mode`, backend.py:327-331; `Backend.currentMode` reads it).
- `reset()` at profile change: `resolve_start_mode(profile)` (named startup mode, else Last Active from `last-mode-per-profile`
  if the mode still exists, else `top_listed_mode`) on a fresh stack.
- `start_run(name)`, `end_run()` (temporary modes end; the mode under them stays shown).
- Stored last mode: `_store_last_mode` only while running and only non-temporary (GL-149), kept in `_pending_last`, flushed
  at Run stop / quit / hourly (`flush_last_modes`); `same_path` matching per file.
- `rename_mode(old,new)` (callable from any thread, runs on the input thread): renames stack entries and `previous`, renames inside the
  Run's copy (`_rename_in_run_copy`: Change Mode targets, a running Cycle's list, inputs, Startup Mode), rewrites the stored
  last mode, calls `_update_mode` if the current mode was renamed, then `EventHandler().rename_mode` (lookup tables, known
  modes, pending release table).
- `drop_mode(name)`: removes the mode from the stack (falls back to the profile's first top-level mode without it), rewrites the stored
  name to none, `EventHandler().drop_mode`.
- `follow_editor` (`gremlin/ui/profile.py:945`): if the toolbar mode equals the old name and the new one is not empty, set it (rename: new name;
  delete: the profile's first mode).
- The caller sequence is `ui/profile.rename_mode` / `delete_mode` (profile.py:960-990); Rust has it as `ui/src/profile_qml/modes.rs:125-160`,
  calling the port's three methods.

### 3.2 Where each part belongs in Rust (smallest set)

| Python | Rust today | Owner to add |
|---|---|---|
| `ModeStack` with Mode, switch, cycle, previous, unwind, start_run, end_run | `core/src/wiring.rs:1575-1710`, inside `Wiring`, per Run | stays; add `ModeStack::rename(old,new) -> bool` and `ModeStack::drop(name) -> bool` (names, `previous`, `known`) |
| `EventHandler.rename_mode` / `drop_mode` / `known_modes` / pending table | `Dispatch.lookup`, `Dispatch.pending`, `ModeStack.known` in `Wiring` (no rename or drop exists; no `grep` hit) | add `Wiring::rename_mode(old,new)` and `Wiring::drop_mode(name)`: move the lookup entries (merge when the new name exists, as Python merges `moved` into `current`), rename the `pending` entries, call the stack's rename/drop, and update the Cycle sequences (`SharedModeSequence.0.lock().modes`) of the running actions (a registry of the sequences the wiring built is needed: today actions hold them privately, `Request::Cycle(SharedModeSequence)`). Core crate, Opus |
| `_rename_in_run_copy` | the Run's copy is an immutable `Wiring` build | covered by the Cycle-sequence update above; the Run's profile copy itself is only read at build, so no copy to edit |
| stopped-state stack, `reset()`, `resolve_start_mode`, `_stored_last_modes`, `_pending_last`, `flush_last_modes`, `_rewrite_stored_name`, `_store_last_mode` | none (`startup_mode` ignores Last Active; setting `last-mode-per-profile` is registered, `core/src/settings_registry/table.rs:194`; nothing reads or writes it) | new `app/src/mode_manager.rs` (`ModeManager`): holds the stopped/toolbar mode, `reset(profile_host) -> String`, `note_mode(path, name, temporary)` (called from `Engine::after` through `RunEvents::mode_changed` when running), `flush()` (at `run_stop`, `stop_for_quit`), `rename_stored(path, old, new)` / `drop_stored(path, name)`, config over `Arc<Config>` |
| `ModeManager.rename_mode/drop_mode` (thread hop) | none | `ModeManager::rename_mode(old,new)`: `engine.input.call(|| wiring.rename_mode(..))` (when stopped, only the stored last mode and the stopped mode), `rewrite stored`, `mode_changed` if current renamed; `drop_mode` likewise |
| `follow_editor` | `AppProfileQmlPort::follow_editor` logs | a Backend rule `follow_editor(old,new)` in `ui/src/main_window/backend.rs` (`ui_state.current_mode()==old && !new.is_empty()` then `set_current_mode(new)` + flush) with a call name in `ui/src/backend_model.rs` dispatch; the port calls `installed.call("follow_editor",[old,new])` (the port runs on the main thread; Backend calls are main-thread) |

Then `AppProfileQmlPort::{rename_running_mode, drop_running_mode, follow_editor}` become three calls into
`ModeManager` and `Installed`, and the `todo` in `profile_port.rs` and TMP-661 go. `AppProfileQmlPort::new` gets an
`Arc<ModeManager>` and a `Weak<MainBackend>`/address cell (`OnceLock`) because the port is built (in `editor_install`)
before the Backend exists: the cell is filled by `main_window::build`.

Where the manager lives: one `Arc<ModeManager>` made in `main_window::build` is not enough, because the port is built
earlier at `editor_install`. Put it behind `mode_manager::program()` (a static, like `program_owners::program()` and
`device_names::program()`), created in `Engine`'s runtime step or lazily by whichever asks first, so no
`shell/program.rs` edit is needed beyond the one-line `profile_qml::install`.

---

## 4. Builder split for parallel agents

Contract first (names above in 2.4 and 3.2). J3 owner holds `shell/program.rs` and `program_screens.rs`: the only edit I
need there is one line (`gremlin_ui::profile_qml::install(port)` replacing `let _profile_qml_port =` at `shell/program.rs:578`).
Everything else is reached through statics (`listener_host::program_holds()`, `search_health::program_health()`,
`mode_manager::program()`, `run_events` set by `main_window::build`), so no other J3 file changes. Use a separate
Cargo target dir under `E:\RustBuild\<name>`; at most 4 heavy builds at once; tests through `cargo test` only.

| Agent | Model | Files (one owner each) | Job | Depends on | Why this split |
|---|---|---|---|---|---|
| WIRING-MODES | Opus (core crate, intricate) | `core/src/wiring.rs`, `core/src/wiring/tests.rs` (or the existing tests module) | `ModeStack::rename/drop`, `Wiring::rename_mode/drop_mode` incl. lookup merge, pending, known, Cycle sequences; tests with real `Wiring` built from a profile (rename a mode while a Cycle runs; delete the current mode falls back; temporary/previous renamed) | none | core file nobody else touches |
| ENGINE-RUN | Opus | `app/src/test_mode.rs` (small edits: `start_here(mode)`, `load_requested`, `after` emits `mode_changed`, `stop_for_quit` flush), new `app/src/test_mode/main_run.rs` | `RunEvents`, `set_run_events`, `run_snapshot`, `run_stop`, `switch_mode`, `follow_open_profile`, `input_is_running`, `run_paused`; make `Engine::state().health` read the Health count when available | contract only | `test_mode.rs` is shared with another agent's `test_mode/screens.rs` work: ask the lead which agent holds `test_mode.rs` first; this agent keeps its edits to named functions |
| MAIN-RUN | Sonnet | new `app/src/main_run.rs`; `app/src/main_window.rs` (delete `NoRun`, take `MainRun`, the only owner of this file for the batch) | `MainRun: RunPort`, the highlight feed, `RunEvents` impl posting to main, `Installed` cell, `listener_host::program_holds()` (one small edit in `listener_host.rs` `install`); fix `AppProgram::profile_changed` (scripts step), `refresh_audio`, vJoy-as-input and unplugged names in `AppDevices` | the `Engine` signatures (use a fake `RunEvents` / a test-mode `Engine::new` over fakes) | one owner of `main_window.rs`; the others deliver constructors, not edits |
| MODE-MANAGER | Sonnet (contract is clear) | new `app/src/mode_manager.rs`; `app/src/profile_port.rs` (the three methods) | `ModeManager` as in 3.2 (resolve_start_mode, stored last modes with `same_path`, flush, rename/drop of the stored name, stopped mode); `profile_port` uses it; set `last-mode-per-profile` use; delete the `todo` | `Wiring::rename_mode` signature (stub it with a trait) | disjoint files |
| UI-CONTRACT | Sonnet | `ui/src/main_window/backend.rs`, `ui/src/backends/main_backend.rs`, `ui/src/backend_model.rs`, `ui/src/backend_python.rs`, their tests; extract the significance rule from `ui/src/input_listener/relay.rs` into a shared `Significance` (`core/src/significance.rs` or `ui/src/input_listener/significance.rs`) | `RunPort::should_process(&self, event)` and `HighlightEvent.value`, the `highlight_input` call's fifth argument, Backend rule `follow_editor`; the relay uses the shared `Significance` (one program-wide instance, as Python's singleton) | none | ui-crate group, golden tests in `ui/src/main_window/backend/tests.rs` pin the old signature: update them here |
| MAIN-FACTS | Sonnet | new `app/src/main_facts.rs`; the only edit in `main_window.rs` is its `build()` line `no_facts` (hand to MAIN-RUN as a one-line request) | replace `NoFacts` (1.3): `DeviceFacts`, `DeviceInputFacts`, `LogicalFacts` over `DeviceList`, `device_names::program()`, `program_owners::program()`, `ProfileHost`; tests with fakes (also proves Scripts page labels) | none | pure additions |
| MAIN-HEALTH | Sonnet | `app/src/search_health.rs` (keep the results: `program_health()`), new `app/src/main_health.rs` | `HealthCount` (count = open rows' `notFound`; `on_changed` posts `healthChanged`); `AppProgram::health_broken_count` calls it (one-line request to MAIN-RUN); the cant-send list (1.5) if it is the same rule (verify against Python first) and TMP-319's `cant_send_bindings` | none | `search_health.rs` is TMP-90 territory but not J3-held |
| CTL-CALLS | Sonnet | `app/src/shell/profile_calls.rs`, `app/src/shell/tests.rs` or `profile_calls/tests.rs` | remove the second load (line 155-156); register `run.start` / `run.stop` over `activate_gremlin` with the wait on `runStartHandled` / `runStopHandled` (Python `_run_set`); `state.health` | ENGINE-RUN, MAIN-RUN signatures | ask the lead whether `shell/profile_calls.rs` counts as a J3-held file (the brief names only `program.rs` and `program_screens.rs`) |
| TEST-E2E | Sonnet | new test file(s) next to the changed ones | end to end on the real path in test mode (fakes only): window `load_profile` then `run.start` runs what the window shows (edit a binding in `ProfileHost`, do not save, Run: the Run sees the edit; replace the file on disk after the load: the Run still runs the loaded one); `profile.load` reads once (second file different: engine must not pick it up); Stop/Start fire `activityChanged`; mode rename while running keeps the Run (S49); toolbar mode picks the start mode; Load Profile action goes through `run_profile`; carry-through: the same Run is seen by Library, Export, Restore, History, Device Pack through `ProfileHost` (their reads are of the one profile, check they still pass) | the contracts | independent, fails on the old code |
| TEST-OLD | Haiku | the existing tests that pin the old behaviour: `shell/profile_calls` tests, `runtime/tests.rs:1234`, `main_backend/tests.rs`, `editor_install` tests that expect `todo` text | update them to the new contracts (an impact sweep: `grep` for `not built`, `TMP-83`, `NoRun`, `rename_running_mode`) | the contracts | mechanical |
| SPEC-MAP | Sonnet | `claude/program-map/04, 06, 13, 01` pages, `claude/plans/rust-port-temporary-code.md`, `claude/todo.md`, `claude/program-map` README counts, Help text if any | update sections 2,3,4,5,10,11; close TMP-83 and TMP-661 when done; open TMP entries for anything left (the mapper if deferred; the headless test mode's `open_here` under TMP-38); the user's answer to question 1 recorded in section 12 of page 04 | the user's answers | change control: spec before code, and the S49/TMP-661 mismatch is the first line |

Left out: the Auto Mapping Tool's mapper (independent port of Python logic, its own agent only if the user says so, question 2);
no agent for `shell/program.rs` (the lead's one line); no second agent on `main_window.rs` (one owner). That is 11 lines,
above the 8-10 limit, so run WIRING-MODES, ENGINE-RUN, UI-CONTRACT, MAIN-FACTS and MAIN-HEALTH first (disjoint files),
then MAIN-RUN and MODE-MANAGER, then CTL-CALLS, with TEST-E2E, TEST-OLD and SPEC-MAP alongside.

Order and cost (no timing data for this kind; rough guesses only): WIRING-MODES and ENGINE-RUN are the long ones (the rest are
small additions). The lead's merge of `test_mode.rs` with whatever the other agent holds is the schedule risk.

Tests with fakes only: all of this runs in test mode over fake drivers (`Engine::new`, `behaviour_engine` fixtures in
`test_mode.rs` tests), `RunEvents` and `MainPost` fakes, no real vJoy, ViGEm, HID, clipboard or window actions
(`gremlin_core::real_mode::refused()` stays on).

---

## 5. Open questions (behaviour only)

1. Mode edits while a Run is on. The spec (04 S49, S44, S46) says renaming or deleting a mode while running keeps the Run working with the new names
   (the running mode, the running Cycle, the lookup and the stored last mode follow). TMP-661's note says edits are refused while running, which is
   not what the code does for modes. Should S49 stand as written?
   - a) Yes: build the rename and delete into the running Run (what this design does). Recommended; matches Python.
   - b) Change the spec: refuse mode rename/delete while a Run is on (smaller: no `Wiring::rename_mode/drop_mode`, but the spec and the Manage Modes note change).
2. The Auto Mapping Tool's "generate" (the mapper itself) does not exist in the Rust program: pressing it shows an error. Port it now or later?
   - a) Later, as its own batch (it is independent of the Run work). Recommended.
   - b) In this batch (adds one more agent and a lot of Python-logic porting).
3. When a Load Profile action fires while a Run is on, Python waited if the open profile had unsaved edits (spec 04 row 104) and loaded through the window.
   The Rust engine today loads straight from the file and ignores the window's unsaved edits. This design routes it through the window as Python did.
   Confirm?
   - a) Yes, as Python and the spec. Recommended.
   - b) Keep today's Rust behaviour (loads at once, unsaved edits are lost).

(Not questions: the start mode after a load following Last Active (spec S52), the toolbar mode being the Run's start mode, and `run.start`
going through the toolbar's path are gaps against the spec, to fix with failing tests first.)
