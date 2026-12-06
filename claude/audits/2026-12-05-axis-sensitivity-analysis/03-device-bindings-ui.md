# 03 — Device Bindings page: where a "Sensitivity…" item and window fit

Agent BINDUI, 2026-12-05, 19:26–19:29. Read-only study of the code on
branch `feature/steam-controller`, for the plan in
`claude/plans/axis-sensitivity-plan-2.md` and its mock-ups
`claude/plans/axis-sensitivity-mockups/`. VERIFIED means read in the code at
the line given; UNVERIFIED means inferred and not run or not read to the end.

## 1. The input row's right-click menu

- VERIFIED. The menu is built by the shared builder
  `qml/control_menu.js` `standardMenu(page, opts)` (lines 69-154), used by
  all four list pages. The Device Bindings page calls it in
  `qml/DeviceBindingsPage.qml` `_layoutMenuModel()` (lines 705-719), shown
  by `ContextMenu { id: _pageMenu; build: _root._layoutMenuModel }`
  (lines 721-724).
- VERIFIED. Order of the top ("quick") items, `control_menu.js` 83-103:
  Add Action (87) → `quickAfterAdd` hook → Rename (90) →
  `quickBeforeHistory` hook → History (93) → Find uses… (94-95, only when
  the layout has `findQuery`) → Rename Group (group rows only) → `quickEnd`
  hook (102) → **Appearance…** (103, always last, hard-coded). Then the
  sections Row (Clear Name + `rowItems`, 126-131), Group (Group as, Move
  to …, 133-136), Groups (138-145), Order (147-151).
- VERIFIED. Device Bindings fills `quickEnd` with **Module Setup…**
  (`DeviceBindingsPage.qml` 710) and `rowItems` with **Delete actions…**
  (712-717). History is `_openHistory()` (638-647), Rename `_renameRow()`
  (610-614).
- VERIFIED. The right-click reaches the page through
  `qml/ControlTree.qml` 1101-1105 (`parentMenu(key, title, userName,
  groupName, ...)`), stored in `_menuKey/_menuTitle/...` and
  `_openLayoutMenu(true, false, ...)` (`DeviceBindingsPage.qml` 491-497,
  584-588).
- VERIFIED. The row key is `"parent:<kind>:<id>"`
  (`gremlin/ui/control_layout.py` 224-225), so an axis row's `_menuKey`
  holds `":axis:"`. There is no type filter in the shared builder; a page
  limits an item itself. Precedent: the OSC page shows **Send Test Value**
  only on axes with `_menuKey.indexOf(":axis:") >= 0`
  (`qml/OscPage.qml` 990-995).
- VERIFIED. The hooks receive `st` (`control_menu.js` 53-67): `st.onRow`
  is false while the profile runs, `st.many` is true with several rows
  picked. `quickEnd` is also called on a group and on the empty list
  (that is why Module Setup… shows there too).

Where a new item goes:

- a) Plan's place, **after Appearance…** (mock-up 1): not possible with the
  existing hooks, because Appearance… is pushed last by the shared builder
  (`control_menu.js` 103). It needs a new hook in the shared file (for
  example `quickAfterAppearance(st)`), which touches the menu builder of
  all four pages (the other pages simply don't pass it).
- b) No shared-file change: put it in the Device Bindings `quickEnd`, after
  Module Setup… and just before Appearance…:
  `st.onRow && !st.many && _menuKey.indexOf(":axis:") >= 0 ?
  MenuModel.action("Sensitivity…", ...) : null` (UNVERIFIED that the menu
  model drops a `null` in the quick list; the OSC precedent returns a
  filtered array instead, which is safe).
- Gating on `st.onRow` hides it while the profile runs, as Add Action and
  Rename are hidden then (VERIFIED through `state()` 60).

## 2. Precedents: how Module Setup… and Appearance… open

- VERIFIED. **Module Setup…**: `DeviceBindingsPage.openModuleSetup()`
  (111-122) asks the main window (`Window.window`) for the device's Home
  card (`Main._cardForGuid(guid)`, `qml/Main.qml` 573-583) and calls
  `Main.openConfigureModule("source", card)` (907 onward). That keeps one
  window in `Main.configureWin`: the same device raises it (928-934);
  another device closes the open one first, which may ask about unsaved
  changes, and opens the asked one after it closes (935-950). It is created
  with `Qt.createComponent("DialogConfigureModule.qml")` and
  `comp.createObject(_root, {direction, deviceName, deviceGuid,
  moduleModel})` (951-961), so the main window owns it; the window gets
  the device (guid and name), not an input.
