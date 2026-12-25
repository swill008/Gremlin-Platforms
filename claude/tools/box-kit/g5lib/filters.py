"""Three layouts for the Show / Level / Fits block in proposed.png's right column.
Every piece is cut from the real screenshot (now-window.png); buttons and the Fits box are
stretched by repeating their own edge/middle pixel columns. Nothing is drawn by hand.
Run: uv run --python 3.12 --with pillow python -I filters.py <dir>
"""
import sys
from PIL import Image

D = sys.argv[1]
src = Image.open(f"{D}/now-window.png").convert("RGB")
base = Image.open(f"{D}/proposed.png").convert("RGB")
BG = src.getpixel((900, 1000))

COL_X, COL_R = 1070, 1645          # the right column: Find's left edge to Import Flow…'s right edge
TOP = 64 + 49 + 9                  # under the Find / Import Flow… row
GAP = 6                            # between buttons, as in the screenshot


def c(box):
    return src.crop(box)


# Real parts (now-window.png coordinates)
LABELS = {"Show": c((27, 197, 74, 220)), "Level": c((27, 254, 70, 277)), "Fits": c((27, 311, 56, 334))}
SHOW = [c((99, 183, 147, 231)), c((153, 183, 225, 231)), c((231, 183, 287, 231))]
LEVEL = [c((99, 240, 147, 288)), c((153, 240, 219, 288)), c((225, 240, 316, 288))]
FITS = c((99, 297, 339, 345))
LIST = c((20, 358, 600, 870))      # Plain actions … Imported


def stretch_button(b, w):
    """A flat button at width w: its own edge column repeated, the real label centred."""
    out = Image.new("RGB", (w, b.height))
    edge = b.crop((2, 0, 3, b.height))
    for x in range(w):
        out.paste(edge, (x, 0))
    out.paste(b.crop((2, 0, b.width - 2, b.height)), ((w - b.width) // 2 + 2, 0))
    # keep the real outer columns (border/shade) at both ends
    out.paste(b.crop((0, 0, 2, b.height)), (0, 0))
    out.paste(b.crop((b.width - 2, 0, b.width, b.height)), (w - 2, 0))
    return out


def stretch_box(b, w):
    """The Fits box at width w: text part, its own middle column repeated, the chevron part."""
    left, right = b.crop((0, 0, 150, b.height)), b.crop((b.width - 50, 0, b.width, b.height))
    mid = b.crop((170, 0, 171, b.height))
    out = Image.new("RGB", (w, b.height))
    for x in range(150, w - 50):
        out.paste(mid, (x, 0))
    out.paste(left, (0, 0))
    out.paste(right, (w - 50, 0))
    return out


def row_of(buttons, x, y, width):
    n = len(buttons)
    each = (width - GAP * (n - 1)) // n
    for i, b in enumerate(buttons):
        img = stretch_button(b, each if i < n - 1 else width - (each + GAP) * (n - 1))
        canvas.paste(img, (x + i * (each + GAP), y))


def label_mid(name, x, y, h):
    lab = LABELS[name]
    canvas.paste(lab, (x, y + (h - lab.height) // 2))


def small(name, k=0.85):
    lab = LABELS[name]
    return lab.resize((int(lab.width * k), int(lab.height * k)), Image.LANCZOS)


def fresh():
    im = base.copy()
    im.paste(Image.new("RGB", (base.width - 1058, base.height - 116 - 6), BG), (1058, 116))
    return im


H = SHOW[0].height  # 48
outs = {}

# (A) label column, buttons fill the rest
canvas = fresh()
LAB_W = 64
bx, bw = COL_X + LAB_W, COL_R - COL_X - LAB_W
y = TOP
for name, row in (("Show", SHOW), ("Level", LEVEL)):
    label_mid(name, COL_X, y, H)
    row_of(row, bx, y, bw)
    y += H + 9
label_mid("Fits", COL_X, y, FITS.height)
canvas.paste(stretch_box(FITS, bw), (bx, y))
y += FITS.height + 16
canvas.paste(LIST, (COL_X - 7, y))
outs["A"] = canvas

# (B) small dim labels above their rows, full width
canvas = fresh()
y = TOP - 2
for name, row in (("Show", SHOW), ("Level", LEVEL)):
    lab = small(name)
    canvas.paste(lab, (COL_X + 2, y))
    y += lab.height + 3
    row_of(row, COL_X, y, COL_R - COL_X)
    y += H + 8
lab = small("Fits")
canvas.paste(lab, (COL_X + 2, y))
y += lab.height + 3
canvas.paste(stretch_box(FITS, COL_R - COL_X), (COL_X, y))
y += FITS.height + 16
canvas.paste(LIST, (COL_X - 7, y))
outs["B"] = canvas

# (C) Show and Level on one row at the list's size, Fits under them at full width
need = (LABELS["Show"].width + 8 + sum(b.width for b in SHOW) + GAP * 2 + 18
        + LABELS["Level"].width + 8 + sum(b.width for b in LEVEL) + GAP * 2)
room = COL_R - COL_X
fits_c = need <= room
if fits_c:
    canvas = fresh()
    extra = (room - need) // 6           # spread what's left over the six buttons
    x, y = COL_X, TOP
    for name, row in (("Show", SHOW), ("Level", LEVEL)):
        label_mid(name, x, y, H)
        x += LABELS[name].width + 8
        for b in row:
            img = stretch_button(b, b.width + extra)
            canvas.paste(img, (x, y))
            x += img.width + GAP
        x += 18 - GAP
    y += H + 9
    label_mid("Fits", COL_X, y, FITS.height)
    fx = COL_X + LABELS["Show"].width + 8
    canvas.paste(stretch_box(FITS, COL_R - fx), (fx, y))
    y += FITS.height + 16
    canvas.paste(LIST, (COL_X - 7, y))
    outs["C"] = canvas
print("C fits:", fits_c, "need", need, "room", room)

for k, im in outs.items():
    im.save(f"{D}/filters-{k}.png")

# side by side of the right columns
crops = [(k, im.crop((1050, 52, base.width, 900))) for k, im in outs.items()]
from PIL import ImageDraw
w = sum(cr.width for _, cr in crops) + 30 * (len(crops) + 1)
pair = Image.new("RGB", (w, crops[0][1].height + 50), (40, 40, 40))
d = ImageDraw.Draw(pair)
x = 30
for k, cr in crops:
    d.text((x, 16), f"Option {k}", fill=(255, 255, 255))
    pair.paste(cr, (x, 50))
    x += cr.width + 30
pair.save(f"{D}/filters-options.png")
print("saved", list(outs), pair.size)
