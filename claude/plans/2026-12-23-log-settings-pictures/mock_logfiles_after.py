"""AFTER picture: reworked Log Files window (per-file Show, Empty instead of padlock, Open Logs Folder, copies .1 ... .N).
Based on the approved mock (T20), drawn in the style of the user's real
Save Diagnostics screenshot (its title bar and tick boxes are reused).
Run: python -I mock_logfiles_after.py <log-files-window.png (approved picture)> <out.png>"""
import sys

from PIL import Image, ImageDraw, ImageFont

SRC, OUT = sys.argv[1], sys.argv[2]
src = Image.open(SRC).convert("RGB")
W0 = src.width
EXTRA = 180
W = W0 + EXTRA  # wider window so the Show / Empty column fits

BG = (0, 0, 0)
BOX = (24, 24, 27)
BORDER = (63, 63, 70)
HEAD = (36, 36, 40)
TEXT = (232, 232, 232)
MUTED = (158, 158, 166)
DIM = (105, 105, 112)
BLUE = (98, 130, 255)
BTN = (51, 51, 51)
RED = (196, 43, 28)
ORANGE = (251, 191, 36)
TITLEBAR = (32, 32, 32)
TIP_BG = (45, 45, 48)

F = "C:/Windows/Fonts/"
f22 = ImageFont.truetype(F + "segoeui.ttf", 22)
f20 = ImageFont.truetype(F + "segoeui.ttf", 20)
f18 = ImageFont.truetype(F + "segoeui.ttf", 18)
f18b = ImageFont.truetype(F + "seguisb.ttf", 18)
f17 = ImageFont.truetype(F + "segoeui.ttf", 17)
fmark = ImageFont.truetype(F + "seguisb.ttf", 15)
ftitle = ImageFont.truetype(F + "segoeui.ttf", 18)

ticked = src.crop((65, 502, 93, 530))
unticked = src.crop((64, 782, 94, 812))


