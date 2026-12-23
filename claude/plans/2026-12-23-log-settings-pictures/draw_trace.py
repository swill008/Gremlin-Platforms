"""DRAW-TRACE: before/after pictures of the Trace tab toolbar, status bar and Options popup."""
import sys
sys.path.insert(0, r"E:\RustBuild\wt\act-stage2\claude\audits\2026-12-23-growing-pictures")
from highlight import highlight
from PIL import Image, ImageDraw, ImageFont

C = r"E:\RustBuild\mem\impact\pics\CAPTURE"
O = r"E:\RustBuild\mem\impact\pics\DRAW-TRACE"
F = "C:/Windows/Fonts/"
ORANGE = (251, 191, 36); BLUE = (98, 130, 255); BTN = (51, 51, 51)
f16 = ImageFont.truetype(F + "segoeui.ttf", 16)
f15 = ImageFont.truetype(F + "segoeui.ttf", 15)
fm = ImageFont.truetype(F + "seguisb.ttf", 14)

def marker(d, n, x, y):
    d.ellipse((x - 11, y - 11, x + 11, y + 11), fill=ORANGE)
    t = str(n); d.text((x - d.textlength(t, font=fm) / 2, y - 10), t, font=fm, fill=(0, 0, 0))

def link(d, x, y, text, font):
    d.text((x, y), text, font=font, fill=BLUE)
    w = d.textlength(text, font=font)
    d.line((x, y + 21, x + w, y + 21), fill=BLUE, width=1)

# ---- BEFORE ----
highlight(C + r"\llr-trace.png", O + r"\trace-before.png",
          [(1381, 68, 120, 32, "7  Show Trace File → Log Files window"),
           (778, 962, 147, 22, "9  “(one older copy kept)” → removed")], label_size=20)
highlight(C + r"\llr-trace-options.png", O + r"\trace-options-before.png",
          [(1254, 263, 322, 88, ""),
           (1254, 366, 322, 62, "8  Trace file sizes + Clear Trace File… → Log Files window")], label_size=20)

_im = Image.open(O + r"\trace-options-before.png"); _d = ImageDraw.Draw(_im)
_f = ImageFont.truetype(F + "seguisb.ttf", 20); _t = "4  Max size + note → Options › Log files"
_w = _d.textlength(_t, font=_f)
_d.rounded_rectangle((1236 - _w - 20, 296, 1236, 296 + 32), radius=8, fill=ORANGE)
_d.text((1236 - _w - 10, 300), _t, font=_f, fill=(0, 0, 0)); _im.save(O + r"\trace-options-before.png")

# ---- AFTER: toolbar + status bar ----
im = Image.open(C + r"\llr-trace.png").convert("RGB")
d = ImageDraw.Draw(im)
bx0, by0, bx1, by1 = 1381, 68, 1501, 100
d.rectangle((bx0, by0, bx1, by1), fill=BTN)
t = "Log Files…"
d.text(((bx0 + bx1) / 2 - d.textlength(t, font=f16) / 2, 72), t, font=f16, fill=(240, 240, 240))
marker(d, 7, bx0 - 2, by0 - 3)
tail = im.crop((940, 962, 1072, 984))
d.rectangle((776, 960, 1075, 986), fill=(24, 24, 27))
im.paste(tail, (800, 962))
marker(d, 9, 790, 957)
d.text((612, 1), "", font=f16)
im.save(O + r"\trace-after.png")

# ---- AFTER: Options popup ----
op = Image.open(C + r"\llr-trace-options.png").convert("RGB")
base = Image.open(C + r"\llr-trace.png").convert("RGB")
NB = 304   # new popup bottom
# restore what the old popup covered below the new bottom
op.paste(base.crop((1236, NB, 1592, 450)), (1236, NB))
d = ImageDraw.Draw(op)
d.rectangle((1240, 260, 1587, NB - 1), fill=(39, 39, 42))   # remove Max size onwards
d.line((1254, 266, 1575, 266), fill=(63, 63, 70))
link(d, 1254, 277, "Log file settings: see Options › Log files", f15)
d.rectangle((1240, NB - 1, 1587, NB - 1), fill=(82, 82, 91))
d.line((1240, 104, 1240, NB - 1), fill=(82, 82, 91)); d.line((1587, 104, 1587, NB - 1), fill=(82, 82, 91))
# the toolbar button too (popup picture is the same toolbar)
bx0, by0, bx1, by1 = 1381, 68, 1501, 100
d.rectangle((bx0, by0, bx1, by1), fill=BTN)
d.text(((bx0 + bx1) / 2 - d.textlength("Log Files…", font=f16) / 2, 72), "Log Files…", font=f16, fill=(240, 240, 240))
# status bar as in the after picture
tail = op.crop((940, 962, 1072, 984))
d.rectangle((776, 960, 1075, 986), fill=(24, 24, 27)); op.paste(tail, (800, 962))
marker(d, 4, 1226, 262); marker(d, 8, 1226, 290)
op.save(O + r"\trace-options-after.png")
print("ok")
