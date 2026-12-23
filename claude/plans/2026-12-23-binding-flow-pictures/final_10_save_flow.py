"""BINDING-FLOW final screen 10: Save as Flow: selected boxes become a flow in Action Library › Mine.
Run: python -I final_10_save_flow.py <pictures folder>"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from finaldraw import *  # noqa: E402,F403

s = Screen(mine_open=True)
B = example(s, "edit")
d = s.d
top = B["top"]
sel = ("tp", "st", "v5", "k5", "wt")
for k in sel:
    s.outline(B[k]["box"], BLUE, pad=4, width=3)
bx0, by0, bx1, by1 = X3 - 14, top + 30, 1786, top + 300
d.rounded_rectangle((bx0, by0, bx1, by1), radius=14, outline=(120, 150, 240), width=2)
d.text((bx0 + 6, by1 + 4), "5 boxes selected", font=f18, fill=(150, 175, 255))
x0, y0, x1, y1 = 560, 560, 1500, 1110
s.dialog(x0, y0, x1, y1, "Save as Flow")
d.text((x0 + 30, y0 + 70), "Name", font=f20, fill=TEXT)
s.field(x0 + 200, y0 + 62, 710, "Short toggles, long repeats")
d.text((x0 + 30, y0 + 126), "Description", font=f20, fill=TEXT)
d.rectangle((x0 + 200, y0 + 118, x0 + 910, y0 + 206), fill=FIELD, outline=BORDER)
d.text((x0 + 212, y0 + 126), "Tempo: a short press toggles vJoy 1 Button 5; a long press sends F5", font=f18, fill=TEXT)
d.text((x0 + 212, y0 + 154), "and repeats it every 200 ms while held.", font=f18, fill=TEXT)
d.text((x0 + 30, y0 + 228), "Level", font=f20, fill=TEXT)
s.radio(x0 + 200, y0 + 226, "Simple", False)
s.radio(x0 + 340, y0 + 226, "Advanced", True)
d.text((x0 + 30, y0 + 282), "Saved to", font=f20, fill=TEXT)
d.text((x0 + 200, y0 + 282), "Action Library › Mine (export it from there to share it)", font=f20, fill=MUTED)
d.rounded_rectangle((x0 + 30, y0 + 336, x1 - 30, y0 + 406), radius=6, fill=(30, 30, 34), outline=BORDER)
d.text((x0 + 46, y0 + 346), "1 open end: where the connection into Tempo came from (Button 3's Claim).", font=f18, fill=MUTED)
d.text((x0 + 46, y0 + 374), "Whoever inserts the flow connects their own control there. Nothing in the profile changes.", font=f18, fill=MUTED)
bx = s.button(x1 - 30, y1 - 64, "Save", True)
s.button(bx, y1 - 64, "Cancel")
s.mark(1, bx0, by0)
s.mark(2, x0, y0)
s.mark(3, x0 + 30, y0 + 336)
s.mark(4, 1814, 715)
s.mark(7, 1520, 1188)
s.status("View 100%    Showing: T.16000M (4 controls)    Mode Default    5 boxes selected")
s.save("10-flow-editor-save-flow.png", [
    (1, "Select boxes (drag a band, or Ctrl+click), then right-click › Save as Flow…, or drag them onto the library's Mine. Controls are never part of a flow."),
    (2, "Name and description (they become the library's \"what it does\"), Simple or Advanced; it is saved to Mine."),
    (3, "Where a connection came in from outside the selection, the flow gets an open end for the next user's own control."),
    (None, "The places of the boxes are saved with the flow, so it keeps its shape when inserted."),
    (4, "The saved flow appears under Mine in the docked library at once."),
    (7, "Status bar: how many boxes are selected."),
])
