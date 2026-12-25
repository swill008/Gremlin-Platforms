"""Idea pictures I1-I6 on the EVO R device view. Chips, menus, header, check box etc. come from layouts.py's
real-cut parts (executed here); drawn: grids, overlays, bars, tags, dots, notes.
Run: uv run --python 3.12 --with pillow python -I ideas.py
"""
import os
from PIL import Image, ImageDraw, ImageFont

_src = open("/var/tmp/aibox-scratch/master/dryrun/layouts.py").read().split("ims = [l1()")[0]
exec(_src)                                  # chips, menu(), draw_row(), col_split() ...
OUT = f"{R}/ideas"
PBG = (24, 24, 26)
GREEN, BLUE = (80, 220, 130), (61, 90, 254)
PHOTO = Image.open(f"{OUT}/assets/evo-r-device-photo.png").convert("RGB")


def gridbg(w, h):
    im = Image.new("RGB", (w, h), BG)
    d = ImageDraw.Draw(im)
    for x in range(0, w, 32):
        d.line([(x, 0), (x, h)], fill=(48, 48, 49) if x % 128 == 0 else (28, 28, 30))
    for y in range(0, h, 32):
        d.line([(0, y), (w, y)], fill=(48, 48, 49) if y % 128 == 0 else (28, 28, 30))
    return im


def draw_cols_pos(im, d, x, y, cols, gap=34):
    pos, bottom = {}, y
    for col in cols:
        w = max(row_w(n) for n in col)
        yy = y
        for n in col:
            draw_row(im, d, x, yy, n)
            pos[n] = (x, yy)
            yy += row_h(n)
        bottom = max(bottom, yy)
        x += w + gap
    return pos, x - gap, bottom


def device_band(im, d, x, y, title, names, ncols):
    cols = col_split(names, ncols)
    ws = [max(row_w(n) for n in c) for c in cols]
    bw = sum(ws) + 34 * (len(cols) - 1) + 40
    bh = max(sum(row_h(n) for n in c) for c in cols) + 62
    band(d, x, y, x + bw, y + bh, title)
    pos, _, _ = draw_cols_pos(im, d, x + 20, y + 40, cols)
    return pos, bw, bh


def rrect(d, box, col, w=3, r=16, pad=3):
    d.rounded_rectangle([box[0] - pad, box[1] - pad, box[2] + pad, box[3] + pad], radius=r, outline=col, width=w)


def pointer(d, p):
    x, y = p
    d.polygon([(x, y), (x, y + 22), (x + 6, y + 16), (x + 10, y + 26), (x + 14, y + 24), (x + 10, y + 15), (x + 18, y + 15)],
              fill=(255, 255, 255), outline=(0, 0, 0))


