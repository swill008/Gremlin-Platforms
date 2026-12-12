# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""What the action editors' backend goldens share (ACT-HOSTS part 2): every
family's generator (`make_editor_backend_<family>_expected.py`) imports this
FIRST, before any program module, so the hooks are off, then drives Python's
editor backend (`gremlin.ui.rust_action_editors.Backend`) over the golden
profiles and writes what each call answered and sent. The Rust backend
(`native/crates/ui/src/action_editor_backend.rs`) replays the same calls.

The program around the backend is replaced by fixed answers the Rust test's
fake world gives too (`World` below): device names, input labels, the
WINDOW trace, `QTimer.singleShot` (`later`), the editor objects' addresses
(1000 + sequence index), the binding model's parent (enumeration index 5).

Recorded per call: `who` ("<binding>#<sequence index>"), `name`, `args`,
`answer` (or `error`: "<class>: <str>") and `log`: the program's notices and
the backend's own lines in order. After an edit the generator records the
touched actions' properties (`props`) and the binding's tree (`tree`).
"""

from __future__ import annotations

import importlib.util
import json
import os
import sys
import tempfile
import uuid
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="editor_backend_")
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
_spec = importlib.util.spec_from_file_location("fh", ROOT / "test" / "fake_hardware.py")
assert _spec is not None and _spec.loader is not None
_fh = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_fh)
_fh.install(vjoy_ids=(1,))
# isort: split
import gremlin.windows_event_hook  # noqa: E402

# No keyboard or mouse hook, ever (as test/conftest.py).
gremlin.windows_event_hook.enabled = False
# isort: split
import threading  # noqa: E402
from xml.etree import ElementTree  # noqa: E402

from PySide6 import QtCore  # noqa: E402

from gremlin import (  # noqa: E402
    input_monitor,
    plugin_manager,
    references,
    shared_state,
    trace,
)
from gremlin.config import Configuration  # noqa: E402
from gremlin.profile import Profile  # noqa: E402
from gremlin.signal import signal  # noqa: E402
from gremlin.types import InputType, PropertyType  # noqa: E402
from gremlin.ui import action_models  # noqa: E402
from gremlin.ui import profile as ui  # noqa: E402
from gremlin.ui import rust_action_editors as ed  # noqa: E402

plugin_manager.PluginManager()

# The setting joystick_gremlin registers at start-up, with a hidden and a
# sorted entry (the menu's order rule).
_cfg = Configuration()
if not _cfg.exists("action", "general", "action-priorities"):
    _cfg.register(
        "action",
        "general",
        "action-priorities",
        PropertyType.List,
        [],
        "Priority order of the actions",
        {},
        True,
    )
_cfg.set(
    "action",
    "general",
    "action-priorities",
    [["Map to vJoy", True], ["Description", True], ["Tempo", False]],
)

G = ROOT / "test" / "golden_files" / "profile"
ENUMERATION_INDEX = 5
LOG: list[str] = []

_n = [0]


def _fake_uuid4() -> uuid.UUID:
    _n[0] += 1
    return uuid.UUID(f"00000000-0000-4000-8000-{_n[0]:012d}")


uuid.uuid4 = _fake_uuid4

for _name in (
    "actionsChanged",
    "inputItemChanged",
    "reloadCurrentInputItem",
    "profileChanged",
    "showNotification",
):

    def _rec(*args: Any, _n: str = _name) -> None:  # noqa: ANN401
        suffix = json.dumps(list(args), separators=(",", ":")) if args else ""
        LOG.append(f"notice:{_n}{suffix}")

    getattr(signal, _name).connect(_rec)


# The world the Rust test's fake gives the same way.
input_monitor.device_name = lambda guid: f"Device {str(guid)[:8]}"  # type: ignore[assignment]
references.input_label = (  # type: ignore[assignment]
    lambda kind, ident, guid=None: f"{InputType.to_string(kind)} {ident}"
)
TRACE_ON = [False]
trace.window_on = lambda: TRACE_ON[0]  # type: ignore[assignment]
trace.window = lambda control, text: LOG.append(f"trace:{control}|{text}")  # type: ignore[assignment]
ed._later = lambda _rec, name, arg: LOG.append(f"later:{name}[{arg}]")  # type: ignore[assignment]
ed._BASE_CALLS["later"] = ed._later
ed._BASE_CALLS["trace"] = lambda _rec, c, t: trace.window(c, t)
ed._BASE_CALLS["trace_on"] = lambda _rec: trace.window_on()


class _Parent(QtCore.QObject):
    """The binding model's InputItemModel parent: its enumeration index."""

    enumeration_index = ENUMERATION_INDEX


