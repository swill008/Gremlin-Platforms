# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds native/crates/actions/src/action_feedback/testdata/expected.json: what
every action type's own `user_feedback()` answers (ACTHOSTS-FEEDBACK-OWNER),
as a list of (severity, text), in states that trigger each warning and error
branch and in states that trigger none.

The cases are the actions of `profile/actions_all.xml` (one of each type) and
variants of them made here (a mode that is gone, an empty step list, an
address with a space, ...), appended to its library. Python loads the profile
and asks each action; the Rust owner (`gremlin_actions::action_feedback`)
loads the same text and must answer the same. What lies outside the profile
(a file exists, ViGEm present, speech present) is fixed per case: Python's
answers are patched to the recorded facts, the Rust test gives the same facts.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_action_feedback_expected.py

Run it with a temporary USERPROFILE (set here); it never loads real vJoy.
"""

from __future__ import annotations

import copy
import importlib.util
import json
import os
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="action_feedback_")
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
import uuid  # noqa: E402
from xml.etree import ElementTree  # noqa: E402

from gremlin import plugin_manager, shared_state, tts  # noqa: E402
from gremlin.modules import output  # noqa: E402
from gremlin.profile import Profile  # noqa: E402
from gremlin.types import InputType  # noqa: E402

plugin_manager.PluginManager()

OUT = ROOT / "native" / "crates" / "actions" / "src" / "action_feedback" / "testdata"
BASE = ROOT / "test" / "golden_files" / "profile" / "actions_all.xml"

FACTS: dict[str, Any] = {"files": [], "xbox": True, "speech": True}
_n = [0]


def new_id() -> str:
    _n[0] += 1
    return f"f0000000-0000-4000-8000-{_n[0]:012d}"


def prop(el: ElementTree.Element, name: str) -> ElementTree.Element:
    for p in el.findall("property"):
        if p.findtext("name") == name:
            return p
    raise KeyError(name)


def set_prop(el: ElementTree.Element, name: str, value: str) -> None:
    prop(el, name).find("value").text = value  # type: ignore[union-attr]


def strip_ids(el: ElementTree.Element, only: str | None = None) -> None:
    """Empties every container (or only the one named `only`)."""
    for child in list(el):
        if child.tag == "property" or child.tag == "input":
            continue
        if only is not None and child.tag != only:
            continue
        for sub in list(child):
            child.remove(sub)


def targets(el: ElementTree.Element, names: list[str]) -> None:
    for t in el.findall("target-mode"):
        el.remove(t)
    index = [i for i, c in enumerate(el) if c.tag == "property"][0] + 1
    for k, name in enumerate(names):
        t = ElementTree.fromstring(
            "<target-mode><property type='string'><name>name</name>"
            "<value></value></property></target-mode>"
        )
        t.find("property/value").text = name  # type: ignore[union-attr]
        el.insert(index + k, t)


def macro_step(kind: str, body: str) -> ElementTree.Element:
    return ElementTree.fromstring(f"<macro-action type='{kind}'>{body}</macro-action>")


def p(kind: str, name: str, value: str) -> str:
    return (
        f"<property type='{kind}'><name>{name}</name><value>{value}</value></property>"
    )


def load_base() -> dict[str, ElementTree.Element]:
    tree = ElementTree.fromstring(BASE.read_text(encoding="utf-8-sig"))
    first: dict[str, ElementTree.Element] = {}
    for a in tree.find("library"):  # type: ignore[union-attr]
        first.setdefault(a.get("type"), a)  # type: ignore[arg-type]
    return first


def cases_of(base: dict[str, ElementTree.Element]) -> list[dict[str, Any]]:
    """[{name, element, facts}]: the actions asked."""
    out: list[dict[str, Any]] = []

    def add(
        name: str,
        tag: str,
        change: Any = None,  # noqa: ANN401
        rust: Any = None,  # noqa: ANN401
        post: Any = None,  # noqa: ANN401
        **facts: Any,  # noqa: ANN401
    ) -> None:
        """`rust` changes only the XML Rust reads and `post` the object Python
        built: a state the file can't hold (an axis not chosen yet)."""
        el = copy.deepcopy(base[tag])
        el.set("id", new_id())
        if change is not None:
            change(el)
        mine = copy.deepcopy(el)
        if rust is not None:
            rust(mine)
        out.append(
            {
                "name": name,
                "element": el,
                "rust": mine,
                "post": post,
                "facts": {**FACTS, **facts},
            }
        )

    for tag in base:
        add(f"{tag}: as the profile has it", tag)

    # Change Mode: target modes that are gone, none chosen, per type.
    def kind(name: str, modes: list[str]) -> Any:  # noqa: ANN401
        def change(el: ElementTree.Element) -> None:
            set_prop(el, "change-type", name)
            targets(el, modes)

        return change

    add(
        "change-mode: switch to a mode that is gone",
        "change-mode",
        kind("Switch", ["Gone"]),
    )
    add(
        "change-mode: cycle over two gone modes and one there",
        "change-mode",
        kind("Cycle", ["Gone", "Combat", "Lost & found"]),
    )
    add("change-mode: switch with no mode", "change-mode", kind("Switch", []))
    add("change-mode: temporary with no mode", "change-mode", kind("Temporary", []))
    add("change-mode: cycle with no mode", "change-mode", kind("Cycle", []))
    add("change-mode: previous with no mode", "change-mode", kind("Previous", []))
    add("change-mode: unwind with no mode", "change-mode", kind("Unwind", []))
    add("change-mode: unknown type is a switch", "change-mode", kind("Bogus", []))
    add(
        "change-mode: cycle over modes there",
        "change-mode",
        kind("Cycle", ["Default", "Landing"]),
    )

    # Dual Axis Deadzone and Merge Axis: axes, deadzones.
    for tag, names in (
        ("dual-axis-deadzone", ("axis1", "axis2")),
        ("merge-axis", ("axis_in1", "axis_in2")),
    ):
        add(
            f"{tag}: first axis has no device",
            tag,
            rust=lambda e: set_prop(e, "axis1-guid", ""),
            post=lambda d, n=names: setattr(getattr(d, n[0]), "device_guid", None),
        )
        add(
            f"{tag}: second axis has no number",
            tag,
            rust=lambda e: set_prop(e, "axis2-axis", ""),
            post=lambda d, n=names: setattr(getattr(d, n[1]), "input_id", None),
        )
    add(
        "dual-axis-deadzone: deadzones too close",
        "dual-axis-deadzone",
        lambda e: (
            set_prop(e, "inner-deadzone", "0.5"),
            set_prop(e, "outer-deadzone", "0.505"),
        ),
    )
    add(
        "dual-axis-deadzone: deadzones just far enough",
        "dual-axis-deadzone",
        lambda e: (
            set_prop(e, "inner-deadzone", "0.5"),
            set_prop(e, "outer-deadzone", "0.52"),
        ),
    )
    add(
        "dual-axis-deadzone: no axis and deadzones too close",
        "dual-axis-deadzone",
        lambda e: (
            set_prop(e, "inner-deadzone", "0.25"),
            set_prop(e, "outer-deadzone", "0.25"),
        ),
        rust=lambda e: set_prop(e, "axis1-guid", ""),
        post=lambda d: setattr(d.axis1, "device_guid", None),
    )

    # Load Profile: no file, a file that is there, a file that is gone.
    add(
        "load-profile: no file",
        "load-profile",
        lambda e: set_prop(e, "load-profile", ""),
    )
    add(
        "load-profile: file there",
        "load-profile",
        lambda e: set_prop(e, "load-profile", "C:\\Profiles\\there.xml"),
        files=["C:\\Profiles\\there.xml"],
    )
    add("load-profile: file gone", "load-profile")

    # Macro: no steps, steps that can't be read, both.
    def macro_steps(*steps: ElementTree.Element, keep: bool = False) -> Any:  # noqa: ANN401
        def change(el: ElementTree.Element) -> None:
            if not keep:
                for s in el.findall("macro-action"):
                    el.remove(s)
            index = [i for i, c in enumerate(el) if c.tag == "property"][4] + 1
            for k, s in enumerate(steps):
                el.insert(index + k, s)

        return change

    pause = macro_step("pause", p("float", "duration", "0.5"))
    unknown = macro_step("teleport", "")
    bad_vjoy = macro_step(
        "vjoy",
        p("int", "vjoy-id", "1")
        + p("input_type", "input-type", "button")
        + p("int", "input-id", "2")
        + p("bool", "value", "Maybe"),
    )
    add("macro: no steps", "macro", macro_steps())
    add("macro: one readable step", "macro", macro_steps(pause))
    add("macro: unknown step type", "macro", macro_steps(pause, unknown))
    add("macro: step that can't be read", "macro", macro_steps(bad_vjoy))
    add(
        "macro: both kinds of unreadable step",
        "macro",
        macro_steps(unknown, pause, bad_vjoy),
    )
    add("macro: an unreadable step is the only one", "macro", macro_steps(unknown))

    # Map to Keyboard: no keys.
    add(
        "map-to-keyboard: no keys",
        "map-to-keyboard",
        lambda e: [e.remove(i) for i in e.findall("input")],
    )

    # Map to Xbox: driver there or not.
    add("map-to-xbox: ViGEm not available", "map-to-xbox", xbox=False)

    # Play Sound.
    add("play-sound: no file", "play-sound", lambda e: set_prop(e, "filename", ""))
    add(
        "play-sound: blank file name",
        "play-sound",
        lambda e: set_prop(e, "filename", "  "),
    )
    add(
        "play-sound: file there",
        "play-sound",
        files=["C:\\Sounds\\alert.wav"],
    )
    add("play-sound: file gone", "play-sound")

    # Run Command.
    add(
        "run-command: no executable",
        "run-command",
        lambda e: set_prop(e, "executable", ""),
    )
    add(
        "run-command: blank executable",
        "run-command",
        lambda e: set_prop(e, "executable", "  "),
    )

    # Send OSC: every kind of bad address.
    for text in (
        "",
        "   ",
        "gear",
        "/a b",
        "/a#",
        "/a*",
        "/a?",
        "/a[1]",
        "/a{b}",
        " /ok/addr ",
    ):
        add(
            f"send-osc: address {text!r}",
            "send-osc",
            lambda e, t=text: set_prop(e, "address", t),
        )

    # Text to Speech.
    add("text-to-speech: no text", "text-to-speech", lambda e: set_prop(e, "text", ""))
    add(
        "text-to-speech: no text and no speech",
        "text-to-speech",
        lambda e: set_prop(e, "text", " "),
        speech=False,
    )
    add("text-to-speech: speech not available", "text-to-speech", speech=False)

    # Containers with nothing in them.
    for tag in ("chain", "double-tap", "smart-toggle", "split-axis", "tempo"):
        add(f"{tag}: nothing inside", tag, strip_ids)
    add(
        "chain: no sequences",
        "chain",
        lambda e: [e.remove(c) for c in list(e) if c.tag.startswith("chain-")],
    )
    add(
        "double-tap: only the double side filled",
        "double-tap",
        lambda e: strip_ids(e, "single-actions"),
    )
    add(
        "tempo: only the long side filled",
        "tempo",
        lambda e: strip_ids(e, "short-actions"),
    )
    add(
        "split-axis: only the upper side filled",
        "split-axis",
        lambda e: strip_ids(e, "lower-actions"),
    )
    add("smart-toggle: filled", "smart-toggle")

    # Reference is never in a file (always invalid): asked directly.
    ref = ElementTree.fromstring("<action id='x' type='reference'/>")
    ref.set("id", new_id())
    out.append(
        {
            "name": "reference: always an error",
            "element": ref,
            "rust": ref,
            "post": None,
            "facts": dict(FACTS),
        }
    )

    # An action type the program doesn't have.
    unk = ElementTree.fromstring(
        "<action id='x' type='future-thing'>"
        + p("string", "knob", "7")
        + p("string", "action-label", "Future")
        + p("activation-mode", "activation-mode", "both")
        + "</action>"
    )
    unk.set("id", new_id())
    out.append(
        {
            "name": "an action type the program doesn't have",
            "element": unk,
            "rust": unk,
            "post": None,
            "facts": dict(FACTS),
        }
    )
    return out


