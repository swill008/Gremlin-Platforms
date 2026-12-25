"""Side panel widened just enough for Show + Level on one row at the window's normal button
sizes and gaps (the user ~22:03: "the action library is adjustable, just have the window fit").
The map to the left gives up the same width. All parts are real: the panel's own columns are
repeated to widen it, buttons and the Fits box come from now-window.png.
Run: uv run --python 3.12 --with pillow python -I panel3.py <dir> <scratch>
"""
import sys
from PIL import Image, ImageDraw

D, S = sys.argv[1], sys.argv[2]
orig = Image.open(f"{S}/panel-now.png").convert("RGB")
win = Image.open(f"{D}/now-window.png").convert("RGB")
BG = orig.getpixel((300, 1000))
W, Hh = orig.size
PANEL_L, SPLIT = 60, 420            # the panel's left edge; a column that is blank or a plain fill in every panel row
TOP_BAR, FOOT_TOP, STATUS_TOP = 52, 1905, 1968
GAP, LG, GG = 6, 8, 18              # the window's normal gaps (no tightening)


def wc(box):
    return win.crop(box)


SHOW = [wc((99, 183, 147, 231)), wc((153, 183, 225, 231)), wc((231, 183, 287, 231))]
LEVEL = [wc((99, 240, 147, 288)), wc((153, 240, 219, 288)), wc((225, 240, 316, 288))]
FITS = wc((99, 297, 339, 345))
LAB = {"Show": orig.crop((70, 222, 113, 247)), "Level": orig.crop((70, 276, 111, 301)),
       "Fits": orig.crop((78, 323, 106, 345))}
need = LAB["Show"].width + LAB["Level"].width + sum(b.width for b in SHOW + LEVEL) + LG * 2 + GAP * 4 + GG
room_now = 566 - 70
WIDEN = need - room_now
print("row needs", need, "px; the panel has", room_now, "; widen by", WIDEN)

# 1) widen the panel: the map loses WIDEN px, the panel's left part moves left, a real column repeats.
wide = orig.copy()
band = (TOP_BAR, FOOT_TOP)
wide.paste(orig.crop((WIDEN, band[0], PANEL_L, band[1])), (0, band[0]))                    # the map, narrower
wide.paste(orig.crop((PANEL_L, band[0], SPLIT, band[1])), (PANEL_L - WIDEN, band[0]))      # panel left part
col = orig.crop((SPLIT, band[0], SPLIT + 1, band[1]))
for x in range(SPLIT - WIDEN, SPLIT):
    wide.paste(col, (x, band[0]))
# the footer text keeps its line breaks: moved left with the panel, the freed right part is plain panel
foot = (FOOT_TOP, STATUS_TOP)
wide.paste(orig.crop((WIDEN, foot[0], PANEL_L, foot[1])), (0, foot[0]))
wide.paste(orig.crop((PANEL_L, foot[0], 566, foot[1])), (PANEL_L - WIDEN, foot[0]))
fillc = orig.crop((568, foot[0] + 2, 569, foot[1] - 4))
for x in range(566 - WIDEN, 566):
    wide.paste(fillc, (x, foot[0] + 2))
X0, X1 = 70 - WIDEN, 566             # Find's edges in the wider panel

# 2) the filters: one row at normal sizes, Fits under it
out = wide.copy()
FILTER_TOP, OLD_LIST_TOP, LIST_BOTTOM = 207, 358, 1905
out.paste(Image.new("RGB", (X1 - X0 + 8, OLD_LIST_TOP - FILTER_TOP + 40), BG), (X0 - 8, FILTER_TOP))
H = SHOW[0].height
y = FILTER_TOP + 4
x = X0
for name, row in (("Show", SHOW), ("Level", LEVEL)):
    out.paste(LAB[name], (x, y + (H - LAB[name].height) // 2))
    x += LAB[name].width + LG
    for b in row:
        out.paste(b, (x, y)); x += b.width + GAP
    x += GG - GAP
row_end = x - GG
y += H + 8
lab = LAB["Fits"].copy()
corner = lab.getpixel((1, 1))
px = lab.load()
for yy in range(lab.height):
    for xx in range(lab.width):
        if sum(abs(a - b) for a, b in zip(px[xx, yy], corner)) < 18:
            px[xx, yy] = BG
out.paste(lab, (X0, y + (FITS.height - lab.height) // 2))
fx = X0 + LAB["Show"].width + LG


def stretch_box(b, w):
    left, right = b.crop((0, 0, 150, b.height)), b.crop((b.width - 50, 0, b.width, b.height))
    mid = b.crop((170, 0, 171, b.height))
    o = Image.new("RGB", (w, b.height))
    for xx in range(150, w - 50):
        o.paste(mid, (xx, 0))
    o.paste(left, (0, 0)); o.paste(right, (w - 50, 0))
    return o


out.paste(stretch_box(FITS, X1 - fx), (fx, y))
y += FITS.height + 14
new_list_top = y
out.paste(Image.new("RGB", (X1 - X0 + 8, 14), BG), (X0 - 8, new_list_top - 14))

# 3) the list, as in panel-proposed.png: tags and (i) clear of the scroll bar's own strip
SHIFT = 24
L0 = X0 - 12
lst = wide.crop((L0, OLD_LIST_TOP, 549, min(LIST_BOTTOM, LIST_BOTTOM - (new_list_top - OLD_LIST_TOP))))
fixed = lst.copy()
rx0 = 440 - L0
fixed.paste(lst.crop((rx0, 0, lst.width - 1, lst.height)), (rx0 - SHIFT, 0))
fill = lst.crop((rx0 - 2, 0, rx0 - 1, lst.height))
for xx in range(lst.width - SHIFT, lst.width):
    fixed.paste(fill, (xx, 0))
arc = lst.crop((lst.width - 9, 0, lst.width - 1, lst.height)).transpose(Image.FLIP_LEFT_RIGHT)
fixed.paste(arc, (lst.width - SHIFT, 0))
out.paste(fixed, (L0, new_list_top))
bar = wide.crop((549, OLD_LIST_TOP, 566, LIST_BOTTOM))
end = new_list_top + lst.height
if end < LIST_BOTTOM:
    out.paste(Image.new("RGB", (549 - L0, LIST_BOTTOM - end), BG), (L0, end))
out.paste(bar, (549, new_list_top - 2))
out.save(f"{D}/panel-proposed2.png")
print("row ends at", row_end, "Find ends at", X1, "; panel width", W - (PANEL_L - WIDEN), "was", W - PANEL_L)

pair = Image.new("RGB", (W * 2 + 40, Hh + 50), (40, 40, 40))
d = ImageDraw.Draw(pair)
d.text((20, 16), "NOW", fill=(255, 255, 255))
d.text((W + 60, 16), f"PROPOSED (panel {WIDEN} px wider)", fill=(255, 255, 255))
pair.paste(orig, (0, 50))
pair.paste(out, (W + 40, 50))
pair.save(f"{D}/panel-now-vs-proposed2.png")