class FakeModel:
    """Stands in for an editor model in the binding model's tree: its record."""

    def __init__(
        self,
        data: Any,  # noqa: ANN401
        binding: Any,  # noqa: ANN401
        index: Any,  # noqa: ANN401
        parent_index: Any,  # noqa: ANN401
        parent: Any,  # noqa: ANN401
    ) -> None:
        self.action_data = data
        self.sequence_index = index
        handle = next(ed._handles)
        self.rec = ed._Record(
            handle, type(data).tag, data, binding, index, parent_index
        )
        ed._records[handle] = self.rec

    @property
    def actionBehavior(self) -> str:  # noqa: N802 - the Qt property's name
        return ed._behavior(self.rec)

    def dispose(self) -> None:
        ed._records.pop(self.rec.handle, None)


# Each action's editor registers its backend calls when its model module loads.
for _folder in sorted((ROOT / "action_plugins").iterdir()):
    if (_folder / "model.py").exists():
        importlib.import_module(f"action_plugins.{_folder.name}.model")

action_models.model_for = lambda action: FakeModel  # type: ignore[assignment]
ed._address = lambda m: 1000 + m.sequence_index.index  # type: ignore[assignment]

_PARENT = _Parent()


def load(name: str) -> Profile:
    _n[0] = 0
    p = Profile()
    shared_state.current_profile = p
    p.from_xml(G / name)
    return p


def bindings(profile: Profile) -> list[Any]:
    found = []
    for items in profile.inputs.values():
        for item in items:
            found.extend(item.action_sequences)
    return found


def binding_model(binding: Any) -> ui.InputItemBindingModel:  # noqa: ANN401
    model = ui.InputItemBindingModel(binding, _PARENT)
    return model


def record(model: ui.InputItemBindingModel, sidx: int) -> Any:  # noqa: ANN401
    return model.get_action_model_by_sidx(sidx).rec


def take() -> list[str]:
    out = list(LOG)
    LOG.clear()
    return out


def plain(value: Any) -> Any:  # noqa: ANN401
    """A backend answer as JSON (tuples as lists, NaN as None)."""
    if isinstance(value, float) and value != value:
        return None
    if isinstance(value, (list, tuple)):
        return [plain(v) for v in value]
    if isinstance(value, dict):
        return {str(k): plain(v) for k, v in value.items()}
    return value


def call(
    steps: list[dict[str, Any]],
    who: str,
    rec: Any,  # noqa: ANN401
    name: str,
    *args: Any,  # noqa: ANN401
) -> Any:  # noqa: ANN401
    """One backend call, recorded."""
    step: dict[str, Any] = {"who": who, "name": name, "args": plain(list(args))}
    answer = None
    try:
        answer = ed.Backend().call(rec.handle, name, *args)
        step["answer"] = plain(answer)
    except Exception as e:  # noqa: BLE001 - recorded as Python raised it
        step["error"] = f"{type(e).__name__}: {e}"
    step["log"] = take()
    steps.append(step)
    return answer


def props(action: Any) -> dict[str, list[str]]:  # noqa: ANN401
    """An action's saved properties: name -> [type, value]."""
    node = action.to_xml()
    return {
        str(p.findtext("name")): [str(p.get("type")), p.findtext("value") or ""]
        for p in node.findall("property")
    }


def tree(model: ui.InputItemBindingModel) -> list[str]:
    return [
        str(model.get_action_model_by_sidx(i).action_data.id)
        for i in sorted(model._index_lookup)
    ]


def world() -> dict[str, Any]:
    """The facts the fake world gives: settings and plugin lists."""
    pm = plugin_manager.PluginManager()
    return {
        "priorities": plain(
            Configuration().value("action", "general", "action-priorities")
        ),
        "actions": {
            InputType.to_string(t): [[e.name, e.tag] for e in pm.type_action_map[t]]
            for t in (
                InputType.JoystickAxis,
                InputType.JoystickButton,
                InputType.JoystickHat,
            )
        },
        "icons": {tag: cls.icon for tag, cls in pm.tag_map.items()},
    }


def write(path: Path, result: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(result, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    names = [t.name for t in threading.enumerate()]
    assert not any("hook" in n.lower() for n in names), names
    print("written", path)
    sys.stdout.flush()
    sys.stderr.flush()
    # Qt's objects hang the interpreter's shutdown; nothing is left to write.
    os._exit(0)


__all__ = ["ElementTree"]
