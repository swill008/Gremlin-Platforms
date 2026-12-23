"""BINDING-FLOW (to-do 249), decision G: the live layer while the profile runs, drawn on the Device
Mapping Editor screenshot like g-live-layer.png: the last press lit, a stop with its reason, axis
values on wires at the axis rate, a step's time on hover, the end-to-end time in the status bar.
Run: python -I mock_g_live.py <out folder>"""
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
d.rectangle((2120, 6, 2266, 44), fill=MENU)
d.text((2170, 11), "Running", font=f22, fill=GREEN)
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

# ---- canvas: rulers and the device picture go; a dotted grid, mode lanes, the boxes
d.rectangle((400, 56, 1812, 1166), fill=(0, 0, 0))
d.rectangle((405, 60, 1808, 1162), fill=CANVAS)
for gx in range(425, 1808, 30):
    for gy in range(80, 1162, 30):
        d.point((gx, gy), fill=DOT)
d.rounded_rectangle((420, 74, 860, 110), radius=18, fill=(40, 52, 98))
d.text((438, 79), "Showing: T.16000M (3 controls)", font=f20, fill=TEXT)
d.rounded_rectangle((870, 74, 1060, 110), radius=18, fill=(51, 51, 51))
d.text((888, 79), "Show everything", font=f20, fill=TEXT)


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


lane(130, 1150, "Mode Default (current)")
# 1. the last press, lit
b3 = box(450, 190, "T.16000M · Button 3", "pressed", "input", edge=GREEN)
tp = box(760, 190, "Tempo", "short press", "action", edge=GREEN, outs=["short", "long"], w=200)
st = box(1070, 120, "Smart Toggle", "now on", "action", edge=GREEN)
k5 = box(1070, 270, "Map to Keyboard", "F5", "output")
v5 = box(1380, 120, "Map to vJoy", "vJoy 1 · Button 5 = on", "output", edge=GREEN)
wire(b3["out"], tp["in"], GREEN, 5)
wire(tp["short"], st["in"], GREEN, 5)
wire(tp["long"], k5["in"])
wire(st["out"], v5["in"], GREEN, 5)
marks.append((1, 450, 186))
# hover on a wire: that step's time
hx, hy = 690, 122
d.rounded_rectangle((hx, hy, hx + 300, hy + 34), radius=6, fill=(36, 36, 41), outline=BORDER)
d.text((hx + 12, hy + 5), "Tempo → Smart Toggle · 0.02 ms", font=f18, fill=TEXT)
marks.append((4, hx + 300, hy + 4))
# 2. a stop with its reason
b4 = box(450, 470, "T.16000M · Button 4", "pressed", "input", edge=GREEN)
cd = box(760, 470, "Condition", "Button 5 held?  no", "action", edge=RED, outs=["true", "false"], w=230)
v6 = box(1100, 430, "Map to vJoy", "vJoy 1 · Button 6", "output")
wire(b4["out"], cd["in"], GREEN, 5)
wire(cd["true"], v6["in"], (110, 50, 50), 3)
d.rounded_rectangle((760, 556, 1240, 590), radius=16, fill=(60, 24, 24), outline=RED, width=2)
d.text((776, 561), "stopped here: Button 5 isn't held (no false wire)", font=f18, fill=TEXT)
marks.append((2, 760, 466))
# 3. an axis: values on the wires, at the axis rate
xa = box(450, 760, "T.16000M · X Axis", "0.42", "input", edge=GREEN)
rc = box(780, 760, "Response Curve", "gentle centre", "action", edge=GREEN)
vx = box(1110, 760, "Map to vJoy", "vJoy 1 · X Axis = 0.31", "output", edge=GREEN)
wire(xa["out"], rc["in"], GREEN, 5)
wire(rc["out"], vx["in"], GREEN, 5)
for (px, py, t) in ((690, 780, "0.42"), (1030, 780, "0.31")):
    d.rounded_rectangle((px - 32, py - 16, px + 32, py + 14), radius=12, fill=(20, 40, 28), outline=GREEN, width=2)
    d.text((px - 20, py - 14), t, font=f18, fill=TEXT)
d.text((450, 850), "axis values update at most 10 times a second (Trace's axis rate, 0.1-50)", font=f15, fill=MUTED)
marks.append((3, 450, 756))
d.text((450, 1100), "Fades after 2 s with no new press; only the path the press took is lit.", font=f15, fill=MUTED)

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
        d.text((1866, y + 4), name if len(name) < 24 else name[:22] + "…", font=f20, fill=DIM)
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
d.text((10, 1178), "View 100%    Mode Default    Last press: Button 3 → vJoy 1 Button 5 in 0.06 ms end to end    The profile is running.", font=f18, fill=TEXT)
marks.append((7, 1520, 1188))

# ---- legend band
notes = [
    (1, "The last press is lit: the boxes and wires it went through, green; the wires it didn't take stay grey (Tempo's long, here)."),
    (2, "Where a press stopped, the box turns red and says why, from the same reason record the Trace's Path row and the explainer use."),
    (3, "Axes: the value shows on each lit wire, updated at most at Trace's axis rate (10 a second by default, 0.1 to 50)."),
    (4, "Hovering a wire gives that step's time; the status bar gives the press's total time, end to end."),
    (6, "The library panel is greyed while running (decision F); moving boxes still works (F question 3)."),
    (7, "The status bar: the last press, its end-to-end time, and the running note."),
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
im.save(OUT / "g-live-layer.png")
print(OUT / "g-live-layer.png", im.size)
