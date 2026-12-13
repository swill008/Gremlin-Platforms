"""Makes core/src/binding_edit/testdata/: what gremlin/binding_edit.py does
on a scenario profile (every edit kind, each refusal, an undo after each), for the
Rust `binding_edit` tests (RUST-BINDING-EDIT, 2026-12-11).

Run with the project's Python and a temporary USERPROFILE (it sets one itself):
  python test/golden_files/make_binding_edit_expected.py <repo root> \
    native/crates/core/src/binding_edit/testdata

Writes in.xml (the scenario profile) and expected.json.gz (gzip): the Search rows,
what each
action points at, the input labels, and the cases (steps with the result of each: the
profile's XML text, the unsaved flag, the notices sent, the text or the refusal).
"""

import gzip
import json
import os
import pathlib
import sys
import tempfile
import uuid

ROOT = pathlib.Path(sys.argv[1]).resolve()
OUT = pathlib.Path(sys.argv[2]).resolve()
OUT.mkdir(parents=True, exist_ok=True)
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="bedit-gen-")
os.environ["HOME"] = os.environ["USERPROFILE"]
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)

import importlib.util  # noqa: E402

spec = importlib.util.spec_from_file_location("fh", ROOT / "test" / "fake_hardware.py")
fh = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fh)
fh.install(vjoy_ids=(1,))
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

# isort: split
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import golden_boot  # noqa: E402, F401  # the start-up the removed joystick_gremlin.py did

# isort: split
from gremlin import (  # noqa: E402
    binding_edit,
    binding_summary,
    plugin_manager,
    references,
    shared_state,
)
from gremlin.modules import output  # noqa: E402
from gremlin.profile import Profile  # noqa: E402
from gremlin.signal import signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402

plugin_manager.PluginManager()
for fn in ("cant_send_text", "xbox_cant_send_text", "osc_cant_send_text"):
    setattr(output, fn, lambda *a, **k: None)

STICK = "7e1d2c3b-0000-11eb-8003-444553540000"
KEYS = "6f1d2b61-d5a0-11cf-bfc7-444553540000"
UNKNOWN = "11111111-2222-3333-4444-555555555555"


def _prop(kind: str, name: str, val: object) -> str:
    return f'<property type="{kind}"><name>{name}</name><value>{val}</value></property>'


def _act(aid: str, tag: str, body: str, mode: str = "both", label: str = "") -> str:
    return (
        f'<action id="{aid}" type="{tag}">{body}'
        f"{_prop('string', 'action-label', label)}"
        f"{_prop('activation-mode', 'activation-mode', mode)}</action>"
    )


def _fid(n: int) -> str:
    return f"bbbbbbbb-0000-4000-8000-{n:012d}"


def _ids(tag: str, ids: list) -> str:
    if not ids:
        return f"<{tag}/>"
    inner = "".join(f"<action-id>{_fid(i)}</action-id>" for i in ids)
    return f"<{tag}>{inner}</{tag}>"


def _root(n: int, kids: list) -> str:
    return _act(_fid(n), "root", _ids("actions", kids), "disallowed", "Root")


def _vjoy(n: int, dev: int, kind: str, num: int, extra: str = "") -> str:
    body = (
        _prop("int", "vjoy-device-id", dev)
        + _prop("int", "vjoy-input-id", num)
        + _prop("input_type", "vjoy-input-type", kind)
        + extra
    )
    return _act(_fid(n), "map-to-vjoy", body)


BTN = _prop("bool", "button-inverted", "False")
AXIS = _prop("axis_mode", "axis-mode", "relative") + _prop(
    "float", "axis-scaling", "2.5"
)


def _chain(n: int, seqs: list) -> str:
    body = "".join(_ids(f"chain-{i}", seq) for i, seq in enumerate(seqs))
    return _act(_fid(n), "chain", body + _prop("float", "timeout", "2.0"))


def _run(n: int, exe: str) -> str:
    return _act(
        _fid(n),
        "run-command",
        _prop("string", "executable", exe) + _prop("string", "arguments", ""),
    )


