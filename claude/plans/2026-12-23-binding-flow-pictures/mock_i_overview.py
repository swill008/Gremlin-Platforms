"""BINDING-FLOW (to-do 249), decision I: the whole setup zoomed out (View 35 %), laid out
automatically left to right (controls, then actions by depth, then outputs) inside mode lanes, boxes
simplified to their titles, the Arrange menu open, a pressed control found. Drawn on the Device
Mapping Editor screenshot in the approved look. Run: python -I mock_i_overview.py <out folder>"""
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
marks.append((2, 120, 72))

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


import random
random.seed(7)


def chip(x, y, t, edge=(150, 158, 175), fill=(22, 22, 26)):
    w = int(d.textlength(t, font=f15)) + 20
    d.rounded_rectangle((x, y, x + w, y + 26), radius=13, fill=fill, outline=edge, width=2)
    d.text((x + 10, y + 3), t, font=f15, fill=TEXT)
    return (x, y + 13, x + w, y + 13)


def link(a, b, col=(170, 170, 176)):
    (x1, y1), (x2, y2) = a, b
    pts = []
    for i in range(21):
        t = i / 20
        cx = x1 + (x2 - x1) * 0.5
        bx = (1 - t) ** 3 * x1 + 3 * (1 - t) ** 2 * t * cx + 3 * (1 - t) * t ** 2 * cx + t ** 3 * x2
        by = (1 - t) ** 3 * y1 + 3 * (1 - t) ** 2 * t * y1 + 3 * (1 - t) * t ** 2 * y2 + t ** 3 * y2
        pts.append((bx, by))
    d.line(pts, fill=col, width=2)


COLX = [470, 700, 930, 1160, 1420]
for h, x in zip(("controls", "first step", "next", "next", "outputs"), COLX):
    d.text((x, 104), h, font=f15, fill=MUTED)
marks.append((1, 456, 114))
rows = [("EVO R · Button 1", ["Tempo"], ["Smart Toggle"], [], "vJoy 1 · B5"), ("EVO R · Button 2", [], [], [], "vJoy 1 · B2"),
        ("EVO R · Button 3", ["Condition"], ["Sensitivity", "Sensitivity"], [], "vJoy 1 · X"), ("EVO R · Hat Up", [], [], [], "Key Up"),
        ("EVO R · X Axis", ["Resp. Curve"], [], [], "vJoy 1 · X"), ("EVO R · Y Axis", ["Resp. Curve"], [], [], "vJoy 1 · Y"),
        ("TWCS · Throttle", ["Split Axis"], ["Macro", "Map to Key"], [], "vJoy 2 · Z"), ("TWCS · Button 4", ["Double Tap"], [], [], "Key F6"),
        ("NXT · Button 45", [], [], [], "vJoy 3 · B45"), ("NXT · Button 46", ["Chain"], ["Macro"], ["Wait"], "Key L"),
        ("NXT · Button 47", [], [], [], "vJoy 3 · B47"), ("NXT · Button 48", ["Change Mode"], [], [], "→ Combat")]
lane(130, 700, "Mode Default · 12 of 74 bindings shown (the lane scrolls)")
y = 170
for ctl, c1, c2, c3, out in rows:
    hit = ctl == "NXT · Button 46"
    a = chip(COLX[0], y, ctl, edge=GREEN if hit else (150, 158, 175), fill=(20, 24, 36))
    prev = [a]
    for col, items in ((1, c1), (2, c2), (3, c3)):
        if not items:
            continue
        made = []
        for k, it in enumerate(items):
            c = chip(COLX[col], y + (k - (len(items) - 1) / 2) * 30, it)
            for p in prev:
                link((p[2], p[3]), (c[0], c[1]))
            made.append(c)
        prev = made
    o = chip(COLX[4], y, out, fill=(20, 30, 26))
    for p in prev:
        link((p[2], p[3]), (o[0], o[1]))
    if hit:
        d.rounded_rectangle((COLX[0] - 8, y - 18, 1560, y + 42), radius=10, outline=GREEN, width=3)
        d.text((1570, y + 2), "found: you pressed it", font=f15, fill=GREEN)
        marks.append((4, 1560, y - 14))
    y += 44
