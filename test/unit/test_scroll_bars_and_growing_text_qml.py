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
# Any policy that is not plainly AlwaysOn or AlwaysOff decides for itself (a condition,
# a property, a call, a binding): the old words stay as well.
_BAR_HIDERS = re.compile(
    r"\bAsNeeded\b|scrollbarAlwaysVisible|policy\s*:[^\n]*[+]\s*1\b"
    r"|policy\s*:[^\n{}]*\?|policy\s*:[^\n]*\n\s*\?"
    r"|policy\s*:(?!\s*(?:T\.)?ScrollBar\.(?:AlwaysOn|AlwaysOff)[ \t]*(?:$|\}|;))",
    re.M,
)


# Exact-compare policies that re-decide the style's rule with a condition and agree with
# it (the style already shows the bar when size < 1): per file, a ratchet like the one
# below. Not fixed yet; none may be added, and a removed one lowers its count.
_OWN_POLICY_KNOWN = {
    "qml/ControlTree.qml": 1,
    "qml/DialogDeviceInformation.qml": 1,
    "qml/MessageLine.qml": 1,
    "qml/RigPropsPanel.qml": 1,
    "theme/Gremlin/Menus/ContextMenu.qml": 2,
}


def test_no_list_asks_for_the_bar_only_as_needed() -> None:
    found: dict[str, int] = {}
    for path in _QML + sorted((_ROOT / "theme").glob("**/*.qml")):
        name = path.relative_to(_ROOT).as_posix()
        for m in _BAR_HIDERS.finditer(_code(path)):
            found[name] = found.get(name, 0) + 1
            if found[name] > _OWN_POLICY_KNOWN.get(name, 0):
                raise AssertionError(
                    f"{name}: a list hides the bar until used, or decides its own "
                    f"policy: {m.group(0).strip()[:60]}"
                )
    stale = {n: c for n, c in _OWN_POLICY_KNOWN.items() if found.get(n, 0) < c}
    assert not stale, f"fixed: lower these counts in _OWN_POLICY_KNOWN: {stale}"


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
    # A policy that is neither of the two fixed words decides for itself (GF-5).
    assert _BAR_HIDERS.search("policy: root.barPolicy")
    assert _BAR_HIDERS.search("policy: f()")
    assert _BAR_HIDERS.search("policy: Qt.binding(function() { return 1 })")
    assert _BAR_HIDERS.search("policy: x + 2")
    assert not _BAR_HIDERS.search("policy: ScrollBar.AlwaysOn }")
    assert not _BAR_HIDERS.search("policy: ScrollBar.AlwaysOn\n other: 1")
    # Any policy that decides for itself (a condition) is caught, whatever it tests.
    assert _BAR_HIDERS.search(
        "ScrollBar.vertical.policy: _content.implicitHeight > _scroll.availableHeight\n"
        " ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff"
    )
    assert _BAR_HIDERS.search(
        "policy: a.b > a.c ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff"
    )


# ---- growing text ----------------------------------------------------------------

