# SWEEP-QML: qml/, plugins/, action_plugins/, theme/, gfx/ (read-only audit)

Tree: E:\RustBuild\wt\act-stage2 (act/stage2, commit 09b0c4090). Start 04:44, end ~04:50.
Method: scripted word-index over qml/, plugins/, action_plugins/, theme/ plus native/, test/, tools/ (.rs/.py/.json/.h/.cpp/.js/.qml/.md); brace-matched function scan; hand checks of every hit. Limitation: a name counted "1" means it appears once in all those trees (declaration only). Names that also appear elsewhere as unrelated words can hide dead code (false negatives).
Skipped per brief: Main.qml and DialogDeviceMappingEditor.qml / DeviceMap*.qml internals (in flight); they are listed only where noted.

## Counts

| Group | Count | Action |
|---|---|---|
| 1a. QML component files nothing loads | 0 (1 plugin-API-only: FoldingList) | keep |
| 1b. JS files never imported | 0 | - |
| 1c. Images / data files never referenced | 1 file + 1 qrc entry | remove |
| 2a. Dead functions / test-only hooks (no caller anywhere, tests included) | 31 functions (+ 4 in in-flight files) | remove |
| 2b. Dead properties | 12 (+1 keep-alive unsure) | remove |
| 2c. Dead signal | 1 (+ its handler) | remove |
| 2d. Handlers for signals nothing emits | 0 real (every `onX` maps to a Rust signal, a QML signal or a Qt built-in) | - |
| 2e. Context members absent from Rust bridges (`backend.x`, `uiState.x`, `signal.x`, `windowTrace`, `deviceLibrary`, `updater`, `whatsNew`, `tester` ...) | 0 | - |
| 2f. ModelFactory.create type names absent from Rust | 0 (all 18 found in native/) | - |
| 3. Python-era leftovers | ~45 places in 5 kinds | reword / remove |
| 4a. Duplicated helpers (identical body, 2+ files) | ~30 sets | consolidate (see list) |
| 4b. Functions over 150 lines (excluding help data) | 7 | split |

## 1. Files nothing loads

