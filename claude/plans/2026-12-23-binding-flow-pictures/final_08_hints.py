"""BINDING-FLOW final screen 08: the logic checker's hints (decided: hints only, never blocks). The example profile
with four problems added. Run: python -I final_08_hints.py <pictures folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from finaldraw import *  # noqa: E402,F403

s = Screen()
d = s.d
B = example(s, "edit", b4_out="vJoy 1 · Button 5")
top, yL = B["top"], B["top"] + 205
# problem 2: a second control feeds the same Tempo
tw = s.box(X0, yL + 10, "TWCS · Button 6", "your control", "input")
tg = s.box(X1, yL + 10, "Mode: Default", "active", "gate", edge=GATE, dashed=True)
tc = s.box(X2, yL + 10, "Claim", "claimed: TWCS", "gate", edge=GATE, dashed=True)
s.wire(tw["out"], tg["in"]); s.wire(tg["out"], tc["in"]); s.wire(tc["out"], B["tp"]["in"])
# problem 4: a box nothing reaches
lone = s.box(X3, B["ctop"] + 40, "Response Curve", "gentle centre", "action")
for k in ("cd", "tp", "v6"):
    s.bang(B[k]["box"])
s.bang(lone["box"])
cb = B["cd"]["box"]
d.text((cb[0], cb[3] + 10), "When the test is false nothing happens: nothing is connected to false.", font=f18, fill=AMBER)
n2 = s.note(700, top + 34, ["Two controls feed this Tempo: their presses mix", "(they share one memory). Fine if you meant it."])
d.line((n2[2], n2[1] + 30, B["tp"]["box"][2] - 18, B["tp"]["box"][1] - 4), fill=AMBER, width=2)
vb = B["v6"]["box"]
s.note(vb[2] + 22, vb[1] - 2, ["In Combat, vJoy 1 Button 5 is also set by Button 3", "(inherited from Default): two controls may fight over it."])
lb = lone["box"]
s.note(lb[2] + 30, lb[1] + 14, ["Nothing reaches this box: no connection comes in."])
s.mark(1, cb[0] + 16, cb[1] - 6)
s.mark(2, B["tp"]["box"][0] + 16, B["tp"]["box"][1] - 6)
s.mark(3, vb[0] + 16, vb[1] - 6)
s.mark(4, lb[0] + 16, lb[1] - 6)
s.mark(7, 1520, 1188)
s.status("View 100%    Showing: T.16000M, TWCS Throttle (5 controls)    Mode Default    Hints: 4 (click to go through them)")
s.save("08-flow-editor-hints.png", [
    (1, "A Condition with nothing on false: an amber mark, and a line saying what happens (nothing) when the test is false."),
    (2, "A timing box fed by two controls (Button 3 and TWCS Button 6): their presses mix in its one memory; the hint says it's fine if meant."),
    (3, "Two controls setting the same vJoy button in one mode (here Combat, through inheritance): they may fight over it."),
    (4, "A box nothing reaches: no connection comes in, so it never runs."),
    (7, "The status bar counts the hints; clicking it goes through them. Hints never stop saving, running or Preview."),
    (None, "Broken outputs and missing devices stay Health's job, as today."),
])
