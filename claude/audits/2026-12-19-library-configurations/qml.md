# QML analysis for the Device Library redesign (A-QML, 2026-12-19)

Read only. Files: `qml/WindowDeviceLibrary.qml` (1653 lines, "W"), `DialogLibraryCopy.qml` (436), `Output` (307), `Restore` (112), `Settings` (144), `Swap` (260), `Tidy` (135), `LibraryBefore.qml` (193). The model is the context property `deviceLibrary` (`lib`); Rust code behind it was NOT read ("not checked"). Pictures 1-9 were not viewed (no image step in this run): the PLAN.md text was used.

## 1. Tables

### 1a. WindowDeviceLibrary.qml

| Name | Line | What it does | Called by |
|---|---|---|---|
| `lib`, `details`, `hasSel`, `isSetup`, `isDevice`, `busy` | 36-41 | Model, selected item's details map (`kind` "device"/"setup", `key`), selection flags | everything |
| `message`, `messageBad` | 44-45 | Read-through of the MessageLine (only declared; nothing in this file reads them) | tests/Main? not checked |
| `asking` | 47 | Holds the open delete question; set and cleared only (never read) | `askConfirm` |
| `renaming` | 49 | `_nameField.open` | `deleteKey`, header |
| ToolWindowMemory / EscapeCloses / WindowPlacement | 51-62 | Remember size (name "device-library"), Esc closes window, device used last | window |
| `_selectedDevice`, `_lastDevice()` | 63-78 | Saves `{device}` via `saveToolRowState("deviceLibrary")` when one device is selected; restores on open | `openOn` |
| `Component.onCompleted`, `onActiveChanged` | 80-81 | `lib.refresh()` on open and whenever the window gets focus (unless busy) | Qt |
| `openOn(name, guid, action)` | 84-105 | Select device (or last device), then open Copy/Swap/Output dialog | `device_library_open.js:openDeviceLibrary`, Main 1343, 1668, 2279, 2766 |
| `showMessage(text,bad,undoable)` | 108 | MessageLine with Undo link | many |
| `askConfirm(title,text,action,run)` | 117 | `Confirm.ask` (confirm.js) red question, "restore from Tools > History" note | all delete asks |
| `undoText/redoText/undoTitle/redoTitle/lastChangeText`, `_stepTitle`, `justUndid` | 133-147 | Undo/Redo labels from model; `lastChangeText` unused (UndoBar builds its own, 1514-1515) | menu, UndoBar |
| `undo()`, `redo()`, `_undoHeader()` | 148-165 | Undo/Redo via model; header rows in right-click menus | Edit menu, shortcuts, MessageLine link, UndoBar |
| `_typing()` | 168 | True when a text item has focus (keys left alone) | shortcuts, `deleteKey` |
| `deleteKey()` | 175 | Delete key: ignores typing / open question / Restore dialog / renaming / not allowed; plugged-in device and built-in do nothing | Shortcut 645 |
| `doneText` | 184 | Op name -> sentence ("copy","swap","output","undo","redo","import","export","delete","tidy","save","settings","remove","deleteSetups","deleteMany","resetName","keep","restore","exportCurrent") | `onResult` |
| `Connections onResult` | 205-224 | Ignores ops "profiles", "plan*", "rename", "describe"; failure -> red line; else text + warnings/notes; Undo link for remove/delete/deleteMany/deleteSetups | model |
| `deviceConnected`, `builtIn`, `canCopy`, `canSave`, `canOutput`, `picked`, `several`, `canDelete` | 228-247 | Enable rules (see 2) | menus, buttons |
| `busyReason/swapReason/outputReason/deleteReason` | 250-259 | Tooltips for DisabledReason | buttons |
| `openCopy()` | 261 | Device without current settings: selects its newest setup first; refuses with a message if none; then `_copyDlg.openFor(details)` | button, menus, double-click, `openOn` |
| `openSwap/openOutput/openSave` | 274-276 | `openFor(details)` of dialog | menus, buttons |
| `startRename()` | 280 | Opens RenameField on selection (not several/busy) | F2, menus, pencil button |
| `resetName()` | 289 | `lib.resetName` for a renamed device, no question | menus |
| `askDelete()` | 296 | One setup: delete question; several: `askMany`; unplugged device: `askRemove`; plugged: `askDeleteSetups` | Delete key, Edit menu, red button, menus |
| `_setupsText`, `askRemove`, `askClearSetup`, `askDeleteSetups`, `manyAction`, `_rowOf`, `askMany` | 316-408 | Question texts; `manyAction()` returns "remove"/"delete"/"" (a plugged-in or built-in device among many -> ""); `manyAction` has an unused `var rows` (357) | askDelete, menus |
| `toMain(action,key)` | 412 | `device_library_open.js:toMain` -> `Main.libraryAction` ("deleteDevice","history","moduleSetup","deviceMappingEditor","home", Main.qml 1351-1385); shows error | menus, `runRemove` |
| `runRemove(keys)` | 429 | `beginRemove`, Delete Device first where a module file remains (stops at first refusal, says if another stick keeps the file), then `removeDevice` / `deleteMany`, one History entry | askRemove, askMany |
| `runClearSetup(key)` | 457 | `beginClearSetup`, Delete Device, `endRemove`, refresh | askClearSetup |
| `askRestoreNewest`, `askRestore` | 469-481 | Built-in: select newest setup then Restore dialog | menus, Restore button |
| `editDescription()` | 483 | Focuses the description box | menu |
| `_packName`, `exportSaved`, `exportCurrent` | 490-502 | Suggested `.gmap` name; open FilePicker (save) | menus, Export button |
| `menuKey`, `rowMenuModel()` | 507-604 | Builds right-click menu (see 2) | `_rowMenu.build` |
| `rightClickAt`, `openMenuOnSelection` | 609-633 | Selects row (unless in multi-selection), opens menu; Menu key / Shift+F10 | list MouseArea, shortcut |
| `openGuide()` | 636 | Help chapter "device-library" | F1, Help menu |
| Shortcuts | 640-647 | F1, F2, Undo, Ctrl+Y / Ctrl+Shift+Z, Delete, Menu / Shift+F10 | |
| `_refreshRowMenu` + `onUndoTextChanged/onRedoTextChanged/onBusyChanged/onChanged` | 659-682 | Open menu follows model changes, closes if its row is gone or its kind changed | |
| FilePicker `_importFile` / `_exportFile` / `_exportCurrentFile` | 685-715 | Import `lib.importPack`, `exportSetup(key,file)`, `exportCurrent(key,file)`; kind "device", filter `*.gmap` | |
| DropArea `_drop` | 718-738 | Accepts a dropped `.gmap` over the whole window -> `importPack(url)` | |
| ThemedMenuBar: File 747, Edit 766, Device 798, View 811, Settings 831, Help 836 | 744-841 | File: Import, Export Saved Setup, Open Library Folder, Close. Edit: Undo, Redo, Rename F2, Delete, Tidy Library. Device: Save, Copy, Swap, Change vJoy Output. View: 4 filter checks (Connected, Not connected, Deleted, **Autosaves**), Expand/Collapse All, Search Ctrl+F. Settings: Device Library Settings. Help: F1 | |
| `_split` SplitView `applyRatio/saveRatio` | 843-868 | Keeps list share via `lib.splitRatio` / `setSplitRatio` | |
| `_listPane` | 871 | Filter chips (the four filters, 883-916), SearchBox 919, list | |
| `_search` SearchBox | 919 | `tagWindow:"library"`; `onQueryChanged` -> `lib.setSearch` | Ctrl+F in View menu |
| `_list` ListView + section delegate + row delegate | 945-1121 | Rows from `lib.rows`; section "builtin" heading "INTERNAL INPUTS"; row: caret, thumb, mark (autosave/saved), name, description/sub, count, busy spinner, date, state pill. Click `pick(key, "toggle"/"range"/"")`; double-click: device toggles open, setup opens Copy | |
| `_listMenuArea` | 1125 | Right-click on list | |
| Right pane `Pane` + `_detailsScroll` | 1141-1455 | Breadcrumb, name + RenameField + pencil, description TextArea (saves on `editingFinished` and when selection changes, `describe(key,text)`), device block (state/count, empty text, inputs, last seen), setup block (kept, Holds ticks, bindings list, sends, "It holds nothing.", photo, Activity), button column | |
| Buttons | 1365-1450 | Save to Device Library… (device), Restore… (built-in), Copy to Another Stick… (highlighted), Swap, Change vJoy Output, Export…, DangerButton Delete…/Delete Saved Setups…/Remove from Library… | |
| `_message` MessageLine, status bar, `UndoBar`, folder text | 1460-1531 | Last outcome; "Working…" + `statusText`; Last change/Undone + Undo/Redo; "Library folder: …" | |
| Dialog instances | 1537-1542 | `_copyDlg`, `_restoreDlg`, `_swapDlg`, `_outputDlg`, `_settingsDlg`, `_tidyDlg` (each `lib: _lib.lib`) | |
| `_saveDlg` (inline Dialog) | 1546-1652 | Save to Device Library: `openFor(d)` -> `profilesUsing([guid], true)`; ticket answer fills `profiles` (unreadable ones become `skippedNotes`); open profile pre-ticked; Save enabled when module file exists or a profile is ticked; `onAccepted` -> `saveToLibrary(deviceKey, ticked())`. Note: `profiles[index].checked = checked` (1618) changes in place, `recount()` keeps the Save button right | |

