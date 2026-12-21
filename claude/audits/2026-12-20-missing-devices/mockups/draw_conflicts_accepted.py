"""Conflicts tab with accepted pairs (15 S34, 2026-12-20): Keep Both is kept, shown as Accepted with a blue Undo.

Colours, fonts and buttons come from the user's screenshot of 2.0.7 (conflicts-now.png).
The pairs are examples. Run: python draw_conflicts.py conflicts-now.png out.png
"""

import sys

from PIL import Image, ImageDraw, ImageFont

src = Image.open(sys.argv[1]).convert("RGB")
W, H = 1297, 900
img = Image.new("RGB", (W, H), (0, 0, 0))
img.paste(src.crop((0, 0, W, 130)), (0, 0))  # title + tabs, as they are
d = ImageDraw.Draw(img)
# the tab label shows the new count
d.rectangle([1100, 70, 1290, 110], fill=(0, 0, 0))
F, FB = "C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/segoeuib.ttf"
tab = ImageFont.truetype(F, 22)
d.text((1115, 76), "Conflicts  2", font=tab, fill=(255, 255, 255))
head = ImageFont.truetype(FB, 19)
font = ImageFont.truetype(F, 20)
small = ImageFont.truetype(F, 18)
keyf = ImageFont.truetype(FB, 22)
fg, grey, line_c, card = (255, 255, 255), (165, 165, 165), (70, 70, 70), (28, 28, 30)
btn_bg = (64, 64, 66)

y = 146
d.text((16, y), "2 keys do two things at the same moment. Pressing one does both.  (1 accepted)", font=font, fill=fg)
y += 30
d.text((16, y), "Keys shared between different situations (W for UI Panel Up and Move Forward) are normal", font=small, fill=grey)
y += 26
d.text((16, y), "in Elite and are not listed.", font=small, fill=grey)
y += 44


def button(x, y, text, f=small):
    tw = d.textlength(text, font=f)
    d.rectangle([x, y, x + tw + 24, y + 36], fill=btn_bg)
    d.text((x + 12, y + 6), text, font=f, fill=fg)
    return x + tw + 24


def link(x, y, text):
    tw = d.textlength(text, font=small)
    d.text((x, y), text, font=small, fill=(147, 197, 253))
    return x + tw


pairs = [
    ("Space", "On foot", ("Jump", "on foot"), ("Toggle Flashlight", "on foot")),
    ("Ctrl + L", "Ship", ("Landing Gear", "ship"), ("Silent Running", "ship")),
    ("J", "UI panels and Holo-Me", ("UI Panel Select", "Interface Mode"), ("Holo-Me Rotate", "Holo-Me")),
]
accepted_bg = (20, 24, 30)
for idx, (key, ctx, a, b) in enumerate(pairs):
    acc = idx == 2
    top = y
    d.rounded_rectangle([16, y, W - 30, y + 150], radius=8, fill=accepted_bg if acc else card, outline=line_c)
    kw = d.textlength(key, font=keyf)
    d.rounded_rectangle([36, y + 18, 36 + kw + 28, y + 56], radius=6, outline=(120, 120, 120))
    d.text((50, y + 22), key, font=keyf, fill=grey if acc else fg)
    d.text((36 + kw + 48, y + 26), ctx, font=small, fill=grey)
    for i, (name, area) in enumerate((a, b)):
        ry = y + 72 + i * 38
        d.text((56, ry + 4), name, font=font, fill=grey if acc else fg)
        nx = 56 + d.textlength(name, font=font) + 12
        d.text((nx, ry + 6), f"({area})", font=small, fill=grey)
        link(560, ry + 6, "Go to")
        if not acc:
            button(650, ry, f"Change {name}")
    if acc:
        tag = "Accepted: you keep both"
        tw = d.textlength(tag, font=small)
        x = W - 30 - 20 - tw - 90
        d.text((x, y + 26), tag, font=small, fill=(134, 239, 172))
        link(W - 30 - 20 - 60, y + 26, "Undo")
    else:
        button(W - 30 - 20 - d.textlength("Keep Both", font=small) - 24, y + 18, "Keep Both")
    y = top + 168

img.save(sys.argv[2])
print(img.size, "ends at", y)
