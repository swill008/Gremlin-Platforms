"""BINDING-FLOW (to-do 249), pieces question 2 (E.2.2): what inserting does with what a piece points
at outside itself (a vJoy output this PC doesn't have, a mode this profile lacks, keys).
Example: "Toggle by mode" was saved on another PC (vJoy 2 · Button 5, tests the mode Combat) and is
inserted into a profile that has only vJoy 1 and no Combat mode. One picture per option.
Run: python -I mock_e2_2_outside.py <out folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flowdraw import *  # noqa: E402,F403

TREE2 = [(0, "▾", "T.16000M", True, False), (1, "▾", "Buttons", False, False),
         (2, " ", "Button 2", False, False), (2, " ", "Button 3", False, True), (2, " ", "Button 4", False, False),
         (1, "▸", "Axes (4)", False, False), (0, "▸", "TWCS Throttle", True, False),
         (0, "▾", "Modes", True, False), (1, " ", "Default", False, False),
         (0, "▸", "Outputs (vJoy 1)", True, False)]
PIECE = [("Toggle by mode", "from another PC · 4 boxes", ["open", "action", "action", "output"], True)]


def before_box(p, box, title, sections, buttons):
    """The Device Library's "Before you copy" box (qml/LibraryBefore.qml), drawn for an insert."""
    d = p.d
    x0, y0, x1, y1 = box
    d.rounded_rectangle((x0 + 5, y0 + 5, x1 + 5, y1 + 5), radius=8, fill=(0, 0, 0))
    d.rounded_rectangle(box, radius=8, fill=(30, 30, 34), outline=BLUE, width=2)
    d.text((x0 + 16, y0 + 12), title, font=f16b, fill=TEXT)
    y = y0 + 46
    for head, rows in sections:
        d.text((x0 + 16, y), head, font=f12, fill=MUTED)
        y += 22
        for kind, *parts in rows:
            if kind == "pick":
                left, right = parts
                d.text((x0 + 26, y + 5), left, font=f14, fill=TEXT)
                d.text((x0 + 210, y + 5), "Send them to", font=f14, fill=MUTED)
                d.rounded_rectangle((x0 + 310, y, x1 - 16, y + 30), radius=4, fill=(16, 16, 18), outline=BORDER)
                d.text((x0 + 320, y + 5), right, font=f14, fill=TEXT)
                d.text((x1 - 36, y + 4), "▾", font=fsym, fill=MUTED)
                y += 38
            elif kind == "tick":
                d.rounded_rectangle((x0 + 26, y + 4, x0 + 42, y + 20), radius=3, fill=BLUE)
                d.text((x0 + 28, y + 1), "✓", font=fsym, fill=(255, 255, 255))
                d.text((x0 + 52, y + 2), parts[0], font=f14, fill=TEXT)
                y += 28
            else:
                d.text((x0 + 26, y + 2), parts[0], font=f14, fill=TEXT)
                y += 26
        y += 8
    bx = x1 - 16
    for label, primary in reversed(buttons):
        w = d.textlength(label, font=f14) + 28
        d.rounded_rectangle((bx - w, y1 - 44, bx, y1 - 16), radius=4, fill=BLUE if primary else (51, 51, 51))
        d.text((bx - w + 14, y1 - 40), label, font=f14, fill=(255, 255, 255) if primary else TEXT)
        bx -= w + 8


def frame(title, subtitle):
    p = Pic(title, subtitle, "my profile.xml")
    p.tree(TREE2)
    p.canvas()
    p.chip("Showing: everything")
    pcs = p.palette(PIECE)
    p.lane(TOP + 50, BOT - 10, "Mode Default")
    return p, pcs


# ---------------------------------------------------------------- option a
p, pcs = frame("Pieces, question 2 · option a) recommended: the same \"Before you…\" box as the Device Library's Copy and Restore",
               "Inserting \"Toggle by mode\" (saved on another PC: vJoy 2 · Button 5, tests the mode Combat) into a profile with only vJoy 1 and no Combat.")
oe = p.open_end(560, TOP + 150)
s = p.node(620, TOP + 121, "Smart Toggle", "off", "sel", "action")
c = p.node(810, TOP + 121, "Condition", "mode is Combat?", "sel", "action", outs=["true", "false"], minw=170)
v = p.node(1060, TOP + 81, "Map to vJoy", "vJoy 2 · Button 5", "sel", "output")
k = p.node(1060, TOP + 171, "Map to Keyboard", "F5", "sel", "output")
p.link(oe["out"], s["in"], "sel"); p.link(s["out"], c["in"], "sel")
p.link(c["true"], v["in"], "sel"); p.link(c["false"], k["in"], "sel")
p.band((530, TOP + 62, 1240, TOP + 250), "being inserted")
before_box(p, (330, TOP + 290, 900, TOP + 620), "Before you insert \"Toggle by mode\"",
           [("OUTPUTS THIS PC DOESN'T HAVE", [("pick", "vJoy 2 · Button 5", "vJoy 1 (not used by this profile)")]),
            ("MODES IT MAKES", [("tick", "Create the mode Combat (the Condition tests it)")]),
            ("WHAT THE ACTIONS DO", [("text", "Presses the key F5.")])],
           [("Cancel", False), ("Insert", True)])