def barbtn(text, w=None):
    f = font(13)
    w = w or int(f.getlength(text)) + 22
    b = setup.crop((1909, 99, 1986, 122))
    l, m, r = b.crop((0, 0, 4, b.height)), b.crop((3, 0, 4, b.height)), b.crop((b.width - 4, 0, b.width, b.height))
    out = Image.new("RGB", (w, b.height))
    for x in range(4, w - 4):
        out.paste(m, (x, 0))
    out.paste(l, (0, 0)); out.paste(r, (w - 4, 0))
    ImageDraw.Draw(out).text((w // 2, b.height // 2), text, fill=(235, 235, 238), font=sym(12) if text in "↑↓" else f, anchor="mm")
    return out


def note(d, xy, text, size=15, col=NOTE, bold=False):
    d.text(xy, text, fill=col, font=font(size, bold))


def tipbox(d, xy, lines, size=13):
    f = font(size)
    w = max(int(f.getlength(t)) for t in lines) + 20
    x, y = xy
    h = 10 + 20 * len(lines)
    d.rectangle([x, y, x + w, y + h], fill=(55, 55, 60), outline=MBORDER)
    for i, t in enumerate(lines):
        d.text((x + 10, y + 15 + 20 * i), t, fill=(225, 225, 228), font=f, anchor="lm")
    return w, h


def wide_menubar_inset(w, h, title, word):
    ins = inset_frame(w, h, title)
    if word == "View":
        c = setup.crop((100, 30, 146, 58))
        bg = Image.new("RGB", c.size, MHL)
        for yy in range(c.height):
            for xx in range(c.width):
                if sum(c.getpixel((xx, yy))) > 200:
                    bg.putpixel((xx, yy), c.getpixel((xx, yy)))
        ins.paste(bg, (14, 40))
    else:
        barword(ins, 14, 40, word)
    return ins


# ======================= I1 =======================
def i1():
    # the whole map: three device bands
    W = 1500
    world = gridbg(W, 1700)
    d = ImageDraw.Draw(world)
    pa, bwa, bha = device_band(world, d, 30, 30, "VKBsim Gladiator EVO R", NAMES, 3)
    ya = 30 + bha + 40
    nb = [f"Button {i}" for i in range(2, 26)]
    pb, bwb, bhb = device_band(world, d, 30, ya, "VKBsim Gladiator EVO OT L", nb, 3)
    yc = ya + bhb + 40
    pc, bwc, bhc = device_band(world, d, 30, yc, "VKBSim NXT SEM THQ FSM.GA", [f"Button {i}" for i in range(10, 22)], 2)
    H = yc + bhc + 40
    world = world.crop((0, 0, W, H))
    vx, vy, vw, vh = 60, 520, 1380, 720 if H >= 1240 else H - 520
    view = world.crop((vx, vy, vx + vw, vy + vh)).copy()
    # minimap = the real drawing, shrunk
    mw = 230
    k = mw / W
    mm = world.resize((mw, int(H * k)), Image.LANCZOS)
    mm = Image.blend(mm, Image.new("RGB", mm.size, (16, 16, 19)), 0.15)
    ov = Image.new("RGBA", mm.size, (0, 0, 0, 0))
    od = ImageDraw.Draw(ov)
    rect = [vx * k, vy * k, (vx + vw) * k, (vy + vh) * k]
    od.rectangle(rect, fill=(255, 255, 255, 46), outline=(235, 235, 240, 255), width=2)
    mm = Image.alpha_composite(mm.convert("RGBA"), ov).convert("RGB")
    frame = Image.new("RGB", (mm.width + 8, mm.height + 8), MBORDER)
    frame.paste(mm, (4, 4))
    view.paste(frame, (vw - frame.width - 16, vh - frame.height - 16))
    # canvas: view + menu inset
    C = Image.new("RGB", (20 + vw + 30 + 300, vh + 40), BG)
    C.paste(view, (20, 20))
    ImageDraw.Draw(C).rectangle([19, 19, 20 + vw, 20 + vh], outline=(82, 82, 91), width=2)
    ins = wide_menubar_inset(280, 150, "View  ›  Minimap", "View")
    m = menu([("tick", "Minimap", True)], hl="Minimap", minw=150)
    ins.paste(m, (14, 70))
    C.paste(ins, (20 + vw + 30, 20))
    d = ImageDraw.Draw(C)
    note(d, (20 + vw + 34, 190), "The minimap shows the whole map;", 14)
    note(d, (20 + vw + 34, 210), "the light rectangle is what you see.", 14)
    return save(C, "I1-minimap.png")


# ======================= I2 =======================
def i2():
    vw, vh = 1440, 760
    im = gridbg(vw, vh)
    d = ImageDraw.Draw(im)
    pos, bw, bh = device_band(im, d, 20, 70, "VKBsim Gladiator EVO R", NAMES, 3)
    matches = ["Button 5", "Button 15", "Button 25"]
    cur = "Button 15"
    for n in matches:
        x, y = pos[n]
        cy = y + row_h(n) // 2
        mc = mapchip(f"Map · vJoy 2 {MAPN[n]}")
        mx = x + CW + MCW
        rrect(d, (mx, cy - mc.height // 2, mx + mc.width, cy + mc.height // 2), GREEN if n == cur else BLUE, 3 if n == cur else 2, 14, 4)
    # search bar
    bx, by, bwid, bht = 420, 10, 640, 44
    d.rectangle([bx, by, bx + bwid, by + bht], fill=MBG, outline=MBORDER, width=2)
    d.text((bx + 12, by + bht // 2), "Find on the map:", fill=(200, 200, 205), font=font(14), anchor="lm")
    fx = bx + 140
    d.rectangle([fx, by + 7, fx + 230, by + bht - 7], fill=(9, 9, 11), outline=(230, 230, 232), width=2)
    d.text((fx + 10, by + bht // 2), "B5", fill=(240, 240, 244), font=font(14), anchor="lm")
    d.line([(fx + 34, by + 12), (fx + 34, by + bht - 12)], fill=(240, 240, 244), width=1)
    up, dn = barbtn("↑", 36), barbtn("↓", 36)
    im.paste(up, (fx + 242, by + (bht - up.height) // 2))
    im.paste(dn, (fx + 284, by + (bht - dn.height) // 2))
    d.text((fx + 334, by + bht // 2), "3 of 12", fill=(235, 235, 238), font=font(14, True), anchor="lm")
    note(d, (20, 700), "Ctrl+F opens the search bar. Matches are outlined; the current one is selected.", 14)
    return save(im, "I2-map-search.png")


# ======================= I3 =======================
def tag(arrow_left, label="A"):
    t = ("      " + label) if arrow_left else (label + "        ")
    c = midchip(t)
    d = ImageDraw.Draw(c)
    if arrow_left:
        d.text((17, c.height // 2), "→", fill=(240, 240, 244), font=sym(13), anchor="lm")
    else:
        d.text((c.width - 37, c.height // 2), "→", fill=(240, 240, 244), font=sym(13), anchor="lm")
    return c


def scene3(w=920, h=500):
    im = gridbg(w, h)
    src = ctrl("Button 5")
    sx, sy = 40, 70
    im.paste(src, (sx, sy))
    tgt = mapchip("Map · vJoy 2 B5")
    tx, ty = 730, 410
    im.paste(tgt, (tx, ty))
    for (x, y, t, m) in [(250, 190, "Mode · Claim", 0), (250, 250, "Curve · Normal", 0), (430, 220, "Tempo", 0), (250, 330, "Mode · Claim", 0),
                         (450, 300, "Map · vJoy 2 B7", 1), (450, 360, "Map · vJoy 2 B8", 1), (60, 260, "Button 6", 2), (60, 330, "Button 7", 2)]:
        c = ctrl(t) if m == 2 else mapchip(t) if m == 1 else midchip(t)
        im.paste(c, (x, y))
    return im, (sx + src.width - 4, sy + src.height // 2), (tx, ty + tgt.height // 2), src, tgt


def i3():
    a, s, t, src, tgt = scene3()
    d = ImageDraw.Draw(a)
    b1, b2 = (660, s[1]), (660, t[1])
    pts = [s, b1, b2, t]
    d.line(pts, fill=LINE, width=2, joint="curve")
    for p in (b1, b2):
        d.ellipse([p[0] - 6, p[1] - 6, p[0] + 6, p[1] + 6], fill=(240, 240, 240), outline=GREEN, width=2)
    click = (330, s[1])
    pointer(d, click)
    m = menu([("pad", "Add Bend Point"), ("pad", "Replace with Jump Points")], minw=230)
    a.paste(m, (click[0] + 6, click[1] + 10))
    b, s2, t2, src, tgt = scene3()
    d = ImageDraw.Draw(b)
    ts, tt = tag(True), tag(False)
    xs = s2[0] + 24
    d.line([(s2[0], s2[1]), (xs, s2[1])], fill=LINE, width=2)
    b.paste(ts, (xs, s2[1] - ts.height // 2))
    xt = t2[0] - 24 - tt.width
    b.paste(tt, (xt, t2[1] - tt.height // 2))
    d.line([(xt + tt.width, t2[1]), (t2[0], t2[1])], fill=LINE, width=2)
    rrect(d, (xt, t2[1] - tt.height // 2, xt + tt.width, t2[1] + tt.height // 2), BLUE, 2, 14, 3)
    pointer(d, (xt + 26, t2[1] + 4))
    tipbox(d, (xt - 110, t2[1] + 34), ["Click to jump to the other end"])
    C = Image.new("RGB", (a.width + 40, a.height * 2 + 120), (40, 40, 40))
    cd = ImageDraw.Draw(C)
    cd.text((20, 10), "(a) a long leader with two bend points", fill=(235, 235, 235), font=font(18, True))
    C.paste(a, (20, 42))
    cd.text((20, a.height + 62), "(b) the same leader as two jump tags", fill=(235, 235, 235), font=font(18, True))
    C.paste(b, (20, a.height + 94))
    return save(C, "I3-long-lines.png")


# ======================= I4 =======================
def i4():
    w, h = 920, 330
    def base_scene():
        im = gridbg(w, h)
        return im, ImageDraw.Draw(im)
    a, d = base_scene()
    x0, y0 = 40, 70
    draw_row(a, d, x0, y0, "Button 1")
    cy = y0 + 44
    mcw = midchip("Mode · Claim").width
    nx = x0 + CW + MCW
    boxes = [(x0 + CW, cy, mcw, "Mode · Claim"), (nx, cy, midchip("Tempo").width, "Tempo"),
             (nx + 85, cy - 22, midchip("Mode · Default").width, "Mode · Default"), (nx + 85, cy + 22, mapchip("Map · vJoy 2 B2").width, "Map")]
    for bx, by, bw_, _t in boxes:
        rrect(d, (bx, by - 14, bx + bw_, by + 14), GREEN, 3, 15, 3)
    click = (x0 + CW + 40, cy + 4)
    pointer(d, click)
    m = menu([("pad", "Collapse into Group Box")], minw=230)
    a.paste(m, (click[0] + 6, cy + 52))
    b, d2 = base_scene()
    c = ctrl("Button 1")
    b.paste(c, (x0, y0 + 44 - c.height // 2))
    g = _chip(CTRL_SRC, "Button 1 logic · 4 boxes          ", "ctrl")
    gx = x0 + CW
    b.paste(g, (gx, y0 + 44 - g.height // 2))
    d2.line([(x0 + c.width, y0 + 44), (gx, y0 + 44)], fill=LINE, width=2)
    mx, my = gx + g.width - 36, y0 + 44 - 7
    d2.rectangle([mx, my, mx + 14, my + 14], outline=(220, 220, 225), width=1)
    d2.line([(mx + 3, my + 7), (mx + 11, my + 7)], fill=(220, 220, 225), width=2)
    d2.line([(mx + 7, my + 3), (mx + 7, my + 11)], fill=(220, 220, 225), width=2)
    click = (gx + 60, y0 + 44 + 4)
    pointer(d2, click)
    m2 = menu([("pad", "Expand Group")], minw=170)
    b.paste(m2, (click[0] + 6, click[1] + 14))
    C = Image.new("RGB", (w + 40, h * 2 + 120), (40, 40, 40))
    cd = ImageDraw.Draw(C)
    cd.text((20, 10), "(a) the Tempo flow selected", fill=(235, 235, 235), font=font(18, True))
    C.paste(a, (20, 42))
    cd.text((20, h + 62), "(b) after: one group box", fill=(235, 235, 235), font=font(18, True))
    C.paste(b, (20, h + 94))
    return save(C, "I4-group-box.png")


# ======================= I5 =======================
def i5():
    rows = ["X Axis", "Y Axis", "X Rotation", "Y Rotation"]
    rw = max(row_w(n) for n in rows)
    fw_after = rw + 40
    fw_before = row_w("X Axis") - 70
    H = 62 + sum(row_h(n) for n in rows)
    W = fw_after + 80
    im = Image.new("RGB", (W + 360, H * 2 + 300), (40, 40, 40))
    d = ImageDraw.Draw(im)
    d.text((20, 10), "before: the Map chips stick out past the frame", fill=(235, 235, 235), font=font(18, True))
    pb = gridbg(W, H + 40)
    db = ImageDraw.Draw(pb)
    band(db, 20, 20, 20 + fw_before, 20 + H, "VKBsim Gladiator EVO R")
    for i, n in enumerate(rows):
        draw_row(pb, db, 40, 60 + sum(row_h(m) for m in rows[:i]), n)
    im.paste(pb, (20, 42))
    y2 = 42 + pb.height + 24
    d.text((20, y2), "after: Fit Frame to Contents", fill=(235, 235, 235), font=font(18, True))
    pa = gridbg(W + 340, H + 120)
    da = ImageDraw.Draw(pa)
    band(da, 20, 20, 20 + fw_after, 20 + H, "VKBsim Gladiator EVO R")
    for i, n in enumerate(rows):
        draw_row(pa, da, 40, 60 + sum(row_h(m) for m in rows[:i]), n)
    click = (20 + fw_after - 120, 20)
    pointer(da, click)
    m = menu([("pad", "Fit Frame to Contents")], hl="Fit Frame to Contents", minw=210)
    pa.paste(m, (click[0] + 6, click[1] + 14))
    im.paste(pa, (20, y2 + 32))
    return save(im.crop((0, 0, W + 360, y2 + 32 + pa.height + 20)), "I5-fit-frame.png")


# ======================= I6 =======================
def i6():
    pw, H = 600, 780
    dots = [("B1", 316, 350), ("B2", 343, 262), ("B3", 616, 253), ("B4", 625, 300), ("H1", 372, 190), ("B5", 410, 392),
            ("B6", 605, 432), ("B7", 660, 290), ("B20", 625, 825), ("B21", 688, 815), ("B22", 722, 795),
            ("B23", 572, 742), ("B24", 618, 725), ("B25", 662, 717)]
    mapw = 700
    C = Image.new("RGB", (pw + mapw, H), BG)
    d = ImageDraw.Draw(C)
    # the panel: Setup's real header look, retitled
    hd = setup.crop((0, 60, 258, 92))
    bgc = hd.getpixel((120, 14))
    head = Image.new("RGB", (pw, 32), bgc)
    head.paste(hd.crop((198, 0, 258, 32)), (pw - 60, 0))
    ImageDraw.Draw(head).text((13, 16), "Picture", fill=(232, 232, 236), font=font(12, True), anchor="lm")
    for x in range(0, pw):
        head.putpixel((x, 31), hd.getpixel((120, 31)))
    C.paste(Image.new("RGB", (pw, H), PBG), (0, 0))
    C.paste(head, (0, 0))
    k = (pw - 20) / PHOTO.width
    ph = PHOTO.resize((pw - 20, int(PHOTO.height * k)), Image.LANCZOS)
    py = 52
    C.paste(ph, (10, py))
    r = 10
    for name, x, y in dots:
        cx, cy = 10 + x * k, py + y * k
        hov = name == "B5"
        rr = r + 3 if hov else r
        if hov:
            d.ellipse([cx - rr - 6, cy - rr - 6, cx + rr + 6, cy + rr + 6], fill=(30, 90, 60))
        d.ellipse([cx - rr, cy - rr, cx + rr, cy + rr], fill=GREEN if hov else BLUE, outline=(255, 255, 255), width=2)
        label = name.replace("B", "").replace("H1", "H")
        d.text((cx, cy), label, fill=(10, 10, 10) if hov else (255, 255, 255), font=font(10, True), anchor="mm")
        if hov:
            hx, hy = cx, cy
    tipbox(d, (hx + 26, hy - 44), ["Button 5"])
    d.text((14, py + ph.height + 14), "draft: button numbers", fill=(150, 150, 155), font=font(13))
    # the map jumped to Button 5
    names = [f"Button {i}" for i in range(2, 9)]
    d.line([(pw, 0), (pw, H)], fill=(63, 63, 70), width=2)
    mapim = gridbg(mapw - 2, H)
    C.paste(mapim, (pw + 2, 0))
    md = d
    band(md, pw + 30, 40, pw + 30 + 470, 40 + 62 + 7 * 44 + 20, "VKBsim Gladiator EVO R")
    for i, n in enumerate(names):
        draw_row(C, md, pw + 50, 80 + 44 * i, n)
        if n == "Button 5":
            ry = 80 + 44 * i
            rrect(md, (pw + 44, ry + 4, pw + 50 + row_w(n) + 4, ry + 40), GREEN, 3, 16, 3)
    return save(C, "I6-picture-panel.png")


ims = [i1(), i2(), i3(), i4(), i5(), i6()]
tw = 1000
cell = [im.resize((tw, int(im.height * tw / im.width)), Image.LANCZOS) for im in ims]
rows_h = [max(cell[i].height, cell[i + 1].height) for i in (0, 2, 4)]
sh = Image.new("RGB", (tw * 2 + 36, sum(rows_h) + 3 * 46 + 20), (40, 40, 40))
d = ImageDraw.Draw(sh)
yy = 12
for r, rh in enumerate(rows_h):
    for c in (0, 1):
        i = r * 2 + c
        x = 12 + c * (tw + 12)
        d.text((x, yy), f"I{i + 1}", fill=(255, 255, 255), font=font(22, True))
        sh.paste(cell[i], (x, yy + 30))
    yy += rh + 46
sh.save(f"{OUT}/ideas-sheet.png")
print("sheet", sh.size)
