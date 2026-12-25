"""Dry Run mock-ups D1-D6 for the Binding Flow Editor. Real parts: the editor screens (setup-panel-and-map,
real-menu-arrange), Setup panel, boxes, chips, ruler, status strip, dropdown and button shapes, check box,
submenu arrow. Drawn: toggle, bar, marks, lit lines, labels, menus, lists, dialog.
Run: uv run --python 3.12 --with pillow python -I dryrun.py
"""
import math
import os
from PIL import Image, ImageDraw, ImageFont

R = "/srv/ai/z/projects/program-plugins/review"
S = "/var/tmp/aibox-scratch/master/dryrun"
OUT = f"{R}/dryrun"
setup = Image.open(f"{S}/setup.png").convert("RGB")
ARR = Image.open(f"{R}/leaders/real-menu-arrange.png").convert("RGB")
RM = Image.open(f"{R}/leaders/real-row-menu.png").convert("RGB")
PBG, MAPBG, BARBG = (24, 24, 26), (9, 9, 11), (17, 17, 19)
MBG, MBORDER, MSHADE, MSEP, MTEXT, MHL = (39, 39, 42), (82, 82, 91), (24, 24, 27), (63, 63, 70), (232, 232, 236), (47, 75, 107)
ACCENT = (61, 90, 254)
AMBER, CYAN, MAGENTA, RED, GREEN = (235, 165, 40), (40, 190, 210), (225, 70, 150), (240, 70, 70), (80, 220, 130)
ARROW = RM.crop((125, 718, 133, 725))
CHECK = RM.crop((14, 276, 35, 297))
SY = 36                      # the Dry Run bar pushes the map down this much


def font(size, bold=False):
    return ImageFont.truetype(f"/usr/share/fonts/truetype/noto/NotoSans-{'Bold' if bold else 'Regular'}.ttf", size)


def sym(size):
    return ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", size)


def mono(size):
    return ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", size)


# ---------------- real parts ----------------
def dropdown(text, w, h=32):
    f = setup.crop((1660, 206, 1986, 238))
    left, right, mid = f.crop((0, 0, 8, f.height)), f.crop((f.width - 40, 0, f.width, f.height)), f.crop((200, 0, 201, f.height))
    out = Image.new("RGB", (w, f.height))
    for x in range(8, w - 40):
        out.paste(mid, (x, 0))
    out.paste(left, (0, 0)); out.paste(right, (w - 40, 0))
    ImageDraw.Draw(out).text((10, 6), text, fill=(225, 225, 228), font=font(14))
    return out


BTN = setup.crop((1909, 99, 1986, 122))


