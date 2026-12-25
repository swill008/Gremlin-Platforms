"""Gates as boxes: G1 central layout, G2 resize, G3 a broken gate path.
Boxes, chips and points are cut from the real screenshots in review/gates; only new lines,
handles, the menu frame and status text are drawn.
Run: uv run --python 3.12 --with pillow python -I gates.py <review/gates> <panel-now.png>
"""
import os
import sys
from PIL import Image, ImageDraw, ImageFont

D, PANEL = sys.argv[1], sys.argv[2]
con = Image.open(f"{D}/LG3-concept.png").convert("RGB")
apart = Image.open(f"{D}/LG1-gates-apart.png").convert("RGB")
BG = (9, 9, 11)
LINE = (198, 198, 200)
SEL = (80, 220, 130)
DIMLINE = (110, 110, 114)
MBG, MBORDER, MSEP, MTEXT = (39, 39, 42), (82, 82, 91), (63, 63, 70), (232, 232, 236)


def font(size, bold=False):
    p = f"/usr/share/fonts/truetype/noto/NotoSans-{'Bold' if bold else 'Regular'}.ttf"
    if not os.path.exists(p):
        p = f"/usr/share/fonts/truetype/dejavu/DejaVuSans{'-Bold' if bold else ''}.ttf"
    return ImageFont.truetype(p, size)


# ---- real parts ----
CENTERS = [133, 183, 233, 284, 334, 384] + [431 + 44 * k for k in range(8)]   # 14 rows of the concept
CTRL = [con.crop((246, c - 14, 315, c + 15)) for c in CENTERS]
MAPC = [con.crop((638, c - 14, 707, c + 15)) for c in CENTERS]
XAXIS = apart.crop((53, 555, 322, 677))
MODE = apart.crop((449, 344, 717, 440))
CLAIM = apart.crop((753, 159, 1020, 255))
VJOY = apart.crop((1518, 555, 1786, 651))
POINT = apart.crop((313, 597, 324, 608))           # a box's connection point
STATUS = Image.open(PANEL).convert("RGB").crop((0, 1968, 578, 2000))


def stretch_v(im, h, y0=40, y1=60):
    """Make a box taller by repeating its own plain middle rows (y0..y1)."""
    top, mid, bot = im.crop((0, 0, im.width, y0)), im.crop((0, y0, im.width, y1)), im.crop((0, y1, im.width, im.height))
    out = Image.new("RGB", (im.width, h), BG)
    out.paste(top, (0, 0))
    y = y0
    while y < h - bot.height:
        out.paste(mid.crop((0, 0, im.width, min(mid.height, h - bot.height - y))), (0, y))
        y += mid.height
    out.paste(bot, (0, h - bot.height))
    return out


def stretch_h(im, w, x0=150, x1=170):
    left, mid, right = im.crop((0, 0, x0, im.height)), im.crop((x0, 0, x1, im.height)), im.crop((x1, 0, im.width, im.height))
    out = Image.new("RGB", (w, im.height), BG)
    out.paste(left, (0, 0))
    x = x0
    while x < w - right.width:
        out.paste(mid.crop((0, 0, min(mid.width, w - right.width - x), im.height)), (x, 0))
        x += mid.width
    out.paste(right, (w - right.width, 0))
    return out


def scaled(im, k):
    return im.resize((int(im.width * k), int(im.height * k)), Image.LANCZOS)


