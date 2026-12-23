"""BINDING-FLOW (to-do 249), pieces question 1 (E.2.1): what a piece holds.
Three pictures, one per option, each the Flow window of ANOTHER profile just after the piece
"Toggle by mode" was inserted. Same dark style as the concept picture; a concept for choosing.
Run: python -I mock_e2_pieces.py <out folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flowdraw import *  # noqa: E402,F403


# ---------------------------------------------------------------- option a
p = Pic("Pieces, question 1 · option a) recommended: the boxes you selected, with an open end where a wire came in",
        "Another profile, just after dragging the piece \"Toggle by mode\" onto the Default lane. Controls are never part of a piece.",
        "other profile.xml")
p.tree(TREE)
p.canvas()
p.chip("Showing: everything")
pcs = p.palette([("Toggle by mode", "4 boxes · 1 open end", ["open", "action", "action", "output"], True),
                 ("Throttle detents", "6 boxes · 2 open ends", ["open", "action", "action", "output", "output"], False)])
p.mark(1, pcs[0][2] - 8, pcs[0][1] + 8)
p.lane(TOP + 50, TOP + 400, "Mode Default")
oe = p.open_end(640, TOP + 210)
s, c, v, k = piece_path(p, 700, TOP + 181, "sel")
p.link(oe["out"], s["in"], "sel")
p.band((612, TOP + 120, 1282, TOP + 320), "inserted: new ids, same shape, placed where dropped")
p.mark(2, 604, TOP + 210)
mine = p.node(300, TOP + 300, "T.16000M · Button 3", "your control", "idle", "input")
p.link(mine["out"], oe["in"], "sel", dashed=True)
p.note(300, TOP + 366, "you draw the line from your control to the open end", BLUE)
p.mark(3, mine["box"][2] - 10, mine["box"][1] - 4)
p.lane(TOP + 420, BOT - 10, "Mode Combat · inherits from Default")
p.note(CX0 + 24, TOP + 460, "(nothing of its own here yet)", DIM)
p.legend([
    (1, "The piece in the palette: its boxes, wires and places, with an open end (○) where a wire came in from outside what you selected."),
    (2, "The open end after inserting. The piece's boxes are copies with new ids; from now on they are this profile's own."),
    (3, "You connect your own control with the chart's normal gesture. The lane you dropped it into (Default) is its mode."),
    (None, "Works with anyone's sticks: no \"which of your controls is this?\" step. A whole device is still shared by Export Device (.gmap)."),
])
p.save("e2-1-option-a.png")

# ---------------------------------------------------------------- option b
p = Pic("Pieces, question 1 · option b): the piece also holds its controls; inserting asks which of yours takes each one",
        "Another profile, while dragging the piece \"Toggle by mode\" onto the Default lane.",
        "other profile.xml")
p.tree(TREE)
p.canvas()
p.chip("Showing: everything")
pcs = p.palette([("Toggle by mode", "5 boxes · 1 control (EVO R · Button 1)", ["input", "action", "action", "output"], True),
                 ("Throttle detents", "8 boxes · 2 controls", ["input", "action", "action", "output", "output"], False)])
p.mark(1, pcs[0][2] - 8, pcs[0][1] + 8)
p.lane(TOP + 50, TOP + 400, "Mode Default")
ctl = p.node(430, TOP + 181, "EVO R · Button 1", "from the piece: not on this PC", "warn", "input")
s, c, v, k = piece_path(p, 700, TOP + 181, "sel")
p.link(ctl["out"], s["in"], "sel")
p.band((410, TOP + 120, 1270, TOP + 320), "being inserted")
p.lane(TOP + 420, BOT - 10, "Mode Combat · inherits from Default")
p.note(CX0 + 24, TOP + 560, "(nothing of its own here yet)", DIM)
p.popover((300, TOP + 330, 760, TOP + 500),
          [("title", "Which of your controls takes EVO R · Button 1?"),
           ("combo", "T.16000M · Button 3"),
           ("text", "Asked once for every control the piece holds.")],
          [("Cancel", False), ("Insert", True)])
p.mark(2, 760, TOP + 330)
p.legend([
    (1, "The piece holds its control too (EVO R · Button 1), as it was in the profile it came from."),
    (2, "Inserting asks which of your controls takes each control in the piece; a piece with 2 controls asks twice."),
    (None, "More complete for \"my whole throttle\", but a question every time; a whole device is already shared by Export Device (.gmap)."),
])
p.save("e2-1-option-b.png")

# ---------------------------------------------------------------- option c
p = Pic("Pieces, question 1 · option c): whole bindings only, dropped onto one of your controls",
        "Another profile, just after dropping the piece \"Button 1 · Default\" onto T.16000M · Button 3 in the setup tree.",
        "other profile.xml")
p.tree(TREE)
p.canvas()
p.chip("Showing: T.16000M · Button 3")
pcs = p.palette([("Button 1 · Default", "a whole binding · 4 boxes", ["input", "action", "action", "output"], True),
                 ("Throttle axis · Default", "a whole binding · 3 boxes", ["input", "action", "output"], False)])
p.mark(1, pcs[0][2] - 8, pcs[0][1] + 8)
p.d.rectangle((LX0 + 2, TOP + 34 + 3 * 28 - 3, LX1 - 2, TOP + 34 + 3 * 28 + 23), outline=ORANGE, width=2)
p.mark(2, LX1 - 14, TOP + 34 + 3 * 28 - 4)
p.lane(TOP + 50, TOP + 400, "Mode Default")
mine = p.node(300, TOP + 181, "T.16000M · Button 3", "where you dropped it", "sel", "input")
s, c, v, k = piece_path(p, 620, TOP + 181, "sel")
p.link(mine["out"], s["in"], "sel")
p.band((280, TOP + 120, 1200, TOP + 320), "the whole binding, attached to the control you dropped it on")
p.note(CX0 + 52, TOP + 356, "To share only Smart Toggle → Condition, you save the whole binding and delete the rest after inserting.", RED)
p.mark(3, CX0 + 34, TOP + 364)
p.lane(TOP + 420, BOT - 10, "Mode Combat · inherits from Default")
p.note(CX0 + 24, TOP + 460, "(nothing of its own here yet)", DIM)
p.legend([
    (1, "A piece is always one control's complete binding in one mode."),
    (2, "You drop it onto one of your controls in the setup tree (or onto a control box); it attaches there."),
    (3, "Simplest to build, but you can't share just the middle of a path."),
])
p.save("e2-1-option-c.png")
