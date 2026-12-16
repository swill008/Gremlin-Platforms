# GC-PROFILES: profiles, modes, profile settings, scripts, Screen Saver Mode (2.0.2, off-screen test copy)

Start 08:13, end 08:34 (system clock). Program 2.0.2, test mode, own user folder `E:\GuiCheck\GC-PROFILES\home`.
Scope: `claude/program-map/04-profile-modes.md` section 8 and `12-screen-saver-mode.md` section 8.

Counts (04 + 12 statements, sub-numbers counted): PASS 52, PASS with a gripe 9 (counted in PASS), FAIL 1 (04 S41 for two dropdowns),
NOT TESTABLE 31, NOT REACHED 47. See the coverage table.

Round trip: set Startup Mode, Macro Default Delay, three vJoy initial values (one clamped), 3 script instances with inputs,
modes with a parent -> Save As -> exit -> start -> the program opens the profile by itself -> every Options page, Manage Modes
and the toolbar match; the saved file diffs clean on a second save (except the path I changed on purpose). PASS.

## Gripes, worst first

**GC-PROFILES-1** (Awkward, medium) Save over a read-only file, Options > Scripts, screen: Save Failed box.
A user sees "Not written. It is still only on this screen." with no reason and no way out (no file name, no "read-only", no Save As offer).
The log line is only "Failed to save profile" with no reason either. Steps: load a read-only profile file, change a mode, Ctrl+S. Expected: S15/S16
spirit: say which file and why (read-only, folder missing), offer Save As. Screenshot `E:\GuiCheck\GC-PROFILES\shots\ro_save.png`. Certainty: reproduced twice (Ctrl+S on read-only file; Save As onto read-only file). Fix: name the file and the Windows reason in the message and log.

**GC-PROFILES-2** (Bug, medium) Parent and Startup Mode dropdowns sort capitals first.
Manage Modes list and the toolbar Mode box list `alpha, BRAVO, Chuck, Default` (ignoring capitals, S41), but the "Inherits from" dropdown and Options > Startup and macros > Startup Mode list `BRAVO, Chuck, Default, Zeta, alpha` (all-capitals first).
Steps: make modes alpha, BRAVO, Default; open Inherits from on any row, or Startup Mode. Expected: 04 S41 / S52 (alphabetical, ignoring capitals; D-04-ALPHA-CASEFOLD).
Screenshots `shots\mm5.png`, `shots\startup_combo.png`. Reproduced 4 times. Fix: sort those two lists with the same case-folded sort as the others.

**GC-PROFILES-3** (Awkward, medium) The Options "This profile" pages grey out controls during a Run with no reason.
While a profile runs, Startup Mode, Macro Default Delay, the vJoy switches and initial values are dimmed, and Add Script stays bright but does nothing when pressed; none of the three pages shows the "The profile is running." note that Manage Modes shows. Also the "Use the Options default" tick box and the three script icon buttons do not look dimmed.
Steps: load any profile, Run, open Options > Startup and macros / vJoy / Scripts. Expected: 04 S49 keeps the running note "The profile is running." in the profile windows (decision 2026-12-13); a bright Add Script that silently does nothing is the worst case.
Screenshots `shots\startup_running.png`, `shots\scripts_running.png`. Certainty: reproduced twice; the missing note is certain (no "running" text on any of the three pages, window read). Fix: show the same note in the strip under the title; dim every locked control.

**GC-PROFILES-4** (Looks, medium) Disabled icon buttons in Manage Modes look enabled.
The rename pencil and the trash can are `enabled=no` while a Run is going, and the trash can is `enabled=no` on the last mode (S39), but they are drawn at full white, next to dimmed combo boxes. Nothing says why the last mode cannot be deleted.
Screenshots `shots\mm_run.png`, `shots\mm0.png`. Reproduced twice. Fix: dim disabled IconButtons and add a tooltip "The last mode cannot be deleted".

