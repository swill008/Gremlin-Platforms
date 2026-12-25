"""Layout mock-ups L1-L4 (Wrap into Columns, Bands by Kind, Sort Rows By, Fold Plain Mappings).
Real: the control and Map chips (caps, fill, border, dots) cut from layout/map-central-initial.png and
stretched to each text (text redrawn in the chip font), the Arrange bar item, menu style, submenu arrow.
Drawn: row lines, band frames, the folded lines, tooltip, marks, text.
Run: uv run --python 3.12 --with pillow python -I layouts.py
"""
import os
from PIL import Image, ImageDraw, ImageFont

R = "/srv/ai/z/projects/program-plugins/review"
OUT = f"{R}/layouts"
mp = Image.open(f"{R}/layout/map-central-initial.png").convert("RGB")
setup = Image.open("/var/tmp/aibox-scratch/master/dryrun/setup.png").convert("RGB")
RM = Image.open(f"{R}/leaders/real-row-menu.png").convert("RGB")
BG, LINE = (9, 9, 11), (198, 198, 200)
MBG, MBORDER, MSHADE, MSEP, MTEXT, MHL = (39, 39, 42), (82, 82, 91), (24, 24, 27), (63, 63, 70), (232, 232, 236), (47, 75, 107)
ACCENT = (61, 90, 254)
ARROW = RM.crop((125, 718, 133, 725))


def font(size, bold=False):
    return ImageFont.truetype(f"/usr/share/fonts/truetype/noto/NotoSans-{'Bold' if bold else 'Regular'}.ttf", size)


def sym(size):
    return ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", size)


# ---------------- real chips, stretched ----------------
CTRL_SRC = mp.crop((46, 431, 131, 466))          # Button 2 control chip (35 px high)
MAP_SRC = mp.crop((408, 431, 544, 459))          # Map chip (28 px high) with its input dot at the left
CF = font(13, True)


