# TRIAGE-UI (TRACE-UI), 2026-12-24, 21:03 to 21:23

Read-only. Source: pf9/t9final3 at ff881a065 (E:/RustBuild/wt/pf9-t9final3). The running program was only read
through the control API (window.find, window.read, action.list, qt.log, window.errors, log); nothing was changed.
Qt behaviour is quoted from Qt 6.11 sources (qtdeclarative and qtbase, 6.11 branch on GitHub) and the 6.11.2
headers in C:/Qt. No build, no probe run.

## A1. Action Library drag: nothing drops

### What is proven

1. Only two handle presses reached the program. qt.log has "Ignoring sourceSize request for image url that came
   from grabToImage" at 20:54:21 and 20:54:34 and none after that (checked to 21:13). The line comes from
   LibraryRowDrag.grab() (qml/LibraryRowDrag.qml:53-57). Only the handle's MouseArea calls it
   (qml/LibraryItemRow.qml:159). So it proves the user pressed the handle. It does not prove that a system drag
   started. The user's "next drag" after insert.cancel (20:57:16) left no such line, so that drag did not start on a
   handle. Neither did the API's window.drag at 21:00:04.
2. insert.ok and insert.cancel showing as enabled says nothing about insertOpen. They are declared with no enabled
   check (qml/flow_insert_actions.js:63-64), so they always show as enabled. The Before you insert popup
   (objectName flowInsertBefore) is not shown now (window.find found no match). Whether it was open at 20:54 is unknown.
3. No QML error was logged during the tries (window.errors shows only the two grab lines and some clipboard
   retries). So dropCheck and dropAt never threw. Either they ran and refused, or they never ran.
4. The data path is correct for this drag:
   - Qt 6.11's DragEvent has getDataAsString but no hasFormat (qquickdroparea_p.h:82). The guard at
     qml/library_drag.js:40 skips the missing hasFormat safely.
   - An Automatic drag puts the MIME type into the system drag's data as UTF-8 (qquickdrag.cpp createMimeData).
   - For such a drag, DropArea matches its keys against mimeData->formats() (qquickdroparea.cpp getKeys), so
     keys [LibraryDrag.MIME] match.
   - Inside the same program, Windows hands the drop the drag's own data (qwindowsdrag.cpp QWindowsDrag::dropData).
   - Empty chart hits as "chart" (qml/flow_cull.js:393), and FlowDrag.dropTarget accepts it (qml/flow_drag.js:175-187).
   - check_insert answers "" for a Plain key and for a flow on empty chart
     (native/crates/ui/src/flow_editor_window/edits.rs:705-724, insert_flow.rs:397-430).
5. No real system drag has ever been tested:
   - tst_flow_canvas.qml:695-713 drives a stand-in event ("A system drag can't be driven offscreen").
   - The Drag.Automatic drag is new today (77d357f44, 09:39).
   - window.drag can't drive a system drag either. It posts made-up mouse events
     (native/crates/ui/src/window_plumbing/tools/input_calls.rs:80-95), while Windows' DoDragDrop reads the real
     mouse buttons (qwindowsdrag.cpp QueryContinueDrag).

### A trap in our code (proven from Qt 6.11's source; it is a cause only if the first point was refused)

Qt 6.11's QQuickDeliveryAgentPrivate::deliverDragEvent handles a refused drop area like this:
- When a drop area refuses a DragEnter, Qt puts it on an ignore list (`grabber->ignoreList().append(item)`).
- While the pointer stays inside that area, Qt returns before offering it the drag again
  (`else if (itemIndex >= 0) return false;`).
- It comes off the list only when the pointer leaves it.
- A Drop goes only to areas that took the drag.

The library DropArea fills the whole view (qml/FlowCanvas.qml:973-987). Its onEntered sets
`drag.accepted = dropCheck(...).ok` (976-978). So if the first point where a drag enters the view is refused, the
whole chart refuses the rest of that drag, even over empty chart. A point is refused when an item is under it (a box,
gate, connection or out point), when the profile is running, when the Before box is open, or when the payload can't
be read. The Setup tree's DropArea (991-1009) has the same pattern.

In today's window the library panel is pinned on the right (gflowDrop at x 1733-2031; the view runs from 286 to 1732).
A drag from that panel enters the view at its right edge, and this chart has no boxes there. So the trap explains the
user's tries only if something else refused that first point. insertOpen is the likeliest such cause; that is not
proven.

### Candidates, and how to tell them apart (one look by the user, about 1 minute)

Ask the user to drag Map to Keyboard slowly by its handle from the docked panel onto empty chart, and to say what the
pointer looks like over the chart.

- a) No picture of the row follows the pointer, and the pointer stays a plain arrow. Then the Windows system drag
  never ran. Qt starts an Automatic drag later, from the event queue (qquickdrag.cpp setActive:
  QMetaObject::invokeMethod with Qt::QueuedConnection, then `if (d->active) d->startDrag(...)`). Qt's
  startDoDragDrop (qwindowsdrag.cpp) then waits for the next mouse or pointer move on the window that holds the mouse.
  It gives up (E_FAIL) on a move with no button held, or when the pointer leaves the window (WM_POINTERLEAVE). This
  is not proven; proving it needs a real mouse.
- b) The picture follows, with a "no" sign (a circle with a line) everywhere on the chart. Then the chart refused:
  the trap above, after the first point was refused because of insertOpen or an item under it.
- c) The picture follows with a copy sign over empty chart, but letting go does nothing. Then dropAt ran and
  flow.insert refused or asked; the status line or the Before box would show which.

One trace line in dropCheck, recording the name, hit.kind, running, insertOpen and checkInsert's answer (trace per
element), would tell b) from c) in the trace log with no guessing.

### Smallest fix (for b; harmless in every case)

