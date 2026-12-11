# Gap audit, page 01 (app shell), agent GAP01, 2026-12-11

Section 10 of `claude/program-map/01-app-shell.md`. Gaps already closed (K1-K21, UP-INSTALL-QML, AUD-THREADS-10, PYSIDE-WRAPPERS, AUD-LINT-01, the SEARCH-* and REFERENCES-BUILD entries, AU-116, AU-74, C4, C19, to-dos 45, 127 and 128, INSTALLER-CLOSE-UNTRIED, QT-LOG-NOT-WRITTEN-INSTALLED, SEARCH-HEALTH-BUILD) were skipped. WINDOW-BLANK-AFTER-WINDOWS-SHOW and START-MINIMIZED-NESTED-HIDE say "closed pending the user's test", so they were skipped as closed. The "Test set-up" paragraph describes the test harness and holds no gap.

### 01 TRACE-HINT-OSC — Trace hint does not mention OSC
Verdict: VALID
Proof: `qml/LiveLogTrace.qml:502-504` "Every trace also writes device plug/unplug, " + "Start/Stop and HidHide changes." (no OSC).

### 01 AU-56 — 200 % UI scale cuts contents off
Verdict: FIXED
Proof: closed by the user 2026-10-12 (old to-do 1, `claude/audits/2026-12-11-todo-audit/todo-before-audit.md:59`); `test_main_window_fits.py::test_when_even_the_icons_dont_fit_the_toolbar_scrolls` (200 %, 800 wide); `test_tool_windows_fit.py` (800 x 600 at 200 %, DialogOptions in the list at :37).

### 01 AU-119 — about 20 tests wait a fixed short time
Verdict: VALID (partly fixed; lead decision 2026-12-11: not a full close)
Proof: the parts page 01 named are fixed; leftovers stay open on pages 06 (`test_osc_run.py:184` `_wait(150)` etc.) and 07 (Device Mapping Editor window smokes). Fixed parts: a3bff95c "Stage 1: the safety net"; `test/action_interaction/waits.py:1-6` (waits end on a result, GL-001, AU-119); `test/unit/test_watchdog.py:12-13` "no fixed waits (GL-001, GL-002; 01 S94)".

### 01 GL-007 — tray in real use (hands-on)
Verdict: USER
Proof: a monitor reconnect and the real tray on the user's PC are hands-on (to-do 5); the logic is covered by `test_tray_window_sync.py` and the tray tests in `test_stage1_app_profile.py:514-647`.

### 01 GL-008 — restart, folder changes and update skip have no tests
Verdict: FIXED
Proof: `test/unit/test_stage1_app_profile.py:660` "GL-008: restart, folders, legacy copy, update skip"; tests at :663, :721, :750, :795.

### 01 to-do 52 — moving everything onto the shared pieces "not started"
Verdict: STALE
Proof: DangerButton in 16 QML files, SearchBox 11, MessageLine 10, UndoBar 5, SectionHeading 13, EmptyState 12; to-do audit `part-C.md:14` DONE (ea296dde).

### 01 to-dos 53, 54 — Help gap fill and Show me links
Verdict: FIXED
Proof: 384891fb "Help: fix outdated text, add missing topics, fill in thin ones"; ec5a042b "Help: Open and Show me links to menus, toolbar, windows and settings".

### 01 to-dos 42, 43, 44, 47, 50 — test housekeeping
Verdict: FIXED (42, 43, 44, 47); STALE (50)
Proof: `claude/audits/2026-12-11-todo-audit/part-B.md:91-113` (571208b9, de73a665, 46820406; `test/run_tests.py:30-33`; `test/vjoy_guard.py:182`; `test/unit/conftest.py:377`) and `part-C.md:6-8` (50 seen once on 2026-10-09, never since).

### 01 (nothing owns) — what `signal.configChanged` means
Verdict: USER
Proof: hangs on open question Q12 (section 9, line 624); `gremlin/signal.py:88` `configChanged = QtCore.Signal()` has no comment; sent as a reload trigger by `gremlin/ui/device_pack.py:2764`, `gremlin/ui/history_model.py:526`.

### 01 DRV-1 — driver setup in the installer, untested parts
Verdict: VALID (narrowed)
Proof: `gremlin/drivers.py:66` `_MSI_ARGS = ("/exenoui", "/qn", "/norestart")  # UNTESTED`. No longer apply: ISCC compile (release-exe.yml:92-94 builds the installer every release), ViGEmBus SHA-256 (pinned, `tools/fetch_drivers.py:58`), installs on real drivers (test machine, `claude/timings.md:1204`, `claude/audits/2026-11-21-vjoy-22-compat/vm.md`). Unsure: the 2026-11-21 test-machine "helper installs 3 drivers" run may already have exercised `/exenoui`; the code comment still says UNTESTED, so I kept it open.

### 01 VCRUNTIME-1 — runtime install not yet run in the test machine
Verdict: FIXED
Proof: `claude/timings.md:1204` (test machine tests 1-4, "silent install + runtime", 06:52-07:11 after S193 built 06:49) and `:1211` ("runtime prompt (30a ok)").

### 01 RUNTIME-ROW-1 — runtime row shows unticked in setup
Verdict: USER
Proof: left as is by the user (2026-11-21, to-do 161 PARKED); still two AddCheckBox rows in `installer/gremlin_platforms.iss` FillDriverList.

### 01 VJOY-ALIKE-PRESET — two devices alike in the full preset
Verdict: FIXED
Proof: `gremlin/drivers.py:545-549` `max(0, min(128, 129 - vjoy_id))`; `installer/gremlin_platforms.iss:1341`; test machine devices 128/127/126/125 buttons (`vm.md:5-6`).

### 01 VJOY-UPDATE-LOSES-1 — vJoy update loses a device
Verdict: FIXED
Proof: cb1010aa "1.1.1: a vJoy update keeps the devices; Help rewritten for plain reading"; `test_drivers_e2e.py:950` `test_vjoy_update_that_loses_device_2_reports_lost_and_added` and the update tests to :1129.

### 01 VJOY-AXES-1 — zero axes, runtime redirect, prompt in front
Verdict: VALID
Proof: `gremlin/driver_jobs.py:430` `if device.axes:  # UNVERIFIED: how vJoyConfig takes zero axes`; no later test-machine run recorded in `claude/timings.md`.

### 01 VIGEM-VERSION-1 — ViGEmBus version read from the file
Verdict: FIXED
Proof: `gremlin/drivers.py:283-290` reads the Uninstall entry's DisplayVersion first; `test_drivers.py:104` `test_vigembus_version_comes_from_the_uninstall_entry`.

### 01 START-WITH-WINDOWS-1 — known limits
Verdict: VALID
Proof: `gremlin/startup_entry.py:110-121` `command()` (pythonw + joystick_gremlin.py from source); the Run value is written only in `set_enabled` (:160-166), never refreshed at start.

### 01 CONTROL-API-1 — switch and trace date line untried
Verdict: FIXED
Proof: `claude/audits/2026-11-23-control-api-sweep/README.md` (installed 1.1.1, switch on, CLI 137/138, MCP 44/44, switch refuses `option set`); `live2.md` section 4 (date lines captured); page 13 CTL-NOT-TRIED closed (`13-control-api.md:130`).

### 01 PYSIDE-METAOBJECT — metaObject() reads left open
Verdict: VALID
Proof: `gremlin/ui/action_model.py:129` `meta = self.metaObject()`; `gremlin/ui/control_windows.py:248` `if item.metaObject().indexOfMethod("click()") >= 0:` and `:302`.
