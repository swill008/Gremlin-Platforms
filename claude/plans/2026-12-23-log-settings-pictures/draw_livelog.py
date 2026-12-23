import sys
sys.path.insert(0, r"E:\RustBuild\wt\act-stage2\claude\audits\2026-12-23-growing-pictures")
from highlight import highlight
from PIL import Image, ImageDraw, ImageFont
C = r"E:\RustBuild\mem\impact\pics\CAPTURE"
O = r"E:\RustBuild\mem\impact\pics\DRAW-LIVELOG"
ORANGE = (251, 191, 36)
f16 = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 16)
fm = ImageFont.truetype("C:/Windows/Fonts/seguisb.ttf", 14)
LINK = (98, 130, 255)

def link(d, x, y, text):
    d.text((x, y), text, font=f16, fill=LINK)
    w = d.textlength(text, font=f16)
    d.line((x, y + 22, x + w, y + 22), fill=LINK, width=1)

def button(d, x, y, w, h, text):
    d.rectangle((x, y, x + w - 1, y + h - 1), fill=(51, 51, 51))
    tw = d.textlength(text, font=f16)
    d.text((x + (w - tw) / 2, y + 4), text, font=f16, fill=(228, 228, 231))

def marker(d, cx, cy, n):
    d.ellipse((cx - 11, cy - 11, cx + 11, cy + 11), fill=ORANGE)
    t = str(n); tw = d.textlength(t, font=fm)
    d.text((cx - tw / 2, cy - 11), t, font=fm, fill=(0, 0, 0))

def wipe(im, box):
    bg = im.getpixel((800, 985))
    ImageDraw.Draw(im).rectangle(box, fill=bg)

# BEFORE
highlight(C + r"\llr-debug.png", O + r"\livelog-debug-before.png",
          [(12, 956, 511, 32, "3  Diagnostic logs buttons → Options › Log files"),
           (1123, 956, 218, 32, "6  Clear Log + Open Logs Folder → Log Files window")], label_size=18)
highlight(C + r"\llr-config.png", O + r"\livelog-config-before.png",
          [(1432, 956, 79, 32, "5  Clear Log → Log Files window")], label_size=18)

# AFTER debug
im = Image.open(C + r"\llr-debug.png").convert("RGB")
wipe(im, (8, 950, 530, 994)); wipe(im, (1118, 950, 1343, 994))
d = ImageDraw.Draw(im)
link(d, 12, 960, "Log file settings: see Options › Log files")
button(d, 1231, 956, 110, 32, "Log Files…")
marker(d, 440, 972, 3); marker(d, 1231, 956, 6)
im.save(O + r"\livelog-debug-after.png")

# AFTER config
im = Image.open(C + r"\llr-config.png").convert("RGB")
wipe(im, (1428, 950, 1513, 994))
d = ImageDraw.Draw(im)
button(d, 1403, 956, 108, 32, "Log Files…")
link(d, 12, 960, "Log file settings: see Options › Log files")
marker(d, 1403, 956, 5)
im.save(O + r"\livelog-config-after.png")