def button(text, w=None, tint=None):
    f = font(13)
    w = w or int(f.getlength(text)) + 22
    l, m, r = BTN.crop((0, 0, 4, BTN.height)), BTN.crop((3, 0, 4, BTN.height)), BTN.crop((BTN.width - 4, 0, BTN.width, BTN.height))
    out = Image.new("RGB", (w, BTN.height))
    for x in range(4, w - 4):
        out.paste(m, (x, 0))
    out.paste(l, (0, 0)); out.paste(r, (w - 4, 0))
    if tint:
        out = Image.blend(out, Image.new("RGB", out.size, tint), 0.55)
    d = ImageDraw.Draw(out)
    d.text((w // 2, BTN.height // 2), text, fill=(235, 235, 238), font=f, anchor="mm")
    return out


def check_box(on):
    b = CHECK.resize((16, 16), Image.LANCZOS).copy()
    if on:
        d = ImageDraw.Draw(b)
        d.rectangle([2, 2, 13, 13], fill=ACCENT)
        d.line([(4, 8), (7, 11), (12, 4)], fill=(255, 255, 255), width=2)
    return b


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
            dm.text((26 if r[0] == "pad" else 12, y + 3), r[1], fill=MTEXT, font=f)
        y += 24
    m.tops = tops
    return m


def pointer(d, p):
    x, y = p
    d.polygon([(x, y), (x, y + 22), (x + 6, y + 16), (x + 10, y + 26), (x + 14, y + 24), (x + 10, y + 15), (x + 18, y + 15)],
              fill=(255, 255, 255), outline=(0, 0, 0))


def toggle(on):
    t = Image.new("RGB", (36, 20), PBG)
    d = ImageDraw.Draw(t)
    d.rounded_rectangle([0, 0, 35, 19], radius=10, fill=AMBER if on else (70, 69, 72), outline=None)
    kx = 26 if on else 10
    d.ellipse([kx - 7, 3, kx + 7, 17], fill=(250, 250, 250) if on else (170, 170, 175))
    return t


# ---------------- the Setup panel (real parts + new View/Dry Run row) ----------------
PW = 258
HEAD, FIND, FILT, TREE = setup.crop((0, 60, PW, 92)), setup.crop((0, 92, PW, 132)), setup.crop((0, 132, PW, 166)), setup.crop((0, 166, PW, 525))
HINT = setup.crop((0, 1228, PW, 1262))


def panel(H, dry):
    p = Image.new("RGB", (PW, H), PBG)
    r = Image.new("RGB", (PW, 40), PBG)
    d = ImageDraw.Draw(r)
    d.text((10, 12), "View", fill=(170, 170, 175), font=font(13))
    r.paste(dropdown("Overview", 108), (44, 4))
    d.text((160, 13), "Dry Run", fill=(255, 214, 130) if dry else (200, 200, 205), font=font(12, True))
    r.paste(toggle(dry), (218, 10))
    y = 0
    for part in (HEAD, r, FIND, FILT, TREE):
        p.paste(part, (0, y)); y += part.height
    p.paste(HINT, (0, H - 40))
    return p


# ---------------- the clean map screen (from real-menu-arrange) ----------------
def clean_arrange():
    a = ARR.copy()
    # the open Arrange menu hid x 213-401, y 33-349: refill the map from empty grid rows (period 128)
    a.paste(a.crop((258, 673, 402, 993)), (258, 33))
    # chip "Button 3" was half hidden: the real Button 2 chip, retitled
    chip = a.crop((308, 398, 472, 455))
    a.paste(chip, (308, 72))
    d = ImageDraw.Draw(a)
    fill = a.getpixel((400, 79))
    d.rectangle([322, 83, 458, 103], fill=fill)
    d.text((326, 93), "T.16000M · Button 3", fill=(250, 250, 250), font=font(14, True), anchor="lm")
    # the Arrange menu bar item back to plain
    a.paste(Image.new("RGB", (77, 32), BARBG), (213, 0))
    a.paste(setup.crop((213, 30, 290, 58)), (213, 2))
    return a


def ruler_left(im, x0, y0, y1, zero_y):
    """The left ruler: the real strip, ticks and numbers every 100 px (10 units), zero at zero_y."""
    strip = ARR.crop((258, 600, 286, 601))
    tick_row = ARR.crop((258, 350, 286, 351))
    lab = max((ARR.getpixel((x, y)) for x in range(258, 286) for y in range(352, 364)), key=sum)
    for y in range(y0, y1):
        im.paste(strip, (x0, y))
    d = ImageDraw.Draw(im)
    k = 0
    while zero_y + 100 * k < y1:
        ty = zero_y + 100 * k
        if ty >= y0:
            im.paste(tick_row, (x0, ty))
            if ty + 7 < y1:
                d.text((x0 + 4, ty + 7), str(10 * k), fill=lab, font=font(10), anchor="lm")
        k += 1


def amber_text_bar(im, x0, y0, x1, y1):
    """The Dry Run bar across the top of the map."""
    d = ImageDraw.Draw(im)
    d.rectangle([x0, y0, x1, y1], fill=(46, 37, 20))
    d.line([(x0, y1), (x1, y1)], fill=AMBER, width=2)
    d.text((x0 + 14, (y0 + y1) // 2), "Dry Run:", fill=AMBER, font=font(14, True), anchor="lm")
    d.text((x0 + 14 + 72, (y0 + y1) // 2), "nothing is sent to vJoy, Xbox, keys or the mouse.", fill=(235, 225, 205), font=font(14), anchor="lm")
    x = x0 + 14 + 72 + int(font(14).getlength("nothing is sent to vJoy, Xbox, keys or the mouse.")) + 28
    dd = dropdown("Mode: Default", 150)
    im.paste(dd, (x, (y0 + y1) // 2 - dd.height // 2)); x += 150 + 14
    for t, tint in (("Run Section (F5)", None), ("Release all", None), ("Stop Dry Run", AMBER)):
        b = button(t, tint=tint)
        im.paste(b, (x, (y0 + y1) // 2 - b.height // 2)); x += b.width + 8


def status_text(im, y0, y1, dry, x=8):
    d = ImageDraw.Draw(im)
    d.rectangle([0, y0, im.width, y1], fill=(31, 31, 31))
    cy = (y0 + y1) // 2
    f = font(12)
    d.text((x, cy), "Dry Run", fill=AMBER, font=font(12, True), anchor="lm")
    d.text((x + int(font(12, True).getlength("Dry Run")) + 4, cy), "·  Mode Default  ·  Last: Key F5 (Wait, round 3)", fill=(205, 205, 205), font=f, anchor="lm")


def menubar_state(im, cy, dry):
    d = ImageDraw.Draw(im)
    d.rectangle([1800, cy - 14, 2000, cy + 14], fill=BARBG)
    f = font(12)
    right = 1986
    if dry:
        w = int(font(12, True).getlength("Dry Run")) + 14
        d.rounded_rectangle([right - w, cy - 10, right, cy + 10], radius=5, fill=AMBER)
        d.text((right - w // 2, cy), "Dry Run", fill=(25, 20, 10), font=font(12, True), anchor="mm")
        right -= w + 6
        d.text((right, cy), "Stopped ·", fill=(170, 170, 175), font=f, anchor="rm")
    else:
        d.text((right, cy), "Stopped", fill=(170, 170, 175), font=f, anchor="rm")


def base(dry=True):
    """The 2000x1200 screen: map screen from the real Arrange capture, our Setup panel, bar, status."""
    a = clean_arrange()
    if dry:
        mp = a.crop((258, 50, 1700, 1178 - SY))
        a.paste(mp, (258, 50 + SY))
        ruler_left(a, 259, 50, 1178, 50 + SY)
        amber_text_bar(a, 258, 50, 1700, 50 + SY - 1)
    else:
        ruler_left(a, 259, 50, 1178, 50)
    a.paste(panel(1145, dry), (0, 33))
    # panel edge (the real 2 px column) back
    a.paste(ARR.crop((258, 600, 260, 601)).resize((2, 1145)), (258, 33))
    menubar_state(a, 16, dry)
    if dry:
        status_text(a, 1178, 1200, True)
    return a


def P(x, y):
    return (x, y + SY)


# ---------------- helpers for map drawing (coordinates in the real screen, before the bar's shift) ----------------
def poly(d, pts, col, w=3):
    d.line([P(*p) for p in pts], fill=col, width=w, joint="curve")


def outline(d, box, col, w=3, r=27):
    x0, y0, x1, y1 = box
    d.rounded_rectangle([x0 - 2, y0 + SY - 2, x1 + 2, y1 + SY + 2], radius=r, outline=col, width=w)


def pill(d, xy, text, bg, fg, f=None, pad=6, h=18, anchor="lm", glyph=None):
    f = f or font(12, True)
    gw = 14 if glyph else 0
    w = int(f.getlength(text)) + pad * 2 + gw
    x, y = xy
    d.rounded_rectangle([x, y, x + w, y + h], radius=h // 2 if h < 22 else 6, fill=bg)
    cy = y + h // 2
    if glyph == "flag":
        d.polygon([(x + pad, cy - 5), (x + pad, cy + 5), (x + pad + 8, cy)], fill=fg)
    elif glyph == "stop":
        d.rectangle([x + pad, cy - 4, x + pad + 8, cy + 4], fill=fg)
    d.text((x + pad + gw, cy), text, fill=fg, font=f, anchor="lm")
    return w


def retext(im, rect, text, size, bold=False, col=None):
    d = ImageDraw.Draw(im)
    x0, y0, x1, y1 = rect
    fill = im.getpixel((x1 + 2, (y0 + y1) // 2))
    if col is None:
        col = max((im.getpixel((x, y)) for x in range(x0, x1) for y in range(y0, y1)), key=sum)
    d.rectangle(rect, fill=fill)
    d.text((x0, (y0 + y1) // 2 + 1), text, fill=col, font=font(size, bold), anchor="lm")


def note(im, xy, text, size=16, col=(215, 215, 220), bold=False):
    ImageDraw.Draw(im).text(xy, text, fill=col, font=font(size, bold))


def save(im, name):
    im.save(f"{OUT}/{name}")
    print(name, im.size)
    return im


# ======================= D1 =======================
def d1():
    a = base(True)
    d1im = setup.copy()
    d1im.paste(Image.new("RGB", (1372, 1208), MAPBG), (258, 60))
    mz = a.crop((258, 33, 1630, 1178))
    d1im.paste(mz, (258, 60))
    # the 63 rows below: empty grid (rows 512 earlier), left ruler with its numbers
    ext = a.crop((258, 1178 - 384, 1630, 1178 - 384 + 63))
    d1im.paste(ext, (258, 60 + 1145))
    ruler_left(d1im, 259, 77 + SY, 1268, 77 + SY)
    d1im.paste(panel(1208, True), (0, 60))
    d1im.paste(setup.crop((258, 60, 260, 61)).resize((2, 1208)), (258, 60))
    menubar_state(d1im, 44, True)
    status_text(d1im, 1268, 1288, True)
    return save(d1im, "D1-dryrun-on.png")


# ======================= D2 =======================
def cut_ring(d, c, col=GREEN, r=10):
    d.ellipse([c[0] - r, c[1] - r, c[0] + r, c[1] + r], outline=col, width=3)


def d2():
    a = base(True)
    d = ImageDraw.Draw(a)
    # 1: right-click on Condition's input point
    pt = P(910, 426)
    cut_ring(d, pt)
    m = menu([("sub", "Inject"), ("sep",), ("pad", "Dry Run Stop Point"), ("pad", "Clear Stop Points")], hl="Inject", minw=190)
    mx, my = pt[0] + 8, pt[1] + 6
    sm = menu([("pad", "Press"), ("pad", "Release"), ("pad", "Press and Release"), ("pad", "Hold"), ("sep",), ("pad", "Set as Start Point")], minw=190)
    a.paste(m, (mx, my))
    a.paste(sm, (mx + m.width - 2, my + m.tops["Inject"] - 4))
    pointer(d, (pt[0] + 3, pt[1] + 3))
    pill(d, (mx, my + m.height + sm.height - m.height + 20) if False else (mx, my + 190), "1", AMBER, (20, 20, 20), h=20, pad=8)
    note(a, (mx + 30, my + 190), "Right-click on a box's input point (a button signal)", 15)
    # 2: right-click on a Wait box
    wc = P(1150, 210)
    pointer(d, wc)
    wm = menu([("pad", "Start Loop")], minw=130)
    a.paste(wm, (wc[0] + 4, wc[1] + 4))
    pill(d, (1150, 252 + 30 + 40 + 0 + 30 + 20), "2", AMBER, (20, 20, 20), h=20, pad=8) if False else None
    pill(d, (1112, 322), "2", AMBER, (20, 20, 20), h=20, pad=8)
    note(a, (1142, 320), "Right-click on", 14)
    note(a, (1142, 338), "a Wait box", 14)
    return save(a, "D2-inject-input.png")


# ======================= D3 =======================
def d3():
    a = base(True)
    d = ImageDraw.Draw(a)
    pt = P(1070, 534)
    cut_ring(d, pt)
    m = menu([("sub", "Inject")], hl="Inject", minw=110)
    mx, my = pt[0] + 8, pt[1] + 6
    sm = menu([("pad", "Set Value…"), ("pad", "Sweep"), ("sep",), ("pad", "Set as Start Point")], minw=170)
    a.paste(m, (mx, my))
    a.paste(sm, (mx + m.width - 2, my + 4 - 4))
    pointer(d, (pt[0] + 3, pt[1] + 3))
    note(a, (mx - 150, my + 120), "Right-click on an axis box's output point (a value)", 15)
    return save(a, "D3-inject-output.png")


# ======================= D4 =======================
def d4():
    a = base(True)
    d = ImageDraw.Draw(a)
    LIT = (255, 200, 60)
    # edits to the real boxes' own lines
    retext(a, (1325, 213 + SY, 1362, 229 + SY), "F5", 11)
    retext(a, (1325, 103 + SY, 1422, 119 + SY), "vJoy 4 · Button 5", 11)
    # lit leaders (drawn over the real lines)
    segs = [
        [(470, 102), (510, 102)], [(670, 102), (710, 102)], [(870, 102), (910, 102)],
        [(1070, 102), (1110, 102)], [(1270, 102), (1310, 102)],
        [(1070, 110), (1090, 110), (1090, 210), (1110, 210)],
        [(1270, 210), (1310, 210)], [(1290, 210), (1290, 318), (1310, 318)],
    ]
    for s in segs:
        poly(d, s, LIT, 4)
    # lit boxes
    for b in [(510, 75, 670, 130), (710, 75, 870, 130), (910, 75, 1070, 130), (1110, 75, 1270, 130),
              (1110, 183, 1270, 238), (1310, 183, 1470, 238)]:
        outline(d, b, LIT, 2)
    outline(d, (308, 74, 472, 130), CYAN, 4)
    outline(d, (1310, 291, 1470, 346), MAGENTA, 4)
    outline(d, (1310, 75, 1470, 130), RED, 3)
    # values on the lines
    for (x, y), t in [((490, 102), "1"), ((690, 102), "1"), ((890, 102), "1"), ((1290, 102), "on"),
                      ((1090, 170), "1"), ((1290, 226), "1")]:
        px, py = P(x, y)
        f = font(11, True)
        w = int(f.getlength(t)) + 8
        d.rounded_rectangle([px - w // 2, py - 20, px + w // 2, py - 4], radius=8, fill=(30, 24, 8), outline=LIT)
        d.text((px, py - 12), t, fill=LIT, font=f, anchor="mm")
    # marks
    px, py = P(308, 52)
    pill(d, (px, py), "Start Point", CYAN, (10, 25, 30), f=font(12, True), h=20, glyph="flag")
    px, py = P(1312, 322 - 26 - 24)
    pill(d, (1312, 291 + SY - 26), "Stop Point", MAGENTA, (255, 255, 255), f=font(12, True), h=20, glyph="stop")
    # Wait round
    pill(d, (1180, 183 + SY - 24), "round 3", (46, 37, 20), LIT, f=font(12, True), h=20)
    d.rounded_rectangle([1180, 183 + SY - 24, 1180 + 62, 183 + SY - 4], radius=6, outline=LIT)
    # would press F5
    pill(d, (1480, 196 + SY), "would press F5", (46, 37, 20), (255, 230, 170), f=font(13), h=22)
    d.line([(1472, 210 + SY), (1480, 207 + SY)], fill=LIT, width=2)
    # red: would send here
    f = font(13, True)
    t = "would send here · vJoy 4 isn't on this PC"
    w = int(f.getlength(t)) + 16
    d.rounded_rectangle([1310, 134 + SY, 1310 + w, 156 + SY], radius=5, fill=(70, 16, 16), outline=RED)
    d.text((1318, 145 + SY), t, fill=(255, 140, 140), font=f, anchor="lm")
    note(a, (310, 720), "A section lit in Dry Run: it starts at the Start Point and stops before the Stop Point box, which does not run.", 15)
    return save(a, "D4-section-lit.png")


# ======================= D5 =======================
def d5():
    a = base(True)
    d = ImageDraw.Draw(a)
    x0, y0, x1, y1 = 258, 740, 1700, 1178
    d.rectangle([x0, y0, x1, y1], fill=PBG)
    d.line([(x0, y0), (x1, y0)], fill=(82, 82, 91), width=2)
    d.rectangle([x0, y0 + 1, x1, y0 + 34], fill=(46, 37, 20))
    d.text((x0 + 14, y0 + 18), "WOULD SEND", fill=AMBER, font=font(14, True), anchor="lm")
    d.text((x1 - 14, y0 + 18), "newest first", fill=(150, 150, 155), font=font(12), anchor="rm")
    rows = [
        ("14:03:21.900", "Play Sound alarm.wav", "ran"),
        ("14:03:21.412", "Key F5 press", "Button 2 → Condition (true)"),
        ("14:03:21.150", "vJoy 1 Button 7 press", "Button 2 → Condition (true)"),
        ("14:03:20.871", "vJoy 1 X Axis 0.50", "X Axis → Response Curve"),
        ("14:03:20.402", "Key F5 release", "Button 2 → Condition (false)"),
        ("14:03:20.380", "vJoy 1 Button 7 release", "Button 2 → Condition (false)"),
    ]
    y = y0 + 52
    for ts, what, why in rows:
        d.text((x0 + 14, y), ts, fill=(150, 150, 155), font=mono(13), anchor="lm")
        x = x0 + 14 + 120
        d.text((x, y), what, fill=(235, 235, 238), font=font(14, True), anchor="lm")
        x += int(font(14, True).getlength(what)) + 10
        if why == "ran":
            d.text((x, y), "·", fill=(150, 150, 155), font=font(14), anchor="lm")
            pill(d, (x + 14, y - 9), "ran", (24, 70, 44), GREEN, f=font(12, True), h=18, pad=8)
        else:
            d.text((x, y), "·", fill=(190, 190, 195), font=font(14), anchor="lm")
            x += 14
            for i, part in enumerate(why.split(" → ")):
                if i:
                    x += 6; d.text((x, y), "→", fill=(190, 190, 195), font=sym(13), anchor="lm"); x += 24
                d.text((x, y), part, fill=(190, 190, 195), font=font(14), anchor="lm")
                x += int(font(14).getlength(part)) + 2
        d.line([(x0 + 10, y + 16), (x1 - 10, y + 16)], fill=(36, 36, 40))
        y += 32
    d.line([(x0 + 10, y + 4), (x1 - 10, y + 4)], fill=MSEP)
    d.text((x0 + 14, y + 26), "Not in Dry Run: 1 script binding; 1 unfinished box", fill=(215, 215, 220), font=font(14), anchor="lm")
    return save(a, "D5-would-send.png")


# ======================= D6 =======================
def d6():
    a = base(False)
    a.paste(Image.new("RGB", (80, 32), MHL), (290, 0))
    d = ImageDraw.Draw(a)
    d.text((330, 16), "Options", fill=(245, 245, 248), font=font(14), anchor="mm")
    m = menu([("tick", "Switch the Map to the Control You Move", True), ("tick", "Auto-Adjust Items While Resizing", True),
              ("tick", "Show Unbound Items", True), ("sep",), ("sub", "Text Size"), ("pad", "Reset Text Sizes"), ("sep",),
              ("sub", "Leader Defaults"), ("sep",), ("sub", "Default Layout"), ("sub", "Dry Run")], hl="Dry Run", minw=300)
    mx, my = 296, 32
    a.paste(m, (mx, my))
    sm = menu([("tick", "Play Sounds and Speech", True), ("tick", "Run Commands", True), ("tick", "Send OSC", False)], minw=210)
    sx, sy = mx + m.width - 2, my + m.tops["Dry Run"] - 4
    a.paste(sm, (sx, sy))
    # hover note beside the first row
    t = ["In Dry Run, sound and speech boxes really play,", "so you can hear them. Off: they are only listed."]
    f = font(13)
    w = max(int(f.getlength(x)) for x in t) + 20
    nx, ny = sx + sm.width + 8, sy + 2
    d = ImageDraw.Draw(a)
    d.rectangle([nx, ny, nx + w, ny + 52], fill=(55, 55, 60), outline=MBORDER)
    for k, x in enumerate(t):
        d.text((nx + 10, ny + 15 + k * 20), x, fill=(225, 225, 228), font=f, anchor="lm")
    return save(a, "D6-options-dryrun.png")


ims = [d1(), d2(), d3(), d4(), d5(), d6()]
# contact sheet
tw = 980
sh = Image.new("RGB", (tw * 2 + 36, 3 * (int(tw * 0.62) + 44) + 20), (40, 40, 40))
d = ImageDraw.Draw(sh)
for i, im in enumerate(ims):
    k = tw / im.width
    t = im.resize((tw, int(im.height * k)), Image.LANCZOS)
    x, y = 12 + (i % 2) * (tw + 12), 12 + (i // 2) * (int(tw * 0.62) + 44)
    d.text((x, y), f"D{i + 1}", fill=(255, 255, 255), font=font(22, True))
    sh.paste(t, (x, y + 30))
sh.save(f"{OUT}/dryrun-sheet.png")
print("sheet", sh.size)
