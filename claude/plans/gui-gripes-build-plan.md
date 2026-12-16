# Build plan: the 110 approved changes of the 2.0.2 gripe list

Written 2026-12-15 (user: "Write the build plan"). **Batch 1 approved to build 2026-12-15 ("Build batch 1"), its spec texts with it; batches 2 to 4 approved the same evening ("do all of the batches first"), their spec texts with them, except 26 (a picture first). No install between them; they stay on their own branch until the user has seen the pictures.** **Batch 1 built and committed 2026-12-15** (2 h 40 min, with Response Times made wider and deeper). **Added for after the freeze of 16 is found (user, 2026-12-15: "we will do option b then"):** D1 also for two inputs on one Logical Device button that leads to Map to vJoy: the Logical Device button waits for both (06 S193). **In the same version (user, 2026-12-15: "Fix with the freeze"):** DILL-LOG-START-FOLDER (map page 02, section 10): the program always starts in a folder it may write to, and the error box gives Windows' own reason. Models approved 2026-12-15 ("Approve the models"). The list, with the user's words for every
number, is `claude/audits/2026-12-15-gui-evaluation/README.md`; where this plan is shorter, the list wins. Approved pictures:
`approved-pictures/` beside it.

Not in this plan: closed 3, 4, 75, 90, 106, 119; Help only 69, 116 (done); removed 39, 57, 61; D2 (part of 26); to-do 200 AUTO-HELP
(New features).

## 1. Order

Four batches, the serious ones first. Agents in one batch never share a file. Each batch is finished, built and tested before the next.

| Batch | What it is | Changes |
|---|---|---|
| 1 | Lost work, wrong output, what a Run does, OSC; the Response Times trace | 30 |
| 2 | Main window, Options, Home, modes, devices and drivers | 26 |
| 3 | Mapping editor, Device Library, History, Search and Health | 26 |
| 4 | Setup windows, action editors, Input Tester, words and looks | 28 |

## 2. Who does what

