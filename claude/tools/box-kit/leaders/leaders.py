"""Mock-ups for the Binding Flow Editor's leaders. Boxes, points and the status bar strip are
cut from the real screenshots; only the new line shapes, handles, the pointer and the menu are drawn.
Run: uv run --python 3.12 --with pillow python -I leaders.py <review/leaders> <scratch>
"""
import math
import os
import sys
from PIL import Image, ImageDraw, ImageFont

D, S = sys.argv[1], sys.argv[2]
m = Image.open(f"{S}/map-now.png").convert("RGB")
BG = m.getpixel((1100, 300))                 # the map
LINE = (198, 198, 200)                       # the program's line colour
SEL = (80, 220, 130)                         # the selection green (as the selected box's outline)
DIM = (110, 110, 114)


def font(size, bold=False):
    for p in ("/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf" if bold else "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
              "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf" if bold else "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"):
        if os.path.exists(p):
            return ImageFont.truetype(p, size)
    return ImageFont.load_default()


# real parts (map-now.png coordinates); each box with its own point offsets
DT = m.crop((1222, 576, 1466, 646))          # Double Tap with "single"/"double" labels
DT_IN, DT_SINGLE, DT_DOUBLE = (9, 35), (190, 25), (190, 46)
VJ1 = m.crop((674, 939, 860, 1007))          # Map to vJoy · Button 1
VJ2 = m.crop((900, 1184, 1086, 1252))        # Map to vJoy · Button 2
VJ_IN = (4, 33)
CM = m.crop((900, 1002, 1086, 1070))         # Change Mode
CM_IN = (4, 33)
DAD = m.crop((1472, 810, 1712, 880))         # Dual Axis Deadzone with first/second
DAD_FIRST = (186, 23)
STATUS = Image.open(f"{S}/../g5lib/panel-now.png").convert("RGB").crop((0, 1968, 578, 2000))


def canvas(w=1000, h=440):
    return Image.new("RGB", (w, h), BG)


def put(im, box, x, y):
    im.paste(box, (x, y))
    return x, y


def at(origin, off):
    return origin[0] + off[0], origin[1] + off[1]


def line(d, pts, colour=LINE, width=2, pattern="solid"):
    if pattern == "solid":
        d.line(pts, fill=colour, width=width, joint="curve")
        return
    dash, gap = (10, 7) if pattern == "dashed" else (2, 6)
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        length = math.hypot(x1 - x0, y1 - y0)
        t = 0.0
        while t < length:
            t1 = min(t + dash, length)
            a = (x0 + (x1 - x0) * t / length, y0 + (y1 - y0) * t / length)
            b = (x0 + (x1 - x0) * t1 / length, y0 + (y1 - y0) * t1 / length)
            d.line([a, b], fill=colour, width=width)
            t = t1 + gap


def right_angle(a, b, mid_x=None):
    mx = mid_x if mid_x is not None else (a[0] + b[0]) // 2
    return [a, (mx, a[1]), (mx, b[1]), b]


def curve(a, b, n=40):
    c1, c2 = (a[0] + (b[0] - a[0]) * 0.5, a[1]), (a[0] + (b[0] - a[0]) * 0.5, b[1])
    pts = []
    for i in range(n + 1):
        t = i / n
        x = (1 - t) ** 3 * a[0] + 3 * (1 - t) ** 2 * t * c1[0] + 3 * (1 - t) * t * t * c2[0] + t ** 3 * b[0]
        y = (1 - t) ** 3 * a[1] + 3 * (1 - t) ** 2 * t * c1[1] + 3 * (1 - t) * t * t * c2[1] + t ** 3 * b[1]
        pts.append((x, y))
    return pts


def arrowhead(d, tip, frm, colour, size=11):
    ang = math.atan2(tip[1] - frm[1], tip[0] - frm[0])
    l = (tip[0] - size * math.cos(ang - 0.45), tip[1] - size * math.sin(ang - 0.45))
    r = (tip[0] - size * math.cos(ang + 0.45), tip[1] - size * math.sin(ang + 0.45))
    d.polygon([tip, l, r], fill=colour)


