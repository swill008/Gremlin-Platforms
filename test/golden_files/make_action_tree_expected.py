# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: E501 - the fake profile is XML written as the program writes it

"""Builds native/crates/core/src/action_tree/testdata/expected.json: the action
tree of every binding as today's Python `InputItemBindingModel`
(`gremlin/ui/profile.py`) builds it (`_create_action_models`), what
`get_child_actions`, `is_last_action_in_container` and `can_move_action`
answer, and the tree and containers after each of a seeded run of
`move_action`, `remove_action` and `insert_action` + `sync_data` edits. The
Rust owner (`gremlin_core::action_tree`) replays the same steps over the Rust
profile model and must answer the same (`action_tree::tests`).

The editors themselves are left out (a fake model class records the data and
index), so only the tree's rules are compared.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_action_tree_expected.py

Run it with a temporary USERPROFILE (set here); it never loads real vJoy.
"""

from __future__ import annotations

import importlib.util
import json
import os
import random
import sys
import tempfile
import uuid
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="action_tree_")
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

from gremlin import plugin_manager, shared_state  # noqa: E402
from gremlin.error import GremlinError  # noqa: E402
from gremlin.profile import Profile  # noqa: E402
from gremlin.ui import action_models  # noqa: E402
from gremlin.ui import profile as ui  # noqa: E402

plugin_manager.PluginManager()

OUT = ROOT / "native" / "crates" / "core" / "src" / "action_tree" / "testdata"
G = ROOT / "test" / "golden_files" / "profile"

# A fake profile for what actions_all.xml lacks: a Chain whose sequences are
# numbered with a gap (selector "1" is <chain-3>), an 8-way Hat Buttons, a
# Tempo (long before short), an action type the program doesn't know, and an
# action used twice in one tree.
FAKE = """<?xml version="1.0" ?>
<profile version="16">
    <inputs>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <action-configuration>
                <root-action>a0000000-0000-4000-8000-000000000001</root-action>
                <behavior>button</behavior>
            </action-configuration>
        </input>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>hat</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <action-configuration>
                <root-action>a0000000-0000-4000-8000-000000000002</root-action>
                <behavior>hat</behavior>
            </action-configuration>
        </input>
    </inputs>
    <settings>
        <startup-mode>Default</startup-mode>
        <macro-default-delay>0.05</macro-default-delay>
        <macro-delay-source>options</macro-delay-source>
    </settings>
    <modes>
        <mode>Default</mode>
    </modes>
    <library>
        <action id="b0000000-0000-4000-8000-000000000001" type="description">
            <property type="string"><name>description</name><value>one</value></property>
            <property type="string"><name>action-label</name><value>One</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="b0000000-0000-4000-8000-000000000002" type="description">
            <property type="string"><name>description</name><value>two</value></property>
            <property type="string"><name>action-label</name><value>Two</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="b0000000-0000-4000-8000-000000000003" type="description">
            <property type="string"><name>description</name><value>three</value></property>
            <property type="string"><name>action-label</name><value>Three</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="b0000000-0000-4000-8000-000000000009" type="description">
            <property type="string"><name>description</name><value>spare</value></property>
            <property type="string"><name>action-label</name><value>Spare</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="c0000000-0000-4000-8000-000000000001" type="chain">
            <chain-0>
                <action-id>b0000000-0000-4000-8000-000000000001</action-id>
            </chain-0>
            <chain-3>
                <action-id>b0000000-0000-4000-8000-000000000002</action-id>
                <action-id>b0000000-0000-4000-8000-000000000001</action-id>
            </chain-3>
            <property type="float"><name>timeout</name><value>0.0</value></property>
            <property type="string"><name>action-label</name><value>Chain</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="c0000000-0000-4000-8000-000000000002" type="tempo">
            <short-actions>
                <action-id>b0000000-0000-4000-8000-000000000003</action-id>
            </short-actions>
            <long-actions>
                <action-id>b0000000-0000-4000-8000-000000000002</action-id>
            </long-actions>
            <property type="float"><name>threshold</name><value>0.5</value></property>
            <property type="string"><name>activate-on</name><value>release</value></property>
            <property type="string"><name>action-label</name><value>Tempo</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="c0000000-0000-4000-8000-000000000003" type="future-thing">
            <property type="string"><name>knob</name><value>7</value></property>
            <inner>
                <action-id>b0000000-0000-4000-8000-000000000003</action-id>
            </inner>
            <more>
                <action-id>b0000000-0000-4000-8000-000000000001</action-id>
            </more>
            <property type="string"><name>action-label</name><value>Future</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="c0000000-0000-4000-8000-000000000004" type="hat-buttons">
            <property type="int"><name>button-count</name><value>8</value></property>
            <North>
                <action-id>b0000000-0000-4000-8000-000000000001</action-id>
            </North>
            <South-West>
                <action-id>b0000000-0000-4000-8000-000000000002</action-id>
            </South-West>
            <Center>
                <action-id>b0000000-0000-4000-8000-000000000003</action-id>
            </Center>
            <property type="string"><name>action-label</name><value>Hat</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>disallowed</value></property>
        </action>
        <action id="a0000000-0000-4000-8000-000000000001" type="root">
            <actions>
                <action-id>c0000000-0000-4000-8000-000000000001</action-id>
                <action-id>c0000000-0000-4000-8000-000000000002</action-id>
                <action-id>c0000000-0000-4000-8000-000000000003</action-id>
                <action-id>b0000000-0000-4000-8000-000000000003</action-id>
            </actions>
            <property type="string"><name>action-label</name><value>Root</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>disallowed</value></property>
        </action>
        <action id="a0000000-0000-4000-8000-000000000002" type="root">
            <actions>
                <action-id>c0000000-0000-4000-8000-000000000004</action-id>
            </actions>
            <property type="string"><name>action-label</name><value>Root</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>disallowed</value></property>
        </action>
    </library>
</profile>
"""


