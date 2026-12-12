# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Auto Mapping Tool (08 S97, D-08-AUTOMAP-NOTE): after Create 1:1 Actions the
result says the new actions are in the open profile and not saved yet, with
Overwrite on or off. Only the Overwrite question said so; the result line
under the button is what the Tools slot (createMappings) hands the dialog."""

from __future__ import annotations

from pathlib import Path

import pytest
import rust_models  # pyright: ignore[reportMissingImports]

from gremlin.auto_mapping_tool import AutoMappingTool, AutoMappingToolOptions
from test.unit import test_stage1_modules
from test.unit.test_stage1_history_pack import _auto_mapping_tool_setup, new_profile
from test.unit.test_stage1_modules import mapped, stick_uid

_app = test_stage1_modules._app
folder = test_stage1_modules.folder

NOTE = (
    "The new actions are in the open profile and not saved yet. "
    "Use File › Save Profile to keep them, or load the profile again to undo."
)


@pytest.mark.parametrize("overwrite", [False, True])
def test_the_result_says_the_new_actions_are_not_saved(
    folder: Path, monkeypatch: pytest.MonkeyPatch, overwrite: bool
) -> None:
    _auto_mapping_tool_setup(folder, [1, 2], [1, 2])
    profile = new_profile(monkeypatch)
    text = rust_models.Made("Tools").run(
        'm.createMappings("Default", {"pJoy Pro": true}, {"vJoy 1": true}, '
        f'{str(overwrite).lower()}, false, false, "")'
    )
    assert mapped(profile, stick_uid()) == {("Default", 1), ("Default", 2)}
    assert text.startswith("Made 2 actions in Default;"), text
    assert NOTE in text, text


def test_no_note_when_nothing_changed(
    folder: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A second run with Overwrite off makes nothing: nothing to save."""
    _auto_mapping_tool_setup(folder, [1], [1])
    profile = new_profile(monkeypatch)
    AutoMappingTool(profile).generate_module_mappings(
        ["pJoy Pro"], ["vJoy 1"], AutoMappingToolOptions()
    )
    text = AutoMappingTool(profile).generate_module_mappings(
        ["pJoy Pro"], ["vJoy 1"], AutoMappingToolOptions()
    )
    assert text.startswith("Made 0 actions in Default; 1 inputs kept their actions."), (
        text
    )
    assert "not saved yet" not in text, text
