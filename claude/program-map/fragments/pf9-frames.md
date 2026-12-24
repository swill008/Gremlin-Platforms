page: 16
section: 2
- `native/crates/core/src/flow/frames.rs` (new, 153 lines; branch pf9/frames; 16 S336-S338, D-16-FRAMES): the one owner of a labelled frame's shape: `Frame` (id, label, world rectangle), `Frame::rect` (two corners in any order, never smaller than `MIN`, a box), `Frame::holds` / `holds_frame` (fully inside, what a drag carries), `next_label` ("Frame", "Frame 2"…), and the profile's `<frames><frame id x y width height>label</frame></frames>` section (`frames_element`, written only when there is a frame; `frames_of`, which leaves out a frame with no id or no whole-number rectangle and keeps the first of an id). `flow.rs` declares it and re-exports `Frame`.

page: 16
section: 2
- `native/crates/core/src/profile_model/frames.rs` (new, 113 lines; branch pf9/frames; 16 S337, S338): the model's frame edits: `frames`, `frame`, `add_frame`, `set_frame_rect` (a move or a resize), `rename_frame` (a blank label refused, `EMPTY_LABEL`), `delete_frame`; each works while the profile is running and notes an edit. Hooks: `Profile::frames` (`profile_xml/mod.rs`), its read (`profile_xml/read.rs`) and write after `<modes>` (`profile_xml/write.rs`), `strip_places` takes the profile's `<frames>` out (`flow/places.rs`), and the one Undo list's change keeps the frames it changed (`profile_model/undo_record.rs`: `ModelChange::frames`, `listed_frames`, the capture, the play and its "changed since" check).

page: 16
section: 2
- `native/crates/ui/src/flow_editor_window/frames.rs` (new, 258 lines; branch pf9/frames; 16 S336-S340): the editor's frames: the chart JSON's `frames` (`chart_frames`: `id`, `label`, `rect`, `inside`) and its bounds grown to hold them (`grow_bounds`), `select_frame`, `add_frame`, `move_frame` (what is fully inside on the chart of everything carried in one Move step, or `alone`), `resize_frame`, `rename_frame`, `delete_frame`, Delete's frames (`delete_selected_frames`). Hooks: `flow_editor_window.rs` (`mod frames`, `Selection::frames`, `selection_json`'s `frames`, `refresh` keeps the selected frames still there, the three box selections clear them), `edits.rs` `delete_selection` (a selection of frames alone), `chart.rs` `build` (`frames`, the grown `bounds`), `flow_editor_model.rs` (six invokables: `selectFrame`, `addFrame`, `moveFrame`, `resizeFrame`, `renameFrame`, `deleteFrame`).

page: 16
section: 2
- `qml/FlowFrames.qml` (new; branch pf9/frames; 16 S336, S337): the canvas's frames layer, the first child of `flowCanvasWorld` so every lane, box and connection is drawn over it: one `FlowFrame` per frame (by count, so a press that selects keeps its drag), a frame's or a handle's drag (one `frame.move` or `frame.resize` on release; `movedPlace` draws the carried items moved meanwhile), Insert › Frame's drawing (`frame.add`, then the label typed in place), F2 and Esc. `qml/FlowFrame.qml` (new): one frame, its tab with the label (a double-click renames it in place), its edges and its eight handles. `qml/flow_frames.js` (new): the frames' six declared actions (`actions(w, answer)`, put in the one list by `flow_actions.js`) and the drawing rules (`dragRect`, `HANDLES`, `resized`, `shownRect`, `movedPlace`, `selectedOf`). Hooks: `FlowCanvas.qml` (the layer, `startFrame()`, `movedPlace`, Esc and F2), `flow_actions.js` (the import, `.concat(FlowFrames.actions(w, answer))`, `_selected`'s `frames` for Delete), `FlowMenuBar.qml` (Insert › Frame), `qml/help/binding_flow_editor.js` (the topic "Frames").

