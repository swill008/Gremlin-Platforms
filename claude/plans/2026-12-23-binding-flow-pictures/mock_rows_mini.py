"""BINDING-FLOW (to-do 249): the user's idea (2026-12-23): Device Bindings rows show a small picture
of each binding; editing opens the Flow window. Drawn ON the real page (device-bindings-reference.png,
2.0.7, VKBSim NXT). Plain bindings keep today's output chip; the others get a small path of tags,
forks drawn as a split, loops as a turn-back arrow. The bindings on rows X Axis and Buttons 2-5 are
examples, not this profile's. Run: python -I mock_rows_mini.py <out folder>"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE
src = Image.open(HERE / "device-bindings-reference.png").convert("RGB")
SW, SH = src.size
LEG = 175
im = Image.new("RGB", (SW, SH + LEG), (0, 0, 0))
im.paste(src, (0, 0))
d = ImageDraw.Draw(im)

ROW = (24, 24, 27)
TEXT, MUTED, BORDER = (228, 228, 231), (150, 150, 158), (70, 70, 78)
SALMON, BLUE, ORANGE, GREEN = (232, 140, 118), (52, 98, 235), (251, 191, 36), (72, 200, 120)
F = "C:/Windows/Fonts/"
f15 = ImageFont.truetype(F + "segoeui.ttf", 16)
f17 = ImageFont.truetype(F + "segoeui.ttf", 18)
f18 = ImageFont.truetype(F + "segoeui.ttf", 19)
f20b = ImageFont.truetype(F + "seguisb.ttf", 21)
fmono = ImageFont.truetype(F + "consola.ttf", 17)
fmark = ImageFont.truetype(F + "seguisb.ttf", 18)
fsym = ImageFont.truetype(F + "seguisym.ttf", 20)
marks = []
CY = {"x": 620, "b2": 908, "b3": 980, "b4": 1052, "b5": 1124}


def clear(cy):
    d.rectangle((395, cy - 24, 2236, cy + 22), fill=ROW)


def tag(x, cy, text, kind="action"):
    """A small tag for one box; returns its right edge and centre y."""
    font = fmono if kind == "output" else f17
    w = int(d.textlength(text, font=font)) + 18
    fill, edge, col = {"action": ((36, 36, 41), BORDER, TEXT), "output": ((30, 30, 34), (70, 70, 78), SALMON),
                       "key": ((30, 30, 34), (70, 70, 78), SALMON)}[kind]
    d.rounded_rectangle((x, cy - 13, x + w, cy + 13), radius=6, fill=fill, outline=edge, width=2)
    d.text((x + 9, cy - 11 if kind != "output" else cy - 9), text, font=font, fill=col)
    return x + w


def arrow(x1, y1, x2, y2):
    d.line((x1, y1, x2, y2), fill=MUTED, width=2)
    d.polygon([(x2, y2), (x2 - 7, y2 - 4), (x2 - 7, y2 + 4)], fill=MUTED)


def fork(x, cy, upper, lower, join=None):
    """A split into two small rows; optionally joining again into one output tag."""
    d.line((x, cy, x + 14, cy), fill=MUTED, width=2)
    d.line((x + 14, cy - 12, x + 14, cy + 12), fill=MUTED, width=2)
    ends = []
    for dy, items in ((-12, upper), (12, lower)):
        xx = x + 14
        arrow(xx, cy + dy, xx + 16, cy + dy)
        xx += 18
        for text, kind in items:
            xx = tag(xx, cy + dy, text, kind) + 6
            if (text, kind) != items[-1]:
                arrow(xx - 4, cy + dy, xx + 12, cy + dy)
                xx += 14
        ends.append((xx, cy + dy))
    right = max(e[0] for e in ends)
    if join:
        for ex, ey in ends:
            d.line((ex, ey, right + 10, ey), fill=MUTED, width=2)
        d.line((right + 10, cy - 12, right + 10, cy + 12), fill=MUTED, width=2)
        arrow(right + 10, cy, right + 28, cy)
        return tag(right + 30, cy, join, "output")
    return right


# X Axis: Condition, split into two Axis Sensitivity tags, joining into one vJoy output
cy = CY["x"]
clear(cy)
x = tag(400, cy, "Condition · Button 5")
fork(x + 6, cy, [("Axis Sensitivity · Precision", "action")], [("Axis Sensitivity · Normal", "action")], join="vJoy 3 · X Axis")
marks.append((2, 392, cy - 26))
# Button 2: Tempo, short to vJoy, long to a key
cy = CY["b2"]
clear(cy)
x = tag(400, cy, "Tempo · 300 ms")
fork(x + 6, cy, [("short", "action"), ("vJoy 3 · Button 2", "output")], [("long", "action"), ("Key F5", "key")])
# Button 3: Smart Toggle then vJoy
cy = CY["b3"]
clear(cy)
x = tag(400, cy, "Smart Toggle")
arrow(x + 4, cy, x + 24, cy)
tag(x + 26, cy, "vJoy 3 · Button 3", "output")
# Button 4: a loop through a Wait box
cy = CY["b4"]
clear(cy)
x = tag(400, cy, "Key F5", "key")
arrow(x + 4, cy, x + 24, cy)
x2 = tag(x + 26, cy, "Wait · 200 ms · while held")
d.text((x2 + 8, cy - 14), "↺", font=fsym, fill=MUTED)
d.text((x2 + 34, cy - 10), "repeats", font=f15, fill=MUTED)
marks.append((3, x2 + 118, cy))
# Button 5: a mode test
cy = CY["b5"]
clear(cy)
x = tag(400, cy, "Condition · mode is Combat")
fork(x + 6, cy, [("vJoy 3 · Button 5", "output")], [("Key F6", "key")])

# hover card on the X Axis row, with a small picture of the chart and the edit button
hx0, hy0, hx1, hy1 = 1360, 660, 2230, 900
d.rectangle((hx0 + 5, hy0 + 5, hx1 + 5, hy1 + 5), fill=(0, 0, 0))
d.rounded_rectangle((hx0, hy0, hx1, hy1), radius=8, fill=(32, 32, 36), outline=BORDER, width=2)
d.text((hx0 + 16, hy0 + 10), "X Axis · Mode Default · 1 binding", font=f20b, fill=TEXT)


def mini(x, y, w, label, col=(60, 60, 68)):
    d.rounded_rectangle((x, y, x + w, y + 34), radius=5, fill=col, outline=BORDER)
    d.text((x + 8, y + 7), label, font=f15, fill=TEXT)
    return (x, y + 17, x + w, y + 17)


a = mini(hx0 + 20, hy0 + 100, 130, "X Axis", (30, 38, 60))
c = mini(hx0 + 190, hy0 + 100, 120, "Condition")
s1 = mini(hx0 + 350, hy0 + 55, 200, "Sensitivity · Precision")
s2 = mini(hx0 + 350, hy0 + 145, 200, "Sensitivity · Normal")
v = mini(hx0 + 600, hy0 + 100, 160, "vJoy 3 · X Axis", (30, 50, 40))
for (ax, ay, bx, by) in ((a[2], a[1], c[0], c[1]), (c[2], c[1], s1[0], s1[1]), (c[2], c[1], s2[0], s2[1]),
                         (s1[2], s1[1], v[0], v[1]), (s2[2], s2[1], v[0], v[1])):
    d.line((ax, ay, bx, by), fill=MUTED, width=2)
w = d.textlength("Edit in Flow", font=f18) + 30
d.rounded_rectangle((hx1 - 16 - w, hy1 - 48, hx1 - 16, hy1 - 14), radius=4, fill=BLUE)
d.text((hx1 - 16 - w + 15, hy1 - 44), "Edit in Flow", font=f18, fill=(255, 255, 255))
d.text((hx0 + 16, hy1 - 42), "Double-click the row or press Enter to edit it in the Flow window.", font=f15, fill=MUTED)
d.rounded_rectangle((25, 590, 1350, 652), radius=4, outline=BLUE, width=3)
marks.append((4, hx1 - 10, hy0 + 4))
marks.append((1, 610, 836))

notes = [
    (1, "A plain binding (one map) looks as today: its output chip. The binding summary already knows which bindings are plain (core/src/binding_summary.rs)."),
    (2, "Anything more shows a small path: one tag per box, a fork drawn as a split (true / false, short / long), joins drawn back into one output."),
    (3, "A loop through a Wait box shows as a turn-back arrow with \"repeats\"."),
    (4, "Hovering a row shows a small picture of its chart; Edit in Flow, a double-click or Enter opens the Flow window at that control. The tree under the row is gone."),
    (None, "The tags come from the binding summary, the same owner as today's row text and Search's Bindings text. Rows X Axis and Buttons 2-5 are examples, not this profile's."),
]
yy = SH + 10
for n, t in notes:
    if n is not None:
        d.ellipse((14, yy + 2, 38, yy + 26), fill=ORANGE)
        d.text((26 - d.textlength(str(n), font=fmark) / 2, yy + 3), str(n), font=fmark, fill=(0, 0, 0))
    d.text((50, yy + 2), t, font=f18, fill=TEXT)
    yy += 28
for n, mx, my in marks:
    d.ellipse((mx - 14, my - 14, mx + 14, my + 14), fill=ORANGE)
    d.text((mx - d.textlength(str(n), font=fmark) / 2, my - 12), str(n), font=fmark, fill=(0, 0, 0))
im.save(OUT / "rows-with-small-paths.png")
print(OUT / "rows-with-small-paths.png", im.size)