def handle(d, p, r=6, outline=SEL, fill=(240, 240, 240)):
    d.ellipse([p[0] - r, p[1] - r, p[0] + r, p[1] + r], fill=fill, outline=outline, width=2)


def free_end(d, p, colour=DIM):
    d.ellipse([p[0] - 6, p[1] - 6, p[0] + 6, p[1] + 6], outline=colour, width=2, fill=BG)


def pointer(d, p):
    x, y = p
    shape = [(x, y), (x, y + 22), (x + 6, y + 16), (x + 10, y + 26), (x + 14, y + 24), (x + 10, y + 15), (x + 18, y + 15)]
    d.polygon(shape, fill=(255, 255, 255), outline=(0, 0, 0))


def caption(d, text, w):
    d.text((20, 14), text, fill=(230, 230, 230), font=font(18, True))


def status_bar(im, text):
    bar = Image.new("RGB", (im.width, STATUS.height))
    col = STATUS.crop((60, 0, 61, STATUS.height))
    for x in range(im.width):
        bar.paste(col, (x, 0))
    im.paste(bar, (0, im.height - STATUS.height))
    ImageDraw.Draw(im).text((14, im.height - STATUS.height + 6), text, fill=(205, 205, 205), font=font(15))


# ---------- L1: drawing a line ----------
im = canvas()
d = ImageDraw.Draw(im)
caption(d, "Drawing a connection: press on a point, drag, let go on a box's input", im.width)
dt = put(im, DT, 70, 200)
vj = put(im, VJ1, 680, 90)
put(im, VJ2, 680, 300)
start = at(dt, DT_SINGLE)
target = at(vj, VJ_IN)
tip = (target[0] - 14, target[1] + 6)
line(d, right_angle(start, tip, mid_x=start[0] + 140))
handle(d, start, r=4, outline=LINE)
d.ellipse([target[0] - 10, target[1] - 10, target[0] + 10, target[1] + 10], outline=SEL, width=3)
pointer(d, tip)
im.save(f"{D}/L1-drawing.png")
L1 = im

# ---------- L2: a free end, and a refused drop ----------
im = canvas()
d = ImageDraw.Draw(im)
caption(d, "A free end: the line is drawn loose and does nothing in the Run", im.width)
dt = put(im, DT, 70, 160)
put(im, VJ1, 680, 90)
a = at(dt, DT_DOUBLE)
end = (560, 330)
line(d, right_angle(a, end, mid_x=a[0] + 90), colour=DIM, pattern="dashed")
free_end(d, end)
d.text((end[0] + 14, end[1] - 10), "free end", fill=DIM, font=font(14))
status_bar(im, "Axis Delta takes an axis; this point sends a button.")
im.save(f"{D}/L2-free-end.png")
L2 = im

