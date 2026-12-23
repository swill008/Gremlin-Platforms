"""BINDING-FLOW (to-do 249), pieces question 3 (E.2.3): where pieces are kept and how they are shared.
One picture per option. Option b's Device Library window is a simplified drawing, not the real
window (if b is chosen, its picture is redone on a real screenshot).
Run: python -I mock_e2_3_store.py <out folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flowdraw import *  # noqa: E402,F403

PIECES = [("Toggle by mode", "Smart Toggle that sends vJoy in Combat, F5 elsewhere", "made by you · 2026-12-23"),
          ("Throttle detents", "Split Axis with two detent buttons", "imported · 2026-12-20"),
          ("Hold to repeat F5", "Wait-box loop, 200 ms, while held", "made by you · 2026-12-22")]


def menu(p, x, y, items, hl=None):
    d = p.d
    w = max(d.textlength(t, font=f14) for t in items if t != "-") + 40
    h = sum(10 if t == "-" else 30 for t in items) + 8
    d.rectangle((x + 4, y + 4, x + w + 4, y + h + 4), fill=(0, 0, 0))
    d.rectangle((x, y, x + w, y + h), fill=(36, 36, 41), outline=BORDER)
    yy = y + 4
    for t in items:
        if t == "-":
            d.line((x + 8, yy + 5, x + w - 8, yy + 5), fill=BORDER)
            yy += 10
            continue
        if t == hl:
            d.rectangle((x + 2, yy, x + w - 2, yy + 28), fill=SELBG)
        d.text((x + 16, yy + 5), t, font=f14, fill=TEXT)
        yy += 30


def search(p, x0, y, x1, text):
    d = p.d
    d.rounded_rectangle((x0, y, x1, y + 28), radius=3, fill=(16, 16, 18), outline=BORDER)
    d.text((x0 + 8, y + 5), text, font=f14, fill=DIM)


def piece_rows(p, x0, y, x1, heading, rows, sel=0):
    d = p.d
    d.text((x0 + 2, y), heading, font=f12, fill=MUTED)
    y += 22
    boxes = []
    for i, (name, desc, meta) in enumerate(rows):
        box = (x0, y, x1, y + 78)
        d.rounded_rectangle(box, radius=6, fill=SELBG if i == sel else CARD, outline=BORDER)
        d.text((x0 + 10, y + 6), name, font=f14b, fill=TEXT)
        d.text((x0 + 10, y + 30), desc[:34] + ("…" if len(desc) > 34 else ""), font=f12, fill=TEXT)
        d.text((x0 + 10, y + 52), meta, font=f12, fill=MUTED)
        boxes.append(box)
        y += 86
    return boxes, y


def flow_frame(title, subtitle):
    p = Pic(title, subtitle, "my profile.xml")
    p.tree([(0, "▾", "T.16000M", True, False), (1, "▸", "Buttons", False, False),
            (0, "▾", "Modes", True, False), (1, " ", "Default", False, False)])
    p.canvas()
    p.chip("Showing: everything")
    p.lane(TOP + 50, BOT - 10, "Mode Default")
    d = p.d
    d.rectangle((PX0, TOP, PX1, BOT), fill=PANEL, outline=BORDER)
    d.text((PX0 + 12, TOP + 8), "ADD TO THE CHART", font=f12, fill=MUTED)
    d.rounded_rectangle((PX0 + 10, TOP + 30, PX1 - 10, TOP + 60), radius=4, fill=CARD, outline=BORDER)
    d.text((PX0 + 20, TOP + 35), "▸", font=fsym, fill=MUTED)
    d.text((PX0 + 38, TOP + 36), "Actions (27)", font=f14, fill=TEXT)
    return p


# ---------------------------------------------------------------- option a
p = flow_frame("Pieces, question 3 · option a) recommended: one file per piece in a Pieces folder; kept and shared from the Flow window",
               "Every profile sees the same pieces. A piece is a file, so sharing one is sending a file.")
d = p.d
d.text((PX0 + 12, TOP + 76), "PIECES", font=f12, fill=MUTED)
w = d.textlength("Import Piece…", font=f14) + 20
d.rounded_rectangle((PX1 - 10 - w, TOP + 70, PX1 - 10, TOP + 96), radius=4, fill=(51, 51, 51))
d.text((PX1 - w, TOP + 74), "Import Piece…", font=f14, fill=TEXT)
search(p, PX0 + 10, TOP + 104, PX1 - 10, "Find a piece…")
boxes, yend = piece_rows(p, PX0 + 10, TOP + 140, PX1 - 10, "3 PIECES", PIECES, sel=0)
menu(p, PX0 - 150, boxes[0][1] + 40, ["Rename…", "Edit Description…", "-", "Export Piece…", "Show in Folder", "-", "Delete…"],
     hl="Export Piece…")
p.mark(1, PX1 - 10 - w - 14, TOP + 83)
p.mark(2, PX0 - 160, boxes[0][1] + 60)
# a selection on the canvas, with its own menu
s = p.node(420, TOP + 160, "Smart Toggle", "off", "sel", "action")
c = p.node(610, TOP + 160, "Condition", "mode is Combat?", "sel", "action", outs=["true", "false"], minw=170)
p.link(s["out"], c["in"], "sel")
p.band((400, TOP + 140, 860, TOP + 240), "2 boxes selected")
menu(p, 700, TOP + 250, ["Copy", "Delete", "-", "Save as Piece…"], hl="Save as Piece…")
p.mark(3, 690, TOP + 250)
d.text((CX0 + 40, BOT - 60), "Pieces folder: beside the Device Library's folder (Device Library Settings), e.g. …\\Gremlin Platforms\\Pieces\\Toggle by mode.gpiece",
       font=f12, fill=MUTED)
p.mark(4, CX0 + 22, BOT - 52)
p.legend([
    (1, "Import Piece… (or drop a piece file onto the palette) adds a piece someone sent you; the \"Before you insert\" box comes later, when you use it."),
    (2, "Each piece's menu: Rename, Edit Description, Export Piece… (write a copy anywhere to send), Show in Folder, Delete."),
    (3, "Select boxes on the chart, right-click, Save as Piece…: asks a name and a description (like a Device Library configuration's)."),
    (4, "One file per piece, in one folder for every profile; nothing about pieces is stored in a profile."),
])
p.save("e2-3-option-a.png")

# ---------------------------------------------------------------- option b
p = Pic("Pieces, question 3 · option b): pieces kept in the Device Library, beside devices (simplified drawing, not the real window)",
        "The Device Library gets a PIECES heading; the Flow palette lists the same pieces to drag in.", "Device Library")
d = p.d
d.rectangle((0, 0, W - 130, 34), fill=(32, 32, 32))
d.text((14, 7), "Device Library", font=f14, fill=TEXT)
d.rectangle((10, TOP, 420, BOT), fill=PANEL, outline=BORDER)
y = TOP + 12
for head, rows in [("CONNECTED", ["T.16000M", "TWCS Throttle"]), ("NOT CONNECTED", ["VKBsim Gladiator EVO R"]),
                   ("INTERNAL INPUTS", ["Keyboard", "OSC", "Logical Device"]),
                   ("PIECES", ["Toggle by mode", "Throttle detents", "Hold to repeat F5"])]:
    d.text((22, y), head, font=f12, fill=ORANGE if head == "PIECES" else MUTED)
    y += 22
    for r in rows:
        if r == "Toggle by mode":
            d.rectangle((12, y - 3, 418, y + 23), fill=SELBG)
        d.text((34, y), r, font=f14, fill=TEXT)
        y += 28
    y += 8
p.mark(1, 110, TOP + 12 + 3 * 22 + 6 * 28 + 3 * 8 + 9)
d.rectangle((430, TOP, W - 10, BOT), fill=(10, 10, 12), outline=BORDER)
d.text((450, TOP + 14), "Toggle by mode", font=f16b, fill=TEXT)
d.text((450, TOP + 44), "Smart Toggle that sends vJoy in Combat, F5 elsewhere", font=f14, fill=TEXT)
d.text((450, TOP + 70), "Made by you · saved 2026-12-23 · 4 boxes · 1 open end", font=f12, fill=MUTED)
oe = p.open_end(500, TOP + 200)
s = p.node(560, TOP + 171, "Smart Toggle", "", "idle", "action")
c = p.node(750, TOP + 171, "Condition", "mode is Combat?", "idle", "action", outs=["true", "false"], minw=170)
v = p.node(1010, TOP + 131, "Map to vJoy", "vJoy 1 · Button 5", "idle", "output")
k = p.node(1010, TOP + 221, "Map to Keyboard", "F5", "idle", "output")
p.link(oe["out"], s["in"]); p.link(s["out"], c["in"]); p.link(c["true"], v["in"]); p.link(c["false"], k["in"])
d.text((450, TOP + 320), "preview (looking only)", font=f12, fill=MUTED)
bx = 450
for t in ("Export Piece…", "Rename…", "Delete…"):
    w = d.textlength(t, font=f14) + 24
    d.rounded_rectangle((bx, TOP + 360, bx + w, TOP + 388), radius=4, fill=(51, 51, 51))
    d.text((bx + 12, TOP + 364), t, font=f14, fill=TEXT)
    bx += w + 8
p.mark(2, 450 - 12, TOP + 374)
p.legend([
    (1, "A new PIECES heading in the Device Library's list, beside devices and internal inputs; the library's File › Import also takes piece files."),
    (2, "The details pane shows the piece (looking only) with Export, Rename and Delete, like a device's configurations."),
    (None, "The Flow palette lists the same pieces to drag in. Two windows show pieces; the Device Library is no longer devices only."),
])
p.save("e2-3-option-b.png")

# ---------------------------------------------------------------- option c
p = flow_frame("Pieces, question 3 · option c): pieces kept inside each profile",
               "The palette shows this profile's own pieces; another profile has its own list. Sharing is Export Piece… to a file.")
d = p.d
boxes, yend = piece_rows(p, PX0 + 10, TOP + 76, PX1 - 10, "THIS PROFILE'S PIECES", PIECES[:2], sel=0)
w = d.textlength("Import Piece…", font=f14) + 20
d.rounded_rectangle((PX0 + 10, yend + 4, PX0 + 10 + w, yend + 30), radius=4, fill=(51, 51, 51))
d.text((PX0 + 20, yend + 8), "Import Piece…", font=f14, fill=TEXT)
p.mark(1, boxes[0][2] - 8, boxes[0][1] + 8)
d.text((CX0 + 44, TOP + 120), "Open another profile and its palette shows only that profile's pieces:", font=f14, fill=TEXT)
d.text((CX0 + 44, TOP + 146), "to use \"Toggle by mode\" there, Export Piece… here, then Import Piece… there.", font=f14, fill=TEXT)
p.mark(2, CX0 + 28, TOP + 130)
p.legend([
    (1, "Pieces are saved in the profile file, so they travel with that profile wherever it goes."),
    (2, "Each profile has its own list; using a piece in another profile means exporting and importing it."),
    (None, "History would record saving and deleting pieces, as they are part of the profile."),
])
p.save("e2-3-option-c.png")
