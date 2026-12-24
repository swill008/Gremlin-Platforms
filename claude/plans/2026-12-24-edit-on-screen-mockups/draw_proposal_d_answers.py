# Proposal D-7 and D-8: D-6's central boxes with the user's answers of 09:26
# (claude/plans/2026-12-24-questions-0926-central-gate-box.md), drawn with mockkit on today-1.
import mockkit as mk


def curve(p, q, n=40):
    """A wire from p to q leaving and arriving level (as in draw_proposal_d_central.py)."""
    (x0, y0), (x1, y1) = p, q
    dx = (x1 - x0) * 0.55
    pts = []
    for i in range(n + 1):
        t = i / n
        a, b, c, d = (1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t ** 3
        pts.append((a * x0 + b * (x0 + dx) + c * (x1 - dx) + d * x1, a * y0 + b * y0 + c * y1 + d * y1))
    return pts

S = mk.STYLE
GREEN = (34, 197, 94)                       # Style.ok: live lights (16 S107)
ROWS = [117.5 + 80 * k for k in range(6)]
PORTS = [267.5 + 20 * i for i in range(6)]  # D-6's ports, 1-6
BW = 160                                    # today's gate width: the header's longest line fits
TOP = 192                                   # the header now sits above the ports
MODE = mk.Rect(510, TOP, BW, 386 - TOP)
CLAIM = mk.Rect(710, TOP, BW, 366 - TOP)    # rows 1-5
PAUSE = mk.Rect(910, TOP, BW, 366 - TOP)    # D-8 only
CTRL_X = 470
COMBAT_Y = 730                              # Combat's own Button 4 row, in the Combat lane


def wire(k, pts, col):
    def fn(d, x0, y0):
        d.line([((px - x0) * mk.SS, (py - y0) * mk.SS) for px, py in pts], fill=col, width=2 * mk.SS, joint='curve')
    xs = [p[0] for p in pts]; ys = [p[1] for p in pts]
    k._layer((min(xs) - 3, min(ys) - 3, max(xs) + 4, max(ys) + 4), fn)


def start(shift=0):
    """today-1 with the answers' profile: Test Stick's Button 6, Combat's own Button 4 binding.
    shift moves the output column right (D-8 needs room for the Pause column)."""
    k = mk.load('today-1-editor')
    k.d.rectangle((924, 440, 1010, 455), fill=S['panel'])
    k.text((926, 452), 'Combat', 11, S['text_value'])
    k.img.paste(k.img.crop((906, 166, 1074, 230)), (906, 86))       # no selection
    snap = k.img.copy()
    k.d.rectangle((324, 500, 458, 516), fill=S['panel_raised'])
    k.text((326, 514), 'Test Stick \u00b7 Button 6', 13, S['text_title'], True)
    k.paint_over(mk.Rect(475, 80, 805 if shift else 429, 477))
    if shift:
        k.img.paste(snap.crop((906, 86, 1074, 550)), (906 + shift, 86))
    # Combat lane: Button 4 is Combat's own now, so the inherited chip leaves it out
    k.d.rectangle((316, 656, 786, 674), fill=S['canvas'])
    k.text((320, 669), 'Button 1, Button 2, Button 3, Button 5, Button 6 \u00b7 inherited from Default', 12, S['text_value'])
    yc = COMBAT_Y + 27.5
    k.img.paste(snap.crop((306, 326, 474, 390)), (306, COMBAT_Y - 4))    # Button 4's control box
    k.gate(mk.Rect(510, COMBAT_Y, 160, 56), 'Mode: Combat', 'active')
    k.gate(mk.Rect(710, COMBAT_Y, 160, 56), 'Claim', 'claimed: T.16000M')
    out_x = 910 + shift
    if shift:
        k.gate(mk.Rect(910, COMBAT_Y, 160, 56), 'Pause', 'paused')
    k.box(mk.Rect(out_x, COMBAT_Y, 160, 56), 'Map to vJoy', ['vJoy 1 \u00b7 Button 4'], dot_y=yc - 0.5)
    segs = [(474, 509), (670, 709)] + ([(870, 909), (1070, out_x - 4)] if shift else [(870, out_x - 4)])
    for a, b in segs:
        k.d.rectangle((a, yc - 1, b, yc), fill=S['wire'])
    return k, snap


def ports(k, r, rows, labels=None, lit=None, lit_col=None, lit_side=('l', 'r')):
    """Numbered ports down both edges; labels[n] replaces a left number with a short label."""
    labels = labels or {}
    for i in rows:
        y = PORTS[i]
        on = i == lit
        for side, x in (('l', r.x), ('r', r.x1)):
            hot = on and side in lit_side
            k.dot((x, y), 3.2, lit=False) if not hot else _dot(k, (x, y), lit_col)
        lab, lcol = labels.get(i, (str(i + 1), None))
        k.text((r.x + 8, y + 4), lab, 11, lcol or (S['text_title'] if on and 'l' in lit_side else S['text_dim']))
        n = str(i + 1)
        k.text((r.x1 - 8 - mk.tw(n), y + 4), n, 11, S['text_title'] if on and 'r' in lit_side else S['text_dim'])


def _dot(k, xy, col):
    cx, cy = xy; r = 3.2

    def fn(d, x0, y0):
        d.ellipse([(cx - r - x0) * mk.SS, (cy - r - y0) * mk.SS, (cx + r - x0) * mk.SS, (cy + r - y0) * mk.SS], fill=col)
    k._layer((cx - r - 2, cy - r - 2, cx + r + 3, cy + r + 3), fn)


def central(k, r, lines):
    """A central gate box: today's dashed gate outline, the header on top, ports below."""
    k._dashed(r, 8, S['gate_border'], fill=S['canvas'])
    for i, (t, size, bold, col) in enumerate(lines):
        k.text((r.x + 10, r.y + 22 + 17 * i), mk.fit(t, r.w - 20, size, bold), size, col, bold)


def row6_claim(k, snap):
    k.img.paste(snap.crop((706, 486, 874, 550)), (706, 486))
    k.d.rectangle((716, 520, 864, 536), fill=S['canvas'])
    k.text((720, 532), 'claimed: Test Stick', 11, S['text_value'])


def status(k, items):
    k.d.rectangle((76, 1179, 1999, 1198), fill=(31, 31, 31))
    x = 78
    for t in items:
        x += k.text((x, 1195), t, 11, S['text_value']) + 20


MODE_HEAD = [('Mode: Default', 13, True, S['text_title']),
             ('active (inherited by Combat)', 11, False, S['text_value']),
             ('5 paths', 11, False, S['text_dim'])]
CLAIM_HEAD = [('Claim', 13, True, S['text_title']),
              ('claimed: T.16000M', 11, False, S['text_value']),
              ('5 paths', 11, False, S['text_dim'])]
NOT_ACTIVE = {3: ('4 \u00b7 not active', S['text_value'])}


# ---------------- D-7: D-6 with the answers applied ----------------
k, snap = start()
OUT = 906
for i in range(6):
    wire(k, curve((CTRL_X, ROWS[i]), (MODE.x, PORTS[i])), S['wire'])
for i in range(5):
    wire(k, [(MODE.x1, PORTS[i]), (CLAIM.x, PORTS[i])], S['wire'])
    wire(k, curve((CLAIM.x1, PORTS[i]), (OUT, ROWS[i])), S['wire'])
wire(k, curve((MODE.x1, PORTS[5]), (710, ROWS[5])), S['wire'])       # row 6 to its own Claim gate
wire(k, [(870, ROWS[5]), (OUT, ROWS[5])], S['wire'])
central(k, MODE, MODE_HEAD)
central(k, CLAIM, CLAIM_HEAD)
ports(k, MODE, range(6), NOT_ACTIVE)
ports(k, CLAIM, range(5))
row6_claim(k, snap)
status(k, ['Showing: everything (2 devices, 2 modes, 7 bindings)', 'Mode Combat (current)',
           'Last change: Rename Button 1 (Logical Device)'])
y = k.note((1150, 112), 'The answers of 09:26 on D-6.', bold_first=True)
y = k.note((1150, y + 6), 'Outline (2): the central boxes keep the dashed outline of today\'s gates: drawn by the editor, never saved.', width=500)
y = k.note((1150, y + 6), 'Rows that differ (3): Combat is current and binds Button 4 itself. The Mode box\'s header shows what most rows have, "active (inherited by Combat) \u00b7 5 paths"; port 4 says "4 \u00b7 not active". The box doesn\'t split.', width=500)
y = k.note((1150, y + 6), 'Two devices (5): one Mode box for the lane; one Claim box per device. Rows 1-5 share T.16000M\'s Claim box; Test Stick has one row, so it keeps an ordinary Claim gate (a central box needs two or more rows). Rows are grouped by device.', width=500)
k.note((1150, COMBAT_Y + 32), 'Combat\'s own Button 4 binding, drawn in its own lane.', width=500)
k.tag('Proposal D')
print(k.save('proposal-D-7-central-box-all-answers.png'))


# ---------------- D-8: the same chart while the profile is paused ----------------
SHIFT = 200
k, snap = start(SHIFT)
OUT = 906 + SHIFT
HOT = 2
for i in [0, 1, 3, 4, 5, 2]:
    hot = i == HOT
    wire(k, curve((CTRL_X, ROWS[i]), (MODE.x, PORTS[i])), GREEN if hot else S['wire'])
for i in [0, 1, 3, 4, 2]:
    hot = i == HOT
    wire(k, [(MODE.x1, PORTS[i]), (CLAIM.x, PORTS[i])], GREEN if hot else S['wire'])
    wire(k, [(CLAIM.x1, PORTS[i]), (PAUSE.x, PORTS[i])], GREEN if hot else S['wire'])
    wire(k, curve((PAUSE.x1, PORTS[i]), (OUT, ROWS[i])), S['wire'])
wire(k, curve((MODE.x1, PORTS[5]), (710, ROWS[5])), S['wire'])
wire(k, [(870, ROWS[5]), (910, ROWS[5])], S['wire'])
wire(k, [(1070, ROWS[5]), (OUT, ROWS[5])], S['wire'])
central(k, MODE, MODE_HEAD)
central(k, CLAIM, CLAIM_HEAD)
central(k, PAUSE, [('Pause', 13, True, S['text_title']), ('paused', 11, False, S['text_value']),
                   ('5 paths', 11, False, S['text_dim'])])
ports(k, MODE, range(6), NOT_ACTIVE, lit=HOT, lit_col=GREEN)
ports(k, CLAIM, range(5), lit=HOT, lit_col=GREEN)
ports(k, PAUSE, range(5), {HOT: ('3 \u00b7 not run: paused', S['error_text'])}, lit=HOT, lit_col=GREEN, lit_side=('l',))
row6_claim(k, snap)
k.gate(mk.Rect(910, 490, BW, 56), 'Pause', 'paused')
_dot(k, (CTRL_X - 0.5, ROWS[HOT]), GREEN)
# the run state in the menu bar
k.d.rectangle((1930, 4, 1998, 28), fill=S['lane'])
k.text((1990 - mk.tw('Paused', 12), 21), 'Paused', 12, S['text_dim'])
status(k, ['Showing: everything (2 devices, 2 modes, 7 bindings)', 'Mode Combat (current)',
           'Last press: T.16000M \u00b7 Button 3'])
y = k.note((1330, 112), 'Paused, and Button 3 was just pressed.', bold_first=True)
y = k.note((1330, y + 6), 'Lights run along the row\'s own lines and ports: green (live, 16 S107) from Button 3 through port 3 of the Mode and Claim boxes up to the Pause box\'s port 3.', width=350)
y = k.note((1330, y + 6), 'The reason sits beside the port where the path stopped: "not run: paused". The line out to Send OSC 3 stays grey.', width=350)
y = k.note((1330, y + 6), 'While paused a central Pause box (4) comes after the T.16000M Claim box; Test Stick\'s row and Combat\'s row each get their own Pause gate.', width=350)
k.tag('Proposal D')
print(k.save('proposal-D-8-central-box-paused-live.png'))