def _input(
    kind: str, num: int, mode: str, root: int, *more: tuple, device: str = ""
) -> str:
    bindings = "".join(
        f"<action-configuration><root-action>{_fid(r)}</root-action>"
        f"<behavior>{kind}</behavior></action-configuration>"
        for r in (root, *[m[0] for m in more])
    )
    return (
        f"<input><device-id>{device or STICK}</device-id>"
        f"<input-type>{kind}</input-type>"
        f"<mode>{mode}</mode><input-id>{num}</input-id>{bindings}</input>"
    )


LIBRARY = [
    _root(1, [2, 3]),  # Button 1: two vJoy outputs
    _vjoy(2, 1, "button", 5, BTN),
    _vjoy(3, 1, "button", 6, BTN),
    _root(4, [5]),  # Button 2: the only action
    _vjoy(5, 3, "button", 1, BTN),
    _root(6, [7]),  # Button 3: a chain with a vJoy and a command inside
    _chain(7, [[8], [9, 12]]),
    _vjoy(8, 1, "button", 7, BTN),
    _run(9, "a.exe"),
    _root(10, [11, 11 + 100]),  # Button 4: shared action first, a lone one second
    _vjoy(11, 1, "button", 20, BTN),
    _vjoy(111, 1, "button", 21, BTN),
    _vjoy(12, 2, "button", 8, BTN),
    _root(13, [11, 14]),  # Button 5: the same shared action, and a command
    _run(14, "b.exe"),
    _root(15, [16]),  # Axis 2: relative vJoy axis
    _vjoy(16, 1, "axis", 3, AXIS),
    _root(17, [18]),  # Hat 1
    _vjoy(18, 1, "hat", 1),
    _root(19, [20, 21]),  # Button 6, second binding of the same input below
    _vjoy(20, 1, "button", 30, BTN),
    _run(21, "c.exe"),
    _root(22, [23]),  # Button 6's second binding
    _vjoy(23, 1, "button", 31, BTN),
    _root(24, [25, 26]),  # Button 7: two identical-looking vJoys apart by target
    _vjoy(25, 1, "button", 40, BTN),
    _vjoy(26, 1, "button", 41, BTN),
    _root(27, []),  # Button 8: nothing inside
    _root(28, [29]),  # Combat Button 1
    _vjoy(29, 1, "button", 50, BTN),
    _root(30, [31]),  # Button 9: an inverted button, for trips through other types
    _vjoy(31, 1, "button", 60, _prop("bool", "button-inverted", "True")),
    _root(32, [33]),  # the A key
    _vjoy(33, 1, "button", 61, BTN),
    _root(34, [35]),  # the Right Ctrl key (extended)
    _vjoy(35, 1, "button", 62, BTN),
]
INPUTS = [
    _input("button", 1, "Default", 1),
    _input("button", 2, "Default", 4),
    _input("button", 3, "Default", 6),
    _input("button", 4, "Default", 10),
    _input("button", 5, "Default", 13),
    _input("axis", 2, "Default", 15),
    _input("hat", 1, "Default", 17),
    _input("button", 6, "Default", 19, (22,)),
    _input("button", 7, "Default", 24),
    _input("button", 8, "Default", 27),
    _input("button", 1, "Combat", 28),
    _input("button", 9, "Default", 30),
    _input("key", 30, "Default", 32, device=KEYS),
    _input("key", 0x11D, "Default", 34, device=KEYS),
]
IN_XML = (
    '<?xml version="1.0" ?><profile version="16"><inputs>'
    + "".join(INPUTS)
    + "</inputs><settings><startup-mode>Last Active</startup-mode>"
    "<macro-default-delay>0.05</macro-default-delay>"
    "<macro-delay-source>options</macro-delay-source></settings><library>"
    + "".join(LIBRARY)
    + "</library><modes><mode>Default</mode><mode>Combat</mode></modes><scripts/>"
    f"<devices><device><device-id>{STICK}</device-id>"
    "<device-name>HID Remapper 2DGG</device-name></device></devices></profile>"
)
IN_PATH = OUT / "in.xml"
IN_PATH.write_text(IN_XML, encoding="utf-8", newline="")

_n = [0]


def fake_uuid4() -> uuid.UUID:
    _n[0] += 1
    return uuid.UUID(f"00000000-0000-4000-8000-{_n[0]:012d}")


uuid.uuid4 = fake_uuid4


def load() -> Profile:
    p = Profile()
    shared_state.current_profile = p
    p.from_xml(IN_PATH)
    p.mark_clean()
    return p


