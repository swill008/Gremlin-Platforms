"""BINDING-FLOW final screen 07: a big profile zoomed out (decision I): automatic left-to-right layout per mode
lane, chips when zoomed out, the Arrange menu, press to find. Run: python -I final_07_overview.py <pictures folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from finaldraw import *  # noqa: E402,F403

s = Screen()
d = s.d
FILL = {"in": (20, 24, 36), "gate": (24, 24, 28), "act": (22, 22, 26), "out": (20, 30, 26)}


def chip(x, y, t, kind="act", edge=EDGE):
    w = int(d.textlength(t, font=f15)) + 20
    if kind == "gate":
        d.rectangle((x, y, x + w, y + 26), fill=FILL[kind])
        for gx in range(x, x + w, 10):
            d.line((gx, y, min(gx + 5, x + w), y), fill=GATE, width=2)
            d.line((gx, y + 26, min(gx + 5, x + w), y + 26), fill=GATE, width=2)
        d.line((x, y, x, y + 26), fill=GATE, width=2)
        d.line((x + w, y, x + w, y + 26), fill=GATE, width=2)
    else:
        d.rounded_rectangle((x, y, x + w, y + 26), radius=13, fill=FILL[kind], outline=edge, width=2)
    d.text((x + 10, y + 3), t, font=f15, fill=TEXT)
    return {"in": (x, y + 13), "out": (x + w, y + 13), "box": (x, y, x + w, y + 26)}


def link(a, b, col=(170, 170, 176), width=2):
    (x1, y1), (x2, y2) = a, b
    pts = []
    for i in range(21):
        t = i / 20
        cx = x1 + (x2 - x1) * 0.5
        bx = (1 - t) ** 3 * x1 + 3 * (1 - t) ** 2 * t * cx + 3 * (1 - t) * t ** 2 * cx + t ** 3 * x2
        by = (1 - t) ** 3 * y1 + 3 * (1 - t) ** 2 * t * y1 + 3 * (1 - t) * t ** 2 * y2 + t ** 3 * y2
        pts.append((bx, by))
    d.line(pts, fill=col, width=width)


COL = [470, 650, 790, 990, 1190, 1390]
for h, x in zip(("controls", "gates", "first step", "next", "next", "next"), COL):
    d.text((x, 100), h, font=f15, fill=MUTED)


def binding(y, ctl, steps, hit=False):
    """steps: list of (column, label, kind, lane offset, index it comes from); index -1 = the gates chip."""
    edge = GREEN if hit else EDGE
    c = chip(COL[0], y, ctl, "in", edge)
    g = chip(COL[1], y, "Mode · Claim", "gate")
    link(c["out"], g["in"], GREEN if hit else (170, 170, 176))
    made = []
    for col, label, kind, dy, frm in steps:
        n = chip(COL[col], y + dy, label, kind, edge if hit else EDGE)
        src = g if frm == -1 else made[frm]
        link(src["out"], n["in"], GREEN if hit else (170, 170, 176))
        made.append(n)
    return made


s.lane(122, 720, "Mode Default · 12 of 74 bindings shown (the lane scrolls)")
y = 158
rows = [("T.16000M · Button 1", [(2, "vJoy 1 · B1", "out", 0, -1)]),
        ("T.16000M · Button 2", [(2, "Condition", "act", 0, -1), (3, "vJoy 1 · B7", "out", 0, 0)]),
        ("T.16000M · Button 3", [(2, "Tempo", "act", 0, -1), (3, "Smart Toggle", "act", 0, 0), (4, "vJoy 1 · B5", "out", 0, 1),
                                 (3, "Key F5", "out", 34, 0), (4, "Wait", "act", 34, 3)]),
        ("T.16000M · Hat Up", [(2, "Key Up", "out", 0, -1)]),
        ("T.16000M · X Axis", [(2, "Resp. Curve", "act", 0, -1), (3, "vJoy 1 · X", "out", 0, 0)]),
        ("T.16000M · Y Axis", [(2, "Resp. Curve", "act", 0, -1), (3, "vJoy 1 · Y", "out", 0, 0)]),
        ("TWCS · Throttle", [(2, "Split Axis", "act", 0, -1), (3, "vJoy 2 · Z", "out", 0, 0), (3, "Macro", "act", 34, 0)]),
        ("TWCS · Button 4", [(2, "Double Tap", "act", 0, -1), (3, "Key F6", "out", 0, 0)]),
        ("NXT · Button 45", [(2, "vJoy 3 · B45", "out", 0, -1)]),
        ("NXT · Button 46", [(2, "Chain", "act", 0, -1), (3, "Macro", "act", 0, 0), (4, "Key L", "out", 0, 1)]),
        ("NXT · Button 47", [(2, "vJoy 3 · B47", "out", 0, -1)]),
        ("NXT · Button 48", [(2, "Change Mode", "act", 0, -1), (3, "→ Combat", "out", 0, 0)])]
for ctl, steps in rows:
    hit = ctl == "T.16000M · Button 3"
    made = binding(y, ctl, steps, hit)
    if hit:
        # the loop back from Wait into Key F5, drawn small
        w_, k_ = made[4], made[3]
        d.line([w_["out"], (w_["out"][0] + 8, w_["out"][1]), (w_["out"][0] + 8, w_["out"][1] + 20),
                (k_["in"][0] - 10, w_["out"][1] + 20), (k_["in"][0] - 10, k_["in"][1]), k_["in"]], fill=GREEN, width=2)
        d.rounded_rectangle((COL[0] - 8, y - 10, 1560, y + 70), radius=10, outline=GREEN, width=3)
        d.text((1572, y + 2), "found: you pressed it", font=f15, fill=GREEN)
        s.mark(4, 1560, y - 8)
    y += 74 if any(st[3] for st in steps) else 40
s.mark(1, 456, 110)
s.mark(2, COL[1] - 16, 110)
s.lane(736, 1150, "Mode Combat · inherits from Default · 6 bindings of its own")
ib = chip(COL[0], 774, "68 inherited from Default: they run Default's paths", "gate")["box"]
y = 818
for ctl, out in (("T.16000M · Button 4", "vJoy 1 · B6"), ("TWCS · Button 2", "Key G"), ("NXT · Button 33", "vJoy 3 · B33"),
                 ("NXT · Button 34", "Key M"), ("NXT · Button 35", "vJoy 3 · B35"), ("NXT · Button 36", "→ Default")):
    binding(y, ctl, [(2, out, "out", 0, -1)])
    y += 44
s.mark(5, ib[2] + 18, 787)
# the Arrange menu, open
mx, my = 1440, 770
d.text((mx, my - 26), "the Arrange menu, open", font=f15, fill=MUTED)
items = ["Tidy Everything", "Tidy Selection", "-", "Align Left", "Align Top", "Distribute Across", "Distribute Down",
         "-", "Zoom to Selection", "Zoom to Fit"]
mw = 300
mh = sum(12 if t == "-" else 36 for t in items) + 10
d.rectangle((mx + 5, my + 5, mx + mw + 5, my + mh + 5), fill=(0, 0, 0))
d.rectangle((mx, my, mx + mw, my + mh), fill=(36, 36, 41), outline=BORDER)
yy = my + 6
for t in items:
    if t == "-":
        d.line((mx + 10, yy + 6, mx + mw - 10, yy + 6), fill=BORDER)
        yy += 12
        continue
    if t == "Tidy Everything":
        d.rectangle((mx + 2, yy, mx + mw - 2, yy + 34), fill=SELBG)
    d.text((mx + 18, yy + 6), t, font=f20, fill=TEXT)
    yy += 36
s.mark(3, mx - 14, my + 22)
s.mark(7, 1520, 1188)
s.status("View 35%    Showing: everything (3 devices, 2 modes, 80 bindings)    Mode Default    Boxes nobody placed: laid out automatically")
s.save("07-flow-editor-overview.png", [
    (1, "Automatic layout, left to right inside each mode lane: controls, their gates, then each step by its depth. Only boxes you haven't moved are placed."),
    (2, "Zoomed out, boxes shrink to chips with their titles, and a path's Mode and Claim gates to one dashed chip; zoomed in, the full boxes return. Off-screen boxes aren't drawn."),
    (3, "Arrange: Tidy Everything / Tidy Selection, Align and Distribute, Zoom to Selection / Zoom to Fit."),
    (4, "Press a control and its boxes are found and brought into view (here Button 3, with its loop through Wait)."),
    (5, "Combat's lane shows its own bindings; the ones it inherits from Default are counted in one dashed chip."),
    (7, "Status bar: zoom, what is shown, how many bindings."),
])
