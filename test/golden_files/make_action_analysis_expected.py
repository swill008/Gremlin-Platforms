# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds native/crates/core/src/action_analysis/testdata/expected.json: the
warnings `gremlin.action_analysis.action_sequence_feedback` gives every binding
of actions_all.xml, of the action tree's fake profile and of a crafted profile
that reaches every warning branch (each one on an axis, then as a button and a
hat). The Rust owner (`gremlin_core::action_analysis`) answers the same over the
Rust profile model (`action_analysis::tests`).

Python gives the warnings out of a `set`, so their order changes from run to run;
they are recorded sorted by message (a binding's feedback is one set).

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_action_analysis_expected.py

Run it with a temporary USERPROFILE (set here); it never loads real vJoy.
"""

from __future__ import annotations

import ast
import importlib.util
import json
import os
import sys
import tempfile
import threading
import traceback
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="action_analysis_")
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
from gremlin import action_analysis, plugin_manager, shared_state  # noqa: E402
from gremlin.profile import Profile  # noqa: E402
from gremlin.types import InputType  # noqa: E402

plugin_manager.PluginManager()

OUT = ROOT / "native" / "crates" / "core" / "src" / "action_analysis" / "testdata"
G = ROOT / "test" / "golden_files" / "profile"

DEV = "11111111-1111-4111-8111-111111111111"


def aid(n: int) -> str:
    return f"b0000000-0000-4000-8000-{n:012d}"


def rid(n: int) -> str:
    return f"a0000000-0000-4000-8000-{n:012d}"


# The leaf actions every case uses: ids by name.
LEAVES = {
    "mouse": (1, "map-to-mouse"),
    "vjoy": (2, "map-to-vjoy"),
    "curve": (3, "response-curve"),
    "dadz": (4, "dual-axis-deadzone"),
    "desc": (5, "description"),
    "future": (6, "future-thing"),
}

# name -> a root's `<actions>` and the containers of the actions it uses. Containers:
# ("cond", true, false), ("tempo", long, short), ("chain", [seq0, seq1...]),
# ("hat", {direction: [...]}), ("dadzc", first, second), ("unknown", [...]).
Item = Any
CASES: dict[str, list[Item]] = {
    "empty": [],
    "mouse then curve": ["mouse", "curve"],
    "vjoy then dadz": ["vjoy", "dadz"],
    "curve then mouse": ["curve", "mouse"],
    "curve and dadz": ["curve", "dadz"],
    "dadz and curve": ["dadz", "curve"],
    "all four": ["mouse", "vjoy", "curve", "dadz"],
    "mouse twice then curve": ["mouse", "mouse", "curve"],
    "vjoy curve vjoy": ["vjoy", "curve", "vjoy"],
    "mouse alone": ["mouse"],
    "nothing special": ["desc", "desc"],
    "mouse in true, curve after": [("cond", ["mouse"], []), "curve"],
    "mouse in false, dadz after": [("cond", [], ["mouse"]), "dadz"],
    "condition then curve only": [("cond", [], []), "curve"],
    "tempo apart": [("tempo", ["vjoy"], ["curve"])],
    "tempo then dadz": [("tempo", ["vjoy"], ["desc"]), "dadz"],
    "chain apart": [("chain", [["mouse"], ["dadz"]])],
    "chain then curve": [("chain", [["mouse"], ["desc"]]), "curve"],
    "hat buttons": [("hat", {"North": ["vjoy"], "East": ["curve"]})],
    "hat buttons then curve": [
        ("hat", {"North": ["vjoy"], "South": ["desc"]}),
        "curve",
    ],
    "dadz holds curve": [("dadzc", ["curve"], ["desc"]), "mouse"],
    "mouse then dadz holds curve": ["mouse", ("dadzc", ["curve"], [])],
    "unknown holds mouse and curve": [("unknown", ["mouse", "curve"])],
    "same condition twice": [("cond", ["mouse"], []), ("cond", ["mouse"], []), "dadz"],
    "nested": [("cond", [("cond", ["vjoy"], []), "desc"], ["curve"]), "dadz"],
}


def prop(name: str, kind: str, value: str) -> str:
    return (
        f'<property type="{kind}"><name>{name}</name><value>{value}</value></property>'
    )


# What a type's loader insists on, besides its containers.
REQUIRED = {
    "description": prop("description", "string", "text"),
    "condition": prop("logical-operator", "string", "any"),
    "tempo": prop("threshold", "float", "0.5")
    + prop("activate-on", "string", "release"),
    "chain": prop("timeout", "float", "0.0"),
    "hat-buttons": prop("button-count", "int", "4"),
    "map-to-vjoy": prop("vjoy-device-id", "int", "1")
    + prop("vjoy-input-id", "int", "3")
    + prop("vjoy-input-type", "input_type", "axis")
    + prop("axis-mode", "axis_mode", "absolute")
    + prop("axis-scaling", "float", "1.0"),
    "response-curve": (
        "<deadzone>"
        + prop("low", "float", "-0.95")
        + prop("center-low", "float", "-0.05")
        + prop("center-high", "float", "0.05")
        + prop("high", "float", "0.95")
        + "</deadzone><control-points>"
        + prop("point", "point2d", "-1.0,-1.0")
        + prop("point", "point2d", "1.0,1.0")
        + "</control-points>"
        + prop("curve-type", "string", "CubicSpline")
        + prop("symmetric", "bool", "True")
    ),
    "dual-axis-deadzone": (
        prop("label", "string", "Twist")
        + prop("inner-deadzone", "float", "0.05")
        + prop("outer-deadzone", "float", "0.0")
        + prop("axis1-guid", "uuid", DEV)
        + prop("axis1-axis", "int", "2")
        + prop("axis2-guid", "uuid", DEV)
        + prop("axis2-axis", "int", "3")
    ),
    "map-to-mouse": prop("mode", "string", "Button") + prop("button", "string", "Left"),
}


def action_xml(aid_: str, tag: str, containers: str = "") -> str:
    if tag == "dual-axis-deadzone" and not containers:
        containers = "<output1-actions/><output2-actions/>"
    return (
        f'<action id="{aid_}" type="{tag}">{containers}'
        + REQUIRED.get(tag, "")
        + prop("action-label", "string", tag)
        + prop("activation-mode", "activation-mode", "both")
        + "</action>"
    )


def ids(items: list[str]) -> str:
    return "".join(f"<action-id>{i}</action-id>" for i in items)


def crafted() -> str:
    library: list[str] = []
    extra = [900]

    def leaf_ids() -> dict[str, str]:
        return {name: aid(n) for name, (n, _) in LEAVES.items()}

    leaf = leaf_ids()

    def make(item: Item) -> str:
        """The id of the action an item names (made on the way)."""
        if isinstance(item, str):
            return leaf[item]
        extra[0] += 1
        new = aid(extra[0])
        kind = item[0]
        if kind == "cond":
            body = (
                f"<true-actions>{ids([make(i) for i in item[1]])}</true-actions>"
                f"<false-actions>{ids([make(i) for i in item[2]])}</false-actions>"
            )
            library.append(action_xml(new, "condition", body))
        elif kind == "tempo":
            body = (
                f"<short-actions>{ids([make(i) for i in item[2]])}</short-actions>"
                f"<long-actions>{ids([make(i) for i in item[1]])}</long-actions>"
            )
            library.append(action_xml(new, "tempo", body))
        elif kind == "chain":
            body = "".join(
                f"<chain-{n}>{ids([make(i) for i in seq])}</chain-{n}>"
                for n, seq in enumerate(item[1])
            )
            library.append(action_xml(new, "chain", body))
        elif kind == "hat":
            body = "".join(
                f"<{d}>{ids([make(i) for i in seq])}</{d}>"
                for d, seq in item[1].items()
            )
            library.append(action_xml(new, "hat-buttons", body))
        elif kind == "dadzc":
            body = (
                f"<output1-actions>{ids([make(i) for i in item[1]])}</output1-actions>"
                f"<output2-actions>{ids([make(i) for i in item[2]])}</output2-actions>"
            )
            library.append(action_xml(new, "dual-axis-deadzone", body))
        else:  # unknown
            body = f"<inner>{ids([make(i) for i in item[1]])}</inner>"
            library.append(action_xml(new, "future-thing", body))
        return new

    inputs = []
    for n, (name, items) in enumerate(CASES.items(), start=1):
        children = [make(i) for i in items]
        library.append(
            action_xml(rid(n), "root", f"<actions>{ids(children)}</actions>")
        )
        inputs.append(
            f"<input><device-id>{DEV}</device-id><input-type>axis</input-type>"
            f"<mode>Default</mode><input-id>{n}</input-id>"
            f"<action-configuration><root-action>{rid(n)}</root-action>"
            f"<behavior>axis</behavior></action-configuration>"
            f"<action-name>{name}</action-name></input>"
        )
    for name, (n, tag) in LEAVES.items():
        library.append(action_xml(leaf[name], tag))
    return (
        '<?xml version="1.0" ?><profile version="16"><inputs>'
        + "".join(inputs)
        + "</inputs><settings><startup-mode>Default</startup-mode>"
        "<macro-default-delay>0.05</macro-default-delay>"
        "<macro-delay-source>options</macro-delay-source></settings>"
        "<modes><mode>Default</mode></modes><library>"
        + "".join(library)
        + "</library></profile>"
    )


def fake_xml() -> str:
    """The action tree generator's FAKE profile (a Chain numbered with a gap, an
    8-way Hat Buttons, a Tempo, an unknown type, an action used twice)."""
    source = (
        ROOT / "test" / "golden_files" / "make_action_tree_expected.py"
    ).read_text(encoding="utf-8")
    for node in ast.parse(source).body:
        if isinstance(node, ast.Assign) and any(
            isinstance(t, ast.Name) and t.id == "FAKE" for t in node.targets
        ):
            return ast.literal_eval(node.value)
    raise AssertionError("FAKE not found")


def load(path: Path) -> Profile:
    p = Profile()
    shared_state.current_profile = p
    p.from_xml(path)
    return p


def run(name: str, path: Path) -> dict[str, Any]:
    profile = load(path)
    cases = []
    for items in profile.inputs.values():
        for item in items:
            for binding in item.action_sequences:
                results: dict[str, Any] = {}
                for behavior in (
                    InputType.JoystickAxis,
                    InputType.JoystickButton,
                    InputType.JoystickHat,
                ):
                    binding.behavior = behavior
                    action_analysis._feedback_cache.clear()
                    got = action_analysis.action_sequence_feedback(binding)
                    results[behavior.name] = sorted(
                        ([e.feedback_type.value, e.message] for e in got),
                        key=lambda r: r[1],
                    )
                cases.append({"root": str(binding.root_action.id), "results": results})
    print(f"{name}: {len(cases)} bindings")
    return {"name": name, "cases": cases}


def main() -> None:
    result: dict[str, Any] = {"profiles": []}
    with tempfile.TemporaryDirectory() as tmp:
        for name, xml in (("crafted", crafted()), ("fake", fake_xml())):
            path = Path(tmp) / f"{name}.xml"
            path.write_text(xml, encoding="utf-8")
            entry = run(name, path)
            entry["xml"] = xml
            result["profiles"].append(entry)
    result["profiles"].append(run("actions_all", G / "actions_all.xml"))
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "expected.json").write_text(
        json.dumps(result, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    # No hook thread ran (NO HOOKS IN GENERATORS).
    names = [t.name for t in threading.enumerate()]
    assert not any("hook" in n.lower() for n in names), names
    print("written", OUT / "expected.json")
    sys.stdout.flush()
    # Qt's objects hang the interpreter's shutdown here; nothing is left to write.
    os._exit(0)


if __name__ == "__main__":
    try:
        main()
    except BaseException:
        traceback.print_exc()
    finally:
        sys.stdout.flush()
        sys.stderr.flush()
        os._exit(1)
