# SPDX-License-Identifier: GPL-3.0-only
"""Writes the Rust action editor models' generated parts (H24 part b).

Run (from the repo root, with the Poetry Python; offscreen Qt):
    python native/crates/ui/src/action_editor_models/gen_bridge.py
then
    rustfmt --edition 2021 native/crates/ui/src/action_editor_models.rs
    rustfmt --edition 2021 native/crates/ui/src/action_editor_models/simple_editors.rs

What it writes
--------------
* `// BEGIN BASE <Model>` .. `// END BASE <Model>` in ../action_editor_models.rs:
  the base `ActionModel`'s properties, slots and signal for each model (table
  PROPERTIES / INVOKABLES below; their Rust side is the `action_base!` macro).
  cxx-qt cannot share QObject members between Rust types, so every model repeats
  them.
* For each editor in EDITORS: its whole bridge (`// BEGIN EDITOR <Model>` inside the
  bridge's `extern "RustQt"` block), its Rust impl (`// BEGIN IMPL <Model>` in
  simple_editors.rs) and its line in the C++ factory (`// BEGIN FACTORY` in
  ../action_editors.cpp). The QML-facing members come from the frozen Python
  model's own metaobject: every property (type, writable, notify signal), signal
  (argument types) and slot (argument and return types) the Python class added
  to ActionModel, under the same names.

Contract: adding an editor (for agents converting an action's editor)
---------------------------------------------------------------------
1. Rules: the editor's rules exist in native/crates/ui/src/action_editors/ and are
   golden-tested against the Python model (`testdata/gen_<x>.py`).
2. Freeze the Python model: copy action_plugins/<folder>/model.py, unchanged, to
   native/crates/ui/src/action_editors/testdata/frozen_models/<folder>.py and point the
   golden generator at it (gen_simple.py loads frozen_models/<folder>.py when present).
   The golden file must regenerate byte-identical.
3. Add the editor to EDITORS below: (QML type name, action folder, kind).
   * kind "simple": a table-driven editor (action_editors/simple.rs `MODELS`): every
     property, setter and slot goes through `simple_get` / `simple_set` / `simple_call`
     (the fields are read from Python on each call and written back; see `simple_run`).
     A property the table does not hold needs an entry in OVERRIDES (a Rust expression
     for its getter, `h` the handle, `a` the model's address).
   * kind "manual": nothing is written but its factory line; the bridge and impl are
     hand-written (Response Curve).
   * kind "custom": the bridge is written, the impl is not: write
     `impl qobject::<Model> { ... }` by hand for every getter, setter and slot it lists
     (Response Curve is the example), and the `<Model>Rust` struct with `handle` and
     `address` fields, `impl Behavior` and `action_base!(<Model>)`.
4. Write the data side: replace action_plugins/<folder>/model.py with the Python side:
   `rust_action_editors.register_tag("<tag>", {"qml_path": ..., "behavior": ...,
   <the editor's own backend functions>})` and `model = rust_action_editors.RustModel(
   "<tag>", "<Model>")`. "behavior" is the Python model's `_action_behavior`;
   leave it out for "the parent editor's actionBehavior". A simple editor needs
   nothing else (`simple_state` / `simple_write` are shared). A field the table
   reads that is not a number, text, bool, enum or list of them needs its own
   reading in `_field_value` (gremlin/ui/rust_action_editors.py).
5. QML: the editor's QML file imports Gremlin.Backend for its model type (and drops
   Gremlin.ActionPlugins when nothing else of it is used).
6. Run this generator, rustfmt, build (`cargo build -p gremlin_ui --features qt`), copy
   the DLL to gremlin/gremlin_ui.pyd, and convert the editor's Python tests (grep
   test/unit for the model's name): a test reaches the editor through the binding model
   or `RustModel(...)` as before; `editor.qobject` is what QML gets;
   `rust_action_editors.editor_of(qobject)` maps a QObject back to its editor.
7. Commit with `Spec: 05 <S refs> (no behaviour change)`.
"""

from __future__ import annotations

import importlib
import importlib.util
import os
import re
import sys
from pathlib import Path
from types import ModuleType

