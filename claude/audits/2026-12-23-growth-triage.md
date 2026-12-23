# growth-triage (job 23: sort the 104 growth places)

- Job: growth-triage. Source: mem/tools 4bc44282c (/var/tmp/aibox-scratch/master/native-check/trees/4bc44282c/). Job text names 4bc44282c.
- Read-only review on the box, not built or run (no Qt 6 here). I ran the guard's own functions (`_blocks`, `_block_problems`, `_own_lines`, `_BAR_HIDERS`) copied under /var/tmp/aibox-scratch/master/growth-triage-work/ with `/opt/uv-python/cpython-3.13-linux-x86_64-gnu/bin/python3.13 -I`. They find 104 controls in 67 files, exactly the ratchet's sum; the 6 own policies and the per-file counts of `_KNOWN_UNFIXED` match too.
- Every file:line below is the line of the control's own opening (`Label {`, `ComboBox {` ...), checked by script against the source. The guard prints a different line for 29 of the 104 controls (its regex `^(\s*)` swallows the blank lines before the control, so its number is too small): use these numbers, not the guard's.
- Fix kinds: (a) cut with ... and a tool tip, (b) wrap, (c) a maximum width (the guard accepts only that for a button or drop-down; add the cut and tip too), (d) a false hit.
- "Origin" = what the text is: user (user-made names or lists), program (fixed program text), number, glyph. Growth by translation is not counted: the program text is English literals.

## BLOCKERS

None. Read only; nothing here breaks the checkpoint build.

## Summary table

| Fix kind | Count | What it is |
|---|---|---|
| (a) cut with ... and a tool tip | 15 | Labels and check boxes holding user names (device, mode, file, search words, axis labels, OSC address) |
| (b) wrap | 2 | two headings with a name (DialogConfigureModule:638, ScriptManager:346) |
| (c) maximum width (+ cut, tip) | 12 | drop-downs holding user names or lists (12), each fillWidth or preferredWidth only |
| (d) false hit | 75 | fixed text the guard cannot tell from a name (details in the last section) |
| total | 104 | real places: 29; false hits: 75 |

By window (files sorted by count; REAL = a, b or c). Windows BINDING-FLOW touches are marked; none of the 104 is in a file the design removes.

| Window (file) | Places | Real | BINDING-FLOW |
|---|---|---|---|
| qml/WindowScreenSaverMode.qml | 6 | 0 | - |
| action_plugins/dual_axis_deadzone/DualAxisDeadzoneAction.qml | 3 | 2 | - |
| qml/DiagnosticsPrivacyBox.qml | 3 | 1 | - |
| qml/DialogHelp.qml | 3 | 0 | - |
| qml/LibraryPageOutput.qml | 3 | 0 | - |
| qml/OutputModuleView.qml | 3 | 0 | - |
| qml/WindowDrivers.qml | 3 | 0 | - |
| qml/DiagnosticsFileTree.qml | 2 | 1 | - |
| qml/DialogConfigureModule.qml | 2 | 1 | - |
| qml/DialogManageModes.qml | 2 | 2 | - |
| qml/DialogOptions.qml | 2 | 0 | - |
| qml/DialogResetDevices.qml | 2 | 1 | - |
| qml/InputViewerCard.qml | 2 | 2 | - |
| qml/LibraryBindings.qml | 2 | 1 | - |
| qml/LibraryListPane.qml | 2 | 0 | - |
| qml/LibraryPageImport.qml | 2 | 1 | - |
| qml/LibraryPageSave.qml | 2 | 1 | - |
| qml/ListAppearancePanel.qml | 2 | 0 | - |
| qml/LogicalPage.qml | 2 | 1 | likely changed |
| qml/OptionActionSequenceOrdering.qml | 2 | 0 | - |
| qml/OptionVoiceSettings.qml | 2 | 2 | - |
| qml/OscAddDialog.qml | 2 | 0 | - |
| qml/OscFeedbackSection.qml | 2 | 1 | - |
| qml/RigLayersPanel.qml | 2 | 0 | - |
| qml/RigPropsPanel.qml | 2 | 0 | - |
| qml/ScriptConfiguration.qml | 2 | 2 | - |
| qml/SensitivityStickReadouts.qml | 2 | 0 | - |
| action_plugins/condition/ConditionAction.qml | 1 | 0 | - |
| action_plugins/macro/MacroAction.qml | 1 | 0 | - |
| action_plugins/merge_axis/MergeAxisAction.qml | 1 | 0 | - |
| action_plugins/send_osc/SendOscAction.qml | 1 | 0 | - |
| qml/ConfigGroup.qml | 1 | 0 | - |
| qml/ConfigSection.qml | 1 | 0 | - |
| qml/ControlTree.qml | 1 | 1 | maybe |
| qml/DeviceBindingsPage.qml | 1 | 0 | likely changed |
| qml/DevicePackImportPage.qml | 1 | 1 | - |
| qml/DevicePackWarnDialog.qml | 1 | 0 | - |
| qml/DialogAbout.qml | 1 | 0 | - |
| qml/DialogSearch.qml | 1 | 1 | - |
| qml/ErrorDialog.qml | 1 | 0 | - |
| qml/LabelValueComboBox.qml | 1 | 1 | - |
| qml/LibraryBefore.qml | 1 | 0 | reused |
| qml/LibraryCompare.qml | 1 | 1 | - |
| qml/LibraryPageActive.qml | 1 | 0 | - |
| qml/LibraryPageCopy.qml | 1 | 1 | - |
| qml/LibraryPageSwap.qml | 1 | 1 | - |
| qml/LibraryPageTidy.qml | 1 | 1 | - |
| qml/OptionDeviceMapLibrary.qml | 1 | 0 | - |
| qml/OptionHighlightSpeed.qml | 1 | 0 | - |
| qml/OptionLogLevel.qml | 1 | 0 | - |
| qml/OscImportDialog.qml | 1 | 0 | - |
| qml/OscOutputTab.qml | 1 | 0 | - |
| qml/OscSetupTabs.qml | 1 | 0 | - |
| qml/PrintExportWindow.qml | 1 | 0 | - |
| qml/ScriptManager.qml | 1 | 1 | - |
| qml/SearchBox.qml | 1 | 1 | - |
| qml/SensitivityCurveTools.qml | 1 | 0 | - |
| qml/SensitivitySliderRow.qml | 1 | 0 | - |
| qml/SensitivityWindowGraph.qml | 1 | 0 | - |
| qml/SidePanel.qml | 1 | 0 | - |
| qml/StatusDoneDialog.qml | 1 | 0 | - |
| qml/StatusPane.qml | 1 | 0 | - |
| qml/WhatsNewBanner.qml | 1 | 0 | - |
| qml/WindowWhatsNew.qml | 1 | 0 | - |
| qml/XboxPadCard.qml | 1 | 0 | - |
| qml/search/SearchResultRow.qml | 1 | 0 | - |
| qml/search/SearchSidebar.qml | 1 | 0 | - |

