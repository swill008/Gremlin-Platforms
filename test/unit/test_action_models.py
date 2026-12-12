# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The UI's registry of action editors (gremlin.ui.action_models): every
loaded action's editor is found from its own package and registered with
QML; one that is missing, isn't an editor, clashes or that QML refuses stops
start-up and nothing is kept (05 S1)."""

from __future__ import annotations

import importlib
import pathlib
import sys
import uuid

sys.path.append(".")

import pytest

from gremlin import error, plugin_manager
from gremlin.ui import action_models
from gremlin.ui.rust_action_editors import RustModel
from gremlin.ui.unknown_action_model import UnknownActionModel
from gremlin.unknown_action import UnknownActionData

_DATA = """
class {cls}Data:
    name = {name!r}
    tag = {tag!r}


create = {cls}Data
"""

_MODEL = """
from gremlin.ui.action_model import ActionModel


class {model_cls}(ActionModel):
    pass


model = {model}
"""


def _editor_classes() -> set[type]:
    from gremlin.ui.action_model import ActionModel

    found: set[type] = set()
    todo = [ActionModel]
    while todo:
        for sub in todo.pop().__subclasses__():
            found.add(sub)
            todo.append(sub)
    return found


@pytest.fixture
def registered(monkeypatch: pytest.MonkeyPatch) -> list[str]:
    """An empty registry; QML registrations are recorded, not made."""
    names: list[str] = []

    def register(model: object, uri: str, major: int, minor: int, name: str) -> int:
        # QtQml is shared: an action's own QML elements register here too.
        if uri == action_models.QML_MODULE and model in _editor_classes():
            names.append(name)
        return len(names) + 1

    monkeypatch.setattr(action_models, "_models", {})
    monkeypatch.setattr(action_models.QtQml, "qmlRegisterType", register)
    monkeypatch.setattr(sys, "path", list(sys.path))
    return names


def _action(
    root: pathlib.Path,
    *,
    tag: str | None = None,
    model_cls: str | None = None,
    model: str | None = None,
    with_model: bool = True,
) -> type:
    """A fake action package with its editor in model.py."""
    package = f"am_{uuid.uuid4().hex[:8]}"
    cls = package.title().replace("_", "")
    folder = root / package
    folder.mkdir()
    (folder / "__init__.py").write_text(
        _DATA.format(cls=cls, name=package, tag=tag or package), encoding="utf-8"
    )
    if with_model:
        model_cls = model_cls or f"{cls}Model"
        (folder / "model.py").write_text(
            _MODEL.format(model_cls=model_cls, model=model or model_cls),
            encoding="utf-8",
        )
    if str(root) not in sys.path:
        sys.path.insert(0, str(root))
    return importlib.import_module(package).create


def test_every_loaded_action_has_its_editor_registered(
    registered: list[str],
) -> None:
    actions = plugin_manager.PluginManager().repository
    action_models.register_all()
    assert set(action_models._models) == {*actions, UnknownActionData.tag}
    # An editor on Rust has its QML type in the Rust module: nothing to register.
    rust = {t for t, m in action_models._models.items() if isinstance(m, RustModel)}
    assert len(registered) == len(actions) - len(rust)
    # Moved editors come from the action's model.py.
    for tag in (
        "description",
        "load-profile",
        "axis-delta",
        "axis-sensitivity",
        "chain",
        "change-mode",
        "double-tap",
        "hat-buttons",
        "map-to-keyboard",
        "pause-resume",
        "play-sound",
        "root",
        "response-curve",
        "macro",
        "condition",
    ):
        model = action_models._models[tag]
        module = f"action_plugins.{tag.replace('-', '_')}.model"
        if isinstance(model, RustModel):
            assert model.tag == tag
            assert model is importlib.import_module(module).model
            continue
        assert model.__module__ == module
        assert model.__name__ in registered
    # A second call (the shell's after a lazy one) registers nothing again.
    action_models.register_all()
    assert len(registered) == len(actions) - len(rust)


def test_model_for_finds_the_editor_by_the_actions_tag(
    registered: list[str],
) -> None:
    from action_plugins.description import DescriptionData
    from action_plugins.description.model import DescriptionModel

    # Nothing registered yet: the first lookup registers them all.
    assert action_models.model_for(DescriptionData()) is DescriptionModel
    # Every editor is on Rust now: none is registered from Python.
    assert not registered
    unknown = UnknownActionData()
    unknown.tag = "from-a-newer-version"
    assert action_models.model_for(unknown) is UnknownActionModel


def test_an_action_without_an_editor_stops_start_up(
    tmp_path: pathlib.Path, registered: list[str]
) -> None:
    good = _action(tmp_path)
    for bad in (
        _action(tmp_path, with_model=False),
        _action(tmp_path, model="None"),
        _action(tmp_path, model="int"),
    ):
        with pytest.raises(error.GremlinError):
            action_models.register_all([good, bad])
    assert action_models._models == {}
    assert registered == []


def test_two_editors_cant_share_a_qml_type(
    tmp_path: pathlib.Path, registered: list[str]
) -> None:
    first = _action(tmp_path, model_cls="SameModel")
    second = _action(tmp_path, model_cls="SameModel")
    with pytest.raises(error.GremlinError):
        action_models.register_all([first, second])
    action_models.register_all([first])
    with pytest.raises(error.GremlinError):
        action_models.register_all([second])
    assert set(action_models._models) == {first.tag, UnknownActionData.tag}


@pytest.mark.parametrize("answer", ["raise", -1])
def test_an_editor_qml_refuses_is_not_kept(
    tmp_path: pathlib.Path,
    registered: list[str],
    monkeypatch: pytest.MonkeyPatch,
    answer: object,
) -> None:
    def refuse(*_args: object) -> int:
        if answer == "raise":
            raise RuntimeError("QML said no")
        return -1

    monkeypatch.setattr(action_models.QtQml, "qmlRegisterType", refuse)
    action = _action(tmp_path)
    with pytest.raises((RuntimeError, error.GremlinError)):
        action_models.register_all([action])
    assert action_models._models == {}


def test_a_moved_actions_package_imports_no_ui() -> None:
    # The run-time half loads with no editor: model.py is the UI's.
    for name in (
        "description",
        "load_profile",
        "axis_delta",
        "axis_sensitivity",
        "chain",
        "change_mode",
        "double_tap",
        "hat_buttons",
        "map_to_keyboard",
        "pause_resume",
        "play_sound",
        "root",
        "response_curve",
        "macro",
        "condition",
    ):
        source = (
            pathlib.Path(__file__).parents[2] / "action_plugins" / name / "__init__.py"
        ).read_text(encoding="utf-8")
        assert "gremlin.ui" not in source, name
        assert "model =" not in source, name
