"""Shared drawing helpers for the BINDING-FLOW pictures (the Flow window in the concept
picture's dark style). Imported by the mock_e2_*.py scripts; draws nothing by itself."""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(".")
W, H = 1600, 900
BG, PANEL, LANE, CARD, BORDER = (0, 0, 0), (24, 24, 27), (17, 17, 20), (36, 36, 41), (63, 63, 70)
TEXT, MUTED, DIM = (232, 232, 236), (150, 150, 158), (95, 95, 102)
BLUE, GREEN, RED, AMBER, ORANGE = (98, 130, 255), (72, 200, 120), (225, 80, 80), (232, 196, 110), (251, 191, 36)
SELBG = (40, 52, 98)
F = "C:/Windows/Fonts/"
f12 = ImageFont.truetype(F + "segoeui.ttf", 13)
f14 = ImageFont.truetype(F + "segoeui.ttf", 15)
f14b = ImageFont.truetype(F + "seguisb.ttf", 15)
f16b = ImageFont.truetype(F + "seguisb.ttf", 17)
fmark = ImageFont.truetype(F + "seguisb.ttf", 14)
fsym = ImageFont.truetype(F + "seguisym.ttf", 15)

FILL = {"input": (30, 38, 60), "gate": (34, 34, 40), "action": CARD, "output": (30, 44, 36)}
EDGE = {"on": GREEN, "off": RED, "idle": BORDER, "sel": BLUE, "warn": RED}
LX0, LX1 = 10, 250          # setup tree
CX0, CX1 = 260, 1320        # canvas
PX0, PX1 = 1330, 1590       # palette
TOP, BOT = 88, 720


