"""BINDING-FLOW (to-do 249), decision F, question 1: how an edit in the chart takes effect.
One picture per option, the same small binding in each. Run: python -I mock_f1_edits.py <out folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flowdraw import *  # noqa: E402,F403

TREE = [(0, "▾", "T.16000M", True, False), (1, "▾", "Buttons", False, False),
        (2, " ", "Button 3", False, True), (0, "▾", "Modes", True, False), (1, " ", "Default", False, False)]


def base(title, subtitle):
    p = Pic(title, subtitle, "my profile.xml")
    p.tree(TREE)
    p.canvas()
    p.chip("Showing: T.16000M · Button 3")
    d = p.d
    d.rectangle((PX0, TOP, PX1, BOT), fill=PANEL, outline=BORDER)
    d.text((PX0 + 12, TOP + 10), "ACTION LIBRARY", font=f12, fill=MUTED)
    for i, t in enumerate(("Plain actions (27)", "Toggle on press", "Short / long press", "Hold to repeat a key")):
        d.rounded_rectangle((PX0 + 10, TOP + 34 + i * 40, PX1 - 10, TOP + 68 + i * 40), radius=4, fill=CARD, outline=BORDER)
        d.text((PX0 + 20, TOP + 41 + i * 40), t, font=f14, fill=TEXT)
    p.lane(TOP + 90, BOT - 10, "Mode Default")
    return p


def undo_bar(p, x, y, last):
    d = p.d
    for i, t in enumerate(("Undo", "Redo")):
        w = d.textlength(t, font=f14) + 24
        d.rounded_rectangle((x, y, x + w, y + 28), radius=4, fill=(51, 51, 51))
        d.text((x + 12, y + 4), t, font=f14, fill=TEXT)
        x += w + 6
    d.text((x + 8, y + 5), last, font=f14, fill=MUTED)


def binding(p, wire_state="sel", tempo_state="idle", tempo_sub="short 300 ms"):
    b = p.node(290, TOP + 200, "T.16000M · Button 3", "your control", "idle", "input")
    t = p.node(520, TOP + 200, "Tempo", tempo_sub, tempo_state, "action", outs=["short", "long"], minw=150)
    v = p.node(800, TOP + 160, "Map to vJoy", "vJoy 1 · Button 5", "idle", "output")
    k = p.node(800, TOP + 250, "Map to Keyboard", "F5", "idle", "output")
    p.link(b["out"], t["in"])
    p.link(t["short"], v["in"], wire_state)
    p.link(t["long"], k["in"])
    return b, t, v, k


def field_panel(p, box, title, rows, buttons):
    d = p.d
    x0, y0, x1, y1 = box
    d.rectangle((x0 + 4, y0 + 4, x1 + 4, y1 + 4), fill=(0, 0, 0))
    d.rounded_rectangle(box, radius=6, fill=(30, 30, 34), outline=BLUE, width=2)
    d.text((x0 + 14, y0 + 10), title, font=f14b, fill=TEXT)
    y = y0 + 42
    for label, value in rows:
        d.text((x0 + 14, y + 4), label, font=f14, fill=MUTED)
        d.rounded_rectangle((x0 + 150, y, x1 - 14, y + 28), radius=3, fill=(16, 16, 18), outline=BORDER)
        d.text((x0 + 160, y + 4), value, font=f14, fill=TEXT)
        y += 38
    bx = x1 - 14
    for label, primary in reversed(buttons):
        w = d.textlength(label, font=f14) + 28
        d.rounded_rectangle((bx - w, y1 - 42, bx, y1 - 14), radius=4, fill=BLUE if primary else (51, 51, 51))
        d.text((bx - w + 14, y1 - 38), label, font=f14, fill=(255, 255, 255) if primary else TEXT)
        bx -= w + 8


# ---------------------------------------------------------------- option a
p = base("Decision F, question 1 · option a) recommended: wiring takes effect at once, one Undo step each; settings in the action's own editor",
         "You just drew the wire Tempo (short) → Map to vJoy, then double-clicked Tempo.")
d = p.d
undo_bar(p, CX0 + 12, TOP + 46, "Last change: Add wire Tempo (short) → Map to vJoy")
p.mark(1, CX0 + 6, TOP + 52)
b, t, v, k = binding(p, "sel", "sel")
field_panel(p, (480, TOP + 330, 900, TOP + 560), "Tempo — the same editor as in Device Bindings",
            [("Short press", "300 ms"), ("Activate on", "press")], [("Cancel", False), ("OK", True)])
p.mark(2, 900, TOP + 330)
p.legend([
    (1, "Drawing, deleting or moving a wire, adding or deleting a box, dropping a library item: done at once, each one Undo step named in the shared Undo bar."),
    (2, "A box's settings open in that action's own editor (the one Device Bindings uses), with OK / Cancel as today; OK is one Undo step."),
    (None, "Like the Device Mapping Editor, where each drag is one Undo step (rig_history.js), and Device Bindings' \"Last change\" / \"Undo …\" labels (pane.rs)."),
])
p.save("f1-option-a.png")

# ---------------------------------------------------------------- option b
p = base("Decision F, question 1 · option b): changes collect as a draft; nothing takes effect until Apply",
         "You drew a wire, moved a box and changed Tempo; the bar says what is waiting.")
d = p.d
d.rounded_rectangle((CX0 + 12, TOP + 44, CX1 - 12, TOP + 78), radius=6, fill=(48, 40, 20), outline=AMBER)
d.text((CX0 + 26, TOP + 51), "3 changes not applied: Add wire, Move box, Tempo short press 300 → 250 ms", font=f14, fill=TEXT)
for i, (label, primary) in enumerate((("Apply", True), ("Discard", False))):
    w = d.textlength(label, font=f14) + 28
    x1 = CX1 - 24 - i * 110
    d.rounded_rectangle((x1 - w, TOP + 48, x1, TOP + 74), radius=4, fill=BLUE if primary else (51, 51, 51))
    d.text((x1 - w + 14, TOP + 51), label, font=f14, fill=(255, 255, 255) if primary else TEXT)
p.mark(1, CX0 + 6, TOP + 60)
b, t, v, k = binding(p, "sel", "sel", "short 250 ms (not applied)")
p.legend([
    (1, "Every change waits in a draft for the whole chart; Apply writes them together (one Undo step), Discard drops them."),
    (None, "Safer for big rewiring, but one more click for every small change, and the List view doesn't show your change until Apply."),
])
p.save("f1-option-b.png")

# ---------------------------------------------------------------- option c
p = base("Decision F, question 1 · option c): everything at once, settings edited right on the box",
         "Tempo's box opened up in place; each field change takes effect as you type, one Undo step each.")
d = p.d
undo_bar(p, CX0 + 12, TOP + 46, "Last change: Tempo short press 300 → 250 ms")
b = p.node(290, TOP + 200, "T.16000M · Button 3", "your control", "idle", "input")
box = (520, TOP + 180, 760, TOP + 330)
d.rounded_rectangle(box, radius=8, fill=CARD, outline=BLUE, width=2)
d.text((532, TOP + 188), "Tempo", font=f14b, fill=TEXT)
for i, (label, value) in enumerate((("Short", "250 ms"), ("On", "press"))):
    y = TOP + 220 + i * 40
    d.text((532, y + 4), label, font=f14, fill=MUTED)
    d.rounded_rectangle((600, y, 748, y + 28), radius=3, fill=(16, 16, 18), outline=BORDER)
    d.text((610, y + 4), value, font=f14, fill=TEXT)
d.ellipse((514, TOP + 249, 526, TOP + 261), fill=BLUE)
for i, name in enumerate(("short", "long")):
    py = TOP + 200 + i * 60
    d.ellipse((754, py - 6, 766, py + 6), fill=BLUE)
    d.text((769, py - 17), name, font=f12, fill=MUTED)
v = p.node(860, TOP + 160, "Map to vJoy", "vJoy 1 · Button 5", "idle", "output")
k = p.node(860, TOP + 250, "Map to Keyboard", "F5", "idle", "output")
p.link(b["out"], (520, TOP + 255)); p.link((760, TOP + 200), v["in"]); p.link((760, TOP + 260), k["in"])
p.mark(1, 760, TOP + 180)
p.legend([
    (1, "The box itself grows to show its settings; no editor window. Every action kind would need a second, box-sized editor beside its existing one."),
    (None, "Fewest clicks, but two editors per action to keep in step, and big actions (Macro, Condition) don't fit on a box."),
])
p.save("f1-option-c.png")
