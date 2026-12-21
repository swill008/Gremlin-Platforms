"""Where Properties… goes (proposed, 2026-12-20), drawn on the user's screenshot of the Keybinds row.
The drop-down shows Elite's own name unless a friendly name is set (the second entry has one).
Run: python draw_keybinds_button.py keybinds-list-now.png out.png
"""

import sys

from PIL import Image, ImageDraw, ImageFont

img = Image.open(sys.argv[1]).convert("RGB")
d = ImageDraw.Draw(img)
font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 22)
btn = img.crop((690, 228, 896, 275))           # the real "Import Keybinds..." button
bg_btn = img.getpixel((700, 240))
# move Make Active / Undo in Elite right to make room
row = img.crop((905, 226, 1225, 277))
d.rectangle([905, 226, 1461, 277], fill=(0, 0, 0))
img.paste(row, (1060, 226))
# the new Properties… button, same look as Import Keybinds…
d.rectangle([905, 228, 1045, 275], fill=bg_btn)
d.text((918, 238), "Properties…", font=font, fill=(255, 255, 255))
# the open list: second entry shows its friendly name, Elite's name in grey after it
lb = img.getpixel((300, 337))
d.rectangle([146, 318, 670, 356], fill=lb)
d.text((157, 324), "VKB Gladiator pair", font=font, fill=(255, 255, 255))
x = 157 + d.textlength("VKB Gladiator pair", font=font) + 10
d.text((x, 326), "(VKB NXT EVO + OTA v1, imported)", font=ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 19), fill=(150, 150, 150))
d.rectangle([900, 222, 1050, 281], outline=(234, 179, 8), width=3)
img.save(sys.argv[2])
