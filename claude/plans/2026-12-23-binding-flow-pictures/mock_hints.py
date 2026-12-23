"""BINDING-FLOW (to-do 249): the logic checker (the user's logic helper, b): hints in the Binding Flow
Editor about likely mistakes; they never stop anything. Drawn on the Device Mapping Editor screenshot
in the approved look. Run: python -I mock_hints.py <out folder>"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE
src = Image.open(HERE / "dme-reference-editing.png").convert("RGB")
SW, SH = src.size                     # 2271 x 1203
LEG = 190
im = Image.new("RGB", (SW, SH + LEG), (0, 0, 0))
im.paste(src, (0, 0))
d = ImageDraw.Draw(im)

MENU, PANEL, HEAD, FIELD, BORDER, STATUS = (17, 17, 19), (24, 24, 27), (39, 39, 42), (0, 0, 0), (82, 82, 91), (31, 31, 31)
TEXT, MUTED, DIM = (228, 228, 231), (150, 150, 158), (100, 100, 108)
BLUE, GREEN, AMBER, ORANGE, RED = (52, 98, 235), (72, 200, 120), (232, 196, 110), (251, 191, 36), (225, 80, 80)
CANVAS, DOT, LANE = (46, 46, 48), (60, 60, 64), (38, 38, 41)
F = "C:/Windows/Fonts/"
f15 = ImageFont.truetype(F + "segoeui.ttf", 16)
f18 = ImageFont.truetype(F + "segoeui.ttf", 19)
f20 = ImageFont.truetype(F + "segoeui.ttf", 21)
f20b = ImageFont.truetype(F + "seguisb.ttf", 21)
f22 = ImageFont.truetype(F + "segoeui.ttf", 23)
fsym = ImageFont.truetype(F + "seguisym.ttf", 19)
fmark = ImageFont.truetype(F + "seguisb.ttf", 18)
marks = []

# ---- menu bar: File Edit View Insert Arrange Help (Leader and Format go)
d.rectangle((440, 4, 760, 44), fill=MENU)
d.text((451, 10), "Help", font=f22, fill=TEXT)

# ---- left panel: Chips -> Setup (the controls you drag in, like the chips pool)
d.rectangle((10, 56, 300, 88), fill=HEAD)
d.text((17, 59), "Setup", font=f20b, fill=TEXT)
d.rectangle((8, 98, 384, 1166), fill=PANEL)
d.rectangle((14, 104, 372, 146), fill=FIELD, outline=BORDER)
d.text((24, 112), "Find a control…", font=f20, fill=DIM)
x = 14
for t, on in (("All", True), ("Bound", False), ("Not bound", False)):
    w = d.textlength(t, font=f18) + 24
    d.rounded_rectangle((x, 158, x + w, 190), radius=6, fill=BLUE if on else (30, 30, 34), outline=None if on else BORDER)
    d.text((x + 12, 162), t, font=f18, fill=TEXT)
    x += w + 8
tree = [(0, "▾", "T.16000M", True, False), (1, "▾", "Buttons (16)", False, False), (2, "", "Button 1", False, False),
        (2, "", "Button 2", False, False), (2, "", "Button 3", False, True), (2, "", "Button 4", False, False),
        (2, "", "…", False, False), (1, "▸", "Axes (4)", False, False), (1, "▸", "Hat", False, False),
        (0, "▸", "TWCS Throttle", True, False), (0, "▸", "VKBSim NXT SEM THQ FSM.GA", True, False),
        (0, "▸", "Logical Device", True, False), (0, "▾", "Modes", True, False), (1, "", "Default", False, False),
        (1, "", "Combat (inherits Default)", False, False), (0, "▸", "Outputs (vJoy 1-2)", True, False)]
y = 206
for lvl, arrow, name, bold, sel in tree:
    if sel:
        d.rectangle((10, y - 4, 382, y + 30), fill=(40, 52, 98))
    if arrow:
        d.text((18 + lvl * 22, y), arrow, font=fsym, fill=MUTED)
    d.text((40 + lvl * 22, y), name, font=f20b if bold else f20, fill=TEXT)
    y += 38
d.text((18, y + 14), "Drag a control onto the chart", font=f15, fill=MUTED)
d.text((18, y + 36), "or onto an open end.", font=f15, fill=MUTED)

# ---- canvas: rulers and the device picture go; a dotted grid, mode lanes, the boxes
d.rectangle((436, 93, 1806, 1159), fill=CANVAS)
for gx in range(450, 1806, 30):
    for gy in range(105, 1159, 30):
        d.point((gx, gy), fill=DOT)


def lane(y0, y1, label):
    d.rounded_rectangle((450, y0, 1792, y1), radius=10, fill=LANE, outline=(70, 70, 76))
    d.text((466, y0 + 8), label, font=f18, fill=MUTED)


def box(x, y, title, sub, kind="action", edge=(150, 158, 175), outs=None, w=None, dashed=False):
    fill = {"input": (20, 24, 36), "gate": (24, 24, 28), "action": (22, 22, 26), "output": (20, 30, 26)}[kind]
    w = w or int(max(d.textlength(title, font=f20b), d.textlength(sub, font=f18))) + 40
    b = (x, y, x + w, y + 78)
    if dashed:
        d.rectangle(b, fill=fill)
        for (ax, ay, bx, by) in ((b[0], b[1], b[2], b[1]), (b[2], b[1], b[2], b[3]), (b[2], b[3], b[0], b[3]), (b[0], b[3], b[0], b[1])):
            n = int(max(abs(bx - ax), abs(by - ay)) // 12)
            for i in range(0, n, 2):
                t0, t1 = i / n, (i + 1) / n
                d.line((ax + (bx - ax) * t0, ay + (by - ay) * t0, ax + (bx - ax) * t1, ay + (by - ay) * t1), fill=edge, width=3)
    else:
        d.rounded_rectangle(b, radius=26, fill=fill, outline=edge, width=3)
    d.text((x + 16, y + 10), title, font=f20b, fill=TEXT)
    d.text((x + 16, y + 44), sub, font=f18, fill=MUTED)
    d.ellipse((x - 8, y + 31, x + 8, y + 47), fill=edge)
    ports = {"in": (x, y + 39), "box": b}
    if outs:
        for i, name in enumerate(outs):
            py = y + 22 + i * 34
            d.ellipse((x + w - 8, py - 8, x + w + 8, py + 8), fill=edge)
            d.text((x + w + 12, py - 24), name, font=f15, fill=MUTED)
            ports[name] = (x + w, py)
    else:
        d.ellipse((x + w - 8, y + 31, x + w + 8, y + 47), fill=edge)
        ports["out"] = (x + w, y + 39)
    return ports


def wire(a, b, col=(190, 190, 196), width=4, label=None):
    (x1, y1), (x2, y2) = a, b
    pts = []
    for i in range(41):
        t = i / 40
        cx = x1 + (x2 - x1) * 0.5
        bx = (1 - t) ** 3 * x1 + 3 * (1 - t) ** 2 * t * cx + 3 * (1 - t) * t ** 2 * cx + t ** 3 * x2
        by = (1 - t) ** 3 * y1 + 3 * (1 - t) ** 2 * t * y1 + 3 * (1 - t) * t ** 2 * y2 + t ** 3 * y2
        pts.append((bx, by))
    d.line(pts, fill=col, width=width, joint="curve")
    if label:
        mx, my = pts[14]
        d.ellipse((mx - 12, my - 12, mx + 12, my + 12), fill=(20, 20, 24), outline=col, width=2)
        d.text((mx - 5, my - 11), label, font=f15, fill=TEXT)


AMB = (232, 196, 110)


def hint(bx, lines=None):
    """An amber hint mark on a box, and its note on hover."""
    x1, y0 = bx[2], bx[1]
    d.ellipse((x1 - 16, y0 - 16, x1 + 16, y0 + 16), fill=(60, 48, 20), outline=AMB, width=3)
    d.text((x1 - 4, y0 - 15), "!", font=f20b, fill=AMB)
    if lines:
        w = max(d.textlength(t, font=f18) for t in lines) + 30
        x, y = x1 + 22, y0 - 10
        d.rounded_rectangle((x, y, x + w, y + 14 + 26 * len(lines)), radius=8, fill=(40, 34, 20), outline=AMB, width=2)
        for i, t in enumerate(lines):
            d.text((x + 14, y + 8 + 26 * i), t, font=f18, fill=TEXT)


lane(130, 1150, "Mode Default")
b1 = box(470, 200, "T.16000M · Button 1", "your control", "input")
cd = box(780, 200, "Condition", "Button 5 held?", "action", outs=["true", "false"], w=210)
v5 = box(1100, 170, "Map to vJoy", "vJoy 1 · Button 5", "output")
wire(b1["out"], cd["in"])
wire(cd["true"], v5["in"])
hint(cd["box"])
d.text((780, 290), "When the test is false nothing happens: nothing is connected to false.", font=f15, fill=AMB)
marks.append((1, 780, 196))

b2 = box(470, 400, "T.16000M · Button 2", "your control", "input")
b6 = box(470, 520, "TWCS · Button 6", "your control", "input")
tp = box(800, 455, "Tempo", "short 300 ms", "action", outs=["short", "long"], w=200)
k5 = box(1100, 430, "Map to Keyboard", "F5", "output")
wire(b2["out"], tp["in"])
wire(b6["out"], tp["in"])
wire(tp["short"], k5["in"])
hint(tp["box"], ["Two controls feed this Tempo: their presses mix", "(one memory, decision A). Fine if you meant it."])
marks.append((2, 800, 451))

b7 = box(470, 700, "T.16000M · Button 7", "your control", "input")
v5b = box(800, 700, "Map to vJoy", "vJoy 1 · Button 5", "output")
wire(b7["out"], v5b["in"])
hint(v5b["box"], ["vJoy 1 Button 5 is also set by Button 1:", "two controls may fight over it."])
marks.append((3, 800, 696))

lone = box(1100, 900, "Response Curve", "gentle centre", "action")
hint(lone["box"], ["Nothing reaches this box: no connection comes in."])
marks.append((4, 1100, 896))

# ---- right panel: Layers -> Action Library (docked items to drag in)
d.rectangle((1832, 56, 2200, 88), fill=HEAD)
d.text((1838, 59), "Action Library", font=f20b, fill=TEXT)
d.rectangle((1828, 96, 2264, 1166), fill=PANEL)
w = d.textlength("Open Library", font=f18) + 30
d.rounded_rectangle((2258 - w, 100, 2258, 134), radius=4, fill=(51, 51, 51))
d.text((2258 - w + 15, 105), "Open Library", font=f18, fill=TEXT)
d.rectangle((1832, 142, 2258, 180), fill=FIELD, outline=BORDER)
d.text((1842, 148), "Find an action or a flow…", font=f20, fill=DIM)
d.text((1832, 192), "Show:", font=f18, fill=MUTED)
x, yrow = 1890, 188
for t, on in (("All", True), ("Simple", False), ("Advanced", False), ("Actions", False), ("Flows", False)):
    w = d.textlength(t, font=f18) + 20
    if x + w > 2258:
        x, yrow = 1890, yrow + 36
    d.rounded_rectangle((x, yrow, x + w, yrow + 30), radius=4, fill=BLUE if on else (30, 30, 34), outline=None if on else BORDER)
    d.text((x + 10, yrow + 3), t, font=f18, fill=TEXT)
    x += w + 6
d.rounded_rectangle((1832, 262, 2258, 292), radius=4, fill=(30, 30, 34), outline=BORDER)
d.text((1842, 265), "Fits: Button 3 (a button)", font=f18, fill=(150, 175, 255))
rows = [("▸", "Plain actions (27)", None), ("", "Toggle on press", "Simple"), ("", "Short / long press", "Simple"),
        ("", "Hold to repeat a key", "Simple"), ("", "Double tap for a second button", "Simple"),
        ("", "Mode shift (hold for Combat)", "Advanced"), ("", "Toggle by mode", "Advanced"), ("", "Throttle detents", "Advanced")]
y = 306
for arrow, name, lvl in rows:
    if arrow:
        d.text((1840, y + 4), arrow, font=fsym, fill=MUTED)
        d.text((1866, y + 4), name, font=f20, fill=TEXT)
    else:
        for gy in (y + 10, y + 17, y + 24):
            for gx in (1842, 1849):
                d.ellipse((gx - 2, gy - 2, gx + 2, gy + 2), fill=MUTED)
        d.text((1866, y + 4), name if len(name) < 24 else name[:22] + "…", font=f20, fill=TEXT)
        col = GREEN if lvl == "Simple" else AMBER
        tw = d.textlength(lvl, font=f15) + 16
        d.rounded_rectangle((2210 - tw, y + 6, 2210, y + 30), radius=12, outline=col, width=2)
        d.text((2210 - tw + 8, y + 8), lvl, font=f15, fill=col)
        d.ellipse((2222, y + 8, 2246, y + 32), outline=MUTED, width=2)
        d.text((2231, y + 8), "i", font=f18, fill=MUTED)
    y += 39
d.text((1838, y + 14), "Drag a row onto the chart or onto a", font=f15, fill=MUTED)
d.text((1838, y + 36), "control's box. (i): more in the Library.", font=f15, fill=MUTED)

# ---- status bar
d.rectangle((0, 1172, 1500, SH), fill=STATUS)
d.text((10, 1178), "View 100%    Showing: T.16000M, TWCS    Mode Default    Hints: 4  (click to go through them)", font=f18, fill=TEXT)
marks.append((7, 1520, 1188))

# ---- legend band
notes = [
    (1, "A Condition with nothing on false: an amber mark, and a line saying what happens (nothing) when the test is false."),
    (2, "A timing box fed by two controls: their presses mix in its one memory (decision A); the hint says it's fine if meant."),
    (3, "Two controls setting the same vJoy button: they may fight over it."),
    (4, "A box nothing reaches: no connection comes in, so it never runs."),
    (7, "The status bar counts the hints; clicking it goes through them one by one. Hints never stop saving, running or Preview."),
    (None, "Hints are worked out from the connections when the chart changes (not on every press). Broken outputs stay Health's job, as today."),
]
yy = SH + 10
for n, t in notes:
    if n is not None:
        d.ellipse((14, yy + 2, 38, yy + 26), fill=ORANGE)
        d.text((26 - d.textlength(str(n), font=fmark) / 2, yy + 3), str(n), font=fmark, fill=(0, 0, 0))
    d.text((50, yy + 2), t, font=f18, fill=TEXT)
    yy += 25
for n, mx, my in marks:
    d.ellipse((mx - 14, my - 14, mx + 14, my + 14), fill=ORANGE)
    d.text((mx - d.textlength(str(n), font=fmark) / 2, my - 12), str(n), font=fmark, fill=(0, 0, 0))
im.save(OUT / "hints-logic-checker.png")
print(OUT / "hints-logic-checker.png", im.size)
