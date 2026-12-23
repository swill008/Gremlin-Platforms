"""BINDING-FLOW final screens 01 and 02: the main window's Device Bindings page as it will be, drawn ON the real
page (device-bindings-reference.png, 2.0.7, your VKBSim NXT): the Flow Editor toolbar button, rows showing a small
path of each binding (the action tree under a row is gone), the hover picture, the row menu and Tools › Mapping.
The bindings drawn on rows X Axis and Buttons 2, 3 and 5 are examples. Run: python -I final_01_02_main_window.py <pictures folder>"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE
ROW = (24, 24, 27)
TEXT, MUTED, BORDER = (228, 228, 231), (150, 150, 158), (70, 70, 78)
SALMON, BLUE, ORANGE, GREEN, RED, GATE = (232, 140, 118), (52, 98, 235), (251, 191, 36), (72, 200, 120), (225, 80, 80), (90, 90, 100)
F = "C:/Windows/Fonts/"
f15 = ImageFont.truetype(F + "segoeui.ttf", 16)
f17 = ImageFont.truetype(F + "segoeui.ttf", 18)
f18 = ImageFont.truetype(F + "segoeui.ttf", 19)
f20 = ImageFont.truetype(F + "segoeui.ttf", 21)
f20b = ImageFont.truetype(F + "seguisb.ttf", 21)
f28 = ImageFont.truetype(F + "segoeui.ttf", 28)
fmono = ImageFont.truetype(F + "consola.ttf", 17)
fmark = ImageFont.truetype(F + "seguisb.ttf", 18)
fsym = ImageFont.truetype(F + "seguisym.ttf", 20)
CY = {"x": 620, "b2": 908, "b3": 980, "b5": 1124}
ROWS_Y = [620, 692, 764, 836, 908, 980, 1052, 1124, 1196, 1268, 1340, 1412]


class Page:
    def __init__(self, legend_h=200):
        src = Image.open(HERE / "device-bindings-reference.png").convert("RGB")
        self.src = src
        self.SW, self.SH = src.size
        self.im = Image.new("RGB", (self.SW, self.SH + legend_h), (0, 0, 0))
        self.im.paste(src, (0, 0))
        self.d = ImageDraw.Draw(self.im)
        self.marks = []
        self._toolbar()
        self._rows()

    def _toolbar(self):
        d, src = self.d, self.src
        tb = src.getpixel((1700, 100))
        part = src.crop((1092, 48, 1660, 172))
        d.rectangle((1092, 48, 1660 + 180, 172), fill=tb)
        self.im.paste(part, (1092 + 180, 48))
        cx = 1092 + 90
        for (x, y) in ((cx - 32, 78), (cx + 30, 64), (cx + 30, 110)):
            d.rounded_rectangle((x - 14, y - 10, x + 14, y + 10), radius=9, outline=(235, 235, 238), width=4)
        d.line((cx - 18, 78, cx + 16, 64), fill=(235, 235, 238), width=4)
        d.line((cx - 18, 78, cx + 16, 110), fill=(235, 235, 238), width=4)
        tw = d.textlength("Flow Editor", font=f28)
        d.text((cx - tw / 2, 130), "Flow Editor", font=f28, fill=(235, 235, 238))

    def tag(self, x, cy, text, kind="action"):
        d = self.d
        font = fmono if kind in ("output", "key") else f17
        w = int(d.textlength(text, font=font)) + 18
        fill, edge, col = {"action": ((36, 36, 41), BORDER, TEXT), "output": ((30, 30, 34), BORDER, SALMON),
                           "key": ((30, 30, 34), BORDER, SALMON), "branch": ((24, 24, 27), ROW, MUTED)}[kind]
        d.rounded_rectangle((x, cy - 13, x + w, cy + 13), radius=6, fill=fill, outline=edge, width=2)
        d.text((x + 9, cy - 9 if font is fmono else cy - 11), text, font=font, fill=col)
        return x + w

    def arrow(self, x1, y1, x2, y2):
        self.d.line((x1, y1, x2, y2), fill=MUTED, width=2)
        self.d.polygon([(x2, y2), (x2 - 7, y2 - 4), (x2 - 7, y2 + 4)], fill=MUTED)

    def chain(self, x, cy, items):
        for i, (text, kind) in enumerate(items):
            if i:
                self.arrow(x + 4, cy, x + 22, cy)
                x += 26
            x = self.tag(x, cy, text, kind)
        return x

    def fork(self, x, cy, upper, lower):
        d = self.d
        d.line((x + 4, cy, x + 16, cy), fill=MUTED, width=2)
        d.line((x + 16, cy - 13, x + 16, cy + 13), fill=MUTED, width=2)
        ends = []
        for dy, items in ((-13, upper), (13, lower)):
            self.arrow(x + 16, cy + dy, x + 30, cy + dy)
            ends.append(self.chain(x + 32, cy + dy, items))
        return ends

    def _rows(self):
        d = self.d
        # the tree under a row is gone: no row expanders
        for y in ROWS_Y:
            d.rectangle((52, y - 14, 80, y + 14), fill=ROW)

        def clear(cy):
            d.rectangle((395, cy - 30, 2236, cy + 26), fill=ROW)
        # X Axis: Response Curve then vJoy
        clear(CY["x"])
        self.chain(400, CY["x"], [("Response Curve · gentle centre", "action"), ("vJoy 3 · X Axis", "output")])
        # Button 2: a Condition, true to vJoy, nothing on false
        clear(CY["b2"])
        self.chain(400, CY["b2"], [("Condition · Button 5 held", "action"), ("true", "branch"), ("vJoy 3 · Button 2", "output")])
        # Button 3: Tempo, short to Smart Toggle and vJoy, long to a key repeated through Wait
        clear(CY["b3"])
        x = self.tag(400, CY["b3"], "Tempo · 300 ms")
        ends = self.fork(x, CY["b3"], [("short", "branch"), ("Smart Toggle", "action"), ("vJoy 3 · Button 3", "output")],
                         [("long", "branch"), ("Key F5", "key"), ("Wait · 200 ms · while held", "action")])
        lx = ends[1]
        d.text((lx + 8, CY["b3"] - 1), "↺", font=fsym, fill=MUTED)
        d.text((lx + 32, CY["b3"] + 2), "repeats", font=f15, fill=MUTED)
        self.loop_end = (lx + 100, CY["b3"] + 13)
        # Button 5: the new mode test
        clear(CY["b5"])
        x = self.tag(400, CY["b5"], "Condition · current mode is Combat")
        self.fork(x, CY["b5"], [("true", "branch"), ("vJoy 3 · Button 5", "output")], [("false", "branch"), ("Key F6", "key")])

    def menu(self, x, y, items, w=430, title=None):
        d = self.d
        h = sum(12 if t == "-" else 40 for t, _ in items) + 12 + (36 if title else 0)
        d.rectangle((x + 6, y + 6, x + w + 6, y + h + 6), fill=(0, 0, 0))
        d.rectangle((x, y, x + w, y + h), fill=(36, 36, 41), outline=(82, 82, 91))
        yy = y + 6
        if title:
            d.text((x + 16, yy + 4), title, font=f18, fill=MUTED)
            yy += 36
        for t, kind in items:
            if t == "-":
                d.line((x + 10, yy + 6, x + w - 10, yy + 6), fill=(82, 82, 91))
                yy += 12
                continue
            if kind == "new":
                d.rectangle((x + 2, yy, x + w - 2, yy + 38), fill=(40, 52, 98))
            col = RED if kind == "danger" else (MUTED if kind == "grey" else TEXT)
            d.text((x + 18, yy + 7), t, font=f20b if kind == "new" else f20, fill=col)
            yy += 40
        return (x, y, x + w, y + h)

    def mark(self, n, x, y):
        self.marks.append((n, x, y))

    def save(self, name, notes):
        d = self.d
        yy = self.SH + 10
        for n, t in notes:
            if n is not None:
                d.ellipse((14, yy + 2, 38, yy + 26), fill=ORANGE)
                d.text((26 - d.textlength(str(n), font=fmark) / 2, yy + 3), str(n), font=fmark, fill=(0, 0, 0))
            d.text((50, yy + 2), t, font=f18, fill=TEXT)
            yy += 28
        if yy > self.im.size[1]:
            print("WARNING: legend runs past the picture", yy, self.im.size[1])
        for n, mx, my in self.marks:
            d.ellipse((mx - 14, my - 14, mx + 14, my + 14), fill=ORANGE)
            d.text((mx - d.textlength(str(n), font=fmark) / 2, my - 12), str(n), font=fmark, fill=(0, 0, 0))
        (OUT / "final").mkdir(exist_ok=True)
        self.im.save(OUT / "final" / name)
        print(OUT / "final" / name, self.im.size)


# ---------------------------------------------------------------- 01: the page, with the hover picture on Button 3
p = Page(legend_h=215)
d = p.d
d.rounded_rectangle((25, 948, 2246, 1010), radius=4, outline=BLUE, width=3)
hx0, hy0, hx1, hy1 = 1290, 1018, 2236, 1290
d.rectangle((hx0 + 5, hy0 + 5, hx1 + 5, hy1 + 5), fill=(0, 0, 0))
d.rounded_rectangle((hx0, hy0, hx1, hy1), radius=8, fill=(32, 32, 36), outline=(82, 82, 91), width=2)
d.text((hx0 + 16, hy0 + 10), "Button 3 · Mode Default · 1 binding", font=f20b, fill=TEXT)


def mini(x, y, label, kind="act"):
    w = int(d.textlength(label, font=f15)) + 18
    fill = {"in": (20, 24, 36), "act": (22, 22, 26), "out": (20, 30, 26), "gate": (24, 24, 28)}[kind]
    if kind == "gate":
        d.rectangle((x, y, x + w, y + 30), fill=fill)
        for gx in range(x, x + w, 10):
            d.line((gx, y, min(gx + 5, x + w), y), fill=GATE, width=2)
            d.line((gx, y + 30, min(gx + 5, x + w), y + 30), fill=GATE, width=2)
        d.line((x, y, x, y + 30), fill=GATE, width=2)
        d.line((x + w, y, x + w, y + 30), fill=GATE, width=2)
    else:
        d.rounded_rectangle((x, y, x + w, y + 30), radius=12, fill=fill, outline=(150, 158, 175), width=2)
    d.text((x + 9, y + 5), label, font=f15, fill=TEXT)
    return {"in": (x, y + 15), "out": (x + w, y + 15), "box": (x, y, x + w, y + 30)}


def mline(a, b):
    d.line((a[0], a[1], (a[0] + b[0]) / 2, a[1], (a[0] + b[0]) / 2, b[1], b[0], b[1]), fill=MUTED, width=2)


my = hy0 + 100
b = mini(hx0 + 18, my, "Button 3", "in")
g = mini(b["box"][2] + 24, my, "Mode · Claim", "gate")
t = mini(g["box"][2] + 24, my, "Tempo")
s1 = mini(t["box"][2] + 40, my - 40, "Smart Toggle")
v = mini(s1["box"][2] + 24, my - 40, "vJoy 3 · Button 3", "out")
k = mini(t["box"][2] + 40, my + 40, "Key F5", "out")
w_ = mini(k["box"][2] + 24, my + 40, "Wait")
for a_, b_ in ((b, g), (g, t), (t, s1), (s1, v), (t, k), (k, w_)):
    mline(a_["out"], b_["in"])
lx, ly = w_["out"]
d.line([(lx, ly), (lx + 10, ly), (lx + 10, ly + 26), (k["in"][0] - 10, ly + 26), (k["in"][0] - 10, ly), k["in"]], fill=MUTED, width=2)
w = d.textlength("Edit in Flow Editor", font=f18) + 30
d.rounded_rectangle((hx1 - 16 - w, hy1 - 50, hx1 - 16, hy1 - 14), radius=4, fill=BLUE)
d.text((hx1 - 16 - w + 15, hy1 - 46), "Edit in Flow Editor", font=f18, fill=(255, 255, 255))
d.text((hx0 + 16, hy1 - 44), "Double-click the row or press Enter to open it in the Binding Flow Editor.", font=f15, fill=MUTED)
p.mark(1, 1268, 58)
p.mark(2, 600, 836)
p.mark(3, 392, CY["b3"] - 28)
p.mark(4, p.loop_end[0] + 14, CY["b3"] + 2)
p.mark(5, hx1 - 10, hy0 + 4)
p.mark(6, 64, 600)
p.mark(7, 392, CY["b5"] - 28)
p.save("01-main-window-device-bindings.png", [
    (1, "Flow Editor on the toolbar, beside Mapping Editor: it opens the Binding Flow Editor at the selected control (the toolbar already drops to icons when narrow)."),
    (2, "A plain binding (one output) looks as today: its output chip (Y Axis, Z Axis, Button 1, Button 4 …)."),
    (3, "Anything more shows a small path: one tag per box, a fork drawn as a split (short / long, true / false)."),
    (4, "A loop through a Wait box shows as a turn-back arrow with \"repeats\"."),
    (5, "Hovering a row shows a small picture of its chart, gates included; Edit in Flow Editor, a double-click or Enter opens the editor at that control."),
    (6, "The small arrow that opened the action tree under a row is gone: editing happens in the Binding Flow Editor; each action's settings form stays (it opens from its box)."),
    (7, "The Condition's new test: \"current mode is …\"."),
])

# ---------------------------------------------------------------- 02: the ways in: the row menu and Tools › Mapping
p = Page(legend_h=180)
d = p.d
d.rounded_rectangle((25, 948, 2246, 1010), radius=4, outline=BLUE, width=3)
rm = p.menu(300, 1014, [("Undo", "grey"), ("Redo", "grey"), ("-", ""), ("Edit in Flow Editor", "new"), ("Rename", ""), ("History", ""),
                         ("Find uses…", ""), ("-", ""), ("Module Setup…", ""), ("Appearance…", ""), ("-", ""), ("Delete actions…", "danger")])
d.text((1690, 470), "the Tools › Mapping menu, open", font=f18, fill=MUTED)
tm = p.menu(1690, 500, [("Logical Device", ""), ("Device Mapping Editor", ""), ("Binding Flow Editor", "new"), ("Action Library", "new"),
                        ("Auto Mapping Tool", ""), ("Manage Modes", ""), ("Search…", ""), ("Health…", "")], w=480)
p.mark(1, 1268, 58)
p.mark(2, 290, 1136)
p.mark(3, 1690, 586)
p.mark(4, 1690, 626)
p.save("02-main-window-ways-in.png", [
    (1, "The toolbar's Flow Editor (the window it opens is called Binding Flow Editor)."),
    (2, "The row menu the four binding pages share (control_menu.js): Add Action becomes Edit in Flow Editor; Undo, Redo, Rename, History, Find uses… and Delete actions… stay."),
    (3, "Tools › Mapping lists the Binding Flow Editor, so View › Command Palette finds it too."),
    (4, "Tools › Mapping also lists the Action Library, the standalone window with every action and flow and what each does."),
    (None, "Also: double-click or Enter on a row; dropping a library item on a row opens the editor at that control with it inserted. Every way in is a declared control-API action."),
])