def put_point(im, x, y):
    im.paste(POINT, (x - POINT.width // 2, y - POINT.height // 2))


def caption(d, text):
    d.text((20, 14), text, fill=(230, 230, 230), font=font(20, True))


def status_bar(im, text):
    bar = Image.new("RGB", (im.width, STATUS.height))
    col = STATUS.crop((60, 0, 61, STATUS.height))
    for x in range(im.width):
        bar.paste(col, (x, 0))
    im.paste(bar, (0, im.height - STATUS.height))
    ImageDraw.Draw(im).text((14, im.height - STATUS.height + 6), text, fill=(205, 205, 205), font=font(15))


def dim(im, box, k=0.45):
    """Draw a region dimmer (blend toward the map colour): this part runs nothing."""
    part = im.crop(box)
    im.paste(Image.blend(part, Image.new("RGB", part.size, BG), 1 - k), box[:2])


def central(base, n, h, w=150):
    """A central box: the real gate box, compact, taller, with n points spread along each side."""
    small = scaled(base, w / base.width)
    box = stretch_v(small, h, y0=small.height - 7, y1=small.height - 4)   # a plain band below the text
    pts = [int(44 + (h - 60) * (i + 0.5) / n) for i in range(n)]
    return box, pts


# ---------- G1: the central layout ----------
N = 14
ROW = 44
H = 120 + ROW * N + 40
im = Image.new("RGB", (1180, H), BG)
d = ImageDraw.Draw(im)
caption(d, "Central boxes laid out automatically: trunk lines, even entry points, no crossings")
top = 110
cx, mx = 60, 1180 - 60 - MAPC[0].width
rows = [top + ROW * i for i in range(N)]
for i, y in enumerate(rows):
    im.paste(CTRL[i], (cx, y - CTRL[i].height // 2))
    im.paste(MAPC[i], (mx, y - MAPC[i].height // 2))
mode, mpts = central(MODE, N, 360)
claim, cpts = central(CLAIM, N, 360)
box_top = top + (rows[-1] - rows[0]) // 2 - 180
mode_x, claim_x = 390, 660
im.paste(mode, (mode_x, box_top))
im.paste(claim, (claim_x, box_top))
t1 = cx + CTRL[0].width + 60          # left trunk
t2 = mx - 60                          # right trunk
for i, y in enumerate(rows):
    d.line([(cx + CTRL[i].width - 2, y), (t1, y)], fill=LINE, width=2)        # control -> trunk
    d.line([(t2, y), (mx + 2, y)], fill=LINE, width=2)                         # trunk -> Map
for i, p in enumerate(mpts):
    yy = box_top + p
    d.line([(t1, yy), (mode_x, yy)], fill=LINE, width=2)                       # trunk -> Mode point
    d.line([(mode_x + mode.width, yy), (claim_x, yy)], fill=LINE, width=2)     # Mode -> Claim, parallel
    d.line([(claim_x + claim.width, yy), (t2, yy)], fill=LINE, width=2)        # Claim -> trunk
    for x in (mode_x, mode_x + mode.width, claim_x, claim_x + claim.width):
        put_point(im, x, yy)
ys = rows + [box_top + p for p in mpts]
d.line([(t1, min(ys)), (t1, max(ys))], fill=LINE, width=2)
d.line([(t2, min(ys)), (t2, max(ys))], fill=LINE, width=2)
im.save(f"{D}/G1-central.png")
G1 = im

# ---------- G2: resizing a box ----------
im = Image.new("RGB", (1500, 820), BG)
d = ImageDraw.Draw(im)
caption(d, "Every box can be resized: select it, drag a handle; Reset Size puts it back")
vj = stretch_h(VJOY, VJOY.width + 170, x0=200, x1=220)          # a Map to vJoy box made wider
vx, vy = 120, 160
im.paste(vj, (vx, vy))
put_point(im, vx + 2, vy + vj.height // 2)
x0, y0, x1, y1 = vx - 4, vy - 4, vx + vj.width + 4, vy + vj.height + 4
d.rounded_rectangle([x0, y0, x1, y1], radius=40, outline=SEL, width=2)
for hx in (x0, (x0 + x1) // 2, x1):
    for hy in (y0, (y0 + y1) // 2, y1):
        if (hx, hy) != ((x0 + x1) // 2, (y0 + y1) // 2):
            d.rectangle([hx - 6, hy - 6, hx + 6, hy + 6], fill=(240, 240, 240), outline=SEL, width=2)
d.text((vx, vy + vj.height + 16), "wider: the text has room, the input point stays at the middle of its edge",
       fill=(170, 170, 175), font=font(15))
# a central box made taller: its points re-spaced evenly along the longer edge
cb, pts = central(MODE, 6, 420)
bx, by = 220, 330
im.paste(cb, (bx, by))
for p in pts:
    put_point(im, bx, by + p); put_point(im, bx + cb.width, by + p)
    d.line([(bx - 90, by + p), (bx, by + p)], fill=LINE, width=2)
    d.line([(bx + cb.width, by + p), (bx + cb.width + 90, by + p)], fill=LINE, width=2)
d.text((bx + cb.width + 110, by + 180), "taller: its six points spread evenly along each side",
       fill=(170, 170, 175), font=font(15))
# the box's right-click menu: Reset Size at the top
mf, rowh = font(19), 36
mx0, my0, mw = 860, 120, 330
rows_m = ["Reset Size", None, "(the box's other rows, as today)"]
mh = 8 + sum(rowh if r else 12 for r in rows_m)
d.rectangle([mx0 + 3, my0 + 3, mx0 + mw + 3, my0 + mh + 3], fill=(24, 24, 27))
d.rectangle([mx0, my0, mx0 + mw, my0 + mh], fill=MBG, outline=MBORDER)
yy = my0 + 4
for r in rows_m:
    if r is None:
        d.line([(mx0 + 6, yy + 6), (mx0 + mw - 6, yy + 6)], fill=MSEP); yy += 12; continue
    d.text((mx0 + 36, yy + 6), r, fill=MTEXT if r == "Reset Size" else (120, 120, 128), font=mf)
    yy += rowh
d.text((mx0, my0 + mh + 14), "Arrange › Reset All Sizes puts every box back; Tidy keeps sizes",
       fill=(170, 170, 175), font=font(15))
im.save(f"{D}/G2-resize.png")
G2 = im

# ---------- G3: a gate leader detached ----------
k = 0.8
xa, md, cl, vjb = scaled(XAXIS, k), scaled(MODE, k), scaled(CLAIM, k), scaled(VJOY, k)
im = Image.new("RGB", (1500, 420), BG)
d = ImageDraw.Draw(im)
caption(d, "A detached gate leader breaks the path: it runs nothing until it is joined again")
y = 200
xs = [40, 380, 760, 1110]
boxes = [(xa, xs[0]), (md, xs[1]), (cl, xs[2]), (vjb, xs[3])]
for b, x in boxes:
    im.paste(b, (x, y - b.height // 2))
out_x = lambda b, x: x + b.width
d.line([(out_x(xa, xs[0]), y), (xs[1], y)], fill=LINE, width=2)                       # control -> Mode
put_point(im, out_x(xa, xs[0]) - 2, y)
end = (xs[1] + md.width + 150, y + 70)                                                 # the detached end
pts = [(xs[1] + md.width, y), (xs[1] + md.width + 70, y), (xs[1] + md.width + 70, end[1]), end]
for (ax, ay), (bx2, by2) in zip(pts, pts[1:]):                                         # dashed, dim
    L = max(abs(bx2 - ax), abs(by2 - ay)); t = 0
    while t < L:
        t1 = min(t + 10, L)
        d.line([(ax + (bx2 - ax) * t / L, ay + (by2 - ay) * t / L), (ax + (bx2 - ax) * t1 / L, ay + (by2 - ay) * t1 / L)], fill=DIMLINE, width=2)
        t = t1 + 7
d.ellipse([end[0] - 7, end[1] - 7, end[0] + 7, end[1] + 7], outline=DIMLINE, width=2, fill=BG)
d.line([(out_x(cl, xs[2]), y), (xs[3], y)], fill=LINE, width=2)                       # Claim -> Map
put_point(im, xs[3] + 2, y)
dim(im, (xs[2] - 10, y - 70, im.width, y + 70))                                        # the rest runs nothing
status_bar(im, "Button 3: the leader into its Claim gate is detached.")
im.save(f"{D}/G3-gate-break.png")
G3 = im

# ---------- the sheet ----------
gap = 24
right_h = G2.height + G3.height + gap
sheet = Image.new("RGB", (G1.width + max(G2.width, G3.width) + gap * 3, max(G1.height, right_h) + gap * 2), (40, 40, 40))
sheet.paste(G1, (gap, gap))
sheet.paste(G2, (G1.width + gap * 2, gap))
sheet.paste(G3, (G1.width + gap * 2, gap * 2 + G2.height))
sheet.save(f"{D}/gates-sheet.png")
print("saved", sheet.size)