Per-fix totals by origin: user 29, program 60, number 9, glyph 5, already cut 1.

## BINDING-FLOW: what the design replaces
Read: claude/plans/2026-12-23-binding-flow.md (status: designed, not built, Stage 1-3 in section 10).
- Removed: the tree editor, "ActionPane (443 lines), ActionNode, RootActionNode, ActionDragDropArea, InputItemBinding, InputItemBindingConfigurationHeader, about 1,470 QML lines" (section 3 'Pages and windows', line 72-74; R15 "the tree editor is removed", line 130-132; section 6 row 'Binding pages'). None of these files holds a guard hit (checked: not in the 67 files).
- Kept: "the 31 per-action settings forms stay" (R15). So the 7 action_plugins hits (ConditionAction, DualAxisDeadzoneAction x3, MacroAction, MergeAxisAction, SendOscAction) are NOT replaced; fix them normally.
- Edited: the four binding pages (DeviceBindingsPage, KeyboardPage, LogicalPage, OscPage) get "small pictures on the rows" (R15) and "Edit in Flow Editor" in the row menu (R16): 3 hits sit in DeviceBindingsPage (:434) and LogicalPage (:672, :701).
- Reused: LibraryBefore as the "Before you insert" box (R19, section 6 'Insert plan', notes E.2.2): hit :119 is a false hit anyway (fixed title).
- Not named: ControlTree.qml (hit :966, a real but low-priority one).
- Result: of the 29 real places, only 2 sit in files BINDING-FLOW edits (ControlTree:966 and LogicalPage:701); skipping the edited windows saves almost nothing, so I would not skip them. The two real ones in LogicalPage and ControlTree are one-line fixes.

## All 104 places, grouped by window
### qml/WindowScreenSaverMode.qml (6)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/WindowScreenSaverMode.qml:221 | Switch | `text: _row.title` | program | (d) | fixed row title, preferredWidth 200 |
| qml/WindowScreenSaverMode.qml:302 | Label | `text: _section.title` | program | (d) | fixed section titles |
| qml/WindowScreenSaverMode.qml:376 | Label | `text: "(" + (_rowItem.modelData.kindWord \|\| "") + ")"` | program | (d) | '(kind word)': fixed |
| qml/WindowScreenSaverMode.qml:807 | Label | `text: _stRow.modelData.label \|\| ""` | program | (d) | fixed status row label, preferredWidth 150 |
| qml/WindowScreenSaverMode.qml:1068 | Label | `text: _devRow.modelData.found ? Math.round(_devRow.modelData.rate) : "` | number | (d) | a rate number |
| qml/WindowScreenSaverMode.qml:1223 | Label | `text: [_wakeRow.modelData.kinds,` | program | (d) | fixed kind words + 'not connected' |

### action_plugins/dual_axis_deadzone/DualAxisDeadzoneAction.qml (3)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| action_plugins/dual_axis_deadzone/DualAxisDeadzoneAction.qml:165 | IconButton | `text: bsi.icons.rename` | glyph | (d) | an icon glyph |
| action_plugins/dual_axis_deadzone/DualAxisDeadzoneAction.qml:251 | Label | `text: _root.action.axis1.label` | user | (a) | axis label the user set: elide + tip |
| action_plugins/dual_axis_deadzone/DualAxisDeadzoneAction.qml:270 | Label | `text: _root.action.axis2.label` | user | (a) | same, second axis |

