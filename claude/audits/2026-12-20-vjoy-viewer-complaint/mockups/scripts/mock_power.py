import sys

from PIL import Image, ImageDraw, ImageFont

base_path, out = sys.argv[1], sys.argv[2]
F = r"C:\Windows\Fonts\segoeui.ttf"
FB = r"C:\Windows\Fonts\seguisb.ttf"


def font(size, bold=False):
    return ImageFont.truetype(FB if bold else F, size)


im = Image.open(base_path).convert("RGB")  # picture 12: EVO R card, his profile
d = ImageDraw.Draw(im)
hdr_bg = im.getpixel((700, 40))
row_bg = im.getpixel((1000, 140))

# EVO L button 5 holds Power (his export: EVO L's Change Mode -> Power, Temporary).
d.rectangle((415, 22, 1300, 60), fill=hdr_bg)
d.text(
    (425, 41), "Mode: Power (held)", font=font(21), fill=(170, 190, 175), anchor="lm"
)
# Power has no axis bindings for EVO R, so axis 2 is back on its Run output.
d.rectangle((893, 148, 1030, 171), fill=row_bg)
d.text((897, 159), "vJoy 3 Y", font=font(17), fill=(70, 110, 200), anchor="lm")

# His Power bindings for EVO R: button -> vJoy 2 button.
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
top1, top2, step, x0 = 461, 505, 78.2, 41
order = [1, 2, 3, 4, 5] + list(range(6, 24)) + list(range(24, 30))
ref_x = round(x0)  # chip "1 | 1"
box = im.getpixel((round(x0 + step) + 8, top1 + 8))
txt = (235, 235, 235)
for n, b in enumerate(order):
    row, k = (0, n) if n < 23 else (1, n - 23)
    x, y = round(x0 + k * step), (top1 if row == 0 else top2)
    if b == 5:  # not pressed now: drawn like the others, partner still "Extra"
        x6 = round(x0 + 5 * step)
        im.paste(im.crop((x6 - 3, top1 - 3, x6 + 33, top1 + 33)), (x - 3, y - 3))
        fill = im.getpixel((x + 6, y + 7))
        d.rectangle((x + 9, y + 7, x + 25, y + 23), fill=fill)
        d.text((x + 17, y + 15), "5", font=font(14, True), fill=txt, anchor="mm")
        continue
    if b in power:
        d.rectangle((x + 34, y + 4, x + 63, y + 26), fill=box)
        d.text(
            (x + 49, y + 15),
            f"v2 {power[b]}",
            font=font(10, True),
            fill=(140, 190, 255),
            anchor="mm",
        )
im.save(f"{out}/17-his-setup-evo-r-in-power.png")
