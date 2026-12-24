# Proposal D-5 and D-6: one central Mode box and one central Claim box for the six rows,
# with no lines inside them (D-5), and the same with numbered ports (D-6). mockkit on today-1.
import mockkit as mk

S = mk.STYLE
ROWS = [117.5 + 80 * k for k in range(6)]          # each row's line height in the snapshot
MID = (ROWS[0] + ROWS[-1]) / 2                     # 317.5: the boxes are centred on the six rows
BW, BH = 144, 136                                  # about two rows tall
MODE = mk.Rect(590 - BW / 2, MID - BH / 2, BW, BH)     # in today's Mode gate column
CLAIM = mk.Rect(790 - BW / 2, MID - BH / 2, BW, BH)    # in today's Claim gate column
CTRL_X, OUT_X = 470, 906                           # the controls' out points, the outputs' in points
HOT = 2                                            # the pointer is on Button 3
TIP = 'Button 3 \u2192 Send OSC 3 (through Mode: Default and Claim)'


def curve(p, q, n=40):
    """A wire from p to q leaving and arriving level (a smooth S)."""
    (x0, y0), (x1, y1) = p, q
    dx = (x1 - x0) * 0.55
    pts = []
    for i in range(n + 1):
        t = i / n
        a, b, c, d = (1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t ** 3
        pts.append((a * x0 + b * (x0 + dx) + c * (x1 - dx) + d * x1, a * y0 + b * y0 + c * y1 + d * y1))
    return pts


def start():
    k = mk.load('today-1-editor')
    # as in the other pictures: today-1 was taken before Change Mode was set to Combat
    k.d.rectangle((924, 440, 1010, 455), fill=S['panel'])
    k.text((926, 452), 'Combat', 11, S['text_value'])
    # no selection, so the only blue is the hovered path
    k.img.paste(k.img.crop((906, 166, 1074, 230)), (906, 86))
    k.paint_over(mk.Rect(475, 80, 429, 477))
    return k


def central_box(k, r, lines):
    """A gate drawn once for the lane: solid outline, the gates' fill, text centred, empty inside."""
    k._rrect(r, 12, S['canvas'], S['gate_border'], 1)
    n = len(lines)
    base = r.cy - (n - 1) * 8.5 + 4
    for i, (t, size, bold, col) in enumerate(lines):
        k.text((r.cx - mk.tw(t, size, bold) / 2, base + 17 * i), t, size, col, bold)


def boxes(k):
    central_box(k, MODE, [('Mode: Default', 13, True, S['text_title']),
                          ('active \u00b7 6 paths', 11, False, S['text_value'])])
    central_box(k, CLAIM, [('Claim', 13, True, S['text_title']),
                           ('claimed: T.16000M', 11, False, S['text_value']),
                           ('6 paths', 11, False, S['text_dim'])])


def pointer(k):
    k.cursor((448, ROWS[HOT] + 12))
    # drawn left of the pointer, in the gap under Button 3, so it hides no line
    w = mk.tw(TIP) + 16
    k.tooltip((460 - w, ROWS[HOT] + 31), TIP)


# ---------------- D-5: one central box, all lines meet at one point ----------------
k = start()
min_, mout = (MODE.x, MID), (MODE.x1, MID)
cin, cout = (CLAIM.x, MID), (CLAIM.x1, MID)
order = [i for i in range(6) if i != HOT] + [HOT]           # the lit path drawn last, on top
for i in order:
    k.line(curve((CTRL_X, ROWS[i]), min_), lit=i == HOT)
    k.line(curve(cout, (OUT_X, ROWS[i])), lit=i == HOT)
k.line([mout, cin], lit=True)
boxes(k)
for p in (min_, mout, cin, cout):
    k.dot(p, 3.8, lit=True)
k.dot((CTRL_X - 0.5, ROWS[HOT]), 3.8, lit=True)
k.dot((OUT_X + 3.5, ROWS[HOT]), 3.8, lit=True)
pointer(k)
k.note((1150, 112), 'One box per shared gate.\n'
       'All six paths go into one Mode box and on through one Claim box; nothing is drawn inside them.\n'
       'Mode \u2192 Claim is one line. The boxes are drawn only, never saved (16 S72).\n'
       'Hover a control or an output: its own line in and its own line out light up.', bold_first=True)
k.note((1150, ROWS[HOT] + 4), 'The pointer is on Button 3:\n'
       'its line into the Mode box and its line from the Claim box to Send OSC 3 light up.', bold_first=True)
k.tag('Proposal D')
print(k.save('proposal-D-5-central-mode-box.png'))


# ---------------- D-6: the same, each line at its own numbered port ----------------
k = start()
PORTS = [MID + 20 * (i - 2.5) for i in range(6)]            # 1-6, top to bottom, 20 px apart
for i in order:
    lit = i == HOT
    k.line(curve((CTRL_X, ROWS[i]), (MODE.x, PORTS[i])), lit=lit)
    k.line([(MODE.x1, PORTS[i]), (CLAIM.x, PORTS[i])], lit=lit)
    k.line(curve((CLAIM.x1, PORTS[i]), (OUT_X, ROWS[i])), lit=lit)
boxes(k)
for i in range(6):
    lit = i == HOT
    col = S['text_title'] if lit else S['text_dim']
    for r in (MODE, CLAIM):
        k.dot((r.x, PORTS[i]), 3.2, lit=lit)
        k.dot((r.x1, PORTS[i]), 3.2, lit=lit)
        n = str(i + 1)
        k.text((r.x + 8, PORTS[i] + 4), n, 11, col)
        k.text((r.x1 - 8 - mk.tw(n), PORTS[i] + 4), n, 11, col)
k.dot((CTRL_X - 0.5, ROWS[HOT]), 3.8, lit=True)
k.dot((OUT_X + 3.5, ROWS[HOT]), 3.8, lit=True)
pointer(k)
k.note((1150, 112), 'One box per shared gate, with numbered ports.\n'
       'Each path meets the box at its own port: 1-6 on the left, 1-6 on the right.\n'
       'Port 3 in leads to port 3 out, so which control reaches which output reads without hovering.\n'
       'The boxes are still solid and empty inside; Mode \u2192 Claim is one line per path.', bold_first=True)
k.note((1150, ROWS[HOT] + 4), 'The pointer is on Button 3:\n'
       'its line, its two ports on each box and its line to Send OSC 3 light up.', bold_first=True)
k.tag('Proposal D')
print(k.save('proposal-D-6-central-box-ports.png'))
