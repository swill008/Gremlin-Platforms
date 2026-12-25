"""View dropdown + checkbox tree in the Setup panel (89 a, 90 a). Parts: the real Setup panel, the
real Fits dropdown (as the View dropdown), the real Device Bindings checkbox, real map chips; drawn:
new texts, ticks, the open list and menu, notes.
Run: uv run --python 3.12 --with pillow python -I view.py <review/layout> <scratch> <review/leaders>
"""
import os
import sys
from PIL import Image, ImageDraw, ImageFont

D, S, LD = sys.argv[1], sys.argv[2], sys.argv[3]
setup = Image.open(f"{S}/setup-panel-and-map.png").convert("RGB")
mp = Image.open(f"{S}/map-central-initial.png").convert("RGB")
RM = Image.open(f"{LD}/real-row-menu.png").convert("RGB")
PBG, HL, MAPBG, TXT = (24, 24, 26), (31, 43, 55), (9, 9, 11), (205, 205, 208)
MBG, MBORDER, MSHADE, MSEP, MTEXT, MHL = (39, 39, 42), (82, 82, 91), (24, 24, 27), (63, 63, 70), (232, 232, 236), (47, 75, 107)
ACCENT = (61, 90, 254)
ARROW = RM.crop((125, 718, 133, 725))
CHECK = RM.crop((14, 276, 35, 297))                 # the program's own check box (unticked)


def font(size, bold=False):
    p = f"/usr/share/fonts/truetype/noto/NotoSans-{'Bold' if bold else 'Regular'}.ttf"
    if not os.path.exists(p):
        p = f"/usr/share/fonts/truetype/dejavu/DejaVuSans{'-Bold' if bold else ''}.ttf"
    return ImageFont.truetype(p, size)


def box(state):
    """'off' | 'on' | 'part': the real box, ticked or dashed in the accent colour."""
    b = CHECK.resize((16, 16), Image.LANCZOS).copy()
    d = ImageDraw.Draw(b)
    if state == "on":
        d.rectangle([2, 2, 13, 13], fill=ACCENT)
        d.line([(4, 8), (7, 11), (12, 4)], fill=(255, 255, 255), width=2)
    elif state == "part":
        d.rectangle([2, 2, 13, 13], fill=ACCENT)
        d.line([(4, 8), (11, 8)], fill=(255, 255, 255), width=2)
    return b


def dropdown(text, w):
    """The real Fits dropdown, resized to w, its text replaced."""
    f = setup.crop((1660, 206, 1986, 238))
    left, right, mid = f.crop((0, 0, 8, f.height)), f.crop((f.width - 40, 0, f.width, f.height)), f.crop((200, 0, 201, f.height))
    out = Image.new("RGB", (w, f.height))
    for x in range(8, w - 40):
        out.paste(mid, (x, 0))
    out.paste(left, (0, 0)); out.paste(right, (w - 40, 0))
    ImageDraw.Draw(out).text((10, 6), text, fill=(225, 225, 228), font=font(14))
    return out


def menu(rows, width=200, hl=None):
    h = 6 + sum(9 if r[0] == "sep" else 24 for r in rows)
    m = Image.new("RGB", (width + 2, h + 2), MSHADE)
    dm = ImageDraw.Draw(m)
    dm.rectangle([0, 0, width - 1, h - 1], fill=MBG, outline=MBORDER)
    y = 4
    for r in rows:
        if r[0] == "sep":
            dm.line([(5, y + 4), (width - 6, y + 4)], fill=MSEP); y += 9; continue
        if hl and r[1] == hl:
            dm.rectangle([2, y, width - 3, y + 23], fill=MHL)
        if r[0] == "tick":
            dm.text((9, y + 2), "✓", fill=MTEXT, font=ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 14))
            dm.text((26, y + 3), r[1], fill=MTEXT, font=font(14))
        elif r[0] == "sub":
            m.paste(ARROW, (11, y + 9)); dm.text((26, y + 3), r[1], fill=MTEXT, font=font(14))
        else:
            dm.text((26 if r[0] == "pad" else 10, y + 3), r[1], fill=MTEXT, font=font(14))
        y += 24
    return m


