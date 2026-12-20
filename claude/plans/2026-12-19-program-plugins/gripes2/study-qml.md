# Gripes 2: QML study (H-QML, 2026-12-19, read-only)

Branch plugins/base, repo E:\RustBuild\wt\plg-merge. Read: the gripe list (claude/audits/2026-12-19-plugins-gripes-2/README.md, 16 items), the two pictures (g2-1-columns.png: Keyboard and Controller columns with their headings in the group row, "—" only in the Controller column of a row that has a key; g2-3-plugins-window.png: list about 0.28 of the width, bullets in all three lists, "Where it is" on one line), `plugins/elite-dangerous/ui/*.qml`, `qml/WindowPlugins.qml`, `qml/FoldingList.qml`, the two tests.

Line numbers are today's files. "Main" = `plugins/elite-dangerous/ui/Main.qml` (1812 lines). Things I could not verify are marked (unverified).

Two facts that shape everything:

1. The Elite window does **not** use `FoldingList`. Main has its own `ListView` with `section.delegate` (Main:1134-1206) as the group heading and `delegate` (1208-1285) as the row. "FoldingList header" in the brief means that section delegate (1148-1206). `FoldingList.qml` needs no change for this batch.
2. The bridge has no `openPath` and no `pickFile` today (grep: not in `native/crates/app/src/plugin_host/`). Items 2 and 13 need them added by the bridge owner (contract below). The bridge has `devices`, `modes`, `findUses`, `goToBinding`, `applyFiles`, `undoFiles`, `call`.

## Contract the QML relies on (plugin answers and bridge calls to add; Rust side is not in this study)

