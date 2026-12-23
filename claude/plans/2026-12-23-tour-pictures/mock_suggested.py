"""Mock-up on the user's real Save Diagnostics screenshot: the parts become parents of a file
tree (tri-state ticks), each file can be ticked, All / None, and sortable column headers.
Run: python -I mock_tree.py <source.png> <out.png>"""
import math
import sys

from PIL import Image, ImageDraw, ImageFont

SRC, OUT = sys.argv[1], sys.argv[2]
src = Image.open(SRC).convert("RGB")
W = src.width

BG = (0, 0, 0)
BOX = (24, 24, 27)
BORDER = (63, 63, 70)
HEAD = (36, 36, 40)
TEXT = (232, 232, 232)
MUTED = (158, 158, 166)
BLUE = (98, 130, 255)
BTN = (51, 51, 51)
ORANGE = (251, 191, 36)

F = "C:/Windows/Fonts/"
f_parent = ImageFont.truetype(F + "segoeui.ttf", 22)
f_child = ImageFont.truetype(F + "segoeui.ttf", 20)
f_head = ImageFont.truetype(F + "segoeui.ttf", 18)
f_headb = ImageFont.truetype(F + "seguisb.ttf", 18)
f_title = ImageFont.truetype(F + "segoeui.ttf", 22)
f_btn = ImageFont.truetype(F + "segoeui.ttf", 20)
f_mark = ImageFont.truetype(F + "seguisb.ttf", 15)

# Real tick boxes cut from the screenshot (the Logs row and the Window screenshots row).
ticked = src.crop((39, 210, 69, 240))
unticked = src.crop((39, 609, 69, 639))


