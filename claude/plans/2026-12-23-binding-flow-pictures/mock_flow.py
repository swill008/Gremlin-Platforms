"""Quick concept picture for BINDING-FLOW (to-do 249): the node editor on the Device Bindings
page. Drawn from scratch in the program's dark style; a concept, not a layout to approve.
Run: python -I mock_flow.py <out.png>"""
import sys

from PIL import Image, ImageDraw, ImageFont

OUT = sys.argv[1]
W, H = 1700, 1000
BG, PANEL, CARD, BORDER = (0, 0, 0), (24, 24, 27), (36, 36, 41), (63, 63, 70)
TEXT, MUTED, DIM = (232, 232, 236), (150, 150, 158), (95, 95, 102)
BLUE, GREEN, RED, AMBER, ORANGE = (98, 130, 255), (72, 200, 120), (225, 80, 80), (232, 196, 110), (251, 191, 36)
F = "C:/Windows/Fonts/"
f12 = ImageFont.truetype(F + "segoeui.ttf", 13)
f14 = ImageFont.truetype(F + "segoeui.ttf", 15)
f14b = ImageFont.truetype(F + "seguisb.ttf", 15)
f16 = ImageFont.truetype(F + "segoeui.ttf", 16)
f16b = ImageFont.truetype(F + "seguisb.ttf", 16)
fmark = ImageFont.truetype(F + "seguisb.ttf", 14)
fmono = ImageFont.truetype(F + "consola.ttf", 13)
fsym = ImageFont.truetype(F + "seguisym.ttf", 15)

im = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(im)

# Title bar, menu bar, main toolbar.
d.rectangle((0, 0, W, 36), fill=(32, 32, 32))
d.text((14, 9), "test profile Gremlin Platforms.xml  —  Gremlin-Platforms R2", font=f14, fill=TEXT)
for i, t in enumerate(["—", "▢", "✕"]):
    d.text((W - 110 + i * 40, 8), t, font=f16, fill=TEXT)
x = 14
for t in ["File", "Tools", "Debug", "Help"]:
    d.text((x, 44), t, font=f14, fill=TEXT); x += d.textlength(t, font=f14) + 22
d.line((0, 70, W, 70), fill=(30, 30, 34))
tb = [("Run", False), ("Input Tester", False), ("Search", False), ("Health", False), ("Device Library", False), ("Flow", True)]
x = 14
marks = []
for t, new in tb:
    w = d.textlength(t, font=f14) + 22
    d.rounded_rectangle((x, 78, x + w, 106), radius=4, fill=(51, 51, 51) if not new else (40, 52, 98),
                        outline=BLUE if new else None, width=2)
    d.text((x + 11, 83), t, font=f14, fill=TEXT)
    if new:
        marks.append((1, x + w + 14, 92))
    x += w + 8

# Page header: device and the List / Flow switch.
d.text((14, 118), "VKBsim Gladiator EVO R", font=f16b, fill=TEXT)
sx = 260
for t, on in [("List", False), ("Flow", True)]:
    w = d.textlength(t, font=f14) + 26
    d.rounded_rectangle((sx, 114, sx + w, 140), radius=4, fill=BLUE if on else (51, 51, 51))
    d.text((sx + 13, 118), t, font=f14, fill=(255, 255, 255) if on else TEXT); sx += w + 4
marks.append((2, sx + 14, 127))
# Live state and dry run on the right of the header.
d.ellipse((1120, 121, 1132, 133), fill=GREEN)
d.text((1140, 118), "Live: the profile is running", font=f14, fill=TEXT)
d.rounded_rectangle((1350, 114, 1460, 140), radius=4, fill=(51, 51, 51))
d.rectangle((1364, 121, 1376, 133), outline=MUTED, width=2)
d.text((1384, 118), "Dry run", font=f14, fill=MUTED)
marks.append((8, 1474, 127))