| Name | Kind | Shape | Used by item |
|---|---|---|---|
| `list_commands` row `bound[]` | plugin, extend | each `{text, control, kind: "key"\|"controller", device?}`; per command `keyboard: {text, possible}` and `controller: {text, possible}` already worked out by the plugin (the combination text "vJoy 1 · Button 4 + Button 12" built there, the device named once). "possible" comes from the command's shape in Elite's file. The QML only shows them: text if bound, "—" if possible and not bound, blank if not possible | 1, 7 |
| `areas` reply | plugin, extend | `{id, count, unbound}` | 7 |
| `hardware` | plugin, extend | answered for every keybinds (today imported only): `devices: [{key, name, commands, kind, plugged, swap, default}]`; `default` = what Reset to Default sets (own: the same device; imported: your same model, else `{empty:true}`) | 5, 12 |
| `hardware_plan` | plugin, new | `{keybinds, changes:[{key, swap}]}` -> `{ok, warnings:[text], summary:text, plan}` (the check) | 12 |
| `missing_devices` | plugin, new | `{keybinds}` (+ `devices` via `_needsDevices`) -> `{missing:[{name, commands}], log:[{plain, raw}]}` | 8 |
| `snapshots`, `snapshot_restore` | plugin, new | list `[{id, when, file, reason}]`; restore -> a plan for `plugin.applyFiles` | 9 |
| `conflicts` | plugin, new | `{keybinds}` -> `[{control, users:[{command, name, area, group}]}]` | 10 |
| `settings` / `set_settings` | plugin, extend | add `watch` (default true), `lastTab`, `detectedGame` exists, `gameFound`. Needs a "save only" path: today `set_settings` reloads everything (Main:175-181) | 4, 9 |
| `plugin.openPath(path)` | bridge, new | returns `{ok, text}` JSON; opens in Explorer; refuses a path that doesn't exist | 2 |
| `plugin.pathExists(path)` | bridge, new (small) | bool; lets the button be disabled when the folder is missing (the user's answer to 2) | 2 |
| `plugin.pickFile(optionsJson)` | bridge, new | options `{title, filter}`; reply as a signal `filePicked(path)` ("" = cancelled), the dialog can't block QML (unverified how the host would show it) | 13 |
| signals on `plugin` | bridge, new | `folderChanged(path)` (items 9, 15), `devicesChanged()` (items 8, 16) next to `profileChanged` (Main:145) | 8, 9 |

## Item 1: Keyboard / Controller columns

Today: the row (Main:1233-1268) is a `RowLayout` with the name `Label` (fill, preferredWidth 5) and one `Label` (1246-1252) with `_root.rowText(cmd)` (887-895), which for own keybinds is `boundText(cmd)` (897-904, joins `bound[i].text` with ", ").

Change:

- Main:1246-1252: replace the one Label with two: `objectName`-less Labels `Layout.preferredWidth: _root._colKb` and `_root._colCtl`, `Layout.fillWidth: false`, `elide: Text.ElideRight`, a `ToolTip` with the full text when truncated. Text = `cell(cmd, "keyboard")` / `cell(cmd, "controller")`, a new function next to `rowText`: bound text, else `"\u2014"` if `possible`, else `""`.
- Column widths must be identical in the heading and the rows, or they won't line up (the heading starts after a 12dp margin + arrow, the rows after 32dp). So define in the window root `readonly property real _colKb: Math.round(_list.width * 0.24)` and `_colCtl: Math.round(_list.width * 0.30)`; the name Label keeps `fillWidth`. Both the section delegate and the row use the same two numbers. Keep the right-hand trailing slot at one width for both: today the heading has the summary text ("11 commands · 3 mapped", 1180-1184), the row has Mapped / Not offered pills (1253-1267). Give both a trailing `Item` of `Style.dp(110)` so the columns end in the same place (in the picture the "11 commands" summary sits at the right edge).
- Main:1164-1185 (heading `RowLayout`): between the name Label (1173-1179) and the summary Label (1180-1184) add two Labels "Keyboard" and "Controller" (`font.pixelSize: Style.dp(12)`, `color: Style.fgMuted`, same widths). The sticky heading (`CurrentLabelAtStart`) is the same delegate, so it keeps the columns.
- Imported keybinds: `rowText` shows "theirs  →  mine" (888-893). Recommend the same two columns with "theirs → mine" per kind (plugin supplies per kind). If that is too much for step one, show the imported text in the Controller column and blank Keyboard (question for the user, see the end).
- `_matches` (468-476) and `boundText` (Copy Key, Map to Control subtitle at 1336-1337, `_cmdAction` 743) keep working on `bound[]`; keep `boundText`.
- "Nothing bound in Elite" (899) is no longer shown in the row; the Map to Control subtitle (1337) still uses it. Fine.

Tests that read these texts: `test_plugins_window.py:527` `has_text(i, "vJoy 1 Button 5, A")` (exact match, whole text) will fail; it becomes two checks, `has_text(i, "A")` is too weak, so check `"vJoy 1 \u00b7 Button 5"` and the key cell `"A"` (and Landing Gear `"Left Control + L"` at 537 stays, it is a keyboard cell). Add `has_text(items, "Keyboard") and has_text(items, "Controller")`. `fake_hardware` / fixtures may carry the vJoy text (unverified).

## Item 2: Open Folder buttons

- Bindings row: Main:1619-1638, add after "Read Again" (1637):
  `Button { objectName: "eliteOpenBindingsFolder"; text: qsTr("Open Folder"); enabled: path.length > 0 && plugin.pathExists(path); onClicked: _root._openFolder(path) }` with `path = _folderField.text.trim() || _root._settings.bindingsFolder || _root._settings.standardFolder`.
- Game row: Main:1645-1664, add after "Use This Game Folder" (1656-1663): `objectName: "eliteOpenGameFolder"`, `path = _gameField.text.trim() || _root._settings.detectedGame`.
- New function `_openFolder(p)`: `var r = _j(plugin.openPath(p)); if (r.ok === false) _error = r.text`. 
- "Typed or found automatically" is the user's wording, so a typed, not yet applied path opens too. If `plugin.pathExists` is not added, fall back to `enabled: path.length > 0` and an error line when it fails (a deviation from "disabled when the folder doesn't exist"; say so).
- Both rows are already `RowLayout`s with a `fillWidth` field, so room is the only concern (4 buttons on the Bindings row at the 480dp minimum width): let the row wrap by moving buttons into a `Flow` if narrow, or accept the existing minimum width (1200dp default).
- Tests: none read these; add `eliteOpenBindingsFolder`/`eliteOpenGameFolder` to `test_the_elite_window_names_both_folders` (706-717).

## Item 3: Plugins window (`qml/WindowPlugins.qml`)

- Line 254 `SplitView.preferredWidth: Math.round(_split.width * 0.42)` -> `0.28`. Line 255 minimum stays (`Math.min(Style.dp(280), _split.width * 0.4)`), maybe 240dp. The right pane (400-404) already `fillWidth`. The picture's list is about 0.28 of the window.
- List rows: the name Label (337-344) is `elide: ElideRight`, one line; at 0.28 of 980dp (about 275dp) "Elite Dangerous: Commands" plus the On pill may cut. Let the name wrap (`wrapMode: Text.Wrap`, `maximumLineCount: 2`, drop `elide`); the row height already follows `_rowText.implicitHeight` (311). The picture shows it on one line at its size.
- Bullets: replace `TextCard` for "What it can do" (494-498), "Files it reads" (511-515), "It can change" (529-533) with a new inline `component BulletCard: Rectangle` next to `TextCard` (215-229): `property var lines: []`, `readonly property string text: lines.join("\n")` (so `named(items,"pluginCan")["text"]` in the test keeps working: `TextCard` exposes `text` the same way, unverified how the harness collects it, but the mechanism is the same: a declared property on the objectName'd item), a `ColumnLayout` with a `Repeater` over `lines`, each a `RowLayout`: a "\u2022" Label (`Layout.alignment: Qt.AlignTop`, fixed width) and a wrapping Label (`fillWidth`, `textFormat: PlainText`). Wrapped lines then hang under the text, which a "- " prefix on one joined Label would not do. `lines: _win.picked ? _win.lines(_win.picked.can) : []`. Keep objectNames `pluginCan`, `pluginReads`, `pluginWrites`. Keep `TextCard` for "Where it is".
- "Where it is" one line (picture: `folder · elite_dangerous.dll · Comes with the program`): change 550-554 to `folder + " · " + fileName(dllFile) + (shipped ? " · Comes with the program" : "")`. `dllFile` may be a full path (the Enable question calls it "File:" with a full path, 140), so show only its base name: `dllFile.split(/[\\/]/).pop()` (unverified: check what `PluginsModel.dllFile` holds). Today it is two lines, "(Comes with the program)" in parentheses.
- All four sections visible at the default size: the default is 980x620dp (38-39). Estimate of the details at 620dp: title/description about 120dp, three bullet sections about 190 + 130 + 70, Where about 70, section spacing 4 x 18, button bar about 60 = about 710dp, which is over 620. Do all of: `defaultHeight` -> `Style.fitHeight(Style.dp(760), Screen)` (39; only applies the first time, a saved size wins), `_details` spacing 18 -> 12 (424), card paddings stay. The picture was taken at a larger window, so "all four visible at that size" holds at the picture's size; at 620dp it needs the three changes above. (Estimate, not measured.)
- Tests: `test_the_details_are_one_box_a_section_with_wrapped_text` (615-638) reads `pluginCan/Reads/Writes/Where` `text`, asserts no "…", `"Bindings" in pluginWrites text`. Still passes if `text` is the newline join. Update its docstring (bullets). The guard `plugins_window_has_settings_button_and_one_action_list` (`plugins_qml_guard.rs:309-330`) checks `Settings`, `_actions`, `Open Plugin's Folder`, `plugins.openFolder(`, and `!win.contains("LibraryCard {")`: unaffected (do not use LibraryCard for bullets). Add a guard line: `win.contains("BulletCard")`.

## Item 4: open tab, empty Compare, picker text

**Opens on Compare.** Likely cause (theory, not run): the `TabBar` (Main:1067-1079) has four `TabButton`s from a `Repeater` and one static `TabButton` (Compare, 1078). The static one exists first, so it is index 0 and current; the Repeater then inserts four before it and the bar keeps the *item* current. Fix needing no theory: set `currentIndex` explicitly after the tabs exist.

Plan:
- Add `property int _startTab: 0` and in `Component.onCompleted` (446) after `reloadAll()`: `_tabs.currentIndex = _startTab`. To avoid the order problem altogether, build all tabs in one Repeater: `model: _root.areas.concat([{id:"compare", name: qsTr("Compare")}, {id:"conflicts", name: qsTr("Conflicts")}])` (keeps `eliteCompareTab` by `objectName: modelData.id === "compare" ? "eliteCompareTab" : ""`; test uses neither name today).
- Remembered tab: General the first time, then the last commands tab. Store `lastTab` in the plugin settings (answer of `settings`, saved through a "save only" call, not `set_settings`, which clears and reloads at Main:175-181). `onCurrentIndexChanged: if (currentIndex < 4) ask("set_ui", {lastTab: areas[currentIndex].id}, "set_ui")` and in the `settings` handler (171-174) set `_startTab` from `r.lastTab` once. Never save 4 or 5 (Compare, Conflicts): "never Compare" then follows.
- Empty Compare: `CompareView.qml:84-88` is a fixed text. Add `property string emptyText: qsTr("There's no difference between them.")` and use it. In Main:1101-1109 pass `emptyText`: fewer than two keybinds in `_kb.items` -> "Import keybinds to compare them with yours."; none picked (`_compareWith` empty) -> "Pick keybinds to compare with yours."; otherwise the "no difference" text.
- Stop auto-picking: `_loadCompare` (368-378) picks the first other keybinds when `_compareWith` is empty (371-374), which hides "nothing picked". Remove that loop (it leaves `_compare = null`). Give `_withBox` (1085-1094) `currentIndex: -1` binding to the index of `_compareWith` in its model and `displayText: currentIndex < 0 ? qsTr("Pick keybinds") : currentText`. Clear `_compareWith` in `_switchKeybinds` (348-358) since the model changes with `_kbId`.
- Picker text cut (`_kbBox`, 972-983, `Layout.preferredWidth: Style.dp(300)`): use `Layout.preferredWidth` = widest entry via a `TextMetrics` over the model (plus the indicator and padding, about 48dp), `Layout.minimumWidth: Style.dp(300)`, `Layout.maximumWidth: _root.width * 0.6`; and `ToolTip.visible: hovered && contentItem.truncated` (check, `contentItem` of a ComboBox is a text field/Text, unverified) `ToolTip.text: currentText`. The "Active in Elite" label (1001-1012) is `fillWidth` and must shrink first (it also goes away mostly: item 6). The popup list should also show full names: `popup.width: Math.max(width, widest)` (unverified, Qt popup property).
- Tests: none read the Compare texts or `_kbBox`. Add to the test file: the window opens on General (`Ship 12` tab not current; read the `General` tab's `checked`/the list shows General's groups), and the empty texts.

## Items 5 and 12: one Hardware section with Reset to Default and Apply

Today: `HardwareSection.qml` (title "Their hardware", 59-63) is in Main:1037-1046 with `visible: _root._imported()`; the plugin `hardware` is asked only for imported keybinds (Main:301, 356, 221). Immediate swap: `swapChosen` -> `set_hardware`.

Main changes:
- 1037-1046: remove `visible: _root._imported()` (HardwareSection hides itself when `devices` is empty, line 30). Pass `own: !_root._imported()`.
- Drop the `_imported()` condition on the three `ask("hardware", ...)` calls (301, 356; the one at 221 is already unconditional). Keep `_loadMyDevices()` (360-366) running at the same times; add a refresh on the new `devicesChanged` signal (plugged state in the drop-down).
- New state: `property var _hwPicks: ({})` (key -> swap, own keybinds only), cleared in `_switchKeybinds`.
- Imported: `onSwapChosen` as today (immediate `set_hardware`, the choice is kept for Make Active).
- Own: `onSwapChosen` only stores into `_hwPicks`. New `onResetRequested`: `_hwPicks = ({})`. New `onApplyRequested`: `ask("hardware_plan", {keybinds:_kbId, changes: picksAsList}, "hwplan")`. New `_handle` branch `kind === "hwplan"`: if `r.warnings.length` show them in an amber `LibraryWarnings` next to the section with an "Apply Anyway" step; else `if (_applyPlan(r.plan, qsTr("Moved %1.").arg(r.summary)))` then the same reload as the `rebindplan` branch (230-239): `_lists = ({}); _hwPicks = ({}); ask("hardware"...); loadArea(); refreshLinks()`. `_applyPlan` (400-410) already writes with backup through `plugin.applyFiles`, sets `_lastUndo = "files"` and enables "Undo in Elite" (`_filesUndo`, 995-1000). History is the host's.
- Own keybinds that are not the active ones: `startRebind` (657-662) refuses with "Make these active first". Apply should do the same (`_kbItem().active`), with its own text. Question below.
- Profile running does not matter (this writes Elite's files, not the profile).

HardwareSection.qml changes (122 lines):
- Heading (59-63): "Hardware", help rewritten: "The devices these keybinds use. Each line's drop-down starts with the device itself (or your matching device for imported keybinds). Pick another and every command that uses it moves to it, button for button. Choose Nothing to leave those commands empty."
- New properties `own: false`, `picks: ({})`; signals `resetRequested()`, `applyRequested()`; keep `swapChosen`.
- `_indexOf(swap)` (44-54): use `picks[key] || line.swap`. Drop-down choices (56-57): Nothing + my devices, plus the line's own `default` device when it is not in `myDevices` (a stick that is not plugged in must still be shown as the default: "Name (not plugged in)").
- `displayText` (106) never shows "Choose one of yours" for own keybinds because every row has a default; keep it for imported lines whose default is Nothing and not chosen.
- Footer row (new, visible when `own`): `Button { objectName: "eliteHardwareReset"; text: qsTr("Reset to Default"); enabled: dirty }` and `Button { objectName: "eliteHardwareApply"; text: qsTr("Apply"); enabled: dirty }`, `dirty` = any pick differs from `default`. Per the user, Reset comes before Apply ("a reset to default setting before the save").
- Keep `_noSwap` kinds (keyboard, mouse, vjoy show their note, 33-41) and objectNames `eliteHardware`, `eliteHardwareRow_N`, `eliteHardwareSwap_N` (no test uses them today). Add `eliteHardwareReset`, `eliteHardwareApply`.

Guard: `HardwareSection` is in `ELITE_PIECES` (`plugins_qml_guard.rs:203-209`); new text/imports stay inside `PLUGIN_IMPORTS`. No test reads "Their hardware".

## Item 6: header

- Remove the path Label (Main:939-944).
- Move the chip: cut `StatePill { objectName: "eliteFolderChip" ... }` (933-938) and put it at the start of the Bindings folder field row (1619-1622, before `_folderField`), `visible: _root._readKnown` unchanged. The header `RowLayout` (924-950) keeps "Elite Dangerous" and "Working…"; add `Item { Layout.fillWidth: true }` after the title so "Working…" stays right (the removed Label was the filler).
- "Active in Elite: ..." (1001-1012): `visible` only when `_root._kb.active` is set and `_root._kb.active !== _root._kbId`; keep it as the `fillWidth` Label, so the row keeps its filler, or add a filler `Item`.
- Test impact: `chip_text`/`eliteFolderChip` tests (398-425, 664-703) read by objectName: no change. **Break risk:** `set_elite_folder` (415-419) checks `has_text(rig.read(ELITE_WINDOW), str(rig.elite))`, an exact text on any item; today the header path Label satisfies it. After the change only the `_folderField` text holds the path. If the harness reports a TextField's `text` this still passes (unverified): otherwise change it to `named(items,"eliteFolderField")["text"] == str(rig.elite)`. Add a test that the header has no path and the chip is in the Bindings folder row (position: its y is greater than the Keybinds bar's).

## Item 7: Not bound

- Add `property bool _notBound: false`. In the Find row (1114-1123) between the TextField and "Open All": `CheckBox { objectName: "eliteNotBound"; text: _root._notBoundText(); checked: _root._notBound; onToggled: { _root._notBound = checked; _root.rebuild() } }`.
- `rebuild()` (478-539), inside the command loop (492-498): `if (_matches(...) && (!_notBound || _isUnbound(c))) cmds.push(c)`, where `_isUnbound(c)` is `c.theirs !== undefined ? !c.theirs : !(c.bound || []).length`. `mapped`/`toDo` counts stay over all commands. With the filter on and a search/filter active, groups open like a search does (`q.length` branch at 503): use `q.length || _notBound`. Group summary (514-516): append "· N not bound" when `_notBound`.
- Counts per tab: the other tabs' lists are not loaded until opened, so per-tab numbers must come from the plugin (`areas` reply, `unbound`; `_areaCounts` is built at 182-188 from `r[i].count`). Proposal: tab text stays "Ship 12" (the tests match that exact text: `has_text(i, "Ship 12")`, 518, 549, 672, 690), the tick box shows the current tab's count ("Not bound 3"), and when the box is ticked each tab shows its not-bound number instead (`modelData.name + "  " + (_notBound ? unbound : count)`). Needs the user's OK that this is what "counts per tab" means.
- Empty state text (1287-1295): with the box on and nothing left: "Every command here has something bound."
- Word check: the program's glossary (claude/glossary.md line 10) lists "Not bound" among words *not* to use for an input with no actions. This is about Elite's commands and the user's own words, so keep "Not bound", but say so.
- Tests: none yet; add one (tick the box on the fake folder, only commands with nothing bound remain).

## Item 8: missing devices line

- Where: top `ColumnLayout` (Main:919-1047), directly under `LibraryWarnings eliteErrors` (951-957), before the note (958-964).
- New piece `MissingDevices.qml` (Rectangle, amber border like `InUseBox`, same look): icon + `Label` "N devices these keybinds use are not plugged in: A, B" + `Button { objectName: "eliteMissingDetails"; text: qsTr("Details…") }`; `visible: missing.length > 0 || log.length > 0` (a log with errors but no missing device still shows, "Elite reported problems loading your keybinds").
- Details…: a `Popup` in Main like `_findUses` (1740-1799): `objectName: "eliteMissingPopup"`, modal, Esc closes. Two parts: "Not plugged in" (device name, how many commands use it) and "What Elite said" (the plain-words lines from BindingLoadingErrors.log, raw text in a tooltip), plus a one-line explanation that Elite skips a keybinds file it can't fully load, which is why binds "vanish". `EscapeCloses` (41) must also stop while this popup is open: add `&& !_missingPopup.opened`.
- Data: `ask("missing_devices", {keybinds:_kbId}, "missing")`, added to `_needsDevices` (105-106) because it needs the plugged-in list; call it in `reloadAll` (288-302), `_switchKeybinds`, `set_hardware`, after Apply, and on the new `devicesChanged`/`profileChanged` signals (Connections 127-146).
- Tests: add objectNames `eliteMissingDetails`; fake rig: unplug is hard to fake (unverified; `fake_hardware.py` exists); a Rust test on the plugin method is the reliable proof. Guard: add `MissingDevices` to `ELITE_PIECES`.

## Item 9: watch Elite's keybinds, Snapshots

- Setting: a `CheckBox { objectName: "eliteWatch"; text: qsTr("Watch Elite's keybinds in the background") }` plus `HelpMark` in the "Elite's Bindings folder" section, below the folder row (after Main:1638), `checked: _root._settings.watch !== false` (on by default), `onToggled: ask("set_ui", {watch: checked}, "set_ui")` (a save-only call, not `set_settings`, which reloads, 175-181). Help text: "When Elite saves its keybinds, Gremlin reads them again, even with this window closed. If a file changes outside Gremlin, a snapshot of the old one is kept first."
- Reaction while the window is open: new `Connections` entry `function onFolderChanged(path)`: `if (_root._pressFor === "" && !_rebindCmd) { _note = qsTr("Elite saved its keybinds. Read again."); reloadAll() }`. `reloadAll()` clears the list and the selection (305-313); better a quiet variant that keeps `_openMap` and the Find text (those are kept already) and the picked command: re-pick by `_sel.id` after the list loads. (The close-window case is the plugin's job in Rust.)
- Snapshots section: new section "Snapshots" between the folders (1610-1671) and "Changed in Elite" (1673), `SectionHeading` + help ("Copies of Elite's keybinds files from before they changed outside Gremlin. Restore puts one back, with a backup of what is there now."). New piece `SnapshotList.qml`: `Repeater` of rows `when file reason`, `Button { objectName: "eliteSnapshotRestore_" + index; text: qsTr("Restore") }`, `EmptyState`-like text "No snapshots yet.", at most the last 10 shown with a scroll. Restore: `ask("snapshot_restore", {id}, "snapshotplan")` then `_applyPlan(r, qsTr("Restored %1."))` (writes with backup, Undo works) and the reload as in `rebindplan`. Disabled when the profile is running? Not needed (files only). Disabled/refused if the file is the active keybinds and Elite is running (plugin decides, text via `_error`).
- Load: `ask("snapshots", {}, "snapshots")` in `reloadAll`, and after `folderChanged`.
- Tests: guard `ELITE_PIECES` gets `SnapshotList`; UI test for the setting's default (checked) and the section's presence; the watcher itself is a Rust/integration test (not QML).

## Item 10: Conflicts tab

- Tab: add `TabButton { objectName: "eliteConflictsTab"; text: qsTr("Conflicts") + (count ? "  " + count : "") }` after Compare (Main:1078): Compare stays index 4 so `_compareTab` (52) and `area`/`areaName` (`Math.min(currentIndex, 3)`, 51 and 1728) keep working; Conflicts is index 5. Add `readonly property bool _conflictsTab: _tabs.currentIndex === 5` and `readonly property bool _commandsTab: _tabs.currentIndex < 4`. Change the Find row (1111) and the list box (1126) from `!_root._compareTab` to `_root._commandsTab`, so neither shows on Conflicts. The "Compare with" row (1081) stays Compare-only.
- New piece `ConflictsView.qml` placed beside `CompareView` (1101-1109), `visible: _root._conflictsTab`, `Layout.preferredHeight: Style.dp(520)`. Rows from the `conflicts` answer: the control text ("vJoy 1 · Button 5"), the commands that share it with their area ("Landing Gear (Ship), Cargo Scoop (Ship)"), and per row `Button { text: qsTr("Go to") }` per command plus the quick fixes. Signals `goTo(command)`, `change(command)`, `clear(command)`.
- Quick fixes: the repo has no written list (grep found none), so I propose the minimum from what the window already does: **Change <command>** = `startRebind(cmd)` (657-666; press a new control, `in_use` check, `rebind_plan`, same flow as the right-click menu, so Undo and the In Use box already work) and **Clear <command>** (new plugin plan: leave that command's slot empty; written with `_applyPlan`). Confirm the list with the user.
- Go to: new `goToCommand(areaId, commandId)` in Main: set `_tabs.currentIndex` to the area's index, remember `_pendingGoto`, and at the end of `rebuild()` (after 538) finish it: open the group (`_openMap[key] = true`), `pick(json, group)` (559-565), `_list.positionViewAtIndex(i, ListView.Center)`. Today nothing scrolls the list, so this is new.
- Load: `ask("conflicts", _kbArgs({}), "conflicts")` in `reloadAll`, `_switchKeybinds`, after `rebindplan` (230-239), after Apply (item 12) and on map/update when a binding changes the keybinds file. `_clearRead()` (305-313) clears `_conflicts`. The tab label's count needs it loaded at start.
- Tests: new objectNames; the fake folder must have a shared control to prove it (fixture check, unverified). Guard: `ConflictsView` in `ELITE_PIECES`.

## Item 13: Import Keybinds… with `plugin.pickFile`

- Main:984-988: `onClicked` -> `plugin.pickFile(JSON.stringify({title: qsTr("Import Keybinds"), filter: qsTr("Elite keybinds (*.binds)")}))`; a `Connections` handler `function onFilePicked(path) { if (path.length) _root.importKeybinds(path) }`.
- `importKeybinds()` (380-383) takes `path`: `ask("import_keybinds", {path: path}, "import")`.
- Delete the typed-path row (1014-1034: `_importPath`, `eliteImportPath`, `eliteImportDo`, Cancel), the property `_importOpen` (69) and its uses in the `import` branch (211-212). No test or other file references `eliteImportPath`/`eliteImportDo` (grep of test/, native/, claude/ found none).
- Tests: none read the Import button today. Add one only if the host's picker can be driven by the harness (unverified); otherwise a Rust test on `pickFile`.

## Tests and guards that read these texts or objectNames

`test/parity_ui/test_plugins_window.py` (779 lines; `has_text` is an exact whole-text match, `harness.py:151`):

| Lines | Reads | Affected by |
|---|---|---|
| 398-425 `chip_text`, `set_elite_folder` | `eliteFolderChip` text; **the path as a text** (416-418) | 6 (path text leaves the header; see item 6) |
| 402-412 `use_folder` | `eliteFolderField`, `eliteUseBindingsFolder` | 2 (new buttons beside them; objectNames kept) |
| 428-441 `open_ship_tab` | the tab text starting with "Ship" | 4, 7, 10 (tabs; a label like "Ship 3 not bound" would still match startswith) |
| 444-471 `pick_command`, 447/534/675 | `eliteFind`, row text == COMMAND, "Pick a command in the list.", `elitePressControl` | 1 (row cells: name Label text unchanged), 7 |
| 518, 549, 672, 690, 699 | exact "Ship 12", "On Foot 1" | 7 (do not change tab labels when the box is off) |
| 527 | `"vJoy 1 Button 5, A"` | **1: fails, rewrite** |
| 531-532 | "Flight Rotation", "Other", "2 commands" | 1 (group summary text: keep "N commands" as its own Label) |
| 537 | "Left Control + L" | 1 (keyboard cell; unchanged text) |
| 550 | "Something went wrong" absent | none |
| 607 | "Mapped" pill | none |
| 615-638 | `pluginCan/Reads/Writes/Where` `text`, "It can change" | 3 (BulletCard must expose `text`) |
| 641-661 | the plugin right-click menu rows | none |
| 664-703 | chip text, "Bindings Not Found", counts | 6, 7 |
| 706-717 | `eliteGameFolderField`, `eliteUseGameFolder`, `eliteUseBindingsFolder`, "Elite's Bindings folder", "Game folder", no "Elite folder" | 2, 6 |
| 720-744 | `elitePressControl` text, `elitePressPopup`, "Esc to cancel" | none |
| 750-760 | `eliteCheck_0` | none |
| 313-345 | `libraryButton_on/open/off`, `pluginState_*`, `pluginName` | 3 (names kept) |

`native/crates/app/tests/plugins_qml_guard.rs`:
- `help_mark_is_the_only_question_mark` (45-87): scans all QML under qml/, theme/, plugins/ for a `"?"` literal. New code must not write "?" in a string (use `HelpMark`). Note the new empty texts and tooltips.
- `elite_pieces_import_only_what_a_plugin_window_may_and_stand_alone` (220-251) and `ELITE_PIECES` (203-209, 5 names): add `MissingDevices`, `SnapshotList`, `ConflictsView` (3 new files); each may import only `PLUGIN_IMPORTS` (QtQuick, Controls, Layouts, Gremlin.Shared, Gremlin.Menus) or `Gremlin.Style`, must not name `backend`/`uiState`/`signal.`/etc., and its first `{` line must not be its own type name.
- `elite_window_files_never_use_program_objects` (253-273): every `.qml` in the folder, including Main; `plugin.` calls are fine.
- `press_popup_closes_on_escape_and_menu_uses_the_shared_one` (275-307): `CommandMenu` rows list; only matters if a menu row is added (not planned).
- `plugins_window_has_settings_button_and_one_action_list` (309-330): see item 3.
- `shared_module_lists_the_contract_pieces_and_they_stand_alone` (145-190): `SHARED` is exactly 14 names. Do not add a shared piece (this batch adds none: the bullets are an inline component and the new Elite pieces are in the plugin folder).

Other readers (not opened): `test/unit/test_package_manifest.py` (package file list: new `.qml` files in `plugins/elite-dangerous/ui/` may need listing, unverified), `native/crates/app/tests/window_audit.rs` (window audit, only if a new window command is added; none planned).

## Questions the user's answers leave open

1. Imported keybinds in the two columns: "theirs -> mine" per column (my recommendation), or leave imported rows as today?
2. "Counts per tab" for Not bound: my proposal is that the tick box shows the current tab's count and the tabs show their not-bound numbers while it is ticked. OK?
3. Conflicts quick fixes: Change <command> (the press flow that Rebind already has) and Clear <command>. Any others?
4. Apply on own keybinds that are not the active ones: refuse like Rebind ("Make these active first"), or write that file anyway?
5. Apply with a warning from the check (e.g. two sticks to one): block, or an "Apply Anyway" second step?
6. Open Folder on a missing folder: disabled (needs `plugin.pathExists`) or an error line.

## Size

Main.qml about +260/-70 lines, `WindowPlugins.qml` about +45/-25, `HardwareSection.qml` about +60, `CompareView.qml` +3, three new pieces (about 70-120 lines each), guard +3 names, test file: 1 rewrite (527), about 8 new tests. Split by file for agents: Main.qml is one owner (items 1, 2, 4, 6, 7, 9, 10, 13 all edit it); WindowPlugins.qml (3), HardwareSection.qml (5/12), and the three new pieces can run in parallel to a written contract, with Main wiring last.
