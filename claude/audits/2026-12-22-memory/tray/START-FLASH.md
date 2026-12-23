# START-FLASH: the window that shows on the main screen before the program places it (2026-12-22, 19:02 to 19:16)

INV-FLASH looked into "every test copy started on a named screen briefly showed one Qt window (`Qt6112QWindowIcon` at -11,-585 to 1761,596) partly on DISPLAY1" (CHECK-FONTS.md, CHECK-SEGMENT-HEAP.md row 13). No code was changed; nothing was committed.

## Answer in short

- **The window is the program's own main window** (`qml/Main.qml`, the `ApplicationWindow`): title "Gremlin-Platforms R2 2.0.7 - Untitled", class `Qt6112QWindowIcon`, at Main.qml's default size of 1400 x 900.
- **Why it is shown before it is placed:** Main.qml declares `visible: true` (line 110). Qt applies that visibility while it completes the component (`componentComplete`), and that happens before `Component.onCompleted` runs. The saved place is only applied later, by `_windowPlacement.restore(_root)` at line 236, near the end of that `onCompleted`. The native window is therefore created and shown at **Qt's automatic place**. It stays there for about 230-270 ms, then the program moves it to its saved place.
- **Where it appears depends on the mouse, not on the named screen.** Qt puts a window that has no position on the screen under the mouse. If the window fits on that screen, Qt centres it there. If it does not fit, Qt leaves it at logical (0,0), converted with that screen's scale and origin. With the mouse on DISPLAY1 the window appears centred on DISPLAY1 (my runs). With the mouse on DISPLAY6 it lands at -11,-585 to 1761,596, which is the exact rectangle in the earlier reports. Either way it is on DISPLAY1.
- **The user's own program does the same** (same code). Their saved place is on DISPLAY1, so it usually shows as a small jump (details below).
- **Proposed fix:** create the window hidden, place it while hidden, then show it once, in the right state, from one owner. Tool windows already work this way.

## Evidence

### 1. The fast window logger (3 test copies of dev 2.0.7)

`E:\RustBuild\mem\answers\INV-FLASH\flashlog.py` starts one copy through `tools/test_copy.py` (`test_copy.start(home, screen="DISPLAY5")`; its `Popen` is wrapped only to learn the pid at once). Each copy had its own marked home under `E:\RustBuild\mem\answers\INV-FLASH\<run>`, data copied from `E:\RustBuild\backup-2026-12-22-devinstall`, and the main window's saved place set to DISPLAY5 (3240,2200, 1200 x 760, as `memory_parts.placement` writes it).

The logger polls `EnumWindows` every ~4.6 ms for the copy's pid and records class, title, rect, visible, iconic and owner on every change. The script is per-monitor-DPI aware, so the figures are physical pixels. A visible window on DISPLAY1 was moved to DISPLAY5 at once with `SWP_ASYNCWINDOWPOS`, so the logger never waited on the program.

Times are ms after the process was created:

| Run | Main window created (hidden) | Shown (WS_VISIBLE) at | Moved off DISPLAY1 by the logger | Program's own place applied | Shown before placed |
|---|---|---|---|---|---|
| run1 | 1168 at 1500,360-3622,1766 (DISPLAY1) | 1183 | 1204 | 1429 (3241,2172-4884,3169, DISPLAY5) | **246 ms** |
| run2 (Qt logging on) | 1197, same rect | 1207 | 1227 | 1439, same place | **232 ms** |
| run3 (`--start-minimized`) | 1276, same rect | 1285 | 1309 | 1551, then minimized at 1600, hidden to the tray at 1709 | **267 ms** at the wrong place; **315 ms** shown un-minimized |

- My move added a screen and DPI change inside that span, so the figures are close but not exact for an untouched copy.
- The final place is the program's own (frame 3241,2172), not the logger's (3260,2220). So the program does place the window. It just does so after showing it.
- In my 3 runs the window was on DISPLAY1 for 20-25 ms, until the logger's move. Without a guard it would stay there for the whole span.
- The mouse was on DISPLAY1 for all 3 runs (around 2000,1300-1600).

### 2. Qt's own log (run2, `QT_LOGGING_RULES=qt.qpa.window.debug=true;qt.quick.window.debug=true;qt.qpa.screen.debug=true`, `run2\Gremlin Platforms\logs\qt.log`)

These are the lines, in their order:

