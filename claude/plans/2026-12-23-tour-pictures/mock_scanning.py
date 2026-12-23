"""T1 mock-up on the approved Save Diagnostics picture (save-diagnostics-suggested.png): the file
tree shows at once, and only the privacy box waits, with progress. Run: python -I mock_scanning.py <in> <out>"""
import sys
from PIL import Image, ImageDraw, ImageFont
src, out = sys.argv[1], sys.argv[2]
im = Image.open(src).convert("RGB")
d = ImageDraw.Draw(im)
F = "C:/Windows/Fonts/"
f22 = ImageFont.truetype(F + "segoeui.ttf", 22)
f19 = ImageFont.truetype(F + "segoeui.ttf", 19)
fmark = ImageFont.truetype(F + "seguisb.ttf", 15)
BOX, BORDER, TEXT, MUTED, BLUE, ORANGE = (24, 24, 27), (63, 63, 70), (232, 232, 232), (158, 158, 166), (98, 130, 255), (251, 191, 36)
x0, y0, x1, y1 = 31, 1422, 881, 1749          # the privacy box in that picture
d.rectangle((x0, y0, x1, y1), fill=BOX, outline=BORDER)
y1n = y0 + 150                                  # the box is short while it checks
d.rectangle((x0, y0, x1, y1), fill=(0, 0, 0))
d.rectangle((x0, y0, x1, y1n), fill=BOX, outline=BORDER)
# A small spinner (an arc) and the line.
cx, cy = x0 + 30, y0 + 34
d.arc((cx - 11, cy - 11, cx + 11, cy + 11), 200, 470, fill=BLUE, width=4)
d.text((x0 + 52, y0 + 19), "Checking the files for private details…", font=f22, fill=TEXT)
# Progress bar.
bx0, by0, bx1 = x0 + 16, y0 + 66, x1 - 16
d.rounded_rectangle((bx0, by0, bx1, by0 + 10), radius=5, fill=(44, 44, 50))
d.rounded_rectangle((bx0, by0, bx0 + int((bx1 - bx0) * 0.41), by0 + 10), radius=5, fill=BLUE)
d.text((x0 + 16, y0 + 88), "logs/system.log · 4.6 of 11.2 MB checked", font=f19, fill=MUTED)
d.text((x0 + 16, y0 + 114), "The list above is ready. You can change it or save now; the check only warns.", font=f19, fill=MUTED)
# Move everything below the old box up to close the gap.
below = Image.open(src).convert("RGB").crop((0, y1, im.width, im.height))
im.paste(below, (0, y1n + 1))
im = im.crop((0, 0, im.width, y1n + 1 + below.height))
d = ImageDraw.Draw(im)
def marker(n, x, y):
    r = 11
    d.ellipse((x - r, y - r, x + r, y + r), fill=ORANGE)
    t = str(n); tw = d.textlength(t, font=fmark)
    d.text((x - tw / 2, y - 10), t, font=fmark, fill=(0, 0, 0))
marker(1, 16, 230)        # the tree: shown at once
marker(2, 16, y0 + 34)    # the privacy box: waits, with progress
im.save(out)
print(out, im.size)
