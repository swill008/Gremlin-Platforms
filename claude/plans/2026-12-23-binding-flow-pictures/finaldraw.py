"""BINDING-FLOW (to-do 249), final screens (2026-12-23): shared drawing for every Binding Flow Editor screen.

The frame is the real Device Mapping Editor (dme-reference-editing.png, captured from the installed 2.0.7
through gremlin-ctl) with the Flow editor's panels painted on: the approved look (flow-dme-style.png).
example() draws one example profile the same way on every screen, in the editing, running or Preview state:

  Mode Default
    T.16000M Button 3: Tempo; short -> Smart Toggle -> Map to vJoy (vJoy 1 Button 5);
                       long -> Map to Keyboard (F5) -> Wait (200 ms, while held) -> back to Map to Keyboard
    T.16000M Button 2: Condition (T.16000M Button 5 held?); true -> Map to vJoy (vJoy 1 Button 7); nothing on false
    T.16000M X Axis:   Response Curve (gentle centre) -> Map to vJoy (vJoy 1 X Axis)
  Mode Combat, inherits from Default
    Button 2, Button 3, X Axis inherited (no boxes of their own)
    T.16000M Button 4: Map to vJoy (vJoy 1 Button 6), Combat's own

Every path is drawn with its read-only gates (decision B): Mode, then Claim. Used by final_NN_*.py."""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE

MENU, PANEL, HEAD, FIELD, BORDER, STATUS = (17, 17, 19), (24, 24, 27), (39, 39, 42), (0, 0, 0), (82, 82, 91), (31, 31, 31)
TEXT, MUTED, DIM = (228, 228, 231), (150, 150, 158), (100, 100, 108)
BLUE, GREEN, AMBER, ORANGE, RED = (52, 98, 235), (72, 200, 120), (232, 196, 110), (251, 191, 36), (225, 80, 80)
CANVAS, DOT, LANE = (46, 46, 48), (60, 60, 64), (38, 38, 41)
EDGE, GATE, WIRE, SELBG = (150, 158, 175), (90, 90, 100), (190, 190, 196), (40, 52, 98)
F = "C:/Windows/Fonts/"
f15 = ImageFont.truetype(F + "segoeui.ttf", 16)
f18 = ImageFont.truetype(F + "segoeui.ttf", 19)
f20 = ImageFont.truetype(F + "segoeui.ttf", 21)
f20b = ImageFont.truetype(F + "seguisb.ttf", 21)
f22 = ImageFont.truetype(F + "segoeui.ttf", 23)
fT = ImageFont.truetype(F + "seguisb.ttf", 19)
fS = ImageFont.truetype(F + "segoeui.ttf", 16)
fsym = ImageFont.truetype(F + "seguisym.ttf", 19)
fmark = ImageFont.truetype(F + "seguisb.ttf", 18)

TREE = [(0, "▾", "T.16000M", True), (1, "▾", "Buttons (16)", False), (2, "", "Button 1", False), (2, "", "Button 2", False),
        (2, "", "Button 3", False), (2, "", "Button 4", False), (2, "", "…", False), (1, "▸", "Axes (4)", False),
        (1, "▸", "Hat", False), (0, "▸", "TWCS Throttle", True), (0, "▸", "VKBSim NXT SEM THQ FSM.GA", True),
        (0, "▸", "Logical Device", True), (0, "▾", "Modes", True), (1, "", "Default", False),
        (1, "", "Combat (inherits Default)", False), (0, "▸", "Outputs (vJoy 1-3)", True)]
# the ten starter flows (L.2); the docked panel shows those that fit the picked control (a button here)
FLOWS = [("Toggle on press", "Simple", "button"), ("Short / long press", "Simple", "button"),
         ("Double tap for a second button", "Simple", "button"), ("Hold to repeat a key", "Simple", "button"),
         ("Mode shift", "Advanced", "button"), ("Cycle through modes", "Advanced", "button"),
         ("Axis curve (gentle center)", "Simple", "axis"), ("Axis with a precision button", "Advanced", "axis"),
         ("Throttle detents", "Advanced", "axis"), ("Two-stage trigger", "Advanced", "button")]
