"""The Elite report banner after Dismiss (proposed, 2026-12-20): it stays, quiet and grey, with Details….
Run: python draw_banner_grey.py keybinds-list-now.png out.png
"""

import sys

from PIL import Image, ImageDraw, ImageFont

img = Image.open(sys.argv[1]).convert("RGB").crop((0, 0, 1461, 215))
d = ImageDraw.Draw(img)
font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 22)
small = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 19)
d.rectangle([30, 122, 1461, 204], fill=(0, 0, 0))
d.rounded_rectangle([33, 125, 1458, 201], radius=4, fill=(38, 38, 40), outline=(70, 70, 74))
d.text((55, 147), "Elite's last load report: 6 Sep 2026 (seen).", font=font, fill=(170, 170, 170))
tw = d.textlength("Details…", font=small)
d.rectangle([1210, 145, 1210 + tw + 26, 185], fill=(64, 64, 66))
d.text((1223, 152), "Details…", font=small, fill=(255, 255, 255))
img.save(sys.argv[2])
