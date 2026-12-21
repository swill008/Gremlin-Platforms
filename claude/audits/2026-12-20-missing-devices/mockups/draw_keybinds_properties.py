"""Keybinds Properties box (proposed, 2026-12-20): a friendly name for imported keybinds and a quick
summary of what they hold. Colours and buttons from the user's screenshots; the contents are examples.
Run: python draw_keybinds_properties.py now.png out.png
"""

import sys

from PIL import Image, ImageDraw, ImageFont

src = Image.open(sys.argv[1]).convert("RGB")
W, H = 820, 760
img = Image.new("RGB", (W, H), (0, 0, 0))
d = ImageDraw.Draw(img)
F, FB = "C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/segoeuib.ttf"
title = ImageFont.truetype(FB, 24)
head = ImageFont.truetype(FB, 18)
font = ImageFont.truetype(F, 20)
small = ImageFont.truetype(F, 18)
fg, grey, line_c, field = (255, 255, 255), (165, 165, 165), (70, 70, 70), (20, 20, 22)
close_btn = src.crop((745, 519, 823, 569))
d.rectangle([0, 0, W - 1, H - 1], outline=(90, 90, 90))
d.text((28, 22), "Keybinds Properties", font=title, fill=fg)


def label(y, text):
    d.text((28, y), text.upper(), font=head, fill=grey)
    return y + 32


def rule(y):
    d.line([(28, y), (W - 28, y)], fill=line_c)
    return y + 22


y = label(76, "Name")
d.rectangle([28, y, W - 28, y + 44], fill=field, outline=(110, 110, 110))
d.text((42, y + 9), "VKB Gladiator pair (from the forum)", font=font, fill=fg)
y += 52
d.text((28, y), "Only the name Gremlin shows. Elite's file keeps its own name.", font=small, fill=grey)
y += 42
y = rule(y)

rows = [
    ("File", "VKB NXT EVO + OTA v1.4.2.binds"),
    ("Elite's preset name", "VKB NXT EVO + OTA v1"),
    ("Imported", "20 Dec 2026, 18:55, from Downloads"),
    ("Commands", "422; 238 of them bound"),
]
for k, v in rows:
    d.text((28, y), k, font=font, fill=grey)
    d.text((300, y), v, font=font, fill=fg)
    y += 36
y += 10
y = rule(y)

y = label(y, "Devices")
devs = [
    ("Keyboard", "290 commands"),
    ("Mouse", "4 commands"),
    ("VKB stick (231D 0200)", "124 commands"),
    ("VKB stick (231D 3201)", "102 commands"),
    ("Xbox-style controller", "none"),
]
for k, v in devs:
    d.text((28, y), k, font=font, fill=fg)
    d.text((420, y), v, font=font, fill=grey)
    y += 36
y += 10
y = rule(y)
d.text((28, y), "Not active in Elite. Use Make Active to load them into Elite.", font=small, fill=grey)
img.paste(close_btn, (W - 28 - close_btn.width, H - 24 - close_btn.height))
img.save(sys.argv[2])
print(img.size, y)
