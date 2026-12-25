"""G1 again at 100% zoom: full-size real boxes with their full names, plus a "Zoomed out" inset.
Boxes are the real X Axis / Mode / Claim / Map to vJoy boxes from LG1-gates-apart.png; only the
title and second-line text is rewritten in each copy, the lines and the inset frame are drawn.
Run: uv run --python 3.12 --with pillow python -I g1v2.py <review/gates>
"""
import os
import sys
from PIL import Image, ImageDraw, ImageFont

D = sys.argv[1]
apart = Image.open(f"{D}/LG1-gates-apart.png").convert("RGB")
con = Image.open(f"{D}/LG3-concept.png").convert("RGB")
BG, LINE = (9, 9, 11), (198, 198, 200)


def font(size, bold=False):
    p = f"/usr/share/fonts/truetype/noto/NotoSans-{'Bold' if bold else 'Regular'}.ttf"
    if not os.path.exists(p):
        p = f"/usr/share/fonts/truetype/dejavu/DejaVuSans{'-Bold' if bold else ''}.ttf"
    return ImageFont.truetype(p, size)


XAXIS = apart.crop((53, 555, 322, 677))
MODE = apart.crop((449, 344, 717, 440))
CLAIM = apart.crop((753, 159, 1020, 255))
VJOY = apart.crop((1518, 555, 1786, 651))
POINT = apart.crop((313, 597, 324, 608))


def control_box(name, axis):
    b = XAXIS.copy()
    d = ImageDraw.Draw(b)
    d.rectangle([26, 24, 250, 49], fill=(39, 39, 42))
    d.text((29, 20), name, fill=(245, 245, 248), font=font(22, True))
    if not axis:                                   # a button has no "Treat as" line
        d.rectangle([26, 82, 250, 101], fill=(39, 39, 42))
    return b


def map_box(target):
    b = VJOY.copy()
    d = ImageDraw.Draw(b)
    d.rectangle([26, 56, 245, 79], fill=(24, 24, 27))
    d.text((30, 55), f"vJoy 1 · {target}", fill=(222, 222, 228), font=font(17))
    return b


def stretch_v(im, h, y0, y1):
    top, mid, bot = im.crop((0, 0, im.width, y0)), im.crop((0, y0, im.width, y1)), im.crop((0, y1, im.width, im.height))
    out = Image.new("RGB", (im.width, h), BG)
    out.paste(top, (0, 0))
    y = y0
    while y < h - bot.height:
        out.paste(mid.crop((0, 0, im.width, min(mid.height, h - bot.height - y))), (0, y))
        y += mid.height
    out.paste(bot, (0, h - bot.height))
    return out