### qml/DiagnosticsPrivacyBox.qml (3)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/DiagnosticsPrivacyBox.qml:114 | Label | `text: modelData.label` | program | (d) | fixed kinds of private data (preview.rs:126) |
| qml/DiagnosticsPrivacyBox.qml:119 | Label | `text: String(modelData.count)` | number | (d) | a count |
| qml/DiagnosticsPrivacyBox.qml:142 | Label | `text: modelData.place` | user | (a) | 'file:line' of a found private item (preview.rs:81): a long file name grows; elide + tip |

### qml/DialogHelp.qml (3)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/DialogHelp.qml:613 | Button | `text: qsTr("Only %1").arg(_win._chapterTitle(_win._backChapter))` | program | (d) | help chapter titles (DialogHelp._chapterTitle); could grow only through translation |
| qml/DialogHelp.qml:718 | Label | `text: _row.modelData.folded ? "▸" : "▾"` | glyph | (d) | a fold arrow |
| qml/DialogHelp.qml:805 | Label | `text: String(_row.modelData.count)` | number | (d) | a topic count |

### qml/LibraryPageOutput.qml (3)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/LibraryPageOutput.qml:151 | Label | `text: "vJoy " + _vrow.modelData.vjoy + " (" + _vrow.modelData.inputs +` | number | (d) | 'vJoy N (M inputs)': only numbers vary |
| qml/LibraryPageOutput.qml:157 | ComboBox | `model: numbers.map(n => "vJoy " + n)` | number | (d) | 'vJoy N' |
| qml/LibraryPageOutput.qml:165 | Label | `text: _vrow.modelData.changes ? "changes" : "stays"` | program | (d) | 'changes' / 'stays' |

### qml/OutputModuleView.qml (3)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/OutputModuleView.qml:100 | Label | `text: fold.title` | program | (d) | fixed fold titles |
| qml/OutputModuleView.qml:698 | Label | `text: pad.label` | program | (d) | fixed pad labels |
| qml/OutputModuleView.qml:853 | Label | `text: axisShort(hw, name)` | program | (d) | axisShort(hw, name): a device axis short name; `width: parent.width` is a limit, the hit is only the missing elide (the guard wants elide for every Label) |

### qml/WindowDrivers.qml (3)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/WindowDrivers.qml:676 | Label | `text: "vJoy " + _dev.modelData.id` | program | (d) | 'vJoy N' in a 64 dp column |
| qml/WindowDrivers.qml:699 | CheckBox | `text: modelData.label` | program | (d) | fixed header check box label |
| qml/WindowDrivers.qml:773 | Label | `text: "vJoy " + _lostRow.modelData.id` | program | (d) | 'vJoy N' |

### qml/DiagnosticsFileTree.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/DiagnosticsFileTree.qml:184 | CheckBox | `text: part.label` | program | (d) | fixed part names (diagnostics_window/tree.rs:556); style CheckBox already elides (CheckBox.qml:43) under fillWidth |
| qml/DiagnosticsFileTree.qml:227 | CheckBox | `text: file.shown \|\| file.name \|\| ""` | user | (a) | file names from disk; style CheckBox elides, but no tip for the full name (only the 'older' tip): add tip when contentItem.truncated |

### qml/DialogConfigureModule.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/DialogConfigureModule.qml:638 | Label | `text: deviceName.length ? deviceName : "Unnamed device"` | user | (b) | the device's own name as Windows reports it, heading of the dialog; elide + tip (or wrap) |
| qml/DialogConfigureModule.qml:784 | Label | `text: model.label` | program | (d) | control row labels such as 'Axis 1' (rowLabel); preferredWidth 120; UNPROVEN: read from the _driver model, not traced |

### qml/DialogManageModes.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/DialogManageModes.qml:329 | Label | `text: name` | user | (a) | mode names the user made; Label with fillWidth: elide + tip |
| qml/DialogManageModes.qml:359 | ComboBox | `model: modeHierarchy.validParents(name)` | user | (c) | mode names (parent choice), preferredWidth 200 only: Layout.maximumWidth + tip |

### qml/DialogOptions.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/DialogOptions.qml:356 | Label | `text: _options.sectionTitle` | program | (d) | 'Search' or a fixed page name (DialogOptions.qml:128-133) |
| qml/DialogOptions.qml:444 | Label | `text: _profilePage.modelData.name` | program | (d) | three fixed profile page names (DialogOptions.qml:101-105) |

### qml/DialogResetDevices.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/DialogResetDevices.qml:285 | Label | `text: row.windowsName \|\| ""` | user | (a) | Windows device name under the device's name: elide + tip (in a Flow, so a single long label can pass the width) |
| qml/DialogResetDevices.qml:304 | Label | `text: modelData[1]` | program | (d) | fixed tag words |

