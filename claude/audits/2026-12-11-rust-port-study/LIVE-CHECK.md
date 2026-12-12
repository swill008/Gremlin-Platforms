# LIVE-CHECK: the Rust port's live checks on the real PC (no button press)

Date: 2026-12-11, 18:22-18:36 (agent LIVE-CHECK). Approved by D-RUST-LIVE-SELF
(claude/program-map/14-native.md section 12). Gaps worked: RUST-DRV-NO-DLL-TEST,
RUST-DRV-XBOX-OWN-PADS (slot reuse), RUST-DRV-HIDHIDE-PARTIAL, RUST-HELPER-UNVERIFIED,
RUST-SSMWIN-LIVE, RUST-PKG-QT-CONF.

## How it was run

- The Rust code as staged in git (the index) was exported with `git checkout-index` to
  the scratchpad (`...\scratchpad\live\snap\native`) and built there with its own target
  folder, because other agents were editing `native/crates/core` at the same time (the
  working tree did not compile for a while: `py_repr` half-written).
- Throwaway probes, kept out of the commit (delete or leave untracked):
  `native/crates/drivers/examples/live_drivers.rs`, `live_vigem_raw.rs`,
  `live_vigem_zero.rs`, `live_hidhide.rs`; `native/crates/os_win/examples/live_ssm.rs`;
  `native/crates/helper/examples/live_helper.rs`, `live_helper_checks.rs`.
- The installed Gremlin-Platforms (1.1.3, Python) stayed running; `gremlin-ctl state`
  read `run: stopped` before and after every vJoy and ViGEm write.
- PC facts: console session (not Remote Desktop); no battery (AC only); UAC on
  (`EnableLUA=1`) with `ConsentPromptBehaviorAdmin=0` (elevates without a prompt);
  screen saver `scrnsave.scr` (blank), 180 s, not secure; display off after 300 s (AC).
  Game controller used for disable and hide: VKBSim NXT SEM THQ FSM.GA,
  `HID\VID_231D&PID_2234\8&2FE8E01B&0&0000` (its only HID child; no keyboard or mouse
  collection). Keyboard and mouse were never disabled, hidden or grabbed.

## 1. Drivers (dill, vJoy, ViGEm) — RUST-DRV-NO-DLL-TEST: verified

Command: `live_drivers.exe <install>\_internal 3 044a6af0` (with `GREMLIN_REAL_VJOY=1`
for that one run only).

- dill through `DillSource` (the program's path): loads, `start` installs the callbacks,
  6 input events arrived in the bounded queue, 0 dropped; `devices()` lists 4 (3 vJoy,
  the VKB) with the same GUIDs, axis/button/hat counts `gremlin-ctl devices` shows.
- vJoy refusal: without `GREMLIN_REAL_VJOY=1`, `VJoy::load` returns `RealVJoyRefused`.
  With it: `vJoyEnabled` 1, version 0x222, product "vJoy - Virtual Joystick", serial
  "2.2.2.0"; vJoy 1-3 free (status 1).
- `DllVJoy` on vJoy 3: acquire (status 0, owner = probe pid), read back through dill:
  at rest all axes 0, button 5 off, hat -1; after `set_axis(1, 0.5)`, `set_axis(2,
  -0.25)`, button 5, hat 1 East: dill reads axes 16382 / -8192, button 5 on, hat 9000;
  after `relinquish`: everything back at rest, status 1 (free), owner -13, model `None`.
- `DllXbox`: `available` true; pad plug-in, report send and unplug work; XInput saw the
  report (A, LT 200, LX 12345) and all pads gone after the drop.

Findings:

1. **Bug (Rust, Input Tester): `XInputGamepad` has no `#[repr(C)]`**
   (`native/crates/drivers/src/tester_probe.rs:74-75`). Rust reorders the fields: offsets
   measured live are buttons 0, thumb_lx 2, ly 4, rx 6, ry 8, left_trigger 10,
   right_trigger 11; XINPUT_GAMEPAD is buttons 0, LT 2, RT 3, LX 4, LY 6, RX 8, RY 10.
   Live effect: a pad sending LT 200 and LX 12345 read back as thumb_lx 200,
   left_trigger 0. The Input Tester (`input_tester/src/devices.rs:181-188`) would show
   every real Xbox pad's sticks and triggers wrong. Fix: `#[repr(C)]` on the struct plus
   a test of its offsets.
2. ViGEm `vigem_target_x360_get_user_index` answers OK with index 0 for every pad on
   this PC (two pads at once both 0, at 0, 200 and 1000 ms), while XInput shows them in
   slots 1 and 2. Python's `XboxPad.user_index` makes the same call, so this is the
   driver's answer, not a port difference; anything that trusts `user_index` (player LED)
   gets 0. Not fixed; for the lead to note.
3. Pad slot reuse (RUST-DRV-XBOX-OWN-PADS): with pads in XInput slots 1 and 2,
   unplugging slot 1 and plugging a new pad puts it back in slot 1. The real driver
   reuses the freed slot, as Python's `FakeViGEm` does. (`own_pads.before_plug` is still
   missing in `DllXbox`; not checked here.)