def put_point(im, x, y):
    im.paste(POINT, (x - POINT.width // 2, y - POINT.height // 2))


NAMES = [("X Axis", True), ("Y Axis", True), ("Z Axis", True), ("X Rotation", True), ("Y Rotation", True),
         ("Z Rotation", True)] + [(f"Button {i}", False) for i in range(1, 9)]
N, ROW = len(NAMES), 136
W, H = 1760, 140 + ROW * N + 40
im = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(im)
d.text((24, 18), "Central boxes laid out automatically, at 100% zoom: full names on every box",
       fill=(230, 230, 230), font=font(22, True))
top = 150
cx, mx = 40, W - 40 - VJOY.width
rows = [top + ROW * i for i in range(N)]       # row centres
for (name, axis), y in zip(NAMES, rows):
    cb = control_box(name, axis)
    im.paste(cb, (cx, y - cb.height // 2))
    mb = map_box(name)
    im.paste(mb, (mx, y - mb.height // 2))
# central boxes: the real gate boxes, made taller by repeating a plain band below their text
CH = 40 + 36 * N
mode = stretch_v(MODE, CH, MODE.height - 10, MODE.height - 6)
claim = stretch_v(CLAIM, CH, CLAIM.height - 10, CLAIM.height - 6)
box_top = (rows[0] + rows[-1]) // 2 - CH // 2
mode_x, claim_x = 520, 960
im.paste(mode, (mode_x, box_top))
im.paste(claim, (claim_x, box_top))
pts = [box_top + 70 + int((CH - 90) * (i + 0.5) / N) for i in range(N)]
t1, t2 = cx + XAXIS.width + 80, mx - 80
for y in rows:
    d.line([(cx + XAXIS.width - 4, y), (t1, y)], fill=LINE, width=2)
    d.line([(t2, y), (mx + 3, y)], fill=LINE, width=2)
for y in pts:
    d.line([(t1, y), (mode_x, y)], fill=LINE, width=2)
    d.line([(mode_x + mode.width, y), (claim_x, y)], fill=LINE, width=2)
    d.line([(claim_x + claim.width, y), (t2, y)], fill=LINE, width=2)
    for x in (mode_x, mode_x + mode.width, claim_x, claim_x + claim.width):
        put_point(im, x, y)
ys = rows + pts
d.line([(t1, min(ys)), (t1, max(ys))], fill=LINE, width=2)
d.line([(t2, min(ys)), (t2, max(ys))], fill=LINE, width=2)

# ---- the "Zoomed out" inset: chips with full names, each just wide enough ----
chip = con.crop((246, 417, 315, 446))          # a real chip (not the selected one): rounded ends + fill
f = font(13, True)


def chip_with(text):
    tw = int(ImageDraw.Draw(Image.new("RGB", (1, 1))).textlength(text, font=f))
    w = tw + 22
    left, right = chip.crop((0, 0, 10, chip.height)), chip.crop((chip.width - 10, 0, chip.width, chip.height))
    mid = chip.crop((59, 0, 60, chip.height))        # a fill column right of the chip's own text
    out = Image.new("RGB", (w, chip.height), BG)
    for x in range(10, w - 10):
        out.paste(mid, (x, 0))
    out.paste(left, (0, 0)); out.paste(right, (w - 10, 0))
    ImageDraw.Draw(out).text((11, 6), text, fill=(240, 240, 244), font=f)
    return out


inset_rows = [("X Axis", "Map · vJoy 1 X"), ("Button 12", "Map · vJoy 1 B12"), ("X Rotation", "Map · vJoy 1 XR"),
              ("Y Axis", "Map · vJoy 1 Y"), ("Button 3", "Map · vJoy 1 B3"), ("Hat 1", "Map · vJoy 1 Hat 1")]
iw, ih = 470, 60 + 40 * len(inset_rows) + 10
ix, iy = (t1 + t2) // 2 - iw // 2, 60          # between the trunks, above the central boxes: no line crosses it
inset = Image.new("RGB", (iw, ih), BG)
di = ImageDraw.Draw(inset)
di.rectangle([0, 0, iw - 1, ih - 1], outline=(82, 82, 91), width=2)
di.text((14, 10), "Zoomed out", fill=(230, 230, 230), font=font(17, True))
for i, (c, a) in enumerate(inset_rows):
    y = 50 + 40 * i
    cc, ac = chip_with(c), chip_with(a)
    inset.paste(cc, (18, y))
    inset.paste(ac, (iw - 18 - ac.width, y))
    di.line([(18 + cc.width, y + cc.height // 2), (iw - 18 - ac.width, y + cc.height // 2)], fill=(150, 150, 154), width=1)
im.paste(inset, (ix, iy))
# keep the inset clear of the boxes: nudge the first rows' map boxes are below it
im.save(f"{D}/G1-central.png")

# the sheet: G1 left, G2 and G3 right
G2, G3 = Image.open(f"{D}/G2-resize.png"), Image.open(f"{D}/G3-gate-break.png")
G1 = im
gap = 24
k = (G2.height + G3.height + gap) / G1.height if G1.height > G2.height + G3.height + gap else 1
g1 = G1.resize((int(G1.width * k), int(G1.height * k)), Image.LANCZOS) if k != 1 else G1
sheet = Image.new("RGB", (g1.width + max(G2.width, G3.width) + gap * 3, max(g1.height, G2.height + G3.height + gap) + gap * 2), (40, 40, 40))
sheet.paste(g1, (gap, gap))
sheet.paste(G2, (g1.width + gap * 2, gap))
sheet.paste(G3, (g1.width + gap * 2, gap * 2 + G2.height))
sheet.save(f"{D}/gates-sheet.png")
print("G1", G1.size, "sheet", sheet.size, "G1 scale in sheet", round(k, 2))