PANEL_W = 258
HEAD = setup.crop((0, 60, PANEL_W, 92))            # the "Setup" title row
FIND = setup.crop((0, 92, PANEL_W, 132))           # Find a control…
FILT = setup.crop((0, 132, PANEL_W, 166))          # All / Bound / No actions
TREE = setup.crop((0, 166, PANEL_W, 525))          # the tree rows
EDGE = setup.crop((PANEL_W, 60, PANEL_W + 2, 1260))


def view_row(text):
    r = Image.new("RGB", (PANEL_W, 40), PBG)
    d = ImageDraw.Draw(r)
    d.text((12, 11), "View", fill=(170, 170, 175), font=font(13))
    r.paste(dropdown(text, PANEL_W - 60), (48, 4))
    return r


def panel_top(text):
    """Setup title, the new View dropdown, then the real Find and filter rows."""
    p = Image.new("RGB", (PANEL_W, HEAD.height + 40 + FIND.height + FILT.height), PBG)
    y = 0
    for part in (HEAD, view_row(text), FIND, FILT):
        p.paste(part, (0, y)); y += part.height
    return p


def canvas(w=1100, h=680):
    im = Image.new("RGB", (w, h), MAPBG)
    return im, ImageDraw.Draw(im)


# ---------- V1: the View dropdown, open ----------
im, d = canvas()
top = panel_top("Overview")
im.paste(top, (0, 0))
im.paste(TREE, (0, top.height))
im.paste(Image.new("RGB", (PANEL_W, im.height - top.height - TREE.height), PBG), (0, top.height + TREE.height))
lst = menu([("tick", "Overview"), ("sep",), ("pad", "Button 12"), ("pad", "X Axis")], width=PANEL_W - 60)
im.paste(lst, (48, HEAD.height + 40))
d.text((PANEL_W + 30, 100), "The View dropdown at the top of the Setup panel:", fill=(220, 220, 225), font=font(16, True))
d.text((PANEL_W + 30, 128), "Overview, then the control views you opened.", fill=(200, 200, 205), font=font(15))
d.text((PANEL_W + 30, 156), "each view keeps its own zoom, pan and selection; remembered with the profile",
       fill=(200, 200, 205), font=font(15))
V1 = im
im.save(f"{D}/V1-view-dropdown.png")

# ---------- V2: Overview with check boxes ----------
rows = [  # (indent, text, bold, state, kind)
    (0, "VKBSim NXT SEM THQ FSM.GA", True, "off", "dev"),
    (0, "VKBsim Gladiator EVO OT L", True, "off", "dev"),
    (0, "VKBsim Gladiator EVO R", True, "part", "dev"),
    (1, "Axes (6)", False, "on", "grp"),
    (2, "X Axis", False, "on", ""), (2, "Y Axis", False, "on", ""), (2, "Z Axis", False, "on", ""),
    (2, "X Rotation", False, "on", ""), (2, "Y Rotation", False, "on", ""), (2, "Z Rotation", False, "on", ""),
    (1, "Buttons (29)", False, "part", "grp"),
    (2, "Button 11", False, "on", ""), (2, "Button 12", False, "off", ""), (2, "Button 13", False, "on", ""),
    (1, "Hats (1)", False, "off", "grp"),
    (0, "Logical Device", True, "off", "dev"),
    (0, "Modes", True, "on", "dev"),
    (0, "Unbound (3)", True, "off", "dev"),
]
im, d = canvas(1100, 720)
top = panel_top("Overview")
im.paste(top, (0, 0))
im.paste(Image.new("RGB", (PANEL_W, im.height - top.height), PBG), (0, top.height))
chev = setup.crop((14, 222, 26, 234))                         # the tree's own fold arrow (open)
y = top.height + 6
for ind, text, bold, state, kind in rows:
    x = 14 + 14 * ind
    if kind in ("dev", "grp"):
        im.paste(chev, (x, y + 4)); x += 14
    im.paste(box(state), (x, y + 2)); x += 22
    d.text((x, y), text, fill=TXT, font=font(13, bold))
    y += 23