### 1b. Dialogs (model calls)

| File | Entry | Model calls | Answers waited for |
|---|---|---|---|
| Copy | `openFor(d)` 56; `replan`, `askProfiles`, `takeCurrent`, `chosen*`, `keepModeScroll` | `partList`, `settings()`, `copyTargets()`, `profilesUsing(guids,true)`, `planCopy(srcKey, targetKey, parts, profiles, modes, before.planChoices())`, `copy(src, target, parts, profiles, modes, before.choices())` (431), `planning`, `busy` | `result` op "profiles" (ticket) then "planCopy" (ticket; a current-settings copy may add modes and plan again, 174) |
| Swap | `openFor` 41 | `connectedSticks()`, `settings()`, `partList`, `profilesUsing`, `planSwap(first, second, parts, profiles)`, `swap(...)` (251) | "profiles", "planSwap" |
| Output | `openFor` 45; `choices`, `move`, `replan` | `profilesUsing([guid],true)`, `planOutput(key, moves, swapOther, profiles)`, `vjoyNumbers()`, `alsoMoveText(others)`, `changeOutput(key, moves, swapOther&&visible, profiles)` (301) | "profiles", "planOutput" |
| Restore | `openFor` 29 | `planRestore(key, before.planChoices())`, `restoreToStick(key, before.choices())` (111) | "planRestore"; `refused` from plan or running profile |
| Settings | `openNow` 29 | `settings()`, `partList`, `setSettings({keep, default_parts, folder?})` (138); FilePicker "folder" | none (OK/Cancel) |
| Tidy | `openNow` 30, `preview` 37 | `tidyPreview(months)`, `tidy(keys)` (134) | none; list is its own question: Cancel focused, Enter/Esc cancel, DangerButton "Remove from Library" |
| LibraryBefore | `reset/take/planChoices/choices/linesOf/_pick`, signal `outputsPicked` | none (pure view of a plan) | the plan handed in by Copy/Restore; shows missing outputs with a ComboBox, plan lines, `FileLinks`, "Create the Logical Device input" check |

