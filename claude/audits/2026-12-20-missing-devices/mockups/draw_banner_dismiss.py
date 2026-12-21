"""The Elite report banner with Dismiss (proposed, 2026-12-20), drawn on the user's screenshot.
Run: python draw_banner_dismiss.py keybinds-list-now.png out.png
"""

import sys

from PIL import Image, ImageDraw, ImageFont

img = Image.open(sys.argv[1]).convert("RGB").crop((0, 0, 1461, 215))
d = ImageDraw.Draw(img)
font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 22)
small = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 19)
inside = img.getpixel((300, 150))
d.rectangle([80, 140, 1440, 190], fill=inside)
d.text((85, 147), "Elite reported problems loading your keybinds on 6 Sep 2026.", font=font, fill=(255, 255, 255))
btn = (64, 64, 66)
for x, t in ((1080, "Details…"), (1210, "Dismiss")):
    tw = d.textlength(t, font=small)
    d.rectangle([x, 145, x + tw + 26, 185], fill=btn)
    d.text((x + 13, 152), t, font=small, fill=(255, 255, 255))
img.save(sys.argv[2])