### qml/InputViewerCard.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/InputViewerCard.qml:337 | Label | `text: label` | user | (a) | control names of a device; the column width is measured from the widest name (inputNameWidth, :61), so the card grows with it: cap that width, elide, tip |
| qml/InputViewerCard.qml:420 | Label | `text: label` | user | (a) | same as :337, second card |

### qml/LibraryBindings.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/LibraryBindings.qml:119 | ComboBox | `model: ["All modes"].concat(_view._modeNames)` | user | (c) | user mode names, preferredWidth 220: Layout.maximumWidth + tip |
| qml/LibraryBindings.qml:216 | Label | `text: _item.modelData.open === true ? "Show less" : "+" + _item.modelD` | program | (d) | 'Show less' or '+N more' |

### qml/LibraryListPane.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/LibraryListPane.qml:47 | Label | `text: (_chip.on ? "✓ " : "") + _chip.modelData[1]` | program | (d) | the fixed chips at :32 (Connected, Not connected ...) |
| qml/LibraryListPane.qml:290 | Label | `text: _row.isFold && _row.modelData.date ? "newest " + _row.modelData.` | program | (d) | 'newest ' + a date |

### qml/LibraryPageImport.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/LibraryPageImport.qml:158 | ComboBox | `model: _page.sticks.map(s => s.label).concat(_page.ownStick < 0 ? ["A ` | user | (c) | stick names + 'A separate device': same |
| qml/LibraryPageImport.qml:185 | Label | `text: _name.length + " / 40"` | number | (d) | 'n / 40' |

### qml/LibraryPageSave.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/LibraryPageSave.qml:161 | Label | `text: _name.length + " / 40"` | number | (d) | 'n / 40' |
| qml/LibraryPageSave.qml:187 | ComboBox | `model: _page.choices.map(c => c.text)` | user | (c) | profile/choice texts (_page.choices): Layout.maximumWidth + tip |

### qml/ListAppearancePanel.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/ListAppearancePanel.qml:294 | Label | `text: _panel.title` | program | (d) | fixed panel title |
| qml/ListAppearancePanel.qml:754 | Label | `text: fold.title` | program | (d) | fixed fold titles |

### qml/LogicalPage.qml (2)
*BINDING-FLOW: page edited (design 6, 'Binding pages'; R15 small pictures on the rows); the hardware list at :652-701 is not named by the design: UNPROVEN*

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/LogicalPage.qml:672 | Label | `text: _hardware.deviceOpen(modelData.name) ? "▾" : "▸"` | glyph | (d) | fold arrow |
| qml/LogicalPage.qml:701 | Label | `text: modelData.name` | user | (a) | hardware device names (modelData.name); Label with fillWidth: elide + tip |

### qml/OptionActionSequenceOrdering.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/OptionActionSequenceOrdering.qml:196 | Label | `text: ActionKinds.titles[_group.kind]` | program | (d) | fixed action kind headings (action_kinds.js) |
| qml/OptionActionSequenceOrdering.qml:273 | CheckBox | `text: _root.nameAt(_row.row)` | program | (d) | program action names (nameAt); style CheckBox elides |

### qml/OptionVoiceSettings.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/OptionVoiceSettings.qml:106 | ComboBox | `model: _model.engineNames` | user | (c) | speech engine names installed on the PC: Layout.maximumWidth + tip |
| qml/OptionVoiceSettings.qml:133 | ComboBox | `model: _model.voiceNames` | user | (c) | speech voice names (long Windows names such as 'Microsoft ... Desktop - English (United States)'): most likely to hit in practice |

### qml/OscAddDialog.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/OscAddDialog.qml:796 | Button | `text: modelData.label` | program | (d) | literal list 1/10s, 1/4s ... |
| qml/OscAddDialog.qml:889 | Button | `text: modelData.label` | program | (d) | literal list |

### qml/OscFeedbackSection.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/OscFeedbackSection.qml:301 | Label | `text: parent.modelData.enabled ? "On" : "Off"` | program | (d) | On / Off |
| qml/OscFeedbackSection.qml:306 | Label | `text: parent.modelData.address` | user | (a) | OSC address the user typed: elide + tip |

### qml/RigLayersPanel.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/RigLayersPanel.qml:342 | Label | `text: modelData.label` | program | (d) | literal labels All / Shapes / Lines ... |
| qml/RigLayersPanel.qml:429 | Label | `text: modelData.label` | program | (d) | literal labels |

### qml/RigPropsPanel.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/RigPropsPanel.qml:228 | Label | `text: modelData.text` | program | (d) | choice options of a rig property (fixed set, UNPROVEN: not traced) |
| qml/RigPropsPanel.qml:247 | Button | `text: _row.field.kind === "button" ? _row.field.label : ""` | program | (d) | rig field button label (fixed) |

### qml/ScriptConfiguration.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/ScriptConfiguration.qml:203 | TooltipComboBox | `model: modelData.options` | user | (c) | OSC input names for a script variable (list from the script setup); TooltipComboBox: Layout.maximumWidth, check its own tip |
| qml/ScriptConfiguration.qml:252 | TooltipComboBox | `model: modelData.options` | user | (c) | options a script's author wrote: same |