1. `qt.quick.window: Component completed for Main_QMLTYPE_243(... visibility=QWindow::Hidden ... geometry=0,0 1400x900)`
2. `qt.quick.window: Applying visible true for Main_QMLTYPE_243(... geometry=0,0 1400x900)`: the `visible: true` of Main.qml, applied at component completion.
3. `QWindowsIntegration::createPlatformWindow ... Requested: QRect(0,0 2100x1350) ... Obtained : QRect(1511,405 2100x1350) margins=QMargins(11, 45, 11, 11)`: no position was set, so Qt centred it on the mouse's screen, DISPLAY1 ("LG ULTRAGEAR+", 150 %).
4. `QWindowsWindow::setVisible ... true`: shown at that place.
5. (the logger's move: `checkForScreenChanged "LG ULTRAGEAR+"->"CF15T (1)"`)
6. Later: `QWindowsBaseWindow::setGeometry_sys ... to QRect(3250,2210 1625x950)`: this is `restore_window`'s `setGeometry` (logical 3240,2200, 1300 x 760 after the minimum width).

### 3. The code

- `qml/Main.qml:108-110`: `width: 1400`, `height: 900`, `visible: true`, with no `x` or `y`. `Component.onCompleted` (line 215) first defines the commands, refreshes the plug-ins, sets the command and action bridges and opens the action list. Only then does it call `_windowPlacement.restore(_root)` (line 236).
- `native/crates/ui/src/window_placement.rs`, `restore_window`: `window.set_visibility(false)` comes before `window.set_geometry(fitted)`. Through `native/crates/ui/src/placement.cpp` op 0 this is `QWindow::setVisibility(QWindow::Windowed)`, which is `showNormal()`. So the restore itself would also show a hidden window before it places it. This is why "create hidden" alone is not enough.
- **Tool windows already do it right.** `restore_tool` uses `set_maximized`, which calls `setWindowStates` when the window is hidden ("Windowed or maximized without showing a hidden window"). `qml/ToolWindowMemory.qml` restores in `Component.onCompleted` while the window is hidden. `qml/helpers.js:132` calls `window.show()` afterwards.
- **What that pattern gives.** In CHECK-FONT's and M-SEG's copies, the Device Library and the Device Mapping Editor were opened. The guard still moved only one window per copy, the main window at start. So the "place while hidden, then show" pattern opens windows on the right screen in this program.

### 4. Why the earlier rect was exactly -11,-585 to 1761,596

The screens are:

- DISPLAY1: 0,0 to 5120,2160 at 150 % (primary).
- DISPLAY5: 3200,2160 to 5120,3240 at 125 %.
- DISPLAY6: 0,2160 to 1920,3240 at 125 %.
- DISPLAY2: -3840,0 to 0,2160 at 225 %.

Qt's rule for a window with no position, as observed in run2 and step by step:

1. Qt takes the window's logical rect (0,0, 1400 x 900).
2. Qt picks the screen under the mouse.
3. If the window is smaller than 8/9 of that screen's work area, Qt centres it there.
4. Otherwise it leaves the window at (0,0). Qt then converts the rect to physical pixels with that screen's scale and origin: native = (logical - origin) x scale + origin.

What that gives on each screen:

- **Mouse on DISPLAY6.** 900 is more than 8/9 of the work area's 816 logical height, so the window is not centred. x = 0. y = (0 - 2160) x 1.25 + 2160 = -540. The size is 1750 x 1125. Windows adds the frame for DISPLAY1, where the window really sits (11, 45, 11, 11). The result is **-11,-585 to 1761,596**, the reported rect to the pixel. So in those runs the mouse was on DISPLAY6. This is inferred from the exact match; the mouse position at 15:00 was not recorded.
- **Mouse on DISPLAY5** (predicted): -811,-585 to 961,596, top-left of DISPLAY1.
- **Mouse on DISPLAY2** (predicted): frame from x 4789, y -45, 3172 x 2081. Only a ~330 px strip shows, at DISPLAY1's right edge. The guard's centre test would miss it.
- **Mouse on DISPLAY1** (observed): centred, 1500,360 to 3622,1766.

So the window lands on DISPLAY1 whichever screen the mouse is on. Only the part of DISPLAY1 changes.

## Does the user's own program do the same?

Yes. This is read-only reasoning; I did not touch their program. It runs the same Main.qml and `restore_window`. Their saved place, from the 2026-12-22 data backup, is logical 989,244, 1516 x 988, not maximized, on DISPLAY1.

- **Mouse on DISPLAY1 at start** (the usual case): the window first appears centred on DISPLAY1 at logical 1007,270, 1400 x 900. About 0.25 s later it moves 18 px left and 26 px up and grows by 116 x 88. That is a small jump, easy to miss: their saved place hides it, as the brief suspected.
- **Mouse on a side screen at start:** the window first appears at the top-left of DISPLAY1, partly above the top edge. With the mouse on DISPLAY2 it is a strip at DISPLAY1's right edge. About 0.25 s later it jumps to the saved place.
- **`--start-minimized`** (the Windows sign-in start, S194; Start with Windows is off in their data today): the window is shown normally for about 0.3 s, first at the automatic place, then at the saved place. Only then does it go to the tray (run3). That does not match S194, "At sign-in the program opens minimized".

## The fix I propose (not built)

1. **`qml/Main.qml`**: set `visible: false`, so the window is created hidden.
2. **`window_placement.rs` `restore_window`**: place only, never show.
   - Use `set_maximized` (`setWindowStates` while hidden), then `set_geometry`, as `restore_tool` does. Drop the leading `set_visibility(false)` and the trailing `set_visibility(true)`.
   - With a position set before the native window exists, Qt does not use its automatic place (`positionAutomatic` is off). It creates the window at the saved rect, on the saved screen, at that screen's scale.
   - Optional: use `margins_on` for the main window too. Its fallback frame (11, 45, 11, 11) is the 150 % value, so it is a few pixels off on a 125 % screen.
3. **One owner shows the main window, once, after it is placed and after the command line is read.** This is the start (`shell/program.rs` / `start_steps.rs`), before the event loop runs. Main.qml's `_timeFirstFrame` already expects "the program has shown the window, before the event loop runs". It shows the window:
   - maximized if it was saved maximized, otherwise normal;
   - with `--start-minimized`: straight to the tray when Minimize to tray is on and the tray icon exists, never shown first; otherwise shown minimized.

   The tray is made after `after_main_loaded` today (`program.rs`, around line 585), so the show step must come after the tray or ask for it. The agent that builds this reads that order first.
4. **Tests that fail on today's code:**
   - **Rust, `ui::window_placement::tests`:** a hidden fake window gets `restore_window`. Expect no `set_visibility` call and `set_geometry` while still hidden. Today the first call is `set_visibility(false)`, so it fails.
   - **The saved-answer test pins the old order.** `every_call_result_and_setting_matches_the_python_class` checks the calls against the old order, so its saved answers must be updated in the same batch.
   - **A source pin on `qml/Main.qml`:** the root window has `visible: false`. It fails today (`visible: true`, line 110).
   - **The start step, with fakes:** the main window is shown exactly once, after the restore. With `--start-minimized` it is never shown un-minimized. Today the show happens in QML before the restore, so only the live check below sees it end to end.
   - **Live check in the build, install and test step:** a test copy whose saved place is on DISPLAY5, with this logger.
     - The main window's first visible rect must be its saved place, and nothing may be shown on DISPLAY1 (screen guard moves = 0). Today the first visible rect is Qt's automatic place, 232-267 ms earlier.
     - A `--start-minimized` copy must never be visible un-minimized. Today it is, for 315 ms.
5. **Spec (change control, ask before coding).** S79 says the place is "restored at start", and it is, but only after the window has appeared elsewhere. Proposed addition to S79: "The main window first appears at its restored place, size and state; it is never shown anywhere else first." This adds a statement, so it needs the user's yes. The `--start-minimized` flash is a gap under S194 as written ("opens minimized").
6. **Effort.** 3-8 min per agent (timings.md: agent fix). Rust fixes without cargo took 1-4 min on 2026-12-21. There are two pieces: the placement rule with its tests (ui crate), and Main.qml with the start show step (app crate and QML). They touch different files, so they can run in parallel. The batch build and the live check come on top.

Upstream (R13, develop) was not compared; the lead's recommendation step should add that.

## Found on the way

**`--test-screen <name>` does not place windows on the named screen in any branch.** I checked this in the code only.

- `test_mode/test_home.rs` `environment()` uses the screen only to leave off-screen mode off. Nothing else reads `test_screen`.
- Where a test copy's main window opens comes only from `global/internal/window-x/y/width/height` in its configuration.json.
- `tools/memory_parts.py` rewrites those settings to the named screen, which is why its copies were on DISPLAY5 and DISPLAY6. `tools/test_copy.py` `copy_user_data` does not.
- So `test_copy.start(home, screen="DISPLAY5", copy_from=<user data>)` would open the main window at the user's saved place, which is on DISPLAY1, for the copy's whole life.
- I did not run that, and my script rewrote the place before every start.

## Incidents

- In each of my 3 copies the main window was visible on DISPLAY1 for 20-25 ms before my logger moved it. That is the flash under study. No other window of mine touched DISPLAY1.
- At most one copy of mine ran at a time, and free RAM was 36.3-36.6 GB before each start. `program.paths` had no entry outside the copy's home or the deploy folder in any run.
- Every copy ended through its own `program.exit` (exit 0). I killed nothing and stopped nothing else.
- The real-data guard raised nothing in any run: "real data folder C:\Users\Stacie\Gremlin Platforms fingerprinted; left out: logs, api, gremlin.lock". The deploy folder was not changed. No registry, GFlags or IFEO changes, no downloads, no cargo.
- The first start attempt ended at once (exit 1, "qml/Main.qml was not found"). `test_copy.py` does not set `GREMLIN_RESOURCE_DIR`, and the deploy keeps the QML in `..\res`. The script now sets it, and TEMP/TMP, to the copy's home, as `memory_parts.py` does.

## Files (not in git)

- `E:\RustBuild\mem\answers\INV-FLASH\flashlog.py`: the logger and starter.
- `E:\RustBuild\mem\answers\INV-FLASH\run1.events.jsonl`, `run2.events.jsonl` and `run3.events.jsonl`: every window event, the cursor before and after, the monitors and the `window.list` answer.
- `E:\RustBuild\mem\answers\INV-FLASH\run2\Gremlin Platforms\logs\qt.log`: Qt's window log.
- `E:\RustBuild\mem\answers\INV-FLASH\run*\`: the test homes.
