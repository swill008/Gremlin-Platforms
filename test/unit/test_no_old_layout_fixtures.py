# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""No tracked file holds the old layout, except the converter's own (16 S277-S314,
RB5; the stage 1 contract, 4.5 and 6; one-time code OT-8).

Before the Binding Flow Editor a binding was a root action holding lists of
actions; format version 17 holds boxes and connections. The converter (OT-8)
reads the old shape and nothing else may: not a program file, not a test, not a
fixture, not a pack. RB5 keeps old-shape fixtures only for the converter's own
tests. The fixture run converts the repository's test data; this guard keeps it
converted, and fails on a Python builder or a Rust test that writes the old
shape again.

Patterns (the old shape, whatever the file type; pattern F, the `<actions>` list
that the OSC `source.actions` form still uses, is NOT scanned, 16 S290):
  A `<root-action`   B `<action-configuration`   C `<action-id>`
  D the key or field `root_action`
  E an old list tag: `<true-actions`, `<false-actions`, `<positive-actions`,
    `<negative-actions`, `<single-actions`, `<double-actions`,
    `<output1-actions`, `<output2-actions`, `<lower-actions`, `<upper-actions`,
    `<short-actions`, `<long-actions`, and `<chain-0`, `<chain-1`, ...
  G a profile root of version 14, 15 or 16, plain or `\\"`-escaped in a string
    (up to two backslashes); C also matches the escaped `&lt;action-id&gt;`.
  H the code name `RootAction` / `rootAction...` (program code that still names
    the old root is a cleanup item, not an exception).
  JSON keys: any quoted key that the converter's own OLD_KEYS list names
    (`"rootAction"`, `"true-actions":`, ...), read from
    native/crates/core/tests/convert_fixtures.rs, not copied.

Scanned: every tracked file under native/, test/, tools/, action_plugins/ and
qml/, the members of `.gmap` and `.zip` files and the content of `.gz` files.
Comments are masked in `.rs`, `.py`, `.qml` and `.js` (a comment may say what the
old shape was); data files are scanned whole.

