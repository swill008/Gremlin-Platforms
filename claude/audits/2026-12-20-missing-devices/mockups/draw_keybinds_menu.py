"""Right-click menu on a keybinds entry (proposed, 2026-12-20), drawn on the user's screenshot.
Run: python draw_keybinds_menu.py keybinds-list-now.png out.png
"""

import sys

from PIL import Image, ImageDraw, ImageFont

img = Image.open(sys.argv[1]).convert("RGB")
W, H = img.size
big = Image.new("RGB", (W, H + 260), (0, 0, 0))
big.paste(img, (0, 0))
d = ImageDraw.Draw(big)
font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 21)
small = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 18)
menu_bg, line_c, grey = (40, 40, 44), (80, 80, 86), (150, 150, 150)
# the hovered entry
d.rectangle([146, 320, 670, 356], fill=(44, 62, 92))
d.text((157, 324), "VKB NXT EVO + OTA v1 (imported)", font=font, fill=(255, 255, 255))
x0, y0 = 520, 345
items = [
    ("Properties…", ""), ("Rename…", ""), None,
    ("Make Active", ""), ("Compare with Active", ""), None,
    ("Duplicate", ""), ("Export…", "save a .binds copy to share"), ("Show in Folder", ""), None,
    ("Delete", "imported only; asks first"),
]
w, row = 470, 38
h = sum(10 if it is None else row for it in items) + 12
d.rounded_rectangle([x0, y0, x0 + w, y0 + h], radius=6, fill=menu_bg, outline=line_c)
y = y0 + 6
for it in items:
    if it is None:
        d.line([(x0 + 10, y + 5), (x0 + w - 10, y + 5)], fill=line_c)
        y += 10
        continue
    t, note = it
    d.text((x0 + 18, y + 6), t, font=font, fill=(255, 255, 255))
    if note:
        d.text((x0 + 18 + d.textlength(t, font=font) + 12, y + 9), note, font=small, fill=grey)
    y += row
big = big.crop((0, 0, W, max(H, y0 + h + 20)))
big.save(sys.argv[2])
print(big.size)
