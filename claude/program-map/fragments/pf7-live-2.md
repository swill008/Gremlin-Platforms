page: 16
section: 2
- PF7-2 (`pf7/live-2` off `pf/trial2` `81274781b`, 2026-12-24; Spec: 16 S105, S74, S102; live-view trial items F3a and F4): `qml/FlowLane.qml` ("found: you pressed it" on a backing of the lane's colour, the found path drawn above the rest of the lane, so another binding's loop note or a box's live words under it no longer show through; the inherited chip gets the canvas zoom and, below 60%, is as wide as its words need), `qml/FlowInheritedChip.qml` (`zoom`; below 60% its words are about 10 px on screen, as a box's chip title is, smaller only to fit the one box's height the lane gives it; `implicitWidth` from a `TextMetrics` of its words).

page: 16
section: 10
- **PF7-F3A-1** (closed 2026-12-24 by PF8-LIVEFIX and LIVEFIX-2: the found words are level with the row's boxes, right of the frame, and the layout keeps a band under each row (`flow_layout` `ROW` = `BOX.h` + `UNDER_ROW`, `qml/flow_cull.js`); was open, 2026-12-24; PF7-2; 16 S105; decision for the lead): the found words now cover what runs under them, but they still sit in the band between two rows, so they hide part of a loop note of the binding above ("loops through the W..." behind the backing). Removing the overlap needs the chart layout (Rust, `flow_layout`) to reserve that band, or the words placed elsewhere (picture 07 puts them right of the outline, at its top); not done.

page: 16
section: 11
- PF7-2 (S105, S74, S102): the three cases of `test/qml/gremlin_style/tst_flow_lane_words.qml`: the found words look the same, pixel for pixel, with and without another binding's loop note under them (fails on the old code: 277 of 888 pixels changed); the inherited chip's words are at least 8 px on screen at 35% and show whole (fails on the old code: 4.55 px); and a guard that at 10%, 20%, 35% and 59% the chip keeps its row and its words stay inside it, and at 100% it is as before (12 px, three boxes wide, the second line shown).
