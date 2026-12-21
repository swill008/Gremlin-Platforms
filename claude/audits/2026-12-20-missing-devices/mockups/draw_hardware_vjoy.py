"""Hardware drop-down with vJoy choices you can tell apart (15 S49), drawn on the user's screenshot.

The sticks behind each vJoy are examples. Run: python draw_hardware_vjoy.py hardware-dropdown-now.png out.png
"""

import sys

from PIL import Image, ImageDraw, ImageFont

img = Image.open(sys.argv[1]).convert("RGB")
W, H = img.size
big = Image.new("RGB", (W + 260, H), (0, 0, 0))
big.paste(img, (0, 0))
d = ImageDraw.Draw(big)
bg = img.getpixel((60, 350))
font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 20)
grey = (150, 150, 150)
# widen the open list and redraw its three vJoy rows
right = 494 + 260
d.rectangle([48, 155, right, 428], outline=(90, 90, 90), fill=bg)
rows = [
    ("Nothing: leave these empty", None),
    ("VKBSim NXT  SEM THQ FSM.GA", None),
    ("VKBsim Gladiator EVO OT L", None),
    ("VKBsim Gladiator EVO R", None),
    ("vJoy 1", "← your VKBsim Gladiator EVO R"),
    ("vJoy 2", "← your VKBsim Gladiator EVO OT L"),
    ("vJoy 3", "(nothing feeds it in your profile)"),
]
y = 162
for i, (a, b) in enumerate(rows):
    if i == 2:
        d.rectangle([50, y - 6, right - 2, y + 32], fill=(44, 62, 92))
        d.rectangle([50, y - 6, 53, y + 32], fill=(80, 120, 240))
    d.text((66, y), a, font=font, fill=(255, 255, 255))
    if b:
        x = 66 + d.textlength(a, font=font) + 10
        d.text((x, y), b, font=font, fill=grey)
    y += 39
big.save(sys.argv[2])