class _FakeModel:
    """Stands in for an editor model: the data and the index."""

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

    def dispose(self) -> None:
        pass


action_models.model_for = lambda action: _FakeModel  # type: ignore[assignment]


def load(path: Path) -> Profile:
    p = Profile()
    shared_state.current_profile = p
    p.from_xml(path)
    return p


def tree(model: ui.InputItemBindingModel) -> list[list[Any]]:
    out = []
    for sidx in sorted(model._index_lookup):
        index = model._index_lookup[sidx]
        m = model._action_models[index]
        out.append(
            [
                index.index,
                index.parent_index,
                index.container_name,
                model.get_action_container_index(index),
                str(m.action_data.id),
                _last(model, index),
            ]
        )
    return out


def _last(model: ui.InputItemBindingModel, index: Any) -> Any:  # noqa: ANN401
    """is_last_action_in_container, or the error it raises (the root's)."""
    try:
        return bool(model.is_last_action_in_container(index))
    except Exception as e:  # noqa: BLE001 - recorded as Python raised it
        return f"{type(e).__name__}: {e}"


def _inside(outer: Any, inner: Any) -> bool:  # noqa: ANN401
    """inner is outer or somewhere inside it."""
    todo, seen = [outer], set()
    while todo:
        a = todo.pop()
        if a is inner:
            return True
        if id(a) in seen:
            continue
        seen.add(id(a))
        todo.extend(a.get_actions()[0])
    return False


def would_loop(model: ui.InputItemBindingModel, s: int, t: int, c: Any) -> bool:  # noqa: ANN401
    """move_action(s, t, c) would put the source inside itself through a
    shared action (Python's tree build then never ends)."""
    t_index = model._index_lookup[t]
    if t_index.parent_index is None or c is not None:
        new_parent = model.get_action_model_by_sidx(t).action_data
    else:
        new_parent = model.get_action_model_by_sidx(t_index.parent_index).action_data
    source = model.get_action_model_by_sidx(s).action_data
    return _inside(source, new_parent)


def children(model: ui.InputItemBindingModel) -> dict[str, list[int]]:
    """get_child_actions for every node and every selector it has."""
    out: dict[str, list[int]] = {}
    for sidx in sorted(model._index_lookup):
        data = model.get_action_model_by_sidx(sidx).action_data
        for sel in [*data._valid_selectors(), "bogus"]:
            found = model.get_child_actions(sidx, sel)
            out[f"{sidx}|{sel}"] = [m.sequence_index.index for m in found]
    return out


def containers(model: ui.InputItemBindingModel) -> dict[str, list[list[Any]]]:
    """Each tree action's containers (get_actions by selector), by id."""
    out: dict[str, list[list[Any]]] = {}
    for sidx in sorted(model._index_lookup):
        data = model.get_action_model_by_sidx(sidx).action_data
        out[str(data.id)] = [
            [sel, [str(a.id) for a in data.get_actions(sel)[0]]]
            for sel in data._valid_selectors()
        ]
    return out