# the map: only the ticked parts
CY = {"X Axis": 44, "Y Axis": 103, "Z Axis": 163, "X Rotation": 222, "Button 11": 916, "Button 13": 1020}


def chip_span(cy, x0, x1):
    cols = [x for x in range(x0, x1) if sum(1 for yy in range(cy - 15, cy + 16) if sum(mp.getpixel((x, yy))) > 60) > 14]
    return min(cols), max(cols) + 1


def chips(name):
    a, b = chip_span(CY[name], 40, 139)
    c = mp.crop((a, CY[name] - 20, b, CY[name] + 21))
    rows_ = [yy for yy in range(CY[name] - 30, CY[name] + 30) if sum(mp.getpixel((470, yy))) > 60]
    cy = (min(rows_) + max(rows_)) // 2
    a2, b2 = chip_span(cy, 400, 570)
    return c, mp.crop((a2, cy - 20, b2, cy + 21))


for i, n in enumerate(["X Axis", "Y Axis", "Z Axis", "X Rotation", "Button 11", "Button 13"]):
    c, m = chips(n)
    yy = 90 + 62 * i
    im.paste(c, (PANEL_W + 60, yy - c.height // 2))
    im.paste(m, (PANEL_W + 420, yy - m.height // 2))
    d.line([(PANEL_W + 60 + c.width, yy), (PANEL_W + 420, yy)], fill=(198, 198, 200), width=2)
d.text((PANEL_W + 60, 520), "ticked parts show on the Overview; ticking a device ticks its controls;",
       fill=(200, 200, 205), font=font(15))
d.text((PANEL_W + 60, 544), "Show Everything ticks all", fill=(200, 200, 205), font=font(15))
d.text((PANEL_W + 60, 576), "(Button 12 is unticked, so it isn't on the map)", fill=(150, 150, 155), font=font(14))
V2 = im
im.save(f"{D}/V2-overview-checkboxes.png")

# ---------- V3: Open View on a control ----------
im, d = canvas()
top = panel_top("Overview")
im.paste(top, (0, 0))
tree = TREE.copy()
p = tree.load()
oy = 166
for yy in range(332 - oy, 360 - oy):                            # X Rotation back to plain
    for xx in range(8, 250):
        if sum(abs(a - b) for a, b in zip(p[xx, yy], HL)) < 14 or sum(abs(a - b) for a, b in zip(p[xx, yy], (45, 60, 78))) < 30:
            p[xx, yy] = PBG
for yy in range(263 - oy, 287 - oy):                            # X Axis: right-clicked
    for xx in range(11, 247):
        if sum(abs(a - b) for a, b in zip(p[xx, yy], PBG)) < 14:
            p[xx, yy] = HL
im.paste(tree, (0, top.height))
im.paste(Image.new("RGB", (PANEL_W, im.height - top.height - tree.height), PBG), (0, top.height + tree.height))
mn = menu([("item", "Open View"), ("sep",), ("item", "Show on Map"), ("sub", "Layout"), ("item", "Reset Layout")],
          width=190, hl="Open View")
mx, my = 140, top.height + (275 - oy) + 12
im.paste(mn, (mx, my))
d.text((mx, my + mn.height + 14), "or double-click; it joins the View dropdown", fill=(200, 200, 205), font=font(15))
V3 = im
im.save(f"{D}/V3-open-view.png")

gap = 24
sheet = Image.new("RGB", (max(V1.width + V3.width + gap * 3, V2.width + gap * 2),
                         max(V1.height, V3.height) + V2.height + gap * 3), (40, 40, 40))
sheet.paste(V1, (gap, gap)); sheet.paste(V3, (V1.width + gap * 2, gap))
sheet.paste(V2, (gap, max(V1.height, V3.height) + gap * 2))
sheet.save(f"{D}/view-sheet.png")
print("saved", sheet.size)
