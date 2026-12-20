import sys

from PIL import Image, ImageDraw, ImageFont

shots, viewer_src, out = sys.argv[1], sys.argv[2], sys.argv[3]
F = r"C:\Windows\Fonts\segoeui.ttf"
FB = r"C:\Windows\Fonts\seguisb.ttf"


def font(size, bold=False):
    return ImageFont.truetype(FB if bold else F, size)


SYM = r"C:\Windows\Fonts\seguisym.ttf"


def warn_text(d, xy, text, size, fill, bold=False):
    """Draws text whose leading \u26a0 comes from Segoe UI Symbol; returns the end x."""
    x, y = xy
    if text.startswith("\u26a0"):
        sf = ImageFont.truetype(SYM, size)
        d.text((x, y), "\u26a0", font=sf, fill=fill, anchor="lm")
        x += d.textlength("\u26a0 ", font=sf)
        text = text[1:].lstrip()
    f = font(size, bold)
    d.text((x, y), text, font=f, fill=fill, anchor="lm")
    return x + d.textlength(text, font=f)


RED = (232, 72, 72)
GREY = (150, 150, 150)
LINK = (110, 170, 255)

# ---- Home: the vJoy card in three states ----
home = Image.open(f"{shots}/home.jpg").convert("RGB")
card = (553, 540, 797, 843)  # the front vJoy card
crop = (262, 505, 1045, 862)
bg = home.getpixel((700, 836))


def home_state(name, outline, line, colour, link) -> None:
    im = home.copy()
    d = ImageDraw.Draw(im)
    if outline:
        d.rounded_rectangle(card, radius=4, outline=RED, width=3)
    else:  # nothing sends to it
        d.rectangle((558, 803, 790, 820), fill=bg)
        d.text((562, 812), "Driven by: \u2014", font=font(12), fill=GREY, anchor="lm")
    d.rectangle((558, 821, 790, 840), fill=bg)
    f = font(12)
    end = warn_text(d, (562, 831), line, 12, colour)
    if link:
        x = end + 8
        d.text((x, 831), link, font=f, fill=LINK, anchor="lm")
        w = d.textlength(link, font=f)
        d.line((x, 838, x + w, 838), fill=LINK, width=1)
    im.crop(crop).save(f"{out}/{name}.png")


home_state(
    "8-home-vjoy-not-claimed",
    True,
    "\u26a0 20 outputs used but not claimed",
    RED,
    "Claim",
)
home_state(
    "9-home-vjoy-no-module", True, "\u26a0 No output module, not sent", RED, "Set up"
)
home_state("10-home-vjoy-no-module-unused", False, "No output module yet", GREY, None)

