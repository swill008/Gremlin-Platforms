# GC-TOOLS-2: second pass on tools, Help links, Search, page 02 items, UI scale (Gremlin-Platforms 2.0.2)

Start 08:31, end 09:03 (clock). Own off-screen copy, folder `E:\GuiCheck\GC-TOOLS-2` (scripts in `py\`, shots in `shots\`). Scripts were always in my own folder, so none was overwritten by other testers; nothing needed a re-run for that reason.
Counts: PASS 24, FAIL 3, NOT TESTABLE 11, NOT REACHED 3 (items below).
Esc/Enter off-screen is unreliable (coordinator note), so those observations are under "Needs a visible check", not gripes.

## Gripes, worst first (new ones only; GC-TOOLS-1..14 and GC-DEVICES-1..12 are not repeated)

**GC-TOOLS-2-1 (Bug, medium) Search does not see a profile file that is copied into the profiles folder while the program runs.**
- Confirms the earlier "could not prove". Copied 3 profiles into `...\Gremlin Platforms\profiles` with Search open: "0 uses" for words they hold; after `test.step_clock` 1.5 s, 5 s and 30 s still 0; after closing and reopening Search still 0; after a program restart "macro" gave 12 uses in 1 profile and "key" 5 uses. So the clock is not the cause.
- Cause (code): opening Search only rebuilds the open profile and the Device Library source (`ui/src/backends/search.rs:269-276`); files are re-read only through `SearchIndex::file_saved` (`core/src/search_index.rs:1173`), which the program calls when it saves. There is no folder watch or rescan.
- Expected: 01 S158 ("a saved profile is read again when its file changes"; the folder is a source). Certain for the clock; the real-user effect (a profile put there by hand or sync tool is not searched until restart) follows from the code.
- Fix: rescan the folder when Search opens (cheap: file names and times), or watch it.

**GC-TOOLS-2-2 (Bug, low-medium) A Device Library setup saved while Search is open is not found until Search is reopened.**
- Saved "Test Stick" with Save to Device Library; Look in > Device Library said "Nothing found for 'button'" (also after step_clock 2/5/20 s). After closing and reopening Search, the setup was found (5 uses, group "avjoy_map_to_vjoy", no "(open)"). Repeated 2 times. Same cause family as -1 (`refresh_sources` runs on open only).
- Fix: refresh the Library source when a setup is saved or deleted.

**GC-TOOLS-2-3 (Bug, medium) Drivers window: the Apply button lies outside the window at the smallest size.**
- At 200 % and smallest size (1120 x 840) the Apply button is at y=902 in an 840-high window; the text under the vJoy device table is cut ("Each device needs its own number..."). At 150 % the footer is cut too (`shots/sheet_s150_min_12.png`). The same ratio holds at 100 % (everything scales in proportion). No scroll bar is shown. Could not prove whether the page scrolls (no wheel call in the API).
- Expected: the main action reachable at the minimum size. Fix: raise the minimum height or make the page scroll with a visible bar.

**GC-TOOLS-2-4 (Awkward, medium) At 200 % several windows cannot fit a 1920 x 1080 screen, and they cannot be made smaller.**
- Smallest sizes at 200 %: Health 2200 x 840, Device Information 2000 x 600, Auto Mapping Tool 1800 x 800, Manage Modes 1800 x 1000, Options 1800 x 1200, Calibration 1700 x 1200, Device Mapping Editor 1760 x 1380 (default), Export / Import Device 1440 x 1280 (default at 200 %), vJoy Viewer 1600 x 1000. `window.resize` to 100 x 100 leaves them at these sizes (sweep: `sweep_s200.json`). On a 1080p screen part of each is off screen.
- Cause: minimum sizes are multiplied by the scale. Expected: a window never larger than its screen. Fix: clamp the minimum to the screen's work area and let the content scroll.

**GC-TOOLS-2-5 (Wording, low) History says "Changed Gaming only" but the HidHide switch reads "Gaming devices only".** (History entry after pressing the switch, `shots/hist.png`.) Fix: use the switch's words.

**GC-TOOLS-2-6 (Looks, low) History detail pane text touches the list divider.** At 150 % ("Pick a change to see what restoring it does." starts at the divider with no left padding, `sheet_s150_min_12.png`).

**GC-TOOLS-2-7 (Wording, low) TIMING line starts "2026-12-15 10 s: 32 events".** A date is printed in front of the length of the interval; it reads as a typo. (trace.log, 08:49:40.)

**GC-TOOLS-2-8 (Awkward, low) A Show me link for a menu item opens the real menu and leaves it open.** Help "Show me" for File > Save Profile opens the File menu with the item highlighted and the menu stays until a click elsewhere; while it is open, later Show me / Open links did nothing visible (diff 0) until I clicked away. Could be test-mode timing (the flash normally times out); "could not prove".

### What's New release date (claim confirmed, cause found)
Not a bug in the reader. The released 2.0.2 package (`E:\GuiCheck\app\release-notes\2.0.2.md`) has no "Released ..." line; the repo file got it in commit `85cd0d350` (2026-12-14 20:03, "released date in the notes") and `bb16df568` (12-15 03:33, moved under the heading), after the package was built. The reader (`ui/src/notes.rs`, RELEASED regex, line right after the heading) works: 1.1.3 shows "12/6/2026". 2.0.1 also lacks the line in the repo. So the shipped build shows no date for 2.0.1 and 2.0.2; the next build will show 2.0.2's. Dates still read US style (12/6/2026), GC-TOOLS-10.

## Needs a visible check (off-screen artefacts, not gripes)
- Esc did not close the Search "?" popup or the menu popups of Device Library and the main window through the API key call; Show me menus.
- Trace options Esc (GC-TOOLS-6) likewise belongs here.

## Already known
GC-TOOLS-7 (minimum sizes of Search and Live Log Reader) shows at 150 %, 200 % and 70 %: Find box and "Open Logs Folder" cut at the right, Search sidebar/results squeezed ("D..." rows). Everything scales in proportion, so it is the same at every scale. GC-DEVICES-4 (Device ID column cut) and GC-DEVICES-3 (HidHide Programs list below the fold) reproduced at 150 and 200 %. No to-do item numbers seen.

## UI scale (item 3)
- How it works: Options > Interface has "Ignore Windows display scaling" (bool, "takes effect on the next start") and "UI scale" (70-200, "The UI resizes when the slider is released"). The scale applies only while Windows scaling is ignored (`app/src/shell/program.rs:92-110`, `dp`: scale 100 unless scaling_off). Setting the option live resized windows; I also restarted my copy (file.exit, start.sh) at each of 150, 200 and 70 with the ignore switch on. Window sizes remembered from a previous scale are kept as they are (Search stayed 1100 x 700 at 150 %).
- Method: for every window a command opens (23 of 26 ids; Logical Device, OSC Monitor and Save Window State open no window by `window.open`), screenshot at the open size and after `window.resize` to 100 x 100 (clamps to the minimum), plus an automatic check for items past the right edge and zero-width fields (`sweep_s150/s200/s70.json`). Contact sheets of the smallest sizes were looked at for 150 % (3 sheets), 200 % and 70 % (1 sheet each, six riskiest windows). Input Tester is a separate program and was not swept.
- Result: PASS for proportional scaling at 150, 200 and 70 % (min sizes = 100 % minimums x scale, e.g. Search 960 x 630 at 150 %, 1280 x 840 at 200 %). Clipped controls at the smallest size, all scales: Live Log Reader (Find, Open Logs Folder, Copy Shown, Save Diagnostics: GC-TOOLS-7), Search (sidebar, results column), Device Information (Device ID column), Drivers (Apply, -3 above), HidHide (Programs below the fold), Device Library (search hint "(Ctrl..." cut). Overlap: none seen. At 70 % the Health text is about 7 px tall and hard to read (low; expected at that setting). Sizes too big for a 1080p screen at 200 %: -4.
- Options still shows "Allow control from other programs" Off while the test copy is controlled (`--test-api` forces the pipe); test-mode artefact.

## Coverage (what the lead asked for)

### 01 App shell
- Search, Device Library source (S158/S162): PASS after reopening (setup found, 5 uses); FAIL for live refresh (-2).
- "?" prefix list (S160): PASS (nine prefixes, each with an example; Aa/ab/.* line; hint line).
- Right-click menu (S167): PASS (Open, Open in Device Mapping Editor, Copy as text, Search for this target all present). Copy as text result NOT TESTABLE (clipboard refused outside real mode). "Search for this target" PASS (box became `vjoy:"vJoy 1 Button 5"`, 2 uses). Open in Device Mapping Editor not clicked (NOT REACHED).
- Column sort (S161): PASS (Input, Mode, Action headings toggle ascending/descending; Mode all equal).
- Find uses (S163): PASS on Device Bindings (right-click row > Find uses... opened Search with `device:"Test Stick" X Axis`, 4 uses). Other places (Keyboard, OSC, Logical Device pages, vJoy Viewer chip, Manage Modes, Home Search this device) NOT REACHED.
- Help Open / Show me links (S129, S139): PASS. About 35 live clicks over 17 topics; blue links found from screenshots and clicked. Open (new window opened): vJoy Viewer, Drivers (x2), Live Log Reader, HidHide (x3), Screen Saver Mode, Calibration, Device Information, Auto Mapping Tool, Options (x3, from show:option links, Options opened). Page Open: Xbox Output View (Open link; page shown). Show me: toolbar Run (highlight frame), menu File > Save Profile (menu opens, item highlighted), Help > Help, Help > Check for Updates (Help menu opened), Tools > Device Setup > Input Module Setup. Topic links: 8 followed (e.g. "Home and its cards", "The Logical Device", "Start the game after a HidHide change"). Open "Output Module Setup" (open:tools.configureOutput) shows no window, same as the menu command itself (it needs a vJoy output; could not prove it is right). Kinds not reached: show:modebar, show:devicemappingeditor, show:optionpage (topic rows too far down the list to click) = NOT REACHED.
- Tray and minimize (S174-S176, S87): `test.read_tray` PASS ({shown, trayed:false, tooltip "Gremlin-Platforms", menu []}); minimizing or hiding to the tray NOT TESTABLE (no API call minimizes the window; off-screen).
- Trace rows (S176, S179): Window row PASS (WINDOW lines "moved to 580,270 1300x800 on s (100%)" after resize, "unused QML memory released"; no per-event lines); Timing row PASS (TIMING line every 10 s of real time with events, queue wait split, CPU shares; see -7); OSC rows write setup lines; HidHide line PASS; Screen Saver Mode category name is `screen-saver-mode` (control line). Page load/unload lines for pages were not seen. S184 (slow Run start) NOT REACHED (start never took 300 ms).
- Exit code 3 (13 S11): PASS, simulated by setting `"version": 3` in my own endpoint.json: `gremlin-ctl: Gremlin-Platforms speaks control protocol 3; this client speaks 2. ...`, exit 3, `--json` code `version_mismatch`. Restored afterwards.
- S12 endpoint file deleted on quit: PASS (api folder empty after file.exit); exit 4 with the program stopped PASS.
- Control switch off (S2): NOT TESTABLE. Clicking the switch in Options through the API did nothing (the setting is "only the user"; option stayed `no`), so I could not switch it off; the off message stays untested.
- Claims: What's New date: see above (confirmed, cause found). Search and copied-in profiles: confirmed (-1).

### 02 Devices and input
- S8 same scan changes nothing: NOT TESTABLE. `test.plug` always adds a device with a new id (`...0002`), so a scan with identical ids cannot be made; every plug caused "Devices re-read: N connected, 1 new" and a Reload.
- S10 labels from device_db.json: PARTLY. Fallback names ("X Axis", "Z Rotation") PASS in all three Input names choices; the label path NOT TESTABLE (the fake stick's VID/PID 7E57/0001 is not in device_db).
- S31 stick plugged during Run gets claims with Ignore: NOT TESTABLE (a fake stick plugged late has no module; the module of Test Stick is bound to its id). The Ignore part PASS: Run kept going, only "plugged in" and "Devices re-read" events, no restart.
- S37, S38 calibration applied and the once-per-axis Info line: NOT TESTABLE. With Diagnostic logs = Info and a fresh Run, first input on axes 1-6 of Test Stick (no calibration data in its module.json) wrote no "No calibration data for ... - Axis n" line to any log, although the code (`core/src/modules.rs:445-447`) would. A unit test covers it (`core/tests/calibration_no_data_info.rs`). Could not prove whether the fake input path skips calibration; not reported as a gripe.
- S39 reload on scan / after Calibration saves: NOT REACHED.
- S41 last value kept: PARTLY; Home card "last:" exists; the "Refresh axes when Run starts" effect not observable (the sample profile has no output module). NOT REACHED for OSC.
- S78 a setting that can't be saved is shown: NOT TESTABLE (needs a write failure).
- S79 missing HidHide driver is a warning at start: NOT TESTABLE (test mode never touches HidHide, `app/src/tool_hosts/hidhide_tool.rs:6`).
- S83 HidHide choices saved about 1 s later and in History, window size not: PASS (toggled Gaming devices only; History line "Changed Gaming only"; resizing the window wrote no History line; see -5).

### Counts
PASS 24, FAIL 3 (Search folder refresh, Library refresh, Drivers Apply reach; the What's New date is a packaging cause, not a reader bug), NOT TESTABLE 11 (Copy as text, minimize/tray, control switch off, S8, S10 labels, S31, S37/S38, S78, S79, Input Tester sweep, Show me menu timing), NOT REACHED 3 groups (other Find uses places, three Help link kinds, S39/S41 OSC/S184).
