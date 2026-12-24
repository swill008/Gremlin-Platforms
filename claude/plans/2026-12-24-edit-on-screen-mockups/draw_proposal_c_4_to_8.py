# Proposal C mock-ups: every box shows its values; a click edits a value in place.
# Drawn on the real snapshot today-1-editor.png (rows re-spaced, boxes grown).
from PIL import Image, ImageDraw, ImageFont
D = "E:/RustBuild/wt/act-stage2/claude/plans/2026-12-24-edit-on-screen-mockups/"
SNAP = Image.open(D + "today-1-editor.png").convert("RGB")
R = "C:/Windows/Fonts/segoeui.ttf"; B = "C:/Windows/Fonts/segoeuib.ttf"
F11 = ImageFont.truetype(R, 11); F12 = ImageFont.truetype(R, 12); F13 = ImageFont.truetype(R, 13)
FB12 = ImageFont.truetype(B, 12.5); F12B = ImageFont.truetype(B, 12)

CANVAS = (9, 9, 11); LANE = (17, 17, 19); BOX = (24, 24, 27); BORDER = (82, 82, 91)
TITLE = (244, 244, 245); VALUE = (212, 212, 216); NOTE = (161, 161, 170); ITEM = (228, 228, 231)
ACCENT = (62, 101, 255); RED = (220, 38, 38); CONN = (164, 164, 168); DOT = (161, 161, 170)
FIELD = (0, 0, 0); FIELD_BORDER = (51, 51, 51); POPUP = (24, 24, 27); POP_BORDER = (116, 116, 118)
CHIP = (39, 39, 42); STATUS_BG = (31, 31, 31)

# value line geometry calibrated on the snapshot's "vJoy 1 · Button 6" (cap top 523, box top 490)
VAL_BASE = 523 - 490 - F11.getbbox("vJoy 1 · Button 6", anchor="ls")[1]   # baseline offset in box
VAL_X = 926 - 910                                                          # text left in box
LINE = 16
GAP = 24

def layer(img, bbox, fn, S=4):
    x0, y0, x1, y1 = bbox
    L = Image.new("RGBA", ((x1 - x0) * S, (y1 - y0) * S), (0, 0, 0, 0))
    fn(ImageDraw.Draw(L), S, x0, y0)
    L = L.resize((x1 - x0, y1 - y0), Image.BOX)
    base = img.crop(bbox).convert("RGBA"); base.alpha_composite(L)
    img.paste(base.convert("RGB"), (x0, y0))

def rbox(img, x, y, w, h, r, fill, outline, width=1):
    def fn(d, S, x0, y0):
        X, Y = (x - x0) * S, (y - y0) * S
        d.rounded_rectangle([X, Y, X + w * S - 1, Y + h * S - 1], radius=r * S, fill=outline)
        k = width * S
        d.rounded_rectangle([X + k, Y + k, X + w * S - 1 - k, Y + h * S - 1 - k], radius=max(r * S - k, 0), fill=fill)
    layer(img, (x - 2, y - 2, x + w + 2, y + h + 2), fn)

def circle(img, cx, cy, r, fill):
    def fn(d, S, x0, y0):
        d.ellipse([(cx - r - x0) * S, (cy - r - y0) * S, (cx + r - x0) * S, (cy + r - y0) * S], fill=fill)
    layer(img, (int(cx - r) - 2, int(cy - r) - 2, int(cx + r) + 3, int(cy + r) + 3), fn)

def poly(img, pts, fill, outline=None):
    xs = [p[0] for p in pts]; ys = [p[1] for p in pts]
    def fn(d, S, x0, y0):
        d.polygon([((px - x0) * S, (py - y0) * S) for px, py in pts], fill=fill, outline=outline, width=S if outline else 0)
    layer(img, (int(min(xs)) - 3, int(min(ys)) - 3, int(max(xs)) + 4, int(max(ys)) + 4), fn)

def check(img, x, y, col):
    def fn(d, S, x0, y0):
        d.line([((x - x0) * S, (y + 4 - y0) * S), ((x + 3 - x0) * S, (y + 7 - y0) * S), ((x + 9 - x0) * S, (y - 1 - y0) * S)], fill=col, width=int(1.6 * S))
    layer(img, (x - 3, y - 4, x + 13, y + 11), fn)

def cursor(img, x, y):
    pts = [(0, 0), (0, 17), (4, 13), (7, 19.5), (9.6, 18.4), (6.8, 12.2), (12, 12)]
    poly(img, [(x + a, y + b) for a, b in pts], fill=(255, 255, 255), outline=(0, 0, 0))