### qml/SensitivityStickReadouts.qml (2)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/SensitivityStickReadouts.qml:45 | Label | `text: modelData` | program | (d) | literal list 25 % ... 100 % |
| qml/SensitivityStickReadouts.qml:54 | Label | `text: modelData.text` | number | (d) | cell numbers |

### action_plugins/condition/ConditionAction.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| action_plugins/condition/ConditionAction.qml:252 | ComboBox | `model: modelData.oscInputs` | program | (d) | the closed drop-down shows the literal 'OSC input...'; only the popup rows hold user OSC input names (popup not traced) |

### action_plugins/macro/MacroAction.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| action_plugins/macro/MacroAction.qml:889 | Label | `text: iconName` | glyph | (d) | an icon name |

### action_plugins/merge_axis/MergeAxisAction.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| action_plugins/merge_axis/MergeAxisAction.qml:182 | IconButton | `text: bsi.icons.rename` | glyph | (d) | an icon glyph |

### action_plugins/send_osc/SendOscAction.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| action_plugins/send_osc/SendOscAction.qml:202 | ComboBox | `model: _root.typeNames` | program | (d) | literal list Auto / Int / Float / Bool / Text |

### qml/ConfigGroup.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/ConfigGroup.qml:62 | Label | `text: /^[a-z]/.test(groupName) && groupName === groupName.toLowerCase(` | program | (d) | fixed program group names; hit only because the variable is called groupName |

### qml/ConfigSection.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/ConfigSection.qml:80 | Label | `text: _section.name` | program | (d) | fixed option section names |

### qml/ControlTree.qml (1)
*BINDING-FLOW: not named in the design (section 3 names the tree editor files, not ControlTree); R15 keeps 'a plain binding's output chip as today'. Probably stays: UNPROVEN*

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/ControlTree.qml:966 | Label | `text: parent.modelData` | user | (a) | output name on a chip (key or vJoy button the user chose); the strip is cut by a clip, with no ... and no tip: cap the chip (Math.min with the strip width), elide, tip. Low priority |

### qml/DeviceBindingsPage.qml (1)
*BINDING-FLOW: page edited (design 6, row 'Binding pages'; R15, R16); whether this filter stays: UNPROVEN*

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/DeviceBindingsPage.qml:434 | ComboBox | `model: _layout.typeFilterNames` | program | (d) | fixed list of action type names (Rust type_filter_names); preferredWidth only |

### qml/DevicePackImportPage.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/DevicePackImportPage.qml:136 | ComboBox | `displayText: currentIndex < 0 ? "(the name typed below)" : currentText` | user | (c) | user device names + '(the name typed below)': Layout.maximumWidth, tip with currentText |

### qml/DevicePackWarnDialog.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/DevicePackWarnDialog.qml:67 | Label | `text: _win.linksTitle(_links.links)` | program | (d) | three fixed strings (DialogDevicePack.qml:729-733) |

### qml/DialogAbout.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/DialogAbout.qml:50 | DisplayLabel | `text: backend ? backend.releaseName + " " + backend.gremlinVersion : "` | program | (d) | release name + version, fixed per build |

### qml/DialogSearch.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/DialogSearch.qml:1055 | Label | `text: _root.shownSearch(modelData)` | user | (a) | the user's recent search words joined with ', ' (DialogSearch.qml:346): elide + tip |

### qml/ErrorDialog.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/ErrorDialog.qml:63 | Label | `text: root.title` | program | (d) | fixed error titles from the callers (Main.qml:695, :704); fillWidth already; wrap if a caller ever passes a name |

### qml/LabelValueComboBox.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/LabelValueComboBox.qml:82 | Label | `text: label` | user | (a) | option text of any drop-down that uses this wrapper: elide in the row + tip |

### qml/LibraryBefore.qml (1)
*BINDING-FLOW: kept and reused as 'Before you insert' (design 6 'Insert plan'; R19); title is set by the caller*

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/LibraryBefore.qml:119 | Label | `text: _root.title` | program | (d) | 'Before you copy' (set by the caller). BINDING-FLOW reuses the box as 'Before you insert' |

### qml/LibraryCompare.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/LibraryCompare.qml:148 | ComboBox | `model: _view._others.map(o => o.title + (o.active ? " (active)" : ""))` | user | (c) | library item titles, preferredWidth 300: Layout.maximumWidth + tip |

### qml/LibraryPageActive.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/LibraryPageActive.qml:149 | RadioButton | `text: "Replace “" + (_page.edited ? _page.edited.title : "") + "” with` | already cut | (d) | RadioButton under fillWidth: the style elides (RadioButton.qml:43), tip on contentItem.truncated is there (:155-156), the second guard test checks for it. The guard cannot see the style; it could accept a RadioButton/CheckBox/Switch that has Layout.fillWidth AND a truncated tip |

### qml/LibraryPageCopy.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/LibraryPageCopy.qml:229 | ComboBox | `model: _page.sticks.map(s => s.label)` | user | (c) | stick (device) names: Layout.maximumWidth + tip |

### qml/LibraryPageSwap.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/LibraryPageSwap.qml:131 | ComboBox | `model: _page.sticks.map(s => s.label)` | user | (c) | stick names: same |

