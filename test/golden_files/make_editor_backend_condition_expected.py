# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds native/crates/ui/src/action_editor_backend/testdata/condition.json:
the Condition editor's own backend calls (`register_tag("condition", ...)` in
`action_plugins/condition/model.py`: `cond_list`, `cond_one`, `cond_cmp`,
`cond_env`, `cond_apply`, `cond_apply_cmp`, `cond_set_operator`, `cond_append`,
`cond_note`, `cond_remove`, `cond_created`, `cond_dispose`,
`program`, `qml_path`) answered by today's Python over the Condition action of
test/golden_files/profile/actions_all.xml (family 2 of ACT-HOSTS part 2;
editor_backend_common.py says what is recorded). The Rust backend
(`action_editor_backend::condition::tests`) replays the same calls and must
answer and send the same.

Besides the common fields every step records `edits` (how far the program's edit
count moved) and `xml` (each condition of the action as its `to_xml` writes it,
or "invalid" when it has none), which the Rust test compares with the XML it
wrote and the edits it noted.

The keys of conditions and comparators are `id()` of the live objects in
Python; the file holds them as 1, 2, 3 ... in the order they first appear in an
answer (the Rust owner hands out its keys the same way). A float that is not
finite is the text "inf", "-inf" or "nan" (JSON cannot hold it).

`cond_register` and `cond_kind` take a Python object, and `cond_identifier` and
`cond_identifier_read` make and read Qt objects: none of the four is here.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_editor_backend_condition_expected.py

Run it with a temporary USERPROFILE (set by editor_backend_common); it never
loads real vJoy and installs no hook.
"""

from __future__ import annotations

# isort: off
import editor_backend_common as c  # noqa: I001 - first: the hooks go off before any program module

# isort: on
import gremlin.windows_event_hook  # noqa: E402

# editor_backend_common already switched the hooks off; said again for the guard.
gremlin.windows_event_hook.enabled = False
import sys  # noqa: E402
from typing import Any  # noqa: E402

from gremlin.edits import edit_count  # noqa: E402

OUT = c.ROOT / "native" / "crates" / "ui" / "src" / "action_editor_backend" / "testdata"
OSC = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70"
STICK_A = "11111111-1111-4111-8111-111111111111"
STICK_B = "22222222-2222-4222-8222-222222222222"

BASE_GETS = [
    "inputType",
    "name",
    "qmlPath",
    "icon",
    "userFeedback",
    "isValid",
    "id",
    "sequenceIndex",
    "rootActionId",
    "lastInContainer",
    "actionBehavior",
]


def plain(value: Any) -> Any:  # noqa: ANN401
    """An answer as JSON: tuples as lists, a float that is not finite as text."""
    if isinstance(value, float):
        if value != value:
            return "nan"
        if value in (float("inf"), float("-inf")):
            return "inf" if value > 0 else "-inf"
        return value
    if isinstance(value, (list, tuple)):
        return [plain(v) for v in value]
    if isinstance(value, dict):
        return {str(k): plain(v) for k, v in value.items()}
    return value


c.plain = plain


class K(int):
    """A key as the file names it (1, 2, 3 ...)."""


class Keys:
    """Python's `id()` keys by the numbers the file holds."""

    def __init__(self) -> None:
        self.real_of: dict[int, int] = {}
        self.canon_of: dict[int, int] = {}

    def canon(self, real: int) -> int:
        if real not in self.canon_of:
            n = len(self.canon_of) + 1
            self.canon_of[real] = n
            self.real_of[n] = real
        return self.canon_of[real]

    def real(self, value: Any) -> Any:  # noqa: ANN401
        if isinstance(value, K):
            return self.real_of[int(value)]
        if isinstance(value, str) and value in ("inf", "-inf", "nan"):
            return float(value)
        if isinstance(value, dict):
            return {k: self.real(v) for k, v in value.items()}
        if isinstance(value, list):
            return [self.real(v) for v in value]
        return value

    def named(self, value: Any) -> Any:  # noqa: ANN401
        """The arguments as the file shows them."""
        if isinstance(value, K):
            return int(value)
        if isinstance(value, dict):
            return {k: self.named(v) for k, v in value.items()}
        if isinstance(value, list):
            return [self.named(v) for v in value]
        return value

    def cond(self, found: dict[str, Any]) -> None:
        found["key"] = self.canon(found["key"])
        if found["comparator_key"]:
            found["comparator_key"] = self.canon(found["comparator_key"])

    def answer(self, name: str, answer: Any) -> Any:  # noqa: ANN401
        if name == "cond_list":
            for found in answer["conds"]:
                self.cond(found)
        elif name == "cond_one" and answer is not None:
            self.cond(answer["cond"])
        elif name in ("cond_append", "cond_remove"):
            return self.canon(answer)
        return answer


