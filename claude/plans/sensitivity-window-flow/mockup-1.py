"""Mock-up of the reworked Sensitivity window (drawn, not the program)."""
from PIL import Image, ImageDraw, ImageFont
import sys

W, H = 1600, 1160
BG = (8, 8, 10)
PANEL = (18, 18, 22)
CARD = (24, 24, 30)
LINE = (52, 52, 62)
FG = (230, 230, 235)
SOFT = (150, 150, 160)
FAINT = (95, 95, 105)
BLUE = (66, 104, 255)
BLUE_D = (40, 60, 160)
GOLD = (214, 170, 60)
GRID = (40, 40, 48)

F = "C:/Windows/Fonts/segoeui.ttf"
FB = "C:/Windows/Fonts/segoeuib.ttf"
SYM = "C:/Windows/Fonts/seguisym.ttf"


def font(size, bold=False):
    return ImageFont.truetype(FB if bold else F, size)


img = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(img)

# Title bar
d.rectangle([0, 0, W, 44], fill=(28, 28, 32))
d.text((18, 10), "Gremlin-Platforms R2 2.0.1  -  Sensitivity — VKBsim Gladiator EVO OT L", font=font(19), fill=FG)
for i, ch in enumerate(["—", "☐", "✕"]):
    d.text((W - 150 + i * 50, 8), ch, font=ImageFont.truetype(SYM, 20), fill=SOFT)

# Left column: axis list
LX, LY, LW = 20, 64, 290
d.text((LX + 6, LY), "AXES", font=font(17, True), fill=SOFT)
d.rounded_rectangle([LX, LY + 34, LX + LW, LY + 34 + 6 * 54 + 10], 8, fill=PANEL, outline=LINE)
axes = [("X Axis", True, False, True), ("Y Axis", True, False, False), ("Z Axis", False, False, False),
        ("X Rotation", False, False, False), ("Y Rotation", False, True, False), ("Z Rotation", False, False, False)]
for i, (name, has, edited, sel) in enumerate(axes):
    y = LY + 44 + i * 54
    if sel:
        d.rounded_rectangle([LX + 6, y, LX + LW - 6, y + 46], 6, fill=BLUE_D)
        d.rectangle([LX + 6, y, LX + 11, y + 46], fill=BLUE)
    f = ImageFont.truetype("C:/Windows/Fonts/segoeuii.ttf", 21) if edited else font(21)
    d.text((LX + 24, y + 9), name, font=f, fill=FG)
    if edited:
        d.text((LX + 152, y + 11), "edited", font=ImageFont.truetype("C:/Windows/Fonts/segoeuii.ttf", 17), fill=GOLD)
    if has:
        d.ellipse([LX + LW - 36, y + 17, LX + LW - 24, y + 29], fill=BLUE)
ky = LY + 34 + 6 * 54 + 34
d.ellipse([LX + 8, ky + 8, LX + 18, ky + 18], fill=BLUE)
d.text((LX + 28, ky), "has sensitivity", font=font(17), fill=SOFT)
d.text((LX + 6, ky + 30), "edited", font=ImageFont.truetype("C:/Windows/Fonts/segoeuii.ttf", 17), fill=GOLD)
d.text((LX + 62, ky + 30), "not saved yet", font=font(17), fill=SOFT)

# Divider
d.line([LX + LW + 20, 60, LX + LW + 20, H - 90], fill=LINE, width=1)

# Right side
RX = LX + LW + 46
d.text((RX, 62), "X Axis", font=font(30, True), fill=FG)
d.text((RX + 120, 74), "Center stick · Basic curve · Precision off", font=font(17), fill=SOFT)
d.rounded_rectangle([W - 300, 64, W - 30, 102], 6, fill=CARD, outline=LINE)
d.text((W - 284, 71), "Copy to other axes…", font=font(18), fill=FG); d.text((W - 60, 70), "▾", font=ImageFont.truetype(SYM, 20), fill=FG)
d.line([RX, 116, W - 30, 116], fill=LINE)