def partial_box(size):
    im = Image.new("RGB", (size, size), BG)
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((0, 0, size - 1, size - 1), radius=max(3, size // 7), fill=BLUE)
    t = max(3, size // 9)
    d.rectangle((size * 0.25, size / 2 - t / 2, size * 0.75, size / 2 + t / 2), fill=(255, 255, 255))
    return im


def box(kind, size):
    if kind == "on":
        im = ticked.resize((size, size), Image.LANCZOS)
    elif kind == "off":
        im = unticked.resize((size, size), Image.LANCZOS)
    elif kind == "part":
        im = partial_box(size)
    else:  # "fixed": always included, shown ticked but turned off
        im = Image.blend(ticked.resize((size, size), Image.LANCZOS), Image.new("RGB", (size, size), BOX), 0.55)
    return im


def kb(n):
    k = round(n / 1024)
    if k >= 1024:
        return f"{n / 1048576:.1f} MB"
    return f"{k} KB"


# The Logs part's real files (name, bytes, date) from the user's logs folder, 2026-12-23 05:18.
LOGS = [
    ("crash.log", 58397, "2026-11-01 19:36"),
    ("device_helper.log", 121581, "2026-12-23 02:09"),
    ("device-history.log", 2599, "2026-12-23 05:11"),
    ("event.log", 0, "2026-12-13 09:52"),
    ("logs-before-2026-12-22.txt", 3050, "2026-12-21 19:25"),
    ("logs.txt", 1669, "2026-12-23 05:18"),
    ("qt-before-2026-12-22.log", 796068, "2026-12-21 19:26"),
    ("qt.log", 73281, "2026-12-23 05:12"),
    ("qt.log.1", 1176892, "2026-12-22 04:02"),
    ("running.marker", 30, "2026-12-23 02:09"),
    ("start-environments.jsonl", 3132, "2026-12-23 02:09"),
    ("system-before-2026-12-22.log", 1005950, "2026-12-21 19:33"),
    ("system-before-2026-12-22.log.1", 1043791, "2026-12-20 07:01"),
    ("system.log", 497663, "2026-12-23 05:18"),
    ("system.log.1", 1048448, "2026-12-22 03:48"),
    ("trace.log", 2095576, "2026-12-23 05:17"),
    ("trace.log.1", 5242846, "2026-12-15 04:37"),
    ("user.log", 230, "2026-11-23 04:21"),
    ("vjoy_install.log", 14981, "2026-11-22 05:29"),
]
UNTICKED = {"trace.log.1", "qt.log.1", "system.log.1", "system-before-2026-12-22.log",
            "system-before-2026-12-22.log.1", "qt-before-2026-12-22.log", "logs-before-2026-12-22.txt"}


def kind_of(name):
    if name.endswith(".jsonl"):
        return "JSON lines"
    if name.endswith(".txt"):
        return "Text"
    if name.endswith(".marker"):
        return "Marker"
    if name.endswith(".1"):
        return "Older log"
    return "Log"


logs_sorted = sorted(LOGS, key=lambda r: -r[1])  # sorted by Size, largest first
logs_total = sum(r[1] for r in LOGS)
logs_on = sum(r[1] for r in LOGS if r[0] not in UNTICKED)

# Parents in their fixed order; the sort applies to the files inside each one.
PARENTS = [
    ("fixed", "Report (always included: README.txt, versions.json)", "9 KB", False),
    ("part", "Logs (with the trace when there is one)",
     f"{13.0 - sum(n for nm, n, _ in LOGS if nm in UNTICKED) / 1048576:.1f} of 13.0 MB", True),
    ("on", "Settings", "58 KB", False),
    ("on", "Devices", "5 KB", False),
    ("on", "Module files", "56 KB", False),
    ("on", "Device exports (.gmap, all modes)", "7.6 MB", False),
    ("on", "History", "21 KB", False),
    ("on", "vJoy driver report", "1 KB", False),
    ("off", "Window screenshots (every open window)", "about 500 KB", False),
    ("on", "The open profile", "252 KB", False),
    ("on", "Windows errors", "about 20 KB", False),
]

# Layout
TOP = 200            # where the old part rows started
BOTTOM_SRC = 1015    # the old file box ended here; keep everything below it
BX0, BX1 = 31, W - 25
HEAD_H, PAR_H, CHILD_H = 40, 42, 34
TOOL_H = 56
X_ARROW, X_PBOX, X_PLABEL = BX0 + 14, BX0 + 34, BX0 + 74
X_CBOX, X_CNAME = BX0 + 74, BX0 + 110
X_TYPE, X_DATE, X_SIZE_R = BX0 + 470, BX0 + 590, BX1 - 16

rows = []
for kind, label, size, expanded in PARENTS:
    rows.append(("parent", kind, label, size, expanded))
    if expanded:
        for name, n, date in logs_sorted:
            rows.append(("child", "off" if name in UNTICKED else "on", name, kb(n), date))
tree_h = HEAD_H + sum(PAR_H if r[0] == "parent" else CHILD_H for r in rows) + 2
mid_h = TOOL_H + tree_h + 6
H = TOP + mid_h + (src.height - BOTTOM_SRC)

out = Image.new("RGB", (W, H), BG)
out.paste(src.crop((0, 0, W, TOP)), (0, 0))
out.paste(src.crop((0, BOTTOM_SRC, W, src.height)), (0, TOP + mid_h))
d = ImageDraw.Draw(out)

marks = []  # (number, x, y) orange markers for the chat's legend

# Tool row: count and All / None.
n_files = 57
n_off = len(UNTICKED) + 3 + 0  # two log files, plus the three unticked parts count as files below
ty = TOP + 10
d.text((BX0, ty + 4), "Files in the zip (52 ticked)", font=f_title, fill=TEXT)
bx = BX1
for label in ("None", "All", "Suggested"):
    tw = d.textlength(label, font=f_btn)
    x0 = bx - tw - 28
    d.rectangle((x0, ty, bx, ty + 38), fill=BTN)
    if label == "Suggested":
        d.rectangle((x0, ty, bx, ty + 38), outline=BLUE, width=2)
    d.text((x0 + 14, ty + 6), label, font=f_btn, fill=TEXT)
    bx = x0 - 10
marks.append((1, bx - 6, ty + 19))

# Tree box.
y0 = TOP + TOOL_H
d.rectangle((BX0, y0, BX1, y0 + tree_h), fill=BOX, outline=BORDER)
# Header.
d.rectangle((BX0 + 1, y0 + 1, BX1 - 1, y0 + HEAD_H), fill=HEAD)
d.line((BX0 + 1, y0 + HEAD_H, BX1 - 1, y0 + HEAD_H), fill=BORDER)
hy = y0 + 9
d.text((X_PLABEL, hy), "Name", font=f_head, fill=MUTED)
d.text((X_TYPE, hy), "Type", font=f_head, fill=MUTED)
d.text((X_DATE, hy), "Date", font=f_head, fill=MUTED)
size_lbl = "Size"
sw = d.textlength(size_lbl, font=f_headb)
d.text((X_SIZE_R - sw - 18, hy), size_lbl, font=f_headb, fill=TEXT)
# Sort arrow (largest first).
ax, ay = X_SIZE_R - 10, y0 + HEAD_H / 2 + 2
d.polygon([(ax - 6, ay - 4), (ax + 6, ay - 4), (ax, ay + 4)], fill=TEXT)
for x in (X_TYPE - 12, X_DATE - 12, X_SIZE_R - 110):
    d.line((x, y0 + 8, x, y0 + HEAD_H - 8), fill=BORDER)

y = y0 + HEAD_H + 1
first_part = first_child = None
for r in rows:
    if r[0] == "parent":
        _, kind, label, size, expanded = r
        cy = y + PAR_H / 2
        # Expander triangle.
        if expanded:
            d.polygon([(X_ARROW - 6, cy - 4), (X_ARROW + 6, cy - 4), (X_ARROW, cy + 5)], fill=MUTED)
        else:
            d.polygon([(X_ARROW - 4, cy - 6), (X_ARROW + 5, cy), (X_ARROW - 4, cy + 6)], fill=MUTED)
        out.paste(box(kind, 28), (X_PBOX, int(cy - 14)))
        colour = MUTED if kind == "fixed" else TEXT
        d.text((X_PLABEL, cy - 15), label, font=f_parent, fill=colour)
        tw = d.textlength(size, font=f_parent)
        d.text((X_SIZE_R - tw, cy - 15), size, font=f_parent, fill=MUTED)
        if kind == "part" and first_part is None:
            first_part = cy
        if label == "The open profile":
            added_y = cy
        y += PAR_H
        d.line((BX0 + 10, y - 1, BX1 - 10, y - 1), fill=(34, 34, 38))
    else:
        _, kind, name, size, date = r
        cy = y + CHILD_H / 2
        out.paste(box(kind, 24), (X_CBOX, int(cy - 12)))
        colour = TEXT if kind == "on" else MUTED
        d.text((X_CNAME, cy - 13), name, font=f_child, fill=colour)
        d.text((X_TYPE, cy - 13), kind_of(name), font=f_child, fill=MUTED)
        d.text((X_DATE, cy - 13), date, font=f_child, fill=MUTED)
        tw = d.textlength(size, font=f_child)
        d.text((X_SIZE_R - tw, cy - 13), size, font=f_child, fill=MUTED)
        if kind == "off" and first_child is None:
            first_child = cy
        y += CHILD_H
marks.append((2, BX0 - 16, first_child))
marks.append((3, BX0 - 16, added_y))

# The total beside Save follows the ticks.
total_on = 20.8 - (sum(n for nm, n, _ in LOGS if nm in UNTICKED) / 1048576) + 0.25 + 0.02
save_y = TOP + mid_h + (1540 - BOTTOM_SRC)
d.rectangle((130, save_y - 22, 600, save_y + 22), fill=BG)
d.text((136, save_y - 15), f"About {total_on:.1f} MB", font=f_title, fill=MUTED)

# Orange numbered markers (explained in the chat).
for n, x, yy in marks:
    r_ = 11
    d.ellipse((x - r_, yy - r_, x + r_, yy + r_), fill=ORANGE)
    t = str(n)
    tw = d.textlength(t, font=f_mark)
    d.text((x - tw / 2, yy - 10), t, font=f_mark, fill=(0, 0, 0))

out.save(OUT)
print(OUT, out.size, "logs on", kb(logs_on), "of", kb(logs_total), "total", f"{total_on:.1f}")
