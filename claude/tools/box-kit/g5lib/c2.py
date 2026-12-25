import sys
from PIL import Image
D = sys.argv[1]
im = Image.open(f"{D}/filters-C.png").convert("RGB")
BG = im.getpixel((900, 1150))
def blank_row(y, x0, x1):
    return all(sum(abs(a-b) for a,b in zip(im.getpixel((x,y)),BG)) < 40 for x in range(x0, x1, 2))
def first_content(y0, y1, x0, x1):
    for y in range(y0, y1):
        if not blank_row(y, x0, x1): return y
# left: the Settings heading is the first content after the legend's last line (legend ends near y 915)
leg_end = next(y for y in range(900, 960) if blank_row(y, 24, 1050))
settings_top = first_content(leg_end, 1000, 24, 1050)
# right: the list's first row after the Fits box
fits_bot = next(y for y in range(200, 300) if blank_row(y, 1066, 1650))
list_top = first_content(fits_bot, 330, 1066, 1650)
print("settings_top", settings_top, "list_top", list_top)
SH = 20
out = im.copy()
def shift(x0, x1, y0):
    part = im.crop((x0, y0 - 4, x1, im.height - 6 - SH))
    out.paste(Image.new("RGB", (x1 - x0, im.height - 6 - (y0 - 4)), BG), (x0, y0 - 4))
    out.paste(part, (x0, y0 - 4 + SH))
shift(14, 1056, settings_top)
shift(1058, im.width - 4, list_top)
out.save(f"{D}/proposed-C2.png")
pair = Image.new("RGB", (im.width * 2 + 40, im.height), (40, 40, 40))
pair.paste(im, (0, 0)); pair.paste(out, (im.width + 40, 0))
pair.save(f"/var/tmp/aibox-scratch/master/g5lib/c2-compare.png")
print("ok")