4. A freshly plugged pad reads off-centre sticks in XInput (LX -3356, LY -1869, RX -3255,
   RY -848, the same on every run) even after an all-zero report, sent at once or 1 s
   later; a non-zero report is taken exactly. Python sends the same zero report at plug
   (`vigem/xbox.py:203`), so both programs see this. Unverified why (no ViGEm source
   read); worth a check with the user before games use idle Xbox pads.

## 2. HidHide — RUST-DRV-HIDHIDE-PARTIAL: item 1 verified, item 2 failed (driver)

Command: `live_hidhide.exe read`, then `live_hidhide.exe effect <VKB id> ..\hidhide_before.txt`.

- `driver_present` true; `driver_version` "1.4.181.0" (no
  `Installer\Dependencies\NSS.Drivers.HidHide.*` key on this PC, so the `HidHide.sys` file
  version, as Python does). The helper's `installed_version("hidhide")` reads
  `SOFTWARE\Nefarius Software Solutions e.U.\HidHide\Version` = "1.5.230". Two owners, two
  answers for "the HidHide version" (same split as in Python); for the lead to decide.
- State read: cloak on, inverse on (listed apps are blocked from hidden devices), 3 apps
  (the installed Input Tester, two StarCitizen.exe), 10 hidden ids including the VKB.
- OS walk `list_hid_devices`: 23 rows (all), 4 gaming-only rows (3 vJoy collections, the
  VKB with its full product name). Keyboard and mouse rows are present and `gaming`
  false. No errors.
- Hide and unhide on the VKB only: probe exe added to the app list -> the VKB row reads
  `open_denied` true, `gaming` false (hidden from the probe); VKB taken off the saved list
  -> visible again; saved list and app list put back -> `read_state()` equal to the saved
  before state (checked in the probe and again afterwards from a separate run: identical).
- **`ADD_SESSION_BLACKLIST` and `CLR_SESSION_BLACKLIST` fail with Windows error 87
  (invalid parameter)** on this driver (HidHide.sys 1.4.181.0), the add with a
  multi-string and the clear with an empty input alike. The same error for the empty
  clear suggests the driver does not know these IOCTL codes rather than a wrong input
  format, but that is unverified (the HidHide source was not read). Nothing was left in
  a session list (the add failed). Python never calls them.

## 3. Device Helper — RUST-HELPER-UNVERIFIED: verified

Command: `live_helper.exe <snap>\target\debug\gremlin_device_helper.exe <scratch>\helperdata <VKB id>`
(the probe is the pipe server, as the program is; helper started with ShellExecute
"runas", hidden, through `Start-Process -Verb RunAs`).

- Elevated start: the helper ran elevated with no prompt and `pnputil` worked (it needs
  administrator rights), so the embedded manifest and the runas start work here.
- Pipe: connected with the parent check; key file deleted on read; `ping` ok; a disable
  of an id not in the journal refused "not in the journal"; disable of the VKB "done",
  device then `CM_PROB_DISABLED`; enable while the journal said "to be disabled" refused;
  journal set to "to be enabled", enable "done", device `OK`, `CM_PROB_NONE`; `quit` ->
  helper exited ("Ended: quit" in its log). `gremlin-ctl devices` shows the VKB plugged in
  afterwards.
- Registry reads (`live_helper_checks.exe <install>\drivers`): vJoy "2.2.2.0", ViGEmBus
  "1.22.0" (uninstall entry; `ViGEmBus.sys` file is 1.21.442.0, the lag the code
  expects), HidHide "1.5.230"; HidHide product code {01E0AB21-D1CC-42B4-9DFF-84FFE4F26DAF}.