# ---- Output View: the bound but not claimed section ----
ov = Image.open(f"{shots}/outputview.jpg").convert("RGB")
d = ImageDraw.Draw(ov)
y0 = 535
bx = (
    warn_text(
        d, (535, y0), "\u26a0 Bound but not claimed, so not sent (20)", 14, RED, True
    )
    + 14
)
d.rounded_rectangle((bx, y0 - 13, bx + 64, y0 + 13), radius=4, fill=(60, 110, 230))
d.text((bx + 32, y0), "Claim", font=font(13, True), fill=(255, 255, 255), anchor="mm")
cols = [535, 596, 657, 718, 779, 840, 901]
dim_border, dim_text = (70, 70, 70), (105, 105, 105)
for i, n in enumerate(range(30, 50)):
    x = cols[i % 7]
    y = y0 + 22 + (i // 7) * 54
    d.rounded_rectangle((x, y, x + 55, y + 47), radius=3, outline=dim_border, width=1)
    for dx in range(x + 3, x + 53, 6):  # dashed look: gaps in the top edge
        d.line((dx + 3, y, dx + 5, y), fill=(0, 0, 0))
    d.text((x + 27, y + 16), "Button", font=font(11), fill=dim_text, anchor="mm")
    d.text((x + 27, y + 33), str(n), font=font(13, True), fill=dim_text, anchor="mm")
# A tooltip on one chip.
tx, ty = cols[0], y0 + 22 + 3 * 54 + 4
tip = "Sent by VKBsim Gladiator EVO OT L Button 15 (Default). Not claimed by vJoy 1, so nothing is sent."
tw = d.textlength(tip, font=font(12))
d.rectangle((tx, ty, tx + tw + 16, ty + 24), fill=(40, 40, 40), outline=(90, 90, 90))
d.text((tx + 8, ty + 12), tip, font=font(12), fill=(225, 225, 225), anchor="lm")
ov.save(f"{out}/11-output-view-not-claimed.png")

# ---- vJoy Viewer: hats row and the Change Mode chip (EVO R card, held in Extra) ----
v = Image.open(viewer_src).convert("RGB")
card_v = v.crop((0, 985, v.width, v.height))
W, H = card_v.size
split = 1312 - 985  # just above "Mapped buttons"
hats_h, mode_h = 90, 10
filler = card_v.crop(
    (0, split - 6, W, split - 5)
)  # one empty row: card colour and side edges


def strip(h):
    return filler.resize((W, h))


new = Image.new("RGB", (W, H + hats_h + mode_h))
new.paste(card_v.crop((0, 0, W, split)), (0, 0))
new.paste(strip(hats_h), (0, split))
new.paste(card_v.crop((0, split, W, H - 10)), (0, split + hats_h))
new.paste(strip(mode_h), (0, H - 10 + hats_h))
new.paste(card_v.crop((0, H - 10, W, H)), (0, H - 10 + hats_h + mode_h))
d = ImageDraw.Draw(new)
cardbg = card_v.getpixel((700, 86))
label = card_v.getpixel((40, 339))
green = card_v.getpixel((300, 122))
blue = card_v.getpixel((1200, 122))
vlabel = (70, 110, 200)
label = (150, 175, 155)

d.text(
    (425, 40), "Mode: Extra (held)", font=font(21), fill=(170, 190, 175), anchor="lm"
)
d.rectangle((893, 148, 1000, 170), fill=card_v.getpixel((1010, 159)))
d.text((897, 159), "vJoy 3 S1", font=font(17), fill=vlabel, anchor="lm")

hy = split + 4
d.text((29, hy), "Mapped hats", font=font(19), fill=label, anchor="lt")


def hat(cx, cy, colour, lit) -> None:
    pts = {
        "N": (0, -1),
        "NE": (1, -1),
        "E": (1, 0),
        "SE": (1, 1),
        "S": (0, 1),
        "SW": (-1, 1),
        "W": (-1, 0),
        "NW": (-1, -1),
    }
    for k, (dx, dy) in pts.items():
        x, y = cx + dx * 20, cy + dy * 20
        c = colour if k == lit else (60, 75, 64)
        d.ellipse((x - 5, y - 5, x + 5, y + 5), fill=c)
    d.ellipse((cx - 4, cy - 4, cx + 4, cy + 4), outline=(90, 110, 95), width=2)


d.text((35, hy + 55), "H1", font=font(19), fill=(220, 230, 220), anchor="lm")
hat(140, hy + 55, green, None)
d.text((897, hy + 55), "vJoy 3 Hat 1", font=font(17), fill=vlabel, anchor="lm")
hat(1100, hy + 55, blue, None)

# Button 5 (Change Mode) in its place in the button list, lit while held.
top1, top2, ch, step, x0, cw = 461, 505, 30, 78.2, 41, 66
chips = []
for k in range(23):
    x = round(x0 + k * step)
    chips.append(new.crop((x, top1, x + cw, top1 + ch)))
for k in range(5):
    x = round(x0 + k * step)
    chips.append(new.crop((x, top2, x + cw, top2 + ch)))
inner = new.getpixel((1000, 498))
d.rectangle((x0 - 2, top1 - 1, 1838, top1 + ch + 1), fill=inner)
d.rectangle((x0 - 2, top2 - 1, 1838, top2 + ch + 1), fill=inner)
five = Image.new("RGB", (cw, ch), inner)
fd = ImageDraw.Draw(five)
fd.rectangle((3, 3, 31, 27), fill=green)
fd.text((17, 15), "5", font=font(15, True), fill=(10, 30, 15), anchor="mm")
fd.rectangle((33, 3, 64, 27), outline=blue, width=2)
fd.text((48, 15), "Extra", font=font(10, True), fill=(230, 240, 255), anchor="mm")
order = chips[:4] + [five] + chips[4:]
for n, im in enumerate(order):
    row, k = (0, n) if n < 23 else (1, n - 23)
    x = round(x0 + k * step)
    new.paste(im, (x, top1 if row == 0 else top2))
new.save(f"{out}/12-viewer-hats-and-mode-chip.png")
