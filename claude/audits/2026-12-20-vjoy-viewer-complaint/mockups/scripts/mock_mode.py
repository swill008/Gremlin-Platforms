import sys

from PIL import Image, ImageDraw, ImageFont

src, out_dir = sys.argv[1], sys.argv[2]
base = Image.open(src).convert("RGB")
# The EVO R card of the real screenshot.
card = base.crop((0, 985, base.width, base.height))
F = r"C:\Windows\Fonts\segoeui.ttf"
FB = r"C:\Windows\Fonts\seguisb.ttf"
font = ImageFont.truetype(F, 21)
fontb = ImageFont.truetype(FB, 21)
x, cy = 425, 40  # just after "Running", on the header's text line

info = card.getpixel((1200, 1106 - 985))  # the blue of the output bars
text_dim = (170, 190, 175)


def state(name, label, highlight) -> None:
    im = card.copy()
    d = ImageDraw.Draw(im, "RGBA")
    f = fontb if highlight else font
    w = d.textlength(label, font=f)
    h = 30
    if highlight:
        d.rounded_rectangle(
            (x - 10, cy - h // 2 - 2, x + w + 10, cy + h // 2 + 2),
            radius=8,
            fill=info + (70,),
            outline=info + (255,),
            width=2,
        )
        d.text((x, cy), label, font=f, fill=(235, 245, 255), anchor="lm")
    else:
        d.text((x, cy), label, font=f, fill=text_dim, anchor="lm")
    im.save(f"{out_dir}/{name}.png")


state("1-mode-normal", "Mode: Run", False)
state("2-mode-switching", "Run \u2192 Extra", True)
state("3-mode-held", "Mode: Extra (held)", False)
state("4-mode-release", "Extra \u2192 Run", True)
state("5-mode-switching-with-trigger", "Run \u2192 Extra  \u00b7  EVO R Button 5", True)
state(
    "6-mode-switching-renamed", "Run \u2192 Extra  \u00b7  Boost (EVO R Button 5)", True
)
