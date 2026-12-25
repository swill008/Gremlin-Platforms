"""Proposed Action Library side panel, from the real panel screenshot plus the window's real
boxed buttons and Fits box (now-window.png). Stretching repeats real pixel columns; the (i)
ring is completed by mirroring its visible half. Nothing is drawn by hand.
Run: uv run --python 3.12 --with pillow python -I panel.py <dir> <scratch>
"""
import sys
from PIL import Image, ImageDraw

D, S = sys.argv[1], sys.argv[2]
panel = Image.open(f"{S}/panel-now.png").convert("RGB")
win = Image.open(f"{D}/now-window.png").convert("RGB")
BG = panel.getpixel((300, 1000))
X0, X1 = 70, 566                 # Find box's left and right edges
GAP = 6


def wc(box):
    return win.crop(box)


SHOW = [wc((99, 183, 147, 231)), wc((153, 183, 225, 231)), wc((231, 183, 287, 231))]
LEVEL = [wc((99, 240, 147, 288)), wc((153, 240, 219, 288)), wc((225, 240, 316, 288))]
FITS = wc((99, 297, 339, 345))
LAB = {"Show": panel.crop((70, 222, 113, 247)), "Level": panel.crop((70, 276, 111, 301)),
       "Fits": panel.crop((78, 323, 106, 345))}


def stretch_button(b, w):
    out = Image.new("RGB", (w, b.height))
    edge = b.crop((2, 0, 3, b.height))
    for x in range(w):
        out.paste(edge, (x, 0))
    out.paste(b.crop((2, 0, b.width - 2, b.height)), ((w - b.width) // 2 + 2, 0))
    out.paste(b.crop((0, 0, 2, b.height)), (0, 0))
    out.paste(b.crop((b.width - 2, 0, b.width, b.height)), (w - 2, 0))
    return out


def stretch_box(b, w):
    left, right = b.crop((0, 0, 150, b.height)), b.crop((b.width - 50, 0, b.width, b.height))
    mid = b.crop((170, 0, 171, b.height))
    out = Image.new("RGB", (w, b.height))
    for x in range(150, w - 50):
        out.paste(mid, (x, 0))
    out.paste(left, (0, 0))
    out.paste(right, (w - 50, 0))
    return out


# Does option C fit? (the window's row at this text size)
need_c = (LAB["Show"].width + 8 + sum(b.width for b in SHOW) + GAP * 2 + 18
          + LAB["Level"].width + 8 + sum(b.width for b in LEVEL) + GAP * 2)
room = X1 - X0
print("option C needs", need_c, "px; the panel has", room)
use_c = need_c <= room

out = panel.copy()
FILTER_TOP, OLD_LIST_TOP, LIST_BOTTOM = 207, 358, 1905
out.paste(Image.new("RGB", (X1 - X0 + 8, OLD_LIST_TOP - FILTER_TOP + 40), BG), (X0 - 8, FILTER_TOP))

H = SHOW[0].height
y = FILTER_TOP + 4
LAB_W = 56
bx, bw = X0 + LAB_W, X1 - X0 - LAB_W
# One row: tighten (1) the gaps first; (2) button padding and (3) smaller labels only if needed.
LG, BGAP, GG = 4, 3, 10
nat = LAB["Show"].width + LAB["Level"].width + sum(b.width for b in SHOW + LEVEL)
row_w = nat + LG * 2 + BGAP * 4 + GG
steps = ["1"] if row_w <= room else []
print("natural row", nat + 16 + 24 + 18, "-> after step 1:", row_w, "of", room)
assert row_w <= room, "needs step 2/3"
extra = room - row_w                       # left over: added to the last button so the right edge meets Find
x = X0
for name, row in (("Show", SHOW), ("Level", LEVEL)):
    out.paste(LAB[name], (x, y + (H - LAB[name].height) // 2))
    x += LAB[name].width + LG
    for i, b in enumerate(row):
        img = b if not (name == "Level" and i == 2) else stretch_button(b, b.width + extra)
        out.paste(img, (x, y)); x += img.width + BGAP
    x += GG - BGAP
first_btn = X0 + LAB["Show"].width + LG
y += H + 8
print("steps used:", steps, "; row ends at", x - GG, "Find ends at", X1)
bx, bw = first_btn, X1 - first_btn
lab = LAB["Fits"].copy()            # the panel's own "Fits:" text, its box shade swapped for the panel's
corner = lab.getpixel((1, 1))
px = lab.load()
for yy in range(lab.height):
    for xx in range(lab.width):
        if sum(abs(a - b) for a, b in zip(px[xx, yy], corner)) < 18:
            px[xx, yy] = BG
out.paste(lab, (X0, y + (FITS.height - lab.height) // 2))
out.paste(stretch_box(FITS, bw), (bx, y))
y += FITS.height + 14
new_list_top = y
out.paste(Image.new("RGB", (X1 - X0 + 8, 14), BG), (X0 - 8, new_list_top - 14))

# The list: moved down under the new filters, its right end pulled in clear of the scroll bar.
SHIFT = 24
lst = panel.crop((X0 - 12, OLD_LIST_TOP, 549, min(LIST_BOTTOM, LIST_BOTTOM - (new_list_top - OLD_LIST_TOP))))
fixed = lst.copy()
rx0 = 440 - (X0 - 12)          # tags and (i) start here in the crop
fixed.paste(lst.crop((rx0, 0, lst.width - 1, lst.height)), (rx0 - SHIFT, 0))
fill = lst.crop((rx0 - 2, 0, rx0 - 1, lst.height))
for x in range(lst.width - SHIFT, lst.width):
    fixed.paste(fill, (x, 0))
arc = lst.crop((lst.width - 9, 0, lst.width - 1, lst.height)).transpose(Image.FLIP_LEFT_RIGHT)
fixed.paste(arc, (lst.width - SHIFT, 0))   # completes the (i) ring from its visible half
out.paste(fixed, (X0 - 12, new_list_top))
# the scroll bar keeps its own strip (x 549-565), unchanged
bar = panel.crop((549, OLD_LIST_TOP, 566, LIST_BOTTOM))
end = new_list_top + lst.height
if end < LIST_BOTTOM:   # the list moved up: the rows below it are empty, the bar's track reaches the bottom
    out.paste(Image.new("RGB", (549 - (X0 - 12), LIST_BOTTOM - end), BG), (X0 - 12, end))
    tall = Image.new("RGB", (bar.width, LIST_BOTTOM - new_list_top + 2))
    tall.paste(bar, (0, 0))
    last = bar.crop((0, bar.height - 1, bar.width, bar.height))
    for yy in range(bar.height, tall.height):
        tall.paste(last, (0, yy))
    bar = tall
out.paste(bar, (549, new_list_top - 2))
out.save(f"{D}/panel-proposed2.png")

pair = Image.new("RGB", (panel.width * 2 + 40, panel.height + 50), (40, 40, 40))
d = ImageDraw.Draw(pair)
d.text((20, 16), "NOW", fill=(255, 255, 255))
d.text((panel.width + 60, 16), "PROPOSED", fill=(255, 255, 255))
pair.paste(panel, (0, 50))
pair.paste(out, (panel.width + 40, 50))
pair.save(f"{D}/panel-now-vs-proposed2.png")
print( "; list moves down", new_list_top - OLD_LIST_TOP, "px")
