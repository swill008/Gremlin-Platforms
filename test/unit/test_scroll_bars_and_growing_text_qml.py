# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Two program-wide QML rules, read from the source (01 S195, S196; tour T8, T26).

* A list with more to scroll always shows its scroll bar. That is the style's
  default (theme/GremlinStyle/ScrollBar.qml), so no list may ask for "as needed" and
  the style may not wait for use ("active") before showing the bar.
* A button, radio button or drop-down whose text holds a user's name or a list never
  grows past its space: it has a width limit, and cuts with "..." and a tool tip.
"""

from __future__ import annotations

import pathlib
import re
from collections.abc import Iterator

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_QML = sorted((_ROOT / "qml").glob("**/*.qml")) + sorted(
    (_ROOT / "action_plugins").glob("**/*.qml")
)
_STYLE = _ROOT / "theme" / "GremlinStyle" / "ScrollBar.qml"


def _code(path: pathlib.Path) -> str:
    return "\n".join(
        line.split("//")[0] for line in path.read_text(encoding="utf-8").splitlines()
    )


# ---- scroll bars -----------------------------------------------------------------


def test_the_style_shows_the_bar_whenever_there_is_more_to_scroll() -> None:
    src = _code(_STYLE)
    assert "control.size < 1.0" in src
    assert "control.active" not in src, "the bar must not wait until it is used"
    assert "PauseAnimation" not in src, "the bar must not fade out after use"
    assert "AlwaysOff" in src, "AlwaysOff stays the one way to hide a bar"


def test_no_list_asks_for_the_bar_only_as_needed() -> None:
    found = [
        path.relative_to(_ROOT).as_posix()
        for path in _QML
        if "AsNeeded" in _code(path) or "scrollbarAlwaysVisible" in _code(path)
    ]
    assert not found, f"lists that hide the bar until it is used: {found}"


# ---- growing text ----------------------------------------------------------------

_CONTROL = re.compile(r"^(\s*)(Button|RadioButton|CheckBox|ComboBox|Label)\s*\{", re.M)
# A text built from something the user names or from a list.
_GROWS = re.compile(
    r"^\s*text\s*:.*(\.join\(|\"\s*\+\s*\(?\s*"
    r"(win|_page|_model|root|modelData)\b)",
    re.M,
)
_LIMIT = re.compile(r"Layout\.(maximumWidth|fillWidth)|\bmaximumWidth\b|\bwidth\s*:")


def _blocks(src: str) -> Iterator[tuple[str, str]]:
    for match in _CONTROL.finditer(src):
        depth, i = 0, match.end() - 1
        while i < len(src):
            if src[i] == "{":
                depth += 1
            elif src[i] == "}":
                depth -= 1
                if depth == 0:
                    break
            i += 1
        yield match.group(2), src[match.start() : i + 1]


def _grow_problems(path: pathlib.Path) -> list[str]:
    problems = []
    for kind, block in _blocks(_code(path)):
        # Only the control's own lines, not its children's.
        own = "\n".join(
            line for line in block.splitlines() if not re.search(r"^\s*\w+\s*\{", line)
        )
        if kind == "Label" or not _GROWS.search(own):
            continue
        name = re.search(r'objectName\s*:\s*"([^"]+)"', block)
        label = name.group(1) if name else block.splitlines()[0].strip()
        if not _LIMIT.search(own):
            problems.append(f"{path.name}: {label}: no width limit")
    return problems


def test_no_button_or_drop_down_text_grows_without_a_limit() -> None:
    problems = [p for path in _QML for p in _grow_problems(path)]
    assert not problems, problems


def test_the_user_named_texts_cut_with_dots_and_a_tool_tip() -> None:
    for name, needles in (
        (
            "LibraryPageActive.qml",
            ('objectName: "libraryEdits_replace"', "Layout.fillWidth: true",
             "contentItem.truncated", "ToolTip.text: text"),
        ),
        (
            "SensitivityBottomBar.qml",
            ('objectName: "sensitivityRemove"', "Layout.maximumWidth: Style.dp(300)",
             "width < implicitWidth", "ToolTip.text: text"),
        ),
        (
            "SensitivityHeader.qml",
            ('objectName: "sensitivityAxisName"', "Layout.maximumWidth: Math.max",
             "elide: Text.ElideRight", "truncated", "ToolTip.text: text"),
        ),
    ):
        src = (_ROOT / "qml" / name).read_text(encoding="utf-8")
        for needle in needles:
            assert needle in src, f"{name}: {needle}"
