"""BINDING-FLOW (to-do 249): the chart as the main binding editor, drawn ON the real Device Bindings
page (device-bindings-reference.png, taken 2026-12-23 from the installed 2.0.7 through gremlin-ctl).
The control list keeps its rows; the selected control's chart sits where today's tree editor opens.
The X Axis binding shown is the example from the axis-sensitivity mock-ups (Condition with two
Axis Sensitivity boxes), wired as decided (out points, one shared Map to vJoy box).
Run: python -I mock_chart_in_page.py <out folder>"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE
src = Image.open(HERE / "device-bindings-reference.png").convert("RGB")
SW, SH = src.size                     # 2274 x 1482
LEG = 175
im = Image.new("RGB", (SW, SH + LEG), (0, 0, 0))
im.paste(src, (0, 0))
d = ImageDraw.Draw(im)

TEXT, MUTED, DIM, BORDER = (228, 228, 231), (150, 150, 158), (100, 100, 108), (82, 82, 91)
BLUE, GREEN, AMBER, ORANGE = (52, 98, 235), (72, 200, 120), (232, 196, 110), (251, 191, 36)
PANEL, CANVAS, DOT = (24, 24, 27), (16, 16, 19), (44, 44, 50)
F = "C:/Windows/Fonts/"
f15 = ImageFont.truetype(F + "segoeui.ttf", 16)
f18 = ImageFont.truetype(F + "segoeui.ttf", 19)
f20 = ImageFont.truetype(F + "segoeui.ttf", 21)
f20b = ImageFont.truetype(F + "seguisb.ttf", 21)
f24b = ImageFont.truetype(F + "seguisb.ttf", 25)
fsym = ImageFont.truetype(F + "seguisym.ttf", 20)
fmark = ImageFont.truetype(F + "seguisb.ttf", 18)
marks = []

# ---- the list narrows: the selected row (X Axis) is marked; the right part becomes the chart panel
PX0 = 1000
d.rounded_rectangle((25, 590, PX0 - 12, 652), radius=4, outline=BLUE, width=4)
marks.append((1, 40, 596))
# Last change beside Undo / Redo (one shared list, F.2)
d.text((180, 487), "Last change: Add wire Condition (true) → Axis Sensitivity · Precision", font=f18, fill=MUTED)
marks.append((2, 166, 497))

# ---- chart panel
d.rectangle((PX0, 512, SW - 18, 1436), fill=PANEL, outline=BORDER)
d.text((PX0 + 18, 524), "X Axis", font=f24b, fill=TEXT)
d.text((PX0 + 110, 530), "Mode Default · 1 binding", font=f18, fill=MUTED)
x = SW - 30
for t, primary in (("Open in Flow window", True), ("Library", False)):
    w = d.textlength(t, font=f18) + 30
    d.rounded_rectangle((x - w, 522, x, 556), radius=4, fill=BLUE if primary else (51, 51, 51))
    d.text((x - w + 15, 527), t, font=f18, fill=(255, 255, 255) if primary else TEXT)
    x -= w + 10
marks.append((3, x + 4, 539))
CX0, CY0, CX1, CY1 = PX0 + 12, 568, SW - 30, 1424
d.rectangle((CX0, CY0, CX1, CY1), fill=CANVAS, outline=(52, 52, 58))
for gx in range(CX0 + 16, CX1, 26):
    for gy in range(CY0 + 16, CY1, 26):
        d.point((gx, gy), fill=DOT)


def box(x, y, title, sub, kind="action", edge=BORDER, outs=None, w=None):
    fill = {"input": (30, 38, 60), "gate": (34, 34, 40), "action": (36, 36, 41), "output": (30, 44, 36)}[kind]
    w = w or int(max(d.textlength(title, font=f20b), d.textlength(sub, font=f18))) + 36
    b = (x, y, x + w, y + 74)
    d.rounded_rectangle(b, radius=10, fill=fill, outline=edge, width=3)
    d.text((x + 14, y + 9), title, font=f20b, fill=TEXT)
    d.text((x + 14, y + 42), sub, font=f18, fill=MUTED)
    d.ellipse((x - 8, y + 29, x + 8, y + 45), fill=edge)
    ports = {"in": (x, y + 37), "box": b}
    if outs:
        for i, name in enumerate(outs):
            py = y + 21 + i * 32
            d.ellipse((x + w - 8, py - 8, x + w + 8, py + 8), fill=edge)
            d.text((x + w + 12, py - 23), name, font=f15, fill=MUTED)
            ports[name] = (x + w, py)
    else:
        d.ellipse((x + w - 8, y + 29, x + w + 8, y + 45), fill=edge)
        ports["out"] = (x + w, y + 37)
    return ports


def wire(a, b, col=(120, 120, 130), width=4):
    (x1, y1), (x2, y2) = a, b
    pts = []
    for i in range(41):
        t = i / 40
        cx = x1 + (x2 - x1) * 0.5
        bx = (1 - t) ** 3 * x1 + 3 * (1 - t) ** 2 * t * cx + 3 * (1 - t) * t ** 2 * cx + t ** 3 * x2
        by = (1 - t) ** 3 * y1 + 3 * (1 - t) ** 2 * t * y1 + 3 * (1 - t) * t ** 2 * y2 + t ** 3 * y2
        pts.append((bx, by))
    d.line(pts, fill=col, width=width, joint="curve")


d.text((CX0 + 14, CY0 + 10), "Mode Default (the page's mode)", font=f18, fill=MUTED)
xa = box(CX0 + 20, 800, "VKBSim NXT · X Axis", "axis", "input")
cd = box(CX0 + 300, 800, "Condition", "All · Button 5 pressed", "action", outs=["true", "false"])
sp = box(CX0 + 600, 660, "Axis Sensitivity", "Precision · curve 60 · 40 %", "action")
sn = box(CX0 + 600, 950, "Axis Sensitivity", "Normal · curve 20 · 100 %", "action")
mv = box(CX0 + 960, 800, "Map to vJoy", "vJoy 3 · X Axis", "output", w=230)
wire(xa["out"], cd["in"])
wire(cd["true"], sp["in"], BLUE, 5)
wire(cd["false"], sn["in"])
wire(sp["out"], mv["in"])
wire(sn["out"], mv["in"])
d.text((mv["box"][0] - 10, mv["box"][3] + 10), "one box, two wires in", font=f15, fill=MUTED)
marks.append((4, mv["box"][2] - 10, mv["box"][1] - 6))
d.text((CX0 + 14, CY1 - 34), "Double-click a box to open its settings (the same editor as today). Drag from the Library to add.", font=f18, fill=MUTED)
marks.append((5, CX0 + 4, CY1 - 24))

# ---- legend band
notes = [
    (1, "The page keeps its control list, filters and groups; picking a row (X Axis here) shows that control's binding as a chart, instead of the tree opening under the row."),
    (2, "Undo and Redo stay where they are, now one shared list with the Flow window (decision F.2); the last change is named beside them."),
    (3, "Open in Flow window shows the same chart in the big window, with the whole setup; Library opens the Action Library's items beside the chart."),
    (4, "The binding as wires: the Condition's true and false points, each Axis Sensitivity's own out point, one Map to vJoy box with two wires in."),
    (5, "Each box opens its action's own settings (the 31 editors stay); today's tree editor (ActionPane, ActionNode, …) is removed."),
    (None, "The same change on the Keyboard, Logical Device and OSC pages. The X Axis binding shown is an example (the axis-sensitivity mock-up's), not this profile's."),
]
yy = SH + 10
for n, t in notes:
    if n is not None:
        d.ellipse((14, yy + 2, 38, yy + 26), fill=ORANGE)
        d.text((26 - d.textlength(str(n), font=fmark) / 2, yy + 3), str(n), font=fmark, fill=(0, 0, 0))
    d.text((50, yy + 2), t, font=f18, fill=TEXT)
    yy += 26
for n, mx, my in marks:
    d.ellipse((mx - 14, my - 14, mx + 14, my + 14), fill=ORANGE)
    d.text((mx - d.textlength(str(n), font=fmark) / 2, my - 12), str(n), font=fmark, fill=(0, 0, 0))
im.save(OUT / "chart-in-device-bindings.png")
print(OUT / "chart-in-device-bindings.png", im.size)
