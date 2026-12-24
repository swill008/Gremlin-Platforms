# Mock-up pictures (approved method: drawn on the real screenshot). No program code.
import sys
from PIL import Image, ImageDraw, ImageFont
src = sys.argv[1]; out = sys.argv[2]
im = Image.open(src).convert("RGB")
W, H = im.size
bg_out = im.getpixel((1000, 700)); bg_in = im.getpixel((1000, 400))
F = lambda s, b=False: ImageFont.truetype("C:/Windows/Fonts/segoeuib.ttf" if b else "C:/Windows/Fonts/segoeui.ttf", s)

def base():
    a = im.copy(); d = ImageDraw.Draw(a)
    # 1. remove the band: repaint the band's area (its outline and title) in the canvas colour, keep the boxes
    cx0, cy0, cx1, cy1 = 358, 62, 2162, 975
    band = a.crop((cx0, cy0, cx1, cy1))
    px = band.load()
    for y in range(band.size[1]):
        for x in range(band.size[0]):
            p = px[x, y]
            if abs(p[0]-bg_in[0]) < 6 and abs(p[1]-bg_in[1]) < 6 and abs(p[2]-bg_in[2]) < 6:
                px[x, y] = bg_out
    a.paste(band, (cx0, cy0))
    d = ImageDraw.Draw(a)
    d.rectangle((358, 62, 2160, 66), fill=bg_out); d.rectangle((358, 533, 2162, 540), fill=bg_out)
    d.rectangle((356, 62, 361, 540), fill=bg_out); d.rectangle((2157, 62, 2163, 540), fill=bg_out)
    d.rectangle((364, 66, 470, 92), fill=bg_out)  # the "Mode Default" band title
    return a

def grid(a):
    g = Image.new("RGBA", a.size, (0, 0, 0, 0)); gd = ImageDraw.Draw(g)
    for x in range(362, 2160, 25):
        gd.line((x, 64, x, 974), fill=(255, 255, 255, 22 if (x-362) % 125 else 40))
    for y in range(64, 974, 25):
        gd.line((362, y, 2158, y), fill=(255, 255, 255, 22 if (y-64) % 125 else 40))
    keep = a.crop((362, 64, 2160, 974))
    a2 = Image.alpha_composite(a.convert("RGBA"), g).convert("RGB")
    # boxes stay on top of the grid: re-paste pixels that are not canvas colour
    k = keep.load(); t = a2.load()
    for y in range(keep.size[1]):
        for x in range(keep.size[0]):
            p = k[x, y]
            if not (abs(p[0]-bg_out[0]) < 6 and abs(p[1]-bg_out[1]) < 6 and abs(p[2]-bg_out[2]) < 6):
                t[x+362, y+64] = p
    return a2

def tag(a):
    d = ImageDraw.Draw(a)
    x, y = 408, 86; txt = "Default"
    w = d.textlength(txt, font=F(17, True)) + 18
    d.rounded_rectangle((x, y, x+w, y+24), radius=12, fill=(46, 64, 102), outline=(110, 140, 200))
    d.text((x+9, y+1), txt, font=F(17, True), fill=(225, 235, 255))
    return a

def caption(a, lines):
    d = ImageDraw.Draw(a)
    y = 600
    d.rounded_rectangle((560, y-14, 1560, y + 34*len(lines) + 4), radius=10, fill=(32, 32, 40), outline=(255, 200, 80))
    for i, l in enumerate(lines):
        d.text((580, y + 34*i - 6), l, font=F(22), fill=(255, 220, 140))
    return a

A = tag(grid(base()))
A = caption(A, ["PICTURE 1 (mock-up): no mode band; the Mapping Editor's grid (View > Grid > Show Grid);",
                "the mode tag \"Default\" on the control box (shown only when the profile has 2+ modes).",
                "The boxes keep their places; a new binding goes on the next free row, left edge, on the grid."])
A.save(out + "-1-no-bands-grid-tag.png")

B = tag(grid(base()))
d = ImageDraw.Draw(B)
fx0, fy0, fx1, fy1 = 372, 100, 1612, 470
d.rounded_rectangle((fx0, fy0, fx1, fy1), radius=14, outline=(120, 200, 160), width=3)
lw = d.textlength("Throttle", font=F(19, True)) + 22
d.rounded_rectangle((fx0+14, fy0-16, fx0+14+lw, fy0+14), radius=8, fill=(30, 70, 55), outline=(120, 200, 160), width=2)
d.text((fx0+25, fy0-15), "Throttle", font=F(19, True), fill=(210, 245, 225))
for hx, hy in ((fx0, fy0), (fx1, fy0), (fx0, fy1), (fx1, fy1), ((fx0+fx1)//2, fy1), (fx1, (fy0+fy1)//2)):
    d.rectangle((hx-6, hy-6, hx+6, hy+6), fill=(120, 200, 160))
B = caption(B, ["PICTURE 2 (mock-up): a labelled frame \"Throttle\" you draw (Insert > Frame), shown selected",
                "with its resize handles. Dragging it carries the boxes fully inside it; Ctrl+drag moves",
                "the frame alone. Double-click the label to rename it. Nothing is forced into a frame."])
B.save(out + "-2-labelled-frame.png")
print("ok")
