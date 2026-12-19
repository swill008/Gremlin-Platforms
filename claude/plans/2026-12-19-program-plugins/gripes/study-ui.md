# UI study: gripes 4, 5, 6, 9, 10, 11 (and the press popup of 8) - Elite window

Read-only study, agent S-UI, 2026-12-19. File: `plugins/elite-dangerous/ui/Main.qml` (1070 lines).
Plugin side: `native/crates/plugin_elite/src/dispatch.rs`. Nothing was changed.

## Facts that matter for several gripes

- `settings` reply (dispatch.rs `settings_reply`, l.176-190): `eliteFolder`, `standardFolder`,
  `found`, `schemesFolder`. `found` is only `folder.is_dir()`. It says nothing about whether the
  files could be read. `set_settings` accepts `eliteFolder` and `schemesFolder` (both must be
  existing folders). So the **Game folder** setting already has a backend key: `schemesFolder`
  (gripe 3 may rename it `gameFolder`; the QML must use whatever name 3 settles on).
- `areas` reply (l.305-321): a whole-call error when Start Preset is missing (`no_start_preset`,
  `no_folder`, `bad_file`; this is the user's "StartPreset.4.start was not found in ..."); when it
  works, an array with `count` and, per area, an optional `problem` text (count 0).
- `list_commands` (l.329) returns the same errors, per area.
- QML `_handle` (l.110-169): on `!reply.ok` it sets `_error` and returns early (l.118-124), so
  `_areaCounts`, `_lists`, `_rows`, `_groupInfo` are never touched on a failed read. This one early
  return is the root of gripes 5 and 6.

## Gripe 4: "Elite's Bindings folder" + new "Game folder" row

- Lines to change:
  - l.987-991: `SectionHeading` text `qsTr("Elite folder")` -> `qsTr("Elite's Bindings folder")`; the
    `help` (l.990) already says "where Elite keeps its keybinds files"; rewrite to name the folder
    (`%LOCALAPPDATA%\Frontier Developments\Elite Dangerous\Options\Bindings`; `standardFolder`
    in the reply already carries it as the placeholder, l.1000).
  - l.729: EmptyState text "Check the Elite folder below." -> "Check Elite's Bindings folder below."
    (pinned by nothing in tests).
  - l.5 (file comment) says "the Elite folder"; l.1006 button "Use This Folder" may stay.
  - l.504-525 header: no name there.
- New **Game folder** row goes in the same `ColumnLayout` (l.984-1011), after the existing
  `RowLayout` (ends l.1010): a second `SectionHeading` (text "Game folder", HelpMark: where Elite is
  installed, used for the game's own presets such as On Foot; Gremlin looks for it itself, set it
  only if it is not found) and a `RowLayout` copy: `TextField { id: _gameField; objectName:
  "eliteGameFolderField"; placeholderText: <found/usual folder or "Found automatically"> }`,
  button "Use This Folder" sending `{ schemesFolder: _gameField.text }` with kind "set_settings",
  enabled when changed. Needs: `_handle` kind "settings" (l.126-128) also sets
  `_gameField.text = r.schemesFolder || ""`. Needs from the plugin (gripe 3 owner): the detected
  game folder in the `settings` reply (e.g. `gameFolderFound`) for the placeholder and a status;
  until then the placeholder is static text.
- Distinct objectNames matter: tests use `eliteFolderField`; keep it for the Bindings field.

## Gripe 5: header chip

- Today: l.510-513 `StatePill { text: _root._settings.found ? "Folder found" : "Folder not
  found"; tone found ? "ok" : "warn" }`; `found` = `is_dir()` only (see above), so a folder that
  exists but has no Start Preset is "Folder found".
- Which reply field tells "the read worked": the `areas` reply being `ok` (no error). Nothing in
  `settings` does. Two options:
  1. QML only (recommended): new property `bool _readOk: false`. In `_handle`, set
     `_readOk = true` in the `kind === "areas"` success branch (l.136-140); set it false in the
     failure path (l.118-124) when `kind === "areas" || kind === "list"`, and false at the start of
     `reloadAll()` / `set_settings` (l.131-135, l.187-196) until the answer arrives. Chip:
     `text: _readOk ? "Folder found" : "Folder not found"`, `tone: _readOk ? "ok" : "warn"`.
     Also while the first read is pending show neither (or keep "warn") to avoid a flash: decide
     with `_pendingCount`.
  2. Plugin side: add `"read": bool` + `"readProblem"` to `settings_reply` (does the Start Preset
     parse). One more dispatch.rs change and test; not needed for the user's words.
- The reason stays in the existing error box (`LibraryWarnings objectName "eliteErrors"`, l.526-530)
  - the user's answer says so.
- Should the chip say the bad folder? Header label l.514-519 shows `_settings.eliteFolder`; keep.

## Gripe 6: stale list and counts after a failed read -> "Bindings Not Found"

- Where old data lives (never cleared on a failed read):
  - `_areaCounts` (l.57), set only at l.137-140 -> tab labels (l.565-566) keep "General 119 ...".
  - `_lists` (l.58): cleared at l.132 / l.188, but `_rows` (l.212, filled by `rebuild()`
    l.239-300) is only rebuilt on a successful list (l.141-146), so the visible rows stay.
  - `_groupInfo` (l.62), `_sel`/`_preview` (Map to Control still shows the old command),
    `_changed` (l.61, "changes" answer).
- Plan: one function `_clearRead()`: `_areaCounts = ({}); _lists = ({}); _groupInfo = ({});
  _rows.clear(); _sel = null; _preview = null; _request = null`. Call it
  (a) in `_handle` failure branch when `kind === "areas" || kind === "list"` (before `return`;
  `ctx` is the area id for "list"), (b) at the top of `reloadAll()` and in the `set_settings`
  branch (replace the bare `_lists = ({})` at l.132) so the old data is gone while the new read is
  pending. Note: a bad `set_settings` (folder missing) is an error reply too (kind "set_settings"):
  there the old folder is still in force, so do not clear for that kind.
- Show "Bindings Not Found": the list's `EmptyState` (l.723-730): add a property
  `_bindingsMissing: false` (true in the failure branch above, false on a successful list) and
  text: `_find.text.length ? "No command matches." : _bindingsMissing ? qsTr("Bindings Not Found")
  : qsTr("No commands found for this area. ...")`. Visible condition already
  `_rows.count === 0 && !_root._working`. Per-area `problem` (areas ok, one area `count 0` with
  `problem`): the list call for that area errors -> same path; optionally show `problem` text under
  the title in the same EmptyState (second Label), keep the user's exact words as the title.
- Tab counts: with `_areaCounts` empty the labels fall back to just the area name (l.565-566 already
  handle undefined/0).

## Gripe 9 (+ press popup of 8): "Press to Bind Control"

- Buttons:
  - l.798-807 Map to Control button (`objectName "elitePressControl"`): `text: _pressFor === "map" ?
    "Cancel" : "Press a control..."` -> `qsTr("Press to Bind Control")`; with a popup there is no
    Cancel state, so the text is fixed. ToolTip (l.805-806) stays.
  - l.972-978 vJoy Order button: `"Press a control on it..."` -> becomes **Check** (gripe 11).
  - l.792-795: the field text `"Press a control now..."` while waiting; remove the waiting branch
    (the popup says it) or keep; if removed, l.460 test line changes.
  - l.854 "Press a control to see what will be added." - plain text, may stay (user's words are about
    the buttons; flag to lead whether to reword to "Bind a control to see ...").
  - l.937 vJoy Order help text "Press a control on each one so Gremlin knows..." -> reword to Check.
  - l.918 tip "Press a control first." (Map button tooltip) - keep or reword with the above.
- The popup: new `Popup` in the window (QtQuick.Controls `Popup`; `DismissibleDialog` is not in
  Gremlin.Shared, only the pieces listed in `theme/Gremlin/Shared/qmldir` are usable): `id:
  _pressPopup; modal: true; anchors.centerIn: Overlay.overlay; closePolicy: Popup.CloseOnEscape`;
  content: Label "Press a control..." (`Style.dp(16)`, bold), a smaller muted Label "Esc to cancel"
  (user words 2026-12-19). Open in `startPress()` (l.338-343), close in `_pressed` (l.350-366,
  first lines, since `_pressFor = ""` is set there), in `onPressRefused` (l.103-106) and in
  `cancelPress()` (l.345-348). `onClosed: if (_pressFor !== "") cancelPress()` so Esc stops the
  wait. Use `_pressFor !== ""` as the single source: `visible: _root._pressFor !== ""` is simplest
  but then Esc must set `_pressFor` via `onClosed`/`onAboutToHide`; prefer explicit
  `open()/close()` plus the `onClosed` guard.
- RISK to verify at build time: the window's `EscapeCloses { host: _root }` (l.38) is a
  `Shortcut(StandardKey.Cancel)` that closes the whole window. With the popup open, Esc must close
  the popup only. The file comment on EscapeCloses says "an open menu or list closes first", but
  that must be tested with this Popup (a modal Popup consumes key events, a Shortcut may still fire
  / be ambiguous). If it closes the window: set `EscapeCloses.enabled: _root._pressFor === ""`
  (Shortcut has `enabled`) - one line.
- Esc and the stick: the program's own listener is a joystick press; the keyboard Esc never reaches
  `onControlPressed`. Fine.
- Also needs: nothing from the plugin (the press is `plugin.pressControl()` / `cancelPress()` /
  `controlPressed` / `pressRefused` / `profileRunning`, all bridge calls already used).

## Gripe 10: StatePill tags

- l.699-705: first `StatePill`: `visible: !!cmd && cmd.offer !== "none"`; text Mapped/"Can map";
  tone ok/soft. Change to `visible: !!_rowItem.cmd && _rowItem.cmd.offer !== "none"
  && !!_root._linkedIds()[_rowItem.cmd.id]`, `text: qsTr("Mapped")`, `tone: "ok"` (drop the
  conditional). l.706-710 "Not offered" (tone muted) and its HelpMark l.711-715 stay as they are.
- Optional tidy: `_linkedIds()` is rebuilt per row twice; hoist `readonly property bool mapped`
  into the delegate (`_rowItem`, l.656-668) and use it in both places.
- Data: none new (`_linked` from `plugin.linkedBindings()`).
- Layout side effect: rows with no pill leave the label column wider (the two labels are fillWidth
  with preferredWidth 5/4, l.684-698), so the bound-text column ends at the right edge: fine.

## Gripe 11: vJoy Order rows

- Lines 949-980 (Repeater delegate RowLayout, `Layout.fillWidth: true`, spacing 12):
  name Label (fixed width 160, l.957-962), "is vJoy device N" Label with `Layout.fillWidth: true`
  (l.963-967; this is what pushes the pill and button to the far right), `StatePill` (l.968-971),
  `Button` (l.972-978).
- Plan: drop `Layout.fillWidth: true` from the second Label; add a trailing `Item { Layout.fillWidth:
  true }` after the button (and the HelpMark) so everything sits on the left. Keep name width 160
  (the "too far apart" gap is the fillWidth column). Order: name, "is vJoy device N", pill, **Check**
  button, `HelpMark { text: qsTr("Move a control that sends to this vJoy device. Gremlin checks it
  matches the order Elite expects.") }` (user-approved text, README row 11). HelpMark is the one
  "?" piece (guard test `plugins_qml_guard.rs` forbids another "?").
- Button text: `qsTr("Check")` always; remove the `Cancel` text switch (l.973-974) because the press
  popup (gripe 9) is the cancel. The click stays `_root.startPress("order:" + index)`; the enabled
  rule `!plugin.profileRunning` (l.975) stays (gripe 7 may change it).
- Press flow: `_pressed` (l.350-366), branch `order:` (l.356-365): reads `idx`, refuses non-vJoy
  with the l.359 text, otherwise sets `devices[idx] = { eliteIndex, vjoy: c.vjoyId, confirmed: true
  }` and calls `set_vjoy_order`. The same popup applies (open in `startPress`, close in
  `_pressed`). The l.359 refusal text and the vJoy-device logic are gripe 7's territory (confirm
  from what Gremlin sends / the profile); do not edit them under 11 - note the dependency: 11 only
  moves the button, relabels it and adds the HelpMark.