**GC-PROFILES-5** (Wording, medium) Load errors show raw Python/XML parser text, run together with the next sentence.
Examples (Error box): "no element found: line 1, column 0" for an empty file; "syntax error: line 1, column 0" for text; "invalid literal for int() with base 10: 'abc'" for a bad version; "could not convert string to float: 'fast'" for a bad Macro Default Delay; "Element settings has no subelement with name macro-default-delay"; "'This profile is of version 17; only versions 14 and 15 and 16 can be read.'" (quoted, "14 and 15 and 16"). The reason is followed by "The profile you had open (...) is open again." in the same paragraph with no break (visible in the Last Profile Didn't Open box too: "...syntax error: line 1, column 0 A new, empty profile is open instead."). A file from a newer version does not say "made by a newer version of the program".
Steps: load `work\empty.xml`, `garbage.xml`, `verabc.xml`, `ver17.xml`, `mixed_ver.xml`. Expected: S23 "show the reason"; plain sentences. Screenshots `shots\ld_empty.png`, `shots\start_damaged.png`. Reproduced twice each. Fix: map the common parse failures to plain sentences ("The file is empty.", "This profile is not a profile file.", "This profile was made by a newer version (17); this program reads 14 to 16.") and put the follow-up on its own line.

**GC-PROFILES-6** (Awkward, medium) A Saved box must be dismissed after every save.
Ctrl+S, Save and Save As each open a modal box "Saved - Saved to the profile. [OK]" that blocks the window, although the footer already says "Saved the profile to <path>". A user who saves often has an extra click each time, and Ctrl+S with nothing changed still shows it.
Screenshot `shots\after_save.png`. Certainty: reproduced every save. Spec S16 says "show 'Saved to the profile.'" (does not say modal). Fix: show it in the footer only, or as a self-closing notice.

**GC-PROFILES-7** (Awkward, medium) Script rename that is refused gives no feedback; script rows are hard to tell apart.
Renaming a script to a name already used by the same file closes the box and nothing changes, no message (also empty name: the box stays with a faint red state). All instances of different files start as "Instance 1", the path is cut in the middle (`E:\GuiCheck\..._and_tick.py`), and the pane title says "Variables of Instance 1" for any of them. The rename box has no title (the Manage Modes one says "Rename existing mode"). The three icon buttons (rename, configure, remove) have no tooltip or label (code: `qml/ScriptManager.qml:389-415`, `IconButton.qml` has no tooltip). The remove question names only "Instance 1" and says "It leaves this profile with its settings here." (unclear).
Steps: add follow_and_tick.py twice, rename Instance 2 to Instance 1. Screenshots `shots\scripts3.png`, `shots\rename_dup.png`, `shots\remove_script.png`. Reproduced twice (rename). Fix: show "A script of that file is already named that"; show the file name as the second line without the folder; add tooltips; reword the remove question ("Its settings in this profile are removed too.").

**GC-PROFILES-8** (Awkward, medium) The auto-load entry row is cryptic.
A new entry shows three buttons "Select Profile", "Browse Executable", "Select Executable" (two different ways to pick a program with near-identical names; the second one opens a list titled "Choose Program"), two unlabeled read-only boxes (which is the profile, which the program?), an on/off switch that is "Off" by default with no heading, and a pencil toggle (turns the program box into a typed pattern) with no tooltip. The profile path is shown with forward slashes (`E:/GuiCheck/...`) while the rest of the program uses backslashes.
Screenshots `shots\autoload_entry.png`, `shots\autoload2.png`. Code `qml/OptionProfileAutoLoading.qml:190-260`. Certainty: certain (looks only; the watcher itself could not be tested, see NOT TESTABLE). Fix: label the boxes "Profile" and "Program", one "Choose Program" button, tooltip on the pencil ("Type a name or pattern"), backslashes.

**GC-PROFILES-9** (Wording, low) Manage Modes: Undo bar misleads, Redo never works, no reason for refused names.
"Last change: Delete mode alpha" stays after later renames and additions (the last change was a rename). The Redo button is always greyed (code says "No Redo here", `DialogManageModes.qml:203`), so it is a permanent dead control. A blank or duplicate name only turns the box border red and greys OK; nothing says which. The delete question says "You can restore it from Tools > History", but History's entry for a mode change says "This part can't be restored on its own" (Undo in the window is the real way).
Screenshots `shots\mm10.png`, `shots\mm3.png`, `shots\history2.png`. Reproduced twice (Last change). Fix: hide Redo here; clear or reword Last change after another edit; add a line "That name is already used." under the box; point the delete question at Undo.

**GC-PROFILES-10** (Looks, medium) Screen Saver Mode: text clipped at the right edge and the smallest size.
At the window's first size (760 x 820) the Hold row text "On hold: a full-screen program is in front (StarCitizen.exe). The countdown starts again when it ends." runs past the edge and is cut ("...starts again w"); at UI scale 150 % and the smallest window the row text "Windows' screen saver wait (7 min)" is also cut. The row also grows when a time is typed (the clear button is a tall square box).
Screenshots `shots\ssm4.png`/`ssm_typed.png`, `shots\min_ssm.png`. Reproduced twice. Fix: wrap those two text kinds (or `elide` plus tooltip); give the content a horizontal minimum.

**GC-PROFILES-11** (Looks, low) Script load errors are dark red on near black.
"Can't load: Syntax error, line 2: ..." is `#a20025` on `#18181b`: contrast about 2.2 to 1. Screenshot `shots\scripts3.png`. Certainty: measured. Fix: a lighter red as the program uses for other errors (the Save error uses `#ff6b6b`-like red in Screen Saver Mode).

**GC-PROFILES-12** (Wording, low) Screen Saver Mode: three copies of the listener message; "wake the PC" vs what a tick does.
When the listener is off, the Listener, Screen saver and Power off rows all say "The keyboard and mouse can't be listened to, so Screen Saver Mode does nothing." in orange (same sentence three times). The Wake PC tab is headed "Allow this device to wake the PC", but a tick means "this device counts as activity for the idle timer" (S28); the tab gives no sentence saying so. Description "Keeps its own idle time from your keyboard and mouse only..." reads clumsily. Screenshots `shots\ssm3.png`, `shots\ssm_wake.png`. Fix: say the message once; add "Ticked devices count as activity; unticked ones are ignored."

**GC-PROFILES-13** (Awkward, low) Missing Recent file asks the unsaved question first.
Choosing a Recent entry whose file is gone first shows "Unsaved Changes" (Save / Discard / Cancel); only after the user answers does it say "Recent Profile Didn't Open". A user who clicked Save saved for nothing. The open profile is kept with its edits (correct, S19). Screenshots `shots\recent_missing0.png`, `shots\recent_missing.png`. Reproduced once. Fix: check the file first.

**GC-PROFILES-14** (Looks, low) vJoy page with every device set to Input leaves a lone heading "vJoy Initial Values (used when the profile runs)" with nothing under it; no empty state. Screenshot `shots\vjoy_input.png`. Fix: hide the heading or write "No vJoy device is an output."

**GC-PROFILES-15** (Looks, low) The load notices ("Open Profile": unknown action type, etc.) are a plain system message box in a different grey style from the program's own dark boxes (Error, Unsaved Changes). Screenshot `shots\op_notice.png`. Certainty: seen once in a separate window (title "Open Profile"). It also blocks Ctrl+O in the main window until OK is pressed.

**GC-PROFILES-16** (Awkward, low) A damaged-but-loadable profile is repaired with no on-screen word. A file with a mode loop (A under B under A), a mode under an unknown parent, a Startup Mode that no mode has, no `<modes>` at all, or both "Default" and "default" opens without any message; only the system log says it (`Mode 'B' names a parent mode ... kept as a top-level mode`, `This profile has no modes; the mode Default was added.`). The two look-alike modes "Default" and "default" both load (a user cannot make that pair in Manage Modes, S40). Fits S27/S40 as written; reported because the user cannot know the profile was changed. Certainty: could not prove it matters.

**GC-PROFILES-17** (Wording, low) Script variable list: "Follow (req)" and "Rec" are abbreviations. The red bar on a required variable has no legend. Screenshot `shots\script_cfg.png`. Fix: "Follow (required)", "Record".

**GC-PROFILES-18** (Looks, low) Manage Modes shows a full-height scrollbar track hard against the right edge even with one mode; the trash can touches it (`shots\mm0.png`).

## Already known / not gripes
- Test-tool limit: `test.answer_dialog` answers stay queued and were later used by Save As (saved the profile over a script file) - listed in the 2026-12-14 full check, not repeated.
- "vJoy 1", "Driven by: [name]", dark look: settled.
- Condition with no condition rows saves silently and Run accepts it (05 S45 / decision 2a is about a condition with an unfinished row; the empty list case is not covered). Could not prove it is wrong.
- To-do 55 (Undo Delete Mode keeps an old name) not seen; not tried.

## What was not testable (reasons)
- Auto-load S33-S37: the foreground watcher reads the real Windows foreground (`native/crates/app/src/process_watch.rs:95`, `WinForeground`); no test call feeds it. The Options page and entries were checked.
- Screen Saver Mode listener: in test mode "a listener that never listens" (`native/crates/app/src/ssm/tests.rs:94`), so Status says "not listening", idle time counts with `test.step_clock` but no timer can fire and no input resets it: S3, S4a, S6, S16a, S18, S30, S33, S37 (Test now), S42 are NOT TESTABLE. The helper never starts in test mode (S20-S25, S34, S43).
- `--profile` start path (S21): `start.sh` takes no arguments.
- Native file dialogs (S20): answered by `test.answer_dialog`, so the folder and filter cannot be seen.
- Crash in the middle of a save (S13): not reachable.

## Coverage table
04 = page 04 (S numbers); 12 = page 12.

| S | Result | Evidence |
|---|---|---|
| 04 S1 | PASS | round trip: modes, settings, scripts in one file |
| 04 S2 | PASS | Logical Device and OSC not in file; `<devices/>` written; Logical Device edits not exercised (see S2b) |
| 04 S2a | NOT REACHED | no Logical Device edit |
| 04 S2b | NOT REACHED | no Logical Device edit |
| 04 S3 | PASS | Ctrl+N/O/S/Shift+S used; File menu shows Recent submenu once a profile was loaded (not before) |
| 04 S4 | PASS | Unsaved Changes box on New, Load, Recent, Exit; Cancel keeps profile; nothing asked when clean |
| 04 S5 | PASS | Run then New: run stopped (Load not tried while running) |
| 04 S6 | PASS | New: "Untitled", mode Default, unsaved no |
| 04 S7 | PASS | `* ` title while unsaved, file name only after |
| 04 S8 | PASS | v14, v15, no-modes files loaded with unsaved no |
| 04 S9 | NOT REACHED | draft vs unsaved not isolated |
| 04 S10 | PASS | Ctrl+S on Untitled asks for a file (queued answer used) |
| 04 S11 | PASS | Map to Keyboard with no keys: "Unfinished Actions" box, Cancel / Save without them; file written without it (gripe 9 no; see known note on Condition) |
| 04 S12 | NOT REACHED | |
| 04 S13 | PASS | read-only target left byte-for-byte; crash mid-save not testable |
| 04 S14 | NOT REACHED | |
| 04 S15 | PASS | Save As onto read-only file: "Not written", title and Ctrl+S unchanged; History entry not checked |
| 04 S16 | PASS (gripe 6) | "Saved to the profile." modal plus footer path |
| 04 S17 | PASS | History lists "Saved work.xml (the modes)", "Changed the modes" |
| 04 S18 | PASS | Recent top = last loaded, max 5, one per file |
| 04 S19 | PASS (gripe 13) | missing Recent file: message, profile kept; Keep keeps it, Forget It removes it |
| 04 S20 | NOT TESTABLE | native dialogs |
| 04 S21 | PASS in part | last profile opened at start; `--profile` NOT TESTABLE |
| 04 S22 | PASS | missing and damaged last profile: "Last Profile Didn't Open", Keep / Forget It |
| 04 S23 | PASS (gripe 5) | empty, garbage, truncated, v13/17/99, bad version, bad delay, missing child, no hang; profile reopened each time |
| 04 S24 | PASS | failed files not in Recent |
| 04 S25 | PASS | 14, 15, 16 open; 13, 17, 99 refused with message |
| 04 S26 | PASS | missing child action refuses at once |
| 04 S27 | PASS (gripe 16) | loop and unknown parent become top-level (log only) |
| 04 S28 | NOT REACHED | |
| 04 S29 | PASS | broken.py: "Can't load: Syntax error, line 2"; missing file "File not found"; settings kept and written back (S88) |
| 04 S30 | NOT TESTABLE | Python import path |
| 04 S31 | NOT TESTABLE | order in memory |
| 04 S32 | NOT REACHED | |
| 04 S32a | PASS in part | unknown-action notice titled "Open Profile" seen (gripe 15); "can't be sent" notice not reached |
| 04 S33-S37 | NOT TESTABLE | see above |
| 04 S38 | NOT REACHED | Load Profile action |
| 04 S39 | PASS | last mode: delete disabled (gripe 4) |
| 04 S40 | PASS | blank, spaces, "default" refused; "BRAVO" for own name accepted; no reason shown (gripe 9) |
| 04 S41 | FAIL | list and toolbar pass; Inherits-from and Startup Mode dropdowns do not (gripe 2) |
| 04 S42 | PASS | BRAVO's list excludes BRAVO and its child Chuck; "(none)" present |
| 04 S43 | NOT REACHED | |
| 04 S44 | PASS in part | rename moved the child's parent; other places not checked |
| 04 S45 | PASS in part | "It has no bindings. Modes under it move up one level."; count with bindings not seen |
| 04 S46 | PASS | child moved up, toolbar list updated |
| 04 S46a | PASS (gripe 9) | Undo brings the mode back; Redo never enabled |
| 04 S47, S48 | NOT REACHED | |
| 04 S49 | PASS (gripe 3) | Manage Modes, Startup Mode, delay, vJoy, Add Script locked or do nothing during Run; mode box still works |
| 04 S50 | NOT REACHED | |
| 04 S51 | PASS | one Mode box on the bar |
| 04 S52 | PASS | Startup Mode Chuck on load; Last Active returned the last run's mode |
| 04 S53 | PASS | Run started in the toolbar mode |
| 04 S54 | PASS | toolbar pick while running changes `state.mode` |
| 04 S55 | PASS | last mode saved on Stop, found after reload (configuration.json) |
| 04 S56 | PASS in part | Switch worked (button chain Default > Parent > Child 1); Previous, Unwind, Cycle, Temporary not pressed |
| 04 S57 | NOT REACHED | |
| 04 S58 | PASS | script switch to missing mode: "Mode 'Second' is not in the profile: the mode was not changed." (log once not proven) |
| 04 S59-S61 | NOT REACHED | |
| 04 S62 | PASS | all four stored and kept after restart |
| 04 S63 | PASS | Last Active plus every mode |
| 04 S64 | PASS | tick follows Options; untick keeps own value |
| 04 S65 | PASS | 0.05 stayed 0.05 and unticked |
| 04 S66 | PASS (gripe 14) | Input switch removes the device's card |
| 04 S67 | PASS | values applied on Run once the output axes were claimed (axis 2 = 0.5, axis 5 = -0.75); Z typed 5 became 1.00; unclaimed axis logs "Output blocked: ... not claimed" every Run |
| 04 S68-S76 | NOT REACHED | actions area |
| 04 S77-S83 | NOT REACHED | Swap Devices is gone (no command in `commands`); replaced by Device Library (D-10-SWAP) |
| 04 S84 | PASS (gripe 7) | Instance N, same file twice |
| 04 S85 | PASS (gripe 7) | rename, configure, remove with question |
| 04 S86 | PASS | saved as `follow_and_tick.py` (relative) |
| 04 S87 | PASS in part | script with unset required input did not run; retry not shown |
| 04 S88 | PASS | missing script's settings unchanged after Save |
| 04 S89 | PASS | script vJoy output only after claims; before claim "Output blocked" |
| 04 S90, S91 | NOT REACHED | periodic callback ran every 0.5 s with `step_clock` |
| 04 S92, S93 | NOT REACHED | History pane read only |
| 04 S94 | PASS | copy written after a clock step; after a kill the box "Unsaved Edits Found" (Not now / Discard / Restore); Restore brought the edit back |
| 04 S95 | NOT REACHED | |
| 04 S96 | PASS | three pages, strip with profile name, pages follow the loaded profile; Search options not tried |
| 04 S97 | PASS | `vjoyInitialValue:1:X Axis` names exist |
| 04 S98 | PASS | 0.00 and 0.050 s |
| 04 S99 | PASS | script `switch_mode("Second")` changed the mode while running |
| 12 S1 | PASS | `tools.screenSaverMode` opens the window; Tools menu order not looked at |
| 12 S2 | PASS | switch off at first, remembered after restart |
| 12 S3 | NOT TESTABLE | listener never listens in test mode |
| 12 S4 | PASS | two rows; "Power off comes at or before the screen saver..." shows |
| 12 S4a | NOT TESTABLE | |
| 12 S5 | PASS | Windows times (5 min, 10 min) follow `test.set_windows`; typed time replaces them |
| 12 S6 | NOT TESTABLE | |
| 12 S7 | PASS | `fullscreen_busy` gives Hold "On hold: a full-screen program is in front (StarCitizen.exe)..." (clipped, gripe 10) |
| 12 S7b | PASS in part | movement clamped to 50, hold to 1; controller hold row not reached |
| 12 S8 | PASS | "No screen saver is chosen in Windows." on that row only |
| 12 S9 | PASS | nine rows in the stated order |
| 12 S10 | NOT REACHED | |
| 12 S11 | NOT TESTABLE | |
| 12 S12 | PASS | Devices tab: Refresh Devices with fake rows, list, Automatic / Manual; description differs from the old S12 wording (moved by S27) |
| 12 S13, S14, S17 | NOT REACHED | admin refresh buttons not pressed |
| 12 S15 | PASS | `display_required` gives Hold "display_request" |
| 12 S16, S16a | NOT REACHED / NOT TESTABLE | trace tick not tried |
| 12 S18 | NOT TESTABLE | |
| 12 S19 | PASS | hold names the program |
| 12 S20-S25 | NOT TESTABLE | helper never starts in test mode |
| 12 S26 | PASS | "Devices can't be disabled: the helper isn't running. ..." with Try again |
| 12 S27 | PASS | remembered list survives restart |
| 12 S28 | PASS | Settings / Devices / Wake PC tabs; ticks and unplugged device kept |
| 12 S29 | PASS | all start unticked |
| 12 S30 | NOT TESTABLE | needs real key presses |
| 12 S31 | PASS in part | state `hold: no_wake_device`; the "Waiting: tick..." line is hidden behind the listener message |
| 12 S32, S33, S34 | NOT REACHED / NOT TESTABLE | |
| 12 S35 | PASS in part | virtual device locked "(virtual: never switched off)" |
| 12 S36 | PASS in part | wait box 10 s; limits not checked |
| 12 S37 | NOT TESTABLE | |
| 12 S38, S39 | PASS in part | rows exist ("none yet", "all back on") |
| 12 S40 | NOT REACHED | tray menu empty until shown |
| 12 S42, S43 | NOT TESTABLE | |

## What works especially well
- Every damaged file left the open profile untouched, and the missing / damaged last-profile boxes offer Keep or Forget It clearly.
- Recovery after a kill (Restore / Discard / Not now) brought the unsaved edit back.
- Save-then-restart round trip is exact, scripts are saved relative, and a refused save leaves the old file byte for byte.
- Esc closes a popup first, then the window; Unsaved Changes gives Cancel / Discard / Save everywhere.
- Unfinished Actions box names the action and why.
