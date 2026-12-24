# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The naming rule's one cleaning step and the doctor's check names (spec 02 S151 and
S154, 01 S236 and S237, tour items T4 and T5). Pure file reading; no Qt.

* `gremlin_core::naming::clean` is the only place that trims a name and squeezes
  its white space. A new copy of the squeeze fails here. The files in
  `_OTHER_OWNERS` are copies that are not device or shown names (text compares), plus
  `core/src/history/helpers.rs`, which waits for NAMES-HISTORY-NORM.
* Device history writes every name through the rule.
* A doctor check is named by what it looks at; the result and the detail carry the state
  (never "X is off", "X can be written", "X is healthy", an id such as "previous-run").
"""

from __future__ import annotations

import re
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_CRATES = _ROOT / "native" / "crates"
# The squeeze with a space between words: `.join(" ")`, not a concatenation `.join("")`.
# White space between the calls is allowed, so a chain rustfmt wrapped over several lines
# matches.
_SQUEEZE = re.compile(
    r'split_whitespace\(\)\s*\.collect::<Vec<_>>\(\)\s*\.join\(" "\)'
)
_LINE_COMMENT = re.compile(r"//[^\n]*")


def has_squeeze(text: str) -> bool:
    return _SQUEEZE.search(text) is not None


def _code(text: str) -> str:
    """The text without `//` comments (a mention in a comment is not a call)."""
    return _LINE_COMMENT.sub("", text)


# A call or import of `clean` or `clean_lower` by its `naming::` path.
_USES_RULE = re.compile(r"naming::(clean(_lower)?\b|\{[^}]*\bclean(_lower)?\b)")


def calls_clean(text: str) -> bool:
    return _USES_RULE.search(_code(text)) is not None


# Copies that are not a device or shown name, or wait for their own item. Shrink this
# list, never grow it.
_OTHER_OWNERS = {
    # a search snippet, not a name
    "app/src/shell/options_calls.rs",
    # a mode name, not a device
    "core/src/profile_model/modes.rs",
    # search text
    "core/src/search_tags.rs",
    # pnputil output
    "helper/src/runner.rs",
    # event text
    "os_win/src/event_extract/rules.rs",
    # NAMES-HISTORY-NORM: waits for the user's word on what History shows
    "core/src/history/helpers.rs",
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
    wrapped = (
        "name\n    .split_whitespace()\n    .collect::<Vec<_>>()\n    .join(\" \")"
    )
    assert has_squeeze(wrapped)
    assert has_squeeze('let x = a.split_whitespace().collect::<Vec<_>>().join(" ");')
    assert not has_squeeze("name.split_whitespace().collect::<Vec<_>>().join(\",\")")
    assert not has_squeeze("name.trim()")


def test_a_concatenation_is_not_a_squeeze() -> None:
    # Fails on the old matcher, which stripped all white space and so also matched
    # the `.join("")` of a plain concatenation.
    assert not has_squeeze('a.split_whitespace().collect::<Vec<_>>().join("")')
    assert not has_squeeze('a.split_whitespace().collect::<Vec<_>>().join(  "" )')


def test_a_comment_does_not_count_as_a_call() -> None:
    # Fails on the old check, which looked for the words anywhere in the file.
    assert calls_clean("let n = crate::naming::clean(name);")
    assert calls_clean("let n = gremlin_core::naming::clean(&name);")
    assert not calls_clean("// uses naming::clean(name) one day\nlet n = name;")
    assert not calls_clean("/// see naming::clean\nfn f() {}")
    assert calls_clean("crate::naming::clean_lower(name)")
    assert calls_clean("use crate::naming::{clean, clean_lower as collapsed};")


def test_the_former_squeeze_helpers_call_the_one_rule() -> None:
    for rel in (
        "core/src/fingerprint.rs",
        "core/src/library.rs",
        "core/src/modules/files.rs",
        "core/src/binding_edit.rs",
    ):
        assert calls_clean(_text(rel)), f"{rel} must call naming::clean"


def test_device_history_writes_names_through_the_rule() -> None:
    assert calls_clean(_text("app/src/device_history.rs"))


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


def test_the_call_spec_says_which_name_a_script_filters_on() -> None:
    # 13 S139 (CA-6): `check` is the name the user reads, `area` the stable id. Fails until
    # that sentence is in the page.
    page = (_ROOT / "claude" / "program-map" / "13-control-api.md").read_text(
        encoding="utf-8"
    )
    line = next(ln for ln in page.splitlines() if ln.startswith("- **S139**"))
    assert re.search(r"\barea\b[^.]*\bstable\b|\bstable\b[^.]*\barea\b", line), line
