# Zoom-out drawing and the Layout presets: study (2026-12-25)

ZL-STUDY, read only, 15:31-15:41. Code read on `pf9/small3` (`E:/RustBuild/wt/pf9-small3`, head
`dd3581737`, the installed View build and its fixes). The profile is the 13:15 backup of
`flowtest.xml` (3 VKBsim devices, 1 mode, 131 bindings, 363 `<place>` elements: every control box
and every action box has a saved place; it also has two `<central-box>` elements, a Mode box for
Default and a Claim box for the Gladiator EVO OT L).

No live check was run. The behaviour harness cannot start a test copy while the user's program is
open: the second-copy check stops it (`test/behaviour/harness.py:224-230`, `AnotherCopyOpen`).
Everything below is verified by reading the code, and each statement names its file and line.
The items that are not verified say so.

The user's words (about 15:30): "when zooming out some graphics are not drawn, they are lost and
looks like some of the graphics are missing. in this case lines from the mode boxes. also the
bands and arrange etc dont seem to do anything really."

## Question 1 (GL4): lines go missing when zoomed out

**Verified: yes. The lines are drawn, but they become too thin to see, or they end up hidden under
the chips. Culling is not the cause.**

### Cause A: line width shrinks with the zoom

- The whole chart is drawn on one layer scaled by the zoom (`qml/FlowCanvas.qml:1166`,
  `scale: _canvas.zoom`).
- A line's width is set in chart units (`qml/FlowConnection.qml:72-73`): `Cull.LINE_W` is 2
  (`qml/flow_cull.js:518`), and an unlit line is drawn at three quarters of that, 1.5 units. A
  leader's own weight is 0.8 to 4 units.
- On screen, an unlit line is therefore 1.5 x zoom pixels wide: 0.9 px at 60% (where chips start),
  0.6 px at 40%, 0.3 px at 20% and 0.15 px at the 10% minimum (`ZOOM_MIN`,
  `native/crates/core/src/flow_layout.rs:412`). The renderer anti-aliases a line that thin to a
  faint smear, which is close to invisible on the dark background.
- The chips do not shrink like that. Their words stay 10 px on screen and their width follows the
  words (see cause B). So when zoomed out, the boxes stay visible while the lines between them
  fade away. That is what "lines from the mode boxes are lost" looks like.

### Cause B: chips keep a fixed width on screen, and the lines end at the chip edges, under the chips

- Below 60% (`CHIP_BELOW_ZOOM`, `flow_layout.rs:410`; `qml/FlowCanvas.qml:72`) every box and gate
  is drawn as a chip. A chip's width is `(words + 16 px) / zoom` chart units
  (`qml/flow_values.js:107-110`), so it is the same number of pixels on screen at any zoom.
- The space between columns is fixed in chart units: `COLUMN` is 200 and `BOX.w` is 160
  (`flow_layout.rs:402, 415`). A gate's home is 200 units after its control box, and the Claim
  gate is 200 units after the Mode gate (`gate_home`, `flow_layout.rs:368-378`). On screen, that
  distance is 200 x zoom pixels.
- The lines end at the chip edges (`lineLayout`, `qml/FlowCanvas.qml:129`; `_chipRect`,
  `FlowCanvas.qml:464-479`). FlowItems draws the leaders first (`qml/FlowItems.qml:70`), then the
  gates (`:167`) and then the boxes (`:190`), so every chip is painted over the lines.
- Once a chip is wider on screen than the distance to the next column, its right edge lies past
  the next chip's left edge. The line between them then has zero or negative length.
  `rightAngle()` draws such a line as one straight segment backwards (`qml/flow_leaders.js:86-87`),
  and the line is entirely under the chips.
- Rough zoom levels where this starts (a guess: word widths estimated at about 5.5 px a
  character at 10 px):
  - A "Mode: Default" chip (about 86 px) reaches the Claim chip below about 43%.
  - A control chip reaches its Mode chip below about 25% for "X Axis" and about 33% for
    "Button 12" (longer names go sooner).
  - A folded "Mode · Claim" chip reaches the Map box (400 units away) below about 19%.

### Ruled out

