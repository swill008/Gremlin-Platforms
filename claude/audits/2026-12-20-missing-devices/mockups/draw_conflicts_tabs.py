"""Conflicts and Accepted tabs (15 S34, 2026-12-20): Conflicts lists only open pairs (a fix-me list);
Accepted lists the pairs you keep, each with a blue Undo. Drawn on the real tab look; pairs are examples.
Run: python draw_conflicts_tabs.py conflicts-now.png <conflicts|accepted> out.png
"""

import sys

from PIL import Image, ImageDraw, ImageFont

src = Image.open(sys.argv[1]).convert("RGB")
which = sys.argv[2]
W, H = 1297, 640
img = Image.new("RGB", (W, H), (0, 0, 0))
img.paste(src.crop((0, 0, W, 130)), (0, 0))
d = ImageDraw.Draw(img)
F, FB = "C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/segoeuib.ttf"
tab = ImageFont.truetype(F, 22)
head = ImageFont.truetype(FB, 19)
font = ImageFont.truetype(F, 20)
small = ImageFont.truetype(F, 18)
keyf = ImageFont.truetype(FB, 22)
fg, grey, line_c, card = (255, 255, 255), (165, 165, 165), (70, 70, 70), (28, 28, 30)
btn_bg, blue, green = (64, 64, 66), (147, 197, 253), (134, 239, 172)

# the tab row: shrink Compare..Conflicts and add Accepted
d.rectangle([900, 60, W, 125], fill=(0, 0, 0))
tabs = [("Compare", 925, False), ("Conflicts  2", 1045, which == "conflicts"), ("Accepted  1", 1175, which == "accepted")]
for t, x, on in tabs:
    d.text((x - 10, 76), t, font=tab, fill=fg if on else grey)
    if on:
        tw = d.textlength(t, font=tab)
        d.rectangle([x - 10, 112, x - 10 + tw, 115], fill=(80, 120, 240))


def button(x, y, text):
    tw = d.textlength(text, font=small)
    d.rectangle([x, y, x + tw + 24, y + 36], fill=btn_bg)
    d.text((x + 12, y + 6), text, font=small, fill=fg)


def card_at(y, key, ctx, a, b, accepted):
    d.rounded_rectangle([16, y, W - 30, y + 150], radius=8, fill=card, outline=line_c)
    kw = d.textlength(key, font=keyf)
    d.rounded_rectangle([36, y + 18, 36 + kw + 28, y + 56], radius=6, outline=(120, 120, 120))
    d.text((50, y + 22), key, font=keyf, fill=fg)
    d.text((36 + kw + 48, y + 26), ctx, font=small, fill=grey)
    for i, (name, area) in enumerate((a, b)):
        ry = y + 72 + i * 38
        d.text((56, ry + 4), name, font=font, fill=fg)
        nx = 56 + d.textlength(name, font=font) + 12
        d.text((nx, ry + 6), f"({area})", font=small, fill=grey)
        d.text((560, ry + 6), "Go to", font=small, fill=blue)
        if not accepted:
            button(650, ry, f"Change {name}")
    if accepted:
        tag = "Accepted: you keep both"
        tw = d.textlength(tag, font=small)
        d.text((W - 30 - 20 - tw - 90, y + 26), tag, font=small, fill=green)
        d.text((W - 30 - 20 - 60, y + 26), "Undo", font=small, fill=blue)
    else:
        button(W - 30 - 20 - d.textlength("Keep Both", font=small) - 24, y + 18, "Keep Both")
    return y + 168


y = 146
if which == "conflicts":
    d.text((16, y), "2 keys do two things at the same moment. Pressing one does both.", font=font, fill=fg)
    d.text((16, y + 30), "Keys shared between different situations (W for UI Panel Up and Move Forward) are normal in Elite and are not listed.", font=small, fill=grey)
    y += 74
    y = card_at(y, "Space", "On foot", ("Jump", "on foot"), ("Toggle Flashlight", "on foot"), False)
    y = card_at(y, "Ctrl + L", "Ship", ("Landing Gear", "ship"), ("Silent Running", "ship"), False)
else:
    d.text((16, y), "1 pair you chose to keep. Undo sends it back to Conflicts.", font=font, fill=fg)
    d.text((16, y + 30), "A pair comes back to Conflicts by itself if either of its binds changes.", font=small, fill=grey)
    y += 74
    y = card_at(y, "J", "UI panels and Holo-Me", ("UI Panel Select", "Interface Mode"), ("Holo-Me Rotate", "Holo-Me"), True)
img = img.crop((0, 0, W, max(y + 20, 420)))
img.save(sys.argv[3])
print(img.size)
