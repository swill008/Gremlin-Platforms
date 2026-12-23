"""Mock-up on the user's real Trace tab screenshot (T10): the list folded away, leaving only a
small tab on the left edge of the trace view (no side text). Hovering the tab shows its tool tip.
Run: python -I mock_trace_tab.py <trace-screenshot> <out.png>"""
import sys

from PIL import Image, ImageDraw, ImageFont

SRC, OUT = sys.argv[1], sys.argv[2]
src = Image.open(SRC).convert("RGB")

PANEL = (24, 24, 26)
BORDER = (64, 63, 68)
TEXT = (232, 232, 236)
BG = (0, 0, 0)
TIP_BG = (45, 45, 48)
ORANGE = (251, 191, 36)
TABFILL = (40, 40, 45)

F = "C:/Windows/Fonts/"
f17 = ImageFont.truetype(F + "segoeui.ttf", 17)
fmark = ImageFont.truetype(F + "seguisb.ttf", 15)

PX0, PY0 = 21, 169
RX0, RX1, RY0, RY1 = 415, 1979, 165, 1456
TAB_W, TAB_H = 30, 104

out = src.copy()
d = ImageDraw.Draw(out)

# The trace view moves left to just right of the tab, and is widened to the window's edge.
new_rx0 = PX0 + TAB_W
d.rectangle((PX0, RY0, RX1, RY1), fill=BG)
body = src.crop((RX0, RY0, RX1 - 9, RY1))
out.paste(body, (new_rx0, RY0))
filler = src.crop((RX1 - 80, RY0, RX1 - 9, RY1))
x = new_rx0 + body.width
while x < RX1 - 9:
    out.paste(filler, (x, RY0))
    x += filler.width
out.paste(src.crop((RX1 - 9, RY0, RX1, RY1)), (RX1 - 9, RY0))

# The tab: sticks out of the view's left edge near the top, rounded on its outer side.
tx0, ty0 = PX0, PY0 + 18
tx1, ty1 = new_rx0 + 6, ty0 + TAB_H
d.rounded_rectangle((tx0, ty0, tx1, ty1), radius=8, fill=TABFILL, outline=BORDER, width=1)
# Join it to the view: cover the view's border where the tab meets it.
d.rectangle((new_rx0 - 1, ty0 + 1, tx1, ty1 - 1), fill=TABFILL)
d.line((new_rx0 + 4, ty0 + 1, new_rx0 + 4, ty1 - 1), fill=TABFILL, width=2)
# A small list icon (three lines with dots) and the open arrow below it.
cx = (tx0 + new_rx0) / 2 + 1
for k, yy in enumerate((ty0 + 22, ty0 + 31, ty0 + 40)):
    d.ellipse((cx - 8, yy - 2, cx - 4, yy + 2), fill=TEXT)
    d.line((cx - 1, yy, cx + 8, yy), fill=TEXT, width=2)
ay = ty0 + 70
d.polygon([(cx - 4, ay - 7), (cx + 6, ay), (cx - 4, ay + 7)], fill=TEXT)

# The mouse over the tab, and its tool tip.
mx, my = int(cx + 9), int(ty0 + 80)
d.polygon([(mx, my), (mx, my + 22), (mx + 6, my + 16), (mx + 11, my + 25), (mx + 14, my + 23),
           (mx + 9, my + 14), (mx + 16, my + 14)], fill=(255, 255, 255), outline=(0, 0, 0))
tip = "Controls to trace (click to open, or drag)"
tw = d.textlength(tip, font=f17)
bx0, by0 = mx + 20, my + 26
d.rectangle((bx0, by0, bx0 + tw + 20, by0 + 32), fill=TIP_BG, outline=BORDER)
d.text((bx0 + 10, by0 + 5), tip, font=f17, fill=TEXT)

# Marker 1 beside the tab.
r = 11
mx1, my1 = PX0 - 10, ty0 + TAB_H / 2
d.ellipse((mx1 - r, my1 - r, mx1 + r, my1 + r), fill=ORANGE)
d.text((mx1 - 4, my1 - 10), "1", font=fmark, fill=(0, 0, 0))

out.save(OUT)
print(OUT)
