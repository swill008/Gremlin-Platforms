"""BINDING-FLOW final screen 04: a box's settings, in the action's own editor (TempoAction.qml's fields),
opened by double-clicking the box. Run: python -I final_04_box_settings.py <pictures folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from finaldraw import *  # noqa: E402,F403

s = Screen()
B = example(s, "edit")
s.outline(B["tp"]["box"])
x0, y0, x1, y1 = 640, 470, 1440, 880
s.dialog(x0, y0, x1, y1, "Tempo  ·  T.16000M · Button 3  ·  Mode Default")
d = s.d
d.text((x0 + 30, y0 + 70), "Long-press threshold (sec)", font=f20, fill=TEXT)
s.field(x0 + 360, y0 + 62, 160, "0.30")
d.text((x0 + 30, y0 + 130), "Activate on", font=f20, fill=TEXT)
s.radio(x0 + 360, y0 + 128, "press", True)
s.radio(x0 + 500, y0 + 128, "release", False)
d.rounded_rectangle((x0 + 30, y0 + 190, x1 - 30, y0 + 290), radius=6, fill=(30, 30, 34), outline=BORDER)
d.text((x0 + 48, y0 + 202), "Short press and Long press are this box's two connection points:", font=f18, fill=MUTED)
d.text((x0 + 48, y0 + 230), "connect them on the chart. Short goes to Smart Toggle, long to Map to Keyboard.", font=f18, fill=MUTED)
bx = s.button(x1 - 30, y1 - 64, "OK", True)
s.button(bx, y1 - 64, "Cancel")
s.mark(1, B["tp"]["box"][0] + 16, B["tp"]["box"][1] - 6)
s.mark(2, x0 + 600, y0 + 22)
s.mark(3, x0 + 30, y0 + 190)
s.mark(4, x1 - 230, y1 - 44)
s.mark(7, 1520, 1188)
s.status("View 100%    Showing: T.16000M (4 controls)    Mode Default    Editing: Tempo (OK is one Undo step)")
s.save("04-flow-editor-box-settings.png", [
    (1, "Double-click a box (Tempo here), or press Enter on it, to open its settings; the box stays outlined."),
    (2, "The same settings editor as today for that action (TempoAction.qml): Long-press threshold (sec), Activate on press / release."),
    (3, "What used to be lists inside the action (Short press, Long press) are now its connection points, connected on the chart."),
    (4, "OK applies the settings as one Undo step; Cancel changes nothing."),
    (7, "Status bar: what is being edited."),
])