def dotted(img, x0, x1, y, col=NOTE):
    for px in range(int(x0), int(x1), 2):
        img.putpixel((px, y), col)

# ---- the chart model: rows as the snapshot has them, with each action's values ----
V, N = "v", "n"
ROWS = [
    ("Send OSC", [[("Mixer", V, "target"), (" · ", N, None), ("192.168.1.20:9000", V, "ip")],
                  [("/mixer/fader1", V, "address")],
                  [("Input value", V, "kind"), (" · ", N, None), ("0.00", V, "min"), (" – ", N, None), ("1.00", V, "max")]]),
    ("Send OSC", [[("Mixer", V, "target"), (" · ", N, None), ("192.168.1.20:9000", V, "ip")],
                  [("/mixer/fader2", V, "address")],
                  [("Input value", V, "kind"), (" · ", N, None), ("0.00", V, "min"), (" – ", N, None), ("1.00", V, "max")]]),
    ("Send OSC", [[("Mixer", V, "target"), (" · ", N, None), ("192.168.1.20:9000", V, "ip")],
                  [("/mixer/fader3", V, "address")],
                  [("Input value", V, "kind"), (" · ", N, None), ("0.00", V, "min"), (" – ", N, None), ("1.00", V, "max")]]),
    ("Map to Logical Device", [[("Button 1 · Gear lever", V, "input")]]),
    ("Change Mode", [[("Switch", V, "how"), (" to ", N, None), ("Combat", V, "mode")]]),
    ("Map to vJoy", [[("vJoy 1", V, "device"), (" · ", N, None), ("Button 6", V, "button")]]),
]
AX, AW = 910, 160

def layout():
    tops = []; y = 90
    for _, lines in ROWS:
        h = 56 + LINE * (len(lines) - 1)
        tops.append((y, h)); y += h + GAP
    return tops

def base(selected=(0,), hover=None, status=None):
    """Build the chart: real lanes and row strips from the snapshot, action boxes grown to hold values.
    Returns the image and a dict of value spans: (row, key) -> (x0, x1, baseline)."""
    img = SNAP.copy()
    img.paste(CANVAS, (286, 50, 1700, 1178))
    tops = layout()
    last_bottom = tops[-1][0] + tops[-1][1]
    lane_bottom = last_bottom + 40                     # snapshot: 546 -> 586
    img.paste(SNAP.crop((286, 50, 1700, 90)), (286, 50))
    mid = SNAP.crop((286, 560, 1700, 561))
    for yy in range(90, lane_bottom - 16):
        img.paste(mid, (286, yy))
    img.paste(SNAP.crop((286, 570, 1700, 586)), (286, lane_bottom - 16))
    combat_top = lane_bottom + 24
    img.paste(SNAP.crop((286, 610, 1700, 826)), (286, combat_top))
    spans = {}
    d = ImageDraw.Draw(img)
    for k, ((title, lines), (yn, h)) in enumerate(zip(ROWS, tops)):
        yo = 90 + 80 * k
        img.paste(SNAP.crop((300, yo - 4, 903, yo + 60)), (300, yn - 4))
        sel = k in selected
        rbox(img, AX, yn, AW, h, 28, BOX, ACCENT if sel else BORDER, 2 if sel else 1)
        # the real title pixels from the snapshot's box
        img.paste(SNAP.crop((AX + 12, yo + 8, AX + 150, yo + 25)), (AX + 12, yn + 8))
        # connector end and dot
        d.rectangle([903, yn + 27, 906, yn + 28], fill=CONN)
        circle(img, 909.5, yn + 28, 3.8, DOT)
        for i, segs in enumerate(lines):
            bl = yn + VAL_BASE + LINE * i
            x = AX + VAL_X
            for text, kind, key in segs:
                w = F11.getlength(text)
                d.text((x, bl), text, font=F11, fill=VALUE if kind == V else NOTE, anchor="ls")
                if kind == V:
                    spans[(k, key)] = (x, x + w, bl)
                    if hover == k:
                        dotted(img, x, x + w, bl + 3)
                x += w
    if status is not None:
        d.rectangle([428, 1180, 1990, 1198], fill=STATUS_BG)
        d.text((429, 1186 - F11.getbbox("L", anchor="ls")[1]), status, font=F11, fill=VALUE, anchor="ls")
    # proposal tag, bottom right of the canvas
    tw = F12.getlength("Proposal C")
    rbox(img, 1688 - int(tw) - 20, 1144, int(tw) + 20, 24, 6, CHIP, BORDER)
    d.text((1688 - tw - 10, 1160), "Proposal C", font=F12, fill=NOTE, anchor="ls")
    return img, spans, tops, combat_top

