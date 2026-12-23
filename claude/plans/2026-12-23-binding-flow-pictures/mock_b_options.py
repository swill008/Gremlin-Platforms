"""BINDING-FLOW (to-do 249), decision B: how mode, claim and pause appear in the chart.
Three pictures, one per option, on the same example, in the concept picture's dark style.
A concept for choosing, not a layout to approve.
Run: python -I mock_b_options.py <out folder>"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

OUT = Path(sys.argv[1])
W, H = 1500, 860
BG, LANE, CARD, BORDER = (0, 0, 0), (17, 17, 20), (36, 36, 41), (63, 63, 70)
TEXT, MUTED, DIM = (232, 232, 236), (150, 150, 158), (95, 95, 102)
BLUE, GREEN, RED, AMBER, ORANGE = (98, 130, 255), (72, 200, 120), (225, 80, 80), (232, 196, 110), (251, 191, 36)
F = "C:/Windows/Fonts/"
f12 = ImageFont.truetype(F + "segoeui.ttf", 13)
f14 = ImageFont.truetype(F + "segoeui.ttf", 15)
f14b = ImageFont.truetype(F + "seguisb.ttf", 15)
f16b = ImageFont.truetype(F + "seguisb.ttf", 17)
fmark = ImageFont.truetype(F + "seguisb.ttf", 14)
fmono = ImageFont.truetype(F + "consola.ttf", 13)

FILL = {"input": (30, 38, 60), "gate": (34, 34, 40), "action": CARD, "output": (30, 44, 36)}
EDGE = {"on": GREEN, "off": RED, "idle": BORDER, "warn": RED, "new": ORANGE, "amber": AMBER}


class Pic:
    def __init__(self, title, subtitle):
        self.im = Image.new("RGB", (W, H), BG)
        self.d = ImageDraw.Draw(self.im)
        self.marks = []
        self.d.rectangle((0, 0, W, 52), fill=(24, 24, 27))
        self.d.text((16, 6), title, font=f16b, fill=TEXT)
        self.d.text((16, 30), subtitle, font=f12, fill=MUTED)

    def lane(self, y0, y1, label):
        d = self.d
        d.rectangle((10, y0, W - 10, y1), fill=LANE, outline=BORDER)
        d.text((20, y0 + 6), label, font=f12, fill=MUTED)

    def dashed_box(self, box, col, width=2, dash=7, gap=5):
        x0, y0, x1, y1 = box
        d = self.d
        for (ax, ay, bx, by) in ((x0, y0, x1, y0), (x1, y0, x1, y1), (x1, y1, x0, y1), (x0, y1, x0, y0)):
            length = max(abs(bx - ax), abs(by - ay))
            pos = 0
            while pos < length:
                end = min(pos + dash, length)
                t0, t1 = pos / length, end / length
                d.line((ax + (bx - ax) * t0, ay + (by - ay) * t0, ax + (bx - ax) * t1, ay + (by - ay) * t1),
                       fill=col, width=width)
                pos += dash + gap

    def node(self, x, y, title, sub, state="idle", kind="action", dashed=False, minw=130, outs=None):
        d = self.d
        w = max(minw, int(max(d.textlength(title, font=f14b), d.textlength(sub, font=f12))) + 30)
        col = EDGE[state]
        box = (x, y, x + w, y + 58)
        if dashed:
            d.rectangle(box, fill=FILL[kind])
            self.dashed_box(box, col)
        else:
            d.rounded_rectangle(box, radius=8, fill=FILL[kind], outline=col, width=2)
        d.text((x + 12, y + 8), title, font=f14b, fill=TEXT)
        d.text((x + 12, y + 32), sub, font=f12, fill=MUTED)
        d.ellipse((x - 6, y + 23, x + 6, y + 35), fill=col)
        ports = {"in": (x, y + 29)}
        if outs:
            for i, name in enumerate(outs):
                py = y + 16 + i * 26
                d.ellipse((x + w - 6, py - 6, x + w + 6, py + 6), fill=col)
                d.text((x + w + 9, py - 17), name, font=f12, fill=MUTED)
                ports[name] = (x + w, py)
        else:
            d.ellipse((x + w - 6, y + 23, x + w + 6, y + 35), fill=col)
            ports["out"] = (x + w, y + 29)
        ports["box"] = box
        return ports

    def link(self, a, b, state="idle", label=None):
        d = self.d
        col = {"on": GREEN, "idle": (90, 90, 98), "off": (110, 50, 50), "warn": RED}[state]
        (x1, y1), (x2, y2) = a, b
        pts = []
        for i in range(41):
            t = i / 40
            cx = x1 + (x2 - x1) * 0.5
            bx = (1 - t) ** 3 * x1 + 3 * (1 - t) ** 2 * t * cx + 3 * (1 - t) * t ** 2 * cx + t ** 3 * x2
            by = (1 - t) ** 3 * y1 + 3 * (1 - t) ** 2 * t * y1 + 3 * (1 - t) * t ** 2 * y2 + t ** 3 * y2
            pts.append((bx, by))
        d.line(pts, fill=col, width=3, joint="curve")
        if label:
            mx, my = pts[12]
            tw = d.textlength(label, font=fmono)
            d.rounded_rectangle((mx - tw / 2 - 5, my - 9, mx + tw / 2 + 5, my + 8), radius=6, fill=(20, 20, 24), outline=col)
            d.text((mx - tw / 2, my - 8), label, font=fmono, fill=TEXT)

    def note(self, x, y, text, col=MUTED):
        self.d.text((x, y), text, font=f12, fill=col)

    def mark(self, n, x, y):
        self.marks.append((n, x, y))

    def legend(self, rows):
        d = self.d
        y0 = H - 30 - 24 * len(rows)
        d.line((10, y0 - 12, W - 10, y0 - 12), fill=BORDER)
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


def key_legend(p, y):
    """The dashed / solid key, top right."""
    d = p.d
    p.dashed_box((W - 380, y, W - 350, y + 18), MUTED)
    d.text((W - 340, y), "drawn from the profile and setup, not saved", font=f12, fill=MUTED)
    d.rounded_rectangle((W - 380, y + 24, W - 350, y + 42), radius=4, outline=MUTED, width=2)
    d.text((W - 340, y + 24), "a saved box", font=f12, fill=MUTED)


# ---------------------------------------------------------------- option a
p = Pic("Decision B · option a) recommended: mode stays where a binding lives; gates drawn, not saved; Condition gets a mode test",
        "Same example in all three pictures: modes Default and Combat (Combat inherits from Default); the profile is running in Combat.")
key_legend(p, 64)
p.lane(110, 410, "Mode Default")
b1 = p.node(40, 150, "EVO R · Button 1", "pressed", "on", "input")
m1 = p.node(240, 150, "Mode: Default", "inherited by Combat: active", "on", "gate", dashed=True)
c1 = p.node(500, 150, "Claim", "claimed: EVO R module", "on", "gate", dashed=True)
s1 = p.node(720, 150, "Smart Toggle", "on (one memory)", "on", "action")
k1 = p.node(910, 150, "Condition", "mode is Combat?  yes", "on", "gate", outs=["true", "false"], minw=200)
v1 = p.node(1200, 120, "Map to vJoy", "vJoy 1 · Button 5", "on", "output")
f1 = p.node(1200, 210, "Map to Keyboard", "F5", "idle", "output")
p.link(b1["out"], m1["in"], "on")
p.link(m1["out"], c1["in"], "on")
p.link(c1["out"], s1["in"], "on")
p.link(s1["out"], k1["in"], "on")
p.link(k1["true"], v1["in"], "on")
p.link(k1["false"], f1["in"], "idle")
p.d.rounded_rectangle((k1["box"][0] - 4, k1["box"][1] - 4, k1["box"][2] + 4, k1["box"][3] + 4), radius=10, outline=ORANGE, width=2)
p.mark(2, k1["box"][0] + 30, k1["box"][1] - 4)
p.mark(1, m1["box"][0] + 20, m1["box"][1] - 4)

b2 = p.node(40, 310, "EVO R · Button 2", "—", "idle", "input")
m2 = p.node(240, 310, "Mode: Default", "replaced in Combat", "idle", "gate", dashed=True)
c2 = p.node(500, 310, "Claim", "claimed: EVO R module", "idle", "gate", dashed=True)
pz = p.node(720, 310, "Pause", "shown only while paused", "amber", "gate", dashed=True)
f2 = p.node(960, 310, "Map to Keyboard", "F6", "idle", "output")
p.link(b2["out"], m2["in"])
p.link(m2["out"], c2["in"])
p.link(c2["out"], pz["in"])
p.link(pz["out"], f2["in"])
p.mark(5, pz["box"][0] + 20, pz["box"][1] - 4)

p.lane(430, 700, "Mode Combat · inherits from Default")
gh = p.node(40, 470, "Button 1 · inherited from Default", "runs Default's path above (no box of its own)", "on", "input",
            dashed=True, minw=380)
p.mark(3, gh["box"][2] - 10, gh["box"][1] - 4)
b3 = p.node(40, 600, "EVO R · Button 2", "Combat's own: replaces Default's", "idle", "input")
m3 = p.node(330, 600, "Mode: Combat", "active", "on", "gate", dashed=True)
c3 = p.node(560, 600, "Claim", "claimed: EVO R module", "idle", "gate", dashed=True)
v3 = p.node(780, 600, "Map to vJoy", "vJoy 1 · Button 6", "idle", "output")
p.link(b3["out"], m3["in"])
p.link(m3["out"], c3["in"])
p.link(c3["out"], v3["in"])
p.mark(4, b3["box"][2] - 10, b3["box"][1] - 4)
p.legend([
    (1, "Mode, Claim and Pause are drawn gates (dashed): they come from the profile, the module files and the run; nothing new is saved."),
    (2, "New: the Condition box can test the current mode (several modes with Any), so a shared path can still split by mode."),
    (3, "Inheritance as today: Combat has no Button 1 of its own, so it runs Default's path; the mode test sends vJoy 5 in Combat."),
    (4, "Override as today, automatic: Combat's own Button 2 replaces Default's, so F6 is not sent in Combat."),
    (5, "The Pause gate appears only while the profile is paused; boxes that keep running (Pause / Resume, Load Profile) are marked."),
])
p.save("b-option-a.png")

# ---------------------------------------------------------------- option b
p = Pic("Decision B · option b): as a), without the mode test",
        "Same example: modes Default and Combat (Combat inherits from Default); the profile is running in Combat.")
key_legend(p, 64)
p.lane(110, 410, "Mode Default")
b1 = p.node(40, 150, "EVO R · Button 1", "—", "idle", "input")
m1 = p.node(240, 150, "Mode: Default", "replaced in Combat", "idle", "gate", dashed=True)
c1 = p.node(500, 150, "Claim", "claimed: EVO R module", "idle", "gate", dashed=True)
s1 = p.node(720, 150, "Smart Toggle", "memory 1", "idle", "action")
f1 = p.node(910, 150, "Map to Keyboard", "F5", "idle", "output")
p.link(b1["out"], m1["in"])
p.link(m1["out"], c1["in"])
p.link(c1["out"], s1["in"])
p.link(s1["out"], f1["in"])
b2 = p.node(40, 310, "EVO R · Button 2", "—", "idle", "input")
m2 = p.node(240, 310, "Mode: Default", "inherited by Combat", "idle", "gate", dashed=True)
c2 = p.node(500, 310, "Claim", "claimed: EVO R module", "idle", "gate", dashed=True)
f2 = p.node(720, 310, "Map to Keyboard", "F6", "idle", "output")
p.link(b2["out"], m2["in"])
p.link(m2["out"], c2["in"])
p.link(c2["out"], f2["in"])

p.lane(430, 700, "Mode Combat · inherits from Default")
b3 = p.node(40, 480, "EVO R · Button 1", "Combat's own copy of the path", "on", "input")
m3 = p.node(330, 480, "Mode: Combat", "active", "on", "gate", dashed=True)
c3 = p.node(560, 480, "Claim", "claimed: EVO R module", "on", "gate", dashed=True)
s3 = p.node(780, 480, "Smart Toggle", "memory 2: a second toggle", "warn", "action")
v3 = p.node(1050, 480, "Map to vJoy", "vJoy 1 · Button 5", "on", "output")
p.link(b3["out"], m3["in"], "on")
p.link(m3["out"], c3["in"], "on")
p.link(c3["out"], s3["in"], "on")
p.link(s3["out"], v3["in"], "on")
p.mark(1, s3["box"][0] + 20, s3["box"][1] - 4)
p.note(780, 548, "Switching mode switches to a different toggle: Combat's is off while Default's is on.", RED)
p.legend([
    (None, "The gates are drawn exactly as in a); nothing new is saved."),
    (1, "No mode test: to send vJoy 5 in Combat but F5 elsewhere, Combat needs its own Button 1 path with its own Smart Toggle,"),
    (None, "      so the two modes no longer share one memory. A box shared across modes always does the same thing in every mode."),
])
p.save("b-option-b.png")

# ---------------------------------------------------------------- option c
p = Pic("Decision B · option c): mode becomes a box you place anywhere; bindings no longer belong to a mode",
        "Same example: modes Default and Combat; the profile is running in Combat. No mode lanes: every path is one canvas.")
key_legend(p, 64)
p.lane(110, 690, "All modes (no lanes)")
b1 = p.node(40, 160, "EVO R · Button 1", "pressed", "on", "input")
c1 = p.node(240, 160, "Claim", "claimed: EVO R module", "on", "gate", dashed=True)
s1 = p.node(460, 160, "Smart Toggle", "on (one memory)", "on", "action")
mc = p.node(720, 110, "Mode is", "Combat  (saved box)", "on", "gate")
mn = p.node(720, 220, "Mode is not", "Combat  (saved box)", "off", "gate")
v1 = p.node(960, 110, "Map to vJoy", "vJoy 1 · Button 5", "on", "output")
f1 = p.node(960, 220, "Map to Keyboard", "F5", "idle", "output")
p.link(b1["out"], c1["in"], "on")
p.link(c1["out"], s1["in"], "on")
p.link(s1["out"], mc["in"], "on", "1")
p.link(s1["out"], mn["in"], "on", "2")
p.link(mc["out"], v1["in"], "on")
p.link(mn["out"], f1["in"], "off")
p.mark(1, mc["box"][0] + 20, mc["box"][1] - 4)

b2 = p.node(40, 440, "EVO R · Button 2", "pressed", "on", "input")
c2 = p.node(240, 440, "Claim", "claimed: EVO R module", "on", "gate", dashed=True)
m6 = p.node(460, 390, "Mode is", "Combat  (saved box)", "on", "gate")
mx = p.node(460, 500, "Mode is not", "Combat  (you add this by hand)", "warn", "gate")
v6 = p.node(760, 390, "Map to vJoy", "vJoy 1 · Button 6", "on", "output")
f6 = p.node(760, 500, "Map to Keyboard", "F6", "idle", "output")
p.link(b2["out"], c2["in"], "on")
p.link(c2["out"], m6["in"], "on", "1")
p.link(c2["out"], mx["in"], "on", "2")
p.link(m6["out"], v6["in"], "on")
p.link(mx["out"], f6["in"], "off")
p.mark(2, mx["box"][2] - 10, mx["box"][1] - 4)
p.note(460, 568, "Without this box, F6 would also be sent in Combat: an override is no longer automatic.", RED)
pz = p.node(1060, 440, "Pause", "shown only while paused", "amber", "gate", dashed=True)
p.legend([
    (1, "Mode boxes are saved boxes, placed anywhere on a path; one box can tick several modes."),
    (2, "Inheritance's automatic override is gone: every 'only in this mode' needs its 'not in that mode' box added by hand."),
    (3, "Redesigned with it: the List view (today it shows the current mode's bindings), Device Packs (they carry the mode tree)"),
    (None, "      and the rule that releasing a control stops its held macro even after a mode change (06 S38). About one extra batch."),
])
p.mark(3, W - 60, 140)
p.note(W - 330, 128, "no List view by mode, no mode tree", MUTED)
p.save("b-option-c.png")
