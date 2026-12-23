"""BINDING-FLOW (to-do 249), the library question with drag and drop: two pictures, one per window
(the Flow window receiving a drop from the library; the library receiving a selection and a file).
Run: python -I mock_e2_5_drag.py <out folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flowdraw import *  # noqa: E402,F403


def ghost(p, x, y, title, sub, label):
    """A card being dragged: dashed blue edge, a cursor, and what dropping here does."""
    d = p.d
    w = max(d.textlength(title, font=f14b), d.textlength(sub, font=f12)) + 30
    box = (x, y, x + w, y + 56)
    d.rectangle(box, fill=(26, 32, 56))
    p_dash(p, box)
    d.text((x + 12, y + 7), title, font=f14b, fill=TEXT)
    d.text((x + 12, y + 31), sub, font=f12, fill=MUTED)
    cx, cy = x + w - 18, y + 40
    d.polygon([(cx, cy), (cx, cy + 22), (cx + 6, cy + 16), (cx + 11, cy + 26), (cx + 15, cy + 24), (cx + 10, cy + 14), (cx + 18, cy + 14)],
              fill=(255, 255, 255), outline=(0, 0, 0))
    tw = d.textlength(label, font=f12)
    d.rounded_rectangle((x, y + 62, x + tw + 16, y + 84), radius=11, fill=BLUE)
    d.text((x + 8, y + 65), label, font=f12, fill=(255, 255, 255))
    return box


def p_dash(p, box, col=BLUE, dash=7, gap=5):
    x0, y0, x1, y1 = box
    d = p.d
    for (ax, ay, bx, by) in ((x0, y0, x1, y0), (x1, y0, x1, y1), (x1, y1, x0, y1), (x0, y1, x0, y0)):
        length = max(abs(bx - ax), abs(by - ay))
        pos = 0
        while pos < length:
            end = min(pos + dash, length)
            t0, t1 = pos / length, end / length
            d.line((ax + (bx - ax) * t0, ay + (by - ay) * t0, ax + (bx - ax) * t1, ay + (by - ay) * t1), fill=col, width=2)
            pos += dash + gap


def arrow_in(p, x, y, text, from_left=True):
    """An arrow at the window's edge: the drag comes from the other window."""
    d = p.d
    if from_left:
        d.polygon([(x, y - 14), (x + 26, y), (x, y + 14)], fill=BLUE)
        d.line((x - 30, y, x, y), fill=BLUE, width=4)
        d.text((x - 30, y + 18), text, font=f12, fill=BLUE)
    else:
        d.polygon([(x, y - 14), (x - 26, y), (x, y + 14)], fill=BLUE)
        d.line((x, y, x + 30, y), fill=BLUE, width=4)
        tw = d.textlength(text, font=f12)
        d.text((x + 30 - tw, y + 18), text, font=f12, fill=BLUE)


# ---------------------------------------------------------------- the Flow window
p = Pic("Drag and drop, picture 1 of 2 · the Flow window: drop a library item, or a control from the setup tree",
        "Dragging \"Hold to repeat a key\" from the Action Library window (beside it on the screen) straight onto Button 3's box.",
        "my profile.xml")
p.tree([(0, "▾", "T.16000M", True, False), (1, "▾", "Buttons", False, False),
        (2, " ", "Button 3", False, False), (2, " ", "Button 4", False, True),
        (0, "▾", "Modes", True, False), (1, " ", "Default", False, False)])
p.canvas()
p.chip("Showing: everything")
d = p.d
d.rectangle((PX0, TOP, PX1, BOT), fill=PANEL, outline=BORDER)
d.text((PX0 + 12, TOP + 8), "ADD TO THE CHART", font=f12, fill=MUTED)
for i, t in enumerate(("Actions (27)", "From the Action Library (31)")):
    d.rounded_rectangle((PX0 + 10, TOP + 30 + i * 36, PX1 - 10, TOP + 60 + i * 36), radius=4, fill=CARD, outline=BORDER)
    d.text((PX0 + 20, TOP + 35 + i * 36), "▸", font=fsym, fill=MUTED)
    d.text((PX0 + 38, TOP + 36 + i * 36), t, font=f14, fill=TEXT)