# Every button-like, check, switch, drop-down and label type: the program's own wrappers
# (DangerButton, TooltipComboBox, LabelValueComboBox ...) end in the same words.
_CONTROL = re.compile(
    r"^(\s*)(\w*(?:Button|CheckBox|ComboBox|Switch|Label)|Label)\s*\{", re.M
)
# A text, a drop-down's shown text or its model that is not a plain literal AND holds a
# name, a title or a list (anything called ...name / ...title, or built with .join( or
# .map(, or taken from a delegate's modelData): it can grow without end, so it needs a
# limit. A literal (a quoted string, qsTr of one, a number) never grows past what was
# written.
_LITERAL = re.compile(
    r'^\s*(?:qsTr\(\s*)?"(?:[^"\\]|\\.)*"\s*\)?\s*;?\s*$|^\s*-?[\d.]+\s*$|^\s*$'
)
# Fixed words that are not a quoted literal on their own: a choice of two literals, a
# count written beside a literal, or an icon name (all from a fixed set).
_FIXED = re.compile(
    r'^\s*[^"]*\?\s*"(?:[^"\\]|\\.)*"\s*:\s*"(?:[^"\\]|\\.)*"\s*;?\s*$'
    r'|^\s*[\w.]+\.length\s*\+\s*"(?:[^"\\]|\\.)*"\s*;?\s*$'
    r"|^\s*[\w.]*icons\??\.\w+\s*;?\s*$|^\s*iconName\s*;?\s*$"
)
_NAMING = re.compile(r"(?i)name|title|\.join\(|\.map\(|modelData|\blabel\b")
_TEXT_LINE = re.compile(r"^\s*(?:text|displayText|model)\s*:(.*)$", re.M)
# A real limit is a maximum width, or a width taken from the parent (a label's limit is
# its cut, below). A fill or a preferred width is no limit (a preferred width is only
# the starting size; a fill takes whatever the layout gives it), and neither is a bare
# "width: <anything>" (it may be the text's own size).
_LIMIT = re.compile(
    r"Layout\.maximumWidth|(?<![\w.])maximumWidth\b"
    r"|(?<![\w.])width\s*:\s*(parent\.|Math\.min)"
)
# A label's room may be the fill the layout gives it.
_FILL = re.compile(r"Layout\.fillWidth\s*:\s*true")
# A label has to cut or wrap its text, else it runs past its room.
_CUT = re.compile(r"\belide\s*:|\bwrapMode\s*:|\bmaximumLineCount\s*:")


def _blocks(src: str) -> Iterator[tuple[str, str, int]]:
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
        yield (
            match.group(2),
            src[match.start() : i + 1],
            src.count("\n", 0, match.start()) + 1,
        )


def _own_lines(block: str) -> str:
    # Only the control's own lines, not its children's: a line counts when it starts
    # directly inside the control's braces (a child's body is deeper).
    own, depth = [], 0
    for line in block.splitlines():
        if depth == 1:
            own.append(line)
        depth += line.count("{") - line.count("}")
    return "\n".join(own)


def _block_problems(kind: str, block: str, where: str, line: int = 0) -> list[str]:
    own = _own_lines(block)
    if not any(
        not _LITERAL.match(m.group(1))
        and not _FIXED.match(m.group(1))
        and _NAMING.search(m.group(1))
        for m in _TEXT_LINE.finditer(own)
    ):
        return []
    name = re.search(r'objectName\s*:\s*"([^"]+)"', block)
    label = name.group(1) if name else block.splitlines()[0].strip()
    problems = []
    if kind.endswith("Label"):
        # A cut with no width limit cuts nothing in a layout; a label may take its
        # limit from Layout.fillWidth (only a label: a fill is no limit for a button).
        if not _CUT.search(own):
            problems.append(f"{where}:{line}: {label}: no elide or wrap")
        elif not (_LIMIT.search(own) or _FILL.search(own)):
            problems.append(f"{where}:{line}: {label}: cut, but no width limit")
    elif not _LIMIT.search(own):
        problems.append(f"{where}:{line}: {label}: no width limit")
    return problems


def _grow_problems(path: pathlib.Path) -> list[str]:
    return [
        problem
        for kind, block, line in _blocks(_code(path))
        for problem in _block_problems(kind, block, path.name, line)
    ]


