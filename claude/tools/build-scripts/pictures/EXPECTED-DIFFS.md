> **RETIRED 2026-12-24 (PICFIX2).** The user, ~18:35: "the current images of the program will be the standard ...
> lets update the tests to accpet the current images"; question 50 a "agreed" ~18:40. The drawn pictures are no
> longer compared, so the differences listed below are no longer judged: each shot is compared with the user-accepted
> standard (README.md, section "Picture standard"). This file is kept as the record of what the drawings differed in.

# Expected picture differences (SCOUT-PICDIFF, 2026-12-21 08:55 - 09:03)

Read-only trace. Source tree: branch `merge-big` (has all of today's text commits; `act/stage2` HEAD still has the
OLD Save Diagnostics sentence and "Undo the import"). Q numbers: 16 a start-up box, 17 a/18 texts, 19, 20, 22 a.
Basis: pairs.json (62 pairs), MAP.md states, `git diff 79611a75c..merge-big -- qml/` (78 QML files since 06:00).
Unverified: I did not open the approved pictures or shots; "visible" is judged from MAP.md states plus the code.

## 1. Pairs where an approved text change IS expected to be visible

| pair id | window | visible? | old text -> new text | approved by |
|---|---|---|---|---|
| V20 | Save Diagnostics (help.diagnostics) | YES, certain | "Your user name is replaced by <user>, and your user, data and Library folders by <user folder>, <data folder> and <library folder>." -> "...replaced by <user name>, and your user, data and Device Library folders by <user folder>, <data folder> and <Device Library folder>." (the older picture may show the shorter first form: "Your user name in folder paths is replaced by <user>.") | 20 #6 (a), earlier q44/45 |
| G80-module-setup | Input Module Setup (Test Stick card) | Only if the Module menu or the "Undo the import" button is open/shown in the shot | "Undo the import" -> "Undo the Import" (menu item, Title Case, D15). New confirm "Undo the Import?" is a dialog, not in the shot | D15 / glossary DOC-GLOSSARY small fix (lead decided) |
| G64-osc-module-setup | Input Module Setup, OSC card | YES (layout + text): claim boxes hidden for OSC, empty text "Add inputs on the OSC page.", claim action disabled with reason "OSC inputs aren't claimed." | claim boxes shown / generic empty text -> hidden / "Add inputs on the OSC page." | commit f095316ba "UI text and small gaps" (earlier answer, before today's 18-20) |

## 2. Pairs whose window can contain a changed text, but it is NOT visible in the picture's state

| pair id | window | changed text that exists | why not visible |
|---|---|---|---|
| G55-history, G115-history | Tools > History | History reasons ("It couldn't be restored: the saved value 'abc' isn't a whole number / a number / Yes or No / a hat direction"); Clear History plain error words (13 a / 22 a) | history is empty in test mode; reasons only show on a failed restore |
| G102-export-import-device | Device Pack tab | import error "The program can't read this file (...)" and plain reasons (17 a #4, 18 #6/#7, 22 a) | error line shows only after a bad file is imported |
| G54-device-library, G115-library-tag-off, G37-copy-preview, L1..L9 | Device Library | Library import reasons (18 #7), "it isn't there" for a missing device file (b301d81d1), Undo-Import-anyway question (new dialog, WindowDeviceLibrary.askUndoAnyway), Copy Undo question | only on error / on pressing Undo; the generated library has no failure |
| G79-scripts | Options > Scripts | load errors (18 #8-#11: thread refused, negative key number, whole-number/decimal mismatch) | `script_callbacks.xml` should load without errors; if a red error line shows in the shot it is a real finding, not wording |
| G101-osc | main window OSC page | OSC load note (18 #1-#3: "OSC input 2 skipped: ...", "the id 'x1' isn't a whole number", dead zone words), OSC port plain words (ad0faec12) | start-up note appears only if the OSC file has bad inputs; also OSC "Allow control" Help line in LiveLog |
| G85-device-list | Device Bindings | Logical Device note (18 #4: "Logical Device control Axis 3 skipped: there is no such control") | shown only for a bad Logical Device control |
| G65-73-71-mapping-editor | Device Mapping Editor | plain Windows error words (22 a: save/delete/photo file), editor keyboard error text from core | only on a failed write |
| G58-hidhide, G59-device-information, G77-calibration, G86-manage-modes, G105-search | Tools windows | plain Windows words on a write/driver failure (22 a: Drivers, Reset Devices, profile save) | error states only |
| V1, V3, V5, V8-V14, V17-V19, G66-vjoy-viewer | vJoy Viewer / Home cards / Output View | none found | no text changed today in these windows (their QML is unchanged apart from closeWindow/import lines) |
| E01-E09, P3, P4, P6, P6c, PG2-1, P1, P1b, P2 | Plugins window, Elite window | plugin write problems use plain words (22 a); "OSC is followed only for ..." line is in Live Log help only | error states only; Elite/Plugins QML itself unchanged except MainPlugins.qml refactor (see 3) |
| G109-paused, G47-xbox-output, G78-auto-load, G102-live-log | main status bar / Xbox / Options / Live Log | Auto Mapping Run-path text "No profile is open, so Auto Mapping can't run." is in Tools only; Xbox write problems use plain words | not on these screens |

Not in the 62 pairs (so no picture compare covers them, check by hand if wanted): start-up "could not start" box (16 a,
q18 #1 and 20 #1/#2), Input Tester text (20 #5: "The Input Tester isn't available." everywhere), Auto Mapping Run
error (18 #12), Save Diagnostics already above, error box G108, Input Tester G110 (skipped in MAP.md).

## 3. Pairs whose window LAYOUT might have changed today (QML changed since 06:00)

QML was changed in 78 files; the non-comment changes are almost all refactors (imports removed, `Commands.closeWindow`
-> `WindowActions.closeWindow`, Main.qml and the Device Mapping Editor split into parts). Pixel layout is not meant to
change, but these deserve an eye:

| window | pairs | QML changed | what changed / risk |
|---|---|---|---|
| Device Mapping Editor | G65-73-71-mapping-editor | DeviceMap*.qml (about 35 files), DialogDeviceMappingEditor.qml, rig_*.js | 25 window functions moved to parts (DeviceMapExport, Opening, SidePanels, HelpReveal, Messages, WindowCalls), side-panel widths at any UI scale, Width/Height link kept (`linkSize`), band/cursor fixes. HIGHEST layout risk: compare side panels, status bar, message strip |
| Input Module Setup | G80-module-setup, G64-osc-module-setup | DialogConfigureModule.qml | OSC: claim boxes hidden (layout change), Undo-the-Import gate dialog |
| Device Library | G54, G115-library-tag-off, G37, L1-L9 | WindowDeviceLibrary.qml | Undo-anyway confirm, justUndid removed; layout unchanged in code |
| Main window and its pages | G85-device-list, G101-osc, G109-paused, G47-xbox-output, G105-search, V1..V19 (Home cards), E* (via Plugins) | Main.qml, MainDevices/DevicePages/Panes/Plugins/Run/Profile/Search/Windows/GoTo/Help/Quit .qml (new parts), StatusCard.qml | Main.qml split into 12 parts; StatusCard min/max sizes now `Style.dp(...)`: card limits follow UI scale (differs from pictures at 150%/other scale, expected) |
| Device Pack | G102-export-import-device | DialogDevicePack.qml | export file name hint now takes the device guid; no layout change |
| Options / Scripts / Auto-load | G78-auto-load, G79-scripts | DialogOptions.qml, ScriptManager.qml (comments only) | closeWindow only |
| Save Diagnostics | V20 | DialogSaveDiagnostics.qml | text only (longer sentence may wrap one more line) |
| Other windows | G58-hidhide, G77-calibration, G86-manage-modes, G102-live-log (LiveLogTrace.qml, help line added), Tools Drivers/Reset Devices, Auto Mapping | DialogHardwareHide, DialogCalibration, DialogManageModes, LiveLogTrace, WindowDrivers, DialogResetDevices, DialogAutoMappingTool | closeWindow/import lines only; Live Log gains one help sentence ("OSC is followed only for the OSC areas that are ticked.") |
| Not QML-changed | G59-device-information, vJoy viewer files, Elite window files | - | no layout change expected (V* and E* depend on Rust data, not today's QML) |

Differences NOT to mistake for wording changes: the 5 known differences in README.md, and picture scale (150%).


# Tour build 2026-12-23: differences the user already knows of (PICS-PREP)
Sources: claude/plans/2026-12-23-tour-build-followups.md ("For the user at the picture compare"), the picture READMEs.

| Sheet | Expected difference | Why |
|---|---|---|
| T14-diag-tree | built window has a Suggested button; screenshots/profile/errors as ticked by the recipe, trace.log.1 and qt-before unticked in the picture only | picture predates Suggested (T14); the picture's "All" state is not a built default |
| T14-diag-suggested | Window screenshots are ticked in the build, unticked in the picture; count and sizes differ | Suggested now also ticks the screenshots (T19) |
| T14 / T1 sheets | file names, sizes, dates, privacy counts are the test home's, not the user's | different data |
| T14 / T1 sheets | a "Please describe your issue here" box sits below the privacy box and above "Trace for"; no picture shows it | DIAG-UI (T15), followups |
| T1-diag-scanning | spinner/progress position and the text "x of y MB checked" differ; the scan may be finished by the shot | picture is drawn; the build shows real progress |
| T20-log-files-window | build has Show/Empty links, Open Logs Folder, no lock icons on in-use files; tool tip not shown | picture 7 later reworked the window (log settings change) |
| LS-7-log-files-window-after | "Clear N Logs" is grey in the build and the picture; spec 01 S140 says every destructive button is red | LOGS-UI note in followups |
| T8-T10-trace-list-open, LS-5-trace | trace-list bar lane, tool tips (not shown); device names and rows are the test home's (Test Stick, vJoy) | different devices |
| T24-trace-list-unplugged | unplugged row is seeded, so "Unnamed device" and last-seen tool tip (not held) differ; the build may show "not plugged in" chip only | test home has its own device list |
| LS-6-trace-options | "Log file settings: see Options > Logs" is a link that opens Options and pulses the trace size row | TRACE-FIX; picture shows it as a plain link |
| LS-1b / LS-1 / LS-2 | row titles and help lines are placeholders in the pictures; Logs folder path differs (test home) | picture README |
| LS-3-livelog-debug | Diagnostic logs level buttons stay (user decision); only the button becomes Log Files... | picture README |
| (hand) 8-input-tester-logs | the Input Tester's pointer line is plain text, not a link | the tester can't open Options (LOGS-UI) |
| SO-* sheets | no approved picture: the user looks at them. GROW-SCROLL: ellipsis + tool tip on Sensitivity Remove and Library Replace, the Trace list's bar lane (not in any recipe) | followups |
| all old sheets | the 5 known differences in README.md, UI scale 150% in old pictures, and the Save Diagnostics V20 text (Device Library wording) | unchanged |


# Trial 9 (PICFIX, 2026-12-24): Binding Flow differences the user already decided
Sources: claude/plans/2026-12-24-questions-1525-world-core.md (act-stage2): questions 6-9 (the no-bands plan, "approved
as recommended", with 2a and 3a), 13 (the two no-bands pictures "approved"), 20-22 (grid, guides), 24-32 (Show Only a
Mode), 38-43 (words); E:/RustBuild/tmp/check-stage1/PICTURE-COMPARE-T9.md. Shown per pair in <out>/sheets/VERDICT.md
by piccmp_verdict.py (pair-name prefixes 03-, 05-, 07- and the "note" of each pairs-t9.json entry).

## Expected differences (pictures drawn before the no-bands decision)

| Sheets | Expected difference | Why |
|---|---|---|
| 03-* (P03, P03a), 05-* (P05a..P05h, P05b2), 07-* (P07a, P07b, P07c), 09-S2-09, 10-S2-10 | The picture's **mode band strip** ("Mode Default", "Mode Combat · inherits from Default" title rows and the shaded lanes) is gone: one blank chart on the grid, items from the top left, new rows below the lowest item | No bands (question 6/7 answer b, approved ~15:48 by the file's clock; 2a and 3a restated without bands) |
| same | **Lane titles** are gone; instead a small **mode tag** (just the mode's name, e.g. "Default", "Combat") sits on each control box when the profile has 2+ modes | questions 9 a, 38 a |
| same | **Lane scroll** (a lane scrolling on its own, its own height) is gone; the whole chart scrolls and zooms as one | no bands |
| same | The **Mapping Editor's grid and rulers** are drawn behind the chart (View > Grid > Show Grid, on by default, size 8) | questions 7 b, 21 a |
| same | The inherited chip's second line reads "they run Default's paths" (was "...paths above") | question 43 a |
| 07-* | The overview's lanes/bands strip in the minimap is gone | no bands |

## Expected additions (new rows the pictures do not have)

| Sheets | Addition | Why |
|---|---|---|
| P03-menu-View (stage1 menu shot), SO-T9-3-view-menu, SO-T9-3b-view-grid-submenu | View gains **Grid >** (Show Grid, Size >), **Snap to Grid**, **Snap to Entities**, **Show Guides**, **Clear Guides**, **Show Only a Mode >** (first row "All Modes") | questions 7 b, 20-22 a, 24-25 a, 32 a |
| P03-menu-Insert, SO-T9-4-insert-menu | Insert gains **Frame** | question 13 a |
| all editor sheets | Rulers along the top and left edge | the Mapping Editor's grid (question 7 b) |
| SO-T9-2b | Show Only a Mode: other modes **dimmed** (faint, not clickable), frames stay normal; status bar "Showing: ... · Combat only, other modes dimmed" | questions 24 a, 28 a, 39 a |

## Not compared
- Pictures **06** (preview) and **08** (hints): Stage 3, not in trial 9. No recipe, no sheet.
- **Central box** (Make a Central Box): no approved picture; behaviour only (test/behaviour/test_flow_central_gates.py).
- Picture 09's "vJoy 4 isn't on this PC" row: the recipe inserts built-in Mode shift (missing mode Shift only); the
  output row is not reproduced.

## Differences of the new mock-1 / mock-2 sheets (approved 2026-12-24, question 13)
| Sheet | Expected difference | Why |
|---|---|---|
| N1-T9-1, N2-T9-2 | The mock's yellow text box ("PICTURE 1/2 (mock-up): ...") is not part of the window | the user's approval words |
| N1-T9-1, N2-T9-2 | vJoy 1 instead of the mock's vJoy 2 on the first Map to vJoy; the long path's Map to vJoy is vJoy 1 Button 30 with NO warning mark (the mock's vJoy 9 warning box is not reproduced: the API refuses "vJoy 9 is not set up as an output."); Change Mode reads "Switch to Default" | test home has vJoy 1 only (smoke 2026-12-24 18:21) |
| N1-T9-1, N2-T9-2 | The Claim gate reads "claimed: VKBsim Gladiator EVO R" (mock: "not claimed"); Setup's filter is All (mock: Bound) | without Module Setup claims the editor answers "No control button 1 on ..." (debug run 18:16) |
| N1-T9-1, N2-T9-2 | Shot at 2000 x 1200; the mock is 2539 x 1005 (panels at fixed widths) | the user's size |
| N2-T9-2 | Frame drawn round every box with a 24-point margin; its label tab may cover the "Default" tag (the mock shows only the label) | recipe; scope, not pixels |
