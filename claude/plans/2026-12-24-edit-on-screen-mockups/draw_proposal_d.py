# Proposal D mock-ups: the Mode and Claim gates drawn once per lane (D-1, D-2) and the
# shared Mode and Claim boxes (D-3, D-4). Drawn on the real snapshot today-1-editor.png;
# the control and output boxes are the snapshot's own pixels and stay where they are.
# Uses the helper part of draw_proposal_c_4_to_8.py (no C picture is redrawn).
D = "E:/RustBuild/wt/act-stage2/claude/plans/2026-12-24-edit-on-screen-mockups/"
with open(D + "draw_proposal_c_4_to_8.py", encoding="utf-8") as f:
    exec(f.read().split("# ---------------- C-4")[0])
import math

# Colours sampled from the snapshot (they are qml/Style.qml's dark tokens).
LANE_BG = (17, 17, 19)        # bgPage: the lanes
GATE_FILL = (9, 9, 11)        # the gates' fill
DASH = (82, 82, 91)           # lineStrong: the gates' dashed outline (4 on, 3 off)
CONN = (164, 164, 168)        # connection lines, 2 px
DOT = (161, 161, 170)         # connection points
FG_STRONG = (244, 244, 245)   # gate and box titles (Segoe UI Bold 13)
FG_SOFT = (212, 212, 216)     # gate second line (Segoe UI 11)
FG_MUTED = (161, 161, 170)
FG = (228, 228, 231)
BG_CARD = (24, 24, 27)
BG_RAISED = (39, 39, 42)      # control boxes; menuBg
ACCENT = (62, 101, 255)
MENU_BG, MENU_LINE, MENU_DIV, MENU_HOVER = (39, 39, 42), (82, 82, 91), (63, 63, 70), (47, 75, 107)
STATUS_BG = (31, 31, 31)
F13B = ImageFont.truetype(B, 13)
F15 = ImageFont.truetype(R, 15)
F13 = ImageFont.truetype(R, 13)
F14 = ImageFont.truetype(R, 14)
SYM = ImageFont.truetype("C:/Windows/Fonts/seguisym.ttf", 14)   # the tick (Qt falls back to it)

ROWS = 6
def yc(k):
    """A row's line centre: the snapshot's lines are the two pixel rows 117-118 (+80 a row)."""
    return 117.5 + 80 * k


def captext(d, x, captop, s, font, fill):
    d.text((x, captop - font.getbbox("H")[1]), s, font=font, fill=fill)
    return font.getlength(s)


def start():
    img = SNAP.copy()
    # As in draw_proposals.py: today-1 was taken before Change Mode was set to Combat.
    d = ImageDraw.Draw(img)
    d.rectangle((924, 440, 1010, 455), fill=BG_CARD)
    captext(d, 926, 443, "Combat", F11, FG_SOFT)
    return img


def deselect(img):
    """Takes the blue selection off Send OSC 1 (its row gets Send OSC 2's unselected look)."""
    img.paste(SNAP.crop((906, 166, 1074, 230)), (906, 86))


def clear(img, y0, y1):
    """Paints the gates and the lines between them over with the lane's own background."""
    ImageDraw.Draw(img).rectangle((475, y0, 904, y1), fill=LANE_BG)


def hline(img, x0, x1, k, col=CONN):
    y = int(yc(k) - 0.5)
    ImageDraw.Draw(img).rectangle((x0, y, x1, y + 1), fill=col)


def dot(img, cx, k, col=DOT, r=3.8):
    circle(img, cx, yc(k), r, col)


def dashed_rrect(img, x0, y0, x1, y1, r, fill=GATE_FILL, col=DASH, on=4, off=3):
    """A box with the gates' look: fill, 1 px outline dashed 4 on / 3 off. x1, y1 are edges."""
    def fn(d, S, bx, by):
        X0, Y0, X1, Y1 = (x0 - bx) * S, (y0 - by) * S, (x1 - bx) * S - 1, (y1 - by) * S - 1
        d.rounded_rectangle([X0, Y0, X1, Y1], radius=r * S, fill=fill)
        # the outline's path, through the border pixels' centres
        ax0, ay0, ax1, ay1 = x0 + 0.5, y0 + 0.5, x1 - 0.5, y1 - 0.5
        rr = r - 0.5
        pts = []
        def seg(p, q, n):
            for i in range(n):
                t = i / n
                pts.append((p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t))
        def arc(cx, cy, a0, a1):
            n = 24
            for i in range(n):
                a = math.radians(a0 + (a1 - a0) * i / n)
                pts.append((cx + rr * math.cos(a), cy + rr * math.sin(a)))
        seg((ax0 + rr, ay0), (ax1 - rr, ay0), int((ax1 - ax0) * 4))
        arc(ax1 - rr, ay0 + rr, -90, 0)
        seg((ax1, ay0 + rr), (ax1, ay1 - rr), int((ay1 - ay0) * 4))
        arc(ax1 - rr, ay1 - rr, 0, 90)
        seg((ax1 - rr, ay1), (ax0 + rr, ay1), int((ax1 - ax0) * 4))
        arc(ax0 + rr, ay1 - rr, 90, 180)
        seg((ax0, ay1 - rr), (ax0, ay0 + rr), int((ay1 - ay0) * 4))
        arc(ax0 + rr, ay0 + rr, 180, 270)
        pts.append(pts[0])
        s = 0.0
        for p, q in zip(pts, pts[1:]):
            L = math.hypot(q[0] - p[0], q[1] - p[1])
            if (s % (on + off)) < on:
                d.line([((p[0] - bx) * S, (p[1] - by) * S), ((q[0] - bx) * S, (q[1] - by) * S)], fill=col, width=S)
            s += L
    layer(img, (x0 - 2, y0 - 2, x1 + 2, y1 + 2), fn)