# Controls the strict check found when it was widened (T26, 2026-12-23; a label needs a
# cut and a width limit, fixed words are not counted: GF-4), not
# fixed yet, per file: a ratchet. A file may not get MORE of them; when one is fixed
# its count here must go down (the test fails on a stale number): the list only shrinks.
# ActionPane.qml and ActionSelector.qml are not listed: the tree editor's files are deleted
# (16 S124, S131, S150). The counts of ConditionAction, DualAxisDeadzoneAction,
# OptionActionSequenceOrdering, ControlTree, DeviceBindingsPage and LogicalPage move when
# the QML groups' changes are merged; the failing run prints "(known, now)" for each.
# Not this job's files (LiveLogTrace*, WindowLogFiles, the Save Diagnostics pieces) have
# their own fix jobs; their entries go when those land.
_KNOWN_UNFIXED = {
    "ActionPane.qml": 1,
    "ActionSelector.qml": 1,
    "ConditionAction.qml": 1,
    "ConfigGroup.qml": 1,
    "ConfigSection.qml": 1,
    "ControlTree.qml": 1,
    "DeviceBindingsPage.qml": 1,
    "DevicePackImportPage.qml": 1,
    "DevicePackWarnDialog.qml": 1,
    "DiagnosticsFileTree.qml": 2,
    "DiagnosticsPrivacyBox.qml": 3,
    "DialogAbout.qml": 1,
    "DialogConfigureModule.qml": 2,
    "DialogHelp.qml": 3,
    "DialogManageModes.qml": 2,
    "DialogOptions.qml": 2,
    "DialogResetDevices.qml": 2,
    "DialogSearch.qml": 1,
    "ErrorDialog.qml": 1,
    "InputViewerCard.qml": 2,
    "LabelValueComboBox.qml": 1,
    "LibraryBefore.qml": 1,
    "LibraryBindings.qml": 2,
    "LibraryCompare.qml": 1,
    "LibraryListPane.qml": 2,
    "LibraryPageActive.qml": 1,
    "LibraryPageCopy.qml": 1,
    "LibraryPageImport.qml": 1,
    "LibraryPageOutput.qml": 2,
    "LibraryPageSave.qml": 1,
    "LibraryPageSwap.qml": 1,
    "LibraryPageTidy.qml": 1,
    "ListAppearancePanel.qml": 2,
    "LogicalPage.qml": 1,
    "OptionActionSequenceOrdering.qml": 2,
    "OptionDeviceMapLibrary.qml": 1,
    "OptionHighlightSpeed.qml": 1,
    "OptionLogLevel.qml": 1,
    "OptionVoiceSettings.qml": 2,
    "OscAddDialog.qml": 2,
    "OscDiscoveryTab.qml": 1,
    "OscFeedbackSection.qml": 1,
    "OscImportDialog.qml": 2,
    "OscOutputTab.qml": 2,
    "OscSetupTabs.qml": 1,
    "OutputModuleView.qml": 3,
    "PrintExportWindow.qml": 1,
    "ProfileSettingsVJoy.qml": 1,
    "RigLayersPanel.qml": 3,
    "RigPropsPanel.qml": 3,
    "ScriptConfiguration.qml": 2,
    "ScriptManager.qml": 1,
    "SearchBox.qml": 1,
    "SearchResultRow.qml": 1,
    "SearchSidebar.qml": 1,
    "SendOscAction.qml": 1,
    "SensitivityCurveTools.qml": 1,
    "SensitivitySliderRow.qml": 1,
    "SensitivityStickReadouts.qml": 2,
    "SensitivityWindowGraph.qml": 1,
    "SidePanel.qml": 1,
    "StatusDoneDialog.qml": 1,
    "StatusPane.qml": 1,
    "WhatsNewBanner.qml": 1,
    "WindowDrivers.qml": 4,
    "WindowScreenSaverMode.qml": 6,
    "WindowWhatsNew.qml": 1,
    "XboxPadCard.qml": 2,
    # theme/ and plugins/ joined the scan 2026-12-23 (job 32 part T, T-6); keyed by their
    # path from the repo root. Listed, not fixed (D-GROWTH-WHEN-TOUCHED: a growth place is
    # fixed when its window is next changed).
    "theme/Gremlin/Menus/ContextMenu.qml": 2,
    "plugins/elite-dangerous/ui/CommandList.qml": 1,
    "plugins/elite-dangerous/ui/CompareView.qml": 1,
    "plugins/elite-dangerous/ui/ConflictsView.qml": 2,
    "plugins/elite-dangerous/ui/HardwareSection.qml": 4,
    "plugins/elite-dangerous/ui/KeybindsBar.qml": 1,
    "plugins/elite-dangerous/ui/KeybindsProperties.qml": 1,
    "plugins/elite-dangerous/ui/SnapshotList.qml": 1,
    "plugins/example/ui/Main.qml": 1,
}


