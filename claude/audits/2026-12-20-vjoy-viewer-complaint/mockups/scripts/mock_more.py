import sys

from PIL import Image, ImageDraw, ImageFont

base_path, out = sys.argv[1], sys.argv[2]
run_path = sys.argv[3]  # picture 1: Run, button 5 not pressed
F = r"C:\Windows\Fonts\segoeui.ttf"
FB = r"C:\Windows\Fonts\seguisb.ttf"


def font(size, bold=False):
    return ImageFont.truetype(FB if bold else F, size)


base = Image.open(base_path).convert("RGB")
hdr_bg = base.getpixel((700, 40))
row_bg = base.getpixel((1000, 140))
track = base.getpixel((1700, 157))
blue = base.getpixel((1200, 122))
green = base.getpixel((300, 122))
vlabel = (70, 110, 200)
dim = (85, 105, 92)


def header(d, text, pill) -> None:
    d.rectangle((415, 22, 1300, 60), fill=hdr_bg)
    f = font(21, pill)
    if pill:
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
        d.text((425, 41), text, font=f, fill=(170, 190, 175), anchor="lm")


def y_row(d, label, colour, bar_to) -> None:
    d.rectangle((893, 148, 1030, 171), fill=row_bg)
    d.text((897, 159), label, font=font(17), fill=colour, anchor="lm")
    d.rectangle((1047, 150, 1845, 164), fill=row_bg)
    d.rectangle((1047, 155, 1845, 159), fill=track)
    if bar_to:
        d.rectangle((1047, 154, bar_to, 160), fill=blue)


# ---- question 9: an input that sends only in Extra ----
run = Image.open(run_path).convert("RGB")
d = ImageDraw.Draw(run)
header(d, "Mode: Run", False)
y_row(d, "\u2014 in Run", dim, None)
run.save(f"{out}/13-q9-row-kept-in-run.png")

extra = base.copy()
d = ImageDraw.Draw(extra)
header(d, "Run \u2192 Extra  \u00b7  EVO R Button 5", True)
y_row(d, "vJoy 3 S1", (120, 170, 255), 1445)
extra.save(f"{out}/14-q9-row-lit-in-extra.png")

# ---- question 10: a button that sends to a vJoy axis ----
cross = base.copy()
d = ImageDraw.Draw(cross)
top1, top2, ch, step, x0, cw = 461, 505, 30, 78.2, 41, 66
chips = []
for k in range(23):
    x = round(x0 + k * step)
    chips.append(cross.crop((x, top1, x + cw, top1 + ch)))
for k in range(6):
    x = round(x0 + k * step)
    chips.append(cross.crop((x, top2, x + cw, top2 + ch)))
inner = cross.getpixel((1000, 498))
d.rectangle((x0 - 2, top1 - 1, 1838, top1 + ch + 1), fill=inner)
d.rectangle((x0 - 2, top2 - 1, 1838, top2 + ch + 1), fill=inner)

# Button 7 sends to vJoy 3 Slider 2: its partner is a small axis bar.
wide = 66 + 78
seven = Image.new("RGB", (wide, ch), inner)
sd = ImageDraw.Draw(seven)
sd.rectangle((3, 3, 31, 27), fill=green)
sd.text((17, 15), "7", font=font(15, True), fill=(10, 30, 15), anchor="mm")
sd.rectangle((33, 3, wide - 2, 27), outline=blue, width=2)
sd.text((40, 15), "S2", font=font(12, True), fill=(230, 240, 255), anchor="lm")
sd.rectangle((66, 12, wide - 8, 18), fill=track)
sd.rectangle((66, 12, wide - 30, 18), fill=blue)
order = chips[:6] + [seven] + chips[7:]
x, y = x0, top1
for im in order:
    if x + im.width > 1840:
        x, y = x0, top2
    cross.paste(im, (round(x), y))
    x += im.width + (step - cw)
# A note under the card for the picture only.
cross.save(f"{out}/15-q10-button-to-axis.png")
