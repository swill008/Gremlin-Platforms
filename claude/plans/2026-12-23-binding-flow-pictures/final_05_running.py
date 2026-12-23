"""BINDING-FLOW final screen 05: the editor while the profile runs: the live layer (decision G) and look-only
editing (F.3 b). Run: python -I final_05_running.py <pictures folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from finaldraw import *  # noqa: E402,F403

s = Screen(run_text="Running", run_col=GREEN, lib_dim=True)
B = example(s, "run")
d = s.d
top = B["top"]
# hovering the short connection shows that step's time
pts = B["short_wire"]
hx, hy = pts[22]
nb = s.note(1040, top + 44, ["Tempo → Smart Toggle · 0.02 ms"], col=BORDER, fill=(36, 36, 41))
d.line((nb[2], nb[3] - 10, hx - 4, hy), fill=BORDER, width=2)
d.ellipse((hx - 6, hy - 6, hx + 6, hy + 6), outline=TEXT, width=2)
# where a press stopped: red, with the reason
cb = B["cd"]["box"]
d.rounded_rectangle((cb[0], cb[3] + 6, cb[0] + 500, cb[3] + 38), radius=14, fill=(60, 24, 24), outline=RED, width=2)
d.text((cb[0] + 14, cb[3] + 10), "stopped here: Button 5 isn't held (nothing on false)", font=f18, fill=TEXT)
d.text((466, 1124), "Lit paths fade 2 s after the last press; only the path a press took is lit, the rest stays grey.", font=f15, fill=MUTED)
s.mark(1, X0 + 16, B["b3"]["box"][1] - 6)
s.mark(2, cb[0] + 16, cb[1] - 6)
s.mark(3, X0 + 16, B["xa"]["box"][1] - 6)
s.mark(4, nb[0] - 2, nb[1] + 4)
s.mark(5, 2020, 72)
s.mark(6, 2040, 26)
s.mark(7, 1520, 1188)
s.status("View 100%    Showing: T.16000M (4 controls)    Mode Default    Last press: Button 3 → vJoy 1 Button 5 in 0.06 ms end to end")
s.save("05-flow-editor-running.png", [
    (1, "The last press is lit green through its gates and boxes (Button 3, short press); connections it didn't take stay grey."),
    (2, "Where a press stopped, the box turns red and says why (Button 2: the Condition was false, and nothing is on false)."),
    (3, "Axes: the value rides on the lit connections, at most 10 times a second (Trace's axis rate, 0.1-50)."),
    (4, "Hovering a connection shows that step's time; the status bar shows the whole press, end to end."),
    (5, "While the profile runs, the chart is look-only: the library's rows are greyed; boxes can still be moved and tidied."),
    (6, "\"Running\" at the right. A Pause gate appears on each path only while the profile is paused (boxes that keep running are marked)."),
    (7, "Status bar: the last press and its time, end to end."),
])
