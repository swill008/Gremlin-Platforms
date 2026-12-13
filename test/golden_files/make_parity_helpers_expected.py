# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust parity tests of small ported helpers (PARITY).

python test/golden_files/make_parity_helpers_expected.py <repo root> test/golden_files/parity_helpers_expected.json
(run with a temporary USERPROFILE; it sets one itself).

Imports only the pure helper modules (gremlin.error, common, log_level, util, unknown_action,
axis_names, types); never the program. Where PySide6/win32 are not installed the imports are
stubbed (the helpers use none of them for these functions).
"""
import json
import logging
import os
import sys
import tempfile

root, out = sys.argv[1], sys.argv[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="parity_up_")
sys.path.insert(0, root)

import gremlin.windows_event_hook as _hooks

# No keyboard or mouse hook, whatever the modules start on import.
_hooks.enabled = False

import types
import uuid as _uuid

if "dill" not in sys.modules:
    try:
        import dill  # noqa: F401
    except ImportError:
        # Only the two built-in ids gremlin.modules.ids reads from dill.
        _d = types.ModuleType("dill")
        _d.UUID_Keyboard = _uuid.UUID("6f1d2b61-d5a0-11cf-bfc7-444553540000")
        _d.UUID_LogicalDevice = _uuid.UUID("f0af472f-8e17-493b-a1eb-7333ee8543f2")
        sys.modules["dill"] = _d
        _v = types.ModuleType("vigem")
        _v.__path__ = []
        _vi = types.ModuleType("vigem.ids")
        _vi.XBOX_TAB_GUID = "c8e4b6a1-3d92-4f17-9a50-7b2c4e8f1d60"
        sys.modules["vigem"], sys.modules["vigem.ids"] = _v, _vi

try:
    import win32api  # noqa: F401
    import PySide6  # noqa: F401
except ImportError:
    import importlib.abc, importlib.machinery
    from unittest.mock import MagicMock

    class _Stub(importlib.abc.MetaPathFinder, importlib.abc.Loader):
        def find_spec(self, name, path, target=None):
            if name.split(".")[0] in ("win32api", "win32con", "win32gui", "win32process",
                                      "pywintypes", "PySide6", "dill", "win32com"):
                return importlib.machinery.ModuleSpec(name, self, is_package=True)

        def create_module(self, spec):
            m = MagicMock()
            m.__path__ = []
            m.__name__ = spec.name
            m.__spec__ = spec
            return m

        def exec_module(self, m):
            pass

    sys.meta_path.insert(0, _Stub())

from gremlin import common, error, log_level, util
from gremlin.types import InputType
import ast

# gremlin.unknown_action pulls in the whole profile stack; unknown_note is a pure function, so
# its own source is run alone.
_tree = ast.parse(open(os.path.join(root, "gremlin", "unknown_action.py"), encoding="utf-8").read())
_fn = next(n for n in _tree.body if isinstance(n, ast.FunctionDef) and n.name == "unknown_note")
_ns: dict = {}
exec(compile(ast.Module([_fn], []), "unknown_action.py", "exec"), _ns)
unknown_note = _ns["unknown_note"]

from gremlin.modules import device_class

LIVE_VJOY = "11111111222233334444555555555555"
device_class._is_vjoy_id = lambda key: key == LIVE_VJOY  # the driver's list, faked

logging.disable(logging.CRITICAL)  # GremlinError logs on creation

NATURAL = [
    "Button 10", "Button 2", "button 2", "Button 1", "Button 01", "Button 001", "Button 100",
    "Axis 3", "axis 3", "", "a", "A", "b2", "B2", "b10", "2x", "10x", "x", "x1y2", "x1y10",
    "x1y9", "Hat 1", "Hat 12", "Hat 2", "007", "7", "07", "x\u0663", "x10", "x\u0661\u0660",
    "\u00df", "ss", "SS", "Stra\u00dfe 2", "Strasse 10", " 5", "5 ", "-1", "-10", "1.5", "1.10",
    "a" * 3 + "99999999999999999999999", "a" + "9" * 20 + "0",
]

UI_STRING = []
for t in (InputType.JoystickAxis,):
    for i in (-1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 100):
        UI_STRING.append({"type": InputType.to_string(t), "id": i, "text": common.input_to_ui_string(t, i)})
for t in (InputType.JoystickButton, InputType.JoystickHat, InputType.Mouse, InputType.VirtualButton):
    for i in (0, 1, 7, 128):
        try:
            UI_STRING.append({"type": InputType.to_string(t), "id": i, "text": common.input_to_ui_string(t, i)})
        except Exception:
            pass

LEVELS = [None, "", " ", "off", "OFF", "Off", "all", "ALL", "All", "debug", "DeBuG", "info",
          "INFO", "iNFO", "Info ", "  info\t", "warning", "WARNING", "warn", "WARN", "Warn ",
          "error", "ERROR", "eRRoR", "\tinfo\n", "nonsense", "warnings", "inf", "0", "false",
          "\u0131nfo", "\u0130NFO", "\u00a0info", "\u2003error", "\x1cinfo", "\x1finfo",
          "\uff25\uff32\uff32\uff2f\uff32", "all debug", "Off ", "CRITICAL"]

BOOLS = ["0", "1", "2", "10", "00", "01", "true", "True", "TRUE", "tRuE", "false", "False",
         "FALSE", "yes", "no", "", " ", "  1", "1 ", " true ", "\u0966", "\u0661", "\u0663",
         "\u00b2", "\u00bd", "\uff10\uff10", "\uff11", "1_0", "-1", "+1", "1.0", "\u0130",
         "TRUE\u00a0", "tr\u00fce"]

CLAMPS = [(v, lo, hi) for v in (-2.0, -1.0, 0.0, 0.5, 1.0, 3.0) for lo, hi in
          ((-1.0, 1.0), (1.0, -1.0), (0.0, 0.0), (0.25, 0.75), (-5.0, -2.0))]

TAGS = ["Release 1.0.0", "Gremlin-Platforms-R2-1.0.0", "v1.2.3", "1.2.3", "1.2", "1.2.3.4",
        "R2-10.20.30", "  1.2.3  ", "1.2.3-beta", "", "x", "12.3.4", "a.1.2.3", "1..2.3",
        ".1.2.3", "1.2.3.", "R2-001.002.003", "1.2.\u0663", "9.9.9\n"]

CURVES = []
for low, cl, ch, high, center in ((-32768, 0, 0, 32767, True), (0, 100, 200, 1000, True),
                                  (0, 0, 0, 65535, False), (-100, -50, 50, 100, True),
                                  (10, 10, 10, 20, True), (0, 5, 5, 10, False)):
    for raw in (-40000, low - 1, low, (low + cl) // 2, cl, cl + 1, ch, ch + 1, (ch + high) // 2,
                high, high + 1, 40000):
        f = (util.with_center_calibration(raw, low, cl, ch, high) if center
             else util.no_center_calibration(raw, low, high))
        CURVES.append({"curve": [low, cl, ch, high, center], "raw": raw, "value": f})


DC_GUIDS = [None, "", "none", "6f1d2b61-d5a0-11cf-bfc7-444553540000",
            "{6F1D2B61-D5A0-11CF-BFC7-444553540000}", "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70",
            "f0af472f-8e17-493b-a1eb-7333ee8543f2", "c8e4b6a1-3d92-4f17-9a50-7b2c4e8f1d60",
            "11111111-2222-3333-4444-555555555555", "99999999-2222-3333-4444-555555555555"]
DC_NAMES = ["", "Keyboard", "  keyboard ", "KEYBOARD", "OSC", "osc", "Logical  Device",
            "logical device", "logical_device", "vJoy Device 1", "vJoy 1", "vjoy", "Xbox 360 Controller",
            "Xbox 360 2", "Xbox pad 3", "xbox", "Xbox Wireless Controller", "Xbox 360 5",
            "Stick", "Keyboard.json", "Gremlin Xbox", "vjoy_2.json", "\u00e9"]
DC = []
for g in DC_GUIDS:
    for n in DC_NAMES:
        kind = device_class.device_kind(g, n)
        DC.append({"guid": g, "name": n, "kind": kind,
                   "class": device_class.class_of_kind(kind).value,
                   "can": {a: device_class.can(a, g, n) for a in device_class.CAN}})


def bool_result(v):
    try:
        return util.parse_bool(v)
    except Exception:
        return "err"


errors = []
for cls in (error.GremlinError, error.ProfileError, error.KeyboardError, error.MouseError,
            error.MissingImplementationError, error.VJoyError, error.VJoyBusyError,
            error.VJoyConcurrencyError, error.PluginError):
    for text in ("plain", "it's", 'say "x"', "line\nbreak", ""):
        e = cls(text)
        errors.append({"class": cls.__name__, "value": e.value, "str": str(e),
                       "is_vjoy": isinstance(e, error.VJoyError)})

data = {
    "natural_sorted": sorted(NATURAL, key=common.natural_key),
    "natural_inputs": NATURAL,
    "ui_string": UI_STRING,
    "levels": [[v, log_level.normalize_level(v)] for v in LEVELS],
    "bools": [[v, bool_result(v)] for v in BOOLS],
    "clamps": [[v, lo, hi, util.clamp(v, lo, hi)] for v, lo, hi in CLAMPS],
    "versions": [[t, util.version_from_tag(t)] for t in TAGS],
    "curves": CURVES,
    "unknown_notes": [[t, unknown_note(t)] for t in ("foo", "map-to-bar", "", "it's", "x y")],
    "errors": errors,
    "device_kinds": DC,
    "live_vjoy": LIVE_VJOY,
}
with open(out, "w", encoding="utf-8") as fh:
    json.dump(data, fh, indent=1, ensure_ascii=False)
    fh.write("\n")
print("wrote", out)
