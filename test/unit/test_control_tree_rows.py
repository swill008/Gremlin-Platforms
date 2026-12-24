"""The control rows after the tree editor (16 S115, S124-S126, S132-S138).

ControlTree.qml, control_menu.js and the four list pages no longer open or
list an action tree: a row click only selects, a double-click, Enter or
Ctrl+E opens the Binding Flow Editor, the right-click menu follows S132 and
holds no Add Action, and a row's small paths come from the `paths` role.
Static checks on the QML text (the rows are drawn by the built program; the
parity test test/parity_ui/test_binding_rows.py drives them there).

Spec: 16 S115, S124, S125, S126, S132, S133, S134, S136, S137.
"""

import pathlib
import re

import pytest

QML = pathlib.Path(__file__).resolve().parents[2] / "qml"
THEME = pathlib.Path(__file__).resolve().parents[2] / "theme" / "Gremlin" / "Menus"
PAGES = ["DeviceBindingsPage.qml", "LogicalPage.qml", "KeyboardPage.qml", "OscPage.qml"]
PAGE_KEYS = {"DeviceBindingsPage.qml": "bindings", "LogicalPage.qml": "logical",
             "KeyboardPage.qml": "keyboard", "OscPage.qml": "osc"}


def _text(name: str) -> str:
    return (QML / name).read_text(encoding="utf-8")


# --- the tree has no action rows, no arrow for them, no pane signals ------------


@pytest.mark.parametrize(
    "gone",
    ["actionClicked", "actionMenu", "parentClicked", ".action.open", "_cantSend",
     "cantSendMark", "bindingTargets", "sequenceIndex", 'rowKind === "child"'],
)
def test_control_tree_has_no_action_rows(gone: str) -> None:
    # Fails today: the tree has child rows, the pane signals and the ⚠ mark.
    assert gone not in _text("ControlTree.qml")


def test_control_tree_opens_on_double_click_and_enter() -> None:
    text = _text("ControlTree.qml")
    assert "signal openRequested(string key)" in text
    assert "onDoubleClicked" in text
    assert "Qt.Key_Return" in text and "Qt.Key_Enter" in text
    assert "firstPickedKey" in text


def test_control_tree_reads_the_paths_role() -> None:
    text = _text("ControlTree.qml")
    assert "BindingPathLine" in text
    assert "routesOf" in text
    assert "more bindings" in text


def test_a_remaining_caret_is_named() -> None:
    # Group, feedback and writer carets stay; the test drives them by name.
    assert 'objectName: "rowCaret"' in _text("ControlTree.qml")


def test_control_tree_stays_under_the_size_limit() -> None:
    assert len(_text("ControlTree.qml").splitlines()) < 1300


# --- the menu: S132's order, no Add Action, Insert as a submenu -----------------


@pytest.mark.parametrize(
    "gone",
    ["addAction", ".action.open", ".action.delete", "actionMenu(", "actionOpen",
     "o.rowTitle", "afterRow"],
)
def test_control_menu_has_no_add_action_or_action_rows(gone: str) -> None:
    assert gone not in _text("control_menu.js")


def test_control_menu_rows_run_declared_actions() -> None:
    text = _text("control_menu.js")
    assert '".row.editInFlow"' in text
    assert '".row.insertItem"' in text
    assert '"Ctrl+E"' in text


def test_the_row_menu_order_is_s132s() -> None:
    text = _text("control_menu.js")
    body = text[text.index("function standardMenu"):]
    order = [
        "Edit in Flow Editor", "Insert.insertRow", '"Rename"', '"Clear Name"',
        '"History"', '"Find uses…"', "quickBeforeHistory", "quickEnd",
        '"Appearance…"', "rowItems",
    ]
    at = [body.index(word) for word in order]
    assert at == sorted(at), dict(zip(order, at))


def test_insert_is_a_submenu_of_the_offered_kinds() -> None:
    insert = _text("control_menu_insert.js")
    assert "insertKinds(" in insert
    assert "M.submenu(" in insert
    assert ".row.insertItem" in insert
    model = (THEME / "menu_model.js").read_text(encoding="utf-8")
    assert "function submenu(" in model
    assert 'kind: "submenu"' in model
    assert 'type: "sub"' in (THEME / "ContextMenu.qml").read_text(encoding="utf-8")


# --- the four pages: no pane, Ctrl+E, the open signal ----------------------------


@pytest.mark.parametrize("page", PAGES)
def test_page_has_no_pane_or_action_menu(page: str) -> None:
    text = _text(page)
    for word in ["ActionPane", "actionPane", "_pane", "onActionMenu", "onActionClicked",
                 "onParentClicked", "_actionMenu", "actionOpen", "paneKey", "paneDirty",
                 "closeActionPanes", "addAction", "deleteActionAsked"]:
        assert word not in text, word


@pytest.mark.parametrize("page", PAGES)
def test_page_opens_the_editor_from_the_tree_and_ctrl_e(page: str) -> None:
    text = _text(page)
    key = PAGE_KEYS[page]
    assert f'onOpenRequested: (key) => ControlMenu.openRow(_root, "{key}", key)' in text
    assert 'sequences: ["Ctrl+E"]' in text
    assert "_tree.firstPickedKey" in text
    # Ctrl+E also works while the profile runs (S147): the Shortcut is not
    # gated on the lock.
    at = text.index('sequences: ["Ctrl+E"]')
    shortcut = text[at - 120:at + 200]
    assert "editorLocked" not in shortcut


