# World canvas, 2026-12-24 ~16:00-16:20 (pc-lead), answered by the user

The user: "my idea is to have a blank canvas and they start out straight and in lanes but can be freely moved anywhere
... dont code, discuss with me first. always plan with me first before taking actions."; "we already have it in the
mapping editor I had a world corrdiante system. so I could map anywhere."; "use the mapping editor's world system, build
it in trial 9"; the spec wording shown at ~16:10: "approved"; then, on shared code vs a copy: "no make a copy as the
editor has a very high chance of being modified. I dont want to be bound by a design. we will start with this and go from
there."; and "yes, start both writers now".

Approved wording (16): S69 each mode has a titled starting band; a binding's items start there in straight rows and can be
moved anywhere; the canvas is one world plane as the Device Mapping Editor's, no wall at a band's edge; an item outside its
band shows its mode on its Mode gate (two-mode box rule unchanged). S96 an item's saved place is a point on the world plane;
a gate's place stays measured from its control box. S99/S100 the first layout and Tidy put items in straight rows in their
mode's band. S104 (lane scrolling) removed: a band shows all its bindings; the canvas grows to its items and scrolls and
zooms as one plane. New S336: the canvas works as the Device Mapping Editor's world (07 S14, S94): wheel zooms at the
pointer, middle-drag or Space + left-drag pans with the hand pointer, the whole visible area takes clicks, menus and box
select, and the canvas reaches past the outermost item by a margin.
Decision: the Flow Editor gets its OWN COPY of the map editor's world-view code (rig_coords.js, RigPointerArea.qml,
RigGrid.qml), deliberately not shared, so it can change freely (D-16-WORLD-CANVAS). Writers: WORLD-CORE (Opus, now),
WORLD-VIEW (Sonnet, after CANVASB finishes FlowCanvas.qml). Built in trial 9.

Clock note (pc-lead, PC clock 14:06): the times in this file were the lead's estimates and run about 2 hours ahead; by the PC clock these answers came between about 13:30 and 14:05.

Follow-up (PC clock ~14:45): WORLD-VIEW asked what a press does when the pressed control's paths are in bands far apart. The user: "a": zoom out just enough to show every path of the pressed control, then stay there; if they already fit, nothing zooms (16 S105; gap G-WORLD-FOUND closed).