p.lane(TOP + 50, BOT - 10, "Mode Default")
b3 = p.node(470, TOP + 110, "T.16000M · Button 3", "your control", "sel", "input")
d.rounded_rectangle((b3["box"][0] - 6, b3["box"][1] - 6, b3["box"][2] + 6, b3["box"][3] + 6), radius=10, outline=BLUE, width=3)
ghost(p, 590, TOP + 148, "Hold to repeat a key", "piece · 2 boxes · 1 open end", "Drop to connect it to Button 3")
arrow_in(p, CX0 + 40, TOP + 300, "from the Action Library", from_left=True)
p.mark(1, b3["box"][2] + 4, b3["box"][1] - 8)
# a second gesture: a control dragged from the tree onto an open end
oe = p.open_end(860, TOP + 440)
k = p.node(920, TOP + 411, "Map to Keyboard", "F6", "idle", "output")
p.link(oe["out"], k["in"])
d.ellipse((oe["box"][0] - 6, oe["box"][1] - 6, oe["box"][2] + 6, oe["box"][3] + 6), outline=BLUE, width=3)
ghost(p, 560, TOP + 470, "T.16000M · Button 4", "from the setup tree", "Drop to connect Button 4 here")
d.line((LX1 - 10, TOP + 34 + 3 * 28 + 10, 560, TOP + 498), fill=BLUE, width=2)
p.mark(2, oe["box"][0] - 26, oe["box"][1] + 4)
p.legend([
    (1, "Drop a library item on a control's box: inserted and connected in one move (the Before box shows first if something is missing). On empty space: placed, not connected."),
    (2, "Drag a control from the setup tree onto an open end (or any box's input): the wire is made. No menu needed."),
    (None, "Each drag starts the same action as its button or menu item (13 S125: one action, several ways to start it), so the control API and the tests reach it too."),
])
p.save("e2-5-drag-flow.png")

# ---------------------------------------------------------------- the library window
p = Pic("Drag and drop, picture 2 of 2 · the Action Library: drop boxes from the Flow window, or a file, to keep them",
        "Dragging 2 selected boxes out of the Flow window (beside it) onto Mine; a piece file dragged in from File Explorer.", "")
d = p.d
d.rectangle((0, 0, W - 130, 34), fill=(32, 32, 32))
d.text((14, 7), "Action Library", font=f14, fill=TEXT)
LT = TOP + 44
d.rounded_rectangle((10, TOP, 520, TOP + 30), radius=3, fill=(16, 16, 18), outline=BORDER)
d.text((20, TOP + 6), "Find an action or a piece…", font=f14, fill=DIM)
d.rectangle((10, LT, 250, BOT), fill=PANEL, outline=BORDER)
yy = LT + 10
for head, rows in (("FROM", [("Built-in", "24", False), ("Mine", "5", True), ("Imported", "2", False)]),
                   ("WHAT", [("Single actions", "18", False), ("Pieces", "13", False)])):
    d.text((22, yy), head, font=f12, fill=MUTED)
    yy += 22
    for name, n, sel in rows:
        if sel:
            d.rectangle((12, yy - 3, 248, yy + 23), fill=SELBG)
            d.rectangle((12, yy - 3, 248, yy + 23), outline=BLUE, width=3)
            mine_y = yy
        d.text((34, yy), name, font=f14, fill=TEXT)
        d.text((220, yy), n, font=f14, fill=MUTED)
        yy += 28
    yy += 10
MX0, MX1 = 260, W - 10
d.rectangle((MX0, LT, MX1, BOT), fill=(10, 10, 12), outline=BORDER)
for i, (name, what) in enumerate((("Toggle by mode", "piece · 4 boxes · 1 open end"), ("Hold to repeat F5", "piece · 2 boxes · 1 open end"))):
    box = (MX0 + 300, LT + 10 + i * 72, MX1 - 120, LT + 74 + i * 72)
    d.rounded_rectangle(box, radius=6, fill=CARD, outline=BORDER)
    d.text((MX0 + 312, LT + 18 + i * 72), name, font=f14b, fill=TEXT)
    d.text((MX0 + 312, LT + 44 + i * 72), what, font=f12, fill=MUTED)
ghost(p, 150, mine_y - 4, "2 boxes", "Smart Toggle → Condition", "Drop to save as a piece in Mine (name it next)")
arrow_in(p, W - 40, mine_y + 24, "from the Flow window", from_left=False)
p.mark(1, 452, mine_y + 76)
# a file from File Explorer
fx, fy = 820, LT + 300
d.rectangle((fx, fy, fx + 48, fy + 60), fill=(60, 60, 68), outline=MUTED)
d.polygon([(fx + 32, fy), (fx + 48, fy + 16), (fx + 32, fy + 16)], fill=(90, 90, 98))
d.text((fx - 40, fy + 66), "Throttle detents.gpiece", font=f12, fill=TEXT)
p_dash(p, (MX0 + 20, LT + 220, MX1 - 20, LT + 460))
d.text((MX0 + 40, LT + 232), "Drop a piece file anywhere here to import it", font=f14, fill=BLUE)
p.mark(2, fx + 60, fy + 10)
p.legend([
    (1, "Drag boxes out of the Flow window onto Mine: saved as a piece; only its name is asked (filled in from the boxes, so Enter is enough)."),
    (2, "Drop a piece file from File Explorer: imported, the same way the Device Library takes a .gmap dropped on it (10 S39)."),
    (None, "The buttons stay as a second way (Use in Flow, Import…, Save as Piece… on the right-click), for the keyboard and for finding things."),
])
p.save("e2-5-drag-library.png")