The window's inline Save, and the dialogs, repeat the same "profiles list with Tick All" block (Copy 240-278, Swap 164-204, Output 135-172, Save 1611-1620): four copies.

## 2. States

- **Selection:** one: `details` (key, kind, deviceKey, deviceName, name, guid, module, hasCurrent, count, builtIn, connected, state, origin, own, renamed, holds, modes...). Several (`picked.length > 1`, `several` 244): details pane still shows the last item; Copy/Swap/Output/Rename/Export disabled or hidden (1386, 1396, 1421); Delete/Remove only if `manyAction()` is not "" (all unplugged devices, or all setups). Ctrl-click toggles, Shift-click ranges (1007).
- **Busy:** `lib.busy` disables nearly every action; `lib.busyKeys` shows a spinner per row; the status bar shows "Working…"; `onActiveChanged` does not refresh while busy.
- **Running profile:** not read by the window; Copy and Restore dialogs read `backend.gremlinActive` (Copy 44, Restore 24) and show "The profile is running." which disables the button; `onRunningChanged` re-plans.
- **Renaming:** RenameField open (`renaming`), name label hidden, F2/Delete key ignored; the result of `rename` is silent on success (only failures reach the message line).
- **Dropped files:** only `.gmap` is accepted over the whole window (722-737); `importPack(url)`.
- **Undo:** Edit menu (`shown` only when something to undo), Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z (not while typing), MessageLine link (after remove/delete ops), status-bar UndoBar. `justUndid` flips the bar to "Undone: …".
- **Keyboard:** F1 Help; F2 Rename; Delete `deleteKey`; Ctrl+F is in the View menu text and SearchBox itself (`findShortcut`); Esc closes the window (EscapeCloses) and clears the search (SearchBox); Menu key / Shift+F10 row menu. Enter: nothing in the window; Tidy binds Return/Enter to Cancel (112-116). Ctrl+Z is the StandardKey.
- **Right-click menus (rowMenuModel 509):** empty space: Import Device…, Expand All, Collapse All, Device Library Settings…. Several: Delete… or Remove from Library… (grey with tip when a plugged-in stick is among them). Setup: Copy to Another Stick…, Restore to This Stick…, Export…, Rename…, Edit Description, Show in History, Keep This Autosave (autosave only), Delete…. Built-in: Save to Device Library…, Restore…, Export…, Rename…, Reset Name, Edit Description. Device: Copy, Swap, Change vJoy Output, Save, Export Current Setup, Rename, Reset Name, Edit Description, Open Module Setup…, Open Device Mapping Editor, Show on Home, Show in History, Expand/Collapse, Remove from Library… (unplugged) or Clear Setup… plus Delete Saved Setups… (plugged). All carry Undo/Redo header rows.
- **Home card menu:** `StatusCard.qml:722-728` (section "Device") has Copy Setup to Another Stick…, Swap with Another Stick…, Change vJoy Output… -> `signal openDeviceLibrary(action)` (118) -> `Main.qml:2766` -> `openDeviceLibrary` 1343 -> `device_library_open.js` -> `openOn`. Not shown for output (vJoy, Xbox), Keyboard, OSC and Logical Device cards. Other entries: Tools > Device Library `tools.deviceLibrary` (Main 2082), the toolbar button (2273-2279), search result jump (1668).

