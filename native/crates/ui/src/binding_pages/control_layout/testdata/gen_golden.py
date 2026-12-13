# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN001, ANN002, ANN003, ANN201, ANN202, ANN204, E501
"""Writes golden.json for binding_pages::control_layout (H24 part 2).

Drives the real gremlin.ui.control_layout.ControlLayoutModel over fakes and records, after
every scripted step: the return value (or the exception), every signal, notification, log line
and backend call in order, and the properties and rows. The Rust test replays the same steps
over its own copy of the fakes and compares all of it.

Run (from the repo root, any user folder; the program's own folders are never touched):
  USERPROFILE=<temp> <venv python> native/crates/ui/src/binding_pages/control_layout/testdata/gen_golden.py
"""

from __future__ import annotations

import copy
import json
import logging
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[7]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.ui.control_layout as cl  # noqa: E402
from gremlin.error import GremlinError, ProfileError  # noqa: E402
from gremlin.profile import DraftOutdated  # noqa: E402
from gremlin.signal import signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402

APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])
GUID = "G-1"
WORD = {
    InputType.JoystickButton: "button",
    InputType.JoystickAxis: "axis",
    InputType.JoystickHat: "hat",
}
LOG: list[str] = []
STATE: dict = {}


def fmt(*args) -> str:
    return ",".join("-" if a is None else str(a) for a in args)


class Raised(Exception):
    pass


# --- fakes ---------------------------------------------------------------------------------


class FakeItem:
    def __init__(self, d: dict) -> None:
        self.d = d

    type = property(
        lambda s: {
            "button": InputType.JoystickButton,
            "axis": InputType.JoystickAxis,
            "hat": InputType.JoystickHat,
        }[s.d["kind"]]
    )
    id = property(lambda s: s.d["id"])
    identifier = property(lambda s: f"{s.d['kind']}-{s.d['id']}")
    group = property(lambda s: s.d.get("group") or None)
    system_name = property(lambda s: s.d["system_name"])
    second_name = property(lambda s: s.d.get("second_name", ""))
    label = property(lambda s: s.d.get("label", ""))
    row_title = property(lambda s: s.d["row_title"])
    choice_label = property(lambda s: s.d["choice_label"])

    def __getattr__(self, name: str):
        if name == "hide_system" and "hide_system" in self.__dict__.get("d", {}):
            return self.d["hide_system"]
        raise AttributeError(name)

    def __setattr__(self, name: str, value) -> None:
        if name == "hide_system":
            LOG.append("store.hide_system=" + fmt(self.identifier, value))
            self.d["hide_system"] = value
        else:
            object.__setattr__(self, name, value)


class FakeStore:
    device_guid = GUID

    def create_many(self, kind, count, group, user_name):
        LOG.append(
            "store.create_many(" + fmt(WORD.get(kind), count, group, user_name) + ")"
        )
        if count > 50:
            raise GremlinError("Too many")
        top = max([i["id"] for i in self.items if i["kind"] == WORD[kind]] or [0])
        for n in range(count):
            word = WORD[kind]
            name = f"{word.capitalize()} {top + 1 + n}"
            self.items.append(
                {
                    "kind": word,
                    "id": top + 1 + n,
                    "group": group,
                    "system_name": name,
                    "second_name": user_name,
                    "label": "",
                    "row_title": name,
                    "choice_label": name,
                }
            )
            if group and group not in self.groups:
                self.groups.append(group)

    def __init__(self, sc: dict) -> None:
        self.groups = list(sc.get("groups", []))
        self.items = [dict(i) for i in sc.get("items", [])]

    def _find(self, ident):
        for i in self.items:
            if FakeItem(i).identifier == ident:
                return i
        raise KeyError(ident)

    def memento(self):
        return copy.deepcopy({"groups": self.groups, "items": self.items})

    def restore(self, m):
        LOG.append("store.restore")
        self.groups = copy.deepcopy(m["groups"])
        self.items = copy.deepcopy(m["items"])

    def group_names(self):
        return list(self.groups)

    def ordered(self):
        return [FakeItem(i) for i in self.items]

    def exists(self, ident):
        return any(FakeItem(i).identifier == ident for i in self.items)

    def __getitem__(self, ident):
        return FakeItem(self._find(ident))

    def ensure_group(self, name):
        LOG.append("store.ensure_group(" + fmt(name) + ")")
        if name == "":
            raise GremlinError("Give the group a name")
        if name not in self.groups:
            self.groups.append(name)
        return name

    def rename_group(self, old, new):
        LOG.append("store.rename_group(" + fmt(old, new) + ")")
        if old not in self.groups:
            raise KeyError(old)
        if new == "" or (new in self.groups and new != old):
            raise GremlinError(f"A group named {new} already exists")
        self.groups[self.groups.index(old)] = new
        for i in self.items:
            if i.get("group") == old:
                i["group"] = new

    def delete_group(self, name):
        LOG.append("store.delete_group(" + fmt(name) + ")")
        if name in self.groups:
            self.groups.remove(name)
        for i in self.items:
            if i.get("group") == name:
                i["group"] = ""

    def place(self, ident, group, before=None):
        LOG.append("store.place(" + fmt(ident, group, before) + ")")
        item = self._find(ident)
        self.items.remove(item)
        item["group"] = group or ""
        at = len(self.items)
        if before is not None:
            for n, i in enumerate(self.items):
                if FakeItem(i).identifier == before:
                    at = n
        self.items.insert(at, item)

    def move_group_before(self, name, before):
        LOG.append("store.move_group_before(" + fmt(name, before) + ")")
        self.groups.remove(name)
        at = self.groups.index(before) if before in self.groups else len(self.groups)
        self.groups.insert(at, name)

    def sort_within(self, how):
        LOG.append("store.sort_within(" + fmt(how) + ")")
        key = (
            (lambda i: i["system_name"].casefold())
            if how == "system"
            else (lambda i: (i.get("second_name") or i["system_name"]).casefold())
        )
        self.items.sort(key=key)

    def sort_groups(self):
        LOG.append("store.sort_groups")
        self.groups.sort(key=str.casefold)

    def set_user_label(self, ident, text):
        LOG.append("store.set_user_label(" + fmt(ident, text) + ")")
        self._find(ident)["second_name"] = text

    def delete(self, ident):
        LOG.append("store.delete(" + fmt(ident) + ")")
        self.items.remove(self._find(ident))