def partial(size):
    im = Image.new("RGB", (size, size), BG)
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((0, 0, size - 1, size - 1), radius=max(3, size // 7), fill=BLUE)
    t = max(3, size // 9)
    d.rectangle((size * 0.25, size / 2 - t / 2, size * 0.75, size / 2 + t / 2), fill=(255, 255, 255))
    return im


def tick(kind, size):
    if kind == "on":
        return ticked.resize((size, size), Image.LANCZOS)
    if kind == "part":
        return partial(size)
    return unticked.resize((size, size), Image.LANCZOS)


def lock_icon(d, x, y, colour):
    """A small padlock where an in-use file's tick box would be."""
    d.rounded_rectangle((x + 4, y + 10, x + 20, y + 22), radius=2, fill=colour)
    d.arc((x + 7, y + 2, x + 17, y + 16), 180, 360, fill=colour, width=2)


def size_text(n):
    k = round(n / 1024)
    return f"{n / 1048576:.1f} MB" if k >= 1024 else f"{k} KB"


# Real files from the user's data folder, 2026-12-23 (program started 02:09).
IN_USE = [  # written by the running program since it started
    ("system.log", 497663, "2026-12-23 05:18", "Log"),
    ("trace.log", 2095576, "2026-12-23 05:17", "Log"),
    ("qt.log", 73281, "2026-12-23 05:12", "Log"),
    ("device_helper.log", 121581, "2026-12-23 02:09", "Log"),
    ("logs.txt", 1669, "2026-12-23 05:18", "Text"),
]
OLDER = [  # rotated copies, .1 is the newest copy, .N the oldest
    ("system.log.1", 1048448, "2026-12-22 03:48", "Older log"),
    ("system.log.2", 1048520, "2026-12-21 19:33", "Older log"),
    ("system.log.3", 1047912, "2026-12-20 07:01", "Older log"),
    ("trace.log.1", 5242846, "2026-12-15 04:37", "Older log"),
    ("qt.log.1", 1048301, "2026-12-22 04:02", "Older log"),
    ("qt.log.2", 796068, "2026-12-21 19:26", "Older log"),
    ("logs.txt.1", 3050, "2026-12-21 19:25", "Older log"),
]
OTHER = [
    ("crash.log", 58397, "2026-11-01 19:36", "Log"),
    ("vjoy_install.log", 14981, "2026-11-22 05:29", "Log"),
    ("user.log", 230, "2026-11-23 04:21", "Log"),
    ("event.log", 0, "2026-12-13 09:52", "Log"),
]
RECORDS = [  # the program reads these: never cleared
    ("start-environments.jsonl", 3132, "2026-12-23 02:09", "JSON lines"),
    ("device-history.log", 2599, "2026-12-23 05:11", "Log"),
    ("running.marker", 30, "2026-12-23 02:09", "Marker"),
]
TESTER = [("tester.log", 465269, "2026-12-21 19:11", "Log")]

older_total = sum(r[1] for r in OLDER)
all_files = IN_USE + OLDER + OTHER + RECORDS + TESTER
all_total = sum(r[1] for r in all_files)
clearable = OLDER + OTHER + TESTER
clear_all_total = sum(r[1] for r in clearable)

# parent: (state, label, size text, children, child mode, expanded)
# child mode: "tick" (can be ticked), "lock" (in use), "kept" (program record)
GROUPS = [
    ("inuse", "In use by the program now", size_text(sum(r[1] for r in IN_USE)), IN_USE, "inuse", True),
    ("on", "Older copies", size_text(older_total), OLDER, "tick", True),
    ("off", "Other logs", size_text(sum(r[1] for r in OTHER)), OTHER, "tick", False),
    ("off", "Input Tester", size_text(sum(r[1] for r in TESTER)), TESTER, "tick", False),
    ("off", "Crash dumps", "none", [], "tick", False),
    ("kept", "Program records (kept: the program reads them)", size_text(sum(r[1] for r in RECORDS)), RECORDS, "kept", False),
]

BX0, BX1 = 31, W - 55
X_ARROW, X_PBOX, X_PLABEL = BX0 + 14, BX0 + 34, BX0 + 74
X_CBOX, X_CNAME = BX0 + 74, BX0 + 110
X_TYPE, X_DATE, X_SIZE_R = BX0 + 470, BX0 + 590, BX1 - 163
X_SHOW, X_EMPTY = BX1 - 146, BX1 - 86
HEAD_H, PAR_H, CHILD_H = 40, 42, 34

rows = []
for g in GROUPS:
    rows.append(("p",) + g)
    if g[5]:
        for c in g[3]:
            rows.append(("c", g[4], c))
tree_h = HEAD_H + sum(PAR_H if r[0] == "p" else CHILD_H for r in rows) + 2

TITLE_H = 48
INTRO_Y = TITLE_H + 26
TOOL_Y = INTRO_Y + 112
TREE_Y = TOOL_Y + 56
NOTE_Y = TREE_Y + tree_h + 16
BTN_Y = NOTE_Y + 48
H = BTN_Y + 38 + 40

out = Image.new("RGB", (W, H), BG)
# Title bar from the real window, with this window's title.
out.paste(src.crop((0, 0, 590, TITLE_H)), (0, 0))
out.paste(src.crop((590, 0, W0, TITLE_H)), (590 + EXTRA, 0))
d = ImageDraw.Draw(out)
d.rectangle((590, 0, 590 + EXTRA, TITLE_H), fill=TITLEBAR)
d.rectangle((46, 8, 600, 42), fill=TITLEBAR)
d.text((50, 13), "Gremlin-Platforms R2 2.0.7 - Log Files", font=ftitle, fill=(230, 230, 230))

marks = []

intro = ("The program's log files, its Input Tester logs and crash dumps. Tick what to clear: "
         "cleared files go to the Recycle Bin. A log the program is writing now can't be "
         "deleted, but Empty clears it. Show opens a file.")
# Wrap the intro to the window.
words, lines, cur = intro.split(), [], ""
for w_ in words:
    t = (cur + " " + w_).strip()
    if d.textlength(t, font=f22) > BX1 - BX0:
        lines.append(cur)
        cur = w_
    else:
        cur = t
lines.append(cur)
for i, ln in enumerate(lines):
    d.text((BX0, INTRO_Y + i * 30), ln, font=f22, fill=TEXT)

# Tool row.
n_on = len(OLDER)
d.text((BX0, TOOL_Y + 4), f"Log files ({len(all_files)}, {size_text(all_total)})", font=f22, fill=TEXT)
bx = BX1
for label in ("None", "All", "Suggested"):
    tw = d.textlength(label, font=f20)
    x0 = bx - tw - 28
    d.rectangle((x0, TOOL_Y, bx, TOOL_Y + 38), fill=BTN)
    if label == "Suggested":
        d.rectangle((x0, TOOL_Y, bx, TOOL_Y + 38), outline=BLUE, width=2)
    d.text((x0 + 14, TOOL_Y + 6), label, font=f20, fill=TEXT)
    bx = x0 - 10

# Tree box and header.
y0 = TREE_Y
d.rectangle((BX0, y0, BX1, y0 + tree_h), fill=BOX, outline=BORDER)
d.rectangle((BX0 + 1, y0 + 1, BX1 - 1, y0 + HEAD_H), fill=HEAD)
d.line((BX0 + 1, y0 + HEAD_H, BX1 - 1, y0 + HEAD_H), fill=BORDER)
hy = y0 + 9
d.text((X_PLABEL, hy), "Name", font=f18, fill=MUTED)
d.text((X_TYPE, hy), "Type", font=f18, fill=MUTED)
d.text((X_DATE, hy), "Date", font=f18, fill=MUTED)
sw = d.textlength("Size", font=f18b)
d.text((X_SIZE_R - sw - 18, hy), "Size", font=f18b, fill=TEXT)
ax, ay = X_SIZE_R - 10, y0 + HEAD_H / 2 + 2
d.polygon([(ax - 6, ay - 4), (ax + 6, ay - 4), (ax, ay + 4)], fill=TEXT)
d.text((X_SHOW, hy), "Action", font=f18, fill=MUTED)
for x in (X_TYPE - 12, X_DATE - 12, X_SIZE_R - 110, X_SHOW - 14):
    d.line((x, y0 + 8, x, y0 + HEAD_H - 8), fill=BORDER)

y = y0 + HEAD_H + 1
tip_at = None
older_parent_y = None


def link(x, cy, label, hover=False):
    tw = d.textlength(label, font=f18)
    col = (140, 165, 255) if hover else BLUE
    d.text((x, cy - 12), label, font=f18, fill=col)
    d.line((x, cy + 11, x + tw, cy + 11), fill=col)
    return x, tw


def pill(mx, my, text):
    tw = d.textlength(text, font=fmark)
    w = max(22, tw + 14)
    d.rounded_rectangle((mx - w / 2, my - 11, mx + w / 2, my + 11), radius=11, fill=ORANGE)
    d.text((mx - tw / 2, my - 10), text, font=fmark, fill=(0, 0, 0))


for r in rows:
    if r[0] == "p":
        _, state, label, size, children, mode, expanded = r
        cy = y + PAR_H / 2
        if children:
            if expanded:
                d.polygon([(X_ARROW - 6, cy - 4), (X_ARROW + 6, cy - 4), (X_ARROW, cy + 5)], fill=MUTED)
            else:
                d.polygon([(X_ARROW - 4, cy - 6), (X_ARROW + 5, cy), (X_ARROW - 4, cy + 6)], fill=MUTED)
        if state == "kept":
            lock_icon(d, X_PBOX + 2, int(cy - 14), DIM)
            colour = MUTED
        elif state == "inuse":
            colour = TEXT  # no padlock and no tick box: these are emptied, not ticked
        else:
            out.paste(tick(state, 28), (X_PBOX, int(cy - 14)))
            colour = TEXT if children else DIM
        d.text((X_PLABEL, cy - 15), label, font=f22, fill=colour)
        tw = d.textlength(size, font=f22)
        d.text((X_SIZE_R - tw, cy - 15), size, font=f22, fill=MUTED)
        if label == "Older copies":
            older_parent_y = cy
        y += PAR_H
        d.line((BX0 + 10, y - 1, BX1 - 10, y - 1), fill=(34, 34, 38))
    else:
        _, mode, (name, n, date, kind) = r
        cy = y + CHILD_H / 2
        hover = mode == "inuse" and name == "trace.log"
        if hover:
            d.rectangle((BX0 + 2, y, BX1 - 2, y + CHILD_H - 1), fill=(33, 33, 37))
        if mode == "inuse":
            colour = TEXT
        else:
            out.paste(tick("on", 24), (X_CBOX, int(cy - 12)))
            colour = TEXT
        d.text((X_CNAME, cy - 13), name, font=f20, fill=colour)
        d.text((X_TYPE, cy - 13), kind, font=f20, fill=MUTED)
        d.text((X_DATE, cy - 13), date, font=f20, fill=MUTED)
        st = size_text(n)
        tw = d.textlength(st, font=f20)
        d.text((X_SIZE_R - tw, cy - 13), st, font=f20, fill=MUTED)
        link(X_SHOW, cy, "Show")
        if mode == "inuse":
            ex, etw = link(X_EMPTY, cy, "Empty", hover)
            if hover:
                tip_at = (ex + etw / 2, cy)
            if name == "system.log":
                marks.append(("5 6 8", W - 30, cy))
            if name == "device_helper.log":
                pass
        if name == "system.log.1":
            marks.append(("7", W - 30, cy))
        y += CHILD_H

# Tool tip over the hovered Empty link (mouse pointer drawn on it).
if tip_at:
    tx, ty = tip_at
    px, py = int(tx), int(ty)
    d.polygon([(px, py), (px, py + 22), (px + 6, py + 16), (px + 11, py + 25), (px + 14, py + 23),
               (px + 9, py + 14), (px + 16, py + 14)], fill=(255, 255, 255), outline=(0, 0, 0))
    tip = ["Empties this log; the program", "keeps writing to it."]
    tw = max(d.textlength(t, font=f17) for t in tip)
    bx1_ = BX1 - 6
    bx0, by0 = bx1_ - tw - 20, py + 30
    d.rectangle((bx0, by0, bx1_, by0 + 56), fill=TIP_BG, outline=BORDER)
    for i, t in enumerate(tip):
        d.text((bx0 + 10, by0 + 6 + i * 23), t, font=f17, fill=TEXT)

# Note line and buttons.
d.text((BX0, NOTE_Y), f"{n_on} ticked, {size_text(older_total)}. Cleared files go to the Recycle Bin.",
       font=f20, fill=MUTED)


def button(x0, label, fill, text=TEXT, font=f20):
    tw = d.textlength(label, font=font)
    d.rectangle((x0, BTN_Y, x0 + tw + 28, BTN_Y + 38), fill=fill)
    d.text((x0 + 14, BTN_Y + 6), label, font=font, fill=text)
    return x0 + tw + 28


x = button(BX0, f"Clear {n_on} Logs ({size_text(older_total)})", BTN)
x = button(x + 12, f"Clear All Logs ({size_text(clear_all_total)})", RED, (255, 255, 255))
x1 = x + 12
x = button(x1, "Open Logs Folder", BTN)
marks.append(("6", x + 24, BTN_Y + 19))
cw = d.textlength("Cancel", font=f20)
button(BX1 - cw - 28, "Cancel", BTN)

for n, mx, my in marks:
    pill(mx, my, str(n))

out.save(OUT)
print(OUT, out.size, "older", size_text(older_total), "clear all", size_text(clear_all_total), "files", len(all_files))
