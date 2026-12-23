"""T24 variant: the list with an unplugged device that still has ticks, greyed with a chip.
Mock-ups on the user's real Trace tab screenshot (T8, T10): the left list made wider so every
name shows, a drag edge, a fold button, a scroll bar in its own lane, and the headings' notes moved
into tool tips. Two pictures: the list open, and the list folded to the side.
Run: python -I mock_trace.py <trace-screenshot> <open.png> <folded.png>"""
import sys

from PIL import Image, ImageDraw, ImageFont

SRC, OUT_OPEN, OUT_FOLD = sys.argv[1], sys.argv[2], None
src = Image.open(SRC).convert("RGB")
W, H = src.size

PANEL = (24, 24, 26)
BORDER = (64, 63, 68)
TEXT = (232, 232, 236)
STRONG = (246, 246, 248)
MUTED = (150, 150, 158)
LINE = (44, 44, 48)
BG = (0, 0, 0)
BLUE = (98, 130, 255)
TIP_BG = (45, 45, 48)
ORANGE = (251, 191, 36)
TRACK = (36, 36, 40)
THUMB = (110, 110, 118)

F = "C:/Windows/Fonts/"
f19 = ImageFont.truetype(F + "segoeui.ttf", 19)
f19b = ImageFont.truetype(F + "seguisb.ttf", 19)
f16 = ImageFont.truetype(F + "segoeui.ttf", 16)
f15 = ImageFont.truetype(F + "segoeui.ttf", 15)
f14 = ImageFont.truetype(F + "segoeui.ttf", 14)
f17 = ImageFont.truetype(F + "segoeui.ttf", 17)
fmark = ImageFont.truetype(F + "seguisb.ttf", 15)

PX0, PY0, PY1 = 21, 169, 1453        # the left panel box (x from, y top, y bottom)
RX0, RX1, RY0, RY1 = 415, 1979, 165, 1456  # the trace view and its status bar
GAP = 11
OLD_W = 404 - PX0                    # the panel's width today

# The list's rows: (kind, text, count, note for the tool tip).
# kinds: dev (bold, arrow), oos (small sub row), top, group (bold top row), sub, sep
ROWS = [
    ("dev", "VKBsim Gladiator EVO OT L", "0 of 137", None),
    ("oos", "Out-of-step check", None, "Stick vs vJoy, every 1 s"),
    ("dev", "VKBsim Gladiator EVO R", "0 of 137", None),
    ("oos", "Out-of-step check", None, "Stick vs vJoy, every 1 s"),
    ("dev", "VKBSim NXT  SEM THQ FSM.GA", "0 of 131", None),
    ("oos", "Out-of-step check", None, "Stick vs vJoy, every 1 s"),
    ("udev", "Unnamed device", "all", None),
    ("uoos", "Out-of-step check", None, None),
    ("sep", "", None, None),
    ("top", "HidHide", None, "Calls, changes, sticks not hidden"),
    ("top", "Screen Saver Mode", None, "Listening, countdown, holds, scans"),
    ("top", "Window", None, "Shown, hidden, tray, pages, display and sleep"),
    ("group", "OSC", "0 of 5", None),
    ("sub", "Receive", None, None),
    ("sub", "Inputs", None, None),
    ("sub", "Output", None, None),
    ("sub", "Feedback", None, None),
    ("sub", "Setup and files", None, None),
    ("top", "Timing", None, "Waits, actions, end to end, stalls"),
    ("group", "Response Times", "0 of 9", None),
    ("sub", "Device maps", None, None),
    ("sub", "Windows and pages", None, None),
    ("sub", "Profiles and files", None, None),
    ("sub", "Devices", None, None),
    ("sub", "Device answers per build", None, None),
    ("sub", "Lists and cards", None, None),
    ("sub", "Live Log", None, "Read and draw"),
    ("sub", "Calls per window open", None, None),
    ("sub", "Startup", None, None),
    ("group", "Memory", "0 of 4", None),
    ("sub", "Process", None, None),
    ("sub", "Windows", None, None),
    ("sub", "Breakdown", None, None),
    ("sub", "QML objects", None, None),
    ("group", "Qt categories", "0 of 2", None),
    ("sub", "Memory", None, None),
    ("sub", "Speed", None, None),
    ("top", "API", None, None),
    ("top", "Redraws", None, None),
    ("top", "Path", None, None),
    ("top", "User actions", None, None),
    ("top", "System", None, None),
    ("top", "Plugin activity", None, None),
    ("top", "Files", None, None),
]
PITCH, SEP_H = 31.2, 12
LIST_TOP, LIST_BOTTOM = 210, 1258     # the rows' area (the OSC test mode area is below)
LANE = 16                             # the scroll bar's own lane
X_TOP_BOX, X_SUB_BOX = 12, 38         # tick box x inside the panel
X_DEV_ARROW, X_DEV_BOX = 15, 34