def _chip(src, text, kind):
    tw = int(CF.getlength(text))
    h = src.height
    if kind == "ctrl":
        lc, rc = src.crop((0, 0, 12, h)), src.crop((src.width - 12, 0, src.width, h))
        padl = 13
    else:
        lc = src.crop((0, 0, 16, h))
        rc = src.crop((4, 0, 16, h)).transpose(Image.FLIP_LEFT_RIGHT)
        padl = 17
    w = padl + tw + rc.width
    out = Image.new("RGB", (w, h), BG)
    col = src.crop((40, 0, 41, h))
    fill = src.getpixel((40, 5))
    mid = Image.new("RGB", (1, h))
    for y in range(h):
        mid.putpixel((0, y), col.getpixel((0, y)) if (y < 5 or y >= h - 5) else fill)
    for x in range(lc.width, w - rc.width):
        out.paste(mid, (x, 0))
    out.paste(lc, (0, 0)); out.paste(rc, (w - rc.width, 0))
    ImageDraw.Draw(out).text((padl, h // 2), text, fill=(240, 240, 244), font=CF, anchor="lm")
    return out


def ctrl(text):
    return _chip(CTRL_SRC, text, "ctrl")


def mapchip(text):
    return _chip(MAP_SRC, text, "map")


def midchip(text):
    c = mapchip(text)
    ImageDraw.Draw(c).ellipse([c.width - 8, c.height // 2 - 2, c.width - 4, c.height // 2 + 2], fill=(150, 150, 154))
    return c


# ---------------- menus ----------------
def menu(rows, hl=None, minw=0):
    f = font(14)
    width = max(minw, 40 + max(int(f.getlength(r[1])) for r in rows if r[0] != "sep"))
    h = 6 + sum(9 if r[0] == "sep" else 24 for r in rows)
    m = Image.new("RGB", (width + 2, h + 2), MSHADE)
    dm = ImageDraw.Draw(m)
    dm.rectangle([0, 0, width - 1, h - 1], fill=MBG, outline=MBORDER)
    y, tops = 4, {}
    for r in rows:
        if r[0] == "sep":
            dm.line([(5, y + 4), (width - 6, y + 4)], fill=MSEP); y += 9; continue
        tops[r[1]] = y
        if hl and r[1] == hl:
            dm.rectangle([2, y, width - 3, y + 23], fill=MHL)
        if r[0] == "tick":
            if r[2]:
                dm.text((9, y + 2), "✓", fill=MTEXT, font=sym(14))
            dm.text((26, y + 3), r[1], fill=MTEXT, font=f)
        elif r[0] == "sub":
            m.paste(ARROW, (11, y + 9)); dm.text((26, y + 3), r[1], fill=MTEXT, font=f)
        else:
            dm.text((26, y + 3), r[1], fill=MTEXT, font=f)
        y += 24
    m.tops = tops
    return m


def inset_frame(w, h, title):
    im = Image.new("RGB", (w, h), BG)
    d = ImageDraw.Draw(im)
    d.rectangle([0, 0, w - 1, h - 1], outline=MBORDER, width=2)
    d.text((14, 10), title, fill=(230, 230, 230), font=font(15, True))
    return im


def barword(im, x, y, word):
    """The real menu bar item (cut from the editor), on the open/hover fill."""
    crops = {"Arrange": (213, 30, 290, 58), "Options": (290, 30, 370, 58)}
    c = setup.crop(crops[word])
    c = Image.blend(c, Image.new("RGB", c.size, MHL), 1.0) if False else c
    bg = Image.new("RGB", c.size, MHL)
    px = c.load()
    cp = bg.load()
    for yy in range(c.height):
        for xx in range(c.width):
            p = px[xx, yy]
            if sum(p) > 200:
                cp[xx, yy] = p
    im.paste(bg, (x, y))


# ---------------- frames and rows ----------------
def band(d, x0, y0, x1, y1, label, fill=(16, 16, 19), outline=(70, 70, 78)):
    d.rounded_rectangle([x0, y0, x1, y1], radius=10, outline=outline, width=2, fill=fill)
    d.text((x0 + 12, y0 + 7), label, fill=(190, 190, 200), font=font(15, True))


def hline(d, x0, x1, y):
    d.line([(x0, y), (x1, y)], fill=LINE, width=2)


MAPN = {"X Axis": "X", "Y Axis": "Y", "Z Axis": "Z", "X Rotation": "XR", "Y Rotation": "YR", "Z Rotation": "ZR", "Hat 1": "H1"}
for i in range(1, 30):
    MAPN[f"Button {i}"] = f"B{i}"
NAMES = ["X Axis", "Y Axis", "Z Axis", "X Rotation", "Y Rotation", "Z Rotation"] + [f"Button {i}" for i in range(1, 30)] + ["Hat 1"]
CW, MCW = 112, 122


def kind_of(n):
    return "curve" if n == "X Rotation" else "tempo" if n == "Button 1" else "plain"


def row_h(n):
    return 88 if kind_of(n) == "tempo" else 44


def row_w(n):
    k = kind_of(n)
    return CW + MCW + (140 + 150 if k == "curve" else 85 + 150 if k == "tempo" else 150)


def draw_row(im, d, x, y, n, unfolded=True):
    """x,y = top-left of the row slot; returns nothing."""
    k = kind_of(n)
    cy = y + row_h(n) // 2
    c = ctrl(n)
    im.paste(c, (x, cy - c.height // 2))
    m = midchip("Mode · Claim")
    mx = x + CW
    hline(d, x + c.width, mx, cy)
    im.paste(m, (mx, cy - m.height // 2))
    nx = mx + MCW
    if k == "plain":
        hline(d, mx + m.width, nx, cy)
        mc = mapchip(f"Map · vJoy 2 {MAPN[n]}")
        im.paste(mc, (nx, cy - mc.height // 2))
    elif k == "curve":
        hline(d, mx + m.width, nx, cy)
        cv = midchip("Curve · Normal")
        im.paste(cv, (nx, cy - cv.height // 2))
        n2 = nx + 140
        hline(d, nx + cv.width, n2, cy)
        mc = mapchip("Map · vJoy 2 XR")
        im.paste(mc, (n2, cy - mc.height // 2))
    else:
        hline(d, mx + m.width, nx, cy)
        tp = midchip("Tempo")
        im.paste(tp, (nx, cy - tp.height // 2))
        bx = nx + 85
        y1, y2 = cy - 22, cy + 22
        d.line([(nx + tp.width, cy), (bx - 14, cy)], fill=LINE, width=2)
        d.line([(bx - 14, y1), (bx - 14, y2)], fill=LINE, width=2)
        for yy, t, lab in ((y1, "Mode · Default", "short"), (y2, "Map · vJoy 2 B2", "long")):
            hline(d, bx - 14, bx, yy)
            ch = midchip(t) if t.startswith("Mode") else mapchip(t)
            im.paste(ch, (bx, yy - ch.height // 2))
            d.text((bx - 12, yy - 14), lab, fill=(140, 140, 146), font=font(10))


def col_split(names, ncols):
    total = sum(row_h(n) for n in names)
    cols, cur, acc = [], [], 0
    for n in names:
        if len(cols) < ncols - 1 and acc + row_h(n) / 2 > total / ncols * (len(cols) + 1):
            cols.append(cur); cur = []
        cur.append(n); acc += row_h(n)
    cols.append(cur)
    return cols


def draw_cols(im, d, x, y, cols, gap=34):
    """Draw columns of rows from (x, y); returns (right edge, bottom)."""
    bottom = y
    for col in cols:
        w = max(row_w(n) for n in col)
        yy = y
        for n in col:
            draw_row(im, d, x, yy, n)
            yy += row_h(n)
        bottom = max(bottom, yy)
        x += w + gap
    return x - gap, bottom


def save(im, name):
    im.save(f"{OUT}/{name}")
    print(name, im.size)
    return im


NOTE = (200, 200, 205)

# ======================= L1 =======================
def l1():
    cols = col_split(NAMES, 3)
    print("L1 columns:", [len(c) for c in cols])
    ws = [max(row_w(n) for n in c) for c in cols]
    bw = sum(ws) + 34 * 2 + 40
    bh = max(sum(row_h(n) for n in c) for c in cols) + 62
    W = 30 + bw + 30 + 470
    im = Image.new("RGB", (W, bh + 60), BG)
    d = ImageDraw.Draw(im)
    band(d, 30, 24, 30 + bw, 24 + bh, "VKBsim Gladiator EVO R")
    draw_cols(im, d, 30 + 20, 24 + 40, cols)
    # inset: Arrange > Layout > Wrap into Columns
    ix, iy = 30 + bw + 30, 24
    ins = inset_frame(440, 400, "Arrange  ›  Layout")
    barword(ins, 14, 40, "Arrange")
    am = menu([("pad", "Tidy Everything"), ("pad", "Tidy Selection"), ("sep",), ("pad", "Reset Layout"), ("sub", "Layout")], hl="Layout", minw=150)
    ins.paste(am, (14, 70))
    lm = menu([("pad", "Left to Right"), ("pad", "Top to Bottom"), ("pad", "Bands by Mode"), ("pad", "Bands by Device"),
               ("pad", "Bands by Kind"), ("sep",), ("tick", "Wrap into Columns", True), ("sub", "Sort Rows By")], hl="Wrap into Columns", minw=190)
    ins.paste(lm, (14 + am.width - 2, 70 + am.tops["Layout"] - 4))
    im.paste(ins, (ix, iy))
    return save(im, "L1-wrap-columns.png")


# ======================= L2 =======================
def l2():
    axes, buttons, hats = NAMES[:6], NAMES[6:35], NAMES[35:]
    bcols = col_split(buttons, 2)
    print("L2 button columns:", [len(c) for c in bcols])
    aw = max(row_w(n) for n in axes)
    bws = [max(row_w(n) for n in c) for c in bcols]
    bandw_b = sum(bws) + 34 + 40
    bh_b = max(sum(row_h(n) for n in c) for c in bcols) + 62
    ah = sum(row_h(n) for n in axes) + 62
    hh = 44 + 62
    left_w = aw + 40
    inner_w = left_w + 24 + bandw_b
    inner_h = max(bh_b, ah + 18 + hh)
    W, H = 30 + inner_w + 40 + 30, 24 + inner_h + 60 + 40
    im = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(im)
    band(d, 30, 24, W - 30, H - 24, "VKBsim Gladiator EVO R")
    x0, y0 = 50, 24 + 36
    band(d, x0, y0, x0 + left_w, y0 + ah, "Axes (6)", fill=(20, 20, 25), outline=(86, 86, 96))
    for i, n in enumerate(axes):
        draw_row(im, d, x0 + 20, y0 + 40 + sum(row_h(m) for m in axes[:i]), n)
    yh = y0 + ah + 18
    band(d, x0, yh, x0 + left_w, yh + hh, "Hats (1)", fill=(20, 20, 25), outline=(86, 86, 96))
    draw_row(im, d, x0 + 20, yh + 40, hats[0])
    xb = x0 + left_w + 24
    band(d, xb, y0, xb + bandw_b, y0 + bh_b, "Buttons (29)", fill=(20, 20, 25), outline=(86, 86, 96))
    draw_cols(im, d, xb + 20, y0 + 40, bcols)
    return save(im, "L2-bands-by-kind.png")


# ======================= L3 =======================
def l3():
    show = ["X Rotation", "Button 1", "X Axis", "Y Axis", "Z Axis", "Y Rotation", "Z Rotation", "Button 2", "Button 3",
            "Button 4", "Button 5", "Button 6"]
    mw = max(row_w(n) for n in show) + 40
    mh = sum(row_h(n) for n in show) + 62 + 36
    left = 660
    W, H = left + mw + 60, mh + 90
    im = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(im)
    ins = inset_frame(left - 40, 450, "Arrange  ›  Layout  ›  Sort Rows By")
    barword(ins, 14, 40, "Arrange")
    am = menu([("pad", "Tidy Everything"), ("pad", "Tidy Selection"), ("sep",), ("pad", "Reset Layout"), ("sub", "Layout")], hl="Layout", minw=140)
    ay = 70
    ins.paste(am, (14, ay))
    lm = menu([("pad", "Left to Right"), ("pad", "Top to Bottom"), ("pad", "Bands by Mode"), ("pad", "Bands by Device"),
               ("pad", "Bands by Kind"), ("sep",), ("tick", "Wrap into Columns", True), ("sub", "Sort Rows By")], hl="Sort Rows By", minw=190)
    lx, ly = 14 + am.width - 2, ay + am.tops["Layout"] - 4
    ins.paste(lm, (lx, ly))
    sm = menu([("tick", "Device Order", True), ("tick", "Output", False), ("tick", "Name", False), ("tick", "Most Logic First", False)],
              hl="Most Logic First", minw=170)
    ins.paste(sm, (lx + lm.width - 2, ly + lm.tops["Sort Rows By"] - 4))
    im.paste(ins, (20, 24))
    d.text((20, 24 + 450 + 14), "The map, sorted by Most Logic First:", fill=NOTE, font=font(15))
    d.text((20, 24 + 450 + 38), "boxes with logic come first, then the plain rows in Device Order.", fill=NOTE, font=font(15))
    bx = left
    band(d, bx, 24, bx + mw, 24 + mh, "VKBsim Gladiator EVO R")
    y = 24 + 40
    for n in show:
        draw_row(im, d, bx + 20, y, n)
        y += row_h(n)
    d.text((bx + 20, y + 4), "·  ·  ·", fill=(150, 150, 155), font=font(15, True))
    return save(im, "L3-sort-rows.png")


# ======================= L4 =======================
def slim(text, hover=False):
    f = font(13)
    parts = text.split(" → ")
    w = int(f.getlength(parts[0])) + 26 + int(f.getlength(parts[1])) + 22
    h = 24
    out = Image.new("RGB", (w, h), (16, 16, 19))
    d = ImageDraw.Draw(out)
    d.rounded_rectangle([0, 0, w - 1, h - 1], radius=11, fill=MHL if hover else (39, 39, 42), outline=ACCENT if hover else (50, 50, 56), width=2 if hover else 1)
    x = 11
    d.text((x, h // 2), parts[0], fill=(240, 240, 244), font=f, anchor="lm"); x += int(f.getlength(parts[0])) + 5
    d.text((x, h // 2), "→", fill=(190, 190, 195), font=sym(12), anchor="lm"); x += 16
    d.text((x, h // 2), parts[1], fill=(222, 222, 228), font=f, anchor="lm")
    return out


def l4():
    plain = [n for n in NAMES if kind_of(n) == "plain"]
    cols = [plain[i:i + 9] for i in range(0, len(plain), 9)]
    print("L4 folded:", len(plain), [len(c) for c in cols])
    top = ["X Rotation", "Button 1"]
    topw = max(row_w(n) for n in top)
    foldw = 4 * 214
    bw = max(topw, foldw) + 40
    toph = sum(row_h(n) for n in top)
    fh = 9 * 30
    bh = 40 + toph + 20 + fh + 56
    W = 30 + bw + 30 + 400
    im = Image.new("RGB", (W, bh + 80), BG)
    d = ImageDraw.Draw(im)
    band(d, 30, 24, 30 + bw, 24 + bh, "VKBsim Gladiator EVO R")
    y = 24 + 40
    for n in top:
        draw_row(im, d, 50, y, n)
        y += row_h(n)
    y += 8
    d.line([(46, y), (30 + bw - 16, y)], fill=(60, 60, 68), width=1)
    y += 14
    hover_name = "Button 5"
    for ci, col in enumerate(cols):
        for ri, n in enumerate(col):
            s = slim(f"{n} → vJoy 2 {MAPN[n]}", hover=(n == hover_name))
            im.paste(s, (50 + ci * 214, y + ri * 30))
            if n == hover_name:
                hx, hy = 50 + ci * 214, y + ri * 30
    # tooltip
    t = "Click to unfold"
    f = font(13)
    tw = int(f.getlength(t)) + 20
    d.rectangle([hx + 150, hy + 28, hx + 150 + tw, hy + 54], fill=(55, 55, 60), outline=MBORDER)
    d.text((hx + 160, hy + 41), t, fill=(225, 225, 228), font=f, anchor="lm")
    # Options inset
    ins_w = 330
    om = menu([("tick", "Switch the Map to the Control You Move", True), ("tick", "Auto-Adjust Items While Resizing", True),
               ("tick", "Show Unbound Items", True), ("tick", "Fold Plain Mappings", True), ("sep",), ("sub", "Text Size"),
               ("pad", "Reset Text Sizes"), ("sep",), ("sub", "Leader Defaults"), ("sep",), ("sub", "Default Layout")],
              hl="Fold Plain Mappings", minw=290)
    ins = inset_frame(ins_w + 40, om.height + 100, "Options")
    barword(ins, 14, 40, "Options")
    ins.paste(om, (14, 70))
    im.paste(ins, (30 + bw + 30, 24))
    return save(im, "L4-fold-plain.png")


ims = [l1(), l2(), l3(), l4()]
tw = 1000
cell = [im.resize((tw, int(im.height * tw / im.width)), Image.LANCZOS) for im in ims]
rh = max(cell[0].height, cell[1].height), max(cell[2].height, cell[3].height)
sh = Image.new("RGB", (tw * 2 + 36, rh[0] + rh[1] + 100), (40, 40, 40))
d = ImageDraw.Draw(sh)
for i, c in enumerate(cell):
    x, y = 12 + (i % 2) * (tw + 12), 12 + (i // 2) * (rh[0] + 46)
    d.text((x, y), f"L{i + 1}", fill=(255, 255, 255), font=font(22, True))
    sh.paste(c, (x, y + 30))
sh.save(f"{OUT}/layouts-sheet.png")
print("sheet", sh.size)
