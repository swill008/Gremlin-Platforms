"""BINDING-FLOW (to-do 249), decision H: the dry run in the Binding Flow Editor (profile stopped):
the real engine built on its own with recorded outputs; you press by hand, set what a Condition tests,
pick the mode; outputs show what they would send. Drawn on the Device Mapping Editor screenshot.
Run: python -I mock_h_dry_run.py <out folder>"""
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
d.rectangle((2120, 6, 2266, 44), fill=MENU)
d.text((2010, 11), "Not running · Dry run", font=f22, fill=(150, 175, 255))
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


# the dry-run bar along the top of the canvas
d.rounded_rectangle((450, 100, 1792, 146), radius=8, fill=(30, 40, 70), outline=BLUE, width=2)
d.text((466, 110), "Dry run: nothing is sent to vJoy, keys, sounds or programs.", font=f20, fill=TEXT)
x = 1080
d.text((x, 110), "Mode", font=f20, fill=MUTED)
d.rounded_rectangle((x + 64, 106, x + 250, 140), radius=4, fill=(16, 16, 18), outline=BORDER)
d.text((x + 76, 110), "Combat", font=f20, fill=TEXT)
d.text((x + 226, 108), "▾", font=fsym, fill=MUTED)
for t, bx in (("Release all", x + 280), ("Stop dry run", x + 450)):
    w = d.textlength(t, font=f20) + 28
    d.rounded_rectangle((bx, 106, bx + w, 140), radius=4, fill=(51, 51, 51))
    d.text((bx + 14, 110), t, font=f20, fill=TEXT)
marks.append((1, 450, 104))
lane(160, 900, "Mode Combat (picked for the dry run)")
# a control pressed by hand
b3 = box(480, 230, "T.16000M · Button 3", "held (click to release)", "input", edge=GREEN)
tp = box(800, 230, "Tempo", "long press (held 0.6 s)", "action", edge=GREEN, outs=["short", "long"], w=230)
k5 = box(1140, 300, "Map to Keyboard", "would press F5", "output", edge=GREEN)
wt = box(1440, 300, "Wait", "200 ms · while held", "action", edge=GREEN, w=200)
v5 = box(1140, 180, "Map to vJoy", "vJoy 1 · Button 5", "output")
wire(b3["out"], tp["in"], GREEN, 5)
wire(tp["short"], v5["in"])
wire(tp["long"], k5["in"], GREEN, 5)
wire(k5["out"], wt["in"], GREEN, 5)
lx, ly = wt["out"]
kx, ky = k5["in"]
d.line([(lx, ly), (lx + 14, ly), (lx + 14, ly + 70), (kx - 30, ly + 70), (kx - 30, ky), (kx, ky)], fill=GREEN, width=4, joint="curve")
d.text((1180, 384), "round 3 · repeats while held", font=f15, fill=(150, 210, 170))
marks.append((2, 480, 226))
# a Condition testing a stick that isn't connected: set by hand
b4 = box(480, 560, "T.16000M · Button 4", "pressed (click)", "input", edge=GREEN)
cd = box(800, 560, "Condition", "EVO R · Button 2 held?  yes", "action", edge=GREEN, outs=["true", "false"], w=270)
v6 = box(1180, 520, "Map to vJoy", "would set vJoy 1 · Button 6 = on", "output", edge=GREEN)
wire(b4["out"], cd["in"], GREEN, 5)
wire(cd["true"], v6["in"], GREEN, 5)
d.rounded_rectangle((800, 650, 1250, 690), radius=8, fill=(26, 26, 30), outline=BORDER)
d.text((814, 657), "EVO R · Button 2 (not connected):", font=f18, fill=MUTED)
d.rounded_rectangle((1110, 655, 1240, 685), radius=4, fill=BLUE)
d.text((1122, 657), "held", font=f18, fill=(255, 255, 255))
d.text((1212, 656), "▾", font=fsym, fill=(255, 255, 255))
marks.append((3, 800, 646))
# an axis moved by hand
xa = box(480, 760, "T.16000M · X Axis", "", "input", edge=GREEN)
d.line((500, 816, 690, 816), fill=MUTED, width=4)
d.ellipse((612, 806, 632, 826), fill=(150, 175, 255))
d.text((640, 790), "0.42", font=f15, fill=TEXT)
rc = box(800, 760, "Response Curve", "0.42 → 0.31", "action", edge=GREEN)
vx = box(1110, 760, "Map to vJoy", "would set vJoy 1 · X Axis = 0.31", "output", edge=GREEN)
wire(xa["out"], rc["in"], GREEN, 5)
wire(rc["out"], vx["in"], GREEN, 5)
marks.append((4, 480, 756))
# what it would have sent, newest first
d.rounded_rectangle((450, 930, 1792, 1140), radius=8, fill=(26, 26, 30), outline=BORDER)
d.text((466, 940), "WOULD SEND (nothing was sent)", font=f15, fill=MUTED)
for i, t in enumerate(("13:58:12.418  Key F5 press · from Wait round 3", "13:58:12.214  Key F5 press · round 2",
                       "13:58:12.010  vJoy 1 Button 6 = on · Button 4 → Condition (true)",
                       "13:58:11.874  vJoy 1 X Axis = 0.31 · X Axis → Response Curve",
                       "13:58:11.802  Key F5 press · Button 3 → Tempo (long)")):
    d.text((466, 966 + i * 32), t, font=f18, fill=TEXT)
marks.append((5, 450, 926))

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
d.text((10, 1178), "View 100%    Showing: T.16000M (3 controls)    Dry run · Mode Combat    Last: Key F5 (Wait round 3)    The profile is stopped.", font=f18, fill=TEXT)
marks.append((7, 1520, 1188))

# ---- legend band
notes = [
    (1, "Dry run, with the profile stopped: the bar says nothing leaves the program; you pick the mode for the run (Combat here); Release all lets go of every held control."),
    (2, "Click a control box to press it, click again to release: Tempo sees a long press, the Wait loop repeats while it's held, all on the real clock."),
    (3, "A Condition's tested control is set by hand, even a stick that isn't connected (EVO R here): held or not held."),
    (4, "An axis gets a small slider; the value travels along the lit links, through the curve."),
    (5, "What it would have sent, newest first, with where each came from. The real engine runs the bindings: same actions, same memory, same timers."),
    (6, "The library stays usable: the profile is stopped, so editing is allowed; an edit rebuilds the dry run."),
    (7, "The status bar: dry run, its mode, the last thing it would have sent."),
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
im.save(OUT / "h-dry-run.png")
print(OUT / "h-dry-run.png", im.size)