- **Culling.** A zoom re-culls when the view leaves the grown rectangle, and a zoom out grows that
  rectangle 5 times over (`_recull`, `FlowCanvas.qml:970-979`; `zoomMargin`,
  `flow_cull.js:361-364`).
- **A stale view rectangle.** The window that each Shape is clipped to is bound to the zoom and the
  pan (`viewRect`, `FlowCanvas.qml:144-145`).
- **Leaders left out of the cull.** A leader is made when the box at either end is made, or when
  its room meets the view (`flow_cull.js:297-307`).
- **Level-of-detail rules.** No level-of-detail rule hides a leader: FlowLeader has no chip rule
  that hides the line (`qml/FlowLeader.qml:60-78`).

### Fix ideas (sizes are guesses; no timing data for this kind)

1. **Keep every line at least 1 px on screen.** Set `strokeWidth` to
   `max(width, 1 / zoom)` in FlowConnection, with the zoom passed down from FlowLeader and
   FlowItems, and do the same for arrowheads and box borders. About 10-20 lines of QML code and one
   QML test. This changes no spec statement, because it is drawing only.
2. **Keep chips from covering their neighbours.** Cap a chip's width at its column's room and
   shorten its words with "…", or drop the words below a certain zoom. About 20-40 lines plus
   tests. This changes 16 S102 / answer 47 a ("never cut"), so the user must decide first (change
   control).

## Question 2 (GL5): what each layout command does on this profile

### Left to Right, Tidy Everything, Reset Layout

**Verified: a profile already in the walk's shape gets the same places back, so nothing visibly
changes.**

- All three run `tidy()` (`flow_layout.rs:558`) in the Default Layout's shape, which is Left to
  Right unless the option is changed (`default_layout`, `layouts.rs:154-159`).
- In a device view, the rows start where the tidied items are drawn now (answer 15 a,
  `flow_layout.rs:593-597`). Only the view of everything starts at the top left (24, 24).
- This profile's rows already sit at x = -578, 140 units apart, in walk order. Re-laying them from
  their own top-left gives the same places.
- Reset Layout also clears the scope's sizes, spines and band frames (`layouts.rs:259-286`). The
  profile has none of these, so that part shows nothing either.
- This matches the user's Left to Right screenshot. It is expected behaviour, not a fault.

### Arrange (placing new items)

**Verified: nothing to do on this profile.** Automatic placement only places items that have no
saved place (`arrange.rs:142-153`). Every item in `flowtest.xml` has one.

### The box triage note about Top to Bottom

The note said "Top to Bottom turns a block only when none of its boxes has a saved place"
(`arrange.rs:199-208`). **Verified: this does not block Layout › Top to Bottom.** `tidy()` takes
every item it lays out out of the saved places first (`flow_layout.rs:571-576`, the `kept` list).
So every tidied block counts as having no place and is turned. The user's Top to Bottom screenshot
confirms that it moved.

### Top to Bottom: broken (the user's screenshots)

**Verified: yes, the cause is in `stand()` (`arrange.rs:389-492`).**

- **The gates are not turned.**
  - A start's extent is its box with both gates side by side, 560 units wide (`start_rect`,
    `arrange.rs:834-845`).
  - The depths are ranked by the x of starts and boxes only, not gates (`arrange.rs:411, 482`).
  - The gates move with their start and keep their sideways offset (`arrange.rs:483-488`).
  - The first action box goes one step below the control, at the control's left edge
    (`arrange.rs:476-482`).
  - The result: the control and its "Mode · Claim" chip share the top row, and Map sits under the
    control.
- **The leader runs diagonally.** It goes from the Claim gate's out point (control x + 560) back
  to Map's in point (control x). Because the end is left of the start, `rightAngle()` draws a
  straight diagonal (`flow_leaders.js:86-87`). This is exactly the "diagonal down-left" line the
  user saw.
- **The strip is very wide.** Each block is at least 600 units wide (560 plus the 40 gap,
  `arrange.rs:415-425`), and the blocks stand side by side (as 16 S381 says). The Gladiator EVO R
  has 37 bindings, so the strip is about 22,000 units wide.
