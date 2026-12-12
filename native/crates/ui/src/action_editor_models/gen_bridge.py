# SPDX-License-Identifier: GPL-3.0-only
"""Writes the base editor's part of every model's bridge in ../action_editor_models.rs.

cxx-qt cannot share QObject members between Rust types, so each editor model
repeats the base `ActionModel`'s properties, slots and signal
(gremlin/ui/action_model.py). They sit between `// BEGIN BASE <Model>` and
`// END BASE <Model>`; this rewrites those blocks from the one table below. The
members' Rust side is the `action_base!` macro.

Run: python native/crates/ui/src/action_editor_models/gen_bridge.py, then rustfmt
--edition 2021 native/crates/ui/src/action_editor_models.rs.
"""

from __future__ import annotations

import re
from pathlib import Path

# (Qt type, Rust name, getter, setter or None, notify or "CONSTANT")
PROPERTIES = [
    ("i32", "input_type", None, "action_changed"),
    ("QString", "name", None, "action_changed"),
    ("QString", "qml_path", None, "action_changed"),
    ("QString", "icon", None, "CONSTANT"),
    ("QList_QVariant", "user_feedback", None, "action_changed"),
    ("QString", "shared_with", None, "action_changed"),
    ("bool", "is_valid", None, "action_changed"),
    ("QString", "id", None, "action_changed"),
    ("i32", "sequence_index", None, "action_changed"),
    ("QString", "root_action_id", None, "action_changed"),
    ("bool", "last_in_container", None, "action_changed"),
    ("bool", "can_change_activation", None, "CONSTANT"),
    ("QString", "action_behavior", None, "action_changed"),
    ("QStringList", "compatible_actions", None, "action_changed"),
    ("QString", "action_label", "set", "action_changed"),
    ("bool", "activate_on_press", "set", "action_changed"),
    ("bool", "activate_on_release", "set", "action_changed"),
]

# (Rust declaration after `fn `, doc)
INVOKABLES = [
    (
        "get_actions(self: &{m}, selector: &QString) -> QList_QVariant",
        "The child editors in the container `selector`.",
    ),
    (
        "append_action(self: Pin<&mut {m}>, action_name: &QString,"
        " selector: &QString)",
        "Adds a new action to the end of the container.",
    ),
    (
        "drop_action(self: Pin<&mut {m}>, source: i32, target: i32,"
        " method: &QString)",
        "Handles dropping an action on another.",
    ),
    (
        "remove_action(self: Pin<&mut {m}>, index: i32)",
        "Removes the action with that sequence index.",
    ),
    (
        "behavior_changed(self: Pin<&mut {m}>)",
        "The binding's `behaviorChanged` (Python connects it).",
    ),
]


def camel(name: str) -> str:
    head, *rest = name.split("_")
    return head + "".join(p.title() for p in rest)


def block(model: str) -> str:
    lines = [f"        // BEGIN BASE {model} (gen_bridge.py)"]
    for qt, name, setter, notify in PROPERTIES:
        parts = [qt, name]
        if "_" in name:
            parts.append(f'cxx_name = "{camel(name)}"')
        parts.append(f"READ = {name}_get")
        if setter:
            parts.append(f"WRITE = {name}_set")
        parts.append(notify if notify == "CONSTANT" else f"NOTIFY = {notify}")
        lines.append(f"        #[qproperty({', '.join(parts)})]")
    lines.append(f"        type {model} = super::{model}Rust;")
    lines.append("")
    lines.append("        #[qsignal]")
    lines.append(f"        fn action_changed(self: Pin<&mut {model}>);")
    for qt, name, setter, notify in PROPERTIES:
        lines.append("")
        lines.append(f"        fn {name}_get(self: &{model}) -> {qt};")
        if setter:
            arg = f"&{qt}" if qt.startswith("Q") else qt
            setter = f"fn {name}_set(self: Pin<&mut {model}>, value: {arg});"
            lines.append(f"        {setter}")
    for decl, doc in INVOKABLES:
        lines.append("")
        lines.append(f"        /// {doc}")
        lines.append("        #[qinvokable]")
        lines.append(f"        fn {decl.format(m=model)};")
    lines.append("")
    lines.append(
        "        /// The editor's backend record and its own address; set once by"
        " the factory."
    )
    lines.append(
        f"        fn set_handle(self: Pin<&mut {model}>, handle: u64, address: usize);"
    )
    lines.append(f"        // END BASE {model}")
    return "\n".join(lines)


def main() -> None:
    path = Path(__file__).resolve().parent.with_suffix(".rs")
    text = path.read_text(encoding="utf-8")
    pattern = re.compile(
        r"        // BEGIN BASE (\w+)[^\n]*\n.*?        // END BASE \1", re.DOTALL
    )
    text, count = pattern.subn(lambda m: block(m.group(1)), text)
    if not count:
        raise SystemExit("no BEGIN BASE blocks found")
    path.write_text(text, encoding="utf-8", newline="\n")
    print(f"{count} base blocks written")


if __name__ == "__main__":
    main()