## 3. Each dialog as a page in the right pane

What depends on being a `Dialog`: `modal: true`, `anchors.centerIn: Overlay.overlay`, width capped to the window, `footer: DialogButtonBox` with Accept/Reject roles, `onAccepted` (the model call), `open()` / `visible` (all `replan()` functions start with `if (!visible ...)`, so a page needs a `visible`/`active` flag), `Overlay`, `accept()` from DangerButton (Tidy), `opened` (Tidy `onOpened`, W `_restoreDlg.opened`), Escape closes (Dialog default). Content is all in a `ScrollView > ColumnLayout` (Copy, Swap, Output, Restore, Tidy partly), so the body moves to a pane unchanged; Settings uses `contentItem: ColumnLayout`; Tidy's body is `ColumnLayout anchors.fill`. Each needs: a Page root (Item), `openFor(d)` kept, buttons row replaced by the new small button row (main + Cancel), `onAccepted` body turned into a function called by the main button plus closing the page, Escape/Cancel -> "leave page" with the typed-text question. Repeat the `profiles` block as one shared component. The Window-level shortcuts (F2, Delete, Undo) must be disabled while a page is open (today `deleteKey` knows only `_restoreDlg.opened`).

## 4. Shared components to use

| Component | File | Key properties / use |
|---|---|---|
| Button (default) / DangerButton | `qml/DangerButton.qml` | Button subclass, white on `Style.danger*`; every delete/remove/clear (01 S140) |
| ConfirmDialog + `confirm.js` `Confirm.ask/isOpen` | `qml/ConfirmDialog.qml` | `titleText, bodyText, undoable, note, actionText, cancelText`, signals `confirmed/cancelled`; stays a box for short delete questions |
| TabBar/TabButton | used in `DialogDevicePack.qml:1166-1176` (Export / Import): plain `TabBar { Layout.fillWidth; TabButton { text; width: implicitWidth } }` over a `StackLayout` (1178) bound to `currentIndex`; also StatusCard/StatusPage/DialogLiveLog/WindowScreenSaverMode; `OscSetupTabs.qml` is the OSC variant. No custom shared tab component exists (not checked in `Style.qml`: no tab tokens found) |
| SectionHeading | `qml/SectionHeading.qml` | `text` |
| EmptyState | `qml/EmptyState.qml` | `text`, `actionText`, signal `action` |
| SearchBox | `qml/SearchBox.qml` | `query, tags, placeholder, count, tagWindow, findShortcut, focusField(), clear()`; guard test requires it |
| MessageLine | `qml/MessageLine.qml` | `show(text, failed, undoText, onUndo)`, `busy`, `text`, `failed` |
| UndoBar, RenameField, DisabledReason, FilePicker, FileLinks, DeviceThumb | `qml/UndoBar.qml`, `RenameField.qml`, `DisabledReason.qml` (target, reason) | status bar and tooltips |
| Tags/pills | none shared: the Library draws its own chip (883-915) and state pill (1102-1118) inline; `RigMiniChip/RigChipLabel` are map items | a shared pill is missing: make one |
| Style tokens | `Gremlin.Style` (`Style.dp`, `fitWidth/fitHeight`, `bgPage, bgCard, bgWell, bgSelected, bgHover, line, fg, fgStrong, fgSoft, fgMuted, accent, info, infoText, okText, warn, danger*, onColor, iconFont, uiFont, fontSize, alpha()`) | all used in the window |