def patched(facts: dict[str, Any], data: Any) -> list[tuple[Any, str, Any]]:  # noqa: ANN401
    """Makes Python answer with the case's facts; returns what to put back."""
    saved: list[tuple[Any, str, Any]] = []
    files = set(facts["files"])

    def exists(name: str) -> bool:
        return isinstance(name, str) and name in files

    def swap(obj: Any, attr: str, new: Any) -> None:  # noqa: ANN401
        saved.append((obj, attr, getattr(obj, attr)))
        setattr(obj, attr, new)

    import gremlin.util as util

    swap(util, "file_exists_and_is_accessible", exists)
    module = sys.modules[type(data).__module__]
    if hasattr(module, "file_exists_and_is_accessible"):
        swap(module, "file_exists_and_is_accessible", exists)
    swap(output, "xbox_available", lambda: bool(facts["xbox"]))
    swap(tts.TTSManager, "speech_available", lambda self: bool(facts["speech"]))
    return saved


def main() -> None:
    base = load_base()
    cases = cases_of(base)
    lib = ElementTree.fromstring(BASE.read_text(encoding="utf-8-sig"))
    library = lib.find("library")
    assert library is not None
    direct = [c for c in cases if c["element"].get("type") == "reference"]
    for c in cases:
        if c not in direct:
            library.append(c["element"])
    text = ElementTree.tostring(lib, encoding="unicode")
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "feedback.xml"
        path.write_text(text, encoding="utf-8")
        profile = Profile()
        shared_state.current_profile = profile
        profile.from_xml(path)
    result: list[dict[str, Any]] = []
    for c in cases:
        facts = c["facts"]
        try:
            if c in direct:
                data = plugin_manager.PluginManager().tag_map["reference"](
                    InputType.JoystickButton
                )
            else:
                data = profile.library.get_action(uuid.UUID(c["element"].get("id")))
            saved = patched(facts, data)
            if c["post"] is not None:
                c["post"](data)
            fb = [[e.feedback_type.value, e.message] for e in data.user_feedback()]
        finally:
            for obj, attr, old in reversed(saved):
                setattr(obj, attr, old)
        result.append(
            {
                "name": c["name"],
                "id": c["element"].get("id"),
                "tag": c["element"].get("type"),
                "facts": facts,
                "feedback": fb,
            }
        )
    out = {
        "extra_actions": [
            ElementTree.tostring(c["rust"], encoding="unicode") for c in cases
        ],
        "cases": result,
    }
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "expected.json").write_text(
        json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    names = [t.name for t in threading.enumerate()]
    assert not any("hook" in n.lower() for n in names), names
    print(len(result), "cases; written", OUT / "expected.json")
    sys.stdout.flush()
    # Qt's objects hang the interpreter's shutdown here; nothing is left to write.
    os._exit(0)


if __name__ == "__main__":
    try:
        main()
    except BaseException:
        import traceback

        traceback.print_exc()
    finally:
        sys.stdout.flush()
        sys.stderr.flush()
        os._exit(1)
