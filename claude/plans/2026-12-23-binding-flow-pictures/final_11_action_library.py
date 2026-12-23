"""BINDING-FLOW final screen 11: the Action Library, its own window (decision E.2), in the approved look.
Run: python -I final_11_action_library.py <pictures folder>"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent))
from finaldraw import *  # noqa: E402,F403

W, H, LEGH = 2200, 1250, 160
im = Image.new("RGB", (W, H + LEGH), (0, 0, 0))
d = ImageDraw.Draw(im)


class Canvas:  # lets this picture borrow the editor's box drawing
    pass


cv = Canvas()
cv.d = d
marks = []
# title bar and window
d.rectangle((0, 0, W, 44), fill=(32, 32, 32))
d.text((16, 10), "Action Library", font=f20, fill=TEXT)
d.text((W - 150, 8), "—   ☐   ✕", font=fsym, fill=MUTED)
d.rectangle((0, 44, W, H), fill=MENU)
# filters row
d.rectangle((20, 60, 620, 100), fill=FIELD, outline=BORDER)
d.text((32, 66), "Find an action or a flow…", font=f20, fill=DIM)


def chips(x, y, items):
    for t, on in items:
        w = d.textlength(t, font=f18) + 20
        d.rounded_rectangle((x, y, x + w, y + 32), radius=4, fill=BLUE if on else (30, 30, 34), outline=None if on else BORDER)
        d.text((x + 10, y + 4), t, font=f18, fill=TEXT)
        x += w + 6
    return x


d.text((650, 66), "Show:", font=f18, fill=MUTED)
x = chips(710, 64, (("All", True), ("Actions", False), ("Flows", False)))
d.text((x + 24, 66), "Level:", font=f18, fill=MUTED)
x = chips(x + 84, 64, (("Any", True), ("Simple", False), ("Advanced", False)))
d.text((x + 24, 66), "Fits:", font=f18, fill=MUTED)
d.rectangle((x + 74, 62, x + 300, 98), fill=FIELD, outline=BORDER)
d.text((x + 86, 67), "any control", font=f18, fill=TEXT)
d.text((x + 274, 66), "▾", font=fsym, fill=MUTED)
w = d.textlength("Import Flow…", font=f20) + 34
d.rounded_rectangle((W - 20 - w, 60, W - 20, 100), radius=4, fill=(51, 51, 51))
d.text((W - 20 - w + 17, 66), "Import Flow…", font=f20, fill=TEXT)
marks.append((2, 650, 56))
# the list
d.rectangle((20, 116, 640, H - 20), fill=PANEL, outline=BORDER)
rows = [("▸", "Plain actions (27)", None), ("▾", "Built-in flows (10)", None)]
rows += [("", n, lv) for n, lv, _ in FLOWS]
rows += [("▾", "Mine (1)", None), ("", "Short toggles, long repeats", "Advanced"), ("▾", "Imported (1)", None),
         ("", "Toggle by mode", "Advanced")]
y = 128
for arrow, name, lvl in rows:
    if arrow:
        d.text((32, y + 6), arrow, font=fsym, fill=MUTED)
        d.text((58, y + 6), name, font=f20b, fill=TEXT)
    else:
        if name == "Hold to repeat a key":
            d.rectangle((24, y, 636, y + 40), fill=SELBG)
        for gy in (y + 12, y + 19, y + 26):
            for gx in (40, 47):
                d.ellipse((gx - 2, gy - 2, gx + 2, gy + 2), fill=MUTED)
        d.text((64, y + 7), name, font=f20, fill=TEXT)
        col = GREEN if lvl == "Simple" else AMBER
        tw = d.textlength(lvl, font=f15) + 16
        d.rounded_rectangle((620 - tw, y + 8, 620, y + 32), radius=12, outline=col, width=2)
        d.text((620 - tw + 8, y + 10), lvl, font=f15, fill=col)
    y += 44
marks.append((1, 20, 110))
# the item: what it does, where to use it, how it flows
X = 680
d.rectangle((660, 116, W - 20, H - 20), fill=(20, 20, 23), outline=BORDER)
d.text((X, 132), "Hold to repeat a key", font=ImageFont.truetype(F + "seguisb.ttf", 28), fill=TEXT)
d.text((X, 176), "Built-in · Simple · fits a button · a flow of 2 boxes with 1 open end · read-only", font=f18, fill=MUTED)
yy = 226
for head, lines in (("WHAT IT DOES", ["While the button is held, it presses a key, waits 200 ms, and presses it again.",
                                         "Letting go stops it at once (the Wait box repeats only while held)."]),
                    ("WHERE TO USE IT", ["A button you hold for a repeating key: weapon fire, trim, zoom steps.",
                                         "Not for an axis or a hat. In a game that repeats keys by itself you don't need it."])):
    d.text((X, yy), head, font=f15, fill=MUTED)
    yy += 26
    for t in lines:
        d.text((X, yy), t, font=f20, fill=TEXT)
        yy += 32
    yy += 16
marks.append((3, 650, 240))
d.text((X, yy), "HOW IT FLOWS", font=f15, fill=MUTED)
fy = yy + 50
d.rounded_rectangle((X, fy - 16, X + 1180, fy + 210), radius=8, fill=CANVAS)
for gx in range(X + 10, X + 1180, 30):
    for gy in range(fy - 6, fy + 210, 30):
        d.point((gx, gy), fill=DOT)
ox, oy = X + 60, fy + 75
d.ellipse((ox - 12, oy - 12, ox + 12, oy + 12), outline=(150, 175, 255), width=3)
d.text((ox - 40, oy + 22), "open end", font=f15, fill=(150, 175, 255))
k = Screen.box(cv, X + 200, fy + 40, "Map to Keyboard", "F5", "output")
wt = Screen.box(cv, X + 480, fy + 40, "Wait", "200 ms · while held", "action")
Screen.wire(cv, (ox + 12, oy), k["in"])
Screen.wire(cv, k["out"], wt["in"])
Screen.loop(cv, wt["out"], k["in"], fy + 160)


def dot(n, x, y_):
    d.ellipse((x - 11, y_ - 11, x + 11, y_ + 11), fill=BLUE)
    d.text((x - d.textlength(str(n), font=f15) / 2, y_ - 10), str(n), font=f15, fill=(255, 255, 255))


dot(1, ox, fy + 30)
dot(2, k["box"][0] + 20, fy + 30)
dot(3, wt["box"][0] + 20, fy + 30)
for i, (bx, t) in enumerate(((X + 800, "your control connects here"), (X + 800, "presses the key (change it)"),
                             (X + 800, "waits, then goes round again while held"))):
    dot(i + 1, bx, fy + 40 + i * 44)
    d.text((bx + 20, fy + 29 + i * 44), t, font=f18, fill=(150, 175, 255))
marks.append((4, 650, fy - 6))
yy = fy + 240
d.text((X, yy), "SETTINGS YOU'LL WANT TO CHANGE", font=f15, fill=MUTED)
d.text((X, yy + 26), "The key (F5) in Map to Keyboard; the wait (200 ms) in Wait.", font=f20, fill=TEXT)
yy += 90
bx = X
for t, primary in (("Use in Flow Editor", True), ("Duplicate to Mine", False), ("Export…", False)):
    w = d.textlength(t, font=f20) + 34
    d.rounded_rectangle((bx, yy, bx + w, yy + 42), radius=4, fill=BLUE if primary else (51, 51, 51))
    d.text((bx + 17, yy + 8), t, font=f20, fill=(255, 255, 255) if primary else TEXT)
    bx += w + 10
marks.append((5, 650, yy + 20))
notes = [
    (1, "Its own window (Tools › Mapping › Action Library, or Open Library and (i) in the editor's docked panel): every action and flow, Built-in, Mine and Imported."),
    (2, "Find, Show (actions / flows), Level (Simple / Advanced) and Fits narrow the list; in the editor's panel Fits follows the picked control."),
    (3, "What it does and where to use it, written with each built-in item; for your own items, the description you gave when saving."),
    (4, "How it flows: the flow's boxes with what to connect (the open end), what to change and what loops."),
    (5, "Use in Flow Editor, or drag the row into the editor. Built-in items are read-only; Duplicate to Mine makes your own copy; Export… saves a .gflow file, Import Flow… adds one to Imported."),
]
yy = H + 10
for n, t in notes:
    d.ellipse((14, yy + 2, 38, yy + 26), fill=ORANGE)
    d.text((26 - d.textlength(str(n), font=fmark) / 2, yy + 3), str(n), font=fmark, fill=(0, 0, 0))
    d.text((50, yy + 2), t, font=f18, fill=TEXT)
    yy += 28
for n, mx, my in marks:
    d.ellipse((mx - 14, my - 14, mx + 14, my + 14), fill=ORANGE)
    d.text((mx - d.textlength(str(n), font=fmark) / 2, my - 12), str(n), font=fmark, fill=(0, 0, 0))
(OUT / "final").mkdir(exist_ok=True)
im.save(OUT / "final" / "11-action-library-window.png")
print(OUT / "final" / "11-action-library-window.png", im.size)