**Model by how hard the job is, not by the size of the file** (user, 2026-12-15: "we need to make sure that the models chosen for the
work are appropriate to the work"): Opus only for a new rule with no pattern in the program, a shared piece with many users, or an unknown
cause; Sonnet for a known cause, an approved picture or a pattern to follow; Haiku for mechanical edits from a finished list. Every agent is
started with its model named. A Sonnet agent whose cause turns out to be another than written here stops and reports; a fresh Opus agent
finds the cause, then Sonnet goes on. One fresh agent per job; past about 250k tokens it writes its handover and stops.
File names are the owners found 2026-12-15; each agent traces its change end to end first and reports a file it needs from another owner.

### Batch 1

| Agent | Numbers | Files | Model | Why on its own |
|---|---|---|---|---|
| 1A Run, loading and scripts | 1, 6, 22, 23, 24 | `ui/main_window/backend.rs`, `ui/backends/main_backend.rs`, `app/main_run.rs`, `app/main_window.rs`, `app/scripts.rs`, `actions/load_profile.rs` | Sonnet | one path: load, start, stop |
| 1B vJoy rules | 114, D1 | `core/wiring.rs`, `core/modules.rs`, `drivers/vjoy_output.rs` | Opus: new rules in wiring that every action uses | first of two on these files |
| 1H Wiring and folders | 5, 10, 25 | `core/modules.rs`, `core/module_folders.rs`, `core/wiring.rs`, `actions/merge_axis.rs`, `actions/dual_axis_deadzone.rs`, `app/runtime/devices.rs` | Sonnet: the causes are known | after 1B, same files |
| 1C Actions and their editors | 7, 27, 28, 29, 53, 117, 118, D3 | `actions/math.rs`, `smart_toggle.rs`, `validity.rs`, `ui/action_editors/*`, `ui/action_editor_models*`, `LabelValueComboBox.qml`, `ResponseCurveAction.qml` | Sonnet | one family of files |
| 1D Undo and kept files | 8, 12, 112 | `core/profile_model/mod.rs`, `ui/binding_pages/control_layout.rs`, `core/module_pictures.rs`, `ui/device_map/edit.rs`, `core/library.rs` | Sonnet | storage only |
| 1E Import and file choosers | 2, 11, 13, 14 | `core/device_pack*`, `DialogDevicePack.qml`, `DialogConfigureModule.qml`, `ConfigGroup.qml`, `OptionProfileAutoLoading.qml` | Sonnet | no run-time code |
| 1F OSC | 9, 45, 46, 82 | `core/osc_*`, `os_win/osc_manager.rs`, `app/osc_host.rs`, `ui/binding_pages/osc_layout.rs`, `OscPage.qml`, `OscAddDialog.qml` | Sonnet | OSC only |
| 1G Response Times | 16 (first half) | `core/trace.rs`, `ui/trace_window.rs`, `LiveLogTrace.qml`, one new file for the steps | Sonnet: design approved, the Timing and Window rows are the pattern | trace only |
| 1T End-to-end tests | all of batch 1 | tests only | Sonnet | drives the real path while the others write |
| 1S Spec, map, Help | all of batch 1 | `claude/`, `qml/help/` | Sonnet | texts only |
| 1R Re-trace of 1B | all of 1B | reads only | Opus: a wrong vJoy rule means wrong output | after 1B |
| 1Q Re-trace of the rest | all of the others | reads only | Sonnet: a clear brief per change | after the code |

- 53 has five parts: the Maximum Deflection tie and the Merge Axis "+" log lines go to 1C; mouse output in the trace to 1G; the failed
  Delete File and pad-count History lines to 1D.
- Contract and rules for the agents: `gui-gripes-batch1-contract.md`.

**Number 16 has two halves.** Batch 1 adds the Response Times row. The user opens the throttle's map once in that build, the trace names
the slow step, and the fix is made in batch 2 (agent 2X). The cause is unknown today, so the fix has no honest time yet.

### Batch 2

| Agent | Numbers | Files | Model | Why on its own |
|---|---|---|---|---|
| 2A Main window | 15, 17, 44, 51, 70, 87, 88, 108, 109 | `Main.qml`, `DismissibleDialog.qml`, `ui/window_placement*`, `ui/debug_mode_model.rs`, `app/shell/program.rs` | Sonnet | `Main.qml` has one owner |
| 2B Options and Home | 18, 48, 49, 52, 68, 78, 89, 113 | `StatusPage.qml`, `StatusCard.qml`, `OptionProfileAutoLoading.qml`, `app/options_host.rs`, `ui/options_window*`, `core/settings_registry/table.rs` | Sonnet | Home and Options follow each other |
| 2C Manage Modes | 50, 86 | `core/profile_model/modes.rs`, `ui/profile_qml/modes.rs`, `DialogManageModes.qml` | Opus: new undo steps that must agree with the binding steps (04 S44, number 112) | modes only |
| 2D Devices and drivers | 19, 20, 21, 47, 58, 59, 66 | `DialogHardwareHide.qml`, `DialogDeviceInformation.qml`, `helper/drivers.rs`, `ui/input_viewer_model.rs`, `InputViewerCard.qml`, `ui/xbox_device_model.rs` | Sonnet | device windows only |
| 2X Slow map | 16 (second half) | named by the trace | chosen then: Sonnet when the trace shows a plain cause, Opus when not | depends on the user's measurement |
| 2T tests, 2S spec, map, Help, 2Q re-trace | all of batch 2 | tests; `claude/`, `qml/help/`; reads only | Sonnet | as in batch 1 |

15 also needs one line each in HidHide, Device Information and Device Library: 2D writes the first two, 2A the last.

### Batch 3

| Agent | Numbers | Files | Model | Why on its own |
|---|---|---|---|---|
| 3A Mapping editor | 30, 31, 33, 65, 71, 73, 74 | `DialogDeviceMappingEditor.qml`, `RigPointerArea.qml`, `RigPropsPanel.qml`, `ui/device_map/*` | Sonnet: approved pictures and clear rules; Opus only if the cause of 33 is not plain | one file, so one agent |
| 3B Pictures and printing | 32, 34, 72 | `core/module_pictures*`, `PrintExportWindow.qml` | Sonnet | its own files; 3A adds its one-line calls |
| 3C Device Library and History | 36, 37, 38, 40, 54, 55, 56, 67, 111 | `WindowDeviceLibrary.qml`, `DialogLibrary*.qml`, `DialogHistory.qml`, `core/library_copy.rs`, `app/library_wiring.rs` | Sonnet | library windows only |
| 3D Search boxes | 42, 105, 115 | `SearchBox.qml`, `DialogSearch.qml`, `ui/search_*` | Opus: one shared piece used in 12 places, new tag rules | the shared box has one owner |
| 3E Health and the rest of Search | 41, 43, 60, 96 | `DialogHealth.qml`, `DialogLiveLog.qml`, `LiveLogTrace.qml`, `core/search_index.rs` | Sonnet: plain faults | other files than 3D |
| 3T tests, 3S spec, map, Help, 3Q re-trace | all of batch 3 | tests; `claude/`, `qml/help/`; reads only | Sonnet | as in batch 1 |

74 covers two windows: 3A does the mapping editor, 3C the Device Library. The Xbox card's count line in 111 is in `StatusCard.qml`: 3C
does it, since batch 2 is finished by then.

### Batch 4

First wave, at the same time:

| Agent | Numbers | Files | Model | Why on its own |
|---|---|---|---|---|
| 4A Module Setup | 35, 64, 80, 81 | `DialogConfigureModule.qml`, `OscServerTab.qml`, `OscOutputTab.qml`, `ui/module_window.rs` | Sonnet | one window |
| 4B Device Bindings and editors | 26, 62, 83, 84, 85 | `DeviceBindingsPage.qml`, `ActionPane.qml`, `InputListener.qml`, `MacroAction.qml`, `MergeAxisAction.qml`, `DualAxisDeadzoneAction.qml` | Sonnet | one page and its pane |
| 4C Scripts, Calibration, Screen Saver Mode | 63, 77, 79, 107 | `ScriptManager.qml`, `DialogCalibration.qml`, `WindowScreenSaverMode.qml` | Sonnet | three small windows |
| 4D Input Tester | 91, 98, 110 | `qml/tester/*`, `input_tester/*` | Sonnet | a separate program |
| 4E Messages and words | 92, 93, 94, 99, 100, 101 | `core/stores.rs`, `core/device_pack/xml_error.rs`, `core/history.rs`, `app/history_host.rs`, `OscFeedbackSection.qml` | Sonnet | texts in the program code |

Second wave, after the first is merged, because these touch nearly every window:

| Agent | Numbers | Files | Model | Why on its own |
|---|---|---|---|---|
| 4F Image names and arrows | 95 | every window, glossary | Haiku: mechanical; the lead first writes the list of every text, old and new | touches nearly every window |
| 4G Whole-program looks | 76, 97, 102, 103, 104 | shared pieces in `qml/` and `theme/`; What's New | Sonnet | after 4F, or the two would share files: one line each way |
| 4T tests, 4S spec, map, Help, 4Q re-trace | all of batch 4 | tests; `claude/`, `qml/help/`; reads only | Sonnet | as in batch 1 |

4F and 4G run one after the other.

## 3. Steps of every batch

1. The spec texts of section 5 for this batch are approved by the user, then written with the code.
2. Agents write code and tests on their own branch in a worktree on E:. They run no cargo. Every fix has a test that fails on the old code.
3. One batch builder (Sonnet) merges the branches, builds once in `E:\RustBuild\j3`, runs format, lint and the test suites once, and proves the new
   tests against the old code. At most 4 heavy builds at once.
4. Off-screen pictures of every changed window, checked against the approved pictures and shown to the user.
5. The lead tests the changes on a test copy (`E:\GuiCheck`), never on the user's running program.
6. One commit per batch. No push. No install: the user installs.
7. After batch 4: full map check, release notes, then one push and one CI run, when the user says so.

Worktrees are removed once merged. The 337 MB copy of the user's data in `E:\GuiCheck` is deleted only when the user agrees.

## 4. Effort

From `claude/timings.md`. No batch of this size is in the table, so the spread is wide.

| Step, per batch | Time | From |
|---|---|---|
| Agents, in parallel | 10-25 min | agent fix 3-8 min each; several fixes per agent, rough guess for the upper end |
| Lead checks and map | ~5 min | rules of thumb, end to end |
| Batch build with tests, 1 to 3 rounds | 12-77 min | SENS-BUILD2 12 min; FC-BUILD 32 + 25 + 20 min |
| Live test on a copy | ~20 min | lead live test 2026-12-14 |
| **One batch** | **about 45 min to 2 h 10 min** | sum |

Four batches: about 3 to 8.5 hours of work, plus one CI run (~25 min) and the user's own time for pictures and answers. The fix for 16 is not in it.

## 5. Spec texts to approve

Only these change. A number not listed here follows the spec as it is, or the spec is silent about a mere look or word.
"Now" is shortened; the full text is on the page.

### Batch 1

| Spec | No. | Now | New |
|---|---|---|---|
| 04 S38 | 1, 24 | Load Profile waits over unsaved changes, skips a missing file. | Adds: the new file is read before anything stops. If it can't be read, the current profile goes on running and the error shows, as for a missing file. |
| D-04-LOAD-VIA-WINDOW | 1 | "asks first" | Replaced by S38: nothing is loaded and the "Load Profile Waited" notice shows. |
| 04 S23 | 25 | A missing child action is a load failure. | "missing child action" leaves the list; 05 S67 holds. Adds: a message counts and names the actions left out; the file changes only at Save. |
| 06 S10 | 22 | A script that fails to load is skipped and the rest runs. | A profile with a script that can't load doesn't run. An error box names the script and the reason. The script is tried once more at Run first. A script whose required settings aren't filled in is left out, and the rest runs. |
| 06 S12 | 22 | Message only for a missing module. | The same box for a missing file, a missing module or an error in the script: "Could not run the profile. Script 'trim.py' couldn't load: <reason>." |
| 06 S42 | 23 | Reload, Ignore or Disable on a device change. | Adds: with Disable (Stop), a notice names the device: "Profile stopped: <device> was unplugged." (or "was plugged in."). |
| 05 S105 | 5 | Merge and Deadzone axes of an unplugged stick read centred. | Adds: from the moment it is unplugged; the output is worked out again then. |
| 06 new | D1 | Silent. | A vJoy button held by Map to vJoy from more than one input stays pressed until every one of them has let go. Macro steps and scripts set it directly: a release from them lets go at once. |
| 06 S38 | D3 | Smart Toggle is let go by the release after a mode change. | Adds: a Smart Toggle that is latched on ignores other modes. It ends with a tap in its own mode, or at Stop. |
| 06 Q10 | 114 | No pause on a vJoy error. | A failing vJoy driver met by a script, or by a Condition that checks a vJoy output, shows an error box and pauses the profile. Map to vJoy and macro steps only log it. A missing or unticked output still reads as neutral (S48 stays). |
| 03 S109 | 10 | A stick whose id changed is found by its name. | Found by its name only when its buttons, axes and hats match in number and the stick the folder belongs to isn't plugged in. Otherwise it gets its own folder. |
| 07 S106, S41 | 8 | Unused pictures are removed on Save. | Removed when the edit ends, so Undo after a Save brings the picture back. |
| 08 new | 14 | Silent. | When a file can't be opened, the window empties, Import is off and the message names the file: "left stick.gmap can't be read. Nothing is open." |
| 08 S77, S81, S84a | 11 | Restore Import is offered "until you import the file again". | Until an import changes something, another file is opened or the window closes. An import that would change nothing opens "Import Ignored": "\"left stick.gmap\" is already on this device. Nothing was changed." |
| 09 S141, S172a | 9 | Live values on saved inputs. | Adds: a new or changed input shows life and works in a Run at once, saved or not. |
| 06 D-06-Q15 | 118 | No hidden Button 1; show the message. | Adds: no step is added to the macro. The same for an OSC step: "Add an OSC input first." |
| 05 S45 | 27 | Icon on a problem. | Adds: it follows every change in the open editor. |
| 01 S146, S148, S149, S177 | 16 | No such row. | The Response Times row as approved in 16: four parts, point RESPONSE, 100 ms, freezes always, the last 200 in memory. |

### Batch 2

| Spec | No. | Now | New |
|---|---|---|---|
| 01 S79 | 17 | Place and size are saved when the window closes. | Saved half a second after the window stops moving or changing size. |
| 01 S131 | 15 | Esc closes Help, About and Check for Updates. | Adds Device Information, HidHide and Device Library. The stick windows still ignore it. |
| 04 S16 | 70 | "Saved to the profile." after every save. | A save that works shows only in the status bar. A save that fails opens its box. |
| 04 new | 87 | Silent. | One message at opening says what was repaired in a damaged profile. |
| 06 S2 | 109 | Running (Paused) in the status bar. | Running, with a yellow Paused tag beside it. |
| 04 S46a | 86 | Undo for a deleted mode. | Undo and Redo for add, rename, Inherits from and delete, one step each. Refused during a Run, as now. |
| 03 S122 | 21 | Every source that maps to vJoy has a card. | Only connected ones. Cards go and come back by themselves, a returning stick in its old place. Keyboard, OSC and the Logical Device count as connected. With none: "No connected device sends to vJoy." |
| 02, 06 new | 20 | Silent. | HidHide, Xbox Setup and Drivers show the same version, the installer's; the file's only when there is none. |
| 01 S40a | 113 | Options › OSC has a line and a button. | Removed, with the page. |

### Batch 3

| Spec | No. | Now | New |
|---|---|---|---|
| 07 S156 | 30 | Where a dropped chip lands. | Adds: where a chip covers its own hotspot, the chip takes the drag and the right-click. |
| 07 S2, 10 S2 | 74 | Opens with no device. | Opens on the device used last in that window; empty when it is gone. From a Home card, that card's device, as now. |
| 07 S133, S135 | 73 | Every command has its key; what can't be used is left out. | Adds: the View menu shows its keys. Edit items that can't be used turn grey and stay. |
| 07 new | 71 | Silent. | Messages show in the status bar at the bottom right, red for a failure, until the next action or device. |
| 01 S134, S141, S159, S168; 10 S5 | 115 | One search box: × and Esc clear it. | The standard of 115: ×, a double-click or Esc clears everything. A "Tag" tick at the start, off at first, remembered per window. With it on, Enter makes a tag, a second Enter opens, and a tag matches exactly. No tags in Layers and Chips. |
| 01 S166 | 96 | A click or Enter opens a result. | A double-click or Enter opens it. |

### Batch 4

| Spec | No. | Now | New |
|---|---|---|---|
| 05 S120 | 26 | A new Merge Axis starts with a new instance. | It joins the first one there is, as upstream. The button reads "Use This Axis". A picture first. |
| 05 new | 84, 85 | Silent. | The pane's title names the mode. A click on the device's name on Device Bindings opens a list of the devices; < and > stay. |
| 03 S52; 07 S40, S133, S135; glossary | 95 | Image, picture and photo. | Device Image, Background Image and Map Image, with the menu words approved in 95. |

## 6. Answered 2026-12-15

1. **D1: "OK" (a).** Only Map to vJoy counts holds. Macro steps and scripts set the button directly, as now, so a macro that only presses and
   another that only releases go on working.
2. **114: "b".** Only a failing vJoy driver shows the error box and pauses the profile (met by a script, or by a Condition that checks a
   vJoy output). An output that doesn't exist, or isn't ticked in Module Setup, goes on reading as neutral: 06 S48 stays. This differs from
   upstream c479d342, where a missing output is the same vJoy error and pauses too.
3. **"OK" (a).** 16, 85, 86 and 115 stay in these batches.