p.mark(1, 900, TOP + 290)
p.mark(2, 885, TOP + 362)
p.mark(3, 318, TOP + 418)
p.legend([
    (1, "The box the Device Library's Copy and Restore already show (10 S69), from the same plan (device_pack/plan.rs), titled for an insert."),
    (2, "Send them to: a vJoy this PC doesn't have goes to one it has; unused vJoys are offered first, a used one with a warning."),
    (3, "What the piece needs that this profile lacks is made, ticked at first: here the mode its Condition tests."),
    (None, "Also listed when present: programs and profiles (with Link…), sounds, network addresses, missing Logical Device inputs, OSC."),
])
p.save("e2-2-option-a.png")

# ---------------------------------------------------------------- option b
p, pcs = frame("Pieces, question 2 · option b): inserted as saved, no questions; what's missing shows as a problem",
               "The same insert. Nothing is asked: the boxes keep what they named on the other PC.")
oe = p.open_end(560, TOP + 150)
s = p.node(620, TOP + 121, "Smart Toggle", "off", "sel", "action")
c = p.node(810, TOP + 121, "Condition", "mode is Combat?  no such mode", "warn", "action", outs=["true", "false"], minw=170)
v = p.node(1060, TOP + 81, "Map to vJoy", "vJoy 2 · Button 5  not found", "warn", "output")
k = p.node(1060, TOP + 171, "Map to Keyboard", "F5", "sel", "output")
p.link(oe["out"], s["in"], "sel"); p.link(s["out"], c["in"], "sel")
p.link(c["true"], v["in"], "warn"); p.link(c["false"], k["in"], "sel")
p.band((530, TOP + 62, 1290, TOP + 250), "inserted")
p.d.rounded_rectangle((CX1 - 230, TOP + 8, CX1 - 12, TOP + 38), radius=12, fill=(70, 28, 28))
p.d.text((CX1 - 218, TOP + 13), "Health: 2 problems", font=f14, fill=TEXT)
p.mark(1, c["box"][0] + 20, c["box"][1] - 4)
p.mark(2, v["box"][2] - 10, v["box"][1] - 4)
p.mark(3, CX1 - 240, TOP + 23)
p.legend([
    (1, "The Condition tests a mode this profile doesn't have: it is never true until you make the mode or change the test."),
    (2, "The output names vJoy 2, which this PC doesn't have: nothing is sent until you change it."),
    (3, "Health counts them, as it does broken outputs today; you fix each one by hand afterwards."),
])
p.save("e2-2-option-b.png")

# ---------------------------------------------------------------- option c
p, pcs = frame("Pieces, question 2 · option c): what points outside the piece is cleared; you fill it in after inserting",
               "The same insert. Outputs and mode tests arrive empty; keys are kept.")
oe = p.open_end(560, TOP + 150)
s = p.node(620, TOP + 121, "Smart Toggle", "off", "sel", "action")
c = p.node(810, TOP + 121, "Condition", "mode is (choose)", "sel", "action", outs=["true", "false"], minw=170)
v = p.node(1060, TOP + 81, "Map to vJoy", "(choose an output)", "sel", "output")
k = p.node(1060, TOP + 171, "Map to Keyboard", "F5", "sel", "output")
for box in (c["box"], v["box"]):
    p.d.rounded_rectangle(box, radius=8, outline=AMBER, width=2)
p.link(oe["out"], s["in"], "sel"); p.link(s["out"], c["in"], "sel")
p.link(c["true"], v["in"], "sel"); p.link(c["false"], k["in"], "sel")
p.band((530, TOP + 62, 1240, TOP + 250), "inserted")
p.mark(1, c["box"][0] + 20, c["box"][1] - 4)
p.mark(2, v["box"][2] - 10, v["box"][1] - 4)
p.legend([
    (1, "The mode test arrives empty: you pick a mode in the Condition's editor."),
    (2, "The output arrives empty: you pick a vJoy and button. Until then both boxes are unfinished and left out of the Run, as today."),
    (None, "Nothing can point at something missing, but every insert means filling in each box, even when the PC has the same vJoy."),
])
p.save("e2-2-option-c.png")
