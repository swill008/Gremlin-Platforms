"""Input Tester Logs tab, before/after (T28 items 10 and 11), on the lead's capture lead-logs2.png."""
import sys
sys.path.insert(0, r'E:\RustBuild\wt\act-stage2\claude\audits\2026-12-23-growing-pictures')
from highlight import highlight
from PIL import Image, ImageDraw, ImageFont
SRC = 'lead-logs2.png'
F = 'C:/Windows/Fonts/'
# BEFORE: outline what changes.
highlight(SRC, 'tester-before-m.png', [
    (2444, 470, 204, 63, '10  Open folder stays'),
    (44, 1736, 864, 30, '11  "(one older copy kept)" goes; the link line is added'),
], label_size=40)
# AFTER: edit the status bar; Open folder unchanged.
im = Image.open(SRC).convert('RGB'); d = ImageDraw.Draw(im)
f = ImageFont.truetype(F + 'segoeui.ttf', 27)
d.rectangle((38, 1728, 1700, 1772), fill=(24, 24, 27))
MUTED = (150, 150, 158)
x = 44
for part in ['tester.log 471 KB of 1 MB', ' · 2640 lines', '    Following']:
    d.text((x, 1734), part, font=f, fill=MUTED); x += d.textlength(part, font=f)
link = 'Log file settings: see Gremlin-Platforms Options › Logs'
lx = x + 60
d.text((lx, 1734), link, font=f, fill=(98, 150, 255))
d.line((lx, 1767, lx + d.textlength(link, font=f), 1767), fill=(98, 150, 255), width=2)
fm = ImageFont.truetype(F + 'seguisb.ttf', 30)
def marker(n, cx, cy):
    r = 22; d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=(251, 191, 36))
    tw = d.textlength(n, font=fm); d.text((cx - tw / 2, cy - 21), n, font=fm, fill=(0, 0, 0))
marker('10', 2444 + 102, 470 - 34)
marker('11', lx - 32, 1751)
im.save('tester-after-m.png')
# Side by side, half size.
B = Image.open('tester-before-m.png').convert('RGB'); A = Image.open('tester-after-m.png').convert('RGB')
B = B.resize((B.width // 2, B.height // 2)); A = A.resize((A.width // 2, A.height // 2))
out = Image.new('RGB', (B.width + A.width + 30, max(B.height, A.height) + 50), (30, 30, 30)); dd = ImageDraw.Draw(out)
out.paste(B, (0, 50)); out.paste(A, (B.width + 30, 50))
fl = ImageFont.truetype(F + 'seguisb.ttf', 28)
dd.text((10, 8), 'BEFORE (today)', font=fl, fill=(251, 191, 36)); dd.text((B.width + 40, 8), 'AFTER (proposed)', font=fl, fill=(98, 200, 120))
out.save('8-input-tester-logs.png'); print(out.size)