probe = ImageDraw.Draw(Image.new("RGB", (10, 10)))


def row_font(kind):
    return {"dev": f19b, "udev": f19b, "group": f19b, "oos": f16, "uoos": f16}.get(kind, f19)


def text_x(kind):
    return {"dev": X_DEV_BOX + 26, "udev": X_DEV_BOX + 26, "oos": X_SUB_BOX + 26, "uoos": X_SUB_BOX + 26,
            "sub": X_SUB_BOX + 26}.get(kind, X_TOP_BOX + 26)


# The default width: every name in full, its count, the lane and margins.
need = 0
for kind, text, count, _ in ROWS:
    if kind == "sep":
        continue
    w = text_x(kind) + probe.textlength(text, font=row_font(kind))
    if count:
        w += 24 + probe.textlength(count, font=f15)
    need = max(need, w)
NEW_W = int(need + 14 + LANE + 6)


def box(d, x, y, size=17):
    d.rounded_rectangle((x, y, x + size, y + size), radius=3, outline=(138, 138, 146), width=2, fill=PANEL)


def ticked_box(d, x, y, size=17):
    d.rounded_rectangle((x, y, x + size, y + size), radius=3, fill=BLUE)
    d.line((x + 4, y + 9, x + 7, y + 12, x + 13, y + 5), fill=(255, 255, 255), width=2, joint="curve")


GREY = (120, 120, 128)
CHIP_BG = (52, 46, 30)
CHIP_FG = (232, 196, 110)


def arrow_right(d, x, y, colour=MUTED):
    d.polygon([(x - 4, y - 6), (x + 5, y), (x - 4, y + 6)], fill=colour)


def marker(d, n, x, y):
    r = 11
    d.ellipse((x - r, y - r, x + r, y + r), fill=ORANGE)
    t = str(n)
    tw = d.textlength(t, font=fmark)
    d.text((x - tw / 2, y - 10), t, font=fmark, fill=(0, 0, 0))