class FakeBinding:
    def __init__(self, data: dict) -> None:
        self.data = data
        self.root_action = data


class FakeInput:
    def __init__(self, device_id, kind, input_id, mode, sequences, scan=None) -> None:
        self.device_id = device_id
        self.input_type = kind
        self.input_id = input_id
        self.mode = mode
        self.action_sequences = [FakeBinding(copy.deepcopy(s)) for s in sequences]
        self.scan = scan or {}
        self.library = None

    def remove_item_binding(self, binding) -> None:
        self.action_sequences.remove(binding)


class FakeDraft:
    def __init__(self, item, whole) -> None:
        self.item = item
        self.whole = whole
        self.library = None


class FakeLibrary:
    def __init__(self, profile) -> None:
        self.p = profile

    def snapshot(self, item):
        if item is None:
            return None
        snap = {"sequences": [b.data for b in item.action_sequences], "scan": item.scan}
        if any(b.data["label"] == "Damaged" for b in item.action_sequences):
            snap["damaged"] = True
        return copy.deepcopy(snap)

    def restore(self, key, side, check_only=False):
        LOG.append(
            "lib.restore("
            + fmt(
                key[0],
                WORD.get(key[1]),
                key[2],
                key[3],
                "check" if check_only else "do",
                "none" if side is None else "copy",
            )
            + ")"
        )
        if side is not None and side.get("damaged"):
            raise ProfileError("damaged copy")
        if check_only:
            return
        found = self.p.find(*key)
        if side is None:
            if found is not None:
                found.action_sequences = []
            return
        if found is None:
            found = FakeInput(key[0], key[1], key[2], key[3], [])
            found.library = self
            self.p.inputs.append(found)
        found.action_sequences = [
            FakeBinding(copy.deepcopy(s)) for s in side["sequences"]
        ]
        found.scan = side["scan"]

    def release(self, roots):
        LOG.append("lib.release")

    def draft(self, real, seq, key=None, blank=False):
        LOG.append(
            "lib.draft("
            + fmt(
                None if real is None else "real",
                seq,
                None if key is None else WORD.get(key[1]),
                "blank" if blank else "copy",
            )
            + ")"
        )
        mode = key[3] if key else real.mode
        if blank:
            seqs = [{"label": "New action", "dest": "", "leaves": []}]
        elif real is None:
            seqs = []
        elif seq is None:
            seqs = [b.data for b in real.action_sequences]
        else:
            seqs = [real.action_sequences[seq].data]
        shadow = FakeInput(GUID, InputType.JoystickButton, 0, mode, seqs)
        draft = FakeDraft(shadow, seq is None and not blank)
        draft.library = self
        STATE["draft"] = draft
        return draft

    def commit(self, draft, real, where):
        LOG.append("lib.commit(" + fmt(where) + ")")
        if STATE.get("outdated"):
            raise DraftOutdated("outdated")
        new = [copy.deepcopy(b.data) for b in draft.item.action_sequences]
        if where is None:
            real.action_sequences = [FakeBinding(d) for d in new]
            return 0
        if where == -1:
            real.action_sequences.append(
                FakeBinding(
                    new[0] if new else {"label": "Action", "dest": "", "leaves": []}
                )
            )
            return len(real.action_sequences) - 1
        real.action_sequences[where] = FakeBinding(new[0])
        return where

    def discard(self, draft):
        LOG.append("lib.discard")


class FakeModes:
    def __init__(self, names) -> None:
        self.names = names

    def mode_names(self):
        LOG.append("profile.mode_names")
        return list(self.names)