# Python's names for the types as the Rust side spells them.
TYPE_NAME = {
    InputType.JoystickAxis: "axis",
    InputType.JoystickButton: "button",
    InputType.JoystickHat: "hat",
    InputType.Keyboard: "key",
}


def target_text(target: tuple) -> list:
    out = []
    for i, part in enumerate(target):
        if target[0] == "vjoy" and i == 2:
            part = TYPE_NAME[InputType(part)]
        out.append(str(part))
    return out


def action_targets(action: object) -> list:
    return [target_text(t) for t in binding_edit._targets(action)]


def id_json(value: object) -> object:
    """An input id as the JSON holds it: a number, a key as scan/extended, or text."""
    if isinstance(value, tuple):
        return {"scan": value[0], "extended": bool(value[1])}
    return value


def table_key(value: object) -> str:
    """The key the Rust side's label table uses (InputId::table_key)."""
    if isinstance(value, dict):
        return f"k:{value['scan']}:{int(value['extended'])}"
    if isinstance(value, str):
        try:
            return str(int(value.strip()))
        except ValueError:
            return f"s:{value}"
    return str(value)


# --- the rows -----------------------------------------------------------------
base = load()
ROWS: list = []
TARGETS: dict = {}
LABELS: dict = {}
for device, items in base.inputs.items():
    for item in items:
        for index, binding in enumerate(item.action_sequences):
            for action, _parent, _sel, here in binding_edit._walk(
                binding.root_action, None, "", (), set()
            ):
                TARGETS[str(action.id)] = action_targets(action)
                ROWS.append(
                    {
                        "device_guid": str(device),
                        "mode": item.mode,
                        "input_type": TYPE_NAME[item.input_type],
                        "input_id": id_json(item.input_id),
                        "binding_index": index,
                        "path": list(here),
                        "action_tag": action.tag,
                        "target_keys": TARGETS[str(action.id)],
                    }
                )


NAME_TYPE = {v: k for k, v in TYPE_NAME.items()}


def py_row(row: dict | None) -> dict | None:
    """The row as Python's code takes it: an InputType and real targets."""
    if row is None:
        return None
    out = dict(row)
    out["input_type"] = NAME_TYPE[row["input_type"]]
    ident = row["input_id"]
    if isinstance(ident, dict):
        out["input_id"] = (ident["scan"], ident["extended"])
    keys = []
    for target in row.get("target_keys", []):
        if target and target[0] == "vjoy":
            keys.append(
                ("vjoy", int(target[1]), NAME_TYPE[target[2]].value, int(target[3]))
            )
        else:
            keys.append(tuple(target))
    out["target_keys"] = tuple(keys)
    return out


# --- the engine ---------------------------------------------------------------
class Engine:
    def __init__(self) -> None:
        self.profile = load()
        self.records: list = []
        self.locked = False
        self.notices = 0
        binding_summary.editing_locked = lambda: self.locked
        signal.actionsChanged.connect(self.note)

    def note(self) -> None:
        self.notices += 1

    def close(self) -> None:
        signal.actionsChanged.disconnect(self.note)

    def result(self, **fields: object) -> dict:
        fields["xml"] = self.profile._xml_text()
        fields["unsaved"] = bool(self.profile.has_unsaved_changes())
        fields["notices"] = self.notices
        return fields

    def run(self, step: dict) -> dict:
        op = step["op"]
        row = py_row(step.get("row"))
        try:
            if op == "lock":
                self.locked = step["on"]
                self.records.append(None)
                return self.result()
            if op == "describe":
                self.records.append(None)
                return self.result(text=binding_edit.describe(row, self.profile))
            if op == "device_name":
                self.records.append(None)
                return self.result(
                    text=binding_edit.device_name(step["guid"], self.profile)
                )
            if op == "remove":
                rec = binding_edit.remove_binding(row, self.profile)
            elif op == "change":
                rec = binding_edit.change_vjoy_target(
                    row, step["vjoy"], step["kind"], step["control"], self.profile
                )
            elif op == "undo":
                rec = self.records[step["of"]]
                binding_edit.undo(rec)
                self.records.append(rec)
                return self.result(ok=True)
            else:
                raise SystemExit(f"unknown op {op}")
        except binding_edit.EditError as error:
            self.records.append(None)
            return self.result(ok=False, error=str(error))
        self.records.append(rec)
        return self.result(ok=True, kind=rec.kind, text=rec.text)


