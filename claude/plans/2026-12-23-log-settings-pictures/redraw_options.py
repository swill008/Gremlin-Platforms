"""Options pictures for the Logs page change. Run: python -I redraw_options.py"""
import sys
sys.path.insert(0, r"E:\RustBuild\wt\act-stage2\claude\audits\2026-12-23-growing-pictures")
from PIL import Image, ImageDraw, ImageFont
from highlight import highlight

CAP = r"E:\RustBuild\mem\impact\pics\CAPTURE"
OUT = r"E:\RustBuild\mem\impact\pics2\REDRAW-OPTIONS"
F = "C:/Windows/Fonts/"
f14 = ImageFont.truetype(F + "segoeui.ttf", 14)
f12 = ImageFont.truetype(F + "segoeui.ttf", 12)
f16 = ImageFont.truetype(F + "segoeui.ttf", 16)
f20 = ImageFont.truetype(F + "segoeui.ttf", 20)
fmark = ImageFont.truetype(F + "seguisb.ttf", 15)
fnote = ImageFont.truetype(F + "seguisb.ttf", 16)
fband = ImageFont.truetype(F + "seguisb.ttf", 28)
CARD = (24, 24, 27); BORDER = (63, 63, 70); ORANGE = (251, 191, 36); GREEN = (98, 200, 120)
BLACK = (0, 0, 0)

gen = Image.open(CAP + r"\options-general.png").convert("RGB")
fol = Image.open(CAP + r"\options-folders.png").convert("RGB")

def brightest(im, box):
    return max(im.crop(box).getdata(), key=sum)

TITLE = brightest(gen, (234, 1008, 380, 1022))
MUTED = brightest(gen, (234, 1028, 600, 1040))
NAVTXT = brightest(gen, (24, 55, 80, 70))
PAGETITLE = brightest(gen, (220, 20, 290, 40))
SELTILE = fol.crop((10, 272, 190, 310))

def marker(d, n, x, y):
    r = 11
    d.ellipse((x - r, y - r, x + r, y + r), fill=ORANGE)
    t = str(n)
    d.text((x - d.textlength(t, font=fmark) / 2, y - 10), t, font=fmark, fill=BLACK)

def pill(im, text, x, y):
    d = ImageDraw.Draw(im)
    tw = d.textlength(text, font=fnote)
    d.rounded_rectangle((x, y, x + tw + 20, y + 30), radius=8, fill=ORANGE)
    d.text((x + 10, y + 4), text, font=fnote, fill=BLACK)

def nav_add_logs(img, selected_logs):
    """Insert 'Logs' after 'Folders' in the left list; lower group moves down 38 px."""
    bg = img.getpixel((100, 600))
    strip = img.crop((0, 600, 200, 601))
    group = img.crop((0, 310, 200, 490))
    for y in range(310, 348):
        img.paste(strip, (0, y))
    img.paste(group, (0, 348))
    d = ImageDraw.Draw(img)
    if selected_logs:
        # Folders becomes unselected
        for y in range(272, 310):
            img.paste(strip, (0, y))
        d.text((26, 291), "Folders", font=f14, fill=NAVTXT, anchor="lm")
        tile = SELTILE.copy()
        td = ImageDraw.Draw(tile)
        td.rectangle((12, 8, 120, 30), fill=tile.getpixel((100, 4)))
        img.paste(tile, (10, 310))
        d.text((26, 329), "Logs", font=f14, fill=NAVTXT, anchor="lm")
    else:
        d.text((26, 329), "Logs", font=f14, fill=NAVTXT, anchor="lm")

def side(before, after, out, lab_after="AFTER (proposed)"):
    pad = 24
    H = max(before.height, after.height) if before else after.height
    band = 52
    W = (before.width if before else 0) + after.width + pad * (3 if before else 2)
    im = Image.new("RGB", (W, band + H + pad), (30, 30, 30))
    d = ImageDraw.Draw(im)
    x = pad
    if before:
        d.text((x, 8), "BEFORE (today)", font=fband, fill=ORANGE)
        im.paste(before, (x, band)); x += before.width + pad
    d.text((x, 8), lab_after, font=fband, fill=GREEN)
    im.paste(after, (x, band))
    im.save(out)

# ---------------- before ----------------
highlight(CAP + r"\options-general.png", OUT + r"\general-before-raw.png", [(220, 786, 860, 176, "")], label_size=20)
b = Image.open(OUT + r"\general-before-raw.png").convert("RGB")
pill(b, "2  Diagnostics group (outlined) \u2192 Options \u203a Logs", 220, 1118)
b.save(OUT + r"\general-before-m.png")
highlight(CAP + r"\options-folders.png", OUT + r"\folders-before-raw.png", [(220, 623, 860, 97, "")], label_size=20)
fb = Image.open(OUT + r"\folders-before-raw.png").convert("RGB")
pill(fb, "1  Logs folder row (outlined) \u2192 Options \u203a Logs", 220, 956)
fb.save(OUT + r"\folders-before-m.png")

