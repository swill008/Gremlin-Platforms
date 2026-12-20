"""Pictures 1-6 on the full approved design, from picture 12 (his EVO R card, Extra held)."""

import sys

from PIL import Image, ImageDraw, ImageFont

base_path, out = sys.argv[1], sys.argv[2]
F = r"C:\Windows\Fonts\segoeui.ttf"
FB = r"C:\Windows\Fonts\seguisb.ttf"


def font(size, bold=False):
    return ImageFont.truetype(FB if bold else F, size)


base = Image.open(base_path).convert("RGB")
hdr_bg = base.getpixel((700, 40))
row_bg = base.getpixel((1000, 140))
blue = base.getpixel((1200, 122))
top1, step, x0 = 461, 78.2, 41
chip2 = round(x0 + step)
box = base.getpixel((chip2 + 8, top1 + 8))
edge = base.getpixel((chip2 + 3, top1 + 15))
gap = base.getpixel((chip2 - 6, top1 + 15))


def plain_five(im, d) -> None:
    """Button 5 not pressed: chip 6's left half copied, its digit changed to 5."""
    x5, x6 = round(x0 + 4 * step), round(x0 + 5 * step)
    half = im.crop((x6 - 3, top1 - 3, x6 + 33, top1 + 33))
    im.paste(half, (x5 - 3, top1 - 3))
    fill = im.getpixel((x5 + 6, top1 + 7))
    d.rectangle((x5 + 9, top1 + 7, x5 + 25, top1 + 23), fill=fill)
    d.text(
        (x5 + 17, top1 + 15),
        "5",
        font=font(14, True),
        fill=(235, 235, 235),
        anchor="mm",
    )


def header(d, text, pill) -> None:
    d.rectangle((415, 22, 1300, 60), fill=hdr_bg)
    if pill:
        f = font(21, True)
        w = d.textlength(text, font=f)
        d.rounded_rectangle(
            (415, 25, 415 + w + 20, 57),
            radius=8,
            fill=(40, 90, 120),
            outline=blue,
            width=2,
        )
        d.text((425, 41), text, font=f, fill=(235, 245, 255), anchor="lm")
    else:
        d.text((425, 41), text, font=font(21), fill=(170, 190, 175), anchor="lm")


im_now = [None]


def run_outputs(d) -> None:
    """Run: axis 2 back on vJoy 3 Y; button 5 not pressed."""
    d.rectangle((893, 148, 1030, 171), fill=row_bg)
    d.text((897, 159), "vJoy 3 Y", font=font(17), fill=(70, 110, 200), anchor="lm")
    plain_five(im_now[0], d)


states = [
    ("1-mode-normal", "Mode: Run", False, True),
    ("2-mode-switching", "Run \u2192 Extra", True, False),
    ("3-mode-held", "Mode: Extra (held)", False, False),
    ("4-mode-release", "Extra \u2192 Run", True, True),
    (
        "5-mode-switching-with-trigger",
        "Run \u2192 Extra  \u00b7  EVO R Button 5",
        True,
        False,
    ),
    (
        "6-mode-switching-renamed",
        "Run \u2192 Extra  \u00b7  Boost (EVO R Button 5)",
        True,
        False,
    ),
]
for name, text, pill, in_run in states:
    im = base.copy()
    im_now = [im]
    d = ImageDraw.Draw(im)
    header(d, text, pill)
    if in_run:
        run_outputs(d)
    im.save(f"{out}/{name}.png")