def run_case(name: str, steps: list) -> dict:
    engine = Engine()
    try:
        done = []
        for step in steps:
            done.append({**step, "result": engine.run(step)})
    finally:
        engine.close()
    return {"name": name, "steps": done}


def R(path_end: str, tag: str, **where: object) -> dict:
    """The first row matching (a tag and the last path part, plus any field)."""
    for row in ROWS:
        if row["action_tag"] != tag or row["path"][-1] != path_end:
            continue
        if all(row.get(k) == v for k, v in where.items()):
            return dict(row)
    raise SystemExit(f"no row {path_end} {tag} {where}")


def rows_of(**where: object) -> list:
    return [dict(r) for r in ROWS if all(r.get(k) == v for k, v in where.items())]


CASES: list = []

# 1. Every row removed, then undone (a fresh profile each).
for i, row in enumerate(ROWS):
    CASES.append(
        run_case(
            f"remove_undo_{i}",
            [{"op": "remove", "row": row}, {"op": "undo", "of": 0}],
        )
    )

# 2. Every Map to vJoy row changed to each kind, then undone.
for i, row in enumerate(ROWS):
    if row["action_tag"] != "map-to-vjoy":
        continue
    for vjoy, kind, control in ((2, "axis", 3), (1, "Button", 9), (4, "HAT", 1)):
        CASES.append(
            run_case(
                f"change_{i}_{kind.lower()}",
                [
                    {
                        "op": "change",
                        "row": row,
                        "vjoy": vjoy,
                        "kind": kind,
                        "control": control,
                    },
                    {"op": "undo", "of": 0},
                ],
            )
        )

# 3. Edits on top of edits, undone in reverse.
b1_first = rows_of(input_id=1, mode="Default", input_type="button")
a = [r for r in b1_first if r["action_tag"] == "map-to-vjoy"]
CASES.append(
    run_case(
        "remove_two_then_undo_reverse",
        [
            {"op": "remove", "row": a[0]},
            {"op": "remove", "row": a[1]},
            {"op": "undo", "of": 1},
            {"op": "undo", "of": 0},
        ],
    )
)
CASES.append(
    run_case(
        "remove_two_then_undo_forward",
        [
            {"op": "remove", "row": a[0]},
            {"op": "remove", "row": a[1]},
            {"op": "undo", "of": 0},
            {"op": "undo", "of": 1},
        ],
    )
)
CASES.append(
    run_case(
        "remove_two_undo_only_the_first",
        [
            {"op": "remove", "row": a[0]},
            {"op": "remove", "row": a[1]},
            {"op": "undo", "of": 0},
            {"op": "remove", "row": {**a[0], "path": []}},
        ],
    )
)
inner_two = [r for r in ROWS if r["target_keys"] == [["vjoy", "1", "button", "7"]]]
CASES.append(
    run_case(
        "remove_inside_chain_then_binding_then_undo_forward",
        [
            {"op": "remove", "row": inner_two[0]},
            {"op": "remove", "row": R("Root", "root", input_id=3, input_type="button")},
            {"op": "undo", "of": 0},
            {"op": "undo", "of": 1},
        ],
    )
)
axis_row = R("Map to vJoy", "map-to-vjoy", input_type="axis")
CASES.append(
    run_case(
        "change_axis_twice_then_undo",
        [
            {
                "op": "change",
                "row": axis_row,
                "vjoy": 1,
                "kind": "button",
                "control": 2,
            },
            {
                "op": "change",
                "row": {**axis_row, "target_keys": []},
                "vjoy": 1,
                "kind": "hat",
                "control": 1,
            },
            {"op": "undo", "of": 1},
            {"op": "undo", "of": 0},
        ],
    )
)
CASES.append(
    run_case(
        "change_axis_to_axis_keeps_settings",
        [
            {"op": "change", "row": axis_row, "vjoy": 1, "kind": "axis", "control": 6},
            {"op": "undo", "of": 0},
        ],
    )
)

