"""Proposed Action Library layout, made by moving and resizing parts of the real screenshot.

Run: uv run --python 3.12 --with pillow python -I make.py <dir>
"""
import sys
from PIL import Image

D = sys.argv[1]
src = Image.open(f"{D}/now-window.png").convert("RGB")
W, H = src.size  # 1660 x 1198
BG = src.getpixel((900, 1000))


def crop(box):
    return src.crop(box)


def is_bg(px):
    return sum(abs(a - b) for a, b in zip(px, BG)) < 40


def bands(x0, x1, y0, y1, gap=4):
    """Rows of content in [y0, y1): (top, bottom) pairs split by >= gap blank rows."""
    rows = []
    for y in range(y0, y1):
        rows.append(any(not is_bg(src.getpixel((x, y))) for x in range(x0, x1, 2)))
    out, start, blank = [], None, 0
    for i, r in enumerate(rows):
        if r:
            if start is None:
                start = i
            blank = 0
        elif start is not None:
            blank += 1
            if blank >= gap:
                out.append((y0 + start, y0 + i - blank + 1))
                start, blank = None, 0
    if start is not None:
        out.append((y0 + start, y1))
    return out


def width_of(im):
    """Right edge of content in a line image."""
    px = im.load()
    for x in range(im.width - 1, -1, -1):
        if any(not is_bg(px[x, y]) for y in range(im.height)):
            return x + 1
    return 0


def split_at_gap(im, maxw):
    """Split a text line at the widest word gap left of maxw; returns a list of pieces."""
    px = im.load()
    blank = [all(is_bg(px[x, y]) for y in range(im.height)) for x in range(im.width)]
    pieces, start = [], 0
    while width_of(im.crop((start, 0, im.width, im.height))) > maxw:
        cut, run, best = None, 0, None
        for x in range(start, min(start + maxw, im.width)):
            run = run + 1 if blank[x] else 0
            if run >= 6:  # a word gap, not a letter gap
                best = x - run // 2
        cut = best or start + maxw
        pieces.append(im.crop((start, 0, cut, im.height)))
        start = cut
        while start < im.width and blank[start]:
            start += 1
    pieces.append(im.crop((start, 0, im.width, im.height)))
    return pieces


S = 1.3           # text scale for the details
LEFT_X, LEFT_W = 24, 1030
RIGHT_X = LEFT_X + LEFT_W + 16
TOP = 64          # just under the title bar

out = Image.new("RGB", (W, H), BG)
out.paste(crop((0, 0, W, 52)), (0, 0))  # the real title bar

# ---- Right side: the list, unchanged size, starting just under the title bar ----
find = crop((27, 126, 598, 175))                       # the Find box
narrow = Image.new("RGB", (400, find.height), BG)
narrow.paste(find.crop((0, 0, 396, find.height)), (0, 0))
narrow.paste(find.crop((find.width - 4, 0, find.width, find.height)), (396, 0))
imp = crop((1485, 65, 1648, 115))                      # Import Flow…
out.paste(narrow, (RIGHT_X, TOP))
out.paste(imp, (RIGHT_X + 400 + 12, TOP))
rest = crop((20, 180, 600, 870))                       # Show … Imported
out.paste(rest, (RIGHT_X - 7, TOP + find.height + 6))

# ---- Left side: the details, larger ----
MERGE = {284}  # "has passed." continues the line above it (one paragraph)
MARGIN = 10   # the crop starts 10 px left of the text


def put_lines(y, y0, y1, x0=620, x1=1650, scale=S, gap_after=10):
    lines = []
    for top, bot in bands(x0, x1, y0, y1):
        line = crop((x0, top - 2, x1, bot + 2))
        line = line.crop((0, 0, width_of(line) + 2, line.height))
        if top in MERGE and lines:
            prev = lines[-1]
            word = line.crop((MARGIN, 0, line.width, line.height))
            both = Image.new("RGB", (prev.width + 8 + word.width, max(prev.height, line.height)), BG)
            both.paste(prev, (0, 0))
            both.paste(word, (prev.width + 8, 0))
            lines[-1] = both
        else:
            lines.append(line)
    for line in lines:
        big = line.resize((int(line.width * scale), int(line.height * scale)), Image.LANCZOS)
        for i, piece in enumerate(split_at_gap(big, LEFT_W - 8)):
            out.paste(piece, (LEFT_X + (0 if i == 0 else int(MARGIN * scale)), y))
            y += piece.height + 4
        y += gap_after
    return y

y = TOP + 4
y = put_lines(y, 125, 412)                              # title … How it flows

# The diagram: its real parts, the empty middle of the long line taken out, scaled to the width.
diag = crop((700, 432, 1645, 615))
left_part = diag.crop((0, 0, 140, diag.height))          # open end + point 1
right_part = diag.crop((510, 0, diag.width, diag.height))  # Double Tap and the two Map to vJoy boxes
joined = Image.new("RGB", (left_part.width + right_part.width, diag.height), BG)
joined.paste(left_part, (0, 0))
joined.paste(right_part, (left_part.width, 0))
k = (LEFT_W - 10) / joined.width
joined = joined.resize((int(joined.width * k), int(joined.height * k)), Image.LANCZOS)
out.paste(joined, (LEFT_X, y + 6))
y += joined.height + 22

y = put_lines(y, 625, 818, gap_after=6)                  # legend 1-4, Settings
btns = crop((628, 822, 1001, 873))
btns = btns.resize((int(btns.width * S), int(btns.height * S)), Image.LANCZOS)
out.paste(btns, (LEFT_X, y + 4))
y += btns.height + 8

# the window's own left edge line, as in the screenshot
out.paste(crop((0, 52, 12, H)), (0, 52))
out.save(f"{D}/proposed.png")
print("proposed", out.size, "left column ends at y", y, "of", H)

# ---- Side by side ----
gap = 40
pair = Image.new("RGB", (W * 2 + gap, H + 60), (40, 40, 40))
from PIL import ImageDraw
d = ImageDraw.Draw(pair)
d.text((20, 18), "NOW (trial 9)", fill=(255, 255, 255))
d.text((W + gap + 20, 18), "PROPOSED", fill=(255, 255, 255))
pair.paste(src, (0, 60))
pair.paste(out, (W + gap, 60))
pair.save(f"{D}/now-vs-proposed.png")
print("pair", pair.size)
