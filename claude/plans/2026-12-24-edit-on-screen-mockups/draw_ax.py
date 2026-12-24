import contextlib
import mockkit as mk
S = mk.STYLE
GREEN = (34, 197, 94)

@contextlib.contextmanager
def green():
    old = S['selected']; S['selected'] = GREEN
    try: yield
    finally: S['selected'] = old

def curve(p, q, n=40):
    (x0, y0), (x1, y1) = p, q
    dx = (x1 - x0) * 0.55; pts = []
    for i in range(n + 1):
        t = i / n
        a, b, c, d = (1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t ** 3
        pts.append((a * x0 + b * (x0 + dx) + c * (x1 - dx) + d * x1, a * y0 + b * y0 + c * y1 + d * y1))
    return pts

N = lambda t: [(t, 'n')]

# ---------------- AX-1 ----------------
k = mk.load('today-1-editor')
img = k.img
SH = 40
lower = img.crop((286, 162, 1700, 1076)); strip = img.crop((286, 150, 1700, 154)).resize((1414, SH + 8))
img.paste(strip, (286, 158)); img.paste(lower, (286, 162 + SH))
k.paint_over(mk.Rect(300, 82, 800, 76))           # row 1 repainted
k.paint_over(mk.Rect(1090, 82, 300, 76))
c = k.box(mk.Rect(310, 90, 160, 56), 'T.16000M \u00b7 X Axis', [N('your control')], kind='input')
k.line([(470, 118), (510, 118)]); k.line([(670, 118), (710, 118)]); k.line([(870, 118), (910, 118)])
cv = k.box(mk.Rect(910, 90, 160, 56), 'Response Curve', ['Curve: Cubic', 'Deadzone: -0.05 to 0.05', 'Points: 4 (edit\u2026)'], selected=True)
k.d.rectangle([1070, 117, 1130, 118], fill=S['wire']); k.dot((1069.5, 118.5))
mv = k.box(mk.Rect(1130, 90, 160, 56), 'Map to vJoy', ['vJoy 1 \u00b7 X Axis'])
k.gate(mk.Rect(510, 90, 160, 56), 'Mode: Default', 'active'); k.gate(mk.Rect(710, 90, 160, 56), 'Claim', 'claimed: T.16000M')
k.line([(470, 118), (510, 118)]); k.line([(670, 118), (710, 118)]); k.line([(870, 118), (910, 118)])
k.dot((909.5, 118.5)); k.dot((1129.5, 118.5)); k.dot((469.5, 118.5))
k.text((878, 112), '0.50', 11, S['text_dim']); k.text((1086, 112), '0.42', 11, S['text_dim'])
fr = k.span(cv, 1, 'Deadzone: -0.05 to ', '0.05')
k.field(mk.Rect(fr.x - 3, fr.y - 2, fr.w + 9, 19), '0.05', caret=True)
k.text((cv.x + 17, cv.y1 + 16), '\u2191 \u2193 change by 0.01 \u00b7 Enter keeps \u00b7 Esc cancels', 11, S['note_grey'])
k.note((1236, 270), 'AX-1: an axis path. The curve box shows its values; the deadzone is edited in place; the live value rides each line while the axis moves.', 'grey', width=420)
k.tag('Proposal D')
print(k.save('proposal-AX-1-axis-path-edit-in-place.png'))

# ---------------- AX-2 ----------------
k = mk.load('today-1-editor')
k.paint_over(mk.Rect(300, 82, 800, 312))
ROWS = [118 + 80 * i for i in range(4)]
MID = sum(ROWS) / 4; PORTS = [MID + 20 * (i - 1.5) for i in range(4)]
BW, BH = 160, 104
MODE = mk.Rect(510, MID - BH / 2, BW, BH); CLAIM = mk.Rect(710, MID - BH / 2, BW, BH)
OX = 950
names = ['X Axis', 'Y Axis', 'Rz Axis', 'Throttle']
outs = [('Response Curve', 'Curve: Cubic'), ('Response Curve', 'Curve: Linear'), ('Axis Sensitivity', '0.80'), ('Map to vJoy', 'vJoy 1 \u00b7 Z Axis')]
HOT = 1
def central(r, title, sub, third):
    k._dashed(r, 12, S['gate_border'], fill=S['canvas'])
    for i, (t, sz, b, col) in enumerate([(title, 13, True, S['text_title']), (sub, 11, False, S['text_value']), (third, 11, False, S['text_dim'])]):
        k.text((r.cx - mk.tw(t, sz, b) / 2, r.cy - 9 + 17 * i), t, sz, col, b)
order = [i for i in range(4) if i != HOT] + [HOT]
for i in order:
    lit = i == HOT
    ctx = green() if lit else contextlib.nullcontext()
    with ctx:
        k.line(curve((470, ROWS[i]), (MODE.x, PORTS[i])), lit=lit)
        k.line([(MODE.x1, PORTS[i]), (CLAIM.x, PORTS[i])], lit=lit)
        k.line(curve((CLAIM.x1, PORTS[i]), (OX - 10, ROWS[i])), lit=lit)
central(MODE, 'Mode: Default', 'active', '4 paths'); central(CLAIM, 'Claim', 'claimed: T.16000M', '4 paths')
for i in range(4):
    lit = i == HOT
    ctx = green() if lit else contextlib.nullcontext()
    with ctx:
        k.box(mk.Rect(310, ROWS[i] - 28, 160, 56), 'T.16000M \u00b7 ' + names[i], [N('your control')], selected=lit, kind='input')
        k.box(mk.Rect(OX, ROWS[i] - 28, 160, 56), outs[i][0], [outs[i][1]], selected=lit)
        col = S['text_title'] if lit else S['text_dim']
        for r in (MODE, CLAIM):
            k.dot((r.x, PORTS[i]), 3.2, lit=lit); k.dot((r.x1, PORTS[i]), 3.2, lit=lit)
            n = str(i + 1)
            k.text((r.x + 8, PORTS[i] + 4), n, 11, col); k.text((r.x1 - 8 - mk.tw(n), PORTS[i] + 4), n, 11, col)
with green():
    k.text((902, ROWS[HOT] - 7), '-0.31', 11, GREEN)
k.note((1236, 270), 'AX-2: four axes through one central Mode box and one Claim box; the moving axis (Y) lights only its own path.', 'grey', width=420)
k.tag('Proposal D')
print(k.save('proposal-AX-2-axes-through-central-boxes.png'))
