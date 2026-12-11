# GAP07: gap audit of page 07 (Device Mapping Editor), 2026-12-11

Section 10 gaps still marked open, each checked against today's code. Closed gaps (struck through, "Fixed", "closed", "done") were skipped. BM41 and to-do 45 were closed earlier today by the lead.

Counts: VALID 18, FIXED 6, STALE 3, USER 10, UNPROVEN 0 (37 gaps). Lead decisions applied: G50 waits for the user; G23 closed after test-plan.md row BM-F07..08 was marked superseded.

### 07 G7 — Delete Device during an edit asks Save
Verdict: FIXED
Proof: `qml/Main.qml:1079-1086` `closeDeletedDevice` sets `map._allowClose = true; map.close()` ("Save would write the deleted device's module file again (07 Q7)") and shows a "Device Deleted" note; 31861922 Catch-up batch 2; test_batch2_B1.py drives `closeDeletedDevice`.

### 07 G8 — three writers of the device photo
Verdict: VALID
Proof: `gremlin/ui/module_model.py:1879`, `:3144` `store.set_device_photo(doc, ...)` (Module Setup, Logical Device card); `gremlin/ui/device_pack.py:1596` `_merge_background` returns the pack's `in_bg`; the Device Mapping Editor saves `nodes` itself. RB1 still CONFIRMED.

### 07 G9 — Undo for print area and guides not re-checked
Verdict: FIXED
Proof: `qml/VkbRigEditor.qml:1002-1006` `snapJson()` holds `{ nodes, printArea, guidesX: rulerGuidesX, guidesY: rulerGuidesY }` (07 S57). The photo menu is gone with the planes.

### 07 G12 — two producers of control labels, second mode inheritance
Verdict: VALID
Proof: `gremlin/ui/hardware_profile.py:687` `def _output_labels(item)`, `:716` `def _label_for(...)` (used at `:732`, `:816`); `gremlin/ui/device_map_labels.py:143` `action_labels` with its own `_parent_chain` (`:71-81`).

### 07 G13 — page size in several places, never read on load
Verdict: VALID
Proof: `qml/VkbRigEditor.qml:171-172` `worldPageW: 32000` / `worldPageH: 18000`; `gremlin/ui/hardware_profile.py:40` `PAGE_SIZE = {"page": 32000, "pageW": 32000, "pageH": 18000, "photoWell": 0.75}`; `gremlin/modules/store.py:1429-1430` `PAGE_W = 32000`, `PAGE_H = 18000`.

### 07 G14 — private helpers of registry, input_pairing, module_model
Verdict: FIXED
Proof: RB7 FIXED (MAPCHK 2026-10-12); grep of `hardware_profile.py` and `device_map_labels.py` for `registry._`, `input_pairing._`, `module_model._`, `import _`: no hits.

### 07 G21 — chips for controls the device lacks after a copy or template
Verdict: FIXED
Proof: `qml/DialogDeviceMappingEditor.qml:2835` `lackingChips`, `:2871-2879` `copyNotes` ("N chips are for controls this device does not have."); 8599bcf0; test_stage1_device_mapping_editor.py::test_copy_says_how_many_chips_the_device_lacks.

### 07 G22 — stale tracker note AU-64
Verdict: STALE
Proof: the tracker was archived 2026-11-21; `_module_slug` is not in `hardware_profile.py`; no stock photos (`hardware_profile.py:2413-2414`); the Device Pack's suggested file name is named after the device on purpose (`qml/DialogDevicePack.qml:494`).

### 07 G23 — stale test-plan rows
Verdict: FIXED (lead decision: this agent marked `claude/test-plan.md:229` BM-F07..08 superseded by the background planes)
Proof: BM-X1, S-22, S-24, BMAP2-4/12/15 are now marked Removed/Resolved/SUPERSEDED in `claude/test-plan.md`, but `claude/test-plan.md:229` BM-F07..08 still tests "Photo → Choose Photo… and Clear Photo", which no longer exist in `qml/` (only a comment in `qml/StatusPage.qml:719`).

