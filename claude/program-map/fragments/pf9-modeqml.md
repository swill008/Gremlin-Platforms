page: 16
section: 2
- `qml/flow_view_memory.js` (new, 80 lines; branch pf9/modeqml; 16 S55, S59, S141, S346, D-16-MODE-DIM): what the Binding Flow Editor keeps of its view in WindowPlacement's tool row `binding-flow-editor` and how it is put back: `kept(editor, shown, grid)` (the Setup filter, Follow Presses, Fade Highlights, `modeFocus` and the control shown, and with `grid`, the window, its grid rows `gridOn`, `gridSize`, `snapOn`, `snapEntOn` and `guidesOn`, which the merge pf9/t9final moved here from the window) and `restore(editor, kept, grid)` (a mode the profile lacks is refused by `setModeFocus`, so All Modes stays; only a kept grid value changes the window's defaults, `_restoreGrid`); `WindowBindingFlowEditor.qml` `keepView()` and `_restoreView()` call it.

page: 16
section: 2
- View › Show Only a Mode, QML side (branch pf9/modeqml; 16 S59, S346, D-16-MODE-DIM): `qml/FlowMenuBar.qml` (365) the submenu `flowMenuShowMode` after Show Only the Picked Control (All Modes, then a row per mode from the chart's `modes`; greyed with its reason, shown over the View menu's rows by `_whyComp`), `qml/flow_actions.js` (466) `modeNames`, `canShowMode`, `whyShowMode`, `ONE_MODE` and the two ids, `qml/flow_world.js` (58) `DIM_OPACITY` and `opacityOf`, `qml/flow_cull.js` (657) `dimOf` (each made item carries chart_json's `dim`) and `hitAt` over `_normal(made)`, `qml/FlowItems.qml` (201) every item's opacity.

page: 16
section: 3
- Show Only a Mode (D-16-MODE-DIM): Rust's `chart::build_with` alone decides which chart entries are `dim` (to come, the box); in QML `flow_cull.js dimOf()` is the one reader of `dim` (`hitAt()` gives a faint item no hits: no click, Ctrl+click, drag, connection or drop), `FlowItems.qml` the one place that draws it (`flow_world.js opacityOf()`, `DIM_OPACITY` 0.35), `flow_actions.js canShowMode()` the one rule for greying the submenu and the ids, `flow_view_memory.js` the one owner of the kept view (guard: `test/unit/test_flow_mode_dim.py`).

page: 16
section: 4
- `flowEditor.show.mode {mode}` and `flowEditor.show.allModes` (declared in `qml/flow_actions.js`; branch pf9/modeqml; 16 S346, 13 S169): run the `FlowEditor` invokable `setModeFocus(mode)` ("" = All Modes; the Rust side, the `modeFocus` qproperty and `"dim"` / `"modeFocus"` in the chart JSON, is the box's) and keep the view; allowed while running, no Undo step, greyed with "The profile has one mode." while the profile has one mode.

page: 16
section: 10
- **MODE-DIM-RUST** (2026-12-24, open; S346, S66, 13 S169; branch pf9/modeqml): the QML reads `dim` on `bindings[]` (a control box, a free or pending box, its own gates and the lines into its gates drawn once), `boxes[]`, `central[]`, `modes[].inherited` and `connections[]`, and the `FlowEditor` qproperty `modeFocus` with the invokable `setModeFocus(mode)` answering "" or `{error, code: not_found}`; until the box's Rust writes them nothing is faint. Rust also owns: area selection and Select All taking no faint item (`select_area` over `chart.items`, `select_all` over `chart.drawn`; the QML band sends only a rectangle), the selection pruned of items that turn faint, a lost mode cleared to All Modes, the status bar's " · mode <name> only".

page: 16
section: 10
- **MODE-DIM-FRAMES** (2026-12-24, open for the Rust half; S346, question 28 a; branches pf9/modeqml and pf9/frames): the QML half is done at the merge pf9/t9final: `FlowFrames.qml` and `FlowFrame.qml` take no `dim` (frames stay normal; `FlowItems.qml` dims only its own items). Still to come with the box's core: the chart JSON's frame `inside` (Rust `flow_editor_window/frames.rs`) lists only the normal boxes, so a frame's drag carries only them; a QML test of both then goes in `tst_flow_frames.qml`.

page: 16
section: 10
- **MODE-DIM-HELP** (closed 2026-12-24 by pf9/helpt9; S346): the Help topic `binding-flow-editor-show-mode` ("Show only one mode") in `qml/help/binding_flow_editor.js` says that Show Only a Mode dims every mode but the one picked and that All Modes shows every mode at full strength again; the menu table's View row names the submenu and its good-to-know line links to the topic.

page: 16
section: 11
- Show Only a Mode, QML (branch pf9/modeqml): `test/qml/gremlin_style/tst_flow_mode_dim.qml` (9 cases: faint items drawn at DIM_OPACITY, a shared box normal, no hits over faint items, a click, Ctrl+click, drag, connection, Library, Setup and right-click over one act as on empty chart), `tst_flow_mode_menu.qml` (7 cases: the submenu's place and rows, checked row, its ids' runs and states, greyed with its reason, the view kept and put back); `test/unit/test_flow_mode_dim.py` (2 guards: one reader and one drawer of `dim`, one DIM_OPACITY); `test_flow_editor_ids.py` and `native/crates/app/tests/data/action_ids.txt` carry the two ids.