# ---------- L3: line styles ----------
im = canvas(1000, 480)
d = ImageDraw.Draw(im)
caption(d, "Per-line style: right-angle (default), straight dashed with an arrowhead, curved dotted", im.width)
dt = put(im, DT, 60, 120)
dad = put(im, DAD, 60, 330)
v1 = put(im, VJ1, 720, 70)
v2 = put(im, VJ2, 720, 200)
cm = put(im, CM, 720, 360)
s1, e1 = at(dt, DT_SINGLE), at(v1, VJ_IN)
bend_x = s1[0] + 170
line(d, right_angle(s1, e1, mid_x=bend_x))
handle(d, (bend_x, (s1[1] + e1[1]) // 2))           # a bend point you can drag
s2, e2 = at(dt, DT_DOUBLE), at(v2, VJ_IN)
line(d, [s2, (e2[0] - 2, e2[1])], pattern="dashed")
arrowhead(d, (e2[0] - 1, e2[1]), s2, LINE)
s3, e3 = at(dad, DAD_FIRST), at(cm, CM_IN)
ORANGE = (245, 165, 36)
line(d, curve(s3, e3), colour=ORANGE, width=3, pattern="dotted")
im.save(f"{D}/L3-styles.png")
L3 = im

# ---------- the program's real menu style (sampled from real-row-menu.png / real-menu-arrange.png) ----------
RM = Image.open(f"{D}/real-row-menu.png").convert("RGB")
RA = Image.open(f"{D}/real-menu-arrange.png").convert("RGB")
MBG, MBORDER, MSHADE, MSEP = (39, 39, 42), (82, 82, 91), (24, 24, 27), (63, 63, 70)
MTEXT, MHL = (232, 232, 236), (47, 75, 107)
ARROW = RM.crop((125, 718, 133, 725))          # the real submenu triangle
ROW = 24
MF, MFB = font(14), font(14, True)


def menu(rows, width=250, hl=None):
    """rows: ("head", text) | ("item", text) | ("sub", text) | ("tick", text, on) | ("sep",)"""
    h = 6 + sum(9 if r[0] == "sep" else ROW for r in rows)
    im = Image.new("RGB", (width + 2, h + 2), MSHADE)
    d = ImageDraw.Draw(im)
    d.rectangle([0, 0, width - 1, h - 1], fill=MBG, outline=MBORDER)
    y = 4
    for r in rows:
        if r[0] == "sep":
            d.line([(5, y + 4), (width - 6, y + 4)], fill=MSEP)
            y += 9
            continue
        if hl is not None and r[1] == hl:
            d.rectangle([2, y, width - 3, y + ROW - 1], fill=MHL)
        if r[0] == "head":
            d.text((10, y + 3), r[1], fill=MTEXT, font=MFB)
            d.line([(5, y + ROW - 1), (width - 6, y + ROW - 1)], fill=MSEP)
        elif r[0] == "sub":
            im.paste(ARROW, (11, y + 9))
            d.text((26, y + 3), r[1], fill=MTEXT, font=MF)
        elif r[0] == "tick":
            if r[2]:
                d.text((9, y + 2), "✓", fill=MTEXT, font=ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 14))
            d.text((26, y + 3), r[1], fill=MTEXT, font=MF)
        else:
            d.text((10, y + 3), r[1], fill=MTEXT, font=MF)
        y += ROW
    return im


LEADER_ROWS = [("head", "Leader"), ("item", "Leader Color…"), ("sub", "Weight"),
               ("item", "Add Straight Spine"), ("item", "Add Curved Spine"),
               ("sub", "This Segment"), ("sub", "All Segments"),
               ("item", "Clear All Spines"), ("item", "Delete Spine"), ("item", "Delete Leader"),
               ("sep",), ("head", "Leader Ends"), ("item", "Detach Output End"), ("item", "Detach Input End"),
               ("sep",), ("sub", "Outline"), ("sub", "Arrowheads")]
SEG_ROWS = [("tick", "Curved", False), ("tick", "Straight", False), ("tick", "Right-Angle", True)]


def row_y(rows, label):
    y = 4
    for r in rows:
        if r[0] != "sep" and r[1] == label:
            return y
        y += 9 if r[0] == "sep" else ROW


# ---------- L4: the right-click menu on a line (real style, the Mapping Editor's names) ----------
im = canvas(1000, 520)
d = ImageDraw.Draw(im)
caption(d, "Right-click a line: the Device Mapping Editor's leader menu", im.width)
dt = put(im, DT, 60, 150)
v1 = put(im, VJ1, 720, 110)
s1, e1 = at(dt, DT_SINGLE), at(v1, VJ_IN)
line(d, right_angle(s1, e1, mid_x=s1[0] + 170), colour=SEL, width=3)
click = (s1[0] + 150, s1[1])
mn = menu(LEADER_ROWS, hl="This Segment")
mx, my = click[0] + 6, 70
im.paste(mn, (mx, my))
sub = menu(SEG_ROWS, width=170)
im.paste(sub, (mx + mn.width - 6, my + row_y(LEADER_ROWS, "This Segment") - 4))
pointer(d, click)
im.save(f"{D}/L4-line-menu.png")
L4 = im

# ---------- L5: the menu bar's new Leader menu (after Arrange, before Options) ----------
bar_h = 32
src = RA.crop((0, 0, 1000, 560))
im = src.copy()
# the Arrange menu is closed: its area takes the same panel / map columns from lower down
cover = RA.crop((257, 32 + 500, 402, 350 + 500))   # the map and its ruler, from lower down
im.paste(cover, (257, 32))
for y in range(32, 350):                       # the Setup panel's rows carry on to its edge
    c = RA.crop((205, y, 206, y + 1))
    for x in range(213, 252):
        im.paste(c, (x, y))
    if 68 <= y <= 100:                         # the Find box's right edge: its own left edge, mirrored
        im.paste(RA.crop((8, y, 13, y + 1)).transpose(Image.FLIP_LEFT_RIGHT), (252, y))
    else:
        for x in range(252, 257):
            im.paste(c, (x, y))
    im.paste(RA.crop((257 - 0, y + 500, 258, y + 501)), (257, y))
rp = im.load()
for y in range(32, 350):                       # no ruler numbers under the closed menu (they'd be the wrong ones)
    for x in range(261, 284):
        if sum(rp[x, y]) > 200 and not all(sum(rp[xx, y]) > 200 for xx in range(262, 284, 3)):
            rp[x, y] = rp[287, y]
# menu bar: Arrange back to plain, "Leader" (open) inserted before Options
bar = RA.crop((0, 0, 1000, bar_h))
plain_col = bar.crop((150, 0, 151, bar_h))
arr = bar.crop((213, 0, 290, bar_h)).copy()
ap = arr.load()
for y in range(bar_h):
    for x in range(arr.width):
        r, g, b = ap[x, y]                 # un-blend the open-menu blue: same text, plain bar behind it
        a = max(0.0, min(1.0, (r - 47) / (240 - 47)))
        ap[x, y] = tuple(int(17 + a * (240 - 17)) for _ in range(3))
newbar = Image.new("RGB", (1000, bar_h))
for x in range(1000):
    newbar.paste(plain_col, (x, 0))
newbar.paste(bar.crop((0, 0, 213, bar_h)), (0, 0))
newbar.paste(arr, (213, 0))
lx = 290
ld = ImageDraw.Draw(newbar)
lw = int(ld.textlength("Leader", font=font(16))) + 24
ld.rectangle([lx, 0, lx + lw, bar_h - 1], fill=MHL)
ld.text((lx + 12, 5), "Leader", fill=(240, 240, 240), font=font(16))
newbar.paste(bar.crop((290, 0, 1000 - lw, bar_h)), (lx + lw + 1, 0))
im.paste(newbar, (0, 0))
mn = menu(LEADER_ROWS)
im.paste(mn, (lx, bar_h))
L5 = im
im.save(f"{D}/L5-leader-menubar.png")

# ---------- the sheets ----------
gap = 24
shots = [L1, L2, L3, L4]
sw = max(s.width for s in shots)
sheet = Image.new("RGB", (sw * 2 + gap * 3, L1.height + max(L3.height, L4.height) + gap * 3), (40, 40, 40))
sheet.paste(L1, (gap, gap)); sheet.paste(L2, (sw + gap * 2, gap))
y2 = gap * 2 + max(L1.height, L2.height)
sheet.paste(L3, (gap, y2)); sheet.paste(L4, (sw + gap * 2, y2))
sheet.save(f"{D}/leaders-sheet.png")
s2 = Image.new("RGB", (L4.width + L5.width + gap * 3, max(L4.height, L5.height) + gap * 2), (40, 40, 40))
s2.paste(L4, (gap, gap)); s2.paste(L5, (L4.width + gap * 2, gap))
s2.save(f"{D}/leaders-sheet2.png")
print("saved", sheet.size, s2.size)