# Left: the foldable setup tree.
LX0, LX1, TOP, BOT = 10, 320, 150, 970
d.rectangle((LX0, TOP, LX1, BOT), fill=PANEL, outline=BORDER)
d.text((LX0 + 12, TOP + 8), "SETUP", font=f12, fill=MUTED)
d.rounded_rectangle((LX0 + 10, TOP + 30, LX1 - 10, TOP + 56), radius=3, fill=(16, 16, 18), outline=BORDER)
d.text((LX0 + 18, TOP + 34), "Find a control…", font=f14, fill=DIM)
tree = [(0, "▾", "VKBsim Gladiator EVO R", True, False), (1, "▾", "Buttons", False, False),
        (2, " ", "Button 1", False, True), (2, " ", "Button 2", False, False), (2, " ", "Button 3", False, False),
        (2, " ", "…", False, False), (1, "▸", "Axes (6)", False, False), (1, "▸", "Hat", False, False),
        (0, "▸", "VKBsim Gladiator EVO OT L", True, False), (0, "▸", "VKBSim NXT SEM THQ FSM.GA", True, False),
        (0, "▾", "Modes", True, False), (1, " ", "Default", False, False), (1, " ", "Combat", False, False),
        (0, "▸", "Outputs (vJoy 1-3)", True, False)]
y = TOP + 68
for lvl, arrow, name, bold, sel in tree:
    if sel:
        d.rectangle((LX0 + 2, y - 3, LX1 - 2, y + 23), fill=(40, 52, 98))
    d.text((LX0 + 12 + lvl * 18, y - 1), arrow, font=fsym, fill=MUTED)
    d.text((LX0 + 30 + lvl * 18, y), name, font=f14b if bold else f14, fill=TEXT)
    y += 30
marks.append((3, LX0 + 2, TOP + 80))

# Right: the palette.
PX0, PX1 = 1480, 1690
d.rectangle((PX0, TOP, PX1, BOT), fill=PANEL, outline=BORDER)
d.text((PX0 + 12, TOP + 8), "ADD TO THE CHART", font=f12, fill=MUTED)
pal = ["Map to vJoy", "Map to Keyboard", "Map to Mouse", "Map to Xbox", "Macro", "Condition", "Change Mode",
       "Response Curve", "Tempo", "Chain", "Smart Toggle", "Send OSC", "Pause / Resume", "Text to Speech"]
y = TOP + 34
for p in pal:
    d.rounded_rectangle((PX0 + 10, y, PX1 - 10, y + 30), radius=4, fill=CARD, outline=BORDER)
    for gy in (y + 10, y + 15, y + 20):
        for gx in (PX0 + 18, PX0 + 23):
            d.ellipse((gx - 1, gy - 1, gx + 1, gy + 1), fill=MUTED)
    d.text((PX0 + 32, y + 6), p, font=f14, fill=TEXT)
    y += 36
d.text((PX0 + 12, y + 6), "Drag onto the chart,", font=f12, fill=MUTED)
d.text((PX0 + 12, y + 22), "then draw a line to link it.", font=f12, fill=MUTED)
marks.append((7, PX1 - 4, TOP + 50))

# Canvas: grid, filter chip, boxes and flow lines.
CX0, CX1 = 330, 1470
d.rectangle((CX0, TOP, CX1, BOT), fill=(10, 10, 12), outline=BORDER)
for gx in range(CX0 + 20, CX1, 24):
    for gy in range(TOP + 20, BOT, 24):
        d.point((gx, gy), fill=(40, 40, 46))
d.rounded_rectangle((CX0 + 12, TOP + 10, CX0 + 330, TOP + 36), radius=12, fill=(40, 52, 98))
d.text((CX0 + 24, TOP + 14), "Showing: Button 1  ·  Show everything", font=f14, fill=TEXT)
marks.append((4, CX0 + 344, TOP + 23))


def node(x, y, w, title, sub, state="on", kind="action"):
    col = {"on": GREEN, "off": RED, "idle": BORDER, "sel": BLUE}[state]
    fill = {"input": (30, 38, 60), "gate": (34, 34, 40), "action": CARD, "output": (30, 44, 36)}[kind]
    d.rounded_rectangle((x, y, x + w, y + 58), radius=8, fill=fill, outline=col, width=2)
    d.text((x + 12, y + 8), title, font=f14b, fill=TEXT)
    d.text((x + 12, y + 32), sub, font=f12, fill=MUTED)
    d.ellipse((x - 6, y + 23, x + 6, y + 35), fill=col)            # in port
    d.ellipse((x + w - 6, y + 23, x + w + 6, y + 35), fill=col)    # out port
    return (x, y + 29, x + w, y + 29)


