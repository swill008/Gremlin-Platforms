page: 16
section: 2
- PF8-LIVEFIX (`pf8/livefix` off `pf/trial2` `b4eef1928`, 2026-12-24; Spec: 16 S105, S109, S110, S298; picture compare trial 3): `qml/flow_cull.js` is the one owner of where the live view's labels sit relative to a found frame (`NOTE_BAND`, `FOUND_TOP`, `pathRect()`: the frame's top is 4 units above the boxes and its bottom clears a box's stop words, so no frame edge crosses them), `qml/FlowLane.qml` (the found words' backing level with the row's boxes, clear of the band between rows where loop notes and stop words sit), `native/crates/ui/src/convert_window.rs` (the line says "in your Gremlin Platforms data folder" again, S298).

page: 16
section: 10
- **PF7-F3A-1** (closed 2026-12-24 by PF8-LIVEFIX; 16 S105): the found words no longer sit in the band between two rows; they are level with the row's boxes, right of the found frame (picture 07 puts them at its top; the middle keeps them off the band, a placement the lead may change).
- **PF8-LF-1** (open, 2026-12-24; a8eb149c0 wording against quoted spec words; for the lead): the Library's Find box now reads "Find an action or a flow…" (one ellipsis character) where 16 S-statement at line 558 quotes "Find an action or a flow..." (three dots); the converter's elsewhere line reads "a device file on your desktop" where picture 13 draws "a Device Pack"; Dual Axis Deadzone reads "round deadzone". The spec does not quote the last two.

page: 16
section: 11
- PF8-LIVEFIX (S105, S109, S110, S298): two new cases in `test/qml/gremlin_style/tst_flow_lane_words.qml` (now 5): the found frame's edges are clear of the stop words' frame and every label rectangle (loop note, stop frame, plain note, found backing) is clear of the others, for Button 1's stop and Button 3's found words under Button 1's loop (both fail on `b4eef1928`); the old found-words case now requires no overlap with the loop note (was: a required overlap). `ui::convert_window::tests` (two assertions) say "Gremlin Platforms data folder" again.
