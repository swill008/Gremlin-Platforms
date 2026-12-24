page: 16
section: 2
- PF7-3 (`pf7/live-3` off `pf/trial2` `81274781b`, 2026-12-24; Spec: 16 S109, picture 05; S108 and S110 unchanged): `qml/FlowBox.qml` (230): the live note under a box no longer wraps, so the stop words stay on one line in the 24-unit gap above the next row (rows 80 apart, boxes 56 tall); where a press stopped the note sits in a red frame as long as its words (`flowBoxNoteFrame`, new; the stopped box's fill and outline colours, its words in the title colour); a count or axis values stay plain green words (live view F3b).

page: 16
section: 10
- **PF7-F3B-LINES** (2026-12-24, open; S108-S110; for the lead): a box note with more than one line still reaches the next row: `qml/flow_lights.js` `boxNote` puts the count, the axis values and the stop words one per line, so a box that both counts (or carries values) and stops has a second line that runs about one line past the 24-unit gap. No line wraps since PF7-3, so only that case is left. A fix would put the parts on one line in `boxNote`, or have the chart layout (`flow_layout` `ROW`) reserve the room. Also: a long stop note runs on under the next column's box (in the row gap, over that box's note if it has one), and the lane clips it at its right edge.

page: 16
section: 11
- PF7-3 (`pf7/live-3`; Spec: 16 S109, picture 05): the case `test_the_stop_words_stay_on_one_line_above_the_next_row` of `test/qml/gremlin_style/tst_flow_canvas.qml`, through the real `FlowCanvas.qml`, `FlowLane.qml` and `FlowBox.qml`: stop words longer than 1.5 box widths (measured with the note's own font) are one line, not cut, and end above the next row (80 units), in a red frame as long as the words that also ends above it; a count has no frame and one line. It fails on 81274781b (`lineCount` 2: the note wrapped at 1.5 box widths).
