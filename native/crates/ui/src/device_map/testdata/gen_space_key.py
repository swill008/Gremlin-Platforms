# ruff: noqa: ANN001, ANN002, ANN201, ANN204, E501
"""Golden for device_map/space_key.rs: runs the real (frozen) DeviceMapSpaceKey.eventFilter over
fake events (type, key, auto-repeat) and records, for every event, what it returned, `held`, and
how many heldChanged signals it sent.

    USERPROFILE=<temp dir> <venv python> -I gen_space_key.py <repo root> space_key_golden.json
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, sys.argv[1])
from PySide6 import QtCore  # noqa: E402

app = QtCore.QCoreApplication([])
sys.path.insert(0, str(Path(__file__).resolve().parent))
import frozen_device_map_options as o  # noqa: E402

E = QtCore.QEvent.Type
K = QtCore.Qt.Key
TYPES = {
    "press": E.KeyPress,
    "release": E.KeyRelease,
    "deactivate": E.ApplicationDeactivate,
    "activate": E.ApplicationActivate,
    "focus_out": E.FocusOut,
    "focus_in": E.FocusIn,
    "mouse": E.MouseButtonPress,
    "shortcut": E.ShortcutOverride,
    "window_deactivate": E.WindowDeactivate,
}


class Fake:
    def __init__(self, kind, key, repeat):
        self._t, self._k, self._r = kind, key, repeat

    def type(self):
        return self._t

    def key(self):
        return self._k

    def isAutoRepeat(self):
        return self._r


# (type name, key, auto-repeat)
SPACE, A, ESC = int(K.Key_Space), int(K.Key_A), int(K.Key_Escape)
STEPS = [
    ("press", SPACE, False),
    ("press", SPACE, True),
    ("press", SPACE, True),
    ("press", SPACE, False),
    ("release", SPACE, True),
    ("release", A, False),
    ("release", SPACE, False),
    ("release", SPACE, False),
    ("press", A, False),
    ("press", ESC, False),
    ("press", 0, False),
    ("release", SPACE, True),
    ("press", SPACE, False),
    ("press", A, False),
    ("release", A, False),
    ("focus_out", SPACE, False),
    ("focus_in", SPACE, False),
    ("mouse", SPACE, False),
    ("shortcut", SPACE, False),
    ("window_deactivate", SPACE, False),
    ("activate", SPACE, False),
    ("deactivate", SPACE, False),
    ("deactivate", SPACE, False),
    ("press", SPACE, False),
    ("release", SPACE, False),
    ("press", SPACE, False),
    ("deactivate", 0, True),
    ("release", SPACE, False),
    ("press", SPACE, True),
    ("release", SPACE, True),
    ("press", SPACE, False),
    ("release", SPACE, False),
]

model = o.DeviceMapSpaceKey()
seen = []
model.heldChanged.connect(lambda: seen.append(model.held))
watched = QtCore.QObject()
out = []
for name, key, repeat in STEPS:
    del seen[:]
    returned = model.eventFilter(watched, Fake(TYPES[name], K(key) if key in (SPACE, A, ESC) else key, repeat))
    out.append(
        {
            "type": int(TYPES[name]),
            "name": name,
            "key": key,
            "repeat": repeat,
            "returned": returned,
            "held": model.held,
            "signals": seen[:],
        }
    )

with open(sys.argv[2], "w", encoding="utf-8") as fh:
    fh.write(json.dumps({"steps": out}, indent=1) + chr(10))
