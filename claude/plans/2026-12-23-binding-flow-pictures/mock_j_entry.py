"""BINDING-FLOW (to-do 249), decision J: the ways into the Binding Flow Editor, drawn ON the real
Device Bindings page (device-bindings-reference.png, 2.0.7): a Flow Editor toolbar button beside
Mapping Editor, the shared row menu (qml/control_menu.js) with Add Action becoming "Edit in Flow
Editor", and the Tools › Mapping menu (shown as an inset). Run: python -I mock_j_entry.py <out folder>"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE
src = Image.open(HERE / "device-bindings-reference.png").convert("RGB")
SW, SH = src.size
LEG = 175
im = Image.new("RGB", (SW, SH + LEG), (0, 0, 0))
im.paste(src, (0, 0))
d = ImageDraw.Draw(im)
TEXT, MUTED, BORDER = (228, 228, 231), (150, 150, 158), (82, 82, 91)
BLUE, ORANGE, RED = (52, 98, 235), (251, 191, 36), (225, 80, 80)
F = "C:/Windows/Fonts/"
f18 = ImageFont.truetype(F + "segoeui.ttf", 19)
f20 = ImageFont.truetype(F + "segoeui.ttf", 21)
f20b = ImageFont.truetype(F + "seguisb.ttf", 21)
f28 = ImageFont.truetype(F + "segoeui.ttf", 28)
fmark = ImageFont.truetype(F + "seguisb.ttf", 18)
marks = []

# ---- toolbar: make room after Mapping Editor and add Flow Editor
TB = src.getpixel((1700, 100))
part = src.crop((1092, 48, 1660, 172))
d.rectangle((1092, 48, 1660 + 180, 172), fill=TB)
im.paste(part, (1092 + 180, 48))
cx = 1092 + 90
# a small node-and-link icon in the toolbar's line style
for (x, y) in ((cx - 32, 78), (cx + 30, 64), (cx + 30, 110)):
    d.rounded_rectangle((x - 14, y - 10, x + 14, y + 10), radius=9, outline=(235, 235, 238), width=4)
d.line((cx - 18, 78, cx + 16, 64), fill=(235, 235, 238), width=4)
d.line((cx - 18, 78, cx + 16, 110), fill=(235, 235, 238), width=4)
tw = d.textlength("Flow Editor", font=f28)
d.text((cx - tw / 2, 130), "Flow Editor", font=f28, fill=(235, 235, 238))
d.rounded_rectangle((1096, 52, 1268, 170), radius=6, outline=ORANGE, width=3)
marks.append((1, 1268, 56))


def menu(x, y, items, w=430, title=None):
    h = sum(12 if t == "-" else 40 for t, _ in items) + 12 + (36 if title else 0)
    d.rectangle((x + 6, y + 6, x + w + 6, y + h + 6), fill=(0, 0, 0))
    d.rectangle((x, y, x + w, y + h), fill=(36, 36, 41), outline=BORDER)
    yy = y + 6
    if title:
        d.text((x + 16, yy + 4), title, font=f18, fill=MUTED)
        yy += 36
    for t, kind in items:
        if t == "-":
            d.line((x + 10, yy + 6, x + w - 10, yy + 6), fill=BORDER)
            yy += 12
            continue
        if kind == "new":
            d.rectangle((x + 2, yy, x + w - 2, yy + 38), fill=(40, 52, 98))
        col = RED if kind == "danger" else (TEXT if kind != "grey" else MUTED)
        d.text((x + 18, yy + 7), t, font=f20b if kind == "new" else f20, fill=col)
        yy += 40
    return y + h


# ---- the shared row menu on Button 2, Add Action replaced
d.rounded_rectangle((25, 878, 2246, 938), radius=4, outline=BLUE, width=3)
menu(300, 935, [("Undo", "grey"), ("Redo", "grey"), ("-", ""), ("Edit in Flow Editor", "new"), ("Rename", ""), ("History", ""),
                ("Find uses…", ""), ("-", ""), ("Module Setup…", ""), ("Appearance…", ""), ("-", ""), ("Delete actions…", "danger")])
marks.append((2, 300, 1080))

# ---- Tools › Mapping, as an inset
d.text((1690, 470), "the Tools › Mapping menu, open", font=f18, fill=MUTED)
menu(1690, 500, [("Logical Device", ""), ("Device Mapping Editor", ""), ("Binding Flow Editor", "new"), ("Action Library", "new"),
                 ("Auto Mapping Tool", ""), ("Manage Modes", ""), ("Search…", ""), ("Health…", "")], w=480)
marks.append((3, 1690, 566))
d.text((1690, 838), "Double-click a row or press Enter: the", font=f18, fill=MUTED)
d.text((1690, 862), "Flow Editor opens at that control.", font=f18, fill=MUTED)
marks.append((4, 1676, 850))

notes = [
    (1, "A toolbar button, Flow Editor, beside Mapping Editor (the window title says Binding Flow Editor); the toolbar already drops to icons when the window is narrow."),
    (2, "The row menu the four pages share (control_menu.js): Add Action becomes Edit in Flow Editor; Undo, Redo, Rename, History, Find uses…, Delete actions… stay."),
    (3, "Tools › Mapping lists the Binding Flow Editor and the Action Library, so View › Command Palette finds them too."),
    (4, "On a row: double-click, Enter, or the hover picture's Edit in Flow. Dropping a library item on a row opens the editor at that control with the item inserted."),
    (None, "Every way in is a declared control-API action (13 S119-S127), e.g. bindings.row.editInFlow {row}; the row menu items already carry their action ids."),
]
yy = SH + 10
for n, t in notes:
    if n is not None:
        d.ellipse((14, yy + 2, 38, yy + 26), fill=ORANGE)
        d.text((26 - d.textlength(str(n), font=fmark) / 2, yy + 3), str(n), font=fmark, fill=(0, 0, 0))
    d.text((50, yy + 2), t, font=f18, fill=TEXT)
    yy += 28
for n, mx, my in marks:
    d.ellipse((mx - 14, my - 14, mx + 14, my + 14), fill=ORANGE)
    d.text((mx - d.textlength(str(n), font=fmark) / 2, my - 12), str(n), font=fmark, fill=(0, 0, 0))
im.save(OUT / "j-entry-points.png")
print(OUT / "j-entry-points.png", im.size)