- Signer (PowerShell `Get-AuthenticodeSignature`, 0.6-1.1 s each) on the three installers
  in the installed `drivers\` folder: all Valid; vJoy "Brunner Elektronik AG", ViGEmBus
  and HidHide "Nefarius Software Solutions e.U."; `check_bundled` (SHA-256) and
  `check_download` both pass for all three.

## 4. Screen Saver Mode Windows layer — RUST-SSMWIN-LIVE: mostly verified

Command: `live_ssm.exe reads|listen|saver|off`.

- Reads: saver path `C:\Windows\system32\scrnsave.scr`, wait 180 s, display-off wait
  300 s (AC value; the PC has no battery, so the DC branch of the AC/DC switch could not
  be run live), Windows idle, `display_required` true, `locked` false, `fullscreen_busy`
  false, foreground "firefox.exe", `foreground_is_own` false.
- Device names on real handles: 7 raw input devices (keyboards and mice) with names
  ("USB Receiver", "Razer BlackWidow V3", "G502 HERO Gaming Mouse"), parts ("Col01"),
  physical USB ids and paths; `device_output` ("", 0) for all (none is vJoy).
- Listener: registers (`listening` true), first display-state report "on" within 10 ms,
  stops cleanly (`listening` false).
- Start the screen saver: `start_screen_saver` -> running, `fullscreen_busy` true,
  foreground "scrnsave.scr"; it ended by itself after about 2-3 s (`saver_running`
  false), before the probe's end step. Windows idle stayed at 0.00-0.06 s the whole
  session, so something on this PC keeps resetting the idle time; the listener's 5 s
  watch saw no raw input in that time (`last_seen` None). The cause is unverified.
- Displays off: `power_off_displays` -> display-state report "off" at 2.6 s, then "on"
  0.8 s later; the listener counted a press shortly after (last_press set), so real input
  (the user or the remote tool) woke them. The off/on reports both arrive.
- Settings: screen saver registry values and the display-off power setting are the same
  before and after (compared files).
- Still needs a press: real raw input naming a device (S30/S33), a wake by a ticked
  device, the DC wait (needs a battery PC).

## 5. qt.conf — RUST-PKG-QT-CONF: verified

- Built `gremlin_input_tester` with `--features qt` (Qt 6.11.2, `QMAKE` set) from the
  snapshot. The scratchpad path was too long for `cl.exe` (C1083 on cxx-qt's generated
  `public-initializer.cpp`), so the target folder was the short `E:\lct` (a build folder
  only; still on disk, safe to delete). Note for packaging: deep build folders break the
  cxx-qt C++ step.
- Packaged flat by hand in `...\scratchpad\live\pkg`: the exe, `windeployqt --release
  --qmldir qml --plugindir qt\plugins --qml-deploy-dir qt\qml` with the same switches as
  `tools/package_native.py`, `qt.conf` with `Plugins = qt/plugins` and
  `QmlImports = qt/qml`, `qml	ester\`, `qml\Style.qml`, `theme\`.
- Run with `PATH` cut to `C:\Windows\System32;C:\Windows` (no Qt on the path, no
  `QT_PLUGIN_PATH`), `QT_QPA_PLATFORM=offscreen`, `QT_DEBUG_PLUGINS=1`, `QML_IMPORT_TRACE=1`:
  Qt searched `pkg\qt\plugins\platforms` first and loaded
  `pkg\qt\plugins\platforms\qoffscreen.dll`; the QML engine's first import path is
  `pkg\qt\qml` and every Qt module (QtQuick, Layouts, Window, Controls Basic and Universal,
  Templates) loaded from there; `Gremlin.Style` resolved to `pkg\qml\Style.qml`, `theme\`
  was added as an import path; no QML error; the window loaded and ran until it was ended
  with `taskkill` after 10 s. So `qt.conf` works for both plugins and QML modules.
- **Finding (packaging): windeployqt does not deploy `qoffscreen.dll`.** The first run
  (only what windeployqt copied) failed with "Could not find the Qt platform plugin
  'offscreen'" (it had looked in `qt\plugins\platforms`, found only `qwindows.dll`), and
  the debug exe did not exit on its own (killed after 8 s; probably the debug `abort()`
  box, unverified). For the second run `qoffscreen.dll` was copied in by hand. If CI or a
  test runs the packaged program offscreen, `package_native.py` (or `qt_keep.txt`) must
  add it; a user install does not need it.

## Put back

- vJoy 3 relinquished, free, at rest (read back through dill); vJoy 1-2 untouched.
- ViGEm: all test pads unplugged; XInput shows no pads.
- HidHide: state identical to the saved before state (cloak, inverse, apps, devices).
- VKB: enabled, `OK`, plugged in for the installed program.
- Screen saver and display-off settings unchanged. The installed program's Run stayed
  stopped throughout; its log shows only device re-scans.
