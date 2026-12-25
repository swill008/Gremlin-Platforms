"""Layout presets and Reset Layout: L1 presets, L2 the Setup tree's menu, L3 the map's and menu bar's menus.
Chips, the Setup tree, the map and the Arrange menu are cut from real screenshots; only lines, band
frames, notes and the new menu rows are drawn.
Run: uv run --python 3.12 --with pillow python -I layout.py <review/layout> <scratch> <review/leaders>
"""
import os
import sys
from PIL import Image, ImageDraw, ImageFont

D, S, LD = sys.argv[1], sys.argv[2], sys.argv[3]
mp = Image.open(f"{S}/map-central-initial.png").convert("RGB")
setup = Image.open(f"{S}/setup-panel-and-map.png").convert("RGB")
RA = Image.open(f"{LD}/real-menu-arrange.png").convert("RGB")
RM = Image.open(f"{LD}/real-row-menu.png").convert("RGB")
BG, LINE = (9, 9, 11), (198, 198, 200)
MBG, MBORDER, MSHADE, MSEP, MTEXT, MHL = (39, 39, 42), (82, 82, 91), (24, 24, 27), (63, 63, 70), (232, 232, 236), (47, 75, 107)
ARROW = RM.crop((125, 718, 133, 725))


def font(size, bold=False):
    p = f"/usr/share/fonts/truetype/noto/NotoSans-{'Bold' if bold else 'Regular'}.ttf"
    if not os.path.exists(p):
        p = f"/usr/share/fonts/truetype/dejavu/DejaVuSans{'-Bold' if bold else ''}.ttf"
    return ImageFont.truetype(p, size)


# ---- real chips (map-central-initial.png) ----
CY = {"X Axis": 44, "Y Axis": 103, "Button 1": 397, "Button 2": 449, "Button 3": 501, "Button 4": 553,
      "Button 5": 605, "Button 6": 657}


def chip_span(cy, x0, x1):
    """The chip's own columns: many lit pixels top to bottom (a trunk line or dot has few)."""
    cols = [x for x in range(x0, x1)
            if sum(1 for y in range(cy - 15, cy + 16) if sum(mp.getpixel((x, y))) > 60) > 14]
    return min(cols), max(cols) + 1


def ctrl(name):
    a, b = chip_span(CY[name], 40, 139)          # stop short of the trunk line at x 142
    return mp.crop((a, CY[name] - 20, b, CY[name] + 21))


def mapc(name):
    rows = [y for y in range(CY[name] - 30, CY[name] + 30) if sum(mp.getpixel((470, y))) > 60]
    cy = (min(rows) + max(rows)) // 2               # the Map chips sit a few pixels higher than their controls
    a, b = chip_span(cy, 400, 570)
    return mp.crop((a, cy - 20, b, cy + 21))


MODE = mp.crop((178, 760, 259, 792))
claim = mp.crop((274, 760, 355, 792)).copy()
px = claim.load()
for y in range(claim.height):
    for x in range(claim.width):
        r, g, b = px[x, y]
        if b > r + 40:                       # the selected Claim's blue dashes -> the plain grey
            px[x, y] = (82, 82, 91)
CLAIM = claim
PATHS = ["X Axis", "Y Axis", "Button 1", "Button 2", "Button 3", "Button 4", "Button 5", "Button 6"]


