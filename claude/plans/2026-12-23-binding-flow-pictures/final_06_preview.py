"""BINDING-FLOW final screen 06: Preview (decision H): the real engine with recording outputs, the profile stopped.
Run: python -I final_06_preview.py <pictures folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from finaldraw import *  # noqa: E402,F403

s = Screen(run_text="Not running · Preview", run_col=(120, 150, 255))
d = s.d
# the Preview bar across the top of the chart
d.rounded_rectangle((450, 100, 1792, 148), radius=6, fill=(24, 32, 60), outline=BLUE, width=2)
d.text((466, 111), "Preview: nothing is sent to vJoy, keys, sounds or programs.", font=f20, fill=TEXT)
d.text((1110, 111), "Mode", font=f20, fill=MUTED)
d.rectangle((1170, 106, 1380, 142), fill=FIELD, outline=BORDER)
d.text((1182, 111), "Combat", font=f20, fill=TEXT)
d.text((1356, 110), "▾", font=fsym, fill=MUTED)
x = 1400
for t in ("Release all", "Stop Preview"):
    w = d.textlength(t, font=f20) + 30
    d.rounded_rectangle((x, 106, x + w, 142), radius=4, fill=(51, 51, 51))
    d.text((x + 15, 110), t, font=f20, fill=TEXT)
    x += w + 10
B = example(s, "preview", top=162)
# the X Axis box gets a small slider
xb = B["xa"]["box"]
d.line((xb[0] + 14, xb[1] + 52, xb[2] - 14, xb[1] + 52), fill=MUTED, width=3)
kx = xb[0] + 14 + (xb[2] - xb[0] - 28) * 0.71
d.ellipse((kx - 9, xb[1] + 43, kx + 9, xb[1] + 61), fill=(150, 175, 255))
# the Condition's tested control, set by hand
cb = B["cd"]["box"]
d.rounded_rectangle((cb[0], cb[3] + 6, cb[0] + 470, cb[3] + 40), radius=8, fill=(26, 26, 30), outline=BORDER)
d.text((cb[0] + 12, cb[3] + 11), "T.16000M · Button 5 (set by hand):", font=f18, fill=MUTED)
d.rounded_rectangle((cb[0] + 330, cb[3] + 10, cb[0] + 460, cb[3] + 36), radius=4, fill=BLUE)
d.text((cb[0] + 342, cb[3] + 11), "held", font=f18, fill=(255, 255, 255))
d.text((cb[0] + 436, cb[3] + 10), "▾", font=fsym, fill=(255, 255, 255))
# what it would have sent
ly = B["cbottom"] + 12
d.rounded_rectangle((450, ly, 1792, 1150), radius=8, fill=(26, 26, 30), outline=BORDER)
d.text((466, ly + 6), "WOULD SEND (nothing was sent)", font=f15, fill=MUTED)
rows = ["13:58:12.418  Key F5 press · Wait, round 3", "13:58:12.214  Key F5 press · Wait, round 2",
        "13:58:12.010  vJoy 1 Button 7 = on · Button 2 → Condition (true)",
        "13:58:11.874  vJoy 1 X Axis = 0.31 · X Axis → Response Curve", "13:58:11.802  Key F5 press · Button 3 → Tempo (long)"]
for i, t in enumerate(rows):
    d.text((466, ly + 30 + i * 30), t, font=f18, fill=TEXT)
s.mark(1, 450, 102)
s.mark(2, X0 + 16, B["b3"]["box"][1] - 6)
s.mark(3, cb[0] - 18, cb[3] + 23)
s.mark(4, X0 + 16, B["xa"]["box"][1] - 6)
s.mark(5, 450, ly + 4)
s.mark(6, 2020, 72)
s.mark(7, 1520, 1188)
s.status("View 100%    Showing: T.16000M (4 controls)    Preview · Mode Combat    Last: Key F5 (Wait, round 3)    The profile is stopped.")
s.save("06-flow-editor-preview.png", [
    (1, "Preview, with the profile stopped: nothing leaves the program. Pick the mode to try; Release all lets go of every held control; Stop Preview ends it."),
    (2, "Click a control box to press it, click again to release. Combat runs Default's Button 3 (its gate: inherited by Combat); a long press repeats F5 through the Wait box, on the real clock."),
    (3, "A Condition's tested control is set by hand, even a stick that isn't connected."),
    (4, "An axis gets a small slider; the value rides along the lit connections."),
    (5, "What it would have sent, newest first, with where each came from. The real engine runs: the same actions, memory and timers."),
    (6, "The library stays usable: the profile is stopped, so editing is allowed; an edit rebuilds Preview."),
    (7, "Status bar: Preview, its mode, the last thing it would have sent."),
    (None, "Change Mode and Pause act inside Preview only; Load Profile, Run Command and sounds are only listed; script bindings are not in Preview."),
])