# The growth scan covers every QML place the program loads from: qml/, action_plugins/,
# theme/ and plugins/.
_GROW_QML = (
    _QML
    + sorted((_ROOT / "theme").glob("**/*.qml"))
    + sorted((_ROOT / "plugins").glob("**/*.qml"))
)


def _grow_key(path: pathlib.Path) -> str:
    # qml/ and action_plugins/ files are listed by name; theme/ and plugins/ by path.
    rel = path.relative_to(_ROOT).as_posix()
    return rel if rel.startswith(("theme/", "plugins/")) else path.name


def test_no_button_or_drop_down_text_grows_without_a_limit() -> None:
    found: dict[str, list[str]] = {}
    for path in _GROW_QML:
        if problems := _grow_problems(path):
            found[_grow_key(path)] = problems
    worse = {
        name: probs
        for name, probs in found.items()
        if len(probs) > _KNOWN_UNFIXED.get(name, 0)
    }
    assert not worse, f"text that can grow without a limit: {worse}"
    stale = {
        name: (known, len(found.get(name, [])))
        for name, known in _KNOWN_UNFIXED.items()
        if len(found.get(name, [])) < known
    }
    assert not stale, (
        f"fixed: lower these counts in _KNOWN_UNFIXED (known, now): {stale}"
    )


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


# Every scrolling view (a flick area or a list/grid/table/tree view) declares a bar, or
# does not scroll by itself (09 S195). A ratchet for the future: none known today.
_VIEW = re.compile(r"^(\s*)(Flickable|ListView|GridView|TableView|TreeView)\s*\{", re.M)
_BAR_OR_NO_SCROLL = re.compile(
    r"\bScrollBar\b|\binteractive\s*:\s*false\b"
    r"|\b(?:implicitHeight|Layout\.preferredHeight|preferredHeight)\s*:\s*contentHeight\b"
)
_NO_BAR_KNOWN: dict[str, int] = {}


def _views_without_a_bar(src: str) -> list[tuple[str, int]]:
    out = []
    for match in _VIEW.finditer(src):
        depth, i = 0, match.end() - 1
        while i < len(src):
            if src[i] == "{":
                depth += 1
            elif src[i] == "}":
                depth -= 1
                if depth == 0:
                    break
            i += 1
        if not _BAR_OR_NO_SCROLL.search(src[match.start() : i + 1]):
            out.append((match.group(2), src.count("\n", 0, match.start()) + 1))
    return out


def test_every_scrolling_view_declares_a_bar() -> None:
    found: dict[str, int] = {}
    for path in _QML + sorted((_ROOT / "theme").glob("**/*.qml")):
        if hits := _views_without_a_bar(_code(path)):
            found[path.relative_to(_ROOT).as_posix()] = len(hits)
    worse = {n: c for n, c in found.items() if c > _NO_BAR_KNOWN.get(n, 0)}
    assert not worse, f"a scrolling view with no scroll bar: {worse}"
    stale = {n: c for n, c in _NO_BAR_KNOWN.items() if found.get(n, 0) < c}
    assert not stale, f"fixed: lower these counts in _NO_BAR_KNOWN: {stale}"


def test_the_scrolling_view_matcher_sees_a_missing_bar() -> None:
    assert _views_without_a_bar("ListView {\n model: 3\n}") == [("ListView", 1)]
    assert not _views_without_a_bar("ListView {\n ScrollBar.vertical: ScrollBar {}\n}")
    assert not _views_without_a_bar("Flickable {\n interactive: false\n}")
    assert not _views_without_a_bar("ListView {\n implicitHeight: contentHeight\n}")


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