def dump(node: Any) -> dict[str, Any]:  # noqa: ANN401
    """An XML element as plain data (empty parts left out)."""
    out: dict[str, Any] = {"t": node.tag}
    if node.attrib:
        out["a"] = dict(node.attrib)
    text = (node.text or "").strip()
    if text:
        out["x"] = text
    if len(node):
        out["c"] = [dump(child) for child in node]
    return out


def xml_of(rec: Any) -> list[Any]:  # noqa: ANN401
    found: list[Any] = []
    for cond in rec.data.conditions:
        try:
            found.append(dump(cond.to_xml()))
        except Exception:  # noqa: BLE001 - a condition that cannot be written
            found.append("invalid")
    return found


class Run:
    def __init__(self, key: str, rec: Any) -> None:  # noqa: ANN401
        self.who = f"{key}#{rec.index.index}"
        self.rec = rec
        self.steps: list[dict[str, Any]] = []
        self.keys = Keys()

    def go(self, name: str, *args: Any) -> Any:  # noqa: ANN401
        before = edit_count()
        answer = c.call(
            self.steps, self.who, self.rec, name, *self.keys.real(list(args))
        )
        step = self.steps[-1]
        step["args"] = c.plain(self.keys.named(list(args)))
        if "answer" in step:
            step["answer"] = self.keys.answer(name, step["answer"])
        step["edits"] = edit_count() - before
        step["xml"] = xml_of(self.rec)
        return step.get("answer", answer)


def cmp_range(lower: float, upper: float) -> dict[str, Any]:
    return {"type": "range", "lower": lower, "upper": upper}


def cmp_pressed(is_pressed: bool, test: str = "pressed") -> dict[str, Any]:
    return {"type": "pressed", "is_pressed": is_pressed, "test": test}


def cmp_dir(*names: str) -> dict[str, Any]:
    return {"type": "direction", "directions": list(names)}


def state_vjoy(vjoy_id: int, kind: str, number: int) -> dict[str, Any]:
    return {"k": "vjoy", "id": vjoy_id, "t": kind, "input": number}


def probes(r: Run) -> None:
    """What the editor and the reads ask of the PC; the Rust test answers the
    same questions from these."""
    for guid in (STICK_A, STICK_B, OSC):
        r.go("cond_env", "joystick_present", guid)
        r.go("cond_env", "has_mapping", guid)
    r.go("cond_env", "osc_resolve", "uid-1", "button", 3)
    r.go("cond_env", "osc_resolve", None, "button", 4)
    for scan, ext in ((30, False), (29, True), (31, False), (28, True)):
        r.go("cond_env", "key_name", scan, ext)
    for uid in ("", None, "ld-missing"):
        for kind, number in (("button", 1), ("axis", 2)):
            r.go("cond_env", "logical_resolve", uid, kind, number)
    r.go("cond_env", "logical_controls")
    r.go("cond_env", "logical_guid")
    r.go("cond_env", "logical_label", "button", 1)
    r.go("cond_env", "vjoy_module_name", 1)
    r.go("cond_env", "first_claimed_output")
    r.go("cond_env", "input_name", STICK_A, "axis", 1)
    r.go("cond_env", "ui_string", "axis", 1)
    r.go("cond_env", "shown_name", STICK_A)
    r.go("cond_env", "osc_identifier", "uid-1")
    r.go("cond_env", "osc_label", "uid-1")
    r.go("cond_env", "osc_rows")
    r.go("cond_env", "no_such_question")


def reads(r: Run) -> list[dict[str, Any]]:
    r.go("base_state")
    for name in BASE_GETS:
        r.go("base_get", name)
    r.go("shared_with")
    r.go("compatible_inputs")
    r.go("qml_path")
    for sel in ("true", "false"):
        r.go("get_actions", sel)
    listed = r.go("cond_list")
    for found in listed["conds"]:
        r.go("cond_one", K(found["key"]))
        if found["comparator_key"]:
            r.go("cond_cmp", K(found["comparator_key"]))
    r.go("cond_one", 999999)
    r.go("cond_cmp", 999999)
    return listed["conds"]


def reread(r: Run, key: int) -> dict[str, Any]:
    """The condition as its editor reads it (this also registers its comparator
    for its editor, as Python's editors do before they use it)."""
    one = r.go("cond_one", K(key))
    if one["cond"]["comparator_key"]:
        r.go("cond_cmp", K(one["cond"]["comparator_key"]))
    return one["cond"]


