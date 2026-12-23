"""BINDING-FLOW (to-do 249), the library as decided (user 2026-12-23 ~11:52): the Action Library is a
standalone window with everything for the wiring (actions, flows) and the explanations; the Flow window
has the same items docked at its side to drag onto the chart; clicking one opens it in the Library.
Two pictures, one per window. Run: python -I mock_e2_7_library_final.py <out folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flowdraw import *  # noqa: E402,F403

ITEMS = [("Toggle on press", "Simple"), ("Short / long press", "Simple"), ("Hold to repeat a key", "Simple"),
         ("Double tap for a second button", "Simple"), ("Mode shift (hold for Combat)", "Advanced"),
         ("Toggle by mode", "Advanced")]
WIDE_PX0 = 1200  # the library panel is wider than the old palette


def chip(d, x, y, t, col):
    tw = d.textlength(t, font=f12) + 14
    d.rounded_rectangle((x - tw, y, x, y + 20), radius=10, outline=col, width=2)
    d.text((x - tw + 7, y + 2), t, font=f12, fill=col)


# ---------------------------------------------------------------- the Flow window, library at the side
p = Pic("The Flow window: the library's items docked at the side, to drag onto the chart",
        "The right-hand panel shows the Action Library's items. \"Fits\" follows the control you picked. Click an item to open it in the Library.",
        "my profile.xml")
p.tree([(0, "▾", "T.16000M", True, False), (1, "▾", "Buttons", False, False),
        (2, " ", "Button 3", False, True), (2, " ", "Button 4", False, False),
        (0, "▾", "Modes", True, False), (1, " ", "Default", False, False)])
d = p.d
d.rectangle((CX0, TOP, WIDE_PX0 - 10, BOT), fill=(10, 10, 12), outline=BORDER)
for gx in range(CX0 + 20, WIDE_PX0 - 10, 24):
    for gy in range(TOP + 20, BOT, 24):
        d.point((gx, gy), fill=(40, 40, 46))
p.chip("Showing: T.16000M · Button 3")
d.rectangle((CX0 + 8, TOP + 50, WIDE_PX0 - 18, BOT - 10), fill=LANE, outline=BORDER)
d.text((CX0 + 18, TOP + 56), "Mode Default", font=f12, fill=MUTED)
b3 = p.node(300, TOP + 130, "T.16000M · Button 3", "your control", "idle", "input")
# the library panel
X0, X1 = WIDE_PX0, PX1
d.rectangle((X0, TOP, X1, BOT), fill=PANEL, outline=BORDER)
d.text((X0 + 12, TOP + 10), "ACTION LIBRARY", font=f12, fill=MUTED)
w = d.textlength("Open Library", font=f14) + 40
d.rounded_rectangle((X1 - 10 - w, TOP + 4, X1 - 10, TOP + 30), radius=4, fill=(51, 51, 51))
d.text((X1 - w + 2, TOP + 7), "⧉", font=fsym, fill=TEXT)
d.text((X1 - w + 22, TOP + 8), "Open Library", font=f14, fill=TEXT)
p.mark(1, X1 - 10 - w - 14, TOP + 17)
d.rounded_rectangle((X0 + 10, TOP + 40, X1 - 10, TOP + 68), radius=3, fill=(16, 16, 18), outline=BORDER)
d.text((X0 + 18, TOP + 45), "Find…", font=f14, fill=DIM)
x = X0 + 10
for t, on in (("All", True), ("Simple", False), ("Advanced", False)):
    tw = d.textlength(t, font=f12) + 20
    d.rounded_rectangle((x, TOP + 76, x + tw, TOP + 98), radius=11, fill=SELBG if on else (51, 51, 51))
    d.text((x + 10, TOP + 79), t, font=f12, fill=TEXT)
    x += tw + 5
d.text((X0 + 12, TOP + 106), "Fits: Button 3 (a button)", font=f12, fill=BLUE)
p.mark(2, X0 + 186, TOP + 114)
d.rounded_rectangle((X0 + 10, TOP + 128, X1 - 10, TOP + 156), radius=4, fill=CARD, outline=BORDER)
d.text((X0 + 18, TOP + 132), "▸", font=fsym, fill=MUTED)
d.text((X0 + 36, TOP + 133), "Plain actions (27)", font=f14, fill=TEXT)
yy = TOP + 166
for i, (name, lvl) in enumerate(ITEMS):
    box = (X0 + 10, yy, X1 - 10, yy + 34)
    d.rounded_rectangle(box, radius=4, fill=SELBG if i == 2 else CARD, outline=BORDER)
    for gy in (yy + 12, yy + 17, yy + 22):
        for gx in (X0 + 18, X0 + 23):
            d.ellipse((gx - 1, gy - 1, gx + 1, gy + 1), fill=MUTED)
    d.text((X0 + 32, yy + 7), name if len(name) < 26 else name[:24] + "…", font=f14, fill=TEXT)
    chip(d, X1 - 18, yy + 7, lvl, GREEN if lvl == "Simple" else AMBER)
    yy += 40
# hover card on "Hold to repeat a key"
hx0, hy0 = X0 - 330, TOP + 330
d.rectangle((hx0 + 4, hy0 + 4, X0 - 6 + 4, hy0 + 96 + 4), fill=(0, 0, 0))
d.rectangle((hx0, hy0, X0 - 6, hy0 + 96), fill=(36, 36, 41), outline=BORDER)
d.text((hx0 + 12, hy0 + 8), "Hold to repeat a key", font=f14b, fill=TEXT)
d.text((hx0 + 12, hy0 + 32), "While the button is held, presses a key", font=f12, fill=TEXT)
d.text((hx0 + 12, hy0 + 50), "every 200 ms. Built-in · Simple.", font=f12, fill=TEXT)
d.text((hx0 + 12, hy0 + 72), "Drag it onto a control. Click: more in the Library.", font=f12, fill=MUTED)
p.mark(3, hx0 - 12, hy0 + 14)
# a drag from the panel onto the control
d.line((X0 + 40, TOP + 263, 520, TOP + 175), fill=BLUE, width=2)
d.rounded_rectangle((b3["box"][0] - 6, b3["box"][1] - 6, b3["box"][2] + 6, b3["box"][3] + 6), radius=10, outline=BLUE, width=3)
d.rounded_rectangle((300, TOP + 200, 520, TOP + 222), radius=11, fill=BLUE)
d.text((308, TOP + 203), "Drop to connect it to Button 3", font=f12, fill=(255, 255, 255))
p.mark(4, b3["box"][2] + 6, b3["box"][1] - 10)
p.legend([
    (1, "The docked items are the Action Library's; Open Library (or clicking an item) opens the standalone Library window at it."),
    (2, "Fits follows the control you picked in the setup tree, so only what suits a button shows; Simple / Advanced and Find narrow it further."),
    (3, "Hovering a row gives one line on what it does; the full explanation and discussion are in the Library."),
    (4, "Drag a row onto a control's box: inserted and connected in one move. Plain actions (the 27 kinds) sit in the same panel."),
])
p.save("e2-7-flow-panel.png")

# ---------------------------------------------------------------- the full view, popped out
p = Pic("The Action Library: a standalone window with everything for the wiring, and what each item does, where to use it, how it flows",
        "Opened from the toolbar, the Tools menu, or by clicking an item in the Flow window's panel. Drag from here into the Flow window works too.", "")
d = p.d
d.rectangle((0, 0, W - 130, 34), fill=(32, 32, 32))
d.text((14, 7), "Action Library", font=f14, fill=TEXT)
w = d.textlength("Import…", font=f14) + 26
d.rounded_rectangle((W - 10 - w, TOP, W - 10, TOP + 30), radius=4, fill=(51, 51, 51))
d.text((W - 10 - w + 13, TOP + 5), "Import…", font=f14, fill=TEXT)
p.mark(1, 130, 17)
d.rounded_rectangle((10, TOP, 520, TOP + 30), radius=3, fill=(16, 16, 18), outline=BORDER)
d.text((20, TOP + 6), "Find an action or a piece…", font=f14, fill=DIM)
LT = TOP + 44
d.rectangle((10, LT, 400, BOT), fill=PANEL, outline=BORDER)
yy = LT + 10
for i, (name, lvl) in enumerate(ITEMS):
    box = (20, yy, 390, yy + 40)
    d.rounded_rectangle(box, radius=4, fill=SELBG if i == 2 else CARD, outline=BORDER)
    d.text((32, yy + 10), name, font=f14, fill=TEXT)
    chip(d, 380, yy + 10, lvl, GREEN if lvl == "Simple" else AMBER)
    yy += 48
RX0 = 410
d.rectangle((RX0, LT, W - 10, BOT), fill=(14, 14, 17), outline=BORDER)
d.text((RX0 + 18, LT + 12), "Hold to repeat a key", font=f16b, fill=TEXT)
d.text((RX0 + 18, LT + 38), "Built-in · Simple · fits a button · piece: 2 boxes, 1 open end", font=f12, fill=MUTED)
sections = [("WHAT IT DOES", ["While the button is held, it presses a key, waits 200 ms, and presses it again.",
                              "Letting go stops it at once (the Wait box's \"while held\")."]),
            ("WHERE TO USE IT", ["A button you hold for a repeating key: weapon fire, trim, zoom steps.",
                                 "Not for an axis or a hat. In a game that repeats keys by itself you don't need it."])]
yy = LT + 70
for head, lines in sections:
    d.text((RX0 + 18, yy), head, font=f12, fill=MUTED)
    yy += 22
    for t in lines:
        d.text((RX0 + 18, yy), t, font=f14, fill=TEXT)
        yy += 24
    yy += 10
p.mark(2, RX0 + 6, LT + 80)
d.text((RX0 + 18, yy), "HOW IT FLOWS", font=f12, fill=MUTED)
fy = yy + 40
oe = p.open_end(RX0 + 60, fy + 29)
k = p.node(RX0 + 120, fy, "Map to Keyboard", "F5", "idle", "output")
wt = p.node(RX0 + 360, fy, "Wait", "200 ms · while held", "idle", "action")
p.link(oe["out"], k["in"]); p.link(k["out"], wt["in"])
lx1, ly1 = wt["out"]; lx2, ly2 = k["in"]
d.line([(lx1, ly1), (lx1 + 30, ly1), (lx1 + 30, ly1 + 70), (lx2 - 30, ly1 + 70), (lx2 - 30, ly2), (lx2, ly2)], fill=(90, 90, 98), width=3, joint="curve")
def dot(n, x, y):
    d.ellipse((x - 9, y - 9, x + 9, y + 9), fill=BLUE)
    t = str(n)
    d.text((x - d.textlength(t, font=f12) / 2, y - 8), t, font=f12, fill=(255, 255, 255))


dot(1, oe["box"][0] + 11, fy - 6)
dot(2, k["box"][2] - 4, fy - 6)
dot(3, wt["box"][2] - 4, fy - 6)
ny = fy + 104
for i, t in enumerate(("your control goes here", "presses the key (change it)", "waits, then goes round again while held")):
    dot(i + 1, RX0 + 30 + i * 300, ny + 8)
    d.text((RX0 + 46 + i * 300, ny), t, font=f12, fill=BLUE)
p.mark(3, RX0 + 6, fy + 30)
yy = fy + 140
d.text((RX0 + 18, yy), "SETTINGS YOU'LL WANT TO CHANGE", font=f12, fill=MUTED)
d.text((RX0 + 18, yy + 22), "The key (F5) in Map to Keyboard; the wait (200 ms) in Wait.", font=f14, fill=TEXT)
bx = RX0 + 18
for t, primary in (("Use in Flow", True), ("Duplicate to Mine", False), ("Export…", False)):
    w = d.textlength(t, font=f14) + 26
    d.rounded_rectangle((bx, yy + 60, bx + w, yy + 90), radius=4, fill=BLUE if primary else (51, 51, 51))
    d.text((bx + 13, yy + 65), t, font=f14, fill=(255, 255, 255) if primary else TEXT)
    bx += w + 8
p.mark(4, RX0 + 6, yy + 75)
p.legend([
    (1, "Its own window: actions and flows (pieces), built-in, yours and imported; the Flow window's panel shows the same items to drag in."),
    (2, "What it does and where to use it, written with each built-in item; for your own items, the description you give it."),
    (3, "How it flows: the item's boxes with a short note under each (what to connect, what to change, what loops)."),
    (4, "Use in Flow, or drag the row into the Flow window; built-in items are read-only, Duplicate to Mine makes your own copy."),
])
p.save("e2-7-library.png")