def test_the_growth_check_catches_every_shape_it_missed_before() -> None:
    # The original bug: the label holds only the name, with no literal before it.
    assert _block_problems("Label", "Label {\n text: win._axisName\n}", "x")
    assert _block_problems("Label", "Label {\n text: modelData.name\n}", "x")
    # An elide with no width limit cuts nothing in a layout (GF-4).
    assert _block_problems(
        "Label", "Label {\n text: win._axisName\n elide: Text.ElideRight\n}", "x"
    )
    assert not _block_problems(
        "Label",
        "Label {\n text: win._axisName\n elide: Text.ElideRight\n"
        " Layout.fillWidth: true\n}",
        "x",
    )
    # Fixed words: a choice of two literals, a count beside a literal, an icon name.
    assert not _block_problems("Label", 'Label {\n text: _a ? "On" : "Off"\n}', "x")
    assert not _block_problems(
        "Label", 'Label {\n text: _name.length + " / 40"\n}', "x"
    )
    assert not _block_problems("Button", "Button {\n text: bsi.icons.rename\n}", "x")
    assert not _block_problems("Button", "Button {\n text: iconName\n}", "x")
    assert _block_problems("Label", 'Label {\n text: _a ? _name : "Off"\n}', "x")
    assert _block_problems("Label", "Label {\n text: _row.title\n}", "x")
    assert _block_problems("Label", "Label {\n text: _row.title\n}", "x")
    assert _block_problems("ComboBox", "ComboBox {\n model: names\n}", "x")
    # Other control types: the program's own buttons, a switch, a tool button.
    assert _block_problems(
        "DangerButton", "DangerButton {\n text: win._axisName\n}", "x"
    )
    assert _block_problems("Switch", "Switch {\n text: row.title\n}", "x")
    assert _block_problems("ToolButton", "ToolButton {\n text: modelData.name\n}", "x")
    assert [
        k for k, _, _ in _blocks("DangerButton {\n}\nSwitch {\n}\nTooltipComboBox {\n}")
    ] == [
        "DangerButton",
        "Switch",
        "TooltipComboBox",
    ]
    # A fill or a preferred width is no limit; a maximum, an elide or a wrap is.
    combo = "ComboBox {\n model: names\n %s\n}"
    assert _block_problems("ComboBox", combo % "Layout.fillWidth: true", "x")
    assert _block_problems("ComboBox", combo % "Layout.preferredWidth: 200", "x")
    assert not _block_problems("ComboBox", combo % "Layout.maximumWidth: 200", "x")
    label = "Label {\n text: win._axisName\n %s\n}"
    assert _block_problems("Label", label % "Layout.fillWidth: true", "x")
    # A label needs the cut AND a limit (a maximum, or its fill).
    assert _block_problems("Label", label % "elide: Text.ElideRight", "x")
    assert _block_problems("Label", label % "wrapMode: Text.WordWrap", "x")
    cut_limit = "elide: Text.ElideRight\n Layout.maximumWidth: 100"
    assert not _block_problems("Label", label % cut_limit, "x")
    cut_fill = "wrapMode: Text.WordWrap\n Layout.fillWidth: true"
    assert not _block_problems("Label", label % cut_fill, "x")
    # A literal text never grows.
    assert not _block_problems("Label", 'Label {\n text: "Save"\n}', "x")
    assert not _block_problems("Button", 'Button {\n text: qsTr("Close")\n}', "x")


def test_a_childs_limit_is_not_the_controls_limit() -> None:
    # The maximum belongs to the child Item, not to the label that holds the name.
    block = "Label {\n text: win._axisName\n Item {\n  Layout.maximumWidth: 100\n }\n}"
    assert _block_problems("Label", block, "x")
    outer = "ComboBox {\n model: names\n delegate: Item {\n  width: parent.width\n }\n}"
    assert _block_problems("ComboBox", outer, "x")
