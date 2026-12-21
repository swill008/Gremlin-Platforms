"""Accepted tab with two sections (proposed): accepted conflicts and accepted unbound commands.
(Based on the Conflicts/Accepted drawing.) (15 S34, 2026-12-20): Conflicts lists only open pairs (a fix-me list);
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
tabs = [("Compare", 925, False), ("Conflicts  2", 1045, False), ("Accepted  4", 1175, True)]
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
head = ImageFont.truetype(FB, 19)
d.text((16, y), "ACCEPTED CONFLICTS  (1)", font=head, fill=grey)
y += 34
y = card_at(y, "J", "UI panels and Holo-Me", ("UI Panel Select", "Interface Mode"), ("Holo-Me Rotate", "Holo-Me"), True)
y += 6
d.line([(16, y), (W - 30, y)], fill=line_c)
y += 22
d.text((16, y), "ACCEPTED UNBOUND  (3)", font=head, fill=grey)
d.text((300, y + 2), "Commands you chose to leave without a key. They don't count in Not bound.", font=small, fill=grey)
y += 40
rows = [("Galaxy Map Home", "General / Galaxy Map"), ("Toggle Vanity Camera", "General / Camera Suite"), ("Night Vision", "Ship / Miscellaneous")]
for name, area in rows:
    d.rounded_rectangle([16, y, W - 30, y + 48], radius=8, fill=card, outline=line_c)
    d.text((36, y + 12), name, font=font, fill=fg)
    d.text((36 + d.textlength(name, font=font) + 14, y + 14), f"({area})", font=small, fill=grey)
    d.text((620, y + 14), "Go to", font=small, fill=blue)
    d.text((W - 30 - 20 - 60, y + 14), "Undo", font=small, fill=blue)
    y += 58
img = img.crop((0, 0, W, y + 20))
img.save(sys.argv[3])
print(img.size)