def radio(x, y, label, on, enabled=True):
    col = FG if enabled else FAINT
    d.ellipse([x, y + 3, x + 22, y + 25], outline=BLUE if on else col, width=2)
    if on:
        d.ellipse([x + 6, y + 9, x + 16, y + 19], fill=BLUE)
    d.text((x + 32, y), label, font=font(20), fill=col)


def step(n, y, title):
    d.ellipse([RX, y, RX + 30, y + 30], fill=BLUE_D)
    d.text((RX + 10, y + 2), str(n), font=font(18, True), fill=FG)
    d.text((RX + 44, y + 1), title, font=font(21, True), fill=FG)


# Step 1
step(1, 134, "Control style")
radio(RX + 260, 136, "Center (sticks)", True)
radio(RX + 520, 136, "One end (throttles)", False)
d.text((RX + 44, 180), "Gentle at", font=font(19), fill=SOFT)
radio(RX + 260, 178, "None", True)
radio(RX + 400, 178, "Center", False)

# Step 2: curve
step(2, 232, "Curve")
bx = RX + 260
for name, sel in [("Linear", True), ("Gentle", False), ("Very gentle", False), ("Half speed", False)]:
    w = d.textlength(name, font=font(19)) + 28
    d.rounded_rectangle([bx, 232, bx + w, 266], 5, fill=BLUE if sel else CARD, outline=None if sel else LINE)
    d.text((bx + 14, 236), name, font=font(19), fill=FG)
    bx += w + 10