class FakeProfile:
    def __init__(self, sc: dict) -> None:
        self.modes = FakeModes(sc.get("modes", ["Default"]))
        self.library = FakeLibrary(self)
        self.inputs_list: list[FakeInput] = []
        for d in sc.get("inputs", []):
            kind = {
                "button": InputType.JoystickButton,
                "axis": InputType.JoystickAxis,
                "hat": InputType.JoystickHat,
            }[d["kind"]]
            fi = FakeInput(
                GUID, kind, d["id"], d["mode"], d.get("sequences", []), d.get("scan")
            )
            fi.library = self.library
            self.inputs_list.append(fi)

    @property
    def inputs(self):
        class _Inputs:
            def __init__(s, outer):
                s.outer = outer

            def get(s, guid, default=None):
                LOG.append("profile.inputs")
                return s.outer.inputs_list if guid == GUID else default

            def append(s, x):
                s.outer.inputs_list.append(x)

        return _Inputs(self)

    def find(self, guid, kind, input_id, mode):
        for i in self.inputs_list:
            if (i.device_id, i.input_type, i.input_id, i.mode) == (
                guid,
                kind,
                input_id,
                mode,
            ):
                return i
        return None

    def get_input_item(self, guid, kind, input_id, mode, create_if_missing=False):
        LOG.append(
            "profile.get_input_item("
            + fmt(
                guid,
                WORD.get(kind),
                input_id,
                mode,
                "create" if create_if_missing else "find",
            )
            + ")"
        )
        found = self.find(str(guid), kind, input_id, mode)
        if found is None and create_if_missing:
            found = FakeInput(str(guid), kind, input_id, mode, [])
            found.library = self.library
            self.inputs_list.append(found)
        return found

    def drop_inputs(self, guid, doomed):
        LOG.append("profile.drop_inputs(" + fmt(len(doomed)) + ")")
        for d in doomed:
            self.inputs_list.remove(d)


class FakePaneModel:
    def __init__(self, shadow, index, parent) -> None:
        LOG.append("paneModel:create")

    def deleteLater(self) -> None:
        LOG.append("paneModel:delete")


# --- the page under test -------------------------------------------------------------------

EXTRA = {"liveIndex": -1}


class Page(cl.ControlLayoutModel):
    roles = {
        **cl.ControlLayoutModel.roles,
        **{
            int(QtCore.Qt.ItemDataRole.UserRole)
            + 1
            + len(cl.ROW_DEFAULTS)
            + i: QtCore.QByteArray(n.encode())
            for i, n in enumerate(EXTRA)
        },
    }

    def __init__(self, sc: dict) -> None:
        self.sc = sc
        self.store_ = FakeStore(sc)
        self.profile_ = FakeProfile(sc) if sc.get("profile", True) else None
        self.live: dict = {}
        super().__init__()
        self._rebuild()

    def _make_store(self):
        return self.store_

    def _device_guid(self):
        return GUID

    def _identifier(self, kind, input_id):
        return f"{WORD.get(kind, 'button')}-{input_id}"

    def _emit_store_changed(self):
        LOG.append("emit_store_changed")

    def _profile(self):
        return self.profile_

    def _row(self, **fields):
        return {**cl.ROW_DEFAULTS, **EXTRA, **fields}

    def _extra_rows(self, item):
        writers = self.sc.get("writers", {}).get(item.identifier, [])
        return [
            self._row(
                rowKind="writer",
                key=f"writer:{w['id']}",
                title=w["title"],
                parentKey=cl.parent_key(item.type, item.id),
                writerId=w["id"],
                axisMode=w.get("mode", ""),
                axisScale=w.get("scale", 1.0),
                inverted=w.get("inverted", False),
            )
            for w in writers
        ]

    def _parent_subtitle(self, item, extra):
        return extra[0]["title"] if extra else ""

    def _parent_fields(self, item, extra):
        lead = extra[0] if extra else None
        key = item.identifier
        if key not in self.live:
            self.live[key] = len(self.live)
        return {
            "liveIndex": self.live[key],
            "writerId": lead["writerId"] if lead else "",
            "axisMode": lead["axisMode"] if lead else "",
            "axisScale": lead["axisScale"] if lead else 1.0,
            "inverted": lead["inverted"] if lead else False,
            "canInvert": bool(lead) and item.type == InputType.JoystickButton,
            "extraWriters": max(0, len(extra) - 1),
        }

    def _rows_before_actions(self, item, extra):
        return extra[1:]

    def _rows_after_actions(self, item, extra):
        if item.identifier not in self.sc.get("after", []):
            return []
        return [
            self._row(
                rowKind="feedback",
                key=f"feedback:{item.identifier}",
                title="Feedback " + item.identifier,
            )
        ]

    def _rows_at_end(self):
        return [
            self._row(rowKind="loose", key=f"loose:{n}", title=f"Loose {n}")
            for n in self.sc.get("end", [])
        ]

    def _can_remove(self, item):
        return item.identifier not in self.sc.get("claimed", [])

    def _undo_waits(self):
        return bool(STATE.get("waits"))

    def _play_link(self, entry, forward):
        LOG.append("play_link(" + fmt(entry.get("op"), forward) + ")")


