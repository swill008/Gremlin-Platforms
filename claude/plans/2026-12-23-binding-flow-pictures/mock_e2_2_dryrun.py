"""BINDING-FLOW (to-do 249), pieces question 2 follow-up: a dry run of an inserted piece whose output
names a vJoy this PC doesn't have, and a Condition testing a stick that isn't connected.
A preview of decision H (the dry run), not decided yet. One picture.
Run: python -I mock_e2_2_dryrun.py <out folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flowdraw import *  # noqa: E402,F403

TREE3 = [(0, "▾", "T.16000M", True, False), (1, "▾", "Buttons", False, False),
         (2, " ", "Button 3", False, True), (2, " ", "Button 4", False, False),
         (0, "▾", "Modes", True, False), (1, " ", "Default", False, False), (1, " ", "Combat", False, False),
         (0, "▸", "Outputs (vJoy 1)", True, False)]


def badge(p, x, y, text, col):
    d = p.d
    tw = d.textlength(text, font=f12)
    d.rounded_rectangle((x, y, x + tw + 16, y + 22), radius=11, fill=(20, 20, 24), outline=col, width=2)
    d.text((x + 8, y + 3), text, font=f12, fill=col)


p = Pic("Pieces, question 2 · what a dry run would show (a preview of decision H): nothing is sent, so a missing vJoy doesn't stop it",
        "The piece was inserted with vJoy 2 left as it is (not on this PC). The profile is stopped; Dry run is on; you pressed Button 3, then Button 4.",
        "my profile.xml")
p.tree(TREE3)
p.canvas()
p.chip("Showing: everything")
d = p.d
# Dry run switch, on, top right of the canvas.
d.rounded_rectangle((CX1 - 190, TOP + 8, CX1 - 12, TOP + 38), radius=6, fill=(40, 52, 98), outline=BLUE, width=2)
d.rectangle((CX1 - 178, TOP + 15, CX1 - 162, TOP + 31), fill=BLUE)
d.text((CX1 - 177, TOP + 12), "✓", font=fsym, fill=(255, 255, 255))
d.text((CX1 - 152, TOP + 13), "Dry run: on", font=f14, fill=TEXT)
p.palette([("Toggle by mode", "from another PC · 4 boxes", ["open", "action", "action", "output"], False)])

p.lane(TOP + 50, BOT - 10, "Mode Combat (current)")
# Path 1: the inserted piece, lit all the way to the missing vJoy.
b3 = p.node(290, TOP + 120, "T.16000M · Button 3", "pressed (dry run)", "on", "input")
s = p.node(520, TOP + 120, "Smart Toggle", "would turn on", "on", "action")
c = p.node(710, TOP + 120, "Condition", "mode is Combat?  yes", "on", "action", outs=["true", "false"], minw=170)
v = p.node(980, TOP + 80, "Map to vJoy", "vJoy 2 · Button 5", "warn", "output")
k = p.node(980, TOP + 170, "Map to Keyboard", "F5", "idle", "output")
p.link(b3["out"], s["in"], "on"); p.link(s["out"], c["in"], "on")
p.link(c["true"], v["in"], "on"); p.link(c["false"], k["in"], "idle")
badge(p, 1000, TOP + 52, "would send here · vJoy 2 isn't on this PC", RED)
p.mark(1, v["box"][2] + 26, v["box"][1] + 29)

# Path 2: a Condition testing a stick that isn't connected stops the path.
b4 = p.node(290, TOP + 330, "T.16000M · Button 4", "pressed (dry run)", "on", "input")
c2 = p.node(540, TOP + 330, "Condition", "EVO R · Button 2 held?", "warn", "action", outs=["true", "false"], minw=190)
v2 = p.node(920, TOP + 290, "Map to vJoy", "vJoy 1 · Button 7", "idle", "output")
k2 = p.node(920, TOP + 380, "Map to Keyboard", "F6", "idle", "output")
p.link(b4["out"], c2["in"], "on"); p.link(c2["true"], v2["in"], "idle"); p.link(c2["false"], k2["in"], "idle")
badge(p, 540, TOP + 400, "stopped here · EVO R isn't connected: neither list runs", RED)
p.mark(2, c2["box"][0] + 20, c2["box"][1] - 4)

d.text((CX0 + 30, BOT - 26), "Dry run · nothing is sent to vJoy, keys or programs.  Last press: Button 4 → stopped at Condition (EVO R isn't connected).",
       font=f12, fill=MUTED)
p.mark(3, CX0 + 16, BOT - 18)
p.legend([
    (1, "A dry run sends nothing, so an output this PC doesn't have still shows where the press would go, marked red. You can try a piece before choosing its vJoy."),
    (2, "A Condition that tests a stick that isn't connected stops the path with its reason, as the run does today (it logs it and runs neither list)."),
    (3, "Whether a dry run can pretend a missing stick's button is held, and how you press without the hardware, are decision H's questions."),
])
p.save("e2-2-dry-run.png")