def draw_open():
    out = src.copy()
    d = ImageDraw.Draw(out)
    delta = NEW_W - OLD_W
    # Move the trace view right by delta (its right edge stays where it is).
    body = src.crop((RX0, RY0, RX1 - 9 - delta, RY1))
    edge = src.crop((RX1 - 9, RY0, RX1, RY1))
    d.rectangle((PX0, RY0, RX1, RY1), fill=BG)
    out.paste(body, (RX0 + delta, RY0))
    out.paste(edge, (RX1 - 9, RY0))
    x0, x1 = PX0, PX0 + NEW_W
    d.rectangle((x0, PY0, x1, PY1), fill=PANEL, outline=BORDER)
    # Heading with the fold button.
    d.text((x0 + 11, PY0 + 12), "CONTROLS TO TRACE", font=f14, fill=MUTED)
    fb = (x1 - 34, PY0 + 7, x1 - 8, PY0 + 31)
    d.rounded_rectangle(fb, radius=4, fill=(44, 44, 49))
    cx, cy = (fb[0] + fb[2]) / 2, (fb[1] + fb[3]) / 2
    d.polygon([(cx + 4, cy - 6), (cx - 5, cy), (cx + 4, cy + 6)], fill=TEXT)
    marks = [(1, fb[0] - 16, cy)]
    # Rows, clipped to the list area; the lane stays clear.
    list_img = Image.new("RGB", (NEW_W - 2, LIST_BOTTOM - LIST_TOP), PANEL)
    ld = ImageDraw.Draw(list_img)
    y = 0.0
    hover = None
    total_h = 0.0
    for kind, text, count, note in ROWS:
        total_h += SEP_H if kind == "sep" else PITCH
    for kind, text, count, note in ROWS:
        if kind == "sep":
            ld.line((6, y + SEP_H / 2, NEW_W - LANE - 10, y + SEP_H / 2), fill=LINE)
            y += SEP_H
            continue
        cyr = y + PITCH / 2
        if cyr > list_img.height + PITCH:
            break
        font = row_font(kind)
        if kind == "udev":
            arrow_right(ld, X_DEV_ARROW, cyr, GREY)
            ticked_box(ld, X_DEV_BOX, cyr - 9)
            ld.rectangle((1, y + 1, NEW_W - LANE - 6, y + PITCH - 1), fill=(34, 34, 38))
            ticked_box(ld, X_DEV_BOX, cyr - 9)
            arrow_right(ld, X_DEV_ARROW, cyr, GREY)
            hover = (text_x(kind) + ld.textlength(text, font=font), LIST_TOP + cyr)
            udev_y = LIST_TOP + cyr
        elif kind == "uoos":
            ticked_box(ld, X_SUB_BOX, cyr - 9)
        elif kind == "dev":
            arrow_right(ld, X_DEV_ARROW, cyr)
            box(ld, X_DEV_BOX, cyr - 9)
        elif kind in ("oos", "sub"):
            box(ld, X_SUB_BOX, cyr - 9)
        else:
            box(ld, X_TOP_BOX, cyr - 9)
        if False:
            ld.rectangle((1, y + 1, NEW_W - LANE - 6, y + PITCH - 1), fill=(34, 34, 38))
            box(ld, X_TOP_BOX, cyr - 9)
            hover = (text_x(kind) + ld.textlength(text, font=font), LIST_TOP + cyr)
        colour = STRONG if kind in ("dev", "group") else TEXT
        if kind in ("udev", "uoos"):
            colour = GREY
        ld.text((text_x(kind), cyr - (11 if kind in ("oos", "uoos") else 13)), text, font=font, fill=colour)
        if kind == "udev":
            chip = "not plugged in"
            cx0 = text_x(kind) + ld.textlength(text, font=font) + 10
            cw = ld.textlength(chip, font=f14) + 14
            ld.rounded_rectangle((cx0, cyr - 11, cx0 + cw, cyr + 11), radius=10, fill=CHIP_BG)
            ld.text((cx0 + 7, cyr - 9), chip, font=f14, fill=CHIP_FG)
            hover = (cx0 + cw, LIST_TOP + cyr)
        if count:
            tw = ld.textlength(count, font=f15)
            ld.text((NEW_W - LANE - 14 - tw, cyr - 10), count, font=f15, fill=GREY if kind == "udev" else MUTED)
        y += PITCH
    out.paste(list_img, (x0 + 1, LIST_TOP))
    # The scroll bar's own lane: a track and a thumb (the part of the list in view).
    lx0, lx1 = x1 - LANE - 2, x1 - 4
    d.rectangle((lx0 - 1, LIST_TOP, lx0 - 1, LIST_BOTTOM), fill=LINE)
    d.rounded_rectangle((lx0 + 2, LIST_TOP + 2, lx1, LIST_BOTTOM - 2), radius=5, fill=TRACK)
    view = (LIST_BOTTOM - LIST_TOP) / total_h
    th = (LIST_BOTTOM - LIST_TOP - 4) * view
    d.rounded_rectangle((lx0 + 3, LIST_TOP + 3, lx1 - 1, LIST_TOP + 3 + th), radius=5, fill=THUMB)
    marks.append((3, x1 + GAP / 2, LIST_TOP + th - 30))
    # The OSC area and the note below the list, rewrapped to the new width.
    d.line((x0 + 1, LIST_BOTTOM + 3, x1 - 1, LIST_BOTTOM + 3), fill=LINE)
    d.text((x0 + 11, LIST_BOTTOM + 14), "OSC", font=f14, fill=MUTED)
    sw = src.crop((36, 1300, 92, 1333))
    out.paste(sw, (x0 + 15, LIST_BOTTOM + 40))
    d.text((x0 + 82, LIST_BOTTOM + 44), "OSC test mode", font=f19, fill=TEXT)
    note = ("The program remembers your ticks. Tracing starts off each time the program starts unless "
            "Keep tracing on after a restart is ticked. Every trace also records devices being plugged in "
            "or unplugged, Run and Stop, and HidHide changes. OSC is followed only for the OSC areas that "
            "are ticked.")
    words, lines, cur = note.split(), [], ""
    for w_ in words:
        t = (cur + " " + w_).strip()
        if d.textlength(t, font=f15) > NEW_W - 24:
            lines.append(cur)
            cur = w_
        else:
            cur = t
    lines.append(cur)
    for i, ln in enumerate(lines):
        d.text((x0 + 11, LIST_BOTTOM + 92 + i * 19), ln, font=f15, fill=MUTED)
    # The drag edge between the list and the trace view.
    gx = x1 + GAP / 2 + 0.5
    d.line((gx, PY0 + 4, gx, PY1 - 4), fill=(70, 70, 78), width=2)
    gy = (PY0 + PY1) / 2
    d.rounded_rectangle((gx - 4, gy - 26, gx + 4, gy + 26), radius=3, fill=(90, 90, 98))
    for k in (-14, -5, 4, 13):
        d.ellipse((gx - 1.5, gy + k - 1.5, gx + 1.5, gy + k + 1.5), fill=(30, 30, 34))
    # Resize pointer beside it.
    px_, py_ = gx, gy + 44
    d.line((px_ - 12, py_, px_ + 12, py_), fill=(255, 255, 255), width=3)
    d.polygon([(px_ - 16, py_), (px_ - 9, py_ - 6), (px_ - 9, py_ + 6)], fill=(255, 255, 255))
    d.polygon([(px_ + 16, py_), (px_ + 9, py_ - 6), (px_ + 9, py_ + 6)], fill=(255, 255, 255))
    marks.append((2, gx, gy - 48))
    # Tool tip on the hovered heading.
    if hover:
        hx, hy = hover
        hx = x0 + 1 + hx
        mx, my = int(hx + 12), int(hy - 4)
        d.polygon([(mx, my), (mx, my + 22), (mx + 6, my + 16), (mx + 11, my + 25), (mx + 14, my + 23),
                   (mx + 9, my + 14), (mx + 16, my + 14)], fill=(255, 255, 255), outline=(0, 0, 0))
        tip = "Not plugged in. Last seen 2026-12-16 17:25. Clear its checkboxes to remove it from the list."
        tw = d.textlength(tip, font=f17)
        bx0, by0 = mx + 18, my + 24
        d.rectangle((bx0, by0, bx0 + tw + 20, by0 + 32), fill=TIP_BG, outline=BORDER)
        d.text((bx0 + 10, by0 + 5), tip, font=f17, fill=TEXT)
        marks.append((4, x0 - 10 + 0, hy))
        marks[:] = [m for m in marks if m[0] == 4]
        marks[0] = (1, x0 - 10, hy)
    for m in marks:
        marker(d, *m)
    out.save(OUT_OPEN)
    return NEW_W