- VERIFIED. **Appearance…** is not a window: it sets
  `page.displayOpen = true` (`control_menu.js` 103), which shows the
  page's own side panel `PageAppearance` (a `ListAppearancePanel` in the
  page's `RowLayout`, `DeviceBindingsPage.qml` 520-531,
  `qml/PageAppearance.qml` 24-35).
- VERIFIED. **History** is the closest precedent for a window opened on one
  input: `Helpers.createComponent("DialogHistory.qml", {filter,
  filterLabel})` (`DeviceBindingsPage.qml` 642-646). `qml/helpers.js`
  20-70: one window per QML file; asking again re-applies the properties
  to the open window and raises it; created with no parent and
  `transientParent = null`; destroyed after its close is accepted. The
  input is passed as data (device guid, input type, input id, mode, profile
  path; `historyFilter`, 622-636).
- For a Sensitivity window: it needs the device guid, the input key
  (`parent:axis:<id>`), the input's title and the page's mode (`page.mode`;
  the model's mode is set by `_layout.setMode`, 267/275). With
  `Helpers.createComponent` a second axis re-uses the same window and
  overwrites its properties, so the window must re-read and handle unsaved
  edits itself (UNVERIFIED design consequence); with the Module Setup
  pattern it would be one window per page held by the owner.

## 3. How a binding's actions are shown

- VERIFIED. The child rows under an input are **one row per binding**
  (action sequence), not one per action:
  `gremlin/ui/hardware_layout.py` `_child_rows` 574-596 loops over
  `sequences_for_item` (`gremlin/ui/binding_catalog.py` 138-160). A
  binding with one leaf action shows that action's name and target; a
  binding with several leaves shows **"N actions"** and the targets joined
  with ", " (147-150). Wrappers (root, chain, tempo, **condition**,
  double-tap, smart-toggle, description, reference; 21-30) are walked
  through, not shown: `collect_leaves` 125-135.
- VERIFIED. A Condition's TRUE and FALSE lists are **not shown in the
  list**. They appear only in the action pane's editor: clicking opens
  `ActionPane` (right of the list) with `InputConfiguration` on the pane
  draft (`qml/ActionPane.qml` 310-315), where the Condition's own editor
  `action_plugins/condition/ConditionAction.qml` shows "When the condition
  is TRUE then" with its actions nested below (111-132) and the same for
  FALSE (148-169), each an `ActionNode`.
- VERIFIED. A click on an input row opens the pane on all its bindings
  (`ControlTree.qml` 1116-1119 → `DeviceBindingsPage.qml` 313-320 →
  `openInput` → `ActionPane.openAt(key, -1, ...)`); a click on a binding
  row opens only that binding (`ControlTree.qml` 1120-1121 →
  `openAction(parentKey, seq, ...)`, 105, 508). Right-click on a binding
  row: Open / Delete (`control_menu.js` 169-175, page 727-735).

What mock-up 4 (`4-device-bindings-after-save.png`) gets wrong:

1. It shows three nested rows (Condition, then "Axis Sensitivity ·
   Precision" and "· Normal" indented under it) plus a separate "Map to
   vJoy" row. The list has no nesting below a binding. If Save writes the
   Condition and the outputs into the **same** binding (needed for the
   shaped value to reach Map to vJoy, plan step 3), X Axis gets **one**
   child row: title "3 actions", subtitle the three targets joined with
   ", " (VERIFIED from `sequences_for_item`; the exact target texts depend
   on point 5 of section 6). If it wrote the Condition as a separate binding
   there would be two rows ("2 actions" and "Map to vJoy"), but then the
   value would not carry into the Map to vJoy of the other binding
   (UNVERIFIED; not read in the runtime).
2. The Condition row's subtitle "All · VKBSim … Button 5 · pressed" and the
   "TRUE (Button 5 held) · One end · curvature 60 · output 40 %" lines do
   not exist anywhere in the list code; they would be new row text.
3. The "new" tags are mock-up marks only.
4. The header shows "Profile running: stop it to edit" while new actions
   appear: that cannot happen (section 5), and S19 says live bars are not
   shown while editing is locked (the screenshot it was drawn from shows
   bars and the label together; not checked why — UNVERIFIED).
5. "Bindings [1]" stays on X Axis; after Save it would be [3]
   (section 6).

## 4. Add Action flow

- VERIFIED. Menu **Add Action** → `addAction(_menuKey, _menuTitle)`
  (`DeviceBindingsPage.qml` 709, 107) → `ActionPane.openNew` → `_open`
  (`ActionPane.qml` 156-183; refused while locked, 161; unsaved pane edits
  ask first, S26, 163-170) → `layout.beginNewAction(key)` →
  `ControlLayoutModel._begin_pane(key, -1, True)`
  (`gremlin/ui/control_layout.py` 1390-1422): a library **draft** of the
  input (`profile.library.draft(..., blank=True)`) and an
  `InputItemModel` on its shadow copy (`paneModel`).
- VERIFIED. Inside the pane, the binding header's `ActionSelector`
  (`qml/InputItemBindingConfigurationHeader.qml` 143-152) lists
  `ActionModel.compatibleActions` (`gremlin/ui/action_model.py` 237-…):
  the plugins for the input's type from
  `PluginManager().type_action_map`, root left out, ordered and hidden by
  Options › Actions (S6, S7). **Add Action** there calls
  `actionNode.appendAction(name, "children")` (`action_model.py` 288-311:
  `library.create(name, input type, item=...)`, optional `start_new`,
  `insert_action`), and the Condition's lists use the same call with
  `"true"` / `"false"` (`ConditionAction.qml` 113, 150).
- VERIFIED. Nothing reaches the input until **OK**:
  `commitPane()` (`control_layout.py` 1458-1520) → `_set_sequences` →
  `_apply` = one Undo step "Edit actions of <input>" with before/after
  XML snapshots (`library.snapshot/restore`), then `_rebuild()` and
  `signal.actionsChanged`; the Device Bindings override also emits
  `signal.inputItemChanged(device_index)` (`hardware_layout.py` 841-852).
  An outside change while the pane is open makes OK refuse with
  `DraftOutdated` (1494-1501).

## 5. Editing while the profile runs

- VERIFIED. One rule: `binding_catalog.editing_locked()` =
  `run_scope.running()` (`binding_catalog.py` 236-242), shown to QML as
  `EditLock` (245-…). The page reads it as `editorLocked`
  (`DeviceBindingsPage.qml` 53-55) and passes it to the Find bar (label
  "Profile running: stop it to edit", `qml/ControlFindBar.qml` 136), the
  tree (`locked`, 383: binding-row right-click menu off,
  `ControlTree.qml` 1106) and the pane (515: no open, `ActionPane.qml`
  161; OK hidden and the same label, 334-343). The menu hides row items
  while locked (`control_menu.js` 60-61, 78, 138, 147).
- VERIFIED. The models refuse too: `ControlLayoutModel._refused()` logs
  "Edit refused: the profile is running" and `_apply` / `commitPane`
  return False / -1 (`control_layout.py` 629-640, 1462). The Search/Health
  fixer `gremlin/binding_edit.py` raises "The profile is running: stop it
  to change its bindings." (93-99) and refuses its own Undo (397-400).
- What a Sensitivity window that writes actions must respect (from the
  code above; the window itself is not built):
  1. Hide or disable Save while `EditLock.locked`, and re-check in Python
     (`editing_locked()`), as the page models do — the window can be open
     when Run starts.
  2. Write through the page's `HardwareLayoutModel` (a new slot that runs
     the change inside `_set_sequences` / `_apply`), so it is one Undo step
     on the page's Undo (S127), is refused while running, and announces
     `inputItemChanged`. The page rebuilds on `inputItemChanged`
     (`hardware_layout.py` 498) but is **not** connected to
     `actionsChanged` (VERIFIED: no connection in `hardware_layout.py` or
     `control_layout.py`). `binding_edit.py` keeps its own Undo record
     outside the page's Undo — not a good fit here.
  3. Respect an open action pane on the same input: `canDelete` /
     `_pane_on` (`hardware_layout.py` 778-797, S31) refuse edits there, and
     a direct write would make the pane's OK fail with `DraftOutdated`.
     Tool windows that change bindings call
     `Helpers.closeActionPanes(then)` first (`qml/helpers.js` 96-109;
     used by Auto Mapping Tool, Device Pack, History Restore), which asks
     Discard/Cancel when the pane has changes (`Main.qml` 736-755).
  4. Write in the page's shown mode, and the profile stays unsaved until
     File › Save (S22).

## 6. The row's "Bindings [n]" and target boxes

- VERIFIED. Roles `bindingCount` = `len(leaves)` and `bindingTargets` =
  `binding_targets(leaves)` (`control_layout.py` 832-850), where `leaves`
  = `item_leaves(real)` (`binding_catalog.py` 199-206): every leaf action
  of every binding, wrappers walked through. So **[n] counts actions, not
  bindings**. Drawn in `ControlTree.qml` 846-905 ("Bindings", "[n]", one
  box per target; hidden when n is 0).
- VERIFIED. A box's text is `summarize_action`'s target
  (`binding_catalog.py` 81-122): Map to vJoy → `wiring.dest_label`
  ("vJoy 3 · X Axis"); an action with no branch there falls to
  `action_label or plugin name` (121), which is never empty, so it gets a
  box (`binding_targets` drops only empty targets, 212-216).
- Result for plan 2 precision on (Condition with Axis Sensitivity in TRUE
  and in FALSE, then Map to vJoy, one binding): **Bindings [3]** with
  three boxes, the two Axis Sensitivity boxes reading their label (e.g.
  "Precision", "Normal") or "Axis Sensitivity", then "vJoy 3 · X Axis".
  The Condition itself has no box (a wrapper). Precision off: **[2]**.
  (UNVERIFIED in a run; follows from the code above. Today's Response Curve
  would get a box the same way — not checked in a live profile.)
- VERIFIED. Row details can add "has a condition" (`ControlTree.qml`
  305-306) when Appearance › Row details "has condition" is on
  (`rowHasCondition`), from `scan.condition` (`control_layout.py` 298-299)
  — that is the existing way the row says a Condition is there.
- If the boxes should name only outputs (not shaping actions), that is a
  change to S142 ("one code-style box per target … as the action rows name
  them") and needs the user's answer first.

## 7. Spec statements that bind this feature

Page 05 (`claude/program-map/05-actions-editors.md`):

- S6/S7 (323-324): Add Action list order and hiding; a new Axis Sensitivity
  action joins that list.
- S20 (343): clicking a parent row, child row or Add Action opens the
  pane; parent = all actions, child = that one.
- S21, S22, S24, S25 (344-348): edits change nothing until OK; OK keeps the
  profile unsaved until File › Save; OK with no change makes no Undo step.
- S26 (349): leaving the pane with changes asks Save / Discard / Cancel.
- S31 (354): Delete is hidden and refused for the input open in the pane
  (the same guard a window's write should obey).
- S32 (355), S101 (444): editing locked while running.
- S36 (362): Undo/Redo wait while the pane is open and while running.
- S121 (473): Device Bindings is built on the shared pieces
  (`control_layout.py`, `ActionPane.qml`, `ControlTree.qml`,
  `ControlFindBar.qml`).
- S126 (481): the row menu holds Add Action, History, Delete and Rename —
  **a Sensitivity… item adds to this statement; it needs a spec change
  approved by the user first.**
- S127 (482): one Undo covers OK, Delete and layout changes — a window's
  write should be one more step on it (needs saying in the spec).
- S129 (484) Rename; S125 (479) Appearance per page/device; S131 (486)
  live decoration; S142 (495) Bindings [n] and boxes (section 6).

Page 06: S13 (293) "lock editing … while running, with 'Profile running:
stop it to edit'", S82 (387).

Page 01 (`claude/program-map/01-app-shell.md`): S58a (427, the page's own
controls on the bar under the toolbar); S140 (shared confirm question for
deletes, `qml/confirm.js`); the Find uses… entry point (line 292). No 01
statement names the Device Bindings row menu items (VERIFIED by grep for
"right-click" on page 01; only Home, Search and Health menus are listed).