class Pic:
    def __init__(self, title, subtitle, profile):
        self.im = Image.new("RGB", (W, H), BG)
        self.d = ImageDraw.Draw(self.im)
        self.marks = []
        d = self.d
        d.rectangle((0, 0, W, 34), fill=(32, 32, 32))
        d.text((14, 7), f"Flow — {profile}", font=f14, fill=TEXT)
        for i, t in enumerate(["—", "▢", "✕"]):
            d.text((W - 110 + i * 40, 6), t, font=f14, fill=TEXT)
        d.rectangle((0, 34, W, 80), fill=(20, 20, 23))
        d.text((14, 38), title, font=f16b, fill=TEXT)
        d.text((14, 60), subtitle, font=f12, fill=MUTED)

    # -- panes
    def tree(self, rows):
        d = self.d
        d.rectangle((LX0, TOP, LX1, BOT), fill=PANEL, outline=BORDER)
        d.text((LX0 + 12, TOP + 8), "SETUP", font=f12, fill=MUTED)
        y = TOP + 34
        for lvl, arrow, name, bold, sel in rows:
            if sel:
                d.rectangle((LX0 + 2, y - 3, LX1 - 2, y + 23), fill=SELBG)
            d.text((LX0 + 10 + lvl * 16, y - 1), arrow, font=fsym, fill=MUTED)
            d.text((LX0 + 28 + lvl * 16, y), name, font=f14b if bold else f14, fill=TEXT)
            y += 28

    def palette(self, pieces):
        d = self.d
        d.rectangle((PX0, TOP, PX1, BOT), fill=PANEL, outline=BORDER)
        d.text((PX0 + 12, TOP + 8), "ADD TO THE CHART", font=f12, fill=MUTED)
        d.rounded_rectangle((PX0 + 10, TOP + 30, PX1 - 10, TOP + 60), radius=4, fill=CARD, outline=BORDER)
        d.text((PX0 + 20, TOP + 35), "▸", font=fsym, fill=MUTED)
        d.text((PX0 + 38, TOP + 36), "Actions (27)", font=f14, fill=TEXT)
        d.text((PX0 + 12, TOP + 76), "PIECES", font=f12, fill=MUTED)
        y = TOP + 98
        boxes = []
        for title, sub, preview, hl in pieces:
            box = (PX0 + 10, y, PX1 - 10, y + 104)
            d.rounded_rectangle(box, radius=6, fill=CARD, outline=ORANGE if hl else BORDER, width=2 if hl else 1)
            d.text((PX0 + 20, y + 6), title, font=f14b, fill=TEXT)
            d.text((PX0 + 20, y + 28), sub, font=f12, fill=MUTED)
            self.mini(PX0 + 20, y + 56, preview)
            boxes.append(box)
            y += 116
        d.text((PX0 + 12, y + 4), "Drag a piece onto the chart.", font=f12, fill=MUTED)
        d.text((PX0 + 12, y + 20), "Select boxes, right-click:", font=f12, fill=MUTED)
        d.text((PX0 + 12, y + 36), "Save as Piece…", font=f12, fill=MUTED)
        return boxes

    def mini(self, x, y, kinds):
        """A tiny preview: one small box per kind, linked left to right."""
        d = self.d
        px = x
        for k in kinds:
            if k == "open":
                d.ellipse((px, y + 8, px + 14, y + 22), outline=ORANGE, width=2)
                nx = px + 14
            else:
                col = {"input": (30, 38, 60), "action": (60, 60, 68), "output": (30, 60, 40)}[k]
                d.rounded_rectangle((px, y, px + 34, y + 30), radius=3, fill=col, outline=BORDER)
                nx = px + 34
            if k is not kinds[-1]:
                d.line((nx, y + 15, nx + 12, y + 15), fill=MUTED, width=2)
            px = nx + 12

    def canvas(self):
        d = self.d
        d.rectangle((CX0, TOP, CX1, BOT), fill=(10, 10, 12), outline=BORDER)
        for gx in range(CX0 + 20, CX1, 24):
            for gy in range(TOP + 20, BOT, 24):
                d.point((gx, gy), fill=(40, 40, 46))

    def lane(self, y0, y1, label):
        d = self.d
        d.rectangle((CX0 + 8, y0, CX1 - 8, y1), fill=LANE, outline=BORDER)
        d.text((CX0 + 18, y0 + 6), label, font=f12, fill=MUTED)

    def chip(self, text):
        d = self.d
        tw = d.textlength(text, font=f14)
        d.rounded_rectangle((CX0 + 12, TOP + 10, CX0 + 36 + tw, TOP + 36), radius=12, fill=SELBG)
        d.text((CX0 + 24, TOP + 14), text, font=f14, fill=TEXT)

    # -- boxes and lines
    def node(self, x, y, title, sub, state="idle", kind="action", outs=None, minw=120):
        d = self.d
        w = max(minw, int(max(d.textlength(title, font=f14b), d.textlength(sub, font=f12))) + 30)
        col = EDGE[state]
        box = (x, y, x + w, y + 58)
        d.rounded_rectangle(box, radius=8, fill=FILL[kind], outline=col, width=2)
        d.text((x + 12, y + 8), title, font=f14b, fill=TEXT)
        d.text((x + 12, y + 32), sub, font=f12, fill=MUTED)
        d.ellipse((x - 6, y + 23, x + 6, y + 35), fill=col)
        ports = {"in": (x, y + 29), "box": box}
        if outs:
            for i, name in enumerate(outs):
                py = y + 16 + i * 26
                d.ellipse((x + w - 6, py - 6, x + w + 6, py + 6), fill=col)
                d.text((x + w + 9, py - 17), name, font=f12, fill=MUTED)
                ports[name] = (x + w, py)
        else:
            d.ellipse((x + w - 6, y + 23, x + w + 6, y + 35), fill=col)
            ports["out"] = (x + w, y + 29)
        return ports

    def open_end(self, x, y, label="open end"):
        d = self.d
        d.ellipse((x - 11, y - 11, x + 11, y + 11), fill=(10, 10, 12), outline=ORANGE, width=3)
        tw = d.textlength(label, font=f12)
        d.text((x - tw / 2, y - 32), label, font=f12, fill=ORANGE)
        return {"in": (x - 11, y), "out": (x + 11, y), "box": (x - 11, y - 11, x + 11, y + 11)}

    def link(self, a, b, state="idle", dashed=False):
        d = self.d
        col = {"on": GREEN, "idle": (90, 90, 98), "sel": BLUE, "warn": RED}[state]
        (x1, y1), (x2, y2) = a, b
        pts = []
        for i in range(41):
            t = i / 40
            cx = x1 + (x2 - x1) * 0.5
            bx = (1 - t) ** 3 * x1 + 3 * (1 - t) ** 2 * t * cx + 3 * (1 - t) * t ** 2 * cx + t ** 3 * x2
            by = (1 - t) ** 3 * y1 + 3 * (1 - t) ** 2 * t * y1 + 3 * (1 - t) * t ** 2 * y2 + t ** 3 * y2
            pts.append((bx, by))
        if dashed:
            for i in range(0, 40, 2):
                d.line((pts[i], pts[i + 1]), fill=col, width=3)
        else:
            d.line(pts, fill=col, width=3, joint="curve")

    def band(self, box, label):
        """The inserted piece, still selected: a blue band around its boxes."""
        d = self.d
        x0, y0, x1, y1 = box
        d.rounded_rectangle(box, radius=10, outline=BLUE, width=2)
        d.text((x0 + 10, y1 + 4), label, font=f12, fill=BLUE)

    def popover(self, box, lines, buttons):
        d = self.d
        x0, y0, x1, y1 = box
        d.rounded_rectangle((x0 + 4, y0 + 4, x1 + 4, y1 + 4), radius=8, fill=(0, 0, 0))
        d.rounded_rectangle(box, radius=8, fill=(30, 30, 34), outline=BLUE, width=2)
        y = y0 + 12
        for kind, text in lines:
            if kind == "title":
                d.text((x0 + 14, y), text, font=f14b, fill=TEXT); y += 28
            elif kind == "combo":
                d.rounded_rectangle((x0 + 14, y, x1 - 14, y + 30), radius=4, fill=(16, 16, 18), outline=BORDER)
                d.text((x0 + 24, y + 5), text, font=f14, fill=TEXT)
                d.text((x1 - 34, y + 4), "▾", font=fsym, fill=MUTED); y += 40
            else:
                d.text((x0 + 14, y), text, font=f12, fill=MUTED); y += 22
        bx = x1 - 14
        for label, primary in reversed(buttons):
            w = d.textlength(label, font=f14) + 28
            d.rounded_rectangle((bx - w, y1 - 42, bx, y1 - 14), radius=4, fill=BLUE if primary else (51, 51, 51))
            d.text((bx - w + 14, y1 - 38), label, font=f14, fill=(255, 255, 255) if primary else TEXT)
            bx -= w + 8

    def note(self, x, y, text, col=MUTED):
        self.d.text((x, y), text, font=f12, fill=col)

    def mark(self, n, x, y):
        self.marks.append((n, x, y))

    def legend(self, rows):
        d = self.d
        y0 = BOT + 18
        for i, (n, text) in enumerate(rows):
            yy = y0 + i * 24
            if n:
                self._circle(n, 30, yy + 9)
            d.text((50, yy), text, font=f14, fill=TEXT)

    def _circle(self, n, mx, my):
        d = self.d
        d.ellipse((mx - 11, my - 11, mx + 11, my + 11), fill=ORANGE)
        t = str(n)
        tw = d.textlength(t, font=fmark)
        d.text((mx - tw / 2, my - 9), t, font=fmark, fill=(0, 0, 0))

    def save(self, name):
        for n, mx, my in self.marks:
            self._circle(n, mx, my)
        path = OUT / name
        self.im.save(path)
        print(path, self.im.size)


TREE = [(0, "▾", "T.16000M", True, False), (1, "▾", "Buttons", False, False),
        (2, " ", "Button 2", False, False), (2, " ", "Button 3", False, True), (2, " ", "Button 4", False, False),
        (1, "▸", "Axes (4)", False, False), (0, "▸", "TWCS Throttle", True, False),
        (0, "▾", "Modes", True, False), (1, " ", "Default", False, False), (1, " ", "Combat", False, False),
        (0, "▸", "Outputs (vJoy 1)", True, False)]


def piece_path(p, x0, y0, state="idle"):
    """Smart Toggle -> Condition (mode is Combat?) -> vJoy 5 / F5, starting at x0."""
    s = p.node(x0, y0, "Smart Toggle", "off", state, "action")
    c = p.node(x0 + 190, y0, "Condition", "mode is Combat?", state, "action", outs=["true", "false"], minw=170)
    v = p.node(x0 + 400, y0 - 40, "Map to vJoy", "vJoy 1 · Button 5", state, "output")
    k = p.node(x0 + 400, y0 + 50, "Map to Keyboard", "F5", state, "output")
    p.link(s["out"], c["in"], state)
    p.link(c["true"], v["in"], state)
    p.link(c["false"], k["in"], state)
    return s, c, v, k