def patch() -> None:
    def sequences_for_item(item):
        return (
            [
                (i, b.data["label"], b.data["dest"])
                for i, b in enumerate(item.action_sequences)
            ]
            if item is not None
            else []
        )

    def item_leaves(item):
        out = []
        for b in item.action_sequences if item is not None else []:
            out.extend(tuple(x) for x in b.data.get("leaves", []))
        return out

    def input_scan(real):
        scan = cl.InputScan()
        if real is None:
            return scan
        s = real.scan
        scan.cant = {int(k): v for k, v in s.get("cant", {}).items()}
        scan.not_found = s.get("not_found", 0)
        scan.devices = list(s.get("devices", []))
        scan.condition = bool(s.get("condition", False))
        return scan

    cl.sequences_for_item = sequences_for_item
    cl.item_leaves = item_leaves
    cl.input_scan = input_scan
    cl.editing_locked = lambda: bool(STATE.get("locked"))
    cl.bindings_fingerprint = lambda seqs: json.dumps(
        [b.data for b in seqs], sort_keys=True
    )
    import gremlin.ui.profile as up

    up.InputItemModel = FakePaneModel


class Handler(logging.Handler):
    def emit(self, record) -> None:
        LOG.append(f"log|{record.levelname.lower()}|{record.getMessage()}")


def connect(m: Page) -> None:
    m.revisionChanged.connect(lambda: LOG.append("revisionChanged"))
    m.groupsChanged.connect(lambda: LOG.append("groupsChanged"))
    m.selectionChanged.connect(lambda: LOG.append("selectionChanged"))
    m.paneModelChanged.connect(lambda: LOG.append("paneModelChanged"))
    m.paneLost.connect(lambda: LOG.append("paneLost"))
    m.dataChanged.connect(
        lambda a, b, *_: LOG.append(f"dataChanged({a.row()},{b.row()})")
    )
    m.rowsRemoved.connect(lambda _p, a, b: LOG.append(f"rowsRemoved({a},{b})"))
    m.rowsInserted.connect(lambda _p, a, b: LOG.append(f"rowsInserted({a},{b})"))


def props(m: Page) -> dict:
    return {
        "canUndo": m.canUndo,
        "canRedo": m.canRedo,
        "lastChange": m.lastChange,
        "undone": m.undone,
        "undoTip": m.undoTip,
        "redoTip": m.redoTip,
        "selectionLabel": m.selectionLabel,
        "parentCount": m.parentCount,
        "parentTitles": list(m.parentTitles),
        "groups": m.groups,
        "mode": m._mode,
        "selected": list(m._selected),
        "paneDirty": m.paneDirty(),
        "keys": [m.keyAt(i) for i in range(-1, len(m._rows) + 1)],
        "rowCount": m.rowCount(),
    }


def data_dump(m: Page) -> list:
    out = []
    names = list(cl.ROW_DEFAULTS) + list(EXTRA)
    for r in range(-1, len(m._rows) + 1):
        for i in range(-1, len(names) + 1):
            role = int(QtCore.Qt.ItemDataRole.UserRole) + 1 + i
            out.append(m.data(m.index(r, 0), role) if 0 <= r < len(m._rows) else None)
    return out


def run_op(m: Page, op: dict):
    name = op["op"]
    args = op.get("args", [])
    if name == "repeat":
        for n in range(op["n"]):
            sub = {
                "op": op["call"],
                "args": [
                    a.replace("{i}", str(n)) if isinstance(a, str) else a
                    for a in op.get("args", [])
                ],
            }
            run_op(m, sub)
        return None
    if name == "set_state":
        STATE.update(op["state"])
        return None
    if name == "draft_append":
        STATE["draft"].item.action_sequences.append(
            FakeBinding(copy.deepcopy(op["seq"]))
        )
        return None
    if name == "draft_clear":
        STATE["draft"].item.action_sequences.clear()
        return None
    if name == "set_input":
        found = m.profile_.find(
            GUID,
            {
                "button": InputType.JoystickButton,
                "axis": InputType.JoystickAxis,
                "hat": InputType.JoystickHat,
            }[op["kind"]],
            op["id"],
            op["mode"],
        )
        found.action_sequences.append(FakeBinding(copy.deepcopy(op["seq"])))
        return None
    if name == "poke_store":
        m.store_.items.append(dict(op["item"]))
        m._on_external()
        return None
    if name == "profile_changed":
        m._on_profile()
        return None
    if name == "mode_renamed":
        m._on_mode_renamed(*args)
        return None
    if name == "mode_deleted":
        m._on_mode_deleted(*args)
        return None
    if name == "cant_send":
        m._on_cant_send()
        return None
    if name == "external":
        m._on_external()
        return None
    if name == "reloaded":
        m._on_reloaded()
        return None
    if name == "drop_steps":
        m.drop_steps()
        return None
    if name == "writing_external":
        # A store change announced while the engine writes does nothing.
        m._writing = True
        m._on_external()
        m._writing = False
        return None
    return getattr(m, name)(*args)


