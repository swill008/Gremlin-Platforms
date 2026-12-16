# GC-TOOLS: function test and screen evaluation of Gremlin-Platforms 2.0.2 (tools, logs, Help, Search, Health, control API)

Start 08:13, end 08:29 (clock). Off-screen test copy, own folder `E:\GuiCheck\GC-TOOLS`.
Counts (statement groups below): PASS 62, FAIL 7, NOT TESTABLE 27, NOT REACHED 33.
Screenshots: `E:\GuiCheck\GC-TOOLS\shots\` (named in each gripe). The test copy's qt.log and system.log are in `E:\GuiCheck\GC-TOOLS\home\Gremlin Platforms\logs\`.

## Gripes, worst first

**GC-TOOLS-1 (Bug, medium) Red debug mode lags one change behind the Diagnostic logs choice.**
- Screen: Live Log Reader > Debug > Diagnostic logs (same row in Options > General > Diagnostics).
- A user sees: choosing ALL does not put the red frame and DEBUG badge on the windows; the frame appears only after the next change (e.g. choosing Info), and then stays although ALL is gone.
- Steps: Live Log Reader, Debug tab; press Info, Error, ALL (frame count 0 each time, read with `window read Untitled details | grep gremlinDebugFrame`), then press Info (frame count 1), then ALL again (0). Repeated 3 times in one session and again after a restart; waited 3-7 s and moved the test clock, no change.
- Expected: S110 (frame while Diagnostic logs is ALL). Live and Tracing do show the frame at once (seen).
- Cause read in code: `ui/src/backends/option.rs:299-307` `set_log_level` calls `self.log.apply()` first, and `apply` (`app/src/shell/program.rs:937-942`) tells the frame to re-read; the frame reads the SAVED level (`ui/src/backends/debug_mode.rs:48-55`), which is written only after (`option.rs:304-306`). Certain.
- Fix: save the level before the notice (or notify after the write).

**GC-TOOLS-2 (Bug, medium) First right-click in Health shows a menu without "Change target..." and "Remove binding...", and Qt warns.**
- Screen: Health, right-click a line the first time after the window opens.
- A user sees: the menu has only Open, Copy as text, Undo. The fix entries are the point of Health. From the second right-click on, the full menu appears.
- Steps: fresh start, load a profile with missing outputs (sample `avjoy_map_to_vjoy.xml`), open Tools > Mapping > Health, right-click a line. Seen in two sessions (08:24:06 and 08:28:37). qt.log then holds "qt.qml.binding.removal: Overwriting binding on ThemedMenuItem::visible at theme/Gremlin/Menus/ThemedMenu.qml:54 that was initially bound at qml/DialogHealth.qml:470:13".
- Expected: 01 S197 (the menu has Change target... and Remove binding...).
- Cause: `ThemedMenu._show()` writes `visible` on an item whose `visible` is bound in DialogHealth.qml (the Undo item at line 466-470; the fix items likely too). Menu position at the window corner was a test artefact (`_rowMenu.popup()` without a point, DialogHealth.qml:330), not a gripe.
- Fix: drive the items' visibility through one path (the menu's, not a QML binding), then add a test that opens the menu once and checks the log stays clean.

**GC-TOOLS-3 (Looks, medium) Trace tab: the toolbar runs out of room at the window's normal size.**
- Screen: Live Log Reader > Trace (window default 1000 x 640; minimum 720 x 480). Screenshots `shots/llr_tr.png`, `shots/tr3.png`, `shots/tr5.png`.
- A user sees: the Find box is zero pixels wide (invisible) with tracing off or on; with tracing on, the green "since HH:MM:SS - 0:03 running" text pushes "Show Trace File" and "Options" past the right edge ("Sh..." is cut). At 1400 wide all fits.
- Evidence: `window read "Live Log Reader" details`: `searchField x=600 width=0`; `traceOptions x=1101` in a window 1000 wide. Repeated 2 times.
- Expected: S149 (Find, Show, Points, Clear View, Show Trace File and Options are all on the tab). Options holds the axis and file size settings, so it is unreachable at the default size while tracing.
- Fix: let the Find box keep a minimum width and wrap or shorten the status text; raise the window's minimum width.

**GC-TOOLS-4 (Bug, medium) Search: the matched letters are not highlighted.**
- Screen: Search results. Screenshots `shots/s5c.png`, `shots/s7c.png`.
- A user sees: no highlighted letters in any row (Input or Action column), although S159 and the Help topic "Search your profiles" say "The matching letters are highlighted".
- Evidence: `window read Search details` shows the row text carries `<span style="background-color:#fde68a; color:#000000">Axis</span>`, but the labels use `textFormat: Text.StyledText` (`qml/search/SearchResultRow.qml:141, 149, 160, 218`), and Qt's styled text ignores `span` styles. Certain (picture and code agree). Related: the fuzzy match lets "axis" with Aa (Match case) match "Map ... Axis" through scattered letters across words, so even a working highlight would be noisy.
- Fix: draw the highlight as rich text with `<font color>`/`<b>` styled text, or use RichText.

**GC-TOOLS-5 (Missing, low) Search: an invalid regular expression is not called invalid.**
- With **.\*** on, typing `(unclosed` shows only "Nothing found for '(unclosed' in All profiles." and "Turn off Regular expression" (`shots/s12.png`). S159 says an invalid expression "says so under the box". No such text exists in the Rust code (searched `search_window*.rs`, `search_query*.rs`). Repeated 2 times.

**GC-TOOLS-6 (Bug, low) Trace options panel does not close on Esc.**
- Live Log Reader > Trace > Options: press Esc twice; the panel stays (focus stays on the Options button). Clicking outside closes it. Spec S149 and the QML comment say Escape closes it. The Popup has `closePolicy: CloseOnEscape` but no `focus: true` (`qml/LiveLogTrace.qml:277-283`). Repeated 2 times, from a fresh open.

**GC-TOOLS-7 (Looks, medium) Minimum sizes of Search and the Live Log Reader are too small, worse at 150 %.**
- Search at its minimum (640 x 420 at 100 %): the results column is about 120 px wide (rows show "D..." and a blank chip) and the sidebar is cut after "vJoy" with Xbox and OSC out of reach (`shots/smin.png`). At 150 % (960 x 630) the results column is about 170 px (`shots/s150min.png`).
- Live Log Reader at 150 % and its minimum (1080 x 720): the Find box, "Open Logs Folder", "Save Feed..." and "Save Diagnostics..." are cut at the right edge (`shots/llr150min.png`; at a saved 1400 px width the Find box ends at x=1512).
- Health cannot be made narrower than 1100 px at 100 % (and 1650 at 150 %), which is fine, so the other windows should follow the same rule.
- Fix: set the minimum sizes from the content (the Debug row alone needs about 1000 px at 100 %).

**GC-TOOLS-8 (Wording, medium) Help and the spec say a click opens a Search result; the program selects it, and a double-click or Enter opens it.**
- Help "Search your profiles" step 3: "Click a result, or select it and press Enter"; S166: "Clicking a result, or Enter on it, opens it". In the program a single click shows the Details pane only (`shots/s10.png`); a double click opened Device Bindings on the row (`shots/openrow.png`). Search's own welcome text says "Enter or a double-click opens it", which is right. Fix the Help topic and S166.

**GC-TOOLS-9 (Wording, low) Three different menu-path arrows on one Options page.**
- Options > General descriptions: "Exit from File > Exit", "(Tools > History)", "Tools -> Device Setup -> HidHide", "(Options -> Folders)"; the glossary and the rest of the program use the single arrow "›" (as in "Help › What's New"). The option "Log When Not Responding" and others are right.

**GC-TOOLS-10 (Missing, low) Release dates in What's New.**
- The shipped notes for 2.0.1 and 2.0.2 have no "Released YYYY-MM-DD" line, so those two versions show no date while 1.1.3 and older do (`shots/wn1.png`, file `E:\GuiCheck\app\release-notes\2.0.2.md`). S203f says every released version has the line. (The repo copy of 2.0.2.md now has it; `release-notes/2.0.1.md` still lacks it.) Dates read "12/6/2026" (US style) while the rest of the program uses year-month-day.

**GC-TOOLS-11 (Wording, low) Small text slips.**
- Health "Why": "vJoy 1's Z Axis is not Found (vJoy 1 has no Axes)." (capital F and A) (`shots/h2.png`).
- Live Log Reader: "1 entries" (Qt log).
- Trace state block (and Save Diagnostics state.txt): "Profile: Untitled.xml, not running" (an unsaved profile has no .xml), "Screen saver: on, wait Windows' wait", "Power off displays: on, wait Windows' wait" (reads like a placeholder).
- Trace status bar: "In Save Diagnostics" (not a sentence).
- Options > General: "Refresh axes when Run starts" next to "Refresh axis on mode change" (plural vs singular), and its description "Use known physical device state to perform actions using these values when the profile starts running." is hard to read.

**GC-TOOLS-12 (Looks, low) Contrast and clipping.**
- Live Log Reader tab names that are not selected (Config, Input Monitor, Trace) are dark gray on black; the selected tab has no underline, only a brighter color (`shots/llr1.png`).
- Trace tab left list: "Screen Saver Mode (listening, countdow..." and "Window (shown, hidden, tray, pages, dis..." are cut at 1000 px (`shots/llr_tr.png`); no tooltip.
- Help topic list cuts "Control the program from other progr..." at the minimum list width.

**GC-TOOLS-13 (Awkward, low) Control line and Trace menu.**
- `gremlin-ctl trace on window` ticks the Window row but leaves "tracing: no", so nothing is written until `trace on` is also run (the answer says so, but a user expects tracing to start).
- The Trace "Points" menu has Raw, Wiring, Output, Event, HidHide, Screen Saver Mode, Window, OSC, Timing, Out of step; S149 also lists BLOCKED (`shots/tr7.png`).
- The Diagnostic logs row has a tooltip only on Off (`OptionLogLevel.qml:36`); ALL does not say it turns on red debug mode.

**GC-TOOLS-14 (spec text, low) Spec statements that no longer match.** S10 says `log [system|trace] [last N]`; the command is `log [system|trace] -n N` (the Help topic is right). S17 says 45 commands; there are 43. S161 says Search rows carry "[binding output not found]"; the Rust Search shows no such tag (only Health, S197, does), and the action text is red-orange for every row.

### Seen once or could not prove (not counted as gripes)
- Live feed showed one block of Run lines twice right after the first Run with Live on (`shots/llr8.png`); not seen in 4 repeats.
- Search did not list 7 profile files copied into the profiles folder while the program ran (neither after reopening the window nor after moving the test clock 10 s); after a restart they were found (23 uses in 4 profiles). May be the fake clock holding a re-scan; could not prove. If real: a profile added outside the program is not searched until restart.
- qt.log: "DelegateModel::cancel: index out range 5 1" at 08:25:32, around What's New > Show more; "This plugin does not support raise()" 3 times (off-screen artefact).
- After answering Cancel in Save Diagnostics, the old line "Diagnostics saved to ...d1.zip." stays (the window had saved once before); not tried on a fresh window.
- Loading the sample profile shows a box titled "Open Profile": "Test Stick: 5 binding outputs not found." with no hint which outputs or what to do (the profiles agent's area; the Health Why panel does explain it).

## Already known
- None of today's to-do items showed up in this area (199, GUI idle, was not tested). The 2026-12-14 fixes that touch this area held: Esc on error box not tried here; About reads "R2 2.0.2" (`help.about`); Health names the stick "Test Stick"; control tool names vJoy "vJoy Device 1".

## What works especially well
- The control API: every error is one plain sentence with a code, arguments are checked with clear messages ("'lines' is 1 to 2000.", "No window called 'nope'."), exit codes 0/1/2/4 behave as S11, `--json` carries the error as data, help works with the program stopped.
- Trace/Live/Config: confirm boxes (Clear Log, Clear Trace File) follow the shared question (Cancel has focus, Enter cancels); Max size validation says "Max size is 1 to 1000 MB".
- Save Diagnostics zip: complete, user name hidden, state and recent window events included.
- Search's empty state, "Did you mean...?" and the Listen button work; Health's Remove binding asks a precise question and Undo (Ctrl+Z) restores it and clears "unsaved".
- Drivers window matches its Help topic line for line (Preset, Devices 1-16, "Showing 1-8 of 16 devices", Apply plan box).

## Coverage table

PASS / FAIL / NOT TESTABLE (reason) / NOT REACHED. Evidence in short.

### 01 Logs and errors
- S96 PASS system/user/event/qt/logs.txt exist (rotation not tried). S97 PASS (Warning at start). S98 NOT TESTABLE (needs a real crash path). S98a PASS for QML warnings in qt.log (seen); windowed system.log not tried. S99 NOT REACHED. S100 NOT TESTABLE (hard crash). S101 PASS (marker line, time stamps; 1 MB / 5 MB limits NOT REACHED). S102 NOT REACHED. S103 PASS (Run lines are Info, only Live shows them).
### Live Log Reader
- S104 PASS (tabs, remembered tab/Log/Show after a restart; Find empty, Live off). S105 PASS (Clear Log asks); Copy All NOT TESTABLE (clipboard refused outside real mode, `live_debug_model.rs:236`). S106 PASS (Log/Show/Find, amber, "9 of 95 entries"; traceback NOT REACHED). S107 PASS (8000-line user.log: last 512 KB + Load Whole File). S108 PASS (Clear Log on user.log asked, emptied to 0 bytes; disabled for All logs). S109 PASS (Live shows Info, Clear View, Show Log File, Save Feed button present; Start empty and Save Feed file NOT REACHED). S110 FAIL (GC-TOOLS-1). S111 PASS (no blank view; one transient duplicate, see above).
### Trace
- S146 PASS (device list, tick all, "72 of 72", expand; HidHide/Window/Timing rows present; Out-of-step tick present). S147 PASS (switch, Debug menu item, off at start, EVENT lines, since time). S148 PASS for RAW and WIRING; OUTPUT NOT REACHED (no output module in the test rig). S149 FAIL (GC-TOOLS-3, 6, 13; Find, Show, Clear View, Options panel, Max size check, Clear Trace File confirm all work). S150 NOT REACHED. S151 NOT REACHED. S200 NOT REACHED (OSC test mode: OSC agent's area; switch present).
### Log When Not Responding
- S112 PASS (off by default). S113 NOT REACHED (needs a 5 s freeze).
### Updates
- S114 PASS (opens Update window). S115-S123 NOT TESTABLE (network and installer calls refused in test mode; only "Offline: the update check is turned off here." and Try Again seen). S152, S153 NOT TESTABLE (build and installer). S183 NOT REACHED (needs a version change). S203 PASS (heading, Check for Updates button, intro line). S203a PASS (Latest version + Installed tags, newest open). S203b PASS (ten, Show more adds the rest, button gone). S203c NOT TESTABLE (needs the network). S203d PASS (offline). S203e PASS (Help > What's New opens it). S203f FAIL (GC-TOOLS-10). S204 PASS (switch present, on; effect at next start NOT REACHED).
### User data folders
- S124 PASS (data folder default; subfolders exist). S125 NOT REACHED. S126 NOT REACHED. S127 retired.
### Help viewer
- S128 PASS (book of chapters; F1 opens it; chapter F1 NOT REACHED here). S129 PASS for links: all 224 topic links and 682 related entries resolve (script over `qml/help/*.js`); every menu path seen exists; live clicks of Open/Show me links NOT REACHED. S130 PASS (About shows "R2 2.0.2" and the repository). S131 PASS (Esc closes Help, About, Check for Updates; Esc in Help search clears first). S132 PASS (zip: logs, trace.log, settings, devices.json, versions.json, state.txt, window-state.txt, recent events, profile when ticked; user name removed). S133 NOT TESTABLE (needs a newer release from the network). S134-S136 NOT REACHED (other agents' areas). S137 PASS (live filter, "86 topics match", "k of n", F3, "No topic mentions 'xyzzyq'"). S138 PARTLY (handle and fold seen; drag/double-click NOT REACHED). S139 NOT REACHED. S140 PASS (two confirm boxes follow the rule). S141 PASS for Help search. S142-S145 NOT REACHED.
### Search window
- S157 PASS (opens from command; Esc clears then closes). S158 PARTLY (open profile "(open)" and profiles in folder at start found; later-added files not found, see above; Device Library and typed-text NOT REACHED). S159 FAIL (GC-TOOLS-4, 5; fuzzy, Did you mean, Aa/ab/.* work). S160 PASS (key:, vjoy:, device:"Test Stick", profile:, mode:, action:, xbox:, osc:, mouse: run; ? list NOT REACHED). S161 PASS (groups, counts, Fold all); column sort and tags NOT REACHED. S162 PASS (Look in, Show filters with counts). S163, S164 NOT REACHED. S165 PASS (Listen filled `device:"Test Stick" "Button 1"`; "Heard:" line not caught). S166 PASS (double click/Enter opens; see GC-TOOLS-8). S167 PARTLY (Details pane seen: Where, Action, Binding, Sends to, Mode chain, 5 buttons; right-click menu NOT REACHED in Search). S168 PASS (focus in box, hint line, Esc). S169 PASS (welcome and nothing-found). S170, S171 NOT REACHED. S172 PASS (no change from searching). S173 NOT TESTABLE (installer).
### Window, tray and tracing
- S174-S176 NOT REACHED (needs minimize/tray; WINDOW trace line "moved to ..." seen once, resize line did not show). S177 PASS (recent events in zip and Save Window State). S178 PASS (block in system.log at Warning). S179 NOT REACHED. S184 NOT REACHED. S185 PASS (state block in trace and zip). S186 NOT REACHED. S198 PASS (date line "--- 2026-12-15 ---").
### Drivers in the installer, Drivers window
- S187-S193 NOT TESTABLE (setup program). S193's runtime row NOT TESTABLE. S194 NOT TESTABLE (registry blocked in test mode, `os_win/src/startup_entry.rs:55`); the option row and its description exist. S195 PASS for Health (Remove binding asks the exact question, Undo works); the Search-menu copy NOT REACHED. S196 PARTLY (Listen first, suggestion tick under the bar, welcome only when empty). S197 PASS (toolbar count in red, Look in, four checks with counts, Why panel with a Drivers link, multi-pick NOT REACHED).
- Tools > Drivers window: PASS against its Help (missing/old/installed rows, Apply plan box, Preset/Devices); actually running Apply NOT TESTABLE.
### 13 Control API (S1-S56)
- S1 PASS (pipe, endpoint file). S2 PASS (`option set` on the switch refused: "Only the user can change this setting, in Options › General."; off-by-default and the off message NOT REACHED, would cut my own control). S3 PASS. S4 PASS. S5 PASS. S6 PASS (list, open, close, read, screenshot, press, type). S7 NOT REACHED (could not read History). S8 PASS (one log line per call, "-> error:" lines, "by API"). S9 PARTLY PASS (answers and limits; too_large and 30 s NOT REACHED). S10 PASS (all commands; `log -n`, see GC-TOOLS-14). S11 PASS for exit 0, 1, 2, 4 and `--json`; exit 3 NOT REACHED (needs another version). S12 PARTLY (endpoint.json present, pid; deleted on quit NOT REACHED, left over after a forced stop). S13 PASS. S14-S16 NOT REACHED. S17 PASS ("No command called 'nope'."; 43 not 45). S18 PASS. S19 PASS (switch refused; bad value messages). S20 PASS for save of Untitled ("The open profile has no file yet..."); load refusal NOT REACHED. S21 PASS. S22 NOT REACHED. S23 PASS. S24 PASS (run start/stop answer, twice safe). S25 PASS (codes not_found, bad_args, refused seen). S26 PASS. S27 PASS. S28 NOT REACHED. S29 PASS (close main refused, open non-command not_found, non-window command points to run-command). S30 PASS ("Give the full path."; CLI makes short paths full). S31 NOT TESTABLE here (MCP hints are on the MCP server, not the exe). S32-S37 PASS (test calls used throughout; reset NOT REACHED). S38-S41 PASS (key, click incl. right/double, drag). S42 PASS (details). S43 PASS (resize clamps to minimum: "width 1080 height 720" at 150 %). S44 PASS (`window set` clamps a spin box 20 to 16; refuses text fields). S45 PASS. S46 PASS ({shown, trayed, tooltip, menu}). S47 PARTLY (plug/unplug NOT REACHED; set_driver PASS). S48 PASS (answer_dialog path and cancel). S49 NOT REACHED. S50 n/a. S51 NOT REACHED. S52 PASS (visible/opacity columns). S53 PASS (popups listed with window). S54 PASS (qt.log lines, next, first). S55, S56 NOT REACHED (OSC agent).
### 09 Help and glossary
- S85 PASS (F1 in main opens the whole book). S86 PARTLY (links and menu paths checked statically; "every action has a topic" NOT REACHED). S87 PARTLY (glossary words: GC-TOOLS-9, 11). S88 NOT REACHED. S89 PASS (Help, About and the theme load in the built exe).
