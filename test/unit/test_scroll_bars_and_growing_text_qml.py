# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Two program-wide QML rules, read from the source (09 S195, S196; tour T8, T26).

* A list with more to scroll always shows its scroll bar. That is the style's
  default (theme/GremlinStyle/ScrollBar.qml), so no list may ask for "as needed" and
  the style may not wait for use ("active") before showing the bar.
* A button, radio button, label or drop-down whose text holds a user's name or a list
  never grows past its space: it has a real width limit (a maximum, or the room it is
  given), and a label also cuts or wraps. The named controls keep their tool tip.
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


# A policy that waits for use (as needed, by name or alias) or that re-decides the
# style's rule with its own size test and a pixel of slack ("... height + 1").
_BAR_HIDERS = re.compile(
    r"\bAsNeeded\b|scrollbarAlwaysVisible|policy\s*:[^\n]*[+]\s*1\b"
)


def test_no_list_asks_for_the_bar_only_as_needed() -> None:
    found = [
        f"{path.relative_to(_ROOT).as_posix()}: {m.group(0).strip()[:60]}"
        for path in _QML + sorted((_ROOT / "theme").glob("**/*.qml"))
        for m in _BAR_HIDERS.finditer(_code(path))
    ]
    assert not found, f"lists that hide the bar until it is used: {found}"


def test_the_scrolling_views_name_no_bar_policy_with_a_pixel_of_slack() -> None:
    # The matcher itself: the old shapes are caught, the style default is not.
    assert _BAR_HIDERS.search("policy: ScrollBar.AsNeeded")
    assert _BAR_HIDERS.search(
        "ScrollBar { policy: a.contentHeight > a.height + 1 ? 1 : 2 }"
    )
    assert _BAR_HIDERS.search(
        "ScrollBar {\n policy: a.contentHeight > a.height + 1\n ? ScrollBar.AlwaysOn"
        " : ScrollBar.AlwaysOff\n}"
    )
    assert not _BAR_HIDERS.search("ScrollBar.vertical: ScrollBar {}")
    assert not _BAR_HIDERS.search("policy: ScrollBar.AlwaysOff")


# ---- growing text ----------------------------------------------------------------

_CONTROL = re.compile(r"^(\s*)(Button|RadioButton|CheckBox|ComboBox|Label)\s*\{", re.M)
# A text, a drop-down's shown text or its model built from something the user names
# or from a list.
_GROWS = re.compile(
    r"^\s*(text|displayText|model)\s*:.*(\.join\(|\"\s*\+\s*\(?\s*"
    r"(win|_page|_model|root|modelData)\b|\.map\()",
    re.M,
)
# A real limit: a maximum, the room the layout gives, or a width taken from the
# parent. A bare "width: <anything>" is no limit (it may be the text's own size).
_LIMIT = re.compile(
    r"Layout\.(maximum|preferred)Width|(?<![\w.])maximumWidth\b"
    r"|Layout\.fillWidth\s*:\s*true"
    r"|(?<![\w.])width\s*:\s*(parent\.|Math\.min)"
)
# A label also has to cut or wrap its text, else it runs past the limit.
_CUT = re.compile(r"\belide\s*:|\bwrapMode\s*:|\bmaximumLineCount\s*:")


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


def _own_lines(block: str) -> str:
    # Only the control's own lines, not its children's.
    return "\n".join(
        line for line in block.splitlines() if not re.search(r"^\s*\w+\s*\{", line)
    )


def _block_problems(kind: str, block: str, where: str) -> list[str]:
    own = _own_lines(block)
    if not _GROWS.search(own):
        return []
    name = re.search(r'objectName\s*:\s*"([^"]+)"', block)
    label = name.group(1) if name else block.splitlines()[0].strip()
    problems = []
    if not _LIMIT.search(own):
        problems.append(f"{where}: {label}: no width limit")
    elif kind == "Label" and not _CUT.search(own):
        problems.append(f"{where}: {label}: a label with a limit but no elide or wrap")
    return problems


def _grow_problems(path: pathlib.Path) -> list[str]:
    return [
        problem
        for kind, block in _blocks(_code(path))
        for problem in _block_problems(kind, block, path.name)
    ]


