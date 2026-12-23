"""BINDING-FLOW final screen 03: the Binding Flow Editor while editing (profile stopped).
Run: python -I final_03_editing.py <pictures folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from finaldraw import *  # noqa: E402,F403

s = Screen()
B = example(s, "edit")
# the connection just added, and its box, are selected (blue)
s.outline(B["tp"]["box"])
s.wire(B["tp"]["short"], B["st"]["in"], BLUE, 5)
s.mark(1, 530, 24)
s.mark(2, 120, 72)
s.mark(3, 422, 76)
s.mark(4, X1 + 20, B["top"] + 116)
s.mark(5, X3 + 20, B["top"] + 116)
s.mark(6, 2020, 72)
s.mark(7, 1520, 1188)
s.mark(8, B["inh"]["box"][2] - 16, B["ctop"] + 36)
s.status("View 100%    Showing: T.16000M (4 controls)    Mode Default    Last change: Add connection Tempo (short) → Smart Toggle")
s.save("03-flow-editor-editing.png", [
    (1, "Menu bar as in the Device Mapping Editor: File, Edit (Undo / Redo, Ctrl+Z), View, Insert, Arrange, Help; \"Not running\" at the right."),
    (2, "Setup: every device, control, mode and output; Find a control…; All / Bound / Not bound; drag a control onto the chart or an open end."),
    (3, "The canvas with the editor's rulers and grey; one lane per mode, laid out left to right: control, gates, actions, outputs."),
    (4, "Each path's gates, drawn dashed and read-only (not saved): Mode (active / not active / inherited) and Claim (double-click opens Module Setup)."),
    (5, "Boxes and connections: Tempo's short and long points; Smart Toggle keeps one memory; a loop must pass a Wait box; double-click a box for its settings."),
    (6, "The Action Library's items, docked: filters, Fits the picked control, actions and flows (Built-in, Mine, Imported); drag onto the chart."),
    (7, "Status bar: zoom, what is shown, the mode, and the last change (what Undo takes back). Each wiring change counts at once, one Undo step."),
    (8, "Combat runs Default's paths for the controls it has none of its own for (Button 2, Button 3, X Axis); Button 4 is Combat's own (as today)."),
])
