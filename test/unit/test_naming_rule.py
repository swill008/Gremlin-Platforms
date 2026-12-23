# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The naming rule's one cleaning step and the doctor's check names (spec 02 S151 and
S154, 01 S236 and S237, tour items T4 and T5). Pure file reading; no Qt.

* `gremlin_core::naming::clean` is the only place that trims a name and squeezes
  its white space. A new copy of the squeeze fails here. The files in
  `_OTHER_OWNERS` are the copies that were there when the rule was made and belong
  to other groups of files; each
  moves to `naming::clean` when its group next changes it, and leaves the list then.
* Device history writes every name through the rule.
* A doctor check is named by what it looks at; the result and the detail carry the state
  (never "X is off", "X can be written", "X is healthy", an id such as "previous-run").
"""

from __future__ import annotations

import re
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_CRATES = _ROOT / "native" / "crates"
_SQUEEZE = 'split_whitespace().collect::<Vec<_>>().join(" ")'


def _flat(text: str) -> str:
    """The text without any white space, so a chain rustfmt wrapped over several lines matches."""
    return re.sub(r"\s+", "", text)


def has_squeeze(text: str) -> bool:
    return _flat(_SQUEEZE) in _flat(text)


# Copies that predate the rule, in files other groups own. Shrink this list,
# never grow it.
_OTHER_OWNERS = {
    "app/src/history_host.rs",
    "app/src/history_host/library_text.rs",
    "app/src/library_store.rs",
    "app/src/modules_world/store_calls.rs",
    "app/src/pack_owners.rs",
    "app/src/shell/options_calls.rs",
    "core/src/device_pack/values.rs",
    "core/src/library_copy/plan.rs",
    "core/src/module_folders.rs",
    "core/src/history/helpers.rs",
    "core/src/profile_model/modes.rs",
    "core/src/profile_xml.rs",
    "core/src/search_tags.rs",
    "helper/src/runner.rs",
    "input_tester/src/pytext.rs",
    "os_win/src/event_extract/rules.rs",
    "ui/src/backends/hardware_host.rs",
    "ui/src/backends/modules/python_text.rs",
}
_OWNER = "core/src/naming.rs"


def _text(rel: str) -> str:
    return (_CRATES / rel).read_text(encoding="utf-8")


def test_only_the_naming_owner_squeezes_white_space() -> None:
    found = {
        path.relative_to(_CRATES).as_posix()
        for path in _CRATES.rglob("*.rs")
        if not path.name.endswith("tests.rs")  # test text is not a name owner
        if has_squeeze(path.read_text(encoding="utf-8", errors="replace"))
    }
    new = sorted(found - _OTHER_OWNERS - {_OWNER})
    assert not new, f"Use gremlin_core::naming::clean instead of a new squeeze: {new}"
    assert _OWNER in found, "naming::clean must hold the one squeeze"
    gone = sorted(_OTHER_OWNERS - found)
    assert not gone, f"Remove these from _OTHER_OWNERS (they use the rule now): {gone}"


def test_the_squeeze_matcher_sees_a_wrapped_chain() -> None:
    wrapped = "name\n    .split_whitespace()\n    .collect::<Vec<_>>()\n    .join(\" \")"
    assert has_squeeze(wrapped)
    assert has_squeeze(f"let x = {_SQUEEZE};")
    assert not has_squeeze("name.split_whitespace().collect::<Vec<_>>().join(\",\")")
    assert not has_squeeze("name.trim()")


def test_the_former_squeeze_helpers_call_the_one_rule() -> None:
    for rel in (
        "core/src/fingerprint.rs",
        "core/src/library.rs",
        "core/src/modules/files.rs",
        "core/src/binding_edit.rs",
    ):
        assert "naming::clean" in _text(rel), f"{rel} must use naming::clean"


def test_device_history_writes_names_through_the_rule() -> None:
    assert "naming::clean" in _text("app/src/device_history.rs")


_OLD_CHECK_NAMES = (
    '"{} is healthy"',
    '"{label} folder can be written"',
    '"Data folders can be written"',
    '"Data folders inside the data folder"',
    '"Program files and resources of one version"',
    '"Log When Not Responding is off"',
    '"program runs as administrator"',
    '"settings file can be written back"',
    '"values in range"',
    '"settings not at their defaults"',
    '"Windows waits for a restart"',
    '"drivers can be read"',
    '"modes a binding can reach"',
    '"actions have a target"',
    '"plugins loaded"',
    '"scripts loaded"',
    '"OSC is on"',
    'check: "previous-run"',
)


def test_doctor_checks_are_named_by_what_they_look_at() -> None:
    files = [
        p
        for p in (_CRATES / "app/src/doctor_checks").glob("*.rs")
    ] + [_CRATES / "app/src/osc_diagnose.rs", _CRATES / "app/src/previous_run.rs"]
    back = [
        f"{p.name}: {name}"
        for p in files
        for name in _OLD_CHECK_NAMES
        if name in p.read_text(encoding="utf-8")
    ]
    assert not back, f"A check named by its healthy state came back: {back}"
    assert 'check: "Last run"' in _text("app/src/previous_run.rs")