def path_row(im, d, x, y, name):
    """control -> Mode -> Claim -> Map, left to right; y is the row centre."""
    c, mo, cl, mc = ctrl(name), MODE, CLAIM, mapc(name)
    xs = [x, x + 150, x + 260, x + 370]
    im.paste(c, (xs[0], y - c.height // 2))
    im.paste(mo, (xs[1], y - mo.height // 2))
    im.paste(cl, (xs[2], y - cl.height // 2))
    im.paste(mc, (xs[3], y - mc.height // 2))
    for a, b in ((xs[0] + c.width - 4, xs[1]), (xs[1] + mo.width, xs[2]), (xs[2] + cl.width, xs[3] + 2)):
        d.line([(a, y), (b, y)], fill=LINE, width=2)
    return xs[3] + mc.width


def panel(title, w, h):
    im = Image.new("RGB", (w, h), BG)
    d = ImageDraw.Draw(im)
    d.text((18, 12), title, fill=(235, 235, 235), font=font(20, True))
    return im, d


def band(d, x0, y0, x1, y1, label):
    d.rounded_rectangle([x0, y0, x1, y1], radius=10, outline=(70, 70, 78), width=2, fill=(16, 16, 19))
    d.text((x0 + 12, y0 + 6), label, fill=(190, 190, 200), font=font(15, True))


# ---------- L1: four presets ----------
P = []
im, d = panel("Left to Right (today)", 640, 560)
for i, n in enumerate(PATHS):
    path_row(im, d, 30, 80 + 58 * i, n)
P.append(im)

im, d = panel("Top to Bottom", 1240, 560)
for i, n in enumerate(PATHS):
    x = 22 + 152 * i
    items = [ctrl(n), MODE, CLAIM, mapc(n)]
    ys = [70, 200, 300, 420]
    cx = x + 74
    for it, y in zip(items, ys):
        im.paste(it, (cx - it.width // 2, y))
    for (it, y), (it2, y2) in zip(zip(items, ys), list(zip(items, ys))[1:]):
        d.line([(cx, y + it.height), (cx, y2)], fill=LINE, width=2)
P.append(im)

im, d = panel("Bands by Mode", 640, 640)
band(d, 16, 52, 624, 330, "Default")
for i, n in enumerate(PATHS[:4]):
    path_row(im, d, 34, 110 + 56 * i, n)
band(d, 16, 346, 624, 624, "Combat")
for i, n in enumerate(PATHS[4:]):                                   # Combat's rows: copies of real rows
    path_row(im, d, 34, 404 + 56 * i, n)
P.append(im)

im, d = panel("Bands by Device", 640, 640)
band(d, 16, 52, 624, 214, "VKBsim Gladiator EVO R")
for i, n in enumerate(PATHS[:2]):
    path_row(im, d, 34, 110 + 56 * i, n)
band(d, 16, 230, 624, 624, "VKBsim Gladiator EVO OT L")
for i, n in enumerate(PATHS[2:]):
    path_row(im, d, 34, 288 + 56 * i, n)
P.append(im)

gap = 20
L1 = Image.new("RGB", (P[0].width + P[1].width + gap * 3, max(P[0].height, P[1].height) + max(P[2].height, P[3].height) + gap * 3), (40, 40, 40))
L1.paste(P[0], (gap, gap)); L1.paste(P[1], (P[0].width + gap * 2, gap))
y2 = max(P[0].height, P[1].height) + gap * 2
L1.paste(P[2], (gap, y2)); L1.paste(P[3], (P[2].width + gap * 2, y2))
L1.save(f"{D}/L1-presets.png")


# ---------- the menu in the program's style ----------
ROW = 24


def menu(rows, width=230, hl=None):
    h = 6 + sum(9 if r[0] == "sep" else ROW for r in rows)
    m = Image.new("RGB", (width + 2, h + 2), MSHADE)
    dm = ImageDraw.Draw(m)
    dm.rectangle([0, 0, width - 1, h - 1], fill=MBG, outline=MBORDER)
    y = 4
    for r in rows:
        if r[0] == "sep":
            dm.line([(5, y + 4), (width - 6, y + 4)], fill=MSEP); y += 9; continue
        if hl and r[1] == hl:
            dm.rectangle([2, y, width - 3, y + ROW - 1], fill=MHL)
        if r[0] == "sub":
            m.paste(ARROW, (11, y + 9)); dm.text((26, y + 3), r[1], fill=MTEXT, font=font(14))
        elif r[0] == "dim":
            dm.text((10, y + 3), r[1], fill=(110, 110, 119), font=font(14))
        else:
            dm.text((10, y + 3), r[1], fill=MTEXT, font=font(14))
        y += ROW
    return m


def row_y(rows, label):
    y = 4
    for r in rows:
        if r[0] != "sep" and r[1] == label:
            return y
        y += 9 if r[0] == "sep" else ROW


PRESETS = [("item", "Left to Right"), ("item", "Top to Bottom"), ("item", "Bands by Mode"), ("item", "Bands by Device")]
CTX = [("sub", "Layout"), ("item", "Reset Layout")]
note_f = font(14)

# ---------- L2: the Setup tree's right-click on X Axis ----------
L2 = setup.crop((0, 0, 820, 560)).copy()
p = L2.load()
def near(c, ref, t=14):
    return sum(abs(a - b) for a, b in zip(c, ref)) < t


for y in range(332, 360):                        # X Rotation back to a plain row
    for x in range(8, 250):
        if near(p[x, y], (31, 43, 55)) or near(p[x, y], (45, 60, 78), 30):
            p[x, y] = (24, 24, 26)
for y in range(263, 287):                        # X Axis: the right-clicked row
    for x in range(11, 247):
        if near(p[x, y], (24, 24, 26)):
            p[x, y] = (31, 43, 55)
d = ImageDraw.Draw(L2)
cm = menu(CTX, width=170, hl="Layout")
mx, my = 140, 282
L2.paste(cm, (mx, my))
sub = menu(PRESETS, width=180)
L2.paste(sub, (mx + cm.width - 4, my + row_y(CTX, "Layout") - 4))
d.text((mx, my + cm.height + 92), "acts on X Axis's paths; on a group row (Axes) on all its controls;",
       fill=(200, 200, 205), font=note_f)
d.text((mx, my + cm.height + 112), "on a device row on the whole device", fill=(200, 200, 205), font=note_f)
L2.save(f"{D}/L2-setup-menu.png")

# ---------- L3: the map's right-click on empty map, and the menu bar ----------
L3 = Image.new("RGB", (1200, 560), BG)
L3.paste(setup.crop((0, 30, 560, 60)), (0, 0))                      # the real menu bar strip
d = ImageDraw.Draw(L3)
# Arrange open: the real menu's rows with Reset Layout and Layout inserted after Tidy Selection
arr = RA.crop((213, 32, 402, 350))
top, bot = arr.crop((0, 0, arr.width, 56)), arr.crop((0, 56, arr.width, arr.height))
new = Image.new("RGB", (arr.width, ROW * 2))
dn = ImageDraw.Draw(new)
dn.rectangle([0, 0, arr.width - 1, new.height - 1], fill=MBG)
dn.line([(0, 0), (0, new.height)], fill=MBORDER); dn.line([(arr.width - 1, 0), (arr.width - 1, new.height)], fill=MBORDER)
dn.text((14, 3), "Reset Layout", fill=MTEXT, font=font(14))
new.paste(ARROW, (14, ROW + 9)); dn.text((29, ROW + 3), "Layout", fill=MTEXT, font=font(14))
arrange = Image.new("RGB", (arr.width, arr.height + new.height))
arrange.paste(top, (0, 0)); arrange.paste(new, (0, 56)); arrange.paste(bot, (0, 56 + new.height))
ax = 221                                                             # under "Arrange" in this strip
d.rectangle([ax - 6, 0, ax + 72, 29], fill=MHL)
d.text((ax, 4), "Arrange", fill=(240, 240, 240), font=font(15))
L3.paste(arrange, (ax - 8, 30))
d.text((ax - 8, 30 + arrange.height + 8), "Arrange: Reset Layout and Layout after Tidy", fill=(170, 170, 175), font=note_f)
# Options: Default Layout
opt_rows = [("item", "Switch the Map to the Control You Move"), ("sub", "Text Size"), ("item", "Reset Text Sizes"),
            ("sub", "Leader Defaults"), ("sep",), ("sub", "Default Layout")]
om = menu(opt_rows, width=300, hl="Default Layout")
L3.paste(om, (470, 30))
osub = menu(PRESETS, width=170)
L3.paste(osub, (470 + om.width - 4, 30 + row_y(opt_rows, "Default Layout") - 4))
d.text((470, 30 + row_y(opt_rows, "Default Layout") + osub.height + 12), "Options: Default Layout (new maps start this way)", fill=(170, 170, 175), font=note_f)
# the map's right-click on empty map
mapx = 640
L3.paste(setup.crop((300, 560, 300 + 560, 560 + 230)), (mapx, 300))      # a piece of empty map
cm = menu(CTX, width=170, hl="Layout")
L3.paste(cm, (mapx + 60, 330))
sub = menu(PRESETS, width=180)
L3.paste(sub, (mapx + 60 + cm.width - 4, 330 + row_y(CTX, "Layout") - 4))
d.text((mapx + 60, 330 + cm.height + 100), "empty map = everything; on a box = its control;", fill=(200, 200, 205), font=note_f)
d.text((mapx + 60, 330 + cm.height + 120), "on a selection = the selection", fill=(200, 200, 205), font=note_f)
L3.save(f"{D}/L3-map-menu.png")

# ---------- sheet ----------
gap = 24
w = max(L1.width, L2.width + L3.width + gap)
sheet = Image.new("RGB", (w + gap * 2, L1.height + max(L2.height, L3.height) + gap * 3), (40, 40, 40))
sheet.paste(L1, (gap, gap))
sheet.paste(L2, (gap, L1.height + gap * 2))
sheet.paste(L3, (gap * 2 + L2.width, L1.height + gap * 2))
sheet.save(f"{D}/layout-sheet.png")
print("saved", L1.size, L2.size, L3.size, sheet.size)
