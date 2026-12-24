# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""No QML, JavaScript or Rust file names a thing that BINDING-FLOW stage 1
deleted (16 S124, S131, S150; 05 S17; the REMOVE block of the stage 1 contract,
3.4).

The tree editor and the Reference action are gone, with the action pane, the
nine QML files of the tree editor, the pane's two stored settings and the
lists of kinds the registry replaced. A reader left behind would not fail
until a person opened the screen (QML) or would fail to compile (Rust), so
this scan names every deleted thing and fails on the first file that still
says it.

What is scanned, comments masked (a comment may say what was removed):
- QML and JS (`.qml`, `.js`) under qml/, action_plugins/, theme/, plugins/ and
  test/qml/: the nine deleted component names, the pane words, and the lists in
  qml/action_kinds.js.
- Rust (`.rs`) under native/crates/: the pane words and the two stored keys, and
  the definitions of the lists that went (definitions only: a use of a deleted
  definition does not compile, and a plain `fn action_name` would match the
  real test `fn action_name_is_saved`).
- The deleted files do not exist.

Python files and claude/ are not scanned: the guards themselves, and docstring
examples such as the one in test_program_map_covers_files.py, quote the names.

`compatible_actions` is not here on purpose: contract 3.4 keeps it as the one
place the `action-priorities` option is applied, over `offered_for`.

