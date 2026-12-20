"""Pictures 18-19: every recommendation together, on his EVO R card, with one example binding.

Example (not in his profile): in Extra, EVO R button 7 sends to vJoy 3 Slider 2
instead of vJoy 3 button 7. Shows question 9 a) (row kept, dimmed, in Run) and
question 10 a) (a full axis row for a button sent to an axis; the chip names it).
"""

import sys

from PIL import Image, ImageDraw, ImageFont

run_path, extra_path, out = sys.argv[1], sys.argv[2], sys.argv[3]
F = r"C:\Windows\Fonts\segoeui.ttf"
FB = r"C:\Windows\Fonts\seguisb.ttf"


def font(size, bold=False):
    return ImageFont.truetype(FB if bold else F, size)


row_h, cut = 36, 320  # the new row goes just below Rz
top1, step, x0 = 461, 78.2, 41


def with_row(path):
    base = Image.open(path).convert("RGB")
    W, H = base.size
    filler = base.crop((0, cut - 2, W, cut - 1)).resize((W, row_h))
    new = Image.new("RGB", (W, H + row_h))
    new.paste(base.crop((0, 0, W, cut)), (0, 0))
    new.paste(filler, (0, cut))
    new.paste(base.crop((0, cut, W, H)), (0, cut + row_h))
    return base, new


def draw_row(d, base, lit) -> None:
    track = base.getpixel((1700, 157))
    blue = base.getpixel((1200, 122))
    green = base.getpixel((300, 122))
    y = cut + 18
    d.text((30, y), "B7", font=font(19), fill=(220, 230, 220), anchor="lm")
    d.rectangle((87, y - 3, 883, y + 3), fill=track)
    d.rectangle((1047, y - 3, 1845, y + 3), fill=track)
    if lit:
        d.rectangle((87, y - 3, 883, y + 3), fill=green)  # button 7 pressed
        d.text((897, y), "vJoy 3 S2", font=font(17), fill=(120, 170, 255), anchor="lm")
        d.rectangle((1047, y - 3, 1845, y + 3), fill=blue)  # pressed: Slider 2 at full
    else:
        d.text(
            (897, y), "\u2014 in Run", font=font(17), fill=(85, 105, 92), anchor="lm"
        )


# Run: button 7 sends to vJoy 3 button 7 as always; its S2 row waits, dimmed.
base, run = with_row(run_path)
d = ImageDraw.Draw(run)
draw_row(d, base, False)
run.save(f"{out}/18-all-recommended-run.png")

# Extra held, button 7 pressed: the S2 row lights; chip 7 names its axis.
base, extra = with_row(extra_path)
d = ImageDraw.Draw(extra)
draw_row(d, base, True)
green = base.getpixel((300, 122))
blue = base.getpixel((1200, 122))
x, top = round(x0 + 6 * step), top1 + row_h
d.rectangle((x + 3, top + 3, x + 31, top + 27), fill=green)
d.text((x + 17, top + 15), "7", font=font(15, True), fill=(10, 30, 15), anchor="mm")
d.rectangle(
    (x + 33, top + 3, x + 64, top + 27), fill=(10, 20, 14), outline=blue, width=2
)
d.text((x + 48, top + 15), "S2", font=font(12, True), fill=(230, 240, 255), anchor="mm")
extra.save(f"{out}/19-all-recommended-extra.png")