def selectors(model: ui.InputItemBindingModel, sidx: int) -> list[str]:
    return list(model.get_action_model_by_sidx(sidx).action_data._valid_selectors())


def can_move_all(model: ui.InputItemBindingModel) -> str:
    """can_move_action for every source, target and container (None, the
    target's selectors, "bogus"), as one 0/1 string in that order."""
    n = len(model._index_lookup)
    bits = []
    for s in range(-1, n + 1):
        for t in range(-1, n + 1):
            sels: list[str | None] = [None]
            if 0 <= t < n:
                sels += selectors(model, t)
            sels.append("bogus")
            for c in sels:
                bits.append("1" if model.can_move_action(s, t, c) else "0")
    return "".join(bits)


def leaf_ids(profile: Profile) -> list[str]:
    """Library actions without containers, to insert (no loop can form)."""
    return sorted(
        str(a.id) for a in profile.library._actions.values() if not a._valid_selectors()
    )


def library_ids(profile: Profile) -> list[str]:
    return sorted(str(i) for i in profile.library._actions)


def state(model: ui.InputItemBindingModel, profile: Profile) -> dict[str, Any]:
    return {
        "tree": tree(model),
        "children": children(model),
        "containers": containers(model),
        "library": library_ids(profile),
    }


def ops(
    profile: Profile, model: ui.InputItemBindingModel, rng: random.Random, count: int
) -> list[dict[str, Any]]:
    steps = []
    for _ in range(count):
        leaves = leaf_ids(profile)
        n = len(model._index_lookup)
        kind = rng.choice(["move", "move", "move", "remove", "insert", "insert"])
        step: dict[str, Any] = {}
        try:
            if kind == "move":
                s = rng.randrange(0, n)
                t = rng.randrange(0, n)
                sels: list[str | None] = [None, *selectors(model, t)]
                c = rng.choice(sels)
                step["op"] = ["move", s, t, c]
                if model.can_move_action(s, t, c) and would_loop(model, s, t, c):
                    step["op"] = ["loop", s, t, c]
                    steps.append(step)
                    continue
                model.move_action(s, t, c)
            elif kind == "remove":
                i = rng.randrange(0, n)
                step["op"] = ["remove", i]
                model.remove_action(i)
            else:
                p = rng.randrange(0, n)
                sels = selectors(model, p)
                if not sels:
                    step["op"] = ["skip"]
                    steps.append(step)
                    continue
                sel = rng.choice(sels)
                leaf = rng.choice(leaves)
                step["op"] = ["insert", p, sel, leaf]
                data = model.get_action_model_by_sidx(p).action_data
                action = profile.library.get_action(uuid.UUID(leaf))
                data.insert_action(action, sel)
                model.sync_data()
        except GremlinError as e:
            step["error"] = f"{type(e).__name__}: {e}"
        step.update(state(model, profile))
        steps.append(step)
    return steps


def bindings(profile: Profile) -> list[Any]:
    found = []
    for items in profile.inputs.values():
        for item in items:
            found.extend(item.action_sequences)
    return found


def run(name: str, path: Path, seed: int) -> dict[str, Any]:
    profile = load(path)
    out: dict[str, Any] = {"bindings": []}
    for i, binding in enumerate(bindings(profile)):
        model = ui.InputItemBindingModel(binding)
        entry: dict[str, Any] = {
            "root": str(binding.root_action.id),
            "start": state(model, profile),
            "can_move": can_move_all(model),
        }
        try:
            model.remove_action(0)
            entry["remove_root"] = "no error"
        except GremlinError as e:
            entry["remove_root"] = f"{type(e).__name__}: {e}"
        try:
            model.get_action_model_by_sidx(99)
        except GremlinError as e:
            entry["missing"] = f"{type(e).__name__}: {e}"
        entry["steps"] = ops(profile, model, random.Random(seed * 100 + i), 14)
        ui._stop_listening(model)
        out["bindings"].append(entry)
    print(f"{name}: {len(out['bindings'])} bindings")
    return out


def main() -> None:
    result: dict[str, Any] = {
        "tags": sorted(plugin_manager.PluginManager().tag_map.keys()),
        "fake": FAKE,
    }
    result["actions_all"] = run("actions_all", G / "actions_all.xml", 1)
    with tempfile.TemporaryDirectory() as tmp:
        fake = Path(tmp) / "fake.xml"
        fake.write_text(FAKE, encoding="utf-8")
        result["fake_run"] = run("fake", fake, 2)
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
    finally:
        sys.stdout.flush()
        sys.stderr.flush()
        os._exit(1)