# 4. The shared action: removing one use keeps the action; removing both frees it.
shared = [r for r in ROWS if r["target_keys"] == [["vjoy", "1", "button", "20"]]]
CASES.append(
    run_case(
        "shared_action_removed_from_both_inputs",
        [
            {"op": "remove", "row": shared[0]},
            {"op": "remove", "row": shared[1]},
            {"op": "undo", "of": 1},
            {"op": "undo", "of": 0},
        ],
    )
)
# the same position twice: a row that is gone says so
CASES.append(
    run_case(
        "remove_twice_says_gone",
        [{"op": "remove", "row": a[0]}, {"op": "remove", "row": a[0]}],
    )
)

# 5. Two actions apart only by what they point at.
seven = [
    r
    for r in ROWS
    if r["target_keys"]
    in ([["vjoy", "1", "button", "40"]], [["vjoy", "1", "button", "41"]])
]
CASES.append(
    run_case(
        "two_alike_found_by_target",
        [{"op": "remove", "row": seven[1]}, {"op": "undo", "of": 0}],
    )
)
CASES.append(
    run_case(
        "two_alike_without_target_takes_the_first",
        [
            {"op": "remove", "row": {**seven[1], "target_keys": []}},
            {"op": "undo", "of": 0},
        ],
    )
)
CASES.append(
    run_case(
        "two_alike_wrong_target_takes_the_first",
        [
            {
                "op": "remove",
                "row": {**seven[1], "target_keys": [["vjoy", "9", "button", "9"]]},
            },
            {"op": "undo", "of": 0},
        ],
    )
)
CASES.append(
    run_case(
        "a_row_with_no_path_matches_by_tag",
        [{"op": "remove", "row": {**seven[1], "path": []}}, {"op": "undo", "of": 0}],
    )
)

# 6. An inherited row edits the mode it is defined in.
combat_row = {**R("Map to vJoy", "map-to-vjoy", mode="Combat"), "mode": "Combat"}
inherit = {
    **R("Map to vJoy", "map-to-vjoy", mode="Default", input_id=1),
    "mode": "Combat",
    "inherited_from": "Default",
}
inherit = {**inherit, "target_keys": [["vjoy", "1", "button", "5"]]}
CASES.append(
    run_case(
        "inherited_row_edits_its_defining_mode",
        [{"op": "remove", "row": inherit}, {"op": "undo", "of": 0}],
    )
)
CASES.append(
    run_case(
        "combat_row_edited_in_combat",
        [{"op": "remove", "row": combat_row}, {"op": "undo", "of": 0}],
    )
)

# 7. The second binding of an input, and a binding index that isn't there.
second = [r for r in ROWS if r["binding_index"] == 1][0]
CASES.append(
    run_case(
        "second_binding_removed_whole",
        [{"op": "remove", "row": second}, {"op": "undo", "of": 0}],
    )
)
CASES.append(
    run_case(
        "binding_index_out_of_range",
        [{"op": "remove", "row": {**second, "binding_index": 5}}],
    )
)

