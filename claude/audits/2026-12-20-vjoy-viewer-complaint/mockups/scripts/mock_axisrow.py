import sys

from PIL import Image, ImageDraw, ImageFont

base_path, out = sys.argv[1], sys.argv[2]
F = r"C:\Windows\Fonts\segoeui.ttf"
FB = r"C:\Windows\Fonts\seguisb.ttf"


def font(size, bold=False):
    return ImageFont.truetype(FB if bold else F, size)


base = Image.open(base_path).convert("RGB")  # picture 12: held in Extra
W, H = base.size
row_h = 36
cut = 320  # just below the Rz row
filler = base.crop((0, cut - 2, W, cut - 1)).resize((W, row_h))
new = Image.new("RGB", (W, H + row_h))
new.paste(base.crop((0, 0, W, cut)), (0, 0))
new.paste(filler, (0, cut))
new.paste(base.crop((0, cut, W, H)), (0, cut + row_h))
d = ImageDraw.Draw(new)
track = base.getpixel((1700, 157))
blue = base.getpixel((1200, 122))
green = base.getpixel((300, 122))
row_bg = base.getpixel((1000, 140))
vlabel = (120, 170, 255)

# The new row: EVO R button 7 sends to vJoy 3 Slider 2 (example). Same look as the axis rows.
y = cut + 18
d.text((30, y), "B7", font=font(19), fill=(220, 230, 220), anchor="lm")
# left side: the button, pressed (a full bar reads as "on")
d.rectangle((87, y - 3, 883, y + 3), fill=track)
d.rectangle((87, y - 3, 883, y + 3), fill=green)
d.text((897, y), "vJoy 3 S2", font=font(17), fill=vlabel, anchor="lm")
d.rectangle((1047, y - 3, 1845, y + 3), fill=track)
d.rectangle((1047, y - 3, 1690, y + 3), fill=blue)
# Button 7 in the button list now points up to its axis row.
new.save(f"{out}/16-q10-axis-row-for-button.png")
# Button 7's chip partner names its axis row.
img = Image.open(f"{out}/16-q10-axis-row-for-button.png")
d = ImageDraw.Draw(img)
x, top = round(41 + 6 * 78.2), 461 + row_h
d.rectangle(
    (x + 33, top + 3, x + 64, top + 27), fill=(10, 20, 14), outline=blue, width=2
)
d.text((x + 48, top + 15), "S2", font=font(11, True), fill=(230, 240, 255), anchor="mm")
img.save(f"{out}/16-q10-axis-row-for-button.png")