HERE = Path(__file__).resolve().parent
MODELS_RS = HERE.with_suffix(".rs")
IMPLS_RS = HERE / "simple_editors.rs"
CPP = HERE.parent / "action_editors.cpp"
FROZEN = HERE.parent / "action_editors" / "testdata" / "frozen_models"
ROOT = HERE.parents[4]

# (Qt type, Rust name, setter or None, notify or "CONSTANT")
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

# The editors written from their frozen Python model: (QML type, action folder, kind).
EDITORS: list[tuple[str, str, str]] = [
    ("ResponseCurveModel", "response_curve", "manual"),
    ("AxisDeltaModel", "axis_delta", "simple"),
    ("SmartToggleModel", "smart_toggle", "simple"),
    ("LoadProfileModel", "load_profile", "simple"),
    ("DescriptionModel", "description", "simple"),
    ("PauseResumeModel", "pause_resume", "simple"),
    ("SplitAxisModel", "split_axis", "simple"),
    ("DoubleTapModel", "double_tap", "simple"),
    ("TempoModel", "tempo", "simple"),
    ("PlaySoundModel", "play_sound", "simple"),
    ("RunCommandModel", "run_command", "simple"),
    ("TextToSpeechModel", "text_to_speech", "simple"),
    ("RootModel", "root", "simple"),
    ("MapToVjoyModel", "map_to_vjoy", "simple"),
    ("AxisSensitivityModel", "axis_sensitivity", "simple"),
    ("ChangeModeModel", "change_mode", "simple"),
    ("HatButtonsModel", "hat_buttons", "simple"),
    ("ChainModel", "chain", "simple"),
    ("MapToXboxModel", "map_to_xbox", "simple"),
    ("MapToMouseModel", "map_to_mouse", "simple"),
    ("MapToKeyboardModel", "map_to_keyboard", "custom"),
    ("SendOscModel", "send_osc", "custom"),
    ("MergeAxisModel", "merge_axis", "custom"),
    ("DualAxisDeadzoneModel", "dual_axis_deadzone", "custom"),
    ("MacroModel", "macro", "custom"),
    ("MapToLogicalDeviceModel", "map_to_logical_device", "simple"),
    ("ReferenceModel", "reference", "custom"),
    ("ConditionModel", "condition", "custom"),
]

# Slots of a frozen model that are not QML-facing (their name starts with an underscore)
# but that Python code calls: (name, argument Qt types, return Qt type).
EXTRA_SLOTS: dict[str, list[tuple[str, list[str], str]]] = {
    "SendOscModel": [("_targets_changed", [], "")],
}

# (model, property or slot) -> Rust expression for a member the editor table does not
# hold: `h` is the handle, `a` the model's address, a slot's arguments are `a0`, `a1` ..
# `py_val(h, name, args)` calls the Python data side's function `name` (register_tag).
OVERRIDES: dict[tuple[str, str], str] = {
    ("AxisSensitivityModel", "graphValues"): 'simple_graph(h, "axis_sensitivity")',
    ("HatButtonsModel", "actionsDroppedBy"): (
        'val_i32(py_val(h, "actionsDroppedBy", vec![json!(a0)]))'
    ),
    # The recorded mouse buttons: the Python data side turns each plain event's button
    # number into the button's name, which the table's rules take.
    ("MapToMouseModel", "updateInputs"): (
        'simple_call(h, a, "map_to_mouse", "updateInputs", &[py_val(h, "buttonNames",'
        " vec![json_of(&QVariant::from(a0))]).unwrap_or(Val::L(Vec::new()))])"
    ),
    # Map to Logical Device: the picker and the identifier are Python QObjects (the data
    # side makes them and gives their addresses); the identifier's setter is below.
    ("MapToLogicalDeviceModel", "controlPicker"): (
        'py_object(h, "controlPicker", Vec::new())'
    ),
    ("MapToLogicalDeviceModel", "logicalInputIdentifier"): (
        'py_object(h, "logicalInputIdentifier", Vec::new())'
    ),
    ("MapToLogicalDeviceModel", "set:logicalInputIdentifier"): (
        "set_logical_identifier(h, a, value)"
    ),
    # A setter ("set:<property>"; the value is `value`) the table leaves to Python.
    ("HatButtonsModel", "set:buttonCount"): (
        'py_setter(h, a, "setButtonCount", json!(value), "changed")'
    ),
    # Map to Xbox: the target and what the output module knows are Python's.
    ("MapToXboxModel", "xboxTarget"): 'val_qstring(py_val(h, "xboxTarget", vec![]))',
    ("MapToXboxModel", "set:xboxTarget"): (
        'py_setter_then(h, a, "setXboxTarget", json!(value.to_string()),'
        ' &["xboxTargetChanged", "targetChoicesChanged"])'
    ),
    ("MapToXboxModel", "xboxTargetKind"): (
        'val_qstring(py_val(h, "xboxTargetKind", vec![]))'
    ),
    ("MapToXboxModel", "targetChoices"): 'py_variant(h, "targetChoices")',
    ("MapToXboxModel", "padChoices"): 'py_variant(h, "padChoices")',
    ("MapToXboxModel", "cantSendText"): (
        'val_qstring(py_val(h, "cantSendText", vec![]))'
    ),
    ("MapToXboxModel", "padLabel"): 'val_qstring(py_val(h, "padLabel", vec![]))',
}