def test_find_bar_no_longer_waits_for_a_pane() -> None:
    text = _text("ControlFindBar.qml")
    assert "paneOpen" not in text
    assert "action editor" not in text


# --- the OSC feedback editor is a window on the page ------------------------------


def test_feedback_editor_is_a_dialog_on_the_osc_page() -> None:
    form = _text("OscFeedbackForm.qml")
    assert "OscFeedbackEditor" in form
    for call in ("commitFeedback", "discardFeedback", "endFeedback"):
        assert call in form
    page = _text("OscPage.qml")
    assert "OscFeedbackForm {" in page
    assert "_feedbackForm.openFor(" in page


# --- the new pieces ----------------------------------------------------------------


def test_new_pieces_exist_and_are_wired() -> None:
    pieces = ["BindingPathLine.qml", "BindingHoverPicture.qml", "OscFeedbackForm.qml"]
    for name in pieces:
        assert (QML / name).exists(), name
    assert re.search(
        r"Double-click the row or press Enter to open it in the Binding Flow Editor\.",
        _text("BindingHoverPicture.qml"),
    )
    assert "BindingHoverPicture {" in _text("ControlTree.qml")



# --- the review's fixes ------------------------------------------------------------


def test_several_rows_open_and_insert_on_the_first_picked() -> None:
    # S137: fails on the first build, where Edit in Flow Editor ran on the
    # right-clicked row and Insert was left out when several rows were picked.
    text = _text("control_menu.js")
    body = text[text.index("function standardMenu"):]
    assert "firstPickedKey" in body
    assert 'key + ".row.editInFlow", "Edit in Flow Editor", undefined,' in body
    edit = body[body.index('".row.editInFlow"'):][:200]
    assert "firstArgs" in edit
    assert "if (!many && o.tree)" not in body
    assert "Insert.insertRow(page, o.tree, L, key, firstKey)" in body


def test_a_group_heading_still_folds_on_a_double_click() -> None:
    # S136: fails on the first build, where onDoubleClicked ignored a group.
    text = _text("ControlTree.qml")
    handler = text[text.index("onDoubleClicked"):][:700]
    assert 'rowKind === "group"' in handler
    assert "toggleGroup(groupKey)" in handler
    assert "_overOwnWidget(mouse)" in handler


def test_the_feedback_editor_exists_only_while_its_window_is_open() -> None:
    # Fails on the first build, where the editor lived inside the closed popup
    # and its action stayed in the action list.
    form = _text("OscFeedbackForm.qml")
    assert "Loader {" in form
    assert "active: _root.opened" in form


def test_a_strip_that_does_not_fit_ends_in_an_ellipsis() -> None:
    # 05 S142: fails on the first build, which only clipped.
    text = _text("BindingPathLine.qml")
    assert 'objectName: "pathMore"' in text


def test_appearance_uses_glossary_words_and_hides_what_acts_on_nothing() -> None:
    panel = _text("ListAppearancePanel.qml")
    assert "output rows" not in panel.lower()
    assert "Show rows under an input" in panel
    assert "hasRowsUnderInput" in panel
    for page in ("DeviceBindingsPage.qml", "KeyboardPage.qml"):
        assert "hasRowsUnderInput: false" in _text(page), page


def test_the_form_declares_the_ids_the_addendum_names() -> None:
    # 2.11 Q3: OK and Cancel are osc.feedbackEditor.ok / .cancel (13 S166), not a
    # second family of ids. Fails on the first build (osc.feedbackForm.*).
    form = _text("OscFeedbackForm.qml")
    assert "osc.feedbackEditor.ok" in form
    assert "osc.feedbackEditor.cancel" in form
    assert "osc.feedbackForm.ok" not in form


def test_the_device_bindings_menu_offers_delete_only_with_a_binding() -> None:
    # W2-SYNC: canDelete stays ("this control has a binding in the shown mode");
    # Delete actions... is not offered on a control with nothing to delete.
    # Fails on the sync build, which dropped the call.
    assert "!st.many && _layout.canDelete(_menuKey)" in _text("DeviceBindingsPage.qml")


def test_the_editor_answer_is_an_object_not_json_text() -> None:
    # Main.openBindingFlowEditor answers "" or the object {error, code}; a
    # refusal is thrown with its code. Fails on the sync build, which parsed it.
    text = (QML / "control_menu.js").read_text(encoding="utf-8-sig")
    body = text[text.index("function openInFlow") : text.index("function openRow")]
    assert "JSON.parse(back)" not in body
    assert "typeof back === \"object\"" in body
    assert "_C().fail(String(back.code" in body


def test_the_insert_converter_is_shared_with_the_canvas_menu() -> None:
    # FlowCanvasMenu calls InsertMenu.submenu(kinds, item, opts); the row menu
    # ends in the same call. Fails on the sync build, which had no submenu().
    text = (QML / "control_menu_insert.js").read_text(encoding="utf-8")
    assert "function submenu(kinds, item, opts)" in text
    assert "return submenu(kinds, item)" in text
    assert "M.submenu(\"Insert\", (k.quick || []).map(item), sections, opts)" in text


def test_the_feedback_form_takes_one_step_and_is_not_gated_on_the_run() -> None:
    # 09 S198, S155: OK is one commitFeedback (one page step) and the form's
    # actions depend on the form being open only, so they work while it runs.
    form = _text("OscFeedbackForm.qml")
    accept = form[form.index("function accept()") : form.index("function cancel()")]
    assert accept.count("commitFeedback()") == 1
    assert "editorLocked" not in form
    assert form.count("enabled: function() { return opened }") == 2