- Section help l.937: "Press a control on each one so Gremlin knows which vJoy device Elite means"
  -> "Use Check on each one ...".
- Data: none new (`_order.devices[]` with `eliteIndex`, `vjoy`, `confirmed`).

## Tests that read these strings / objectNames

`test/parity_ui/test_plugins_window.py` (drives the real window through the control API):
- l.389 `named(i, "eliteFolderField")` (gripe 4: keep objectName; add a new one for Game folder).
- l.397 `x.get("text") == "Folder found"` in `set_elite_folder` (gripe 5: still shown after a good
  read, but now only after `areas` succeeds; the wait after "Use This Folder" l.400-410 is fine).
- l.404-409 text "Use This Folder" (button name, keep; with two such buttons after the Game folder
  row `rig.ui.press(ELITE_WINDOW, "Use This Folder")` is ambiguous: give the new one a different
  objectName and have the test press by objectName, or word the second "Use This Game Folder").
- l.451, 458 `elitePressControl` (keep objectName; test waits for `enabled`).
- l.460 `has_text(i, "Press a control now…")` "the press prompt": pinned to the inline field
  text (gripe 9). Update to the popup text "Press a control…" (and "Esc to cancel").
- l.504, 513 `has_text(items, "Can map")` (gripe 10): now must be absent for an unmapped command
  (assert `not has_text(items, "Can map")`) and still offered; l.487 docstring says "Can map".