# 8. Refusals.
cmd = R("Run Command", "run-command")
vj = R("Map to vJoy", "map-to-vjoy", input_type="button")
CASES.append(
    run_case(
        "library_rows_refused",
        [
            {"op": "remove", "row": {**vj, "source": "library"}},
            {
                "op": "change",
                "row": {**vj, "source": "library"},
                "vjoy": 1,
                "kind": "axis",
                "control": 1,
            },
            {"op": "remove", "row": {**vj, "source": "open"}},
        ],
    )
)
CASES.append(
    run_case(
        "running_profile_refuses_then_allows",
        [
            {"op": "lock", "on": True},
            {"op": "remove", "row": vj},
            {
                "op": "change",
                "row": vj,
                "vjoy": 1,
                "kind": "axis",
                "control": 1,
            },
            {"op": "lock", "on": False},
            {"op": "remove", "row": vj},
            {"op": "lock", "on": True},
            {"op": "undo", "of": 4},
            {"op": "lock", "on": False},
            {"op": "undo", "of": 4},
            {"op": "undo", "of": 4},
        ],
    )
)
CASES.append(
    run_case(
        "bad_kinds_refused",
        [
            {"op": "change", "row": vj, "vjoy": 1, "kind": kind, "control": 1}
            for kind in ("key", "", "mouse", "it's", "ax\\is")
        ],
    )
)
CASES.append(
    run_case(
        "change_needs_a_map_to_vjoy",
        [
            {"op": "change", "row": cmd, "vjoy": 1, "kind": "axis", "control": 1},
            {
                "op": "change",
                "row": R("Root", "root", input_id=1, mode="Default"),
                "vjoy": 1,
                "kind": "axis",
                "control": 1,
            },
        ],
    )
)
CASES.append(
    run_case(
        "rows_no_longer_in_the_profile",
        [
            {"op": "remove", "row": {**vj, "device_guid": UNKNOWN}},
            {"op": "remove", "row": {**vj, "mode": "Nowhere"}},
            {"op": "remove", "row": {**vj, "input_id": 99}},
            {"op": "remove", "row": {**vj, "input_type": "hat"}},
            {"op": "remove", "row": {**vj, "path": ["Nope"]}},
            {"op": "remove", "row": {**vj, "action_tag": "macro"}},
            {
                "op": "remove",
                "row": {
                    **vj,
                    "device_guid": "{" + STICK.upper() + "}",
                    "action_name": "thing",
                    "custom_name": "Fire",
                },
            },
        ],
    )
)
CASES.append(
    run_case(
        "undo_twice_refused",
        [
            {"op": "remove", "row": vj},
            {"op": "undo", "of": 0},
            {"op": "undo", "of": 0},
        ],
    )
)
# the root row removes the whole binding
root_row = R("Root", "root", input_id=1, mode="Default")
CASES.append(
    run_case(
        "root_row_removes_the_binding",
        [{"op": "remove", "row": root_row}, {"op": "undo", "of": 0}],
    )
)
# the only child of a chain: the chain stays a binding action
inner = [r for r in ROWS if r["target_keys"] == [["vjoy", "1", "button", "7"]]][0]
CASES.append(
    run_case(
        "inner_action_of_a_chain",
        [{"op": "remove", "row": inner}, {"op": "undo", "of": 0}],
    )
)

# 8b. Trips through other types keep each type's settings (Python's object does).
inv = [r for r in ROWS if r["target_keys"] == [["vjoy", "1", "button", "60"]]][0]


def trip(name: str, row: dict, legs: list, undo_all: bool = True) -> None:
    steps = [
        {"op": "change", "row": row, "vjoy": v, "kind": k, "control": c}
        for v, k, c in legs
    ]
    if undo_all:
        steps += [{"op": "undo", "of": i} for i in reversed(range(len(legs)))]
    CASES.append(run_case(name, steps))


trip("trip_inverted_button_axis_button", inv, [(1, "axis", 2), (1, "button", 60)])
trip(
    "trip_inverted_button_axis_hat_button",
    inv,
    [(1, "axis", 2), (1, "hat", 1), (2, "button", 5)],
)
trip(
    "trip_relative_axis_button_axis_hat_axis",
    axis_row,
    [(1, "button", 4), (1, "axis", 3), (1, "hat", 2), (1, "axis", 1)],
)
trip(
    "trip_hat_button_hat",
    R("Map to vJoy", "map-to-vjoy", input_type="hat"),
    [(1, "button", 3), (1, "hat", 1)],
)
# undo the middle leg only, then go on
CASES.append(
    run_case(
        "trip_undo_the_last_then_go_on",
        [
            {"op": "change", "row": inv, "vjoy": 1, "kind": "axis", "control": 2},
            {
                "op": "change",
                "row": {**inv, "target_keys": []},
                "vjoy": 1,
                "kind": "hat",
                "control": 1,
            },
            {"op": "undo", "of": 1},
            {
                "op": "change",
                "row": {**inv, "target_keys": []},
                "vjoy": 1,
                "kind": "button",
                "control": 61,
            },
        ],
    )
)

# 8c. Keyboard rows (a key's id is (scan code, extended)) and ids of other kinds.
key_a = [r for r in ROWS if r["input_type"] == "key" and r["input_id"]["scan"] == 30][0]
key_rc = [r for r in ROWS if r["input_type"] == "key" and r["input_id"]["extended"]][0]
key_a_v = [
    r for r in ROWS if r["input_type"] == "key" and r["action_tag"] == "map-to-vjoy"
]
for label, krow, vrow in (
    ("a", key_a, key_a_v[0]),
    ("right_ctrl", key_rc, key_a_v[1]),
):
    CASES.append(
        run_case(
            f"key_{label}_remove_undo",
            [{"op": "remove", "row": krow}, {"op": "undo", "of": 0}],
        )
    )
    CASES.append(
        run_case(
            f"key_{label}_change_undo",
            [
                {"op": "change", "row": vrow, "vjoy": 1, "kind": "axis", "control": 2},
                {"op": "undo", "of": 0},
            ],
        )
    )
