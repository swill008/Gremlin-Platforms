"""The four list pages stay alike (05 S125, 01 S58a; user decision PS1 (b);
to-do 91, Method B: shared parts the pages use).

Device Bindings, Logical Device, Keyboard and OSC share one shape through
two shared parts, each written once (the pane part went with the tree editor,
16 S88-S91):
- the Appearance toggle lives in PageAppearance.qml, which each page uses;
- the right-click menu comes from ControlMenu.standardMenu (control_menu.js),
  which gives every page an "Appearance…" quick row.
"""

import pathlib
import re

import pytest

QML = pathlib.Path(__file__).resolve().parents[2] / "qml"
PAGES = ["DeviceBindingsPage.qml", "LogicalPage.qml", "KeyboardPage.qml", "OscPage.qml"]
PANE_FUNCTIONS = [
    "requestLeave", "closePaneNow", "savePane",
    "hasUnsaved", "paneHasChanges", "closeActionPane",
]


def _source(page: str) -> str:
    return (QML / page).read_text(encoding="utf-8")


def _function_body(text: str, name: str) -> str:
    """The body of a top-level `function name(...) { ... }`, by brace count."""
    match = re.search(r"function\s+" + name + r"\s*\([^)]*\)\s*\{", text)
    assert match, f"no function {name}"
    depth = 1
    i = match.end()
    while depth:
        depth += {"{": 1, "}": -1}.get(text[i], 0)
        i += 1
    return text[match.end():i - 1]


# --- the menu: ControlMenu.standardMenu --------------------------------------


@pytest.mark.parametrize("page", PAGES)
def test_menu_comes_from_the_standard_menu(page: str) -> None:
    text = _source(page)
    assert 'import "control_menu.js" as ControlMenu' in text
    # The page's right-click menu builder is the first `build: _root.<name>`.
    builder = re.search(r"build:\s*_root\.(\w+)", text)
    assert builder, "no menu builder"
    body = _function_body(text, builder.group(1))
    assert "ControlMenu.standardMenu(_root," in body
    # No page builds its own Appearance… row any more.
    assert '"Appearance…"' not in body


def test_standard_menu_has_appearance_row() -> None:
    body = _function_body(_source("control_menu.js"), "standardMenu")
    row = r"quick\.push\(_row\(page, key \+ \"\.appearance\", \"Appearance…\""
    assert re.search(row, body)


# --- the Appearance: PageAppearance ------------------------------------------


@pytest.mark.parametrize("page", PAGES)
def test_page_uses_page_appearance(page: str) -> None:
    text = _source(page)
    part = text[text.index("PageAppearance {"):]
    part = part[: part.index("}")]
    assert "id: _appear" in part
    assert "pageKey:" in part and "buttonName:" in part
    # The panel comes only through the shared part.
    assert "ListAppearancePanel {" not in text
    assert "property Component pageBar: Component" not in text
    assert "setDisplayPanelOpen" not in text
    close = _function_body(text, "requestCloseDisplay")
    assert "_appear.requestCloseDisplay()" in close
    assert "_appear.toggleAppearance()" in _function_body(text, "toggleAppearance")


def test_toggle_appearance_goes_through_request_close_display() -> None:
    text = _source("PageAppearance.qml")
    assert re.match(r"(?s).*^ListAppearancePanel \{", text, re.M)
    assert "requestClose()" in _function_body(text, "requestCloseDisplay")
    toggle = _function_body(text, "toggleAppearance")
    assert "requestCloseDisplay()" in toggle
    assert "requestClose(" not in toggle.replace("requestCloseDisplay(", "")


# --- no pane: the tree editor is gone ------------------------------------------
#
# 16 S88-S91, S115, S116 (stage 1): a row opens nothing in the page; boxes are
# edited in the Binding Flow Editor window. ActionPane.qml and the pages'
# `actionPane` alias and pane/leave functions go with the tree editor
# (qml/ActionPane.qml is deleted by REMOVE). These fail today: every page still
# has the alias and ActionPane.qml still holds the functions.


@pytest.mark.parametrize("page", PAGES)
def test_page_has_no_action_pane(page: str) -> None:
    text = _source(page)
    assert "actionPane" not in text
    assert "ActionPane" not in text
    assert "_pane" not in re.findall(r"\bid:\s*(\w+)", text)


@pytest.mark.parametrize("page", PAGES)
@pytest.mark.parametrize("name", PANE_FUNCTIONS)
def test_pane_functions_not_in_page(page: str, name: str) -> None:
    assert not re.search(r"function\s+" + name + r"\s*\(", _source(page))


def test_action_pane_is_gone() -> None:
    assert not (QML / "ActionPane.qml").exists()
    for name in ("ActionNode", "RootActionNode", "ActionSelector", "ActionDragDropArea"):
        assert not (QML / f"{name}.qml").exists(), name


# --- the row drop: an Action Library item on a row runs the page's Insert ------


_PAGE_KEYS = {
    "DeviceBindingsPage.qml": "bindings",
    "LogicalPage.qml": "logical",
    "KeyboardPage.qml": "keyboard",
    "OscPage.qml": "osc",
}


@pytest.mark.parametrize("page", PAGES)
def test_a_library_item_dropped_on_a_row_runs_the_pages_insert(page: str) -> None:
    """16 S145, S207 (contract D 3.8): the tree's libraryItemDropped (RowLibraryDrop) runs
    the page's own declared <page>.row.insertItem {row, item}, through the path its menu
    rows use (ControlMenu.dropItem -> Commands.runOwn). Fails on the base: no page answers
    the signal."""
    key = _PAGE_KEYS[page]
    line = (
        f'onLibraryItemDropped: (key, item) => ControlMenu.dropItem(_root, "{key}", key, item)'
    )
    assert _source(page).count(line) == 1, line
    body = _function_body(_source("control_menu.js"), "dropItem")
    assert '_C().runOwn(page._actionOwner, key + ".row.insertItem"' in body