# ---------------- after: General ----------------
SH = 188
H = gen.height - SH
img = Image.new("RGB", (gen.width, H), BLACK)
img.paste(gen.crop((0, 0, 1100, 787)), (0, 0))
strip = gen.crop((0, 700, 220, 701))
for y in range(787, H):
    img.paste(strip, (0, y))
img.paste(gen.crop((200, 975, 1100, 1160)), (200, 787))
img.paste(gen.crop((0, 1100, 200, 1160)), (0, H - 60))
nav_add_logs(img, False)
d = ImageDraw.Draw(img)
marker(d, 2, 172, 329)
img.save(OUT + r"\general-after-m.png")
side(b, img, OUT + r"\options-general-before-after.png")

# ---------------- after: Folders ----------------
out = fol.copy()
out.paste(fol.crop((200, 735, 1100, 960)), (200, 622))
d = ImageDraw.Draw(out)
freed = 960 - 113
d.rectangle((200, freed, 1099, 960), fill=BLACK)
nav_add_logs(out, False)
d = ImageDraw.Draw(out)
marker(d, 1, 172, 329)
pill(out, "1  Logs folder row is gone: now in Options \u203a Logs", 220, freed + 14)
out.save(OUT + r"\folders-after-m.png")
side(fb, out, OUT + r"\options-folders-before-after.png")

# ---------------- new Logs page ----------------
W = 1130
pg = Image.new("RGB", (W, fol.height), BLACK)
pg.paste(fol, (0, 0))
d = ImageDraw.Draw(pg)
d.rectangle((200, 0, W, fol.height - 1), fill=BLACK)
pg.paste(fol.crop((0, 0, 200, fol.height)), (0, 0))
# header: title + tag + search from the Folders screen
pg.paste(fol.crop((760, 8, 1100, 48)), (760, 8))
d.text((220, 30), "Logs", font=ImageFont.truetype(F + "segoeui.ttf", 21), fill=PAGETITLE, anchor="lm")
# card A: Logs folder (real pixels)
y = 58
pg.paste(fol.crop((220, 623, 1080, 720)), (220, y)); mA = y + 48; y += 97 + 16
# card B: Diagnostic logs + Log When Not Responding (real pixels, one note changed)
cb = gen.crop((220, 806, 1080, 961))
cd = ImageDraw.Draw(cb)
cd.rectangle((12, 31, 500, 48), fill=CARD)
cd.text((14, 31), "Writes diagnostic logs to the logs folder above.", font=f12, fill=MUTED)
pg.paste(cb, (220, y)); mB = [y + 48, y + 128]; y += 155 + 16
# card C: four spinner rows
hist = gen.crop((222, 995, 1078, 1051))
rows = [("Each log is up to (MB)", "A log that reaches this size is rotated: the full log becomes the newest older copy.", "1"),
        ("Older copies to keep of each log", "Copies are named .1 (newest) to .N. The oldest copy is lost when a new one is made.", "1"),
        ("Trace file (trace.log) up to (MB)", "The trace log has its own size, because it fills much faster.", "5"),
        ("Crash dumps to keep", "The newest crash dumps are kept. When there are more, the oldest is deleted.", "5")]
top = y
y += 1
for i, (title, note, val) in enumerate(rows):
    tile = hist.copy(); td = ImageDraw.Draw(tile)
    td.rectangle((0, 0, 700, 55), fill=CARD)
    td.rectangle((1000 - 222, 1012 - 995, 1038 - 222, 1034 - 995), fill=BLACK)
    tw = td.textlength(val, font=f16)
    td.text((1018 - 222 - tw / 2, 1013 - 995), val, font=f16, fill=TITLE)
    td.text((12, 1007 - 995), title, font=f14, fill=TITLE)
    td.text((12, 1027 - 995), note, font=f12, fill=MUTED)
    pg.paste(tile, (222, y)); y += tile.height
    if i < 3:
        d.line((221, y, 1078, y), fill=BORDER); y += 1
d.rounded_rectangle((220, top, 1079, y), radius=5, outline=BORDER)
d.text((220, y + 8), "When a log is full, the oldest copy is deleted.", font=f12, fill=MUTED)
nav_add_logs(pg, True)
d = ImageDraw.Draw(pg)
mx = 1105
marker(d, 1, mx, mA)
for m in mB: marker(d, 2, mx, m)
pg.save(OUT + r"\logs-page-after-m.png")
side(None, pg, OUT + r"\options-logs-after.png")
print("done")
