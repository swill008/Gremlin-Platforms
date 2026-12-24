page: 16
section: 2
- `core/flow_layout.rs` (`lay_out`, `lay_out_at`, `keep_shown`, `tidy`, `Laid::next_row`, `Laid::lowest`, `snap_up`, `ModeGroup`, `Member`, `TOP`), `core/flow_layout/arrange.rs` (`place`, `Start`, `Sheet::block`, `Taken::{drawn, reach, bottom, next_y}`), `lanes.rs` (`ShownMode`, `shown_modes`), `order.rs` (`Block`, `ModePlan`) (branch box/nobands-core; 16 S69, S74, S99, S100, S104, S121; D-16-NO-BANDS): one blank world plane from the top left, no bands: the view of everything laid out once (blocks whose control box sits, from it; the rest in walk order on the next free row below the lowest drawn item, from `LEFT`, first row `TOP` 24), every other view and a row's hover picture is it with the rest left out; Tidy from the top left (Tidy Everything) or the tidied items' top left (Tidy Selection), one empty row between modes, every other item kept where it is drawn; `Bands`, `lay_out_in`, `LaneBox`, `LANE_HEAD`/`LANE_FOOT`/`LANE_GAP`, `band_top` gone.

page: 16
section: 2
- `core/flow_layout/central.rs` (`gather`, `lay_mode`, `joined_rects`), `core/flow_layout/arrival.rs` (`arrival_shift`), `core/profile_model/arrival.rs` (`place_arrivals`), `core/profile_model/guides.rs` (`new_item_grid`, `set_new_item_grid`, `drawn_heights`, `keep_drawn_heights`), `core/device_pack/wires.rs` (`WireSteps::keep_places`), `core/library_copy/plan.rs` (`AUTOSAVE`) (branch box/nobands-core; 16 S70, S97, S324, S340; 08 S148; 10 S87; D-16-NO-BANDS): the gates drawn once per mode, paths numbered by their control box's drawn y, no lane limit, an unsaved gate never above its first path's control box; the person's placed central boxes are in `LayoutInput::central` (new items, Tidy and imports keep off them); imports land as one block, its left on `LEFT`, its top on `next_row`, with the drawn heights the chart told the profile; Make Active of an autosave (`origin` "autosave") keeps its places (question 36 a).

page: 16
section: 2
- `ui/flow_editor_window/chart.rs` (`build_with`, `pending_json`, `bounds_of`; `band_at` and `lane_heading` gone, `setup.rs` `mode_heading`), `central_json.rs` (`all`, `path_of`), `central_edits.rs`, `edits.rs` (`target`, `place_control`; `NOT_ON_A_ROW` gone), `binding_pages/control_layout/hover.rs` (`PictureSource::everything`), `action_library_window/how_it_flows.rs` (`lay_out_at`, `FIRST_BOX_Y` = `TOP`) (branch box/nobands-core; 16 S63, S69, S191, S337; 13 S174; D-16-NO-BANDS): the chart JSON is `modes`, top-level `bindings` (each with `mode` and `tag`), one flat `central` (each gate with `mode`), `boxes[].mode`; no `lanes`, `rect`, `title`, `active`; a drop takes the status bar's mode and no binding at any world point; the pending control box waits on the whole chart's next free row. The shape is the doc comment at `chart::build` (copy: `review/nobands-json.md`).

page: 16
section: 10
- **WORLD-BAND-ROOM** (closed 2026-12-24 by box/nobands-core, void: no bands, D-16-NO-BANDS; its question 1 is void too).

page: 16
section: 10
- **WORLD-ARRIVAL** band note (closed 2026-12-24 by box/nobands-core): arrivals land as one block below everything from the left edge (16 S97, 08 S148); Make Active of an autosave keeps its places (question 36 a).

page: 16
section: 10
- **S125-WORLD-WORDING** (closed 2026-12-24 by box/nobands-core): 13 S171 and S125 follow 3a (the lead), and `qml/flow_actions.js` `box.move`'s `x` help says the drawn point.

page: 16
section: 10
- **NOBANDS-GRID-CALL** (record, 2026-12-24, box/nobands-core; 16 S340): the contract's section 4 said the grid settings are QML only, "never sent to Rust"; by the lead's Q1 a they reach Rust as an argument (`flowEditor.grid.snap {on, size}`, sent by the grid's QML, `setSnapGrid`; in memory, never saved, no edit), so `Laid::next_row` and `arrival_shift` round a first place UP to the grid (`snap_up`); a drop rounds to the nearest line (`flow::grid::on_grid`, the grid branch's).

page: 16
section: 10
- **NOBANDS-QML** (open, 2026-12-24, box/nobands-core): the QML canvas still reads the old chart shape (`lanes`, band `rect`, `boxes[].lane`) until the PC's NBQML writer's `FlowItems.qml` / `flow_cull.js` / `flow_drag.js` change lands; the two are merged together.

page: 16
section: 10
- **NOBANDS-NEG-DROP** (open, 2026-12-24, box/nobands-core; 13 S174): `flowEditor.box.add` and a drop keep "(-1, -1) = no point, laid out": a drop at a point with both coordinates below 0 (above and left of the origin) is taken as no point and laid out on the next free row. One coordinate below 0 is a world point.