marks.append((2, 700, 200))
lane(720, 1150, "Mode Combat · inherits from Default · 6 bindings of its own")
y = 760
for ctl, out in (("EVO R · Button 1", "vJoy 1 · B9"), ("EVO R · Button 4", "Key G"), ("TWCS · Button 2", "vJoy 2 · B3"),
                 ("NXT · Button 33", "vJoy 3 · B33"), ("NXT · Button 34", "Key M"), ("NXT · Button 35", "vJoy 3 · B35")):
    a = chip(COLX[0], y, ctl, fill=(20, 24, 36))
    o = chip(COLX[4], y, out, fill=(20, 30, 26))
    link((a[2], a[3]), (o[0], o[1]))
    y += 44
# the Arrange menu, open
mx, my = 1440, 760
d.text((mx, my - 28), "the Arrange menu, open", font=f15, fill=MUTED)
items = ["Tidy Everything", "Tidy Selection", "-", "Align Left", "Align Top", "Distribute Across", "Distribute Down",
         "-", "Zoom to Selection", "Zoom to Fit"]
mw = 300
mh = sum(12 if t == "-" else 38 for t in items) + 10
d.rectangle((mx + 5, my + 5, mx + mw + 5, my + mh + 5), fill=(0, 0, 0))
d.rectangle((mx, my, mx + mw, my + mh), fill=(36, 36, 41), outline=BORDER)
yy = my + 6
for t in items:
    if t == "-":
        d.line((mx + 10, yy + 6, mx + mw - 10, yy + 6), fill=BORDER)
        yy += 12
        continue
    if t == "Tidy Everything":
        d.rectangle((mx + 2, yy, mx + mw - 2, yy + 36), fill=(40, 52, 98))
    d.text((mx + 18, yy + 7), t, font=f20, fill=TEXT)
    yy += 38
marks.append((3, mx - 14, my + 24))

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
marks.append((6, 2020, 72))

# ---- status bar
d.rectangle((0, 1172, 1500, SH), fill=STATUS)
d.text((10, 1178), "View 35%    Showing: everything (3 devices, 2 modes, 80 bindings)    Mode Default    Boxes nobody placed: laid out automatically", font=f18, fill=TEXT)
marks.append((7, 1520, 1188))

# ---- legend band
notes = [
    (1, "Automatic layout, left to right inside each mode lane: controls, then each step by its depth, then outputs; only boxes you haven't moved are placed (decision E)."),
    (2, "Zoomed out (35 %), boxes shrink to the editor's chips with their titles only; zoomed in, they show their settings line again. Off-screen boxes aren't drawn."),
    (3, "Arrange: Tidy Everything or Tidy Selection re-lays boxes on request; Align and Distribute as in the Device Mapping Editor (rig_align.js); zoom to selection or to fit."),
    (4, "Press a control and its boxes are found and brought into view, as the editor's press to find does (rig_find.js)."),
    (6, "The Action Library panel and the Setup tree are as before; Setup's Not bound filter hides or shows controls with no bindings."),
    (7, "The status bar: zoom, what is shown and how many bindings."),
]
yy = SH + 10
for n, t in notes:
    d.ellipse((14, yy + 2, 38, yy + 26), fill=ORANGE)
    d.text((26 - d.textlength(str(n), font=fmark) / 2, yy + 3), str(n), font=fmark, fill=(0, 0, 0))
    d.text((50, yy + 2), t, font=f18, fill=TEXT)
    yy += 25
for n, mx, my in marks:
    d.ellipse((mx - 14, my - 14, mx + 14, my + 14), fill=ORANGE)
    d.text((mx - d.textlength(str(n), font=fmark) / 2, my - 12), str(n), font=fmark, fill=(0, 0, 0))
im.save(OUT / "i-overview.png")
print(OUT / "i-overview.png", im.size)
