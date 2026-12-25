"""G4: what stays not resizable. Boxes are the real ones from LG1-gates-apart.png; the frame,
handles, the inherited chip and captions are drawn (no screenshot of them was available).
Run: uv run --python 3.12 --with pillow python -I g4.py <review/gates>
"""
import os
import sys
from PIL import Image, ImageDraw, ImageFont

D = sys.argv[1]
apart = Image.open(f"{D}/LG1-gates-apart.png").convert("RGB")
BG, LINE, SEL = (9, 9, 11), (198, 198, 200), (80, 220, 130)


def font(size, bold=False):
    p = f"/usr/share/fonts/truetype/noto/NotoSans-{'Bold' if bold else 'Regular'}.ttf"
    if not os.path.exists(p):
        p = f"/usr/share/fonts/truetype/dejavu/DejaVuSans{'-Bold' if bold else ''}.ttf"
    return ImageFont.truetype(p, size)


def k(im, s):
    return im.resize((int(im.width * s), int(im.height * s)), Image.LANCZOS)


XAXIS = k(apart.crop((53, 555, 322, 677)), 0.8)
MODE = k(apart.crop((449, 344, 717, 440)), 0.8)
VJOY = k(apart.crop((1518, 555, 1786, 651)), 0.8)


def handles(d, x0, y0, x1, y1, colour=SEL):
    for hx in (x0, (x0 + x1) // 2, x1):
        for hy in (y0, (y0 + y1) // 2, y1):
            if (hx, hy) != ((x0 + x1) // 2, (y0 + y1) // 2):
                d.rectangle([hx - 6, hy - 6, hx + 6, hy + 6], fill=(240, 240, 240), outline=colour, width=2)


W, H = 1700, 560
im = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(im)

# ---- panel 1: frames already resize ----
d.text((24, 16), "Frames already resize (16 S342)", fill=(235, 235, 235), font=font(20, True))
fx0, fy0, fx1, fy1 = 40, 90, 820, 440
d.rounded_rectangle([fx0, fy0, fx1, fy1], radius=14, outline=(150, 150, 160), width=2)
d.rounded_rectangle([fx0 - 3, fy0 - 3, fx1 + 3, fy1 + 3], radius=16, outline=SEL, width=2)   # the frame, selected
tab = "Throttle"
tw = int(d.textlength(tab, font=font(15, True))) + 20
d.rounded_rectangle([fx0 + 14, fy0 - 14, fx0 + 14 + tw, fy0 + 12], radius=6, fill=(55, 55, 62), outline=(150, 150, 160))
d.text((fx0 + 24, fy0 - 12), tab, fill=(235, 235, 235), font=font(15, True))
handles(d, fx0 - 3, fy0 - 3, fx1 + 3, fy1 + 3)
d.rounded_rectangle([fx0 + 14, fy0 - 14, fx0 + 14 + tw, fy0 + 12], radius=6, fill=(55, 55, 62), outline=(150, 150, 160))
d.text((fx0 + 24, fy0 - 12), tab, fill=(235, 235, 235), font=font(15, True))   # the tab sits on top of the outline
bx = [(70, 150, XAXIS), (330, 160, MODE), (580, 280, VJOY)]
for x, y, b in bx:
    im.paste(b, (x, y))
d.line([(70 + XAXIS.width, 150 + XAXIS.height // 2), (330, 160 + MODE.height // 2)], fill=LINE, width=2)
mx, my = 330 + MODE.width, 160 + MODE.height // 2
d.line([(mx, my), (mx + 30, my), (mx + 30, 280 + VJOY.height // 2), (580, 280 + VJOY.height // 2)], fill=LINE, width=2)
x, y, b = bx[2]                                                                              # one box inside, selected
d.rounded_rectangle([x - 4, y - 4, x + b.width + 4, y + b.height + 4], radius=32, outline=SEL, width=2)
handles(d, x - 4, y - 4, x + b.width + 4, y + b.height + 4, colour=(90, 170, 255))
d.text((40, 470), "Frames keep their own eight handles; the new box resize does not change frames.",
       fill=(200, 200, 205), font=font(16))
d.text((40, 495), "green squares: the frame's handles (today)   ·   blue-edged squares: the new box handles",
       fill=(150, 150, 155), font=font(14))

# ---- panel 2: the inherited chip keeps its automatic size ----
ox = 880
d.line([(ox - 20, 20), (ox - 20, H - 20)], fill=(50, 50, 56), width=2)
d.text((ox, 16), "The inherited chip (16 S74) keeps its automatic size", fill=(235, 235, 235), font=font(20, True))
d.text((ox, 52), "Mode: Combat (inherits from Default)", fill=(170, 170, 175), font=font(15))
im.paste(XAXIS, (ox, 90))
im.paste(VJOY, (ox + 430, 100))
d.line([(ox + XAXIS.width, 90 + XAXIS.height // 2), (ox + 430, 100 + VJOY.height // 2)], fill=LINE, width=2)
text = "Button 2, Button 3, Button 4, Button 5, X Axis, Y Axis · inherited from Default"
f = font(15)
# automatic size: wraps onto two lines inside its own width
cw = 400
line1 = "Button 2, Button 3, Button 4, Button 5, X Axis,"
line2 = "Y Axis · inherited from Default"
cy = 250
d.rounded_rectangle([ox, cy, ox + cw, cy + 64], radius=14, outline=(130, 130, 140), width=2)
for i in range(ox + 8, ox + cw - 8, 14):                                                     # dashed look
    d.line([(i, cy), (i + 6, cy)], fill=BG, width=3)
    d.line([(i, cy + 64), (i + 6, cy + 64)], fill=BG, width=3)
d.text((ox + 14, cy + 9), line1, fill=(215, 215, 220), font=f)
d.text((ox + 14, cy + 33), line2, fill=(215, 215, 220), font=f)
d.text((ox, cy + 74), "drawn at its automatic size: the text wraps; you can still move it", fill=(150, 150, 155), font=font(14))
# faded "if it were resizable" copy, stretched to one line, crossed out lightly
ty = 390
tw2 = int(d.textlength(text, font=f)) + 28
faded = (85, 85, 92)
d.rounded_rectangle([ox, ty, ox + tw2, ty + 40], radius=14, outline=faded, width=2)
d.text((ox + 14, ty + 9), text, fill=faded, font=f)
d.line([(ox - 6, ty + 46), (ox + tw2 + 6, ty - 6)], fill=(150, 70, 70), width=2)
d.text((ox, ty - 24), "if it were resizable (not offered)", fill=(120, 120, 128), font=font(14))
d.text((ox, 470), "Not resizable: the chip grows to fit its text by itself; you can still move it.",
       fill=(200, 200, 205), font=font(16))
im.save(f"{D}/G4-not-resizable.png")
print("saved", im.size)
