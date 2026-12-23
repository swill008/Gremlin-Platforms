"""BINDING-FLOW final screens 12 and 13 (the approved converter pictures, convert-1/2, re-drawn into final/). Decision L.1 refined by the user (2026-12-23): the one-time conversion as a
window at the first start: it gathers the old-layout files, saves the originals as a zip where the user
chooses, converts and checks each file, then offers to delete the old files (or keep them).
Two pictures, one per step, in the program's dark dialog style. Run: python -I final_12_13_converter.py <pictures folder>"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(".")
W, H = 1500, 1000
BG, PANEL, HEAD, FIELD, BORDER = (17, 17, 19), (24, 24, 27), (39, 39, 42), (0, 0, 0), (82, 82, 91)
TEXT, MUTED, DIM = (228, 228, 231), (150, 150, 158), (100, 100, 108)
BLUE, GREEN, AMBER, ORANGE, RED = (52, 98, 235), (72, 200, 120), (232, 196, 110), (251, 191, 36), (225, 80, 80)
F = "C:/Windows/Fonts/"
f15 = ImageFont.truetype(F + "segoeui.ttf", 16)
f18 = ImageFont.truetype(F + "segoeui.ttf", 19)
f18b = ImageFont.truetype(F + "seguisb.ttf", 19)
f22b = ImageFont.truetype(F + "seguisb.ttf", 23)
fsym = ImageFont.truetype(F + "seguisym.ttf", 19)
fmark = ImageFont.truetype(F + "seguisb.ttf", 17)

FILES = [("Profiles (3)", ["test profile Gremlin Platforms.xml", "HOTAS everyday.xml", "Flight sticks.xml"]),
         ("Device Library configurations (5)", ["VKBsim Gladiator EVO R · Default", "VKBsim Gladiator EVO R · autosaved",
                                                "VKBSim NXT SEM THQ FSM.GA · Default", "TWCS Throttle · Default", "T.16000M · Default"]),
         ("Recovery copies (1)", ["test profile Gremlin Platforms.xml (recovery copy)"])]


def frame(title):
    im = Image.new("RGB", (W, H), (0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rectangle((0, 0, W, 40), fill=(32, 32, 32))
    d.text((14, 9), title, font=f18, fill=TEXT)
    d.rectangle((0, 40, W, H - 150), fill=BG)
    return im, d


def button(d, x1, y, label, primary=False, danger=False):
    w = d.textlength(label, font=f18) + 34
    fill = RED if danger else (BLUE if primary else (51, 51, 51))
    d.rounded_rectangle((x1 - w, y, x1, y + 38), radius=4, fill=fill)
    d.text((x1 - w + 17, y + 7), label, font=f18, fill=(255, 255, 255) if (primary or danger) else TEXT)
    return x1 - w - 10


def legend(d, notes, marks):
    y = H - 140
    for n, t in notes:
        if n is not None:
            d.ellipse((14, y + 2, 36, y + 24), fill=ORANGE)
            d.text((25 - d.textlength(str(n), font=fmark) / 2, y + 3), str(n), font=fmark, fill=(0, 0, 0))
        d.text((48, y + 2), t, font=f18, fill=TEXT)
        y += 26
    for n, mx, my in marks:
        d.ellipse((mx - 13, my - 13, mx + 13, my + 13), fill=ORANGE)
        d.text((mx - d.textlength(str(n), font=fmark) / 2, my - 11), str(n), font=fmark, fill=(0, 0, 0))


# ---------------------------------------------------------------- step 1: what was found, where the zip goes
im, d = frame("Update your files for the Binding Flow Editor")
marks = []
d.text((30, 60), "Bindings are now saved as connections. These files use the old layout and must be converted", font=f18, fill=TEXT)
d.text((30, 86), "before they can be opened. Nothing is changed until you choose Save Zip and Convert.", font=f18, fill=TEXT)
y = 130
d.rectangle((30, y, W - 30, y + 380), fill=PANEL, outline=BORDER)
yy = y + 12
for head, names in FILES:
    d.text((46, yy), head, font=f18b, fill=TEXT)
    yy += 30
    for n in names:
        d.text((70, yy), n, font=f18, fill=MUTED)
        yy += 26
    yy += 8
marks.append((1, 16, y + 4))
y = 530
d.text((30, y), "Save the original files as a zip, in case you want to go back to an older version:", font=f18b, fill=TEXT)
d.rectangle((60, y + 36, W - 200, y + 74), fill=FIELD, outline=BORDER)
d.text((72, y + 44), "C:\\Users\\<you>\\Documents\\Gremlin Platforms old layout 2026-12-23.zip", font=f18, fill=TEXT)
button(d, W - 40, y + 36, "Choose…")
marks.append((2, 16, y + 12))
d.text((30, y + 100), "Convert and check every file (each one is opened again and compared with the original).", font=f18b, fill=TEXT)
d.text((60, y + 132), "History keeps its entries as they are; an old entry is converted when you restore it.", font=f15, fill=MUTED)
d.text((60, y + 154), "A file elsewhere (a Device Pack on your desktop) is converted when you open it, the same way.", font=f15, fill=MUTED)
marks.append((3, 16, y + 112))
x = button(d, W - 40, H - 210, "Save Zip and Convert", primary=True)
button(d, x, H - 210, "Not Now")
legend(d, [(1, "Found at the first start of the new version: every profile, Device Library configuration and recovery copy still in the old layout."),
           (2, "You choose where the zip of the originals goes; converting can't start without it (Not Now leaves everything as it is)."),
           (3, "Each converted file is read back and compared with the original: the same controls, actions and outputs."),
           (None, "Not Now: the files stay in the old layout and can't be opened until converted; the window comes back at the next start.")], marks)
(OUT / "final").mkdir(exist_ok=True)
im.save(OUT / "final" / "12-converter-before.png")
print(OUT / "final" / "12-converter-before.png")

# ---------------------------------------------------------------- step 2: results, then delete or keep
im, d = frame("Update your files for the Binding Flow Editor")
marks = []
d.text((30, 60), "All 9 files were converted and checked.", font=f22b, fill=GREEN)
d.text((30, 96), "The originals are saved in C:\\Users\\<you>\\Documents\\Gremlin Platforms old layout 2026-12-23.zip (2.4 MB).", font=f18, fill=TEXT)
button(d, W - 40, 90, "Show in Folder")
y = 140
d.rectangle((30, y, W - 30, y + 360), fill=PANEL, outline=BORDER)
yy = y + 12
rows = [("test profile Gremlin Platforms.xml", "same controls, actions and outputs · 1 shared Tempo kept as 2 boxes (each keeps its own memory, as before)"),
        ("HOTAS everyday.xml", "same controls, actions and outputs"),
        ("Flight sticks.xml", "same controls, actions and outputs"),
        ("VKBsim Gladiator EVO R · Default", "same controls, actions and outputs"),
        ("VKBsim Gladiator EVO R · autosaved", "same controls, actions and outputs"),
        ("VKBSim NXT SEM THQ FSM.GA · Default", "same controls, actions and outputs"),
        ("TWCS Throttle · Default", "same controls, actions and outputs"),
        ("T.16000M · Default", "same controls, actions and outputs"),
        ("test profile Gremlin Platforms.xml (recovery copy)", "same controls, actions and outputs")]
for name, note in rows:
    d.text((46, yy), "✓", font=fsym, fill=GREEN)
    d.text((76, yy), name, font=f18, fill=TEXT)
    d.text((540, yy + 2), note, font=f15, fill=MUTED if "Tempo" not in note else AMBER)
    yy += 37
marks.append((1, 16, y + 4))
marks.append((2, 530, y + 16))
y = 530
d.text((30, y), "The old files are no longer needed by this version. Delete them to clean up?", font=f18b, fill=TEXT)
d.text((60, y + 34), "They are in the zip above. Keeping them does no harm: this version never reads them again.", font=f15, fill=MUTED)
d.rectangle((60, y + 70, W - 60, y + 160), fill=PANEL, outline=BORDER)
d.text((76, y + 80), "Old layout (before Binding Flow)\\", font=f18, fill=TEXT)
d.text((76, y + 108), "9 files · 2.4 MB · in your Gremlin Platforms data folder", font=f15, fill=MUTED)
marks.append((3, 16, y + 12))
x = button(d, W - 40, H - 210, "Keep Them", primary=True)
button(d, x, H - 210, "Delete Old Files…", danger=True)
legend(d, [(1, "Every file is listed with what the check found. A file that fails is left in the old layout and listed with the reason."),
           (2, "Where behaviour had to be kept by hand (a shared Tempo or Smart Toggle gets one box per place), the line says so."),
           (3, "The originals were moved to one folder and zipped; Delete Old Files… asks once more, then removes that folder. Keep Them leaves it."),
           (None, "The converter is one-time code: tracked as an OT entry in the to-do list, kept until you say to remove it.")], marks)
im.save(OUT / "final" / "13-converter-after.png")
print(OUT / "final" / "13-converter-after.png")