- **Everything overlaps at the zoom that fits it.** Fitting that strip on screen needs about 10%
  zoom. There, Question 1 cause B makes every chip overlap its neighbours:
  - Sideways, the control chip covers "Mode · Claim" ("de ·", "Clai").
  - Downwards, a depth step is 108 units, about 11 px, while the chip words stay 10 px tall and a
    chip is only box height x zoom tall (`FlowGate.qml:71`; FlowBox's body fills the box height).
    So "Curve · Normal" overlaps "Map · vJoy 2 XR", and "Tempo" overlaps "Map · vJoy 2 B2".
- **Fix idea (a guess, about 30-60 lines of Rust code plus tests).** Turn the gates too: Mode one
  step below the control, Claim one step below that, and the action boxes after them, all saved as
  gate places from the start (D-16-MOVE-ANY). 16 S381 does not say where the gates go, so this is
  a spec question for the user, along with whether to wrap a long strip into several rows.

### Bands by Mode and Bands by Device: one "Default" frame around only the first rows

**1. Device band labelled "Default": not reproduced by the code.**

- A device band's key is the device's id (`presets.rs:174`).
- The editor turns that id into the device's name (`layouts.rs:296-302`, then
  `setup.rs:96-111`, which reads the device's name or the name held in the profile).
- So this code would label the frame "VKBsim Gladiator EVO R", never "Default". A "Default" frame
  is a Mode band: either one left from an earlier Bands by Mode run, or a Bands by Device run that
  made no frame.
- The existing test checks only `band: "device"`, not the label
  (`test/behaviour/test_next_batch_layout.py:277-284`).
- **Unverified.** To settle it: read the `<frame>` elements (label, `band`, rectangle) of the
  user's saved profile.

**2. A frame around only part of the rows: cause not verified; two candidates in the code.**

- The frame is sized from exactly the blocks that the layout's scope laid out
  (`presets.rs:159-202`), stacked at their drawn heights (`presets.rs:236-271`). Every block in
  the scope is moved into the frame (`presets.rs:274-284`).
- So rows left outside, unmoved, were not in the scope, or were not counted as blocks.
- **Candidate a: the layout ran on a selection.** Arrange › Layout acts on the selection whenever
  anything is selected: the menu sends no scope (`FlowMenuBar.qml:414`), and an empty scope means
  the selection or everything (`layouts.rs:97, 147-149`). A right-click on a box acts on that
  control's paths only (`flow_layout_menu.js:14-16`).
  - With a scope, an older band frame is removed only when it wholly holds an item in the scope
    (`layouts.rs:275-283`). That would also explain a "Default" frame surviving a later run.
- **Candidate b: items the bands code skips.** Central boxes and gates are not blocks
  (`presets.rs:161, 184`), so they stay where they are. The 13:15 backup still has the central
  Mode box at (-256, 2600), 646 x 943.
- **To settle it:** ask the user whether anything was selected, and read the saved frames and
  places.
- With one mode and nothing selected, 16 S381 expects one band that holds every row.

## Summary for the lead

| Item | Verified | Cause |
|---|---|---|
| Lines lost when zoomed out | yes (code) | line width in chart units shrinks with the zoom (`FlowConnection.qml:72-73`, `FlowCanvas.qml:1166`); chips are a fixed width on screen and cover the lines between them (`flow_values.js:107-110`, `FlowItems.qml:70/167/190`, `flow_leaders.js:86`) |
| Left to Right, Tidy, Reset look unchanged | yes (code) | the profile is already in the walk's shape; a device view re-lays it from its own top-left (`flow_layout.rs:593-597`) |
| Arrange does nothing | yes (code) | every item has a saved place (`arrange.rs:142-153`) |
| Top to Bottom broken | yes (code) | gates are not turned and Map goes under the control (`arrange.rs:476-488`, `834-845`); diagonal leader (`flow_leaders.js:86`); overlap from the chip widths at about 10% |
| Device band labelled "Default" | no | the code gives the device's name (`layouts.rs:296-302`); likely a leftover Mode band |
| Band covers only part of the rows | no | the scope was probably a selection (`layouts.rs:97, 147-149, 275-283`); needs the saved frames and an answer from the user |