## 5. Device Map, read-only, from a stored document

- Drawn today by `qml/DeviceMapCard.qml` (Item): `deviceGuid`, `title`, `pairLabel`, `editing`, `editorNodes`, `photoOverride`, `chipRows`; it builds the live models `PairLiveThrottle`, `MappedButtonModel/AxisModel/HatModel` (all bound to `deviceGuid`, lines 32-49) and `HardwareProfile` (`_inventory.chips(deviceGuid)`, 61-70), and passes everything to `VkbRigFace`. `VkbRigFace.qml:406` binds `editorNodes` into the loaded editor's `nodes`; `interactive: editing`. Used only in `DialogDeviceMappingEditor.qml:4470` (editing false = view; `liveNodes` = `doc.nodes` of the parsed module map text, 475). Device Bindings page (`DeviceBindingsPage.qml`) does not draw the map (it is the tree/ActionPane page).
- Can it show a map from a file? **Partly.** The node list is a plain input (`editorNodes`, JSON `doc.nodes`), and `photoOverride` is a plain path, so a stored map's nodes and photo can be passed in. But the shown values (lights, bars) and the chip pool (`chipRows`) come from `deviceGuid` and the live module, and `chipRows` is built from the live inventory. For a stored configuration the guid has no live meaning (unplugged or other stick).
- Smallest way (unverified in running code): a `DeviceMapCard { editing:false; deviceGuid:""; editorNodes: nodesFromStoredMap; photoOverride: storedPhotoPath; chipRows: [] }`. Needs: a model function returning the stored map document text from the configuration (not seen in QML: `lib.details` has `photo` only; a new `lib` call is required), parsed with the editor's `parseDoc` logic (`DialogDeviceMappingEditor.qml:~465`, `hydrateOverlays` for overlays). With an empty guid the live parts should be quiet; `refreshChipRows` with "" sets `[]` (69). Not checked: whether `VkbRigEditor` needs the chips to draw labels and whether an empty guid is safe in the Rust models.

## 6. Guard tests that constrain QML