def test_no_button_or_drop_down_text_grows_without_a_limit() -> None:
    problems = [p for path in _QML for p in _grow_problems(path)]
    assert not problems, problems


def test_the_user_named_texts_cut_with_dots_and_a_tool_tip() -> None:
    for name, needles in (
        (
            "LibraryPageActive.qml",
            (
                'objectName: "libraryEdits_replace"',
                "Layout.fillWidth: true",
                "contentItem.truncated",
                "ToolTip.text: text",
            ),
        ),
        (
            "LibraryBefore.qml",
            (
                'objectName: "libraryBeforeOutput:"',
                "Layout.maximumWidth: Style.dp(360)",
                "elide: Text.ElideRight",
                "_outputShown.truncated",
                "ToolTip.text: displayText",
            ),
        ),
        (
            "SensitivityBottomBar.qml",
            (
                'objectName: "sensitivityRemove"',
                "Layout.maximumWidth: Style.dp(300)",
                "width < implicitWidth",
                "ToolTip.text: text",
            ),
        ),
        (
            "SensitivityHeader.qml",
            (
                'objectName: "sensitivityAxisName"',
                "Layout.maximumWidth: Math.max",
                "elide: Text.ElideRight",
                "truncated",
                "ToolTip.text: text",
            ),
        ),
    ):
        src = (_ROOT / "qml" / name).read_text(encoding="utf-8")
        for needle in needles:
            assert needle in src, f"{name}: {needle}"


def test_copy_title_is_cut_and_a_greyed_remove_has_its_tip() -> None:
    popup = (_ROOT / "qml" / "SensitivityCopyPopup.qml").read_text(encoding="utf-8")
    for needle in (
        "elide: Text.ElideRight",
        "Layout.maximumWidth",
        "truncated",
        "ToolTip.text: text",
    ):
        assert needle in popup, needle
    bar = (_ROOT / "qml" / "SensitivityBottomBar.qml").read_text(encoding="utf-8")
    assert re.search(r"DisabledReason\s*\{\s*target:\s*_removeButton", bar), (
        "a greyed Remove says why in a tool tip (a disabled control gets no hover)"
    )


_SCROLLING_VIEWS = (
    ("qml/tester/InputTester.qml", 4),
    ("qml/tester/LogsView.qml", 1),
    ("theme/Gremlin/Menus/CommandPalette.qml", 1),
    ("qml/DeviceMapChipsSide.qml", 1),
    ("qml/LogicalPage.qml", 1),
    ("qml/SearchBox.qml", 1),
)


def test_the_scrolling_views_have_the_shared_scroll_bar() -> None:
    for name, count in _SCROLLING_VIEWS:
        src = _code(_ROOT / name)
        bars = len(
            re.findall(
                r"ScrollBar\.(vertical|horizontal)\s*:\s*ScrollBar\s*\{\s*\}", src
            )
        )
        assert bars >= count, f"{name}: {bars} bars, wants {count}"


def test_the_growth_check_catches_the_old_shapes() -> None:
    # The axis-name title as it was: a label whose text holds the user's axis name.
    old_label = (
        'Label {\n objectName: "title"\n Layout.bottomMargin: 4\n'
        ' text: "Copy " + (win._axisName) + "\'s settings to:"\n}'
    )
    assert _block_problems("Label", old_label, "x"), "a label with no limit passes"
    # A limit that is only the text's own size is no limit.
    own_width = old_label.replace("Layout.bottomMargin: 4", "width: implicitWidth")
    assert _block_problems("Label", own_width, "x")
    # A limit with no cut: still runs past it.
    no_cut = old_label.replace("Layout.bottomMargin: 4", "Layout.maximumWidth: 200")
    assert _block_problems("Label", no_cut, "x")
    cut = no_cut.replace(" text:", " elide: Text.ElideRight\n text:")
    assert not _block_problems("Label", cut, "x")
    # A drop-down's shown text and model count too.
    combo = 'ComboBox {\n displayText: names.join(", ")\n}'
    assert _block_problems("ComboBox", combo, "x")
    model = "ComboBox {\n model: rows.map(r => r.name)\n}"
    assert _block_problems("ComboBox", model, "x")