def run_scenario(sc: dict) -> dict:
    STATE.clear()
    LOG.clear()
    m = Page(sc.get("setup", {}))
    connect(m)
    LOG.clear()
    out = {"name": sc["name"], "setup": sc.get("setup", {}), "steps": []}
    last_rows: list = [dict(r) for r in m._rows]
    for op in sc["steps"]:
        LOG.clear()
        rec = {"op": op}
        try:
            rec["ret"] = run_op(m, op)
        except Exception as exc:  # noqa: BLE001
            rec["raised"] = f"{type(exc).__name__}: {exc}"
        rec["events"] = list(LOG)
        LOG.clear()
        rec["props"] = props(m)
        rows = [dict(r) for r in m._rows]
        # A step that leaves the rows as they were says "same" (the file stays small).
        rec["rows"] = "same" if rows == last_rows else rows
        last_rows = rows
        LOG.clear()
        out["steps"].append(rec)
    out["data"] = data_dump(m)
    return out


def b(label, dest, leaves=None):
    return {
        "label": label,
        "dest": dest,
        "leaves": leaves if leaves is not None else [["map-to-vjoy", label, dest]],
    }


def item(kind, i, system, group="", second="", label="", extra=None):
    d = {
        "kind": kind,
        "id": i,
        "group": group,
        "system_name": system,
        "second_name": second,
        "label": label,
        "row_title": system if not second else f"{system} - {second}",
        "choice_label": system,
    }
    d.update(extra or {})
    return d


def setup_main() -> dict:
    return {
        "groups": ["Left", "Right", "Empty"],
        "modes": ["Alt", "Default", "Third"],
        "items": [
            item("button", 1, "Button 1", "Left", "Fire", "tag"),
            item("button", 2, "Button 2", "Left", extra={"hide_system": False}),
            item("axis", 1, "Axis 1", "Right", "Throttle", extra={"hide_system": True}),
            item("hat", 1, "Hat 1", ""),
            item("button", 3, "Button 3", ""),
            item("axis", 2, "Axis 2", "Left"),
            item("button", 4, "Ünïcode Ĳ", "Right", "Ǆ"),
        ],
        "inputs": [
            {
                "kind": "button",
                "id": 1,
                "mode": "Default",
                "sequences": [
                    b("Map to vJoy", "vJoy 1 Button 3"),
                    b(
                        "Map to Keyboard",
                        "A + B",
                        [
                            ["map-to-keyboard", "Map to Keyboard", "A + B"],
                            ["map-to-keyboard", "Map to Keyboard", "C"],
                        ],
                    ),
                ],
                "scan": {
                    "cant": {"1": "No vJoy 1\nvJoy missing"},
                    "not_found": 2,
                    "devices": ["vJoy 1", "OSC"],
                    "condition": True,
                },
            },
            {
                "kind": "button",
                "id": 1,
                "mode": "Alt",
                "sequences": [b("Macro", "Macro")],
            },
            {
                "kind": "button",
                "id": 2,
                "mode": "Default",
                "sequences": [
                    b(
                        "Map to vJoy",
                        "vJoy 1 Button 4",
                        [
                            ["map-to-vjoy", "Map to vJoy", "vJoy 1 Button 4"],
                            ["condition", "Condition", ""],
                        ],
                    ),
                    b("Map to vJoy", "vJoy 2 Button 1"),
                ],
                "scan": {
                    "cant": {"0": "No vJoy 2", "1": "No vJoy 2"},
                    "not_found": 1,
                    "devices": ["vJoy 2"],
                },
            },
            {
                "kind": "axis",
                "id": 1,
                "mode": "Default",
                "sequences": [b("Map to vJoy", "vJoy 1 Axis 1")],
                "scan": {"devices": ["vJoy 1", "Logical Device"]},
            },
            {
                "kind": "axis",
                "id": 1,
                "mode": "Third",
                "sequences": [b("Map to vJoy", "")],
            },
            {"kind": "hat", "id": 1, "mode": "Default", "sequences": []},
            {
                "kind": "axis",
                "id": 2,
                "mode": "Alt",
                "sequences": [b("Change Mode", "Alt")],
            },
        ],
        "writers": {
            "button-1": [
                {"id": "w1", "title": "Writer One"},
                {"id": "w2", "title": "Writer Two", "scale": 0.5},
            ],
            "axis-1": [
                {
                    "id": "w3",
                    "title": "Writer Three",
                    "mode": "Absolute",
                    "scale": 2.0,
                    "inverted": True,
                }
            ],
        },
        "after": ["button-2"],
        "end": [1, 2],
        "claimed": ["button-3"],
    }