def edits(r: Run, conds: list[dict[str, Any]]) -> None:  # noqa: PLR0915
    current, joy_axis, joy_hat, keyboard, vjoy = (found["key"] for found in conds)
    # The operator.
    r.go("cond_set_operator", 2, 1)
    r.go("cond_set_operator", 1, 1)
    r.go("cond_set_operator", 3, 1)
    # A range limit moved: the limit that is not finite goes to a number.
    axis = reread(r, joy_axis)
    axis_cmp = axis["comparator_key"]
    r.go(
        "cond_apply",
        K(joy_axis),
        {"comparator": cmp_range(-0.25, 0.5), "states": axis["states"]},
        1,
    )
    reread(r, joy_axis)
    r.go("cond_apply_cmp", K(axis_cmp), cmp_range(-0.75, "inf"), 2)
    reread(r, joy_axis)
    r.go("cond_apply_cmp", K(axis_cmp), cmp_range("-inf", "inf"), 1)
    reread(r, joy_axis)
    # The axis condition tests a button now: a new comparator; the old one stays
    # with its editor.
    r.go(
        "cond_apply",
        K(joy_axis),
        {
            "comparator": cmp_pressed(True, "switched"),
            "states": [
                {
                    "k": "joy",
                    "guid": STICK_B,
                    "t": "button",
                    "input": 2,
                    "osc_uid": None,
                    "joystick": False,
                    "lookup": False,
                }
            ],
        },
        2,
    )
    after = reread(r, joy_axis)
    assert after["comparator_key"] != axis_cmp
    r.go("cond_cmp", K(axis_cmp))
    r.go("cond_apply_cmp", K(axis_cmp), cmp_range(0.9, 0.1), 1)
    r.go("cond_cmp", K(axis_cmp))
    r.go("cond_apply_cmp", K(after["comparator_key"]), cmp_pressed(False), 1)
    reread(r, joy_axis)
    # The comparator goes and comes back as another one.
    r.go(
        "cond_apply",
        K(joy_axis),
        {"comparator": None, "states": after["states"]},
        0,
    )
    reread(r, joy_axis)
    r.go(
        "cond_apply",
        K(joy_axis),
        {"comparator": cmp_range(2.0, -2.0), "states": after["states"]},
        1,
    )
    reread(r, joy_axis)
    # Current input, a hat, keys, vJoy.
    cur = reread(r, current)
    r.go(
        "cond_apply",
        K(current),
        {"comparator": cmp_pressed(True, "switched"), "states": cur["states"]},
        2,
    )
    reread(r, current)
    r.go(
        "cond_apply",
        K(current),
        {"comparator": cmp_range(0.0, 1.0), "states": cur["states"]},
        1,
    )
    reread(r, current)
    hat = reread(r, joy_hat)
    r.go(
        "cond_apply",
        K(joy_hat),
        {"comparator": cmp_dir("North", "East", "SouthEast"), "states": hat["states"]},
        1,
    )
    hat = reread(r, joy_hat)
    r.go("cond_apply_cmp", K(hat["comparator_key"]), cmp_dir("West", "NorthWest"), 2)
    reread(r, joy_hat)
    r.go("cond_apply_cmp", K(hat["comparator_key"]), cmp_dir(), 1)
    reread(r, joy_hat)
    r.go("cond_apply_cmp", K(hat["comparator_key"]), cmp_range(0.0, 1.0), 1)
    key = reread(r, keyboard)
    r.go(
        "cond_apply",
        K(keyboard),
        {
            "comparator": key["comparator"],
            "states": key["states"]
            + [{"k": "key", "scan": 31, "ext": False, "name": "x"}],
        },
        1,
    )
    key = reread(r, keyboard)
    r.go(
        "cond_apply",
        K(keyboard),
        {"comparator": key["comparator"], "states": key["states"][1:]},
        1,
    )
    reread(r, keyboard)
    vj = reread(r, vjoy)
    r.go(
        "cond_apply",
        K(vjoy),
        {
            "comparator": cmp_range(-1.0, 1.0),
            "states": [state_vjoy(2, "axis", 3)],
        },
        2,
    )
    reread(r, vjoy)
    r.go(
        "cond_apply",
        K(vjoy),
        {
            "comparator": cmp_pressed(True),
            "states": [state_vjoy(1, "button", 4)],
        },
        2,
    )
    reread(r, vjoy)
    r.go(
        "cond_apply",
        K(vjoy),
        {"comparator": vj["comparator"], "states": vj["states"]},
        0,
    )
    # New conditions of every kind.
    stick = {
        "k": "joy",
        "guid": STICK_A,
        "t": "button",
        "input": 5,
        "osc_uid": None,
        "joystick": False,
        "lookup": False,
    }
    osc = {
        "k": "joy",
        "guid": OSC,
        "t": "button",
        "input": 3,
        "osc_uid": "uid-1",
        "joystick": True,
        "lookup": False,
    }
    made = []
    for kind, comparator, states in (
        ("joystick", cmp_pressed(True), [stick]),
        ("joystick", cmp_pressed(False), [osc]),
        ("joystick", None, []),
        (
            "keyboard",
            cmp_pressed(True),
            [{"k": "key", "scan": 28, "ext": True, "name": "y"}],
        ),
        ("current_input", cmp_range(-1.0, 1.0), [{"k": "current"}]),
        ("vjoy", cmp_pressed(True), [state_vjoy(1, "button", 1)]),
        ("vjoy", None, []),
        (
            "logical_device",
            cmp_pressed(True),
            [
                {
                    "k": "logical",
                    "t": "button",
                    "input": 1,
                    "uid": None,
                    "present": False,
                }
            ],
        ),
        ("logical_device", None, []),
    ):
        new = r.go("cond_append", kind, {"comparator": comparator, "states": states}, 1)
        made.append(new)
        reread(r, new)
    r.go("cond_append", "bogus", {"comparator": None, "states": []}, 1)
    # A logical control picked on the last condition.
    r.go(
        "cond_apply",
        K(made[-1]),
        {
            "comparator": cmp_pressed(True),
            "states": [
                {
                    "k": "logical",
                    "t": "axis",
                    "input": 2,
                    "uid": "ld-missing",
                    "present": False,
                }
            ],
        },
        2,
    )
    reread(r, made[-1])
    r.go(
        "cond_apply",
        K(made[-2]),
        {
            "comparator": cmp_pressed(True),
            "states": [
                {
                    "k": "logical",
                    "t": "button",
                    "input": 1,
                    "uid": None,
                    "present": False,
                }
            ],
        },
        1,
    )
    reread(r, made[-2])
    # A condition leaves; its editor keeps working on it.
    gone = made[0]
    gone_cmp = reread(r, gone)["comparator_key"]
    listed = r.go("cond_list")
    index = [f["key"] for f in listed["conds"]].index(gone)
    assert r.go("cond_remove", index, 1) == gone
    r.go("cond_one", K(gone))
    r.go("cond_cmp", K(gone_cmp))
    r.go(
        "cond_apply",
        K(gone),
        {"comparator": cmp_pressed(False), "states": [stick]},
        1,
    )
    r.go("cond_one", K(gone))
    r.go("cond_apply_cmp", K(gone_cmp), cmp_pressed(True, "switched"), 1)
    r.go("cond_cmp", K(gone_cmp))
    r.go("cond_list")
    r.go("cond_remove", -1, 1)
    r.go("cond_remove", 99, 1)
    r.go("cond_apply", 424242, {"comparator": None, "states": []}, 1)
    r.go("cond_apply_cmp", 424242, cmp_range(0.0, 1.0), 1)
    r.go("cond_note", 2)
    r.go("cond_note", 0)
    # The editors' watchers.
    r.go("cond_created", K(joy_hat), 7001, True)
    r.go("cond_created", K(keyboard), 7002, False)
    r.go("cond_created", 424242, 7003, False)
    r.go("cond_dispose", K(joy_hat))
    r.go("cond_dispose", 424242)
    # The program's notices.
    # (reloadCurrentInputItem and the other notices Profile counts as edits are the
    # profile's own rule, not this editor's: left out of the edit counts here.)
    r.go("program", "profileChanged")
    r.go("program", "showNotification:Title:Some text: with a colon")
    r.go("program", "noSuchSignal")
    r.go("cond_list")


def main() -> None:
    profile = c.load("actions_all.xml")
    c.profile = profile  # type: ignore[attr-defined]
    c.take()
    result: dict[str, Any] = {"world": c.world(), "bindings": []}
    result["world"]["feedback"] = {}
    done = False
    for binding in c.bindings(profile):
        model = c.binding_model(binding)
        for sidx in sorted(model._index_lookup):
            rec = c.record(model, sidx)
            if rec.tag != "condition" or done:
                continue
            r = Run(str(binding.root_action.id), rec)
            probes(r)
            conds = reads(r)
            assert len(conds) == 5, conds
            edits(r, conds)
            result["bindings"].append({"root": r.who.split("#")[0], "steps": r.steps})
            done = True
    print(f"{len(result['bindings'][0]['steps'])} steps")
    c.write(OUT / "condition.json", result)


if __name__ == "__main__":
    sys.path.insert(0, str(c.ROOT / "test" / "golden_files"))
    try:
        main()
    finally:
        sys.stdout.flush()
        sys.stderr.flush()
        c.os._exit(1)