CASES.append(
    run_case(
        "ids_that_do_not_match",
        [
            {"op": "remove", "row": {**key_a, "input_id": 30}},
            {
                "op": "remove",
                "row": {**key_a, "input_id": {"scan": 30, "extended": True}},
            },
            {
                "op": "remove",
                "row": {**key_a, "input_id": {"scan": 31, "extended": False}},
            },
            {"op": "remove", "row": {**key_a, "input_id": "x1"}},
            {"op": "remove", "row": {**vj, "input_id": {"scan": 1, "extended": False}}},
            {"op": "remove", "row": {**vj, "input_id": "x1"}},
            {"op": "remove", "row": {**key_a, "input_type": "button"}},
            {"op": "remove", "row": {**vj, "input_id": "1"}},
            {"op": "lock", "on": False},
        ],
    )
)

# 9. describe and device names.
base_row = {**vj, "action_name": "", "input_label": "", "custom_name": ""}
DESCRIBE = [
    base_row,
    {**base_row, "action_name": "Thing"},
    {**base_row, "path": [], "action_name": ""},
    {**base_row, "path": [], "action_tag": "", "action_name": ""},
    {**base_row, "input_label": "Fire", "custom_name": "Trigger"},
    {**base_row, "input_label": "Fire", "custom_name": "Fire"},
    {**base_row, "custom_name": "Trigger"},
    {**base_row, "mode": "", "inherited_from": ""},
    {**base_row, "mode": "Combat", "inherited_from": "Default"},
    {**base_row, "input_type": "axis", "input_id": 2},
    {**base_row, "input_type": "hat", "input_id": 1},
    {**key_a, "action_name": "", "input_label": "", "custom_name": ""},
    {**key_rc, "action_name": "", "input_label": "", "custom_name": ""},
    {**key_a, "input_id": 30, "action_name": "", "custom_name": ""},
    {**base_row, "input_id": {"scan": 30, "extended": False}},
    {**base_row, "input_id": "x1"},
    {**base_row, "input_id": "5"},
    {**base_row, "input_type": "axis", "input_id": "2"},
    {**base_row, "input_type": "axis", "input_id": "x1"},
    {**base_row, "device_guid": UNKNOWN},
    {**base_row, "device_guid": "not a guid"},
    {**base_row, "device_guid": "{" + STICK.upper() + "}"},
    {**base_row, "device_guid": STICK.replace("-", "")},
]
DESCRIBE_CASE = run_case("describe", [{"op": "describe", "row": r} for r in DESCRIBE])
CASES.append(DESCRIBE_CASE)
CASES.append(
    run_case(
        "device_names",
        [
            {"op": "device_name", "guid": g}
            for g in (
                STICK,
                STICK.upper(),
                "{" + STICK + "}",
                UNKNOWN,
                "garbage",
                "",
                "12345678-1234-1234-1234-12345678901",
            )
        ],
    )
)

for case in CASES:
    for step in case["steps"]:
        row = step.get("row")
        if row:
            label = references.input_label(
                NAME_TYPE[row["input_type"]], py_row(row)["input_id"]
            )
            LABELS[f"{row['input_type']}:{table_key(row['input_id'])}"] = label

from gremlin.modules.device_class import INTERNAL_INPUTS  # noqa: E402

INTERNAL = {str(uid): value[0] for uid, value in INTERNAL_INPUTS.items()}

doc = {
    "rows": ROWS,
    "targets": TARGETS,
    "labels": LABELS,
    "internal": INTERNAL,
    "cases": CASES,
}
# gzip keeps the committed file small (each step holds the whole profile XML); mtime 0
# makes the bytes the same on every run.
(OUT / "expected.json.gz").write_bytes(
    gzip.compress(
        json.dumps(doc, indent=1, ensure_ascii=False).encode("utf-8"), 9, mtime=0
    )
)
print(f"{len(ROWS)} rows, {len(CASES)} cases")
# The program's helper threads would keep the process alive.
sys.stdout.flush()
os._exit(0)