# chart
cx, cy, cs = RX + 44, 286, 470
d.rectangle([cx, cy, cx + cs, cy + cs], fill=(12, 12, 15), outline=LINE)
for k in range(1, 4):
    d.line([cx + k * cs // 4, cy, cx + k * cs // 4, cy + cs], fill=GRID)
    d.line([cx, cy + k * cs // 4, cx + cs, cy + k * cs // 4], fill=GRID)
d.line([cx, cy + cs, cx + cs, cy], fill=BLUE, width=4)
d.ellipse([cx + cs * 0.62 - 7, cy + cs * 0.38 - 7, cx + cs * 0.62 + 7, cy + cs * 0.38 + 7], fill=GOLD)

# live bars
for i, lab in enumerate(["Stick", "Output"]):
    x = cx + cs + 40 + i * 90
    d.rectangle([x, cy, x + 36, cy + cs], outline=LINE, fill=(12, 12, 15))
    d.rectangle([x + 3, cy + cs * 0.38, x + 33, cy + cs * 0.38 + 6], fill=GOLD)
    d.text((x - 6, cy + cs + 8), lab, font=font(17), fill=SOFT)

# value table beside the chart
tx, ty = cx + cs + 240, cy + 20
d.text((tx, ty), "What the stick gives", font=font(18, True), fill=FG)
rows = [("Stick at", ["25 %", "50 %", "75 %", "100 %"], SOFT), ("Output", ["25 %", "50 %", "75 %", "100 %"], FG)]
for r, (lab, vals, col) in enumerate(rows):
    y = ty + 40 + r * 34
    d.text((tx, y), lab, font=font(18), fill=col)
    for j, v in enumerate(vals):
        d.text((tx + 100 + j * 66, y), v, font=font(18), fill=col)
d.line([tx, ty + 120, tx + 380, ty + 120], fill=LINE)
d.text((tx, ty + 136), "Move the stick: the gold dot shows", font=font(16), fill=SOFT)
d.text((tx, ty + 158), "where it is on the curve right now.", font=font(16), fill=SOFT)

# fine-tune under the chart
fy = cy + cs + 50


def slider(y, label, frac, val, unit=""):
    d.text((RX + 44, y), label, font=font(19), fill=FG)
    x0, x1 = RX + 230, W - 230
    d.line([x0, y + 14, x1, y + 14], fill=LINE, width=4)
    xm = x0 + (x1 - x0) * frac
    d.line([x0, y + 14, xm, y + 14], fill=BLUE, width=4)
    d.rounded_rectangle([xm - 7, y + 2, xm + 7, y + 26], 4, fill=BLUE)
    d.rounded_rectangle([W - 200, y - 4, W - 80, y + 32], 5, outline=LINE, fill=CARD)
    d.text((W - 190, y), "‹", font=font(20), fill=SOFT)
    d.text((W - 150, y), val, font=font(19), fill=FG)
    d.text((W - 100, y), "›", font=font(20), fill=SOFT)
    if unit:
        d.text((W - 66, y), unit, font=font(19), fill=SOFT)


slider(fy, "Curvature", 0.5, "0")
slider(fy + 52, "Output range", 1.0, "100", "%")

# folded advanced
ay = fy + 112
d.text((RX + 44, ay), "▸", font=ImageFont.truetype(SYM, 20), fill=FG); d.text((RX + 70, ay), "Advanced curve", font=font(19, True), fill=FG)
d.text((RX + 250, ay + 2), "Response Curve, points and deadzone", font=font(17), fill=SOFT)

# Step 3 precision (folded)
py = ay + 58
step(3, py, "Precision mode")
d.text((RX + 260, py + 2), "▸", font=ImageFont.truetype(SYM, 20), fill=SOFT); d.text((RX + 284, py + 2), "Off", font=font(19), fill=SOFT)
d.text((RX + 340, py + 4), "a button switches to a slower curve while you hold it", font=font(16), fill=FAINT)

# Bottom bar
by = H - 74
d.line([0, by - 16, W, by - 16], fill=LINE)
d.rounded_rectangle([RX, by, RX + 210, by + 44], 6, fill=CARD, outline=LINE)
d.text((RX + 16, by + 9), "Remove from X Axis", font=font(18), fill=SOFT)
d.rounded_rectangle([W - 300, by, W - 170, by + 44], 6, fill=CARD, outline=LINE)
d.text((W - 268, by + 8), "Cancel", font=font(19), fill=FG)
d.rounded_rectangle([W - 156, by, W - 30, by + 44], 6, fill=BLUE)
d.text((W - 118, by + 8), "Save", font=font(19, True), fill=FG)
d.text((LX + 6, by + 10), "Save writes every edited axis.", font=font(16), fill=SOFT)

if len(sys.argv) > 2 and sys.argv[2] == "open":
    px0, py0, px1 = W - 420, 108, W - 30
    items = [("Y Axis", False, "● its own settings are replaced"), ("Z Axis", True, ""), ("X Rotation", True, ""), ("Y Rotation", False, "edited"), ("Z Rotation", False, "")]
    ph = 52 + len(items) * 40 + 84
    d.rounded_rectangle([px0, py0, px1, py0 + ph], 8, fill=(30, 30, 38), outline=BLUE)
    d.text((px0 + 16, py0 + 12), "Copy X Axis's settings to:", font=font(17, True), fill=FG)
    for i, (n, on, note) in enumerate(items):
        y = py0 + 50 + i * 40
        d.rounded_rectangle([px0 + 16, y + 4, px0 + 38, y + 26], 3, outline=FG, width=2, fill=BLUE if on else None)
        if on:
            d.text((px0 + 19, y), "✓", font=ImageFont.truetype(SYM, 18), fill=FG)
        d.text((px0 + 50, y + 2), n, font=font(18), fill=FG)
        if note:
            d.text((px0 + 170, y + 5), note, font=font(14), fill=GOLD if note == "edited" else SOFT)
    yb = py0 + 50 + len(items) * 40 + 14
    d.text((px0 + 16, yb - 2), "Copied axes become edited until Save.", font=font(14), fill=SOFT)
    d.rounded_rectangle([px1 - 110, yb + 22, px1 - 16, yb + 56], 5, fill=BLUE)
    d.text((px1 - 90, yb + 26), "Copy", font=font(18, True), fill=FG)
out = sys.argv[1]
img.save(out)
print(out)