# columns of the example: control, Mode gate, Claim gate, then the actions
X0, X1, X2, X3, X4, X5 = 465, 710, 935, 1135, 1385, 1590


class Screen:
    """The editor window: menu bar, Setup panel, canvas, docked Action Library, status bar, legend band."""

    def __init__(self, run_text="Not running", run_col=MUTED, tree_sel="Button 3", fits="Fits: Button 3 (a button)",
                 lib_dim=False, mine_open=False, legend_h=215):
        src = Image.open(HERE / "dme-reference-editing.png").convert("RGB")
        self.SW, self.SH = src.size
        self.im = Image.new("RGB", (self.SW, self.SH + legend_h), (0, 0, 0))
        self.im.paste(src, (0, 0))
        self.d = ImageDraw.Draw(self.im)
        self.marks = []
        d = self.d
        # menu bar: File Edit View Insert Arrange Help (the editor's Leader and Format go); run state at the right
        d.rectangle((440, 4, 760, 44), fill=MENU)
        d.text((451, 10), "Help", font=f22, fill=TEXT)
        d.rectangle((1900, 4, 2271, 46), fill=MENU)
        d.text((2256 - d.textlength(run_text, font=f22), 10), run_text, font=f22, fill=run_col)
        self._setup(tree_sel)
        d.rectangle((436, 93, 1806, 1159), fill=CANVAS)
        for gx in range(450, 1806, 30):
            for gy in range(105, 1159, 30):
                d.point((gx, gy), fill=DOT)
        self._library(fits, lib_dim, mine_open)

    # ---------------------------------------------------------------- frame parts
    def _setup(self, sel):
        d = self.d
        d.rectangle((10, 56, 300, 88), fill=HEAD)
        d.text((17, 59), "Setup", font=f20b, fill=TEXT)
        d.rectangle((8, 98, 384, 1166), fill=PANEL)
        d.rectangle((14, 104, 372, 146), fill=FIELD, outline=BORDER)
        d.text((24, 112), "Find a control…", font=f20, fill=DIM)
        x = 14
        for t, on in (("All", True), ("Bound", False), ("Not bound", False)):
            w = d.textlength(t, font=f18) + 24
            d.rounded_rectangle((x, 158, x + w, 190), radius=6, fill=BLUE if on else (30, 30, 34), outline=None if on else BORDER)
            d.text((x + 12, 162), t, font=f18, fill=TEXT)
            x += w + 8
        y = 206
        for lvl, arrow, name, bold in TREE:
            if name == sel:
                d.rectangle((10, y - 4, 382, y + 30), fill=SELBG)
            if arrow:
                d.text((18 + lvl * 22, y), arrow, font=fsym, fill=MUTED)
            d.text((40 + lvl * 22, y), name, font=f20b if bold else f20, fill=TEXT)
            y += 38
        d.text((18, y + 14), "Drag a control onto the chart", font=f15, fill=MUTED)
        d.text((18, y + 36), "or onto an open end.", font=f15, fill=MUTED)

    def _chips(self, xs, yrow, items):
        d = self.d
        x = xs
        for t, on in items:
            w = d.textlength(t, font=f18) + 20
            d.rounded_rectangle((x, yrow, x + w, yrow + 30), radius=4, fill=BLUE if on else (30, 30, 34), outline=None if on else BORDER)
            d.text((x + 10, yrow + 3), t, font=f18, fill=TEXT)
            x += w + 6

    def _library(self, fits, dim, mine_open):
        d = self.d
        d.rectangle((1832, 56, 2200, 88), fill=HEAD)
        d.text((1838, 59), "Action Library", font=f20b, fill=TEXT)
        d.rectangle((1828, 96, 2264, 1166), fill=PANEL)
        w = d.textlength("Open Library", font=f18) + 30
        d.rounded_rectangle((2258 - w, 100, 2258, 134), radius=4, fill=(51, 51, 51))
        d.text((2258 - w + 15, 105), "Open Library", font=f18, fill=TEXT)
        d.rectangle((1832, 142, 2258, 180), fill=FIELD, outline=BORDER)
        d.text((1842, 148), "Find an action or a flow…", font=f20, fill=DIM)
        d.text((1832, 192), "Show:", font=f18, fill=MUTED)
        self._chips(1890, 188, (("All", True), ("Actions", False), ("Flows", False)))
        d.text((1832, 228), "Level:", font=f18, fill=MUTED)
        self._chips(1890, 224, (("Any", True), ("Simple", False), ("Advanced", False)))
        d.rounded_rectangle((1832, 262, 2258, 292), radius=4, fill=(30, 30, 34), outline=BORDER)
        d.text((1842, 265), fits, font=f18, fill=(150, 175, 255))
        fit = [(n, lv) for n, lv, kind in FLOWS if kind == "button"]
        rows = [("▸", "Plain actions", None), ("▾", "Built-in flows (%d)" % len(fit), None)]
        rows += [("", n, lv) for n, lv in fit]
        if mine_open:
            rows += [("▾", "Mine (1)", None), ("new", "Short toggles, long repeats", "Advanced")]
        else:
            rows += [("▸", "Mine (0)", None)]
        rows += [("▸", "Imported (1)", None)]
        y = 306
        for arrow, name, lvl in rows:
            if arrow == "more":
                d.text((1866, y + 4), name, font=f18, fill=MUTED)
            elif arrow in ("▸", "▾"):
                d.text((1840, y + 4), arrow, font=fsym, fill=MUTED)
                d.text((1866, y + 4), name, font=f20b, fill=TEXT)
            else:
                if arrow == "new":
                    d.rectangle((1832, y, 2258, y + 36), fill=SELBG)
                for gy in (y + 10, y + 17, y + 24):
                    for gx in (1842, 1849):
                        d.ellipse((gx - 2, gy - 2, gx + 2, gy + 2), fill=MUTED)
                d.text((1866, y + 4), name if len(name) < 24 else name[:22] + "…", font=f20, fill=DIM if dim else TEXT)
                col = GREEN if lvl == "Simple" else AMBER
                tw = d.textlength(lvl, font=f15) + 16
                d.rounded_rectangle((2210 - tw, y + 6, 2210, y + 30), radius=12, outline=col, width=2)
                d.text((2210 - tw + 8, y + 8), lvl, font=f15, fill=col)
                d.ellipse((2222, y + 8, 2246, y + 32), outline=MUTED, width=2)
                d.text((2231, y + 8), "i", font=f18, fill=MUTED)
            y += 39
        d.text((1838, y + 14), "Drag a row onto the chart or onto a", font=f15, fill=MUTED)
        d.text((1838, y + 36), "control's box. (i): more in the Library.", font=f15, fill=MUTED)

    def status(self, text):
        self.d.rectangle((0, 1172, 1500, self.SH), fill=STATUS)
        self.d.text((10, 1178), text, font=f18, fill=TEXT)

    # ---------------------------------------------------------------- canvas parts
    def lane(self, y0, y1, label):
        self.d.rounded_rectangle((450, y0, 1792, y1), radius=10, fill=LANE, outline=(70, 70, 76))
        self.d.text((466, y0 + 8), label, font=f18, fill=MUTED)

    def box(self, x, y, title, sub, kind="action", edge=EDGE, outs=None, w=None, dashed=False, sub_col=MUTED):
        d = self.d
        fill = {"input": (20, 24, 36), "gate": (24, 24, 28), "action": (22, 22, 26), "output": (20, 30, 26)}[kind]
        w = max(w or 0, int(max(d.textlength(title, font=fT), d.textlength(sub, font=fS))) + 30)
        h = 70
        b = (x, y, x + w, y + h)
        if dashed:
            d.rectangle(b, fill=fill)
            for (ax, ay, bx, by) in ((b[0], b[1], b[2], b[1]), (b[2], b[1], b[2], b[3]), (b[2], b[3], b[0], b[3]), (b[0], b[3], b[0], b[1])):
                n = int(max(abs(bx - ax), abs(by - ay)) // 11)
                for i in range(0, n, 2):
                    t0, t1 = i / n, (i + 1) / n
                    d.line((ax + (bx - ax) * t0, ay + (by - ay) * t0, ax + (bx - ax) * t1, ay + (by - ay) * t1), fill=edge, width=3)
        else:
            d.rounded_rectangle(b, radius=24, fill=fill, outline=edge, width=3)
        d.text((x + 14, y + 8), title, font=fT, fill=TEXT)
        d.text((x + 14, y + 40), sub, font=fS, fill=sub_col)
        d.ellipse((x - 7, y + 28, x + 7, y + 42), fill=edge)
        ports = {"in": (x, y + 35), "box": b}
        if outs:
            for i, name in enumerate(outs):
                py = y + 20 + i * 30
                d.ellipse((x + w - 7, py - 7, x + w + 7, py + 7), fill=edge)
                d.text((x + w - 14 - d.textlength(name, font=f15), py - 11), name, font=f15, fill=MUTED)
                ports[name] = (x + w, py)
        else:
            d.ellipse((x + w - 7, y + 28, x + w + 7, y + 42), fill=edge)
            ports["out"] = (x + w, y + 35)
        return ports

    def wire(self, a, b, col=WIRE, width=4):
        (x1, y1), (x2, y2) = a, b
        if x2 - x1 < 18:
            print("WARNING: tight or backward connection", a, b)
        pts = []
        for i in range(41):
            t = i / 40
            cx = x1 + (x2 - x1) * 0.5
            bx = (1 - t) ** 3 * x1 + 3 * (1 - t) ** 2 * t * cx + 3 * (1 - t) * t ** 2 * cx + t ** 3 * x2
            by = (1 - t) ** 3 * y1 + 3 * (1 - t) ** 2 * t * y1 + 3 * (1 - t) * t ** 2 * y2 + t ** 3 * y2
            pts.append((bx, by))
        self.d.line(pts, fill=col, width=width, joint="curve")
        return pts

    def loop(self, out, into, bottom, col=WIRE, width=4):
        (lx, ly), (kx, ky) = out, into
        self.d.line([(lx, ly), (lx + 14, ly), (lx + 14, bottom), (kx - 24, bottom), (kx - 24, ky), (kx, ky)], fill=col, width=width, joint="curve")

    def tag(self, x, y, text, col=GREEN):
        w = self.d.textlength(text, font=f18) + 20
        self.d.rounded_rectangle((x, y, x + w, y + 28), radius=10, fill=(22, 36, 28), outline=col, width=2)
        self.d.text((x + 10, y + 2), text, font=f18, fill=TEXT)

    def outline(self, b, col=BLUE, pad=5, width=4):
        self.d.rounded_rectangle((b[0] - pad, b[1] - pad, b[2] + pad, b[3] + pad), radius=28, outline=col, width=width)

    def bang(self, b):
        """The logic checker's amber mark on a box's top-right corner."""
        x, y = b[2] - 4, b[1] - 4
        self.d.ellipse((x - 14, y - 14, x + 14, y + 14), fill=(60, 48, 20), outline=AMBER, width=2)
        self.d.text((x - 3, y - 13), "!", font=fmark, fill=AMBER)

    def note(self, x, y, lines, col=AMBER, fill=(44, 38, 24)):
        w = max(self.d.textlength(t, font=f18) for t in lines) + 28
        h = 14 + 26 * len(lines)
        self.d.rounded_rectangle((x, y, x + w, y + h), radius=6, fill=fill, outline=col, width=2)
        for i, t in enumerate(lines):
            self.d.text((x + 14, y + 7 + i * 26), t, font=f18, fill=TEXT)
        return (x, y, x + w, y + h)

    def mark(self, n, x, y):
        self.marks.append((n, x, y))

    # ---------------------------------------------------------------- dialogs over the canvas
    def dialog(self, x0, y0, x1, y1, title):
        d = self.d
        d.rectangle((x0 + 8, y0 + 8, x1 + 8, y1 + 8), fill=(0, 0, 0))
        d.rectangle((x0, y0, x1, y1), fill=(24, 24, 27), outline=BORDER, width=2)
        d.rectangle((x0, y0, x1, y0 + 44), fill=HEAD)
        d.text((x0 + 16, y0 + 10), title, font=f20b, fill=TEXT)
        d.text((x1 - 36, y0 + 8), "✕", font=fsym, fill=MUTED)

    def button(self, x1, y, label, primary=False):
        d = self.d
        w = d.textlength(label, font=f20) + 34
        d.rounded_rectangle((x1 - w, y, x1, y + 40), radius=4, fill=BLUE if primary else (51, 51, 51))
        d.text((x1 - w + 17, y + 7), label, font=f20, fill=(255, 255, 255) if primary else TEXT)
        return x1 - w - 10

    def field(self, x, y, w, text, h=38, outline=BORDER):
        self.d.rectangle((x, y, x + w, y + h), fill=FIELD, outline=outline)
        self.d.text((x + 12, y + 7), text, font=f20, fill=TEXT)

    def radio(self, x, y, label, on):
        d = self.d
        d.ellipse((x, y + 4, x + 22, y + 26), outline=MUTED, width=2)
        if on:
            d.ellipse((x + 6, y + 10, x + 16, y + 20), fill=BLUE)
        d.text((x + 32, y + 1), label, font=f20, fill=TEXT)

    def tick(self, x, y, label, on=True):
        d = self.d
        d.rounded_rectangle((x, y + 3, x + 24, y + 27), radius=4, fill=BLUE if on else None, outline=None if on else MUTED, width=2)
        if on:
            d.text((x + 3, y), "✓", font=fsym, fill=(255, 255, 255))
        d.text((x + 36, y + 1), label, font=f20, fill=TEXT)

    # ---------------------------------------------------------------- finish
    def save(self, name, notes):
        d = self.d
        yy = self.SH + 10
        for n, t in notes:
            if n is not None:
                d.ellipse((14, yy + 2, 38, yy + 26), fill=ORANGE)
                d.text((26 - d.textlength(str(n), font=fmark) / 2, yy + 3), str(n), font=fmark, fill=(0, 0, 0))
            d.text((50, yy + 2), t, font=f18, fill=TEXT)
            yy += 25
        if yy > self.im.size[1]:
            print("WARNING: legend runs past the picture", yy, self.im.size[1])
        for n, mx, my in self.marks:
            d.ellipse((mx - 14, my - 14, mx + 14, my + 14), fill=ORANGE)
            d.text((mx - d.textlength(str(n), font=fmark) / 2, my - 12), str(n), font=fmark, fill=(0, 0, 0))
        (OUT / "final").mkdir(exist_ok=True)
        self.im.save(OUT / "final" / name)
        print(OUT / "final" / name, self.im.size)


def example(s, state="edit", top=118, b4_out="vJoy 1 · Button 6"):
    """Draws the example profile in one state and returns its boxes by name.
    edit: the profile is stopped, nothing lit. run: running in Default, the last presses lit (decision G).
    preview: Preview with Combat picked (decision H)."""
    run, pre = state == "run", state == "preview"
    lit = GREEN if (run or pre) else None

    def e(on):
        return GREEN if (on and lit) else EDGE

    def ge(on):
        return GREEN if (on and lit) else GATE

    B = {}
    # ---- Mode Default
    bottom = top + 545
    s.lane(top, bottom, {"edit": "Mode Default", "run": "Mode Default (current)",
                         "preview": "Mode Default · inherited by Combat"}[state])
    gate_sub = "inherited by Combat" if pre else "active"
    claim_sub = "claimed: T.16000M"
    yT, yM, yL = top + 40, top + 120, top + 205
    # Button 3: Tempo, short -> Smart Toggle -> vJoy 1 Button 5, long -> Map to Keyboard -> Wait (loop)
    short_on, long_on = run, pre
    B["b3"] = s.box(X0, yM, "T.16000M · Button 3", {"edit": "your control", "run": "pressed", "preview": "held (click to release)"}[state],
                    "input", edge=e(True))
    B["mg3"] = s.box(X1, yM, "Mode: Default", gate_sub, "gate", edge=ge(True), dashed=True)
    B["cl3"] = s.box(X2, yM, "Claim", claim_sub, "gate", edge=ge(True), dashed=True)
    B["tp"] = s.box(X3, yM, "Tempo", {"edit": "short 300 ms", "run": "short press", "preview": "long (held 0.6 s)"}[state],
                    "action", edge=e(True), outs=["short", "long"], w=190)
    B["st"] = s.box(X4, yT, "Smart Toggle", "now on" if run else "one memory", "action", edge=e(short_on))
    B["v5"] = s.box(X5, yT, "Map to vJoy", "vJoy 1 · Button 5 = on" if run else "vJoy 1 · Button 5", "output", edge=e(short_on))
    B["k5"] = s.box(X4, yL, "Map to Keyboard", "would press F5" if pre else "F5", "output", edge=e(long_on))
    B["wt"] = s.box(X5, yL, "Wait", "round 3 · while held" if pre else "200 ms · while held", "action", edge=e(long_on))
    w_on = 5 if lit else 4
    s.wire(B["b3"]["out"], B["mg3"]["in"], e(True) if lit else WIRE, w_on)
    s.wire(B["mg3"]["out"], B["cl3"]["in"], e(True) if lit else WIRE, w_on)
    s.wire(B["cl3"]["out"], B["tp"]["in"], e(True) if lit else WIRE, w_on)
    B["short_wire"] = s.wire(B["tp"]["short"], B["st"]["in"], GREEN if short_on else WIRE, 5 if short_on else 4)
    s.wire(B["st"]["out"], B["v5"]["in"], GREEN if short_on else WIRE, 5 if short_on else 4)
    s.wire(B["tp"]["long"], B["k5"]["in"], GREEN if long_on else WIRE, 5 if long_on else 4)
    s.wire(B["k5"]["out"], B["wt"]["in"], GREEN if long_on else WIRE, 5 if long_on else 4)
    s.loop(B["wt"]["out"], B["k5"]["in"], yL + 92, GREEN if long_on else WIRE, 5 if long_on else 4)
    s.d.text((X4 + 196, yL + 96), "loops through the Wait box", font=f15, fill=GREEN if long_on else MUTED)
    # Button 2: Condition, true -> vJoy 1 Button 7, nothing on false
    yB = top + 340
    cond_true = pre
    B["b2"] = s.box(X0, yB, "T.16000M · Button 2", {"edit": "your control", "run": "pressed", "preview": "pressed (click)"}[state],
                    "input", edge=e(True))
    B["mg2"] = s.box(X1, yB, "Mode: Default", gate_sub, "gate", edge=ge(True), dashed=True)
    B["cl2"] = s.box(X2, yB, "Claim", claim_sub, "gate", edge=ge(True), dashed=True)
    cond_edge = RED if run else e(True)
    B["cd"] = s.box(X3, yB, "Condition", {"edit": "Button 5 held?", "run": "Button 5 held?  no", "preview": "Button 5 held?  yes"}[state],
                    "action", edge=cond_edge, outs=["true", "false"], w=215)
    B["v7"] = s.box(X4, yB - 15, "Map to vJoy", "would set Button 7 = on" if pre else "vJoy 1 · Button 7", "output", edge=e(cond_true))
    s.wire(B["b2"]["out"], B["mg2"]["in"], e(True) if lit else WIRE, w_on)
    s.wire(B["mg2"]["out"], B["cl2"]["in"], e(True) if lit else WIRE, w_on)
    s.wire(B["cl2"]["out"], B["cd"]["in"], e(True) if lit else WIRE, w_on)
    s.wire(B["cd"]["true"], B["v7"]["in"], GREEN if cond_true else WIRE, 5 if cond_true else 4)
    # X Axis: Response Curve -> vJoy 1 X Axis
    yX = top + 455
    B["xa"] = s.box(X0, yX, "T.16000M · X Axis", "0.42" if run else ("" if pre else "your control"), "input", edge=e(True))
    B["mgx"] = s.box(X1, yX, "Mode: Default", gate_sub, "gate", edge=ge(True), dashed=True)
    B["clx"] = s.box(X2, yX, "Claim", claim_sub, "gate", edge=ge(True), dashed=True)
    B["rc"] = s.box(X3, yX, "Response Curve", "0.42 → 0.31" if lit else "gentle centre", "action", edge=e(True))
    B["vx"] = s.box(X4, yX, "Map to vJoy", {"edit": "vJoy 1 · X Axis", "run": "vJoy 1 · X Axis = 0.31",
                                            "preview": "would set X Axis = 0.31"}[state], "output", edge=e(True))
    s.wire(B["xa"]["out"], B["mgx"]["in"], e(True) if lit else WIRE, w_on)
    s.wire(B["mgx"]["out"], B["clx"]["in"], e(True) if lit else WIRE, w_on)
    s.wire(B["clx"]["out"], B["rc"]["in"], e(True) if lit else WIRE, w_on)
    s.wire(B["rc"]["out"], B["vx"]["in"], e(True) if lit else WIRE, w_on)
    if lit:  # axis values ride on the connections (decision G)
        for (a, b), t in (((B["xa"]["out"], B["mgx"]["in"]), "0.42"), ((B["rc"]["out"], B["vx"]["in"]), "0.31")):
            w = s.d.textlength(t, font=f18) + 20
            s.tag((a[0] + b[0]) / 2 - w / 2, a[1] - 14, t)
    # ---- Mode Combat
    ctop = bottom + 16
    cbottom = ctop + 225
    s.lane(ctop, cbottom, {"edit": "Mode Combat · inherits from Default", "run": "Mode Combat · inherits from Default (not current)",
                           "preview": "Mode Combat · picked for Preview · inherits from Default"}[state])
    B["inh"] = s.box(X0, ctop + 40, "Button 2, Button 3, X Axis · inherited from Default",
                     "they run Default's paths above (no boxes of their own)", "input", edge=GATE, dashed=True)
    yC = ctop + 130
    B["b4"] = s.box(X0, yC, "T.16000M · Button 4", "click to press" if pre else "Combat's own", "input")
    B["mg4"] = s.box(X1, yC, "Mode: Combat", {"edit": "not active", "run": "not active", "preview": "active in Preview"}[state],
                     "gate", edge=GATE, dashed=True)
    B["cl4"] = s.box(X2, yC, "Claim", claim_sub, "gate", edge=GATE, dashed=True)
    B["v6"] = s.box(X3, yC, "Map to vJoy", b4_out, "output")
    s.wire(B["b4"]["out"], B["mg4"]["in"]); s.wire(B["mg4"]["out"], B["cl4"]["in"]); s.wire(B["cl4"]["out"], B["v6"]["in"])
    B["top"], B["bottom"], B["ctop"], B["cbottom"], B["yB"], B["yX"], B["yC"] = top, bottom, ctop, cbottom, yB, yX, yC
    return B