Each pattern is also run on a planted line (it finds it) and on the look-alike
it must leave alone, so a pattern that goes blind or too wide fails here.
No Qt is needed.
"""

from __future__ import annotations

import re

import pytest

from test.unit import source_scan as scan

# The nine QML components of the tree editor (contract, REMOVE block). The word
# boundary keeps InputItemBindingModel and InputItemModel out.
COMPONENTS = (
    "ActionPane",
    "ActionNode",
    "RootActionNode",
    "ActionDragDropArea",
    "InputItemBinding",
    "InputItemBindingConfigurationHeader",
    "InputConfiguration",
    "ActionSelector",
    "TriggerMode",
)
# The pane's words (C5), and its two stored keys (C3).
PANE_WORDS = (
    "closeActionPane",
    "closeActionPanes",
    "actionPane",
    "paneUnits",
    "actionPaneWidth",
    "setActionPaneWidth",
    "closePaneAfterOk",
    "setClosePaneAfterOk",
    "paneHasChanges",
)
STORED_KEYS = ("close-pane-after-ok", "action-pane-width")

QML_FOLDERS = ("qml", "action_plugins", "theme", "plugins", "test/qml")

COMPONENT_WORDS = re.compile(r"\b(?:" + "|".join(COMPONENTS) + r")\b")
PANE_WORD_RE = re.compile(r"\b(?:" + "|".join(PANE_WORDS) + r")\b")
STORED_KEY_RE = re.compile(r"(?<![\w-])(?:" + "|".join(STORED_KEYS) + r")(?![\w-])")
# qml/action_kinds.js: the lists are read from the registry now (3.10).
KIND_LISTS_DEFINED = re.compile(r"^\s*var\s+(?:kinds|order|titles|internal)\b", re.M)
KIND_OF_DEFINED = re.compile(r"\bfunction\s+kindOf\b")
KIND_LISTS_USED = re.compile(r"\bActionKinds\.(?:kinds|order|titles|internal|kindOf)\b")
# Rust: the definitions of what the registry replaced (3.4).
RUST_DEFINITIONS = re.compile(
    r"\bfn\s+(?:action_name|children_of|leaf_actions|walk_actions|child_behavior)\s*[<(]"
    r"|\b(?:const|static)\s+KNOWN_TAGS\b"
    r"|\bmod\s+plugin_table\b"
)
STATEFUL_DEFINED = re.compile(r"\bconst\s+STATEFUL\b")

# Files that must not exist any more (stage 1 deleted them).
DELETED_FILES = (
    "native/crates/actions/src/plugin_table.rs",
    "native/crates/actions/src/reference.rs",
    "native/crates/actions/src/gmap_write/root.rs",
    "native/crates/core/src/action_tree.rs",
    "native/crates/core/src/action_tree",
    "action_plugins/reference",
) + tuple(f"qml/{name}.qml" for name in COMPONENTS)

ACTION_KINDS_JS = "qml/action_kinds.js"
SCREENS_RS = "native/crates/app/src/test_mode/screens.rs"


def _hits(pattern: re.Pattern[str], text: str) -> list[int]:
    return [scan.line_of(text, m.start()) for m in pattern.finditer(text)]


def _qml_files() -> list:
    found = []
    for folder in QML_FOLDERS:
        found.extend(scan.files(folder, ".qml", ".js"))
    return found


def _rust_files() -> list:
    return scan.files("native/crates", ".rs")


def _scan(paths: list, language: str, patterns: list[re.Pattern[str]]) -> list[str]:
    found = []
    for path in paths:
        masked = scan.mask_comments(scan.read(path), language)
        for pattern in patterns:
            for line in _hits(pattern, masked):
                found.append(f"{scan.rel(path)}:{line}: {pattern.pattern[:40]}")
    return found


# --- the real tree --------------------------------------------------------------


def test_no_qml_names_a_deleted_component_or_a_pane_word() -> None:
    # Fails today: ActionPane.qml and the nine components name each other, and the
    # four list pages and Helpers use the pane words. Passes once ROWS-QML, SHELL,
    # FORMS-QML and REMOVE (wave 2, wave 3 batch 13) have merged.
    found = _scan(_qml_files(), "js", [COMPONENT_WORDS, PANE_WORD_RE])
    assert not found, "QML names something stage 1 deleted:\n" + "\n".join(found[:40])


def test_action_kinds_js_keeps_no_list_of_kinds() -> None:
    # Fails today: qml/action_kinds.js:12-31 holds the kinds, order, titles and
    # internal lists and kindOf. Passes once FORMS-QML reads them from the registry.
    path = scan.ROOT / ACTION_KINDS_JS
    found = []
    if path.exists():
        masked = scan.mask_comments(scan.read(path), "js")
        found += [
            f"{ACTION_KINDS_JS}:{n}: list" for n in _hits(KIND_LISTS_DEFINED, masked)
        ]
        found += [
            f"{ACTION_KINDS_JS}:{n}: kindOf" for n in _hits(KIND_OF_DEFINED, masked)
        ]
    for other in _qml_files():
        masked = scan.mask_comments(scan.read(other), "js")
        found += [f"{scan.rel(other)}:{n}: use" for n in _hits(KIND_LISTS_USED, masked)]
    assert not found, "a list of kinds is left in QML:\n" + "\n".join(found[:40])


def test_no_rust_names_a_pane_word_or_a_stored_pane_key() -> None:
    # Fails today: window_placement_model.rs and window_placement/tests.rs hold the
    # four function names as strings, window_placement.rs and the settings table the
    # two keys. Passes once REMOVE has deleted the functions and both keys together
    # (C3).
    found = _scan(_rust_files(), "rust", [PANE_WORD_RE, STORED_KEY_RE])
    assert not found, "Rust names the pane or its settings:\n" + "\n".join(found[:40])


def test_the_two_stored_pane_keys_are_out_of_the_settings_goldens() -> None:
    # Fails today: both goldens hold the two settings (C3). Passes once REMOVE has
    # taken the rows out of the table and both files.
    golden = scan.ROOT / "test" / "golden_files"
    found = []
    for name in ("settings_registry_expected.json", "options_backend.json"):
        path = golden / name
        if path.exists():
            found += [f"{name}:{n}" for n in _hits(STORED_KEY_RE, scan.read(path))]
    assert not found, "the settings goldens still hold the pane's keys: " + ", ".join(
        found
    )


def test_no_rust_defines_a_list_the_registry_replaced() -> None:
    # Fails today: the functions of core/usages.rs, core/health.rs, profile_model/
    # actions.rs and core/action_tree.rs (KNOWN_TAGS) are still defined. Passes once
    # READERS, HEALTH and EDIT (wave 1) are merged and their callers are switched.
    found = _scan(_rust_files(), "rust", [RUST_DEFINITIONS])
    assert not found, "a list the registry replaced is still defined:\n" + "\n".join(
        found[:40]
    )


def test_the_test_mode_has_no_stateful_constant() -> None:
    # Fails today: app/test_mode/screens.rs:22 `const STATEFUL`. Passes once APPREAD
    # asks the registry (`has_feedback_state`).
    path = scan.ROOT / SCREENS_RS
    assert path.exists(), SCREENS_RS
    masked = scan.mask_comments(scan.read(path), "rust")
    assert not _hits(STATEFUL_DEFINED, masked), f"{SCREENS_RS} still defines STATEFUL"


@pytest.mark.parametrize("name", DELETED_FILES)
def test_the_deleted_file_does_not_exist(name: str) -> None:
    # Fails today for the nine QML files (until REMOVE), and for any file a wave 1
    # or wave 2 owner was to delete and did not.
    assert not (scan.ROOT / name).exists(), f"{name} is back"


# --- planted cases: each pattern finds its line and leaves its look-alike ----------


@pytest.mark.parametrize("planted", [f"    {name} {{" for name in COMPONENTS])
def test_planted_component_is_found(planted: str) -> None:
    assert _hits(COMPONENT_WORDS, planted)


@pytest.mark.parametrize(
    "fine",
    [
        "    InputItemBindingModel {",
        "    InputItemModel {",
        "var ActionNodeCount = 1",
        "TriggerModes.all",
    ],
)
def test_component_look_alikes_are_left_alone(fine: str) -> None:
    assert not _hits(COMPONENT_WORDS, fine)


@pytest.mark.parametrize("planted", [f"x.{word}()" for word in PANE_WORDS])
def test_planted_pane_word_is_found(planted: str) -> None:
    assert _hits(PANE_WORD_RE, planted)


def test_pane_word_look_alikes_are_left_alone() -> None:
    assert not _hits(PANE_WORD_RE, "ActionPaneless actionPanel paneUnitsCount")


def test_planted_stored_keys_are_found_and_look_alikes_are_not() -> None:
    assert _hits(STORED_KEY_RE, 'const KEY: &str = "close-pane-after-ok";')
    assert _hits(STORED_KEY_RE, '"action-pane-width": {')
    assert not _hits(STORED_KEY_RE, '"action-pane-width-extra"')


def test_planted_kind_lists_are_found() -> None:
    assert _hits(KIND_LISTS_DEFINED, "var kinds = [\n];")
    assert _hits(KIND_LISTS_DEFINED, "    var titles = {};")
    assert _hits(KIND_OF_DEFINED, "function kindOf(tag) {}")
    assert _hits(KIND_LISTS_USED, "ActionKinds.order.length")
    # rig_groups.js has a local `var kindOf`, which is fine.
    assert not _hits(KIND_OF_DEFINED, "var kindOf = group.kind;")
    assert not _hits(KIND_LISTS_DEFINED, "var kindsOfThing = 1;")
    assert not _hits(KIND_LISTS_USED, "ActionKinds.offered(x)")


@pytest.mark.parametrize(
    "planted",
    [
        "pub fn action_name(tag: &str) -> String {",
        "fn children_of<'a>(x: &'a X) {",
        "pub(crate) fn leaf_actions(x: &X)",
        "fn walk_actions(",
        "fn child_behavior(",
        "const KNOWN_TAGS: [&str; 3] =",
        "static KNOWN_TAGS:",
        "pub mod plugin_table;",
    ],
)
def test_planted_rust_definition_is_found(planted: str) -> None:
    assert _hits(RUST_DEFINITIONS, planted)


@pytest.mark.parametrize(
    "fine",
    [
        "fn action_name_is_saved() {",
        "fn compatible_actions_get(&self)",
        "let n = action_name(tag);",
        "use crate::plugin_table_rows;",
        "fn children_of_x(",
    ],
)
def test_rust_definition_look_alikes_are_left_alone(fine: str) -> None:
    assert not _hits(RUST_DEFINITIONS, fine)


def test_planted_stateful_is_found() -> None:
    assert _hits(STATEFUL_DEFINED, 'const STATEFUL: [&str; 2] = ["a", "b"];')
    assert not _hits(STATEFUL_DEFINED, "const STATEFULNESS: u8 = 1;")


def test_a_name_in_a_comment_is_not_a_hit() -> None:
    rust = (
        "// the pane (ActionPane, actionPane) went\n"
        "/// fn action_name was deleted\n"
        "//! const KNOWN_TAGS\n"
        "/* closePaneAfterOk\n   fn walk_actions( */\n"
        'let url = "http://x"; fn real() {}\n'
    )
    masked = scan.mask_comments(rust, "rust")
    assert masked.count("\n") == rust.count("\n")
    assert not _hits(PANE_WORD_RE, masked)
    assert not _hits(RUST_DEFINITIONS, masked)
    assert "http://x" in masked
    qml = (
        "// ActionPane\n/* ActionNode */ Item { id: x }\n"
        'property string s: "ActionPane"\n'
    )
    masked = scan.mask_comments(qml, "js")
    assert _hits(COMPONENT_WORDS, masked) == [3]


def test_a_name_in_code_is_a_hit_after_masking() -> None:
    masked = scan.mask_comments('let s = "actionPaneWidth"; // fine\n', "rust")
    assert _hits(PANE_WORD_RE, masked) == [1]