- l.580 `has_text(i, "Mapped")` after mapping: still valid.
- l.457-... `libraryButton_map`, `eliteFind`: untouched.
- No test mentions "vJoy Order", "Not confirmed", "Press a control on it" or "Elite folder" as a
  string (only docstrings/comments l.24, l.27, l.389).
- Missing tests (new, to add with the build): after a failed folder, `Folder not found` chip and
  "Bindings Not Found" shown and no stale count in the tab labels; popup opens on Press to Bind
  Control and Esc closes only the popup (window stays); Check button text and HelpMark text in the
  vJoy Order rows.

`native/crates/app/tests/plugins_qml_guard.rs` (guards, no string from the Elite window): checks
that only `HelpMark.qml` draws a "?" (scans `qml`, `theme`, `plugins` - Main.qml is covered, so the
new HelpMark must use the shared piece, not a literal "?" label), the qmldir pieces, and that plugin
windows don't use `backend`. A new `Popup` is fine; nothing from the Gremlin.Shared list is needed.
Confirm the guard has no rule against `Popup` in plugin windows when building (grep showed none).

`test/qml/test_qml_pieces.py`, `test/unit/test_package_manifest.py`: no Elite window strings.
`native/crates/plugin_elite/tests/plugin_methods.rs` l.268-287 pins `settings` `found` (true for a
good folder) and `eliteFolder`/`standardFolder`; unaffected if gripe 5 is done QML-only. If a new
`read` field or the game-folder detection is added to `settings`, add assertions there.
`native/crates/plugin_elite/tests/plugin_methods.rs` l.30-42 pins the `areas` reply (`id`, `file`,
`count`, count 0 for a missing area): unaffected.
