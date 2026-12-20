"""Picture 20: the Save Diagnostics dialog with the tick list and the trace line.

Drawn on the real dialog (gremlin-ctl screenshot of 2.0.6, 840x510): same colours,
font, check box and buttons; the window is made taller for the list. Sizes are
examples.
Run: python draw_20_save_diagnostics.py <now.png> <out.png>
"""

import sys

from PIL import Image, ImageDraw, ImageFont

src = Image.open(sys.argv[1]).convert("RGB")
W, H = 840, 760
img = Image.new("RGB", (W, H), (0, 0, 0))
d = ImageDraw.Draw(img)
font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 21)
small = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 18)
fg = (255, 255, 255)
grey = (170, 170, 170)

box_crop = src.crop((32, 139, 64, 171))  # the real unticked check box
save_btn = src.crop((24, 192, 111, 240))
close_btn = src.crop((738, 438, 816, 486))


def tick(x, y, on) -> None:
    img.paste(box_crop, (x, y))
    if on:
        d.line([(x + 7, y + 16), (x + 13, y + 23), (x + 25, y + 8)], fill=fg, width=3)


intro = [
    "This saves one zip to send with a problem report. Tick what goes",
    "in it. Your user name in folder paths is replaced by <user>.",
]
y = 30
for line in intro:
    d.text((24, y), line, font=font, fill=fg)
    y += 30

parts = [
    ("Logs (with the trace when there is one)", "2.4 MB", True),
    ("Settings", "12 KB", True),
    ("Devices", "8 KB", True),
    ("Module files", "40 KB", True),
    ("Device exports (.gmap, all modes)", "1.1 MB", True),
    ("History", "310 KB", True),
    ("vJoy driver report", "4 KB", True),
    ("Window screenshots (every open window)", "about 1 MB", False),
    ("The open profile", "60 KB", False),
]
y += 14
for label, size, on in parts:
    tick(32, y, on)
    d.text((76, y + 2), label, font=font, fill=fg)
    tw = d.textlength(size, font=font)
    d.text((W - 40 - tw, y + 2), size, font=font, fill=grey)
    y += 42

y += 8
d.line([(24, y), (W - 24, y)], fill=(60, 60, 60), width=1)
y += 18
tick(32, y, False)
d.text((76, y + 2), "Trace for", font=font, fill=fg)
fx = 76 + d.textlength("Trace for ", font=font)
d.rectangle([fx, y - 1, fx + 44, y + 31], outline=(120, 120, 120), width=1)
d.text((fx + 16, y + 2), "2", font=font, fill=fg)
d.text((fx + 54, y + 2), "minutes first, then save", font=font, fill=fg)
y += 38
d.text(
    (76, y),
    "Traces the devices ticked on the Trace tab, or every device when",
    font=small,
    fill=grey,
)
d.text(
    (76, y + 24),
    "none is ticked. Do the steps while it counts down.",
    font=small,
    fill=grey,
)
y += 66

img.paste(save_btn, (24, y))
total = "About 3.9 MB"
d.text((24 + 87 + 18, y + 10), total, font=font, fill=grey)
img.paste(close_btn, (W - 24 - 78, H - 24 - 48))
img.save(sys.argv[2])
