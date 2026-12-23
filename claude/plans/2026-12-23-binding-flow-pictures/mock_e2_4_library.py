"""BINDING-FLOW (to-do 249), pieces question 3 revisited (E.2.3): a new library of ready-made building
blocks ("Action Library", the user's words; final name with the glossary, decision K).
One picture: the proposed window. A concept for choosing, not a layout to approve.
Run: python -I mock_e2_4_library.py <out folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flowdraw import *  # noqa: E402,F403

p = Pic("Pieces, question 3 · option a) recommended: a new library of ready-made building blocks, in its own window",
        "Working name \"Action Library\" (your words). Built-in items ship with the program; yours and imported ones sit beside them.",
        "")
d = p.d
d.rectangle((0, 0, W - 130, 34), fill=(32, 32, 32))
d.text((14, 7), "Action Library", font=f14, fill=TEXT)

# Top bar: search, level chips, fits, import.
y0 = TOP
d.rounded_rectangle((10, y0, 520, y0 + 30), radius=3, fill=(16, 16, 18), outline=BORDER)
d.text((20, y0 + 6), "Find an action or a piece…", font=f14, fill=DIM)
x = 540
for t, on in (("All", True), ("Simple", False), ("Advanced", False)):
    w = d.textlength(t, font=f14) + 26
    d.rounded_rectangle((x, y0, x + w, y0 + 30), radius=15, fill=SELBG if on else (51, 51, 51))
    d.text((x + 13, y0 + 5), t, font=f14, fill=TEXT)
    x += w + 6
d.text((x + 14, y0 + 6), "Fits", font=f14, fill=MUTED)
d.rounded_rectangle((x + 50, y0, x + 190, y0 + 30), radius=4, fill=(16, 16, 18), outline=BORDER)
d.text((x + 60, y0 + 5), "a button", font=f14, fill=TEXT)
d.text((x + 168, y0 + 4), "▾", font=fsym, fill=MUTED)
w = d.textlength("Import…", font=f14) + 26
d.rounded_rectangle((W - 10 - w, y0, W - 10, y0 + 30), radius=4, fill=(51, 51, 51))
d.text((W - 10 - w + 13, y0 + 5), "Import…", font=f14, fill=TEXT)

# Left: where items come from, and what they are.
LT = y0 + 44
d.rectangle((10, LT, 250, BOT), fill=PANEL, outline=BORDER)
yy = LT + 10
for head, rows in (("FROM", [("Built-in", "24", True), ("Mine", "5", False), ("Imported", "2", False)]),
                   ("WHAT", [("Single actions", "18", False), ("Pieces", "13", False)])):
    d.text((22, yy), head, font=f12, fill=MUTED)
    yy += 22
    for name, n, sel in rows:
        if sel:
            d.rectangle((12, yy - 3, 248, yy + 23), fill=SELBG)
        d.text((34, yy), name, font=f14, fill=TEXT)
        d.text((220, yy), n, font=f14, fill=MUTED)
        yy += 28
    yy += 10
p.mark(2, 236, LT + 14)

# Middle: the items.
items = [("Toggle on press", "Smart Toggle · one action", "Simple", "Built-in"),
         ("Short / long press", "Tempo 300 ms · one action", "Simple", "Built-in"),
         ("Hold to repeat a key", "piece · 2 boxes · 1 open end", "Simple", "Built-in"),
         ("Double tap for a second button", "Double Tap · one action", "Simple", "Built-in"),
         ("Mode shift (hold for Combat)", "piece · 4 boxes · 1 open end", "Advanced", "Built-in"),
         ("Toggle by mode", "piece · 4 boxes · 1 open end", "Advanced", "Mine")]
MX0, MX1 = 260, 900
d.rectangle((MX0, LT, MX1, BOT), fill=(10, 10, 12), outline=BORDER)
yy = LT + 10
for i, (name, what, lvl, src) in enumerate(items):
    box = (MX0 + 10, yy, MX1 - 10, yy + 64)
    d.rounded_rectangle(box, radius=6, fill=SELBG if i == 2 else CARD, outline=BORDER)
    d.text((MX0 + 22, yy + 8), name, font=f14b, fill=TEXT)
    d.text((MX0 + 22, yy + 34), what, font=f12, fill=MUTED)
    cx = MX1 - 20
    for t, col in ((src, MUTED), (lvl, GREEN if lvl == "Simple" else AMBER)):
        tw = d.textlength(t, font=f12) + 16
        d.rounded_rectangle((cx - tw, yy + 20, cx, yy + 42), radius=11, outline=col, width=2)
        d.text((cx - tw + 8, yy + 23), t, font=f12, fill=col)
        cx -= tw + 6
    yy += 72
p.mark(3, MX0 + 14, LT + 4 + 2 * 72)

# Right: the selected item, with a preview of its boxes.
RX0 = 910
d.rectangle((RX0, LT, W - 10, BOT), fill=PANEL, outline=BORDER)
d.text((RX0 + 16, LT + 12), "Hold to repeat a key", font=f16b, fill=TEXT)
d.text((RX0 + 16, LT + 40), "While the button is held, presses the key every 200 ms.", font=f14, fill=TEXT)
d.text((RX0 + 16, LT + 64), "Built-in · Simple · fits a button · piece: 2 boxes, 1 open end", font=f12, fill=MUTED)
oe = p.open_end(RX0 + 60, LT + 170)
k = p.node(RX0 + 110, LT + 141, "Map to Keyboard", "F5", "idle", "output")
wt = p.node(RX0 + 340, LT + 141, "Wait", "200 ms · while held", "idle", "action")
p.link(oe["out"], k["in"]); p.link(k["out"], wt["in"])
# the loop back from Wait to Map to Keyboard, drawn under the boxes
lx1, ly1 = wt["out"]
lx2, ly2 = k["in"]
pts = [(lx1, ly1), (lx1 + 30, ly1), (lx1 + 30, ly1 + 70), (lx2 - 30, ly1 + 70), (lx2 - 30, ly2), (lx2, ly2)]
d.line(pts, fill=(90, 90, 98), width=3, joint="curve")
d.text((RX0 + 250, LT + 240), "loop through the Wait box", font=f12, fill=MUTED)
d.text((RX0 + 16, LT + 290), "preview (looking only)", font=f12, fill=MUTED)
bx = RX0 + 16
for t, primary in (("Use in Flow", True), ("Duplicate to Mine", False), ("Export…", False)):
    w = d.textlength(t, font=f14) + 26
    d.rounded_rectangle((bx, LT + 320, bx + w, LT + 350), radius=4, fill=BLUE if primary else (51, 51, 51))
    d.text((bx + 13, LT + 325), t, font=f14, fill=(255, 255, 255) if primary else TEXT)
    bx += w + 8
d.text((RX0 + 16, LT + 364), "Built-in items can't be changed: Duplicate to Mine makes your own copy.", font=f12, fill=MUTED)
p.mark(4, RX0 + 6, LT + 335)
p.mark(1, W - 140, 17)
p.legend([
    (1, "Its own window, built like the other tool windows; opened from the toolbar or the Tools menu. Kept apart from the Device Library (devices only)."),
    (2, "Where items come from: Built-in (ship with the program), Mine, Imported. Simple / Advanced; \"Fits\" comes from each action's declaration (decision C)."),
    (3, "Single actions with their settings, and pieces (groups of boxes with open ends), side by side."),
    (4, "Called from here, from the Flow window's palette (drag in) and from Device Bindings' Add Action menu; shared as files; inserting shows the Before box."),
])
p.save("e2-4-action-library.png")