- `test/unit/test_colour_tokens.py`: no `"#rrggbb"` literals except per-file counts (counts may only go down; the Library files are not listed, so zero allowed). Use Style tokens.
- `test/unit/test_search_boxes.py:32`: `WindowDeviceLibrary.qml` `_search` must be the shared SearchBox with `tagWindow: "library"`.
- `test/unit/test_writing_guide_text.py` (`claude/writing-guide.md` s8): sentence-like string literals in `qml/*.qml`: no sentence over 25 words, no spec/decision numbers, no filler, no `!`, glossary "instead of" words (the glossary change to "configuration" will make "saved setup" fail the glossary check once the glossary is changed).
- `test/unit/test_one_tooltip.py`: no tooltip delay set in QML files (use the shared tooltip).
- `test/unit/test_tools_windows_qml.py`, `test_window_placement.py`: minimum widths `Style.fitWidth(...)`, window placement; `test_dialog_escape.py`: Esc closes error dialog and message box (reads files named, not the Library).
- `test/unit/test_qml_duplicate_properties.py`: no duplicate property names in one component.
- `test/unit/test_device_library_DD_menus.py`: ways in (Home card menu, Tools menu) and Delete text; `test_page_loaders_traced.py` (Main page loaders); `test_program_map_covers_files.py` (every new QML file must be on the map); `test/unit/test_spec_line.py` (commit line `Spec:`); `test_sharp_text.py` (map text).
- `test/qml/test_qml_pieces.py` + `test/qml/gremlin_style/*`, `basic_style`: Qt Quick Test of the shared pieces (ConfirmDialog, RenameField, SearchBox, MessageLine, FloatSpinBox).
- Sizes: a `Style.dp` rule exists only as a convention (no test enforcing it found; grep found no scanner). "Window audit": mentioned in `claude/decisions.md` and `test/behaviour/harness.py`; not read ("not checked").
- Also: `device_library_LU_fake_smoke.py` and a `device_library_LU_window_smoke` pyc exist (Python-era smoke; not checked whether still run).

## 7. Faults and dead code

1. `WindowDeviceLibrary.qml:141` `lastChangeText` is never used in the file (UndoBar builds its own at 1514-1515); `:47` `asking` is only set (124-128), never read; `:44-45` `message`/`messageBad` unused here (check tests); `:357` `var rows` in `manyAction` unused.
2. Shortcuts 641-647 are window-wide: while Copy, Swap, Output, Save, Settings or Tidy is open, Delete, F2 and Ctrl+Z still fire (only `_typing()`, `Confirm.isOpen`, `_restoreDlg.opened`, `renaming` are checked at 176). Not run: Qt may block them with a modal popup, unverified. Matters when pages replace dialogs.
3. `DialogLibraryTidy.qml:112-116`: a window-scope Shortcut on Return/Enter cancels while `opened`, also while typing in the months SpinBox (editable).
4. `DialogLibraryOutput.qml:179-181`: header says "Sends to" and "Send to" (two near-identical column titles).
5. Restore's main button (112:104-109) is not `highlighted`, Save (1643) is not, Copy/Swap/Output are: inconsistent.
6. `WindowDeviceLibrary.qml:1618` mutates `profiles[index]` in place (works only because of `recount()`); Copy/Swap/Output re-assign copies.
7. Four copies of the profiles tick list (see 1b); three copies of the "Check these/won't copy" warning box (Copy 361, Swap, Output 253).
8. `doneText` keys "export" vs "exportCurrent": `exportSetup` result op name must match; not checked in Rust. `onResult` returns silently for "rename"/"describe" so a failed describe is shown but success is silent (intended).
9. Words that must change with D-LIB-CONFIGS ("saved setup"): W 190-202, 303-349, 397-402, 1151, 1260-1307; dialog texts Copy 10, 280; Tidy 10, 95, 104; Settings 77; Home card menu text "Copy Setup to Another Stick…" (StatusCard 724) and Main/Search/History strings; Help `qml/help/device_library.js`.
10. The Autosaves chip (887-888) and View item (816) are driven by `lib.filters.autosaves`; removal needs the model side (not checked).