def scenarios() -> list[dict]:
    main = setup_main()
    s1 = {
        "name": "rows_and_filters",
        "setup": main,
        "steps": [
            {"op": "keyAt", "args": [1]},
            {"op": "findQuery", "args": ["parent:button:1"]},
            {"op": "findQuery", "args": ["parent:key:1"]},
            {"op": "findQuery", "args": ["child:button:1:0"]},
            {"op": "findQuery", "args": [" parent:button:1"]},
            {"op": "findQuery", "args": ["parent:BUTTON:+1"]},
            {"op": "findQuery", "args": ["parent:button:1_0"]},
            {"op": "findQuery", "args": ["button: 2 "]},
            {"op": "findQuery", "args": ["parent:button:99"]},
            {"op": "findQuery", "args": ["parent:foo:1"]},
            {"op": "findQuery", "args": ["parent:foo:x"]},
            {"op": "findQuery", "args": ["parent:button:x"]},
            {"op": "findQuery", "args": [""]},
            {"op": "hidesSystem", "args": ["parent:bogus:2"]},
            {"op": "deleteParents", "args": [["parent:nope:3"]]},
            {"op": "setFilter", "args": ["button", "all", False, False, False]},
            {"op": "setFilter", "args": ["  ünï ", "all", False, False, False]},
            {"op": "setFilter", "args": ["", "axis", False, False, False]},
            {"op": "setFilter", "args": ["", "hat", False, False, False]},
            {"op": "setFilter", "args": ["", "", True, False, False]},
            {"op": "setFilter", "args": ["", "all", False, True, False]},
            {"op": "setFilter", "args": ["", "all", False, False, True]},
            {"op": "setFilter", "args": ["tag", "button", False, False, False]},
            {
                "op": "setFilter",
                "args": ["nothing matches", "all", False, False, False],
            },
            {"op": "setFilter", "args": ["", "all", False, False, False]},
            {"op": "setCantSendOnly", "args": [True]},
            {"op": "setCantSendOnly", "args": [True]},
            {"op": "setCantSendOnly", "args": [False]},
            {"op": "setMode", "args": ["Alt"]},
            {"op": "setMode", "args": ["Third"]},
            {"op": "setMode", "args": [""]},
            {
                "op": "setSelection",
                "args": [["parent:button:1", "child:button:1:0", "group:Left"]],
            },
            {"op": "setSelection", "args": [["parent:button:1", "parent:axis:1"]]},
            {"op": "setSelection", "args": [["parent:button:77"]]},
            {"op": "setSelection", "args": [["parent:button:2"]]},
            {"op": "setFilter", "args": ["axis", "all", False, False, False]},
            {"op": "hidesSystem", "args": ["parent:axis:1"]},
            {"op": "hidesSystem", "args": ["parent:button:2"]},
            {"op": "hidesSystem", "args": ["parent:button:1"]},
            {"op": "hidesSystem", "args": ["parent:button:77"]},
            {"op": "external"},
            {"op": "writing_external"},
            {"op": "cant_send"},
            {"op": "poke_store", "item": item("button", 9, "Late Button", "Empty")},
            {
                "op": "set_input",
                "kind": "button",
                "id": 2,
                "mode": "Default",
                "seq": b("Late", "x"),
            },
            {"op": "external"},
        ],
    }
    edits = [
        {"op": "addGroup", "args": ["New"]},
        {"op": "addGroup", "args": ["New"]},
        {"op": "addGroup", "args": [""]},
        {"op": "renameGroup", "args": ["New", "Renamed"]},
        {"op": "renameGroup", "args": ["Renamed", "Left"]},
        {"op": "renameGroup", "args": ["Missing", "Other"]},
        {"op": "renameGroup", "args": ["Left", "Left"]},
        {"op": "removeGroup", "args": ["Renamed"]},
        {"op": "removeGroup", "args": ["Nope"]},
        {"op": "setUserName", "args": ["parent:button:2", "My Two"]},
        {"op": "setUserName", "args": ["parent:button:2", ""]},
        {"op": "setRowLabel", "args": ["parent:axis:1", "Thr", True]},
        {"op": "setRowLabel", "args": ["parent:axis:1", "", True]},
        {"op": "setRowLabel", "args": ["parent:button:3", "Three", True]},
        {"op": "setRowLabel", "args": ["parent:button:99", "x", True]},
        {
            "op": "setSelection",
            "args": [["parent:button:1", "parent:axis:1", "parent:button:99"]],
        },
        {"op": "moveSelected", "args": ["Right"]},
        {"op": "moveSelected", "args": [""]},
        {"op": "setSelection", "args": [[]]},
        {"op": "moveSelected", "args": ["Right"]},
        {"op": "moveRow", "args": ["group:Left", "group:Right"]},
        {"op": "moveRow", "args": ["group:Left", "group:"]},
        {"op": "moveRow", "args": ["group:Ungrouped", "group:Right"]},
        {"op": "moveRow", "args": ["group:", "group:Right"]},
        {"op": "moveRow", "args": ["group:Right", "group:Right"]},
        {"op": "moveRow", "args": ["", "group:Right"]},
        {"op": "moveRow", "args": ["child:button:1:0", "parent:button:2"]},
        {"op": "moveRow", "args": ["parent:button:3", "group:Left"]},
        {"op": "moveRow", "args": ["parent:button:3", "parent:button:2"]},
        {"op": "moveRow", "args": ["parent:button:3", "child:button:2:0"]},
        {"op": "moveRow", "args": ["parent:button:99", "parent:button:2"]},
        {"op": "moveParent", "args": ["parent:button:3", "group:Right", "before"]},
        {"op": "moveParent", "args": ["parent:button:3", "parent:axis:1", "before"]},
        {"op": "moveParent", "args": ["parent:button:3", "parent:axis:1", "after"]},
        {"op": "moveParent", "args": ["parent:button:4", "parent:axis:1", "after"]},
        {"op": "moveParent", "args": ["parent:button:4", "parent:button:4", "after"]},
        {"op": "moveParent", "args": ["parent:button:4", "parent:button:99", "after"]},
        {"op": "moveParent", "args": ["parent:hat:1", "parent:button:3", "after"]},
        {"op": "moveParent", "args": ["parent:button:3", "parent:hat:1", "after"]},
        {"op": "moveParent", "args": ["child:x", "parent:hat:1", "after"]},
        {"op": "sortBySystem"},
        {"op": "sortByName"},
        {"op": "sortGroupNames"},
        {"op": "moveGroupUp", "args": ["Left"]},
        {"op": "moveGroupUp", "args": ["Empty"]},
        {"op": "moveGroupUp", "args": ["Nope"]},
        {"op": "moveGroupDown", "args": ["Empty"]},
        {"op": "moveGroupDown", "args": ["Left"]},
        {"op": "moveGroupDown", "args": ["Right"]},
        {"op": "deleteParents", "args": [["parent:button:3"]]},
        {"op": "deleteParents", "args": [["parent:button:99", "child:x"]]},
        {"op": "deleteParents", "args": [["parent:button:1", "parent:button:2"]]},
        {"op": "deleteParents", "args": [["parent:button:99"]]},
        {"op": "deleteParents", "args": [[]]},
        {"op": "deleteAction", "args": ["parent:button:2", 1]},
        {"op": "deleteAction", "args": ["parent:button:2", 7]},
        {"op": "deleteAction", "args": ["parent:button:2", -1]},
        {"op": "deleteAction", "args": ["parent:hat:1", 0]},
        {"op": "deleteAction", "args": ["parent:button:99", 0]},
        {"op": "deleteAction", "args": ["parent:axis:1", 0]},
    ]
    undo_part = [{"op": "undo"} for _ in range(8)] + [{"op": "redo"} for _ in range(5)]
    undo_part += [
        {"op": "profile_changed"},
        {"op": "undo"},
        {"op": "redo"},
        {"op": "mode_renamed", "args": ["Default", "Main"]},
        {"op": "drop_steps"},
        {"op": "undo"},
    ]
    s2 = {"name": "edits_and_undo", "setup": main, "steps": edits + undo_part}
    s2b = {
        "name": "undo_cap_and_waits",
        "setup": main,
        "steps": [
            {"op": "repeat", "n": 53, "call": "addGroup", "args": ["G{i}"]},
            {"op": "set_state", "state": {"waits": True}},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "set_state", "state": {"waits": False}},
            {"op": "repeat", "n": 3, "call": "undo", "args": []},
            {"op": "addGroup", "args": ["After"]},
            {"op": "redo"},
            {"op": "reloaded"},
            {"op": "undo"},
        ],
    }
    locked = {
        "name": "locked",
        "setup": main,
        "steps": [
            {"op": "addGroup", "args": ["Early"]},
            {"op": "set_state", "state": {"locked": True}},
            {"op": "addGroup", "args": ["X"]},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "deleteParents", "args": [["parent:button:1"]]},
            {"op": "beginPane", "args": ["parent:button:1", 0]},
            {"op": "draft_append", "seq": b("Extra", "dest")},
            {"op": "commitPane"},
            {"op": "set_state", "state": {"locked": False}},
            {"op": "undo"},
        ],
    }
    pane = {
        "name": "pane",
        "setup": main,
        "steps": [
            {"op": "beginPane", "args": ["parent:button:1", 0]},
            {"op": "paneDirty"},
            {"op": "commitPane"},
            {"op": "draft_append", "seq": b("Extra", "dest")},
            {"op": "paneDirty"},
            {"op": "commitPane"},
            {"op": "paneDirty"},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "beginPane", "args": ["parent:button:1", 9]},
            {"op": "beginPane", "args": ["parent:button:77", 0]},
            {"op": "beginPane", "args": ["parent:hat:1", 0]},
            {"op": "beginPane", "args": ["parent:button:1", -1]},
            {"op": "paneDirty"},
            {"op": "draft_clear"},
            {"op": "paneDirty"},
            {"op": "commitPane"},
            {"op": "discardPane"},
            {"op": "paneDirty"},
            {"op": "beginNewAction", "args": ["parent:button:3"]},
            {"op": "paneDirty"},
            {"op": "draft_append", "seq": b("Typed", "T")},
            {"op": "paneDirty"},
            {"op": "set_state", "state": {"outdated": True}},
            {"op": "commitPane"},
            {"op": "set_state", "state": {"outdated": False}},
            {"op": "commitPane"},
            {"op": "beginNewAction", "args": ["parent:button:2"]},
            {"op": "draft_append", "seq": b("Again", "A")},
            {"op": "commitPane"},
            {"op": "setMode", "args": ["Alt"]},
            {"op": "beginPane", "args": ["parent:button:1", 0]},
            {"op": "mode_renamed", "args": ["Alt", "Altered"]},
            {"op": "mode_deleted", "args": ["Altered"]},
            {"op": "mode_deleted", "args": ["Other"]},
            {"op": "beginPane", "args": ["parent:axis:2", 0]},
            {"op": "endPane"},
            {"op": "endPane"},
            {"op": "setMode", "args": ["Default"]},
            {"op": "beginPane", "args": ["parent:button:1", 0]},
            {"op": "beginPane", "args": ["parent:button:2", 0]},
            {"op": "draft_append", "seq": b("Whole", "W")},
            {"op": "commitPane"},
            {"op": "mode_deleted", "args": ["Third"]},
            {"op": "undo"},
            {"op": "undo"},
        ],
    }
    pane_whole = {
        "name": "pane_whole_and_new_input",
        "setup": main,
        "steps": [
            {"op": "beginNewAction", "args": ["parent:hat:1"]},
            {"op": "draft_append", "seq": b("Hat action", "H")},
            {"op": "commitPane"},
            {"op": "beginNewAction", "args": ["parent:button:3"]},
            {"op": "draft_append", "seq": b("B3 action", "x")},
            {"op": "setMode", "args": ["Third"]},
            {"op": "commitPane"},
            {"op": "undo"},
            {"op": "undo"},
            {"op": "redo"},
        ],
    }
    undo_restore = {
        "name": "delete_parent_undo_links",
        "setup": {
            **main,
            "inputs": main["inputs"]
            + [
                {
                    "kind": "button",
                    "id": 1,
                    "mode": "Third",
                    "sequences": [{"label": "Damaged", "dest": "", "leaves": []}],
                }
            ],
        },
        "steps": [
            {"op": "deleteParents", "args": [["parent:button:1"]]},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "undo"},
            {"op": "mode_renamed", "args": ["Alt", "Altered"]},
            {"op": "redo"},
            {"op": "profile_changed"},
            {"op": "undo"},
        ],
    }
    noprofile = {
        "name": "no_profile",
        "setup": {**main, "profile": False},
        "steps": [
            {"op": "setMode", "args": ["Alt"]},
            {"op": "deleteAction", "args": ["parent:button:1", 0]},
            {"op": "beginPane", "args": ["parent:button:1", 0]},
            {"op": "beginNewAction", "args": ["parent:button:1"]},
            {"op": "deleteParents", "args": [["parent:button:1"]]},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "profile_changed"},
            {"op": "commitPane"},
        ],
    }
    empty = {
        "name": "empty",
        "setup": {"groups": [], "items": [], "modes": ["Default"]},
        "steps": [
            {"op": "setFilter", "args": ["x", "all", False, False, False]},
            {"op": "addGroup", "args": ["First"]},
            {"op": "undo"},
            {"op": "sortBySystem"},
            {"op": "keyAt", "args": [0]},
        ],
    }
    only_groups = {
        "name": "only_empty_groups",
        "setup": {"groups": ["A", "B"], "items": [], "modes": ["Default"]},
        "steps": [
            {"op": "setFilter", "args": ["", "all", True, False, False]},
            {"op": "setFilter", "args": ["", "all", False, False, False]},
            {"op": "moveGroupDown", "args": ["A"]},
        ],
    }
    return [
        s1,
        s2,
        s2b,
        locked,
        pane,
        pane_whole,
        undo_restore,
        noprofile,
        empty,
        only_groups,
    ]


def main() -> None:
    patch()
    signal.showNotification.connect(lambda t, x: LOG.append(f"notify|{t}|{x}"))
    signal.actionsChanged.connect(lambda: LOG.append("actionsChanged"))
    handler = Handler()
    log = logging.getLogger("system")
    log.setLevel(logging.DEBUG)
    log.addHandler(handler)
    log.propagate = False
    out = {"scenarios": [run_scenario(sc) for sc in scenarios()]}
    target = Path(__file__).with_name("golden.json")
    target.write_text(
        json.dumps(out, separators=(",", ":"), ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    print("wrote", target, sum(len(s["steps"]) for s in out["scenarios"]), "steps")


if __name__ == "__main__":
    main()