1. In qml/FlowCanvas.qml:976-978 (and 995-998 for the Setup drop), accept the DragEnter whenever the drag carries
   our payload (`_canvas.dragName(drag) !== ""`, or a Setup control). Still call dropCheck there for the highlight.
2. Let onPositionChanged (979-981) set accepted point by point. That still shows the no-drop pointer over a refused
   point, and the ignore list is never reached.
3. A drop on a refused point still does nothing: when the last move was refused, Windows sends DragLeave instead of
   Drop.

Test: a qmltest with a real Drag.Internal item in the same window. It goes through the same delivery agent and ignore
list, so it can be run offscreen. It enters over a box, moves to empty chart and drops, and it must insert. It should
fail on the old code (likely; not yet run).

If a) is confirmed instead, the next step is Qt's own drag log (QT_LOGGING_RULES=qt.qpa.mime=true) on a test copy,
which shows the result of startDoDragDrop.

## A2. Zoom and pan

### Where the Binding Flow Editor clamps or re-centres

1. The view is a Flickable whose content is only the items' extent plus a margin on the right and bottom
   (qml/FlowCanvas.qml:771-781).
   - contentWidth and contentHeight are _spanW and _spanH times the zoom (780-781).
   - span = max(extent + margin, view / zoom) (qml/flow_world.js:57-59).
   - margin = 10% or two boxes (50-52).
   - The content starts at the top left of the items, or at 0 if that is further right or down (origin,
     flow_world.js:20-23).
   - So there is no room left of or above the first item and little past the last. When everything fits in the
     view, the content is exactly the view.
2. Every scroll is clamped into that content:
   - _scrollTo (FlowCanvas.qml:318-321) and _clampAcross (326-329), through clampPlace (flow_world.js:63-64: from 0
     to content minus view);
   - the pan (FlowCanvas.qml:968-969, through Wld.panned and then clampPlace);
   - Ctrl+wheel (713).
3. The wheel's zoom at the pointer is clamped twice. Zoom.around clamps at 0 (`Math.max(0, ...)`,
   qml/flow_zoom.js:37-41), and _zoomTo (FlowCanvas.qml:686-695) clamps again through _scrollTo. Once zooming out
   makes the chart fit the view, contentX and contentY are forced to 0. The chart then jumps to the top left on every
   notch, and the point under the pointer does not stay put. This is the "grabbed" feeling.
4. onZoomChanged (185-194) first moves the view to keep its middle in place (16 S101). For the wheel, _zoomTo
   replaces that place in the same turn, so it is not seen unless the clamp bites.
5. Even without these JS clamps, Qt's Flickable clamps again on every content size change. setContentWidth and
   geometryChange run fixupX and fixupY at once ("Make sure that we're entirely in view", qquickflickable.cpp 6.11),
   whether or not `interactive` is false. Every zoom changes the content size, so a Flickable cannot hold a place
   outside its content.
6. A likely reason for the clunky feel (not measured):
   - Each notch is a fixed x1.25 step (flow_zoom.js:18-21), not a smooth factor.
   - Each notch runs a Rust call. That call's one `changed` signal (native/crates/ui/src/flow_editor_model.rs:540-551;
     every property uses NOTIFY = changed, e.g. 47-48) re-runs every binding on the editor, including the parse of
     chart_json (FlowCanvas.qml:62).

### How the Device Mapping Editor avoids it (qml/VkbRigFace.qml)

- It has no Flickable. It uses a clipped viewport Item (213-215) and a world Item that panX and panY move and zoom
  scales (218-224).
- zoomAt (142-170) reads the world point under the pointer at the old zoom, sets the new zoom, then sets panX and
  panY so the same point stays under the pointer.
- The wheel passes a smooth factor, Math.pow(wheelBase, dy) (qml/RigPointerArea.qml:906-918).
- clampPan (66-84) only keeps the page overlapping the view by a fifth of the view ("Do not pull toward center"), so
  the page can go most of the way off screen.
- Panning is not clamped while dragging (VkbRigFace.qml:468-469, 489-490).

### Fix (proposed; it changes the spec, see the last point)

1. Recommended: copy the Mapping Editor's model into FlowCanvas.
   - Replace the Flickable with a clipped Item, panX and panY (view pixels) and zoom. The world point of a view
     point is (v - pan) / zoom + origin.
   - The wheel keeps the pointer's world point fixed: no Math.max(0), no clamp toward 0, and optionally a smooth
     factor.
   - Clamp only as clampPan does: the items' rectangle keeps a fifth of the view overlapping, and nothing is pulled
     to a corner or the middle.
2. Alternative, if the scroll bars must stay: keep the Flickable, but make its content the items' rectangle plus one
   full view of empty room on every side (the origin moved out by one view). After each zoom, set contentX and
   contentY in the same handler, after the content is resized, so the pointer's world point stays fixed.
   boundsBehavior does not help, because fixup still clamps.
3. Places that change together:
   - FlowCanvas.qml: _view, _scrollTo, _clampAcross, _zoomTo, _wheel, the pan (968-969), viewRect, _toWorld,
     _contentToWorld, worldToContent, _bring, zoomFit, zoomToSelection, and the rulers' offset (758, 767);
   - flow_world.js: span, margin, clampPlace, panned;
   - flow_zoom.js: around, centreOn;
   - the other readers of _view.contentX and contentY (FlowGuides, FlowCanvasTips, FlowFrames, the window and
     flow_view_memory.js: 6 lines).
4. Spec: 16 S101 (a zoom keeps the view's middle) and S104 and S338, with flow_world.js's 07 S159 "10% each side"
   margin, describe today's clamp. Letting the view go past the edges changes those statements, so the user must
   approve the spec change before any code (change control).

Effort: no timing data; not estimated here.