# Qt type names (as PySide's metaobject gives them) -> (Rust type, by reference).
QT_TYPES = {
    "double": ("f64", False),
    "float": ("f64", False),
    "int": ("i32", False),
    "bool": ("bool", False),
    "QString": ("QString", True),
    "QVariantList": ("QList_QVariant", True),
    "QStringList": ("QStringList", True),
    "QVariant": ("QVariant", True),
    "PyObject": ("QVariant", True),
    # A Python QObject (Axis Pair): a `QVariant` holding its pointer.
    "InputIdentifier*": ("QVariant", True),
    "LabelValueSelectionModel*": ("QVariant", True),
    # A QObject property (Macro's step list): the object in a QVariant, as QML reads it.
    "QObject*": ("QVariant", True),
    "AbstractConditionModel*": ("QVariant", True),
}

# Rust type -> (getter conversion of `simple_get`, setter Val from `value`).
SIMPLE_CONVERT = {
    "f64": ("val_f64", "Val::F(value)"),
    "i32": ("val_i32", "Val::I(i64::from(value))"),
    "bool": ("val_bool", "Val::B(value)"),
    "QString": ("val_qstring", "Val::S(value.to_string())"),
    "QList_QVariant": ("val_list", "val_from_variant(&QVariant::from(value))"),
}


def snake(name: str) -> str:
    out = re.sub(r"(?<=[a-z0-9])([A-Z])", r"_\1", name)
    return out.lower()


def camel(name: str) -> str:
    head, *rest = name.split("_")
    return head + "".join(p.title() for p in rest)


def rust_type(qt_name: str) -> tuple[str, bool]:
    if qt_name not in QT_TYPES:
        raise SystemExit(f"no Rust type for the Qt type {qt_name!r}")
    return QT_TYPES[qt_name]


def base_block(model: str) -> str:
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
    for qt, name, setter, _notify in PROPERTIES:
        lines.append("")
        lines.append(f"        fn {name}_get(self: &{model}) -> {qt};")
        if setter:
            arg = f"&{qt}" if qt.startswith("Q") else qt
            setter_fn = f"fn {name}_set(self: Pin<&mut {model}>, value: {arg});"
            lines.append(f"        {setter_fn}")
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


