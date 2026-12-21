"""The proposed Missing devices window (15 S43, 2026-12-20), drawn on the real one.

Colours, font and buttons come from the user's screenshot of 2.0.7 (now.png).
Devices and commands are examples. Run: python draw_missing_devices.py now.png out.png
"""

import sys

from PIL import Image, ImageDraw, ImageFont

src = Image.open(sys.argv[1]).convert("RGB")
W, H = 900, 1010
img = Image.new("RGB", (W, H), (0, 0, 0))
d = ImageDraw.Draw(img)
F = "C:/Windows/Fonts/segoeui.ttf"
FB = "C:/Windows/Fonts/segoeuib.ttf"
title = ImageFont.truetype(FB, 24)
head = ImageFont.truetype(FB, 19)
font = ImageFont.truetype(F, 20)
small = ImageFont.truetype(F, 18)
fg, grey, line_c, card = (255, 255, 255), (165, 165, 165), (70, 70, 70), (22, 22, 22)
warn = (234, 179, 8)

show_btn = src.crop((617, 424, 823, 473))
close_btn = src.crop((745, 519, 823, 569))

d.rectangle([0, 0, W - 1, H - 1], outline=(90, 90, 90))
d.text((28, 22), "Missing devices", font=title, fill=fg)


def section(y, name, right=None):
    d.text((28, y), name.upper(), font=head, fill=grey)
    if right:
        tw = d.textlength(right, font=small)
        d.text((W - 32 - tw, y + 2), right, font=small, fill=grey)
    return y + 36


def rule(y):
    d.line([(28, y), (W - 28, y)], fill=line_c, width=1)
    return y + 26


y = section(78, "Not plugged in now", "checked 18:52")
d.text((28, y), "Elite won't load these keybinds until these are plugged in or moved.", font=font, fill=fg)
y += 44

cards = [
    ("vJoy device 2", "4 commands use it: Landing Gear, Cargo Scoop, Hardpoints …"),
    ("VKBsim Gladiator EVO R  (Elite: 231D0200)", "37 commands use it: Pitch, Roll, Fire Primary …"),
]
for name, uses in cards:
    d.rounded_rectangle([28, y, W - 28, y + 112], radius=8, fill=card, outline=line_c)
    d.text((48, y + 14), name, font=head, fill=fg)
    d.text((48, y + 46), uses, font=font, fill=grey)
    img.paste(show_btn, (W - 28 - 20 - show_btn.width, y + 112 - 12 - show_btn.height + 2))
    y += 128

d.text((28, y + 4), "Plug it in, or use Hardware to move its binds to another device.", font=font, fill=grey)
y += 52
y = rule(y)

y = section(y, "Elite's last load report", "6 Sep 2026, 06:22")
d.rounded_rectangle([28, y, W - 28, y + 74], radius=8, outline=warn)
d.text((48, y + 8), "⚠", font=ImageFont.truetype("C:/Windows/Fonts/seguisym.ttf", 22), fill=warn)
d.text((80, y + 10), "Older than your keybinds (changed 6 Sep, 08:21). It may be out of", font=font, fill=warn)
d.text((76, y + 38), "date; Elite updates it the next time it loads them.", font=font, fill=warn)
y += 96
items = [
    ("Elite had errors loading Custom.4.2.binds.", None),
    ("MouseGUI is in the file twice. Elite uses the first; this is harmless.", None),
    ("An Xbox-style controller was missing.", "Your keybinds no longer use it."),
]
for text, sub in items:
    d.text((40, y), "•", font=font, fill=fg)
    d.text((64, y), text, font=font, fill=fg)
    y += 32
    if sub:
        d.text((64, y), sub, font=font, fill=grey)
        y += 32
    y += 6
y += 14
y = rule(y)

y = section(y, "Why this matters")
for t in ["When one device is missing, Elite skips the whole keybinds file and",
          "uses its default keyboard and mouse controls instead."]:
    d.text((28, y), t, font=font, fill=grey)
    y += 30

img.paste(close_btn, (W - 28 - close_btn.width, H - 24 - close_btn.height))
img.save(sys.argv[2])
print(img.size, "content ends at", y)