page: 16
section: 3
- The labelled frames (D-16-FRAMES): `core/flow/frames.rs` owns a frame's shape, its smallest size, its first label, what "fully inside" means and its XML; `profile_model/frames.rs` owns its edits; `flow_editor_window/frames.rs` owns what a drag carries (on the chart of everything) and the chart's `frames`; the QML only draws them and turns gestures into the declared `flowEditor.frame.*` actions.

page: 16
section: 4
- `flowEditor.frame.add`, `.select`, `.move`, `.resize`, `.rename`, `.delete` (declared in `qml/flow_frames.js`, in the editor's one list; branch pf9/frames; 16 S340) over the `FlowEditor` invokables `addFrame`, `selectFrame`, `moveFrame`, `resizeFrame`, `renameFrame`, `deleteFrame`; Insert › Frame (`FlowCanvas.startFrame()`); the chart JSON's `frames`.

page: 16
section: 5
- The labelled frames (branch pf9/frames): History (`history_profile::only_places_changed`), `profile.diff` (`profile_diff::diff_profiles` reads no frames), the recovery copy's compare (`recovery.rs` `same_but_places`) and the Device Library's Compare all skip them through `flow::strip_places`; the Device Pack (`device_zip/collect.rs`) and a Device Library configuration (`library_contents.rs`) build their parts item by item and carry none.

page: 16
section: 10
- **FRAMES-MERGE** (open, 2026-12-24, pf9/frames; the lead's, at the merge with the world chart): `FlowFrames` in `qml/FlowCanvas.qml` takes world points with `origin` (0, 0) today, the old chart's top left; when WMERGE's world chart lands the lead sets `origin` to the world point at `flowCanvasWorld`'s top left (`chart.bounds.x`, `.y`) and checks that the canvas's lanes call `canvas.movedPlace` for every item they draw (a frame's drag draws the carried items moved through it). The six frame ids were added to `native/crates/app/tests/data/action_ids.txt` and `test/unit/test_flow_editor_ids.py`; statements S336-S340 may need renumbering if another branch took those numbers.
- **FRAMES-API-READ** (open, 2026-12-24, pf9/frames; 16 S340): the frames are read through the editor's chart (`chart_json`'s `frames`); `bindings.get` and `bindings.list` don't list them (they are per binding, a frame belongs to none).
- **FRAMES-RUNNING-INSERT** (open, 2026-12-24, pf9/frames; decided by the writer, to be confirmed): every frame edit works while the profile is running (a Move step), but Insert › Frame is greyed then with the whole Insert menu (16 S60), so a new frame comes only through `flowEditor.frame.add` while the profile runs.

page: 16
section: 11
- `native/crates/core/src/profile_model/tests_frames.rs` (new, 6 tests; branch pf9/frames; 16 S336, S338): a frame round-trips through a save and a load (a second save the same text, none written with no frame); "Frame", "Frame 2", "Frame 3" and a box's size at least; add, move, resize, rename and delete are one Undo step each and Undo puts a deleted frame back in its place; frame edits and their Undo work while the profile is running; History, `profile.diff` and the recovery compare skip a frame change; the reader keeps only whole frames.
- `native/crates/ui/src/flow_editor_window/tests_frames.rs` (new, 6 tests; branch pf9/frames; 16 S337, S339, S340): a carried move is one Undo step that moves exactly what is fully inside (the control box with its gates and its Tempo box, not the Key A box the edge cuts); Ctrl+move and a resize move the frame alone; Delete takes the frame only; Tidy Everything and Tidy Selection never move a frame or a box because of one; the chart lists the frames and its bounds hold them; a frame carries the same items in the view of one control.
- `test/qml/gremlin_style/tst_flow_frames.qml` (new, 5 cases; branch pf9/frames; 16 S336, S337): the frames are the world's first child (under every box), at their rectangle with the label tab on the top edge; a selected frame shows eight handles; a double-click on the label starts its rename and Enter runs `frame.rename`; a Ctrl+drag on the tab runs one `frame.move` with `alone` on release; Insert › Frame's drag runs `frame.add`. `test/unit/test_flow_editor_ids.py` reads the frames' ids from `flow_frames.js`; `test/unit/test_help_binding_flow.py` holds the topic "Frames".