def link(a, b, state="on", label=None):
    col = {"on": GREEN, "idle": (80, 80, 88), "off": (110, 50, 50), "sel": BLUE}[state]
    (x1, y1), (x2, y2) = a, b
    pts = []
    for i in range(41):
        t = i / 40
        cx1, cx2 = x1 + (x2 - x1) * 0.5, x1 + (x2 - x1) * 0.5
        bx = (1 - t) ** 3 * x1 + 3 * (1 - t) ** 2 * t * cx1 + 3 * (1 - t) * t ** 2 * cx2 + t ** 3 * x2
        by = (1 - t) ** 3 * y1 + 3 * (1 - t) ** 2 * t * y1 + 3 * (1 - t) * t ** 2 * y2 + t ** 3 * y2
        pts.append((bx, by))
    d.line(pts, fill=col, width=4 if state in ("on", "sel") else 2, joint="curve")
    if label:
        mx, my = pts[20]
        tw = d.textlength(label, font=fmono)
        d.rounded_rectangle((mx - tw / 2 - 6, my - 20, mx + tw / 2 + 6, my - 3), radius=6, fill=(20, 20, 24), outline=col)
        d.text((mx - tw / 2, my - 18), label, font=fmono, fill=TEXT)
    if state == "sel":
        for p in (pts[0], pts[20], pts[-1]):
            d.rectangle((p[0] - 4, p[1] - 4, p[0] + 4, p[1] + 4), outline=BLUE, width=2)


# Binding 1 (Default mode): input -> mode -> claim -> pause -> condition -> two branches.
r_in = node(360, 250, 170, "EVO R · Button 1", "pressed (1)", "on", "input")
r_mode = node(570, 250, 150, "Mode: Default", "active", "on", "gate")
r_claim = node(760, 250, 140, "Claim", "free", "on", "gate")
r_cond = node(940, 250, 190, "Condition", "Button 2 held?  no", "on", "gate")
r_map_t = node(1180, 175, 160, "Map to vJoy", "true actions", "idle", "action")
r_map_f = node(1180, 330, 160, "Map to vJoy", "false actions", "on", "action")
r_out_t = node(1360, 175, 100, "vJoy 1", "Button 1", "idle", "output")
r_out_f = node(1360, 420, 100, "vJoy 1", "Button 2", "on", "output")
link(r_in[2:], r_mode[:2], "on", "0.01 ms")
link(r_mode[2:], r_claim[:2], "on")
link(r_claim[2:], r_cond[:2], "on")
link(r_cond[2:], r_map_t[:2], "idle")
link(r_cond[2:], r_map_f[:2], "on", "0.02 ms")
link(r_map_t[2:], r_out_t[:2], "idle")
link(r_map_f[2:], r_out_f[:2], "on", "0.03 ms")
marks.append((5, 940 - 18, 250 - 14))
marks.append((6, 760 + 70, 250 + 20 - 40))

# Binding 2 (Combat mode): stopped at the mode gate.
c_in = node(360, 600, 170, "EVO R · Button 1", "pressed (1)", "on", "input")
c_mode = node(570, 600, 150, "Mode: Combat", "not active", "off", "gate")
c_mac = node(760, 600, 150, "Macro", "3 steps", "idle", "action")
c_key = node(950, 600, 160, "Map to Keyboard", "F5", "idle", "output")
link(c_in[2:], c_mode[:2], "on")
link(c_mode[2:], c_mac[:2], "off")
link(c_mac[2:], c_key[:2], "sel")
d.text((760, 670), "selected link: Delete, or drag an end to relink", font=f12, fill=BLUE)
d.text((360, 560), "Mode Combat", font=f12, fill=MUTED)
d.text((360, 210), "Mode Default", font=f12, fill=MUTED)

# Status line.
d.text((CX0 + 12, BOT - 26), "Last press: Button 1 → vJoy 1 Button 2 in 0.06 ms end to end  ·  Combat binding stopped at its mode gate",
       font=f12, fill=MUTED)

for n, mx, my in marks:
    d.ellipse((mx - 11, my - 11, mx + 11, my + 11), fill=ORANGE)
    t = str(n); tw = d.textlength(t, font=fmark)
    d.text((mx - tw / 2, my - 9), t, font=fmark, fill=(0, 0, 0))
im.save(OUT)
print(OUT, im.size)
