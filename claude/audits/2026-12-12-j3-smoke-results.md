# J3-SMOKE results (branch fu21-j3, tip a942874a8; started 23:39, ended ~23:44)

Setup: smoke_app exe (23:37) was newer than the last code change (tip a942874a8 only edits the plan doc), so no rebuild.
One off-screen instance (own script `s6_start.sh`, temp USERPROFILE `s6_profile`, GREMLIN_TEST_HANG_LIMIT=420, --test-api),
plugged "Twin Stick" via test.plug, ended with file.exit (exit 0, no process left). Nothing on the user's screen.
Screenshots (scratchpad): s6_home.png, s6_db.png, s6_opts_scripts.png, s6_addscript.png. Text screenshots are blank of
text off-screen (no fonts folder), so the checks use `window read`.

Summary: 1 PASS (no photo case), 1 PASS (title bars), 4 BLOCKED/FAIL because the main window's profile side is still TMP-83 (not wired). Nothing could be edited.

## 1. Home: PASS (photo not exercised)
`window read Untitled`: card "Twin Stick" appears after test.plug: status "No module · DirectInput", counts "12 buttons 3 axes 1 hat".
Other cards present (Test Stick, Keyboard, OSC, vJoy 1, Xbox 360, Logical Device). Each card shows "No module photo": the stick has
no module, so no photo is expected. A card with a real module photo was not tried (no module with a picture in the temp profile).

## 2. Device Bindings action editors: FAIL (blocked, cannot open any editor)
`run-command view.deviceBindings` opens the page for "Test Stick", but it shows emptyStateText "No inputs are claimed for this device..."
and no rows, so no action editor (Map to vJoy, Response Curve, Macro, Condition, Map to Logical Device) can be opened.
Loading a profile with bindings (golden `actions_all.xml`, device id replaced by the plugged stick's) did not work either:
- `profile.load` and `file.load` (with test.answer_dialog) fail: "TODO (TMP-83): Run is not built in the Rust program yet"
  (log: "the main window's Run is not wired to its Rust owner yet (J3)").
- Log at page open: "TODO (TMP-83): the main window's device facts (hardware.device_info) is not wired ..." and twice
  "RuntimeError: ... device facts (hardware.device_info) is not built in the Rust program yet"; at start: "Gremlin.Profile models' port
  (profile_qml::install) is not wired", "mode manager", "Health count" TODOs.
Cause: `main_window.rs` `NoFacts`/no-Run (TMP-83) and the `Gremlin.Profile` port not installed in the main window (plan section 13 "Not done" item 4;
`editor_install.rs` returns `_profile_qml_port` kept for TMP-83). The editors themselves are installed (editor_install::install_program at
shell/program.rs:583) but have no way to be reached from the UI yet. No editor-open control call exists (window.open takes menu ids only).

## 3. Sensitivity window: FAIL (blocked)
It is opened from a binding row of an axis (DeviceBindingsPage.qml), which cannot exist (see 2). `sensitivity_wiring::install_program` is called
(shell/program.rs:676) but nothing could be opened, read or saved. Not exercised.

## 4. Scripts page: FAIL (blocked; two separate problems)
Options (tools.options) > "Scripts" (button optionsSection:scripts) opens the page: heading "Scripts in this profile", "No scripts yet.",
"Add Script" button. That the page opens and reads is fine. Adding a good (button_to_vjoy.py) and a broken (bad_syntax.py) script did not work:
- `test.answer_dialog` was queued before each press of scriptAddButton, but the QML "Add Script" file dialog stayed open (windows list shows
  title="Add Script" visible=yes for 40+ s), with no answer consumed and no "a file dialog was cancelled; no answer was waiting" line in
  system.log. So the test dialog watch (`DialogWatch` in `ui_shim/src/window_tools.cpp:~446-540`, installed by `ctl_calls::start`,
  `app/src/shell/ctl_calls.rs:134-141`, called at `shell/program.rs:1038`) did not answer this FilePicker dialog. Unverified guess: the watch's
  QTimer is created on the thread that calls `ctl_calls::start` and not Qt's main thread, or the fallback dialog is not found by
  `objects_under(..., "QQuickAbstractDialog")`. I did not dig further.
- Even with a script added, ScriptManager reads the open profile's scripts (TMP-83 profile port not wired), so the list would stay empty.
Dialog was closed with Cancel. Scripts list and load-error display: not verified.

## 5. Text to Speech editor warning: FAIL (blocked)
The editor cannot be opened (see 2). No control call sets test-mode speech availability (`FakeAvailability(bool)` in `runtime/hosts.rs:~95`
is fixed per run; test.set_driver only takes hidhide/vjoy/vigem). Not exercised.

## 6. Title bars: PASS
Started from `shell/program.rs:939` (`gremlin_ui::title_bars::start`). Off-screen nothing is written; system.log has no title-bar line
and no ReferenceError/TypeError. Only ERROR lines in the whole run are the TMP-83 TODO lines listed above (expected, known) and
"beginResetModel called on Device(...) without calling endResetModel first" in qt.log output (s6_out.txt), a Qt warning not seen mentioned in section 13.
`test.read_tray`: shown yes, trayed no, tooltip "Gremlin-Platforms", menu - (off-screen, as expected).

## What would unblock checks 2-5
Install the main window's `Gremlin.Profile` port and Run/profile load (TMP-83; handover section 13 "Not done" 1 and 4), then rerun; and look at why
`test.answer_dialog` did not answer the FilePicker's dialog (item 4).
