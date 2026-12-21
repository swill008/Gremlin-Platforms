"""Hardware with the vJoy order folded in (proposed, 2026-12-20): each Elite vJoy row says which
vJoy device it is, with Confirmed and Check, so Hardware is the one place about devices.
Run: python draw_hardware_vjoyorder.py vjoy-order-now.png out.png
"""

import sys

from PIL import Image, ImageDraw, ImageFont

src = Image.open(sys.argv[1]).convert("RGB")
W, H = 1460, 330
img = Image.new("RGB", (W, H), (0, 0, 0))
d = ImageDraw.Draw(img)
F, FB = "C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/segoeuib.ttf"
head = ImageFont.truetype(FB, 20)
bold = ImageFont.truetype(FB, 19)
font = ImageFont.truetype(F, 19)
small = ImageFont.truetype(F, 16)
fg, grey, line_c = (255, 255, 255), (165, 165, 165), (90, 90, 90)
confirmed = src.crop((455, 113, 555, 147))
check = src.crop((571, 105, 658, 154))
helpmark = src.crop((672, 113, 704, 147))
d.text((20, 12), "Hardware", font=head, fill=fg)
d.line([(20, 44), (W - 20, 44)], fill=line_c)
rows = [
    ("Keyboard", "213 commands", "A keyboard needs no change.", None),
    ("vJoy (Elite's vJoy 1)", "35 commands", "vJoy stays vJoy.", "is vJoy device 1"),
    ("vJoy (Elite's vJoy 2)", "36 commands", "vJoy stays vJoy.", "is vJoy device 2"),
    ("Mouse", "21 commands", "A mouse needs no change.", None),
]
y = 60
for name, cmds, note, order in rows:
    d.text((20, y + 8), name, font=bold, fill=fg)
    d.text((330, y + 8), cmds, font=font, fill=grey)
    d.text((470, y + 8), "→  " + note, font=font, fill=grey)
    if order:
        x = 760
        d.text((x, y + 8), order, font=font, fill=fg)
        x += d.textlength(order, font=font) + 16
        img.paste(confirmed, (int(x), y + 2))
        x += confirmed.width + 14
        img.paste(check, (int(x), y - 6))
        x += check.width + 12
        img.paste(helpmark, (int(x), y + 2))
    y += 52
d.text((760, y + 2), "This control sends to vJoy device 2, as the order says.", font=small, fill=(234, 179, 8))
img.save(sys.argv[2])