def baseline(captop, font=F13B):
    """The baseline of text drawn by captext with its capital top at captop."""
    return captop - font.getbbox("H")[1] + font.getmetrics()[0]


def title_and_state(d, x, captop, title, rest):
    """'Mode: Default · active': the gate's title (Bold 13) and, on its baseline, its state (11)."""
    x += captext(d, x, captop, title, F13B, FG_STRONG)
    d.text((x, baseline(captop)), rest, font=F11, fill=FG_SOFT, anchor="ls")


def gate_label(d, cx, captop, title, rest):
    """The same, centred on cx."""
    w = F13B.getlength(title) + F11.getlength(rest)
    title_and_state(d, cx - w / 2, captop, title, rest)
    return cx - w / 2, cx + w / 2


def tag(img, s="Proposal D"):
    """The grey proposal tag, bottom right of the chart (as in the C pictures)."""
    tw = F12.getlength(s)
    rbox(img, 1688 - int(tw) - 20, 1144, int(tw) + 20, 24, 6, CHIP, BORDER)
    ImageDraw.Draw(img).text((1688 - tw - 10, 1160), s, font=F12, fill=NOTE, anchor="ls")


def tooltip(img, x, y, s):
    """The program's tooltip (theme/GremlinStyle/ToolTip.qml): menu surface, menu text, 8 px padding."""
    from PIL import ImageFilter
    w = int(F12.getlength(s)) + 16
    shadow = Image.new("RGBA", (w + 16, 44), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle([8, 10, w + 8, 38], radius=6, fill=(0, 0, 0, 140))
    shadow = shadow.filter(ImageFilter.GaussianBlur(4))
    under = img.crop((x - 8, y - 8, x + w + 8, y + 36)).convert("RGBA"); under.alpha_composite(shadow)
    img.paste(under.convert("RGB"), (x - 8, y - 8))
    rbox(img, x, y, w, 28, 6, MENU_BG, MENU_LINE, 1)
    ImageDraw.Draw(img).text((x + 8, y + 18), s, font=F12, fill=FG, anchor="ls")
    return w


# ---------------- D-1: the gates drawn once per lane, as two bars ----------------
MODE_X, CLAIM_X = 590, 790     # the centres of today's Mode and Claim gates
BAR_W, BAR_TOP, BAR_BOT = 28, 85, 552
LABEL_CAP = 68


def once_per_lane():
    img = start()
    clear(img, 80, 556)
    d = ImageDraw.Draw(img)
    for cx in (MODE_X, CLAIM_X):
        dashed_rrect(img, cx - BAR_W // 2, BAR_TOP, cx + BAR_W // 2, BAR_BOT, 8)
    gate_label(d, MODE_X, LABEL_CAP, "Mode: Default", " · active")
    gate_label(d, CLAIM_X, LABEL_CAP, "Claim", " · claimed: T.16000M")
    for k in range(ROWS):
        hline(img, 474, 905, k)
        dot(img, MODE_X, k)
        dot(img, CLAIM_X, k)
    tag(img)
    return img


img = once_per_lane()
note(img, 1150, 112, [("View \u203a Gates: once per lane.", True),
                      ("Each row's line passes through; the bars are drawn, not boxes.", False)])
img.save(D + "proposal-D-1-gates-once-per-lane.png")


# ---------------- D-2: the same, with View › Gates open ----------------
def menu(img, x, y, rows, hot=()):
    """A menu in the program's style (theme/Gremlin/Menus): menuBg, a 1 px menuLine border,
    radius 6, 4 px padding, 24 px rows of 13 px text, shortcuts in 12 px fgMuted, a check
    column of 18 px at the right with an accent tick, a submenu's arrow, separators 7 px.
    rows: (text, hint, kind, checked) with kind '' / 'check' / 'sub', or None for a separator."""
    def row_w(r):
        t, hint, kind, _ = r
        tick = 18 if kind == "check" else 0
        right = (F12.getlength(hint) if hint else 0) + (F14.getlength("\u203a") if kind == "sub" else 0) + tick
        return F13.getlength(t) + (right + 24 if right > 0 else 12) + 10 + 8
    w = int(max(160, max(row_w(r) for r in rows if r))) + 8
    h = 8 + sum(24 if r else 7 for r in rows)
    rbox(img, x, y, w, h, 6, MENU_BG, MENU_LINE, 1)
    d = ImageDraw.Draw(img)
    yy = y + 4
    out = {}
    for i, r in enumerate(rows):
        if r is None:
            d.line([(x + 4 + 6, yy + 3), (x + w - 4 - 7, yy + 3)], fill=MENU_DIV)
            yy += 7
            continue
        t, hint, kind, checked = r
        rx0, rx1 = x + 4, x + w - 4
        if i in hot:
            d.rectangle((rx0, yy, rx1 - 1, yy + 23), fill=MENU_HOVER)
            d.rectangle((rx0, yy, rx0 + 2, yy + 23), fill=ACCENT)
        d.text((rx0 + 10, yy + 12), t, font=F13, fill=FG, anchor="lm")
        right = rx1 - 8
        if kind == "check":
            if checked:
                d.text((right, yy + 12), "\u2713", font=SYM, fill=ACCENT, anchor="rm")
            right -= 18
        if kind == "sub":
            d.text((right, yy + 11), "\u203a", font=F14, fill=FG_MUTED, anchor="rm")
        elif hint:
            d.text((right, yy + 12), hint, font=F12, fill=FG_MUTED, anchor="rm")
        out[i] = (rx0, yy, rx1, yy + 24)
        yy += 24
    return w, h, out


img = once_per_lane()
note(img, 1150, 112, [("View \u203a Gates: once per lane.", True),
                      ("Each row's line passes through; the bars are drawn, not boxes.", False),
                      ("View \u203a Gates \u203a On every path is today's look: a Mode and a Claim gate on each path.", False)])
d = ImageDraw.Draw(img)
# The View title, open: menuHover with the accent bar along its bottom (ThemedMenuBarItem.qml).
d.rectangle((97, 0, 152, 31), fill=MENU_HOVER)
d.rectangle((97, 29, 152, 31), fill=ACCENT)
captext(d, 109, 11, "View", F15, FG)
# View's rows are 16 S59's, with Gates added after Follow Presses.
view_rows = [("Zoom In", "Ctrl+=", "", False), ("Zoom Out", "Ctrl+-", "", False),
             ("Reset View", "Ctrl+0", "", False), None,
             ("Show Everything", "", "", False), ("Show Only the Picked Control", "", "", False),
             ("Follow Presses", "", "check", False), None,
             ("Gates", "", "sub", False), None,
             ("Setup", "F6", "check", True), ("Action Library", "F7", "check", True),
             ("Reset Panels", "", "", False)]
mw, mh, rows = menu(img, 97, 32, view_rows, hot=(8,))
gx0, gy0, gx1, gy1 = rows[8]
sub_rows = [("On every path", "", "check", False), ("Once per lane", "", "check", True)]
sx, sy = 97 + mw - 2, gy0 - 4
sw, sh, srows = menu(img, sx, sy, sub_rows, hot=(1,))
r1 = srows[1]
cursor(img, r1[0] + 112, r1[1] + 9)     # right of the row's text, clear of the tick
tag(img)
img.save(D + "proposal-D-2-gates-per-path.png")
print("D-2 menu", (97, 32, 97 + mw, 32 + mh), "submenu", (sx, sy, sx + sw, sy + sh))


# ---------------- D-3: the shared Mode and Claim boxes ----------------
BOX_W = 160
MODE_BOX_X, CLAIM_BOX_X = 510, 710      # today's gate columns
HEAD_TOP = 58                            # box top: room for the two header lines above row 1
BAND_H = 20


def shared_box(img, x, rows, title, rest, shared, hot=None, bottom=None):
    """A shared gate box: the gates' dashed look, a header, and one pass-through band per row
    (in port on the left, out port on the right, at the row's own height, numbered 1-1, 2-2)."""
    top = HEAD_TOP
    last = rows[-1]
    bot = bottom if bottom is not None else int(yc(last) + BAND_H / 2 + 14)
    dashed_rrect(img, x, top, x + BOX_W, bot, 12)
    d = ImageDraw.Draw(img)
    title_and_state(d, x + 10, top + 10, title, rest)
    captext(d, x + 10, top + 28, shared, F11, FG_MUTED)
    d.line([(x + 8, top + 43), (x + BOX_W - 9, top + 43)], fill=MENU_DIV)
    for n, k in enumerate(rows, start=1):
        lit = (k == hot)
        cy = yc(k)
        b0, b1 = x + 6, x + BOX_W - 6
        band_fill = (31, 36, 58) if lit else BG_CARD
        rbox(img, b0, int(cy - BAND_H / 2), b1 - b0, BAND_H, 4, band_fill, ACCENT if lit else band_fill, 1)
        num = str(k + 1)
        ncol = FG_STRONG if lit else FG_MUTED
        d = ImageDraw.Draw(img)
        d.text((b0 + 8, cy + 0.5), num, font=F11, fill=ncol, anchor="lm")
        d.text((b1 - 8, cy + 0.5), num, font=F11, fill=ncol, anchor="rm")
        nw = F11.getlength(num)
        hline(img, int(b0 + 8 + nw + 5), int(b1 - 8 - nw - 6), k, ACCENT if lit else CONN)
        dot(img, x, k, ACCENT if lit else DOT)
        dot(img, x + BOX_W, k, ACCENT if lit else DOT)
    return top, bot


def shared_chart(hot=None):
    img = start()
    deselect(img)
    clear(img, 52, 560)
    for k in range(ROWS):
        col = ACCENT if k == hot else CONN
        hline(img, 474, 905, k, col)
    return img


def light_ends(img, k):
    """The hovered row's own end points (the control's out point, the output's in point)."""
    dot(img, 469.5, k, ACCENT)
    dot(img, 909.5, k, ACCENT)


img = shared_chart(hot=2)
shared_box(img, MODE_BOX_X, range(ROWS), "Mode: Default", " · active", "shared by 6", hot=2)
shared_box(img, CLAIM_BOX_X, range(ROWS), "Claim", " · claimed: T.16000M", "shared by 6", hot=2)
light_ends(img, 2)
tw = tooltip(img, 606, int(yc(2)) + 22, "Button 3's path: only Button 3's output")
cursor(img, 598, int(yc(2)) + 1)
note(img, 1150, 112, [("A shared Mode box and a shared Claim box.", True),
                      ("When two or more rows in a lane share a mode, the editor draws one Mode box for them;", False),
                      ("the rows of one device share one Claim box. Nothing to set, and nothing is saved.", False),
                      ("Each row has its own band: its line goes in on the left and out on the right at the", False),
                      ("same height (ports 1-1, 2-2 \u2026), so no line crosses another or fans out.", False)])
note(img, 1150, int(yc(2)) - 4, [("The pointer is on Button 3's band:", True),
                                 ("its whole path lights up, from Button 3 through both boxes to Send OSC 3.", False)],
     lead=(1074, int(yc(2))))
tag(img)
img.save(D + "proposal-D-3-shared-mode-box.png")
print("D-3 tooltip", (606, int(yc(2)) + 22, 606 + tw, int(yc(2)) + 50))


# ---------------- D-4: one row from another device: the Claim box splits ----------------
img = shared_chart()
d = ImageDraw.Draw(img)
# Button 6's row is Test Stick's: its control box title, in the box's own font and place.
d.rectangle((324, 500, 458, 516), fill=BG_RAISED)
captext(d, 326, 504, "Test Stick \u00b7 Button 6", F13B, FG_STRONG)
shared_box(img, MODE_BOX_X, range(ROWS), "Mode: Default", " · active", "shared by 6")
top, bot5 = shared_box(img, CLAIM_BOX_X, range(5), "Claim", " · claimed: T.16000M", "shared by 5")
# Row 6 alone uses Test Stick's claim: one row is not shared, so it keeps today's Claim gate
# (the snapshot's own gate, its second line changed).
img.paste(SNAP.crop((706, 486, 874, 550)), (706, 486))
d = ImageDraw.Draw(img)
d.rectangle((716, 520, 864, 536), fill=GATE_FILL)
captext(d, 720, 524, "claimed: Test Stick", F11, FG_SOFT)
# The status bar counts two devices now; the items after it move right as the program's would.
strip = img.crop((340, 1179, 1990, 1199))
d.rectangle((76, 1179, 1999, 1198), fill=STATUS_BG)
img.paste(strip, (345, 1179))
d.rectangle((76, 1179, 342, 1198), fill=STATUS_BG)
captext(d, 78, 1186, "Showing: everything (2 devices, 2 modes, 6 bindings)", F11, FG_SOFT)
note(img, 1150, 112, [("One row from another device: the Claim box splits.", True),
                      ("Button 6's row is Test Stick's. Rows 1-5 share T.16000M's claim (shared by 5);", False),
                      ("Test Stick's claim has one row, so that row keeps today's Claim gate.", False),
                      ("The Mode box still spans all six rows: they share one mode.", False)])
tag(img)
img.save(D + "proposal-D-4-shared-box-split.png")
print("D-4 claim box 1-5 bottom", bot5)