### 07 G29 — golden harness still sets a photo override
Verdict: VALID
Proof: `test/unit/rig_editor_harness.py:149` `function setPhotoUrl(url) { _face.photoOverride = url }`; `qml/VkbRigFace.qml:19` `property string photoOverride: ""`, `:233`. (The gap's `:1831` reference no longer matches; only line 149 sets it.)

### 07 G33 — Leader menu lacks Convert / Delete Spine; Done Editing Group
Verdict: VALID
Proof: `qml/rig_commands.js:284-292` Leader has only Add Straight / Add Curved Spine and Clear All Spines; Convert Spine and Delete Spine only at `qml/rig_menu.js:430`, `:439`; `rig_commands.js:274` `_c("doneGroup", "Arrange", "", "Done Editing Group")`. Ticks done (`:202` `CHECKABLE`).

### 07 G38 — older keys not gated by typing
Verdict: VALID
Proof: `qml/DialogDeviceMappingEditor.qml:4611-4613` (Ctrl+L), `:4621` (Ctrl+G), `:4632` (Ctrl+D), `:4689` (Ctrl+B) `enabled: _editorWin.keysHere && (editing)`, no `typingNow`. Whether a focused text field takes each key first is still not tried live.

### 07 G50 — greyed rows never show the ☆
Verdict: USER (lead decision: a live look at the menu bar's greyed rows)
Proof: right-click menu: `theme/Gremlin/Menus/ContextMenu.qml:778-781` the row's `MouseArea` has `hoverEnabled: true` and is not disabled for greyed rows, and the ☆ shows on `_rowArea.containsMouse` (`:797`), so there the claim looks fixed. Menu bar: `qml/DialogDeviceMappingEditor.qml:1436-1449` the ☆ shows on a `HoverHandler` parented to the row; a disabled Qt MenuItem likely gets no hover, but this was not run. Needs a live check of both menus.

### 07 G51 — side-panel widths times Style.dp(1)
Verdict: VALID
Proof: `qml/DialogDeviceMappingEditor.qml:1276` `panelWidth = Number(st.width) * Style.dp(1)`, `:1294` `width: panel.panelWidth / Style.dp(1)`; `qml/Style.qml:190` `return Math.round(x * uiScale / 100)`.

### 07 G52 — band select 4 px in map pixels
Verdict: VALID
Proof: `qml/RigPointerArea.qml:571` `Math.hypot(m.x - ed.bandX0, m.y - ed.bandY0) > 4` (map coordinates) vs `:146-147` move dead zone through `ed.mapToItem(null, ...)`.

### 07 G54 — PS-MATCH not checked on screen
Verdict: USER
Proof: hands-on check on screen at several UI scales.

### 07 G55 — Width / Height link is session only
Verdict: VALID
Proof: `qml/VkbRigEditor.qml:155` `property bool linkSize: true`; only `qml/RigPropsPanel.qml:161` toggles it; nothing in `gremlin/` or the window stores it.

### 07 G56 — link icon not checked on screen
Verdict: USER
Proof: on-screen look.

### 07 G57 — shape round chips skews about its middle
Verdict: VALID
Proof: `qml/rig_transform.js:289` `fixed: !(n.around && n.around.length)`; `:320-322` `if (!st.fixed) return`.

### 07 G58 — turned item in a several-item stretch: no shear
Verdict: VALID
Proof: `qml/rig_grouprot.js:372-373` `n.fw = Math.max(1, it.box.w * sx) / ...`, `n.fh = ... it.box.h * sy ...`, whatever `n.rot`.

### 07 G59 — readout position during drags
Verdict: USER
Proof: on-screen check.

### 07 G60 — crop of a skewed picture ignores skew
Verdict: VALID
Proof: `qml/rig_draw.js:106` `Shapes.cropFromDrag(start, n.rot || 0, Shapes.cropSeen(c0, n.flipH, n.flipV), handle, mx, my, ...)`: no `n.skew`.

### 07 G61 — turned or skewed resize does not snap
Verdict: VALID
Proof: `qml/rig_draw.js:128` `var level = rot === 0 && !k.kx && !k.ky`, `:131-132` `level ? p.x : mx, level ? p.y : my`.

### 07 G62 — pointer shape ignores skew
Verdict: VALID
Proof: `qml/RigPointerArea.qml:714-718` adjusts for `flipH`, `flipV`, then `return sizeCursorFor(base + (n.rot || 0))`; no skew.

### 07 G63 — Alt+drag copy of chips in a table not checked
Verdict: USER
Proof: hands-on check.

### 07 G65 — device background picture not checked on screen
Verdict: USER
Proof: on-screen look at the made picture and every place that shows it.

### 07 G67 — output's device-photo.png hidden behind input's
Verdict: STALE
Proof: outputs get no background picture (D-07-BG-COMPOSITE, input modules only; b4f3ff13); test_device_photo_inputs_only.py::test_outputs_and_the_logical_device_get_no_background_picture.

### 07 G68 — lines, paths, text in backgroundArea not tested
Verdict: VALID
Proof: no file in `test/unit/` names `backgroundArea` or `background_area` (grep).

### 07 G69 — background picture at screen scale above 100% not tested
Verdict: VALID
Proof: none of the seven `test/unit/test_device_photo_*.py` sets a screen scale or device pixel ratio (grep for devicePixelRatio, dpr, scale).

### 07 G70 — Module Setup Import Image to a new background picture not tested end to end
Verdict: VALID
Proof: the `keepPhoto` tests (`test/unit/test_planes_store.py:384`, `test_stage1_modules.py`, `test_batch1_module_pages.py`) check the module file only; none uses `DevicePhotoMaker` or `device-photo.png`.

### 07 AU-27 — mirrored Copy Device Map takes two undos
Verdict: FIXED
Proof: `qml/DialogDeviceMappingEditor.qml:2891` start position, `:2916-2917` `e.squashHistSince(startAt)`; test_stage1_device_mapping_editor.py::test_a_mirrored_copy_is_one_undo.

### 07 AU-64 — Device Pack export file name goes by device name
Verdict: STALE
Proof: photo folders closed with G25; the suggested pack file name is named after the device on purpose (`qml/DialogDevicePack.qml:494`).

### 07 SH1 — Plus shape
Verdict: USER
Proof: planned feature (to-do 29).

### 07 SH2 — Radial ring
Verdict: USER
Proof: planned feature (to-do 29).

### 07 SH3 — Named Card shape
Verdict: USER
Proof: planned feature (to-do 29).

### 07 AU-119 — window smokes wait fixed times
Verdict: VALID
Proof: `test/unit/device_mapping_editor_menubar_smoke.py:204` `QtTest.QTest.qWait(150)` after each key, `:675` `qWait(300)`; `stage1_device_mapping_editor_smoke.py:157` `qWait(25)`.

### 07 AU-56 — contents cut off at 200% on a small screen
Verdict: USER
Proof: on hold; hands-on check at 200 % on a small screen.
