"""Picture 17: his EVO R card while EVO L button 5 holds Power; other-vJoy chips read "v2 30"."""

import sys

from PIL import Image, ImageDraw, ImageFont

run_path, out = sys.argv[1], sys.argv[2]  # picture 1: Run, button 5 not pressed
F = r"C:\Windows\Fonts\segoeui.ttf"
FB = r"C:\Windows\Fonts\seguisb.ttf"


def font(size, bold=False):
    return ImageFont.truetype(FB if bold else F, size)


im = Image.open(run_path).convert("RGB")
d = ImageDraw.Draw(im)
hdr_bg = im.getpixel((700, 40))
d.rectangle((415, 22, 1300, 60), fill=hdr_bg)
d.text(
    (425, 41), "Mode: Power (held)", font=font(21), fill=(170, 190, 175), anchor="lm"
)

# His Power bindings for EVO R (checked against his 07:58 export): button -> vJoy 2 button.
power = {
    15: 30,
    11: 31,
    12: 32,
    13: 33,
    14: 34,
    20: 35,
    16: 36,
    17: 37,
    18: 38,
    19: 39,
    1: 40,
    21: 41,
    22: 42,
    3: 43,
    4: 44,
    10: 45,
    6: 46,
    7: 47,
    8: 48,
    9: 49,
}
top1, top2, step, x0, cw, ch = 461, 505, 78.2, 41, 66, 30
gap = step - cw
order = [1, 2, 3, 4, 5] + list(range(6, 30))
chips = {}
for n, b in enumerate(order):
    row, k = (0, n) if n < 23 else (1, n - 23)
    x, y = round(x0 + k * step), (top1 if row == 0 else top2)
    chips[b] = im.crop((x - 3, y - 3, x + cw + 3, y + ch + 3))
inner = im.getpixel((1000, 498))
d.rectangle((x0 - 4, top1 - 4, 1840, top1 + ch + 4), fill=inner)
d.rectangle((x0 - 4, top2 - 4, 1840, top2 + ch + 4), fill=inner)

ref = chips[2]
box = ref.getpixel((3 + 40, 3 + 6))  # inside chip 2's right box, away from the digit
edge = ref.getpixel((3 + 34, 3 + 2))
label_w = 46


def wide_chip(b):
    left = chips[b].crop((0, 0, 3 + 33, ch + 6))
    w = 3 + 33 + label_w + 3
    c = Image.new("RGB", (w, ch + 6), inner)
    c.paste(left, (0, 0))
    cd = ImageDraw.Draw(c)
    cd.rounded_rectangle(
        (3 + 33, 3 + 1, 3 + 33 + label_w, 3 + ch - 1),
        radius=3,
        fill=box,
        outline=(110, 150, 200),
        width=1,
    )
    cd.text(
        (3 + 33 + label_w // 2, 3 + ch // 2),
        f"v2 {power[b]}",
        font=font(11, True),
        fill=(150, 195, 255),
        anchor="mm",
    )
    return c


x, y = x0 - 3, top1 - 3
for b in order:
    c = wide_chip(b) if b in power else chips[b]
    if x + c.width > 1843:
        x, y = x0 - 3, top2 - 3
    im.paste(c, (round(x), y))
    x += c.width - 6 + gap
im.save(f"{out}/17-his-setup-evo-r-in-power.png")
