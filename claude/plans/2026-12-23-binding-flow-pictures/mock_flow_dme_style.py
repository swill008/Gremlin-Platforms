"""BINDING-FLOW (to-do 249): the Flow window drawn ON the real Device Mapping Editor screenshot
(dme-reference-editing.png, taken 2026-12-23 from the installed 2.0.7 through gremlin-ctl), so it
keeps that editor's frame: menu bar, left and right panels with pin and fold buttons, the canvas, the
status bar. The panels' contents and the canvas are painted over with the Flow window's parts and
the decisions so far (A-E.2). A concept for choosing, not a layout to approve.
Run: python -I mock_flow_dme_style.py <out folder>"""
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
CANVAS, DOT, LANE = (20, 20, 23), (48, 48, 54), (27, 27, 31)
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
marks.append((1, 530, 24))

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
d.rectangle((400, 56, 1812, 1166), fill=(0, 0, 0))
d.rectangle((405, 60, 1808, 1162), fill=CANVAS)
for gx in range(425, 1808, 30):
    for gy in range(80, 1162, 30):
        d.point((gx, gy), fill=DOT)
d.rounded_rectangle((420, 74, 860, 110), radius=18, fill=(40, 52, 98))
d.text((438, 79), "Showing: T.16000M · Button 3", font=f20, fill=TEXT)
d.rounded_rectangle((870, 74, 1060, 110), radius=18, fill=(51, 51, 51))
d.text((888, 79), "Show everything", font=f20, fill=TEXT)
marks.append((3, 420, 92))


def lane(y0, y1, label):
    d.rectangle((420, y0, 1792, y1), fill=LANE, outline=(52, 52, 58))
    d.text((436, y0 + 8), label, font=f18, fill=MUTED)


def box(x, y, title, sub, kind="action", edge=BORDER, outs=None, w=None, dashed=False):
    fill = {"input": (30, 38, 60), "gate": (34, 34, 40), "action": (36, 36, 41), "output": (30, 44, 36)}[kind]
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
        d.rounded_rectangle(b, radius=10, fill=fill, outline=edge, width=3)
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


def wire(a, b, col=(110, 110, 120), width=4, label=None):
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


lane(130, 640, "Mode Default")
b3 = box(450, 300, "T.16000M · Button 3", "your control", "input")
mg = box(760, 300, "Mode: Default", "active (drawn)", "gate", edge=(90, 90, 100), dashed=True)
tp = box(1000, 300, "Tempo", "short 300 ms", "action", edge=BLUE, outs=["short", "long"], w=200)
st = box(1310, 170, "Smart Toggle", "one memory", "action")
k5 = box(1310, 400, "Map to Keyboard", "F5", "output")
wt = box(1580, 400, "Wait", "200 ms · held", "action", w=190)
wire(b3["out"], mg["in"])
wire(mg["out"], tp["in"])
wire(tp["short"], st["in"], BLUE, 5)
wire(tp["long"], k5["in"])
wire(k5["out"], wt["in"])
# the loop: from Wait's out, under the row, back into Map to Keyboard's in
lx, ly = wt["out"]
kx, ky = k5["in"]
d.line([(lx, ly), (lx + 14, ly), (lx + 14, ly + 80), (kx - 30, ly + 80), (kx - 30, ky), (kx, ky)], fill=(110, 110, 120), width=4, joint="curve")
d.text((1420, 528), "loop through the Wait box", font=f15, fill=MUTED)
marks.append((4, 1000, 296))

lane(660, 1150, "Mode Combat · inherits from Default")
box(450, 760, "Button 3 · inherited from Default", "runs Default's path (no box of its own)", "input", edge=(90, 90, 100), dashed=True)
cb = box(450, 900, "T.16000M · Button 4", "Combat's own", "input")
cm = box(800, 900, "Mode: Combat", "not active (drawn)", "gate", edge=(90, 90, 100), dashed=True)
cv = box(1100, 900, "Map to vJoy", "vJoy 1 · Button 6", "output")
wire(cb["out"], cm["in"]); wire(cm["out"], cv["in"])
marks.append((5, 800, 896))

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
d.text((10, 1178), "View 100%    Mode Default    Last change: Add wire Tempo (short) → Smart Toggle    Profile file …\\profiles\\test profile Gremlin Platforms.xml",
       font=f18, fill=TEXT)
marks.append((7, 1520, 1188))

# ---- legend band
notes = [
    (1, "The Device Mapping Editor's frame kept: its menu bar (File, Edit, View, Insert, Arrange, Help; Undo and Redo in Edit, Ctrl+Z), \"Not running\" at the right."),
    (2, "Left panel, where the editor has its Chips pool: the Setup tree of controls, folded per device; drag a control onto the chart or onto an open end."),
    (3, "The canvas: \"Showing: Button 3\" or Show everything; a dotted grid instead of the rulers; mode lanes with drawn Mode gates (dashed, not saved)."),
    (4, "Boxes and wires as decided: a value-changing box's own out point, one memory per box, a loop only through a Wait box."),
    (5, "Combat inherits Button 3 from Default and has its own Button 4: inheritance and its override as today."),
    (6, "Right panel, where the editor has Layers: the Action Library's items docked, with Show filters like Layers' chips; (i) opens the item in the Library."),
    (7, "The status bar as in the editor: zoom, mode, the last change (what Undo would take back) and the profile file."),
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
im.save(OUT / "flow-dme-style.png")
print(OUT / "flow-dme-style.png", im.size)