def note(img, x, y, lines, width_hint=None, lead=None):
    """Grey explanation text on the empty canvas; lead = (x, y) of the thing it explains."""
    d = ImageDraw.Draw(img)
    for i, (t, bold) in enumerate(lines):
        d.text((x, y + 18 * i), t, font=F12B if bold else F12, fill=ITEM if bold else NOTE, anchor="ls")
    if lead:
        d.line([lead, (x - 8, y - 4)], fill=(90, 90, 98), width=1)
        circle(img, lead[0], lead[1], 2, (120, 120, 128))

def popup_list(img, x, y, rows, w, row_h=24, highlight=None, current=None, sep_before=None):
    """A drop list: rows of (text, note, note_colour)."""
    h = 6 + row_h * len(rows) + (9 if sep_before is not None else 0) + 6
    # soft shadow
    shadow = Image.new("RGBA", (w + 16, h + 16), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle([8, 10, w + 8, h + 10], radius=6, fill=(0, 0, 0, 150))
    from PIL import ImageFilter
    shadow = shadow.filter(ImageFilter.GaussianBlur(5))
    basecrop = img.crop((x - 8, y - 8, x + w + 8, y + h + 8)).convert("RGBA"); basecrop.alpha_composite(shadow)
    img.paste(basecrop.convert("RGB"), (x - 8, y - 8))
    rbox(img, x, y, w, h, 4, POPUP, POP_BORDER, 1)
    d = ImageDraw.Draw(img)
    yy = y + 6
    for i, (text, nt, ncol) in enumerate(rows):
        if sep_before is not None and i == sep_before:
            d.line([(x + 8, yy + 4), (x + w - 9, yy + 4)], fill=BORDER); yy += 9
        if i == highlight:
            rbox(img, x + 4, yy, w - 8, row_h, 3, ACCENT, ACCENT, 1)
        col = (255, 255, 255) if i == highlight else ITEM
        if i == current:
            check(img, x + 11, yy + 8, (255, 255, 255) if i == highlight else ACCENT)
        d.text((x + 30, yy + 16), text, font=F12, fill=col, anchor="ls")
        if nt:
            d.text((x + 30 + F12.getlength(text) + 10, yy + 16), nt, font=F11,
                   fill=(255, 255, 255) if i == highlight else ncol, anchor="ls")
        yy += row_h
    return h

def open_value(img, span):
    """The clicked value: framed in accent while its editor is open."""
    x0, x1, bl = span
    rbox(img, int(x0) - 4, bl - 12, int(x1 - x0) + 9, 17, 3, (31, 36, 58), ACCENT, 1)
    return

def redraw_text(img, span, text, col=TITLE):
    x0, x1, bl = span
    ImageDraw.Draw(img).text((x0, bl), text, font=F11, fill=col, anchor="ls")

# ---------------- C-4: every box shows its values ----------------
img, sp, tops, ctop = base(selected=(0,), hover=0)
x0, x1, bl = sp[(0, "max")]
cursor(img, int((x0 + x1) / 2), bl + 2)
NX = 1150
note(img, NX, tops[0][0] + 16, [("Each box shows its main values as text.", True),
                                ("Hover a box: a thin dotted line marks each value you can click.", False),
                                ("Mixer's address belongs to the target: changing it here changes every box that sends to Mixer.", False)],
     lead=(1074, tops[0][0] + 30))
note(img, NX, tops[1][0] + 40, [("Click a value to change it right where it is.", True),
                                ("A list for a choice, a number field for a number, a text field for text.", False),
                                ("Enter keeps it, Esc cancels. Each change is one Undo step.", False)])
note(img, NX, tops[3][0] + 22, [("Map to Logical Device: the logical input it drives.", False)], lead=(1074, tops[3][0] + 40))
note(img, NX, tops[4][0] + 22, [("Change Mode: how it changes (Switch) and the mode (Combat).", False)], lead=(1074, tops[4][0] + 40))
note(img, NX, tops[5][0] + 22, [("Map to vJoy: the vJoy device and its button.", False)], lead=(1074, tops[5][0] + 40))
note(img, NX, ctop + 40, [("The cost: boxes grow by one or two lines, so the chart gets taller.", True),
                          ("With these six bindings, Mode Combat starts 96 px lower than today.", False)])
img.save(D + "proposal-C-4-every-box-shows-its-values.png")

# ---------------- C-5: pick from a list (vJoy button) ----------------
img, sp, tops, ctop = base(selected=(5,), status="Editing: Map to vJoy · Button (Enter keeps it, Esc cancels; one Undo step)")
s = sp[(5, "button")]
open_value(img, s); redraw_text(img, s, "Button 6")
rows = [("Button %d" % n, None, None) for n in range(1, 9)]
rows[1] = ("Button 2", "used by Test Stick · Button 3", RED)
lx, ly = int(s[0]) - 8, s[2] + 8
popup_list(img, lx, ly, rows, 250, highlight=5, current=5)
note(img, 1236, tops[5][0] + 22, [("A click on \u201cButton 6\u201d opens the list right at the value.", True),
                                ("Type a number or use \u2191 \u2193 to move; Enter keeps it, Esc cancels.", False),
                                ("A button another binding uses says so, in red, before you pick it.", False),
                                ("The pick is one Undo step.", False)], lead=(int(s[1]) + 8, s[2] - 4))
img.save(D + "proposal-C-5-pick-from-a-list.png")

# ---------------- C-6: a number (Send OSC's Max) ----------------
img, sp, tops, ctop = base(selected=(0,), status="Editing: Send OSC · Max (Enter keeps it, Esc cancels; one Undo step)")
x0, x1, bl = sp[(0, "max")]
fx, fw = int(x0) - 4, 34
rbox(img, fx, bl - 13, fw, 18, 2, FIELD, ACCENT, 1)
d = ImageDraw.Draw(img)
d.text((x0, bl), "1.00", font=F11, fill=TITLE, anchor="ls")
cx = int(x0 + F11.getlength("1.00")) + 1
d.line([(cx, bl - 10), (cx, bl + 2)], fill=TITLE, width=1)
tip = "\u2191 \u2193 to change by 0.1"
tw = int(F11.getlength(tip))
tx, ty = fx - 20, bl + 9
rbox(img, tx, ty, tw + 16, 20, 3, CHIP, BORDER, 1)
d.text((tx + 8, ty + 14), tip, font=F11, fill=VALUE, anchor="ls")
note(img, NX, tops[0][0] + 16, [("A click on a number opens a number field in its place.", True),
                                ("The caret is in the field; type a new number, or use \u2191 \u2193.", False),
                                ("The step is the setting's own (Send OSC's Min and Max step 0.1).", False),
                                ("Enter keeps it, Esc cancels; one Undo step.", False)], lead=(1074, tops[0][0] + 74))
img.save(D + "proposal-C-6-a-number.png")

# ---------------- C-7: a mode ----------------
img, sp, tops, ctop = base(selected=(4,), status="Editing: Change Mode · Mode (Enter keeps it, Esc cancels; one Undo step)")
s = sp[(4, "mode")]
open_value(img, s); redraw_text(img, s, "Combat")
lx, ly = int(s[0]) - 8, s[2] + 8
rows = [("Default", None, None), ("Combat", None, None), ("New Mode\u2026", None, None)]
h = popup_list(img, lx, ly, rows, 170, highlight=2, current=1, sep_before=2)
cursor(img, lx + 128, ly + 6 + 24 * 2 + 9 + 9)
note(img, NX, tops[4][0] + 22, [("A click on \u201cCombat\u201d lists the profile's modes.", True),
                                ("The tick marks the mode the box changes to now.", False),
                                ("\u201cNew Mode\u2026\u201d asks for a name right in this list; Enter makes", False),
                                ("the mode and picks it for this box, as one Undo step.", False)], lead=(1074, tops[4][0] + 40))
img.save(D + "proposal-C-7-a-mode.png")

# ---------------- C-8: the menu for big jobs ----------------
img, sp, tops, ctop = base(selected=(0, 1, 2), status="Selected: 3 boxes (Send OSC)")
mx, my = 1030, tops[1][0] + 30
items = [("Edit Settings of 3 Boxes\u2026", None, None), ("Copy", None, None), ("Delete", None, None)]
popup_list(img, mx, my, items, 220, row_h=26, highlight=0, sep_before=1)
cursor(img, mx - 2, my - 3)
note(img, 1290, my + 14, [("Right-click with several boxes selected:", True),
                          ("\u201cEdit Settings of 3 Boxes\u2026\u201d opens one settings window for all three.", False),
                          ("A field where they differ shows (mixed) and stays as it is", False),
                          ("unless you change it. OK is one Undo step.", False),
                          ("Single values still change right on the box.", False)])
img.save(D + "proposal-C-8-the-menu-for-big-jobs.png")
print("tops", tops, "combat", ctop)