1a. Every qml/**/*.qml component is instantiated (`Name {`), loaded by file name, or named by Rust (options_host.rs "file:///qml:OptionXxx.qml", program.rs DEBUG_FRAME_QML, action_editor_backend.rs qml_file()). Theme files in theme/Gremlin/* are used through qualified names (`Compact.ButtonStateSelector`, `Menus.DropdownPopup`, `Menus.TextEditMenu`) and their qmldir. theme/GremlinStyle/MenuBar.qml and MenuSeparator.qml are style overrides picked up by the GremlinStyle qmldir (keep).
- Unsure/keep: qml/FoldingList.qml:1 is never instantiated by the program or in-tree plugins. It is part of the public plugin API (exported by theme/Gremlin/Shared/qmldir:17 and listed in native/crates/app/tests/plugins_qml_guard.rs:107). Keep unless the user wants it out of the plugin API.
- Unsure/keep: qml/MainFailure.qml, qml/DebugFrame.qml, qml/UnknownAction.qml, qml/tester/InputTester.qml, all Option*.qml are loaded only from Rust by path (checked, all live).
- action_plugins/*Action.qml are all loaded by name from native/crates/ui/src/action_editor_backend.rs:256+ (live).

1b. Every .js under qml/, qml/search, qml/help, action_plugins/response_curve (render_helpers.js) and theme/Gremlin/Menus (commands.js, menu_model.js) is referenced.

1c. Unreferenced assets:
- gfx/icon_joystick_physical.svg:1 and resources.qrc:3 (`alias="physical_joystick"`): REMOVE only if the qrc alias has no user. It does: `qrc:/icons/physical_joystick` is used at action_plugins/condition/ConditionAction.qml:237 and action_plugins/macro/MacroAction.qml:359. So it is live. (claude/plans/rust-port-packaging-check.md:35 says "no user"; that note is stale.) Result: keep the file; the stale note should be reworded.
- Real removal candidate: none in gfx/. gfx/icon.png (shell/program.rs:1272), icon.ico, icon_active.ico, bootstrap-icons.otf, xbox360_two_panel.jpg (qml/Xbox360Face.qml:42), grid.svg / grid_dark.svg (ResponseCurveAction.qml:625, SensitivityGraph.qml:37) are all used. plugins/elite-dangerous/data/*.json are include_str!'d by plugin_elite.
- Stale doc-like files: theme/Gremlin/Compact/AGENT.md (name differs from AGENTS.md elsewhere; says `qml/compact/`) - see group 3.

## 2. Dead code inside files

2a. Functions with zero callers anywhere (qml, plugins, action_plugins, theme, native, test, tools). Most are "for tests" hooks whose Python tests are gone. REMOVE all:
- qml/RigLayersPanel.qml:233 revealedRow, :837 kindButton, :843 clearButton, :845 rowMenuLines, :846 rowMenuRect, :858 flagButton, :862 litKinds, :869 searchFieldText, :870 searchHasFocus, :871 searchSelected, :872 rowLook, :881 clippedParts (the "For tests:" block at :817-:881; also check :801 and :817 siblings that call these)
- qml/VkbRigEditor.qml:820 menuLines, :823 _chipsItem, :824 menuRowRect, :825 menuBox
- qml/RigPropsPanel.qml:300 fieldRect
- qml/RigDrawItem.qml:469 pictureInfo
- qml/OutputModuleView.qml:582 sectionOpen
- qml/XboxDevice.qml:76 padList
- qml/help_links.js:31 allowedOpen
- theme/Gremlin/Menus/commands.js:223 countOwner, :778 countActions (comments say "tests: ...")
- In-flight files (list only): qml/DialogDeviceMappingEditor.qml:2048 cutNow, :3287 selectAllNow.
- Note: 25 other comments say "for tests" (RigLayersPanel.qml:29,232,801,817,836,844,847,879; DialogAutoMappingTool.qml:151; DialogHardwareHide.qml:196; DialogLiveLog.qml:240; DialogManageModes.qml:172; DialogXboxSetup.qml:75; LiveLogTrace.qml:55; DevicePhotoHost.qml:26; ShortcutList.qml:126; ShortcutsWindow.qml:29; RigPropsPanel.qml:284 ...). These hooks have a reader only if a test under test/qml or Rust tests uses them; a script check found no readers for the ones above. Re-check each remaining "for tests" hook against test/qml before removing (unsure for those not in the list above).

2b. Dead properties (declared, never read or bound, tests included):
- qml/DialogXboxSetup.qml:78 chosenCount
- qml/InputViewerCard.qml:28 temporalOn
- qml/MainPageHost.qml:36 `property bool onStatus` (also an odd name)
- qml/OptionEntryCard.qml:21 optionElement
- qml/OscAddDialog.qml:54 currentSettings is read only by its own handler at :515 (`onCurrentSettingsChanged` pushes capture settings). Not dead; it is a bound watcher. Keep (reword the name if desired).
- qml/OscPage.qml:33 monitorPanel
- qml/RigLayersPanel.qml:30 rowMenuOpen (test hook)
- qml/StatusCard.qml:110 refresher (a Timer: check the Timer's own `onTriggered`/`running` before removal; unsure, may be a keep-alive)
- qml/VkbRigEditor.qml:939 stepPauseMs, :940 stepWaiting
- qml/WindowDeviceLibrary.qml:670 _buttonRuns
- qml/XboxDevice.qml:31 padSectionCount
- action_plugins/condition/ConditionAction.qml:21 conditionLabelWidth
- action_plugins/change_mode/ChangeModeAction.qml:26 _modeHierarchyModel: created via ModelFactory but never used. REMOVE the property and its create (it builds a model for nothing), unless ModelFactory.create must run for a side effect (unsure; check ModeHierarchyModel in native).
Count: 12 remove + 2 unsure (StatusCard refresher, ChangeModeAction._modeHierarchyModel).

2c. Dead signal: qml/LibraryMap.qml:29 `signal sizeClicked()` is never emitted; its handler qml/LibraryDetails.qml:396 `onSizeClicked: _pane.wantsLarge = ...` can never run. REMOVE both (and `wantsLarge` if nothing else sets it - check).

2d/2e/2f: no handlers for non-existent signals; no QML use of backend/uiState/signal/etc. members that the Rust bridges lack (checked every `name.member` against all identifiers in native/ in camel and snake case); all ModelFactory type names exist in native.

2g. Dead defensive code (works but pointless now):
- `typeof backend !== "undefined"` style guards for context objects that are always set: 35 occurrences in qml/ (DeviceBindingsPage.qml x5, KeyboardPage.qml x3, PageLoader.qml x3, WindowDrivers.qml x3, DialogDeviceMappingEditor.qml x3, OscPage.qml x2, Main.qml x2, helpers.js x2, and 1 each in DevicePhotoHost, DialogAutoMappingTool, DialogDevicePack, LibraryPageActive, LibraryPageCopy, OscFeedbackSection, OscMonitorPanel, SensitivityWindow, StatusCard, StatusPage, XboxDevice, main_commands.js). The Rust programs always set `backend`, `uiState`, `signal` (tester sets `backend` null). Reason to keep: windows loaded by plugin or tester contexts may lack them (the plugin guard test lists them as "not available to a plugin"). Verdict: unsure, reword/remove per file after checking which context each window gets (Input Tester sets backend to null, app.rs:149).
- qml/Main.qml:1090 `typeof backend.loadRecentProfile === "function"`: the Rust Backend always has it (backend_model.rs:184). REMOVE the guard (Main.qml is in flight; hand to that agent).

## 3. Python-era leftovers

3a. "Made by/through ModelFactory (PYSIDE-1407 ... PySide6 never frees QML-made Python objects)" comments, reasoning that no longer applies to cxx-qt objects. REWORD to a neutral "owned by this item" (or drop; ModelFactory is still the live creator, 32 call sites):
action_plugins/change_mode/ChangeModeAction.qml:25, qml/AxesStateSeries.qml:29-30, qml/DialogDeviceInformation.qml:57, qml/DialogManageModes.qml:143, qml/OptionStatusCards.qml:49, qml/OscPage.qml:46, qml/VJoySelector.qml:70-71, qml/WindowOscMonitor.qml:44. (Unsure whether cxx-qt objects made by ModelFactory also need parenting; the comment's technical claim should be re-verified before rewording.)

3b. Comments naming retired Python modules (REWORD to the Rust owner or drop):
qml/DebugFrame.qml:12 (gremlin/ui/debug_mode.py), qml/DevicePhotoHost.qml:10 (gremlin/ui/device_photo.py), qml/DialogConfigureModule.qml:467 (module_model.py DriverInputModel.roles), qml/DialogHealth.qml:25 (gremlin/health.py), qml/DialogLiveLog.qml:22,24,26 (log_feed.py, input_monitor.py, trace.py), qml/FilePicker.qml:9 (gremlin/ui/folder_memory.py KINDS), qml/Main.qml:1194,1232 (device_photo.py, search_index.py; in flight), qml/OutputModuleView.qml:233 (gremlin/axis_names.py), qml/rig_shapes.js:6 (test/unit/test_rig_shapes.py), plugins/elite-dangerous/ui/CommandList.qml:12 (test/unit/test_section_delegate_guard.py), qml/ScriptManager.qml:58 ("through Python"), action_plugins/axis_sensitivity/SensitivityGraph.qml:5 and qml/SensitivityWindowGraph.qml:11 ("The values come from Python"), theme/Gremlin/Compact/HatDirectionSelectorV2.qml:14 ("A Python HatDirectionModel or a Rust hat list": drop the Python half).

3c. Stale docs in this area describing the Python design (REWRITE or REMOVE):
- action_plugins/AGENTS.md:1-60+ describes Python model.py, `gremlin.plugin_manager`, `gremlin.ui.action_models.register_all()`, `gremlin.config.Configuration`. Rust loads editors by tag via action_editor_backend.rs:256. REWRITE for the Rust owners.
- theme/Gremlin/AGENTS.md:19,25-26,103 (PySide6 binding, Python 3.14, `from PySide6.QtQuickControls2 import QQuickStyle`, "domain logic belongs in Python"). REWRITE.
- theme/Gremlin/Compact/AGENT.md:1 (named AGENT.md, refers to `qml/compact/`). RENAME or REMOVE (unsure whether anything reads it).

3d. Python-flavoured UI words kept on purpose (KEEP): qml/ScriptManager.qml:193,247 ("Script files (*.py)", "Scripts are Python files") and qml/help/options_profile.js:411,415,459 ("Python files", ".py file"), qml/main_commands.js:172 keyword "python": user scripts are still Python (native/crates/scripting). Not a leftover; confirm with the user if script support is Python for good.

3e. Other port-flavoured names:
- qml/rig_leaders.js:57,78,85 and qml/VkbRigEditor.qml:422 `_legacyLeader`: builds a leader for nodes saved in the old single-leader shape. Unreleased program, no old profiles: REMOVE unless a current format still produces it (unsure: check rig_leaders.js:70-90 callers; nodes without `leaders` may still exist in current files).
- Step/spec tags in comments ("01 S140", "09 S178", "step 2 of 3, 03 S90") are spec references, KEEP.

## 4. Duplicates and long functions

4a. Identical-body helpers in several files (consolidate into a shared QML component or helpers.js; each set lists files:line):
- Page group/layout helpers copied across pages: _openLayoutMenu (DeviceBindingsPage.qml:662, LogicalPage.qml:478, OscPage.qml:1026), _sameGroup (DeviceBindingsPage.qml:669, KeyboardPage.qml:383, LogicalPage.qml:485, OscPage.qml:1032), _groupAs 12 lines (DeviceBindingsPage.qml:674, LogicalPage.qml:490, OscPage.qml:1037), _renameRow (DeviceBindingsPage.qml:688, KeyboardPage.qml:428, OscPage.qml:1050), _renameGroup (DeviceBindingsPage.qml:694, LogicalPage.qml:527, OscPage.qml:1056), _askDeleteGroup (DeviceBindingsPage.qml:757, OscPage.qml:418), deleteActionAsked 18 lines (DeviceBindingsPage.qml:769, OscPage.qml:440), _askClearName (DeviceBindingsPage.qml:790, LogicalPage.qml:457), _clearFind (DeviceBindingsPage.qml:636, LogicalPage.qml:430), setMode and onParentClicked (DeviceBindingsPage.qml:130,384 / KeyboardPage.qml:58,98), onFollowInput (KeyboardPage.qml:89, LogicalPage.qml:81, OscPage.qml:477).
- _closeActions: 8 identical copies (DialogAbout.qml:30, DialogDeviceInformation.qml:22, DialogHealth.qml:75, DialogHistory.qml:245, DialogSaveDiagnostics.qml:46, DialogSearch.qml:403, DialogUpdate.qml:43, WindowWhatsNew.qml:80) and 4 more (DialogHelp.qml:217, DialogInputViewer.qml:48, DialogLiveLog.qml:78, WindowPlugins.qml:120).
- _act (6 lines) copied in 12 option/settings files: OptionActionSequenceOrdering.qml:42, OptionDeviceMapLibrary.qml:69, OptionHighlightSpeed.qml:29, OptionLogLevel.qml:29, OptionProfileAutoLoading.qml:103, OptionStatusCards.qml:30, OptionVoiceSettings.qml:39, OptionVoiceSettingsPointer.qml:31, OptionWindowsScale.qml:43, ProfileSettingsGeneral.qml:34, ProfileSettingsVJoy.qml:38, ScriptManager.qml:114.
- _undeclare 7 lines (DeviceMapOptionsWindow.qml:83, PrintExportWindow.qml:246, ShortcutsWindow.qml:73); matches (ProfileSettingsGeneral.qml:70, ProfileSettingsVJoy.qml:103, ScriptConfiguration.qml:52, ScriptManager.qml:51); runAction (OutputModuleView.qml:568, StatusPage.qml:80, XboxDevice.qml:123); _lineFor 9 lines + undo (DialogHealth.qml:82,303 / DialogSearch.qml:411,217); _css (DialogUpdate.qml:87, WindowWhatsNew.qml:51); chosenParts 7 lines (LibraryPageCopy.qml:145, LibraryPageSwap.qml:93); refreshTemplates (DialogDeviceMappingEditor.qml:2051, OptionDeviceMapLibrary.qml:134); focusSearch (RigLayersPanel.qml:244, ShortcutList.qml:122); accept (ConfirmDialog.qml:57, DialogDriverPrompt.qml:53); _pictureShaped (rig_commands.js:323, rig_menu.js:558); help data helpers _how/_see/_good/_link/t repeated across qml/help/*.js (device_bindings_actions.js:13,17,21; plugins.js:13,17,21; logical_device.js:13,17; modes.js:12; osc.js:25; device_library.js:835; device_mapping_editor.js:985); action_plugins/response_curve dragEvent/endDrag/finishDrag (HandleControl.qml:65,70,82 and PointControl.qml:50,27,39).
- Same-name functions in many files (not identical): _declare/_declareActions/_undeclare (17-25 files, window registry pattern), on_ActionsChanged (18), onModelReset (11), accept (13).
Verdict: consolidate the _act, _closeActions, page group helper sets first (they are mechanical); keep help data helpers unless the help files are being regenerated.

4b. Functions over 150 lines (non-help):
- qml/DeviceMapActionList.qml:32 _windowActions 375 lines (in flight family; list only)
- plugins/elite-dangerous/ui/WindowActions.qml:31 declare 310 lines
- plugins/elite-dangerous/ui/Main.qml:281 _handle 233 lines
- qml/rig_commands.js:603 _exec 226 lines
- qml/control_menu.js:152 standardActions 186 lines
- qml/main_commands.js:51 commandList 161 lines
- qml/rig_pointer.js:9 applyPointer 155 lines
- qml/help/*.js `topics()` 193-1372 lines each (qml/help/tools.js:15 is 1372): data tables, KEEP (or move to JSON).

## Top 10 findings
1. Dead "for tests" hooks (about 31 functions), biggest block qml/RigLayersPanel.qml:233-881 and qml/VkbRigEditor.qml:820-825: remove.
2. 12 dead properties (e.g. qml/MainPageHost.qml:36 onStatus, qml/OscPage.qml:33 monitorPanel, qml/VkbRigEditor.qml:939-940).
3. Dead signal qml/LibraryMap.qml:29 sizeClicked with handler qml/LibraryDetails.qml:396.
4. action_plugins/change_mode/ChangeModeAction.qml:26 builds an unused ModeHierarchyModel.
5. Stale Python docs: action_plugins/AGENTS.md, theme/Gremlin/AGENTS.md, theme/Gremlin/Compact/AGENT.md.
6. 9 PYSIDE-1407 ModelFactory comments across 8 files (group 3a).
7. 35 `typeof backend/uiState/signal !== "undefined"` guards plus Main.qml:1090 `typeof backend.loadRecentProfile` (group 2g).
8. qml/rig_leaders.js:57 `_legacyLeader` old-shape fallback (no legacy compat rule).
9. 12 copies of `_act` and 12 copies of `_closeActions`; 4 pages sharing about 10 identical group/rename helpers (group 4a).
10. Seven functions over 150 lines (group 4b), largest plugins/elite-dangerous/ui/WindowActions.qml:31 (310 lines).

No unloaded component or JS file and no Rust/QML property mismatch was found: the port's QML surface is consistent.
