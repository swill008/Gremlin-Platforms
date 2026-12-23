"""BINDING-FLOW final screen 09: inserting a flow from the library: the Device Library's Before box
(LibraryBefore.qml: Send them to, the shared-output line, Create the … that is missing here), worded for an insert.
Run: python -I final_09_insert_flow.py <pictures folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from finaldraw import *  # noqa: E402,F403

s = Screen(tree_sel="Button 4", fits="Fits: Button 4 (a button)")
B = example(s, "edit")
s.outline(B["b4"]["box"])
d = s.d
x0, y0, x1, y1 = 700, 230, 1700, 836
s.dialog(x0, y0, x1, y1, "Before you insert \"Toggle by mode\"")
yy = y0 + 66
d.text((x0 + 30, yy), "•  vJoy 4 isn't on this PC, and 1 action sends to it.", font=f20, fill=TEXT)
yy += 42
d.text((x0 + 60, yy + 6), "Send them to", font=f20, fill=TEXT)
d.rectangle((x0 + 220, yy, x0 + 540, yy + 38), fill=FIELD, outline=BLUE)
d.text((x0 + 232, yy + 6), "vJoy 1", font=f20, fill=TEXT)
d.text((x0 + 514, yy + 5), "▾", font=fsym, fill=MUTED)
# the open list, so its choices show: your vJoys, then leave it as it is
ly = yy + 40
d.rectangle((x0 + 220, ly, x0 + 540, ly + 143), fill=(36, 36, 41), outline=BORDER)
for i, t in enumerate(("vJoy 1", "vJoy 2", "vJoy 3", "vJoy 4 (not on this PC)")):
    if i == 0:
        d.rectangle((x0 + 222, ly + 2 + i * 35, x0 + 538, ly + 36 + i * 35), fill=SELBG)
    d.text((x0 + 234, ly + 6 + i * 35), t, font=f20, fill=TEXT)
yy = ly + 154
d.text((x0 + 60, yy), "Other actions of this profile use vJoy 1 too, so two inputs may press the same button.", font=f18, fill=MUTED)
yy += 48
d.text((x0 + 30, yy), "•  It tests the mode Landing, which this profile doesn't have.", font=f20, fill=TEXT)
yy += 44
s.tick(x0 + 30, yy, "Create the mode that is missing here")
yy += 58
d.rounded_rectangle((x0 + 30, yy, x1 - 30, yy + 70), radius=6, fill=(30, 30, 34), outline=BORDER)
d.text((x0 + 46, yy + 10), "Inserting only adds: copies of the flow's 3 boxes, connected to Button 4 where you dropped it.", font=f18, fill=MUTED)
d.text((x0 + 46, yy + 38), "Nothing in your profile is replaced. One Undo takes the whole insert back.", font=f18, fill=MUTED)
bx = s.button(x1 - 30, y1 - 62, "Insert", True)
s.button(bx, y1 - 62, "Cancel")
s.mark(1, B["b4"]["box"][0] + 16, B["b4"]["box"][1] - 6)
s.mark(2, x0 + 556, y0 + 128)
s.mark(3, x0 + 42, y0 + 312)
s.mark(4, x0 + 14, y0 + 360)
s.mark(5, x1 - 244, y1 - 42)
s.mark(7, 1520, 1188)
s.status("View 100%    Showing: T.16000M (4 controls)    Mode Default")
s.save("09-flow-editor-insert-flow.png", [
    (1, "A flow dragged from the library onto a control (here \"Toggle by mode\", made on another PC, dropped on Button 4) shows this box first."),
    (2, "An output this PC doesn't have: send it to one of your vJoys, or pick the last choice to leave it as it is (it shows red until fixed)."),
    (3, "The same box and wording as the Device Library's Copy and Restore: it warns when the vJoy you pick is already used by other actions."),
    (4, "Something the flow needs that this profile lacks (a mode its Condition tests): created, ticked at first; untick to leave it red."),
    (5, "Cancel changes nothing; Insert adds the boxes and connects them where you dropped the flow, as one Undo step."),
    (7, "Status bar as usual."),
])