### qml/LibraryPageTidy.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/LibraryPageTidy.qml:110 | CheckBox | `text: modelData.label` | user | (a) | item labels of the Tidy list; style CheckBox elides under fillWidth, tip missing. UNPROVEN: what items holds (names or fixed) |

### qml/OptionDeviceMapLibrary.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/OptionDeviceMapLibrary.qml:157 | Label | `text: _library._kindNames[modelData.kind] \|\| modelData.kind` | program | (d) | Chip / Shape / Line / Text |

### qml/OptionHighlightSpeed.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/OptionHighlightSpeed.qml:56 | Button | `text: modelData` | program | (d) | literal list Slow / Medium / Fast; hit because of the word modelData |

### qml/OptionLogLevel.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/OptionLogLevel.qml:57 | Button | `text: modelData` | program | (d) | literal list Off / ALL / Info / Warning / Error |

### qml/OscImportDialog.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/OscImportDialog.qml:351 | Label | `text: _toscRow.modelData.exists ? "Already in the list"` | program | (d) | 'Already in the list' or a fixed kind text |

### qml/OscOutputTab.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/OscOutputTab.qml:243 | Label | `text: !_checkRow.modelData.ok ? "Fix"` | program | (d) | literal ternary 'Fix' ... |

### qml/OscSetupTabs.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/OscSetupTabs.qml:113 | Label | `text: _tab.modelData` | program | (d) | literal tab names (OscSetupTabs.qml:78) |

### qml/PrintExportWindow.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/PrintExportWindow.qml:503 | ComboBox | `model: _win.margins.map(function(m) { return _win.metric ? m.mm : m.in` | number | (d) | margin numbers |

### qml/ScriptManager.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/ScriptManager.qml:346 | Label | `text: "Variables of " + _root.shownName` | user | (b) | 'Variables of ' + the script's name: elide + tip (or wrap) |

### qml/SearchBox.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/SearchBox.qml:291 | Label | `text: _chip.modelData` | user | (a) | search tags the user typed; chip is limited only by the parent 0.6 width: cap the chip, elide, tip |

### qml/SensitivityCurveTools.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/SensitivityCurveTools.qml:44 | Button | `text: modelData` | program | (d) | literal list Linear / Gentle ... |

### qml/SensitivitySliderRow.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/SensitivitySliderRow.qml:24 | Label | `text: _sliderRow.label` | program | (d) | fixed row labels, preferredWidth |

### qml/SensitivityWindowGraph.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/SensitivityWindowGraph.qml:175 | Label | `text: _bar.label` | program | (d) | literal 'Stick' / 'Output' |

### qml/SidePanel.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/SidePanel.qml:330 | Label | `text: _side.title` | program | (d) | fixed side panel title |

### qml/StatusDoneDialog.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/StatusDoneDialog.qml:32 | Label | `text: page._doneTitle` | program | (d) | fixed dialog titles (StatusPage.qml:645, :717) |

### qml/StatusPane.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/StatusPane.qml:30 | Label | `text: _pane.title` | program | (d) | fixed pane title |

### qml/WhatsNewBanner.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/WhatsNewBanner.qml:119 | Label | `text: whatsNew ? whatsNew.bannerTitle : ""` | program | (d) | release headline from the release notes, fixed per build |

### qml/WindowWhatsNew.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/WindowWhatsNew.qml:254 | Label | `text: _root.localDate(_section.modelData.date)` | program | (d) | a date |

### qml/XboxPadCard.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/XboxPadCard.qml:288 | Label | `text: _root.title` | program | (d) | fixed card titles |

### qml/search/SearchResultRow.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/search/SearchResultRow.qml:279 | Label | `text: modelData.text` | program | (d) | literal statuses (Used twice, Not plugged in) |

### qml/search/SearchSidebar.qml (1)

| file:line | control | text | origin | fix | why |
|---|---|---|---|---|---|
| qml/search/SearchSidebar.qml:50 | CheckBox | `text: modelData.label + " (" + modelData.count + ")"` | program | (d) | fixed filter names + count, fillWidth |

## Why so many are false, and how the guard could tell