def load_frozen(folder: str) -> ModuleType:
    path = FROZEN / f"{folder}.py"
    if not path.exists():
        raise SystemExit(f"no frozen Python model {path}")
    # A frozen model may import a frozen helper that sits next to it.
    if str(FROZEN) not in sys.path:
        sys.path.insert(0, str(FROZEN))
    spec = importlib.util.spec_from_file_location(f"frozen_model_{folder}", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def action_tag(folder: str) -> str:
    package = importlib.import_module(f"action_plugins.{folder}")
    for value in vars(package).values():
        tag = getattr(value, "tag", None)
        if (
            isinstance(value, type)
            and isinstance(tag, str)
            and value.__module__ == package.__name__
        ):
            return tag
    raise SystemExit(f"no action class with a tag in action_plugins.{folder}")


class Member:
    """What the Python class added to ActionModel, read from its metaobject."""

    def __init__(self, cls: type) -> None:
        from PySide6 import QtCore

        meta = cls.staticMetaObject  # type: ignore[attr-defined]
        self.props: list[tuple[str, str, bool, str | None]] = []
        for i in range(meta.propertyOffset(), meta.propertyCount()):
            p = meta.property(i)
            notify = (
                bytes(p.notifySignal().name().data()).decode()
                if p.hasNotifySignal()
                else None
            )
            self.props.append((p.name(), p.typeName(), p.isWritable(), notify))
        self.signals: list[tuple[str, list[str]]] = []
        self.slots: list[tuple[str, list[str], str]] = []
        for i in range(meta.methodOffset(), meta.methodCount()):
            m = meta.method(i)
            name = bytes(m.name().data()).decode()
            params = [bytes(t.data()).decode() for t in m.parameterTypes()]
            if m.methodType() == QtCore.QMetaMethod.MethodType.Signal:
                self.signals.append((name, params))
            elif not name.startswith("_"):
                self.slots.append((name, params, m.typeName()))


def editor_block(model: str, members: Member) -> str:
    lines = [f"        // BEGIN EDITOR {model} (gen_bridge.py)"]
    lines += [
        "        #[qobject]",
        "        #[qml_element]",
        "        #[qml_uncreatable]",
    ]
    for name, qt, writable, notify in members.props:
        rust, _ref = rust_type(qt)
        parts = [rust, snake(name), f'cxx_name = "{name}"', f"READ = {snake(name)}_get"]
        if writable:
            parts.append(f"WRITE = {snake(name)}_set")
        parts.append(f"NOTIFY = {snake(notify)}" if notify else "CONSTANT")
        lines.append(f"        #[qproperty({', '.join(parts)})]")
    lines.append(f"        // BEGIN BASE {model} (gen_bridge.py)")
    lines.append(f"        // END BASE {model}")
    for name, params in members.signals:
        args = "".join(
            f", a{i}: {rust_type(t)[0]}" for i, t in enumerate(params)
        )
        lines += [
            "",
            "        #[qsignal]",
            f'        #[cxx_name = "{name}"]',
            f"        fn {snake(name)}(self: Pin<&mut {model}>{args});",
        ]
    for name, qt, writable, _notify in members.props:
        rust, by_ref = rust_type(qt)
        lines += ["", f"        fn {snake(name)}_get(self: &{model}) -> {rust};"]
        if writable:
            arg = f"&{rust}" if by_ref else rust
            lines.append(
                f"        fn {snake(name)}_set(self: Pin<&mut {model}>, value: {arg});"
            )
    for name, params, returns in members.slots:
        args = "".join(
            f", a{i}: {'&' if rust_type(t)[1] else ''}{rust_type(t)[0]}"
            for i, t in enumerate(params)
        )
        ret = "" if returns in ("", "void") else f" -> {rust_type(returns)[0]}"
        lines += [
            "",
            "        #[qinvokable]",
            f'        #[cxx_name = "{name}"]',
            f"        fn {snake(name)}(self: Pin<&mut {model}>{args}){ret};",
        ]
    lines.append(f"        // END EDITOR {model}")
    return "\n".join(lines)


def impl_type(rust: str) -> str:
    """A bridge type as code outside the bridge names it."""
    return "QList<QVariant>" if rust == "QList_QVariant" else rust


def bind(body: str) -> str:
    """The handle and address as the body uses them."""
    h = "h" if re.search(r"\bh\b", body) else "_h"
    a = "a" if re.search(r"\ba\b", body) else "_a"
    return f"        let ({h}, {a}) = (self.handle(), self.rust().address);"


def impl_block(model: str, folder: str, members: Member) -> str:
    lines = [
        f"// BEGIN IMPL {model} (gen_bridge.py)",
        f"/// Rust state behind `{model}` (table-driven: action_editors/simple.rs).",
        "#[derive(Default)]",
        f"pub struct {model}Rust {{",
        "    handle: Handle,",
        "    address: usize,",
        "}",
        "",
        f"impl Behavior for {model}Rust {{}}",
        "",
        f"action_base!({model});",
        "",
        f"impl qobject::{model} {{",
    ]
    for name, qt, writable, _notify in members.props:
        rust, by_ref = rust_type(qt)
        override = OVERRIDES.get((model, name))
        if override is not None:
            getter = override
        else:
            convert, _ = SIMPLE_CONVERT[rust]
            getter = f'{convert}(simple_get(h, "{folder}", "{name}"))'
        lines += [
            f"    fn {snake(name)}_get(&self) -> {impl_type(rust)} {{",
            bind(getter),
            f"        {getter}",
            "    }",
        ]
        if writable:
            arg = f"&{impl_type(rust)}" if by_ref else rust
            setter = OVERRIDES.get((model, f"set:{name}")) or (
                f'simple_set(h, a, "{folder}", "{name}", {SIMPLE_CONVERT[rust][1]})'
            )
            lines += [
                f"    fn {snake(name)}_set(self: Pin<&mut Self>, value: {arg}) {{",
                bind(setter),
                f"        {setter};",
                "    }",
            ]
    for name, params, returns in members.slots:
        args = "".join(
            f", a{i}: {'&' if rust_type(t)[1] else ''}{impl_type(rust_type(t)[0])}"
            for i, t in enumerate(params)
        )
        vals = ", ".join(
            SIMPLE_CONVERT[rust_type(t)[0]][1].replace("value", f"a{i}")
            for i, t in enumerate(params)
        )
        call = OVERRIDES.get((model, name)) or (
            f'simple_call(h, a, "{folder}", "{name}", &[{vals}])'
        )
        if returns in ("", "void"):
            lines += [
                f"    fn {snake(name)}(self: Pin<&mut Self>{args}) {{",
                bind(call),
                f"        {call};",
                "    }",
            ]
        else:
            rust = rust_type(returns)[0]
            convert, _ = SIMPLE_CONVERT[rust]
            body = call if (model, name) in OVERRIDES else f"{convert}({call})"
            lines += [
                f"    fn {snake(name)}(self: Pin<&mut Self>{args})"
                f" -> {impl_type(rust)} {{",
                bind(body),
                f"        {body}",
                "    }",
            ]
    lines += ["}", f"// END IMPL {model}"]
    return "\n".join(lines)


def replace_block(text: str, kind: str, model: str, block: str, anchor: str) -> str:
    pattern = re.compile(
        rf"[ ]*// BEGIN {kind} {model}\b[^\n]*\n.*?// END {kind} {model}[^\n]*",
        re.DOTALL,
    )
    if pattern.search(text):
        return pattern.sub(lambda _m: block, text)
    if anchor not in text:
        raise SystemExit(f"no anchor {anchor!r} for {kind} {model}")
    return text.replace(anchor, block + "\n" + anchor, 1)


def main() -> None:
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    sys.path.insert(0, str(ROOT))
    text = MODELS_RS.read_text(encoding="utf-8")
    impls = IMPLS_RS.read_text(encoding="utf-8")
    cpp = CPP.read_text(encoding="utf-8")
    factory = []
    for model, folder, kind in EDITORS:
        factory.append(
            f'    if (tag == QStringLiteral("{action_tag(folder)}")) {{\n'
            f"        return made<{model}>(handle, parent);\n    }}"
        )
        if kind == "manual":
            continue
        cls = load_frozen(folder).model
        members = Member(cls)
        members.slots += EXTRA_SLOTS.get(model, [])
        text = replace_block(
            text,
            "EDITOR",
            model,
            editor_block(model, members),
            "        // EDITORS END (gen_bridge.py)",
        )
        if kind == "simple":
            impls = replace_block(
                impls,
                "IMPL",
                model,
                impl_block(model, folder, members),
                "// IMPLS END (gen_bridge.py)",
            )
    cpp = re.sub(
        r"(    // BEGIN FACTORY \(gen_bridge.py\)\n).*?(    // END FACTORY)",
        lambda m: m.group(1) + "\n".join(factory) + "\n" + m.group(2),
        cpp,
        flags=re.DOTALL,
    )
    pattern = re.compile(
        r"        // BEGIN BASE (\w+)[^\n]*\n.*?        // END BASE \1", re.DOTALL
    )
    text, count = pattern.subn(lambda m: base_block(m.group(1)), text)
    if not count:
        raise SystemExit("no BEGIN BASE blocks found")
    MODELS_RS.write_text(text, encoding="utf-8", newline="\n")
    IMPLS_RS.write_text(impls, encoding="utf-8", newline="\n")
    CPP.write_text(cpp, encoding="utf-8", newline="\n")
    print(f"{count} base blocks, {len(EDITORS)} generated editors written")


if __name__ == "__main__":
    main()