Exceptions are a NAMED list, each by path, nothing implied by "their tests and
testdata": (i) the OT-8 program files, each by path as the OT-8 row of
claude/todo.md names it (they hold the detection literals), and the test fails
if a listed path is no longer in that row, so the allowance goes when OT-8 goes;
(ii) the test files that hold the old layout on purpose to test the conversion
(OT8_TEST_FILES, each with its reason; they go with OT-8, so each is also named in
the OT-8 row, and each must still hold an old mark); (iii) the files kept old on
purpose that stay (the converter's own tests, the refusals); (iv) the guards that
name a removed component to forbid it (FORBIDDING_GUARDS), and this file.
The tests, tests/ folders and testdata/ of an OT-8 program file are NOT exempt:
they are fixtures to convert.

Each pattern is run on a planted text (it finds it), and on its look-alike (it
leaves it alone). No Qt is needed.
"""

from __future__ import annotations

import gzip
import io
import re
import tokenize
import zipfile
from pathlib import Path

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest

from test.unit import source_scan as scan

SCANNED_FOLDERS = ("native", "test", "tools", "action_plugins", "qml")

_LIST_TAGS = (
    "true|false|positive|negative|single|double|output1|output2|lower|upper|short|long"
)
PATTERNS: dict[str, re.Pattern[str]] = {
    "A <root-action": re.compile(r"<root-action\b"),
    "B <action-configuration": re.compile(r"<action-configuration\b"),
    "C <action-id>": re.compile(r"(?:<|&lt;)action-id(?:>|&gt;)"),
    "D root_action": re.compile(r"\broot_action\b"),
    "E old list tag": re.compile(rf"<(?:(?:{_LIST_TAGS})-actions|chain-\d+)\b"),
    "G profile version 14-16": re.compile(
        r'<profile\b[^<>]*?\bversion=\\{0,2}"1[456]\\{0,2}"'
    ),
    # The code name of the old root (`RootAction`, `"rootActionId"`). A hit in program
    # code is old-layout naming for the cleanup, not an exception.
    "H RootAction": re.compile(r"\b[Rr]ootAction"),
}

# The JSON keys of the old layout come from ONE list: the converter's own OLD_KEYS
# (compared lower case, with `-` and `_` left out). It is parsed here, not copied.
CONVERTER_TESTS = scan.ROOT / "native/crates/core/tests/convert_fixtures.rs"
_QUOTED_KEY = re.compile(r'\\?"([A-Za-z0-9_-]+)\\?"\s*:')


def _old_keys() -> frozenset[str]:
    body = re.search(
        r"const OLD_KEYS: \[&str; \d+\] = \[(.*?)\];",
        scan.read(CONVERTER_TESTS),
        re.DOTALL,
    )
    assert body, "convert_fixtures.rs no longer has `const OLD_KEYS`"
    return frozenset(re.findall(r'"(\w+)"', body.group(1)))


def _key_hits(masked: str) -> list[tuple[int, str]]:
    keys = _old_keys()
    return [
        (scan.line_of(masked, m.start()), m.group(1))
        for m in _QUOTED_KEY.finditer(masked)
        if m.group(1).replace("-", "").replace("_", "").lower() in keys
    ]


# (i) The OT-8 program files, as the OT-8 row of claude/todo.md names them. A path
# ending in "/" is a folder (the row's `converter/**`).
OT8_PROGRAM_FILES = (
    "native/crates/app/src/history_host.rs",
    "native/crates/app/src/shell/data_calls/profile.rs",
    "native/crates/app/src/shell/start_steps.rs",
    "native/crates/core/src/converter/",
    "native/crates/core/src/device_pack/xml_error.rs",
    "native/crates/core/src/device_zip/actions.rs",
    "native/crates/core/src/error.rs",
    "native/crates/core/src/history/describe_text.rs",
    "native/crates/core/src/history/restore.rs",
    "native/crates/core/src/history_profile.rs",
    "native/crates/core/src/history_profile/old_entry.rs",
    "native/crates/core/src/library_copy/active.rs",
    "native/crates/core/src/library_copy/helpers.rs",
    "native/crates/core/src/profile_diff.rs",
    "native/crates/core/src/profile_model/load.rs",
    "native/crates/core/src/profile_model/load_error.rs",
    "native/crates/core/src/profile_model/mod.rs",
    "native/crates/core/src/profile_xml/read.rs",
    "native/crates/core/src/stores.rs",
    "native/crates/core/src/stores/old_pack.rs",
    "native/crates/ui/src/main_window/backend/profile_files.rs",
    "qml/help/update_files.js",
)
# (ii) Test files that hold the old layout on purpose, to test the conversion itself
# (08 S145, S146; 16 S302): path -> why. They go with OT-8, so each is also named in
# the OT-8 row of claude/todo.md, and each must still hold an old mark (else it is
# converted and comes off this list).
OT8_TEST_FILES: dict[str, str] = {
    "native/crates/core/src/profile_diff/tests.rs": (
        "08 S146: the diff of an old-layout file is refused with the old-layout answer"
    ),
    "native/crates/app/src/history_host/tests.rs": (
        "08 S145, 16 S302: an old History entry is shown and restored converted"
    ),
    "native/crates/core/src/history/tests.rs": (
        "an old History entry's text is converted when described and restored"
    ),
    "test/golden_files/history_window_backend_expected.json": (
        "the input of ui/src/backends/history/tests.rs: its History files hold old "
        "`<root-action>` input snapshots, and the test pins the History window's "
        "answers for them"
    ),
    "test/behaviour/test_binding_flow.py": (
        "its update-window part writes old-layout files for the converter to "
        "convert (16 S302)"
    ),
    "native/crates/actions/tests/converted_condition_run.rs": (
        "converts an old Condition profile and runs it: a converter test, it goes "
        "with the converter (the lead, post-C)"
    ),
}
# (iii) Kept old on purpose and staying: the converter's own tests and the reader
# tests of the refusals (WAVE1-PC-BLOCKERS). `tests_v17.rs` holds the "only version
# 17" refusal, which stays after OT-8.
KEPT_OLD_ON_PURPOSE = (
    "native/crates/core/src/converter/",
    "native/crates/core/tests/convert_fixtures.rs",
    "native/crates/core/src/profile_model/tests_load.rs",
    "native/crates/core/src/stores/old_pack.rs",
    "native/crates/core/src/stores/tests/pack_layout.rs",
    "native/crates/core/src/profile_xml/tests_v17.rs",
    # W1 F6: a new-layout file that says version 14-16, on purpose.
    "native/crates/core/src/profile_model/testdata/q3_h6_v17_marked_16.xml",
    "native/crates/core/src/profile_model/tests_damaged.rs",
    # V3: a History snapshot in the new layout that says version 16, on purpose.
    "native/crates/core/src/history/testdata/q3c_hp1_snapshot_v17_marked_16.xml",
)
# (iv) Guards that quote an old name to forbid it (each with its reason), and this
# guard, which quotes the patterns.
THIS_FILE = "test/unit/test_no_old_layout_fixtures.py"
FORBIDDING_GUARDS: dict[str, str] = {
    "test/unit/test_removed_names.py": "names the removed component to forbid it",
    "test/unit/test_list_pages_alike.py": "names the removed component to forbid it",
}

TODO = scan.ROOT / "claude" / "todo.md"


def _allowed(path: str) -> bool:
    names = (
        OT8_PROGRAM_FILES
        + tuple(OT8_TEST_FILES)
        + KEPT_OLD_ON_PURPOSE
        + tuple(FORBIDDING_GUARDS)
        + (THIS_FILE,)
    )
    return any(path == n or (n.endswith("/") and path.startswith(n)) for n in names)


def _mask_python(text: str) -> str:
    out = list(text)
    lines = text.splitlines(keepends=True)
    starts = [0]
    for line in lines:
        starts.append(starts[-1] + len(line))
    try:
        for tok in tokenize.generate_tokens(io.StringIO(text).readline):
            if tok.type == tokenize.COMMENT:
                a = starts[tok.start[0] - 1] + tok.start[1]
                b = starts[tok.end[0] - 1] + tok.end[1]
                out[a:b] = " " * (b - a)
    except (tokenize.TokenError, IndentationError, SyntaxError):
        return text
    return "".join(out)


def _masked(name: str, text: str) -> str:
    suffix = Path(name).suffix
    if suffix == ".rs":
        return scan.mask_comments(text, "rust")
    if suffix in (".qml", ".js"):
        return scan.mask_comments(text, "js")
    if suffix == ".py":
        return _mask_python(text)
    return text


def _hits(name: str, text: str) -> list[str]:
    masked = _masked(name, text)
    return [
        f"{name}:{scan.line_of(masked, m.start())}: {label}"
        for label, pattern in PATTERNS.items()
        for m in pattern.finditer(masked)
    ] + [f"{name}:{n}: old JSON key {key}" for n, key in _key_hits(masked)]


def _decode(data: bytes) -> str | None:
    if b"\0" in data[:4096]:
        return None
    return data.decode("utf-8", errors="replace")


def _scan_bytes(name: str, data: bytes) -> list[str]:
    """The old-layout marks in one file's bytes; archives are opened."""
    suffix = Path(name).suffix
    found: list[str] = []
    if suffix in (".gmap", ".zip") and zipfile.is_zipfile(io.BytesIO(data)):
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            for member in archive.namelist():
                text = _decode(archive.read(member))
                if text is not None:
                    found += _hits(f"{name}!{member}", text)
        return found
    if suffix == ".gz":
        try:
            data = gzip.decompress(data)
        except (OSError, EOFError):
            return []
    text = _decode(data)
    return [] if text is None else _hits(name, text)


def _scan_file(path: Path) -> list[str]:
    try:
        return _scan_bytes(scan.rel(path), path.read_bytes())
    except OSError:
        return []


def _tracked() -> list[Path]:
    done = proc_tree.run(
        ["git", "-C", str(scan.ROOT), "ls-files", "-z", "--", *SCANNED_FOLDERS],
        timeout=120,
    )
    assert done.returncode == 0, done.stderr.decode("utf-8", errors="replace")
    out = done.stdout.decode("utf-8", errors="replace")
    return [scan.ROOT / n for n in out.split("\0") if n]


def _ot8_row() -> str:
    for line in scan.read(TODO).splitlines():
        if line.startswith("| OT-8 "):
            return line
    raise AssertionError("claude/todo.md has no OT-8 row")


# --- the real tree --------------------------------------------------------------


def test_no_tracked_file_holds_the_old_layout() -> None:
    # Fails on a tree with an old-shape fixture, builder or test: today the repository's
    # test data (about 160 XML and JSON files), the Rust tests of the wave 1 owners that
    # were not yet rewritten, and the Python builders of osc_support.py and
    # test/parity_ui. Passes once the fixture run, FIXTURES and every owner of 4.5a
    # have converted theirs.
    found: list[str] = []
    for path in _tracked():
        if _allowed(scan.rel(path)):
            continue
        found += _scan_file(path)
    assert not found, (
        f"{len(found)} old-layout marks outside the converter's files (first 40):\n"
        + "\n".join(found[:40])
    )


def test_every_ot8_program_file_is_named_in_the_ot8_row() -> None:
    # The allowance goes when OT-8 goes: a path that left the row (or was renamed)
    # fails here, and the entry comes out of OT8_PROGRAM_FILES.
    row = _ot8_row()
    for name in OT8_PROGRAM_FILES + tuple(OT8_TEST_FILES):
        cited = name + "**" if name.endswith("/") else name
        assert f"`{cited}`" in row, (
            f"{name} is not named in the OT-8 row of claude/todo.md"
        )


def test_every_named_exception_exists() -> None:
    # A stale name would silently allow a future file of that name.
    names = OT8_PROGRAM_FILES + tuple(OT8_TEST_FILES) + KEPT_OLD_ON_PURPOSE
    for name in names + tuple(FORBIDDING_GUARDS) + (THIS_FILE,):
        assert (scan.ROOT / name).exists(), (
            f"{name} is gone: drop it from the exceptions"
        )


def test_every_old_test_file_still_holds_an_old_mark() -> None:
    # A test file that was converted comes off OT8_TEST_FILES: a stale name would
    # silently allow a future old fixture in it.
    for name, why in {**OT8_TEST_FILES, **FORBIDDING_GUARDS}.items():
        assert why, f"{name} has no reason"
    for name, why in OT8_TEST_FILES.items():
        assert _scan_file(scan.ROOT / name), (
            f"{name} holds no old-layout mark any more: drop it from OT8_TEST_FILES"
        )


def test_the_old_keys_are_read_from_the_converters_list() -> None:
    keys = _old_keys()
    assert len(keys) == 16
    assert {"rootaction", "trueactions", "output2actions"} <= keys


def test_the_scan_reads_the_tree() -> None:
    # A scan over no files passes for the wrong reason.
    tracked = _tracked()
    assert len(tracked) > 500
    assert any(p.suffix == ".rs" for p in tracked)


def test_the_converter_files_are_exempt_but_their_neighbours_are_not() -> None:
    assert _allowed("native/crates/core/src/converter/convert.rs")
    assert _allowed("native/crates/core/src/converter/testdata/actions_all_v16.xml")
    assert _allowed("native/crates/core/src/profile_xml/read.rs")
    # The tests and testdata of an OT-8 program file are fixtures to convert.
    assert not _allowed("native/crates/core/src/profile_model/tests.rs")
    assert not _allowed("native/crates/core/src/profile_model/testdata/a.xml")
    assert not _allowed("native/crates/core/src/stores/tests/other.rs")
    assert not _allowed("native/crates/core/src/profile_xml/tests.rs")


# --- planted cases: each pattern finds its text and leaves its look-alike ------------


@pytest.mark.parametrize(
    "planted",
    [
        "<root-action>abc</root-action>",
        "<action-configuration><behavior>button</behavior>",
        "<action><action-id>abc</action-id></action>",
        '{"root_action": "abc"}',
        "let a = b.root_action;",
        "<condition><true-actions><action-id>x</action-id></true-actions>",
        "<false-actions/>",
        "<tempo><short-actions>",
        "<hat-buttons><chain-0>",
        '<profile version="16">',
        '<profile name="x" version="14">',
        'let t = "<profile version=\\"15\\">";',
        'let t = "<profile version=\\\\"15\\\\">";',
        "&lt;action-id&gt;abc&lt;/action-id&gt;",
        "BaseProp::RootActionId",
        '{"rootActionId": "abc"}',
        '{"true-actions": []}',
        '{"short_actions": 1}',
        '{"Root_Action": 1}',
        'let j = "{\\"falseActions\\": []}";',
    ],
)
def test_a_planted_old_shape_is_found(planted: str) -> None:
    assert _hits("x.txt", planted), planted


@pytest.mark.parametrize(
    "fine",
    [
        '<profile version="17">',
        '<?xml version="1.0"?><profile version="17">',
        '<plugin version="16">',
        "<actions><action/></actions>",
        "<source><actions>x</actions></source>",
        "<action-name>x</action-name>",
        "<chain-steps>3</chain-steps>",
        "<true-points/>",
        "let root_actions_count = 1;",
        "<root-actions-kept>",
        '{"actions": []}',
        '{"true-points": []}',
        "let route_action_name = 1;",
    ],
)
def test_a_look_alike_is_left_alone(fine: str) -> None:
    # <root-actions-kept> starts with "<root-action" followed by "s": \b keeps it out.
    assert not _hits("x.txt", fine), fine


def test_comments_are_masked_in_code_and_not_in_data() -> None:
    assert not _hits("a.rs", "// <root-action> was here\n/// root_action\nfn f() {}\n")
    assert _hits("a.rs", 'let s = "<root-action>";\n')
    assert not _hits("a.py", "# root_action\nx = 1\n")
    assert _hits("a.py", "x = '<root-action>'\n")
    assert not _hits("a.qml", "// root_action\nItem {}\n")
    assert _hits("a.xml", "<!-- <root-action> -->")
    assert _hits("a.json", '{"root_action": 1}')


def test_zip_and_gmap_members_are_opened() -> None:
    for suffix in (".zip", ".gmap"):
        buffer = io.BytesIO()
        with zipfile.ZipFile(buffer, "w") as z:
            z.writestr("profile.xml", "<root-action>a</root-action>")
            z.writestr("clean.xml", '<profile version="17"/>')
        hits = _scan_bytes(f"pack{suffix}", buffer.getvalue())
        assert len(hits) == 1 and "pack%s!profile.xml" % suffix in hits[0], hits
    assert _scan_bytes("x.xml.gz", gzip.compress(b"<action-configuration/>"))
    assert not _scan_bytes("x.bin", b"\0\1<root-action>")