The guard (test_scroll_bars_and_growing_text_qml.py, `_NAMING` = name|title|.join(|.map(|modelData|label, `_LITERAL`) reads a variable name, not the data. 75 of 104 are fixed text:
1. A literal list read through `modelData` (OptionLogLevel:57, OptionHighlightSpeed:56, SendOscAction:202, SensitivityCurveTools:44, OscAddDialog:796/:889, OscSetupTabs:113, RigLayersPanel:342/:429, SensitivityStickReadouts:45, SearchResultRow:279, LibraryListPane:47). Test: when the Repeater/ListView `model:` is a literal array of strings or `{label: "..."}` objects, accept. (guard-only change, no behavior change)
2. A ternary or concatenation of only literals and numbers (`? "On" : "Off"`, `"vJoy " + id`, `_name.length + " / 40"`, `"+" + n + " more"`, `"newest " + date`), and the glyphs (fold arrows, `bsi.icons.rename`, iconName). Test: remove string literals and number-like parts; if no identifier except `modelData.<number|enabled|count|exists|found>` remains, accept.
3. Fixed program text reached by a name word (`sectionTitle`, `_section.name`, `ActionKinds.titles[...]`, `fold.title`, `pad.label`, `_pane.title`, `page._doneTitle`, `groupName`): no mechanical test; either a per-file allow marker (a comment `// grow: fixed text` that the guard requires next to the line, which also tells the next reader) or keep them in the ratchet.
4. LibraryPageActive:149 (already cut and tipped): the style RadioButton/CheckBox/Switch elide (theme/GremlinStyle/RadioButton.qml:43, CheckBox.qml:43, Switch.qml:43); accept a RadioButton/CheckBox/Switch that has `Layout.fillWidth` plus `contentItem.truncated` in a tip. DiagnosticsFileTree:184, :227, LibraryPageTidy:110, OptionActionSequenceOrdering:273 are the same shape (style cuts; the first four lack the tip).
5. Style-level option: the style ComboBox (theme/GremlinStyle/ComboBox.qml) has no elide of its own at the lines I read (:26 implicitWidth from content, contentItem not set there); a style default that elides the current text and shows it as a tip would make all 12 (c) drop-downs cut by themselves, leaving only a maximum width to set. UNPROVEN: I did not read the whole file (the default Qt contentItem may already elide); changes behavior in every drop-down: the user decides.

## Lists that scroll and draw the bar over their rows (S2 side)
Scan: every ListView/GridView/Flickable with its own `ScrollBar.vertical|horizontal: ScrollBar` among its own lines (57 found), then the content width read from the code (width or margin that leaves the bar's 12 dp, ScrollBar.qml:28). The style bar is 12 dp wide when interactive (6 dp otherwise). No Qt run: whether a row end is really hidden is UNPROVEN, the numbers below are from the code.

No room at all (the rows or content use the full width; the bar covers the right 12 dp): 11 vertical lists
- qml/DeviceMapChipsSide.qml:145 (`_resFlick`, `_resFlow` width: parent.width)
- qml/DeviceMapTemplatesDialog.qml:42 (delegate `width: ListView.view.width`)
- qml/FoldingList.qml:279 (delegate width: ListView.view.width)
- qml/LogicalPage.qml:652 (`_hwCol` width: parent.width; BINDING-FLOW likely edits this page)
- qml/OutputModuleView.qml:765 (`_padColumn` width: _padScroll.width) and :878 (`_btnCol` width: _buttons.width)
- qml/SensitivityAxisList.qml:45 (delegate `width: ListView.view.width`)
- qml/StatusPane.qml:39 (content width: _flick.width)
- qml/WindowLogFiles.qml:247 (delegate width: _view.width)
- qml/tester/InputTester.qml:583 (`_cards` width: parent.width)
- qml/WindowDrivers.qml:596 (`_rows` width, anchors.rightMargin: 1)

Too little room (the rows keep 8 to 10 dp inside, the bar is 12): 10
- qml/DialogConfigureModule.qml:747 (dp 8, :774), qml/DialogHelp.qml:671 (dp 8, :716), qml/ShortcutList.qml:166 (dp 10, :208), qml/LiveLogTrace.qml:613 (dp 10, :645), qml/WindowPlugins.qml:404 (dp 10, :458), qml/OscImportDialog.qml:305 (dp 10, :328), theme/Gremlin/Menus/CommandPalette.qml:130 (dp 10), qml/tester/LogsView.qml:206 (width list - dp 8), qml/RigLayersPanel.qml:458 (width - dp 8), qml/tester/InputTester.qml:748 (dp 10 only while interactive)
Horizontal bars (cover the last row of the content; by design only a lane is needed): qml/MainModeBar.qml:153, qml/MainToolbar.qml:43, qml/OutputModuleView.qml:745, qml/SearchBox.qml:250, qml/DialogDeviceInformation.qml:63, qml/DialogLiveLog.qml:465.
Already reserve 12 dp or more (not a problem by the code): the rest (DialogHardwareHide:251/:617/:812, LibraryMap:339, LibraryPageTidy:96, LibraryBindings:141, LibraryCompare:215, LibraryOverview:13, OscServerTab:18, OscOutputTab:21, DialogHistory:717, DialogHelp:909, MessageLine:66, RigPropsPanel:43, ContextMenu:543/:692, PrintExportWindow:445, RigOptionsPanel:179, InputTester:358/:621, DevicePackExportPage:116, DevicePackWarnDialog:42, LibraryPageCopy:291, OscDiscoveryTab:15, OscSetupTabs:156, OscMonitorPanel:406 (bar.width), JGListView users in a layout). My count: 11 (no room) + 10 (too little) + 6 horizontal = 27, below the ~35 in the job text; the difference is lists that reserve room by a margin on a parent that I read only as a number (LibraryListPane:91 dp 12 at :191, DialogResetDevices:219 dp 12 at :258, ControlTree:593 listPad): not counted, UNPROVEN either way.
Fix (each, UNPROVEN until run): give the content `width: view.width - (bar visible ? bar.width : 0)` as RigPropsPanel.qml:~62 and ContextMenu.qml:575 do, or move the room to JGListView (qml/JGListView.qml:9, already has `rightMargin: _inLayout && _bar.visible ? _bar.width : 0`). Changes layout: the user decides.

## The 6 own scroll policies (_OWN_POLICY_KNOWN)

All six say "bar on when there is more to scroll, off otherwise": the style rule (`size < 1`, ScrollBar.qml). Removing the `policy:` line changes nothing visible (the previous review grow-fix2 reached the same for SensitivityWindow). Exceptions to check:

| file:line | policy | fix | why |
|---|---|---|---|
| qml/ControlTree.qml:608 | `_tree.ownScroll ? AlwaysOn : AlwaysOff` (with `visible: _tree.ownScroll`, `interactive: _tree.ownScroll`, :604-607) | keep: `ownScroll` is a plain switch (false = the bar is hidden on purpose, AlwaysOff is the allowed hider), not a size test. Make the guard accept `bareProperty ? AlwaysOn : AlwaysOff` | not a size test |
| qml/DialogDeviceInformation.qml:73 | horizontal, `contentWidth > width ? AlwaysOn : AlwaysOff` | delete the line | same as the style |
| qml/MessageLine.qml:78 | `contentHeight > height ? AlwaysOn : AlwaysOff` | delete the line | same as the style; `interactive: contentHeight > height` stays |
| qml/RigPropsPanel.qml:55 | same, `_flick` | delete the line, keep `id: _bar` (used by the width at :62) | same |
| theme/Gremlin/Menus/ContextMenu.qml:556, :706 | `_flick.scrolls ? AlwaysOn : AlwaysOff`, scrolls = `contentHeight > height + 1` | delete; `scrolls` stays for the width (:575) | the "+ 1" is the same test as size < 1, except for a 1 px overflow where the style would show a bar the menu thinks is off (it would then draw a bar over a column that kept no room: edge case, UNPROVEN) |

Changes behavior only at the 1 px edge; the user decides for ContextMenu.

## Suggested order

1. Guard only (no behavior change): the matchers 1, 2, 4 above (literal lists, literal ternaries/numbers/glyphs, style-cut check boxes with a tip). Clears most of the 75 false hits (I did not count each). The fixed-text hits that remain get a `// grow: fixed text` comment (or stay in the ratchet).
2. The 12 real drop-downs (c) in one pass, same two lines each (`Layout.maximumWidth` + a tip with the shown text). Most likely to bite first: OptionVoiceSettings:133 and :106 (Windows voice names), then the five Library pages (LibraryPageCopy:229, LibraryPageImport:158, LibraryPageSave:187, LibraryPageSwap:131, LibraryCompare:148, LibraryBindings:119), DialogManageModes:359, DevicePackImportPage:136, ScriptConfiguration:203/:252.
3. The 15 real labels/check boxes (a) (device, mode, file, axis, OSC names): DialogManageModes:329, LogicalPage:701 (the BINDING-FLOW page), DialogResetDevices:285, InputViewerCard:337/:420 (cap `inputNameWidth` first), DialogSearch:1055, DualAxisDeadzoneAction:251/:270, OscFeedbackSection:306, DiagnosticsPrivacyBox:142, DiagnosticsFileTree:227 (tip only), LibraryPageTidy:110 (tip only), SearchBox:291, ControlTree:966, LabelValueComboBox:82.
4. The 2 wraps (b): DialogConfigureModule:638, ScriptManager:346.
5. The scroll bars: 11 lists with no room, then the 10 with too little, by one shared pattern (or JGListView), then delete the 5 redundant policy lines (all but ControlTree:608).
6. BINDING-FLOW: no need to skip any window; only LogicalPage:701 and ControlTree:966 are in edited files. If the user wants to skip anyway: skip DeviceBindingsPage:434 (false hit), LogicalPage:652/:672/:701 and ControlTree:966, and LibraryBefore:119 (false hit).

## Checked, no issue
- test/unit/test_scroll_bars_and_growing_text_qml.py: `_KNOWN_UNFIXED` sums to 104 over 67 files and my run of `_grow_problems` over qml/ + action_plugins/ gives the same per-file counts.
- Style CheckBox/RadioButton/Switch elide their text: theme/GremlinStyle/CheckBox.qml:43, RadioButton.qml:43, Switch.qml:43.
- The six own policies are exactly the guard's: ControlTree.qml:608, DialogDeviceInformation.qml:73, MessageLine.qml:78, RigPropsPanel.qml:55, ContextMenu.qml:556, :706.

## Not checked
- Anything at run time (no Qt 6): whether a bar really covers a row end, whether a style ComboBox elides, tool tips, the popup rows of ConditionAction:252.
- The origin of a text I marked "program" without tracing it to its Rust or JS source: DialogConfigureModule:784, OptionActionSequenceOrdering:273, RigPropsPanel:228/:247, LibraryPageTidy:110 (UNPROVEN); the others I read in the QML (a literal list or the function that builds the text).
- The 57 lists: I read the content-width or margin expression of each, not each delegate's inner rows.
- Files changed on the PC since this tree.
