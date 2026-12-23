"""Options > General and Options > Folders: before (highlighted) and after (mock-up) pictures for the
log-settings change. Edits the real screenshots in ../CAPTURE. Run: python -I draw_options.py"""
import sys
sys.path.insert(0, r"E:\RustBuild\wt\act-stage2\claude\audits\2026-12-23-growing-pictures")
from PIL import Image, ImageDraw, ImageFont
from highlight import highlight

CAP = r"E:\RustBuild\mem\impact\pics\CAPTURE"
OUT = r"E:\RustBuild\mem\impact\pics\DRAW-OPTIONS"
F = "C:/Windows/Fonts/"
f14 = ImageFont.truetype(F + "segoeui.ttf", 14)
f12 = ImageFont.truetype(F + "segoeui.ttf", 12)
f16 = ImageFont.truetype(F + "segoeui.ttf", 16)
fmark = ImageFont.truetype(F + "seguisb.ttf", 15)
fnote = ImageFont.truetype(F + "seguisb.ttf", 16)
CARD = (24, 24, 27); BORDER = (63, 63, 70); ORANGE = (251, 191, 36)
BLACK = (0, 0, 0)

gen = Image.open(CAP + r"\options-general.png").convert("RGB")
fol = Image.open(CAP + r"\options-folders.png").convert("RGB")


def brightest(im, box):
    px = im.crop(box).getdata()
    return max(px, key=sum)

TITLE = brightest(gen, (234, 1008, 380, 1022))
MUTED = brightest(gen, (234, 1028, 600, 1040))
LABEL = brightest(gen, (220, 786, 290, 800))
print("colours", TITLE, MUTED, LABEL)


def marker(d, n, x, y):
    r = 11
    d.ellipse((x - r, y - r, x + r, y + r), fill=ORANGE)
    t = str(n)
    d.text((x - d.textlength(t, font=fmark) / 2, y - 10), t, font=fmark, fill=BLACK)


# ---------------- before pictures ----------------
def pill(path, text, y):
    im = Image.open(path).convert("RGB")
    d = ImageDraw.Draw(im)
    tw = d.textlength(text, font=fnote)
    d.rounded_rectangle((220, y, 220 + tw + 20, y + 30), radius=8, fill=ORANGE)
    d.text((230, y + 4), text, font=fnote, fill=BLACK)
    im.save(path)


highlight(CAP + r"\options-general.png", OUT + r"\general-before.png",
          [(220, 786, 860, 176, "")], label_size=20)
pill(OUT + r"\general-before.png", "2  Diagnostic logs + Log When Not Responding (outlined) \u2192 Options > General > Log files", 1118)
highlight(CAP + r"\options-folders.png", OUT + r"\folders-before.png",
          [(220, 623, 860, 97, "")], label_size=20)
pill(OUT + r"\folders-before.png", "1  Logs folder row (outlined) \u2192 Options > General > Log files", 956)

# ---------------- after: General ----------------
SHIFT = 342
H2 = gen.height + SHIFT
img = Image.new("RGB", (gen.width, H2), BLACK)
img.paste(gen.crop((0, 0, 1100, 787)), (0, 0))
strip = gen.crop((0, 700, 220, 701))
for y in range(787, H2):
    img.paste(strip, (0, y))
img.paste(gen.crop((0, 1100, 200, 1160)), (0, H2 - 60))
# History group (label and card) moved down
img.paste(gen.crop((200, 975, 1100, 1160)), (200, 975 + SHIFT))
d = ImageDraw.Draw(img)

# section label
d.rectangle((220, 786, 600, 802), fill=BLACK)
d.text((220, 787), "Log files", font=f12, fill=LABEL)

y = 807
# row 1: the Logs folder card's content (real pixels from the Folders screen)
r1 = fol.crop((222, 626, 1078, 718))
img.paste(r1, (222, y)); y += r1.height
d.line((221, y, 1078, y), fill=BORDER); y += 1
# row 2: Diagnostic logs (real pixels), note changed
r2 = gen.crop((222, 807, 1078, 903))
img.paste(r2, (222, y))
ny = y + (846 - 807)
d.rectangle((234, ny - 8, 700, ny + 9), fill=CARD)
d.text((234, ny - 8), "Writes diagnostic logs to the logs folder above.", font=f12, fill=MUTED)
y += r2.height
d.line((221, y, 1078, y), fill=BORDER); y += 1
# row 3: Log When Not Responding (real pixels)
r3 = gen.crop((222, 904, 1078, 959))
img.paste(r3, (222, y)); y += r3.height
d.line((221, y, 1078, y), fill=BORDER); y += 1
yrows = [(807 - 807, None)]
marks = {}
marks[1] = (807 + 46)
marks[2] = [807 + r1.height + 1 + 48, y - 28]

# spinner rows: real History row pixels, text and number replaced
hist = gen.crop((222, 995, 1078, 1051))   # 56 high, spinner box inside
rows = [("Each log is up to (MB)", "A log that reaches this size is rotated: the full log becomes the newest older copy.", "1"),
        ("Older copies to keep of each log", "Copies are named .1 (newest) to .N. The oldest copy is lost when a new one is made.", "1"),
        ("Trace file (trace.log) up to (MB)", "The trace log has its own size, because it fills much faster.", "5"),
        ("Crash dumps to keep", "The newest crash dumps are kept. When there are more, the oldest is deleted.", "5")]
for i, (title, note, val) in enumerate(rows):
    tile = hist.copy()
    td = ImageDraw.Draw(tile)
    td.rectangle((0, 0, 700, 55), fill=CARD)          # text area
    # number inside the box: box inner area between the arrows (x about 990-1040 in the screenshot)
    td.rectangle((1000 - 222 + 0, 1012 - 995, 1038 - 222, 1034 - 995), fill=BLACK)
    tw = td.textlength(val, font=f16)
    td.text((1018 - 222 - tw / 2, 1013 - 995), val, font=f16, fill=TITLE)
    td.text((234 - 222, 1007 - 995), title, font=f14, fill=TITLE)
    td.text((234 - 222, 1027 - 995), note, font=f12, fill=MUTED)
    img.paste(tile, (222, y))
    marks[2].append(y + 28)
    y += tile.height
    if i < len(rows) - 1:
        d.line((221, y, 1078, y), fill=BORDER); y += 1
card_bottom = y
d.rounded_rectangle((220, 806, 1079, card_bottom), radius=5, outline=BORDER)
d.text((220, card_bottom + 8), "When a log is full, the oldest copy is deleted.", font=f12, fill=MUTED)
marks[2].append(card_bottom + 16)
print("card bottom", card_bottom, "history label at", 983 + SHIFT)
mx = 1091
marker(d, 1, mx, marks[1])
for my in marks[2]:
    marker(d, 2, mx, my)
img.save(OUT + r"\general-after.png")

# ---------------- after: Folders ----------------
out = fol.copy()
CUT_Y0, CUT_Y1, PITCH = 623, 736, 113
out.paste(fol.crop((200, CUT_Y1 - 1, 1100, 960)), (200, CUT_Y0 - 1))
d = ImageDraw.Draw(out)
freed_top = 960 - PITCH
d.rectangle((200, freed_top, 1099, 960), fill=BLACK)
note = "1  Logs folder row is gone: now in Options > General > Log files"
tw = d.textlength(note, font=fnote)
d.rounded_rectangle((220, freed_top + 14, 220 + tw + 20, freed_top + 14 + 30), radius=8, fill=ORANGE)
d.text((230, freed_top + 18), note, font=fnote, fill=BLACK)
out.save(OUT + r"\folders-after.png")
print("done")