def draw_folded():
    out = src.copy()
    d = ImageDraw.Draw(out)
    strip = 40
    new_rx0 = PX0 + strip + GAP
    d.rectangle((PX0, RY0, RX1, RY1), fill=BG)
    body = src.crop((RX0, RY0, RX1 - 9, RY1))
    out.paste(body, (new_rx0, RY0))
    # Widen the view to the window's edge by repeating an empty strip of its right end.
    filler = src.crop((RX1 - 80, RY0, RX1 - 9, RY1))
    x = new_rx0 + body.width
    while x < RX1 - 9:
        out.paste(filler, (x, RY0))
        x += filler.width
    out.paste(src.crop((RX1 - 9, RY0, RX1, RY1)), (RX1 - 9, RY0))
    # The folded list: a narrow strip with the unfold button and its name written upwards.
    x0, x1 = PX0, PX0 + strip
    d.rectangle((x0, PY0, x1, PY1), fill=PANEL, outline=BORDER)
    fb = (x0 + 7, PY0 + 7, x1 - 7, PY0 + 33)
    d.rounded_rectangle(fb, radius=4, fill=(44, 44, 49))
    cx, cy = (fb[0] + fb[2]) / 2, (fb[1] + fb[3]) / 2
    d.polygon([(cx - 4, cy - 6), (cx + 5, cy), (cx - 4, cy + 6)], fill=TEXT)
    label = "CONTROLS TO TRACE"
    tw = int(d.textlength(label, font=f14)) + 4
    tmp = Image.new("RGB", (tw, 20), PANEL)
    ImageDraw.Draw(tmp).text((2, 1), label, font=f14, fill=MUTED)
    tmp = tmp.rotate(90, expand=True)
    out.paste(tmp, (int(x0 + strip / 2 - 10), PY0 + 48))
    marker(d, 1, x0 - 10, cy)
    out.save(OUT_FOLD)


w = draw_open()
print("default width", w, "was", OLD_W)
