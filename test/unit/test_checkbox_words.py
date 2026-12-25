# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Checkbox and "the profile is running" words (13 S160; glossary rows
"Choosing something with a checkbox" and "The profile while Run is on";
D-TOUR-2026-12-23 T21, T29).

Choosing something with a checkbox is "select" / "selected", taking the check
away is "clear" / "cleared", the box is a "checkbox", and counts read "N
selected". The words tick, ticked, untick, unticked, ticking, tick box and
tick list are not used for a checkbox. The profile running is "the profile is
running", never "Needs a Run", "No Run", "Start the Run" or "while Run is on"
(the lowercase "needs a run", "start the run" and "while run is on" too).

Scans the text people read: string literals passed to qsTr(...) and plain
text: / title: / ToolTip.text: / placeholderText: literals in qml/**/*.qml,
theme/**/*.qml and plugins/**/*.qml, the string values in plugins/**/*.json
(the plugins' Help text), the string literals in installer/gremlin_platforms.iss
(the installer text people see; comments are skipped), the prose in
qml/help/*.js, release-notes/DRAFT-next.md, RELEASING.md, tools/README.md, the
Idea and Use columns of claude/glossary.md and the spec statements (lines
starting "- **S") in claude/program-map/*.md. It also reads the string literals
of tools/soak.py and tools/gremlin_mcp/*.py (Python) and of the Rust sources
under native/crates (not the test files: tests.rs, *_tests.rs, tests/ and
testdata/ folders). Single-line literals only; comments are skipped. And the
texts of the built-in flows (16 S165, S208): the name, description, Where to use
it, How it flows notes and Settings you'll want to change in
native/crates/core/src/action_library/starter/*.gflow.

Allowed: text inside backticks (internal names such as `ticked`), a
"(was: ...)" history part, and a real timer or clock tick (a tick next to
timer, clock, recovery, encoder, heartbeat, interval or per second). The source
files are read as text; no Qt is needed.
"""

from __future__ import annotations

import ast
import io
import re
import sys
import tokenize
from pathlib import Path

import pytest

_ROOT = Path(__file__).resolve().parents[2]

# tick used for a checkbox.
_TICK = re.compile(
    r"\b(?:un)?tick(?:s|ed|ing)?\b|\btick[ -]?(?:box(?:es)?|list)s?\b",
    re.IGNORECASE,
)

# The capital forms are wrong anywhere. "No Run" stays capital-only ("no run" in a
# sentence about a test run is fine); the others are wrong in any case: reader
# text must say "the profile must be running", "start the profile",
# "while the profile is running" (the lowercase "needs a run" slipped through
# when this was capital-only, 13 S160 / glossary row 253).
_RUN_CASE = re.compile(
    r"No Run\b"
    r"|(?i:\bneeds? a run\b|\bstart the run\b|\bwhile run is on\b)"
)

# A tick of a timer or clock is a real tick: one of these words near it.
_REAL_TICK = re.compile(
    r"\b(?:timers?|clocks?|recovery|encoders?|intervals?|heartbeat)\b"
    r"|per second",
    re.IGNORECASE,
)
_REAL_TICK_SPAN = 50  # characters either side

# Real ticks that the context words above do not reach: (words near the hit)
# -> reason. Keep short; give the reason.
ALLOW_NEAR: dict[str, str] = {
    "for each tick in that direction": "OSC encoder step (09 S109)",
    "for each tick (0.05": "OSC encoder step (09 S109)",
    "Factors per fast tick": "OSC encoder pulses (09)",
    "ticks in 0.1 s": "OSC encoder pulses (09)",
    "in one tick, so end handlers": "an animation driver's tick (13)",
    "two ticks in a row": "a poll tick (15)",
    '"Needs a Run" reads badly': "names the old wording to say it is gone (13 S147)",
    'not "Needs a Run"': "names the old wording to say it is gone (13 S147)",
    '"each window remembers its own tick"': (
        "the user's own words, quoted in a list (01 S134, S141, gripe 115)"
    ),
    "tick argument of ssm.test": "the control call's tick argument (13 S160)",
    "seconds?, tick?}": "the Screen Saver Mode test's tick argument (13 S160)",
    "a tick's pixels": "a lint reason in the source, not shown to people",
    "{}: {} ticks": "OSC encoder step count (09 S109)",
    "ticks dropped (most is": "OSC encoder pulses dropped (09)",
    "files_changed, tick": "the program's pushed call names (15)",
    "Screen Saver Mode tick": "the Screen Saver Mode timer's name (a timer tick)",
    "main-loop tick": "the watchdog's heartbeat tick (a timer tick)",
    "tick failed": "the Screen Saver Mode timer's tick (a timer tick)",
    "{ticks}{TRUSTED": "a hash input, not text (os_win speech)",
}

# Ids and config keys that are one word in the source: not reader text (13 S160).
_ID_LITERALS: dict[str, str] = {
    "tick": "a method, argument or timer id (the plugin protocol, 13 S160)",
    "ticks": "an internal config or field key (not shown)",
}

# "a Run" (the profile's Run as a noun) is wrong in the soak tool's own text
# (W-2). "a Run Command" is an action's name and stays.
_SOAK_RUN = re.compile(r"\ba Run\b(?! Command)")

# Statements that define the rule and so name the old words.
_RULE_STATEMENTS = (("13-control-api.md", "- **S160** "),)

# "instead of tick and untick": naming the old word to say it is gone.
_NAMING_OLD = re.compile(
    r"(?:instead of|rather than)\s+(?:\w+\s+){0,2}$", re.IGNORECASE
)

# Rows of the glossary that define the rule itself (they name the words).
_GLOSSARY_RULE_ROWS = (
    "Choosing something with a checkbox or check mark",
    "The profile while Run is on",
)

_BACKTICKED = re.compile(r"`[^`\n]*`")
_WAS_PAREN = re.compile(r"\((?:was|were)\b[^()]*(?:\([^()]*\)[^()]*)*\)", re.IGNORECASE)
# was: "old text", was, from 2026-12-17: "old text", user: "what the user said"
_WAS_QUOTED = re.compile(
    r'\b(?:was(?:, from [^:"]*)?|user(?: \d{4}-\d\d-\d\d)?):\s*'
    r'(?:"(?:[^"\\]|\\.)*"|\*\*[^*]*\*\*)',
    re.IGNORECASE,
)


def _mask(text: str) -> str:
    """Blank out backticked names and "(was: ...)" history parts (same length,
    so match positions stay valid)."""
    for rx in (_BACKTICKED, _WAS_PAREN, _WAS_QUOTED):
        text = rx.sub(lambda m: " " * len(m.group(0)), text)
    return text


def find_words(text: str) -> list[str]:
    """The tick-for-checkbox and profile-running hits in one piece of text."""
    text = _mask(text)
    hits: list[str] = []
    for m in _TICK.finditer(text):
        near = text[max(0, m.start() - _REAL_TICK_SPAN) : m.end() + _REAL_TICK_SPAN]
        if _REAL_TICK.search(near):
            continue
        if any(k in near for k in ALLOW_NEAR):
            continue
        if _NAMING_OLD.search(text[max(0, m.start() - 30) : m.start()]):
            continue
        hits.append(m.group(0))
    for m in _RUN_CASE.finditer(text):
        near = text[max(0, m.start() - _REAL_TICK_SPAN) : m.end() + _REAL_TICK_SPAN]
        if not any(k in near for k in ALLOW_NEAR):
            hits.append(m.group(0))
    return hits


# ---- sources --------------------------------------------------------------

# A comment or a string literal; scanning with one pattern keeps an apostrophe
# in a double-quoted string, or a quote in a comment, from starting a literal.
_TOKEN = re.compile(
    r"//[^\n]*|/\*.*?\*/|\"((?:[^\"\\\n]|\\.)*)\"|'((?:[^'\\\n]|\\.)*)'",
    re.DOTALL,
)
# What must precede a literal in QML for it to be text people read.
_QML_TEXT_PREFIX = re.compile(
    r"(?:qsTr\(\s*|\b(?:text|title|placeholderText|ToolTip\.text)\s*:\s*)$"
)


def _unescape(s: str) -> str:
    s = s.replace('\\"', '"').replace("\\'", "'").replace("\\n", " ")
    return re.sub(r"\\u([0-9a-fA-F]{4})", lambda u: chr(int(u.group(1), 16)), s)


def qml_texts(source: str) -> list[tuple[int, str]]:
    """(line, text) of the literals in a QML file that people read."""
    out = []
    for m in _TOKEN.finditer(source):
        body = m.group(1) if m.group(1) is not None else m.group(2)
        if body is None:
            continue
        if _QML_TEXT_PREFIX.search(source[max(0, m.start() - 40) : m.start()]):
            out.append((source.count("\n", 0, m.start()) + 1, _unescape(body)))
    return out


def js_texts(source: str) -> list[tuple[int, str]]:
    """(line, text) of every string literal in a Help topic file."""
    out = []
    for m in _TOKEN.finditer(source):
        body = m.group(1) if m.group(1) is not None else m.group(2)
        if body is not None:
            out.append((source.count("\n", 0, m.start()) + 1, _unescape(body)))
    return out


# Rust: a comment, a char literal or a double-quoted literal. Only the double-
# quoted ones are text; a lifetime ('a) is not a char literal, so it is skipped.
_RUST_TOKEN = re.compile(
    r"//[^\n]*|/\*.*?\*/|'(?:[^'\\\n]|\\[^\n]{1,10}?)'|\"((?:[^\"\\\n]|\\.)*)\"",
    re.DOTALL,
)
_RUST_TEST_PARTS = ("tests", "testdata")


def rust_texts(source: str) -> list[tuple[int, str]]:
    """(line, text) of the double-quoted literals in a Rust source."""
    out = []
    for m in _RUST_TOKEN.finditer(source):
        if m.group(1) is not None:
            out.append((source.count("\n", 0, m.start()) + 1, _unescape(m.group(1))))
    return out


def py_texts(source: str) -> list[tuple[int, str]]:
    """(line, text) of the string literals (docstrings too) in a Python source;
    comments are skipped by the tokenizer."""
    out = []
    readline = io.StringIO(source).readline
    kinds = {tokenize.STRING}
    if hasattr(tokenize, "FSTRING_MIDDLE"):
        kinds.add(tokenize.FSTRING_MIDDLE)
    for tok in tokenize.generate_tokens(readline):
        if tok.type not in kinds:
            continue
        if tok.type == tokenize.STRING:
            try:
                text = ast.literal_eval(tok.string)
            except (ValueError, SyntaxError):
                continue
            if not isinstance(text, str):
                continue
        else:
            text = tok.string
        out.append((tok.start[0], text))
    return out


# Pascal (Inno Setup [Code]) comments, then string literals: '' is a quote in a
# string. A ; at a line start is an Inno comment. The comments come first so an
# apostrophe in one ("Microsoft's") does not start a string.
_PASCAL_TOKEN = re.compile(
    r"\{.*?\}|\(\*.*?\*\)|//[^\n]*|^;[^\n]*|'((?:[^'\n]|'')*)'",
    re.DOTALL | re.MULTILINE,
)
# A JSON string; a key is one followed by a colon.
_JSON_STRING = re.compile(r'"((?:[^"\\\n]|\\.)*)"(\s*[:,\]}])?')


def iss_texts(source: str) -> list[tuple[int, str]]:
    """(line, text) of the string literals in an Inno Setup script."""
    out = []
    for m in _PASCAL_TOKEN.finditer(source):
        if m.group(1) is not None:
            body = m.group(1).replace("''", "'")
            out.append((source.count("\n", 0, m.start()) + 1, body))
    return out


def json_texts(source: str) -> list[tuple[int, str]]:
    """(line, text) of the string values (not keys) in a JSON file."""
    out = []
    for m in _JSON_STRING.finditer(source):
        if m.group(2) and m.group(2).rstrip().endswith(":"):
            continue
        out.append((source.count("\n", 0, m.start()) + 1, _unescape(m.group(1))))
    return out


# The parts of a built-in flow file people read (16 S162-S165).
_GFLOW_TEXT = re.compile(
    r"<(name|description|where-to-use|note|settings-to-change)\b[^>]*>([^<]*)</\1>"
)


def gflow_texts(source: str) -> list[tuple[int, str]]:
    """(line, text) of a built-in flow file's name, description, texts and notes."""
    out = []
    for m in _GFLOW_TEXT.finditer(source):
        text = m.group(2).replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
        out.append((source.count("\n", 0, m.start()) + 1, text))
    return out


def _read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def _rel(path: Path) -> str:
    return path.relative_to(_ROOT).as_posix()


def scan_all() -> list[str]:
    found: list[str] = []

    def add(where: str, text: str) -> None:
        for w in find_words(text):
            found.append(f"{where}: '{w}': {text.strip()[:140]}")

    for top in ("qml", "theme", "plugins"):
        for path in sorted((_ROOT / top).rglob("*.qml")):
            for n, text in qml_texts(_read(path)):
                add(f"{_rel(path)}:{n}", text)
    for path in sorted((_ROOT / "plugins").rglob("*.json")):
        for n, text in json_texts(_read(path)):
            add(f"{_rel(path)}:{n}", text)
    installer = _ROOT / "installer" / "gremlin_platforms.iss"
    if installer.exists():
        for n, text in iss_texts(_read(installer)):
            add(f"{_rel(installer)}:{n}", text)
    for path in sorted((_ROOT / "qml" / "help").glob("*.js")):
        for n, text in js_texts(_read(path)):
            add(f"{_rel(path)}:{n}", text)
    starter = _ROOT / "native" / "crates" / "core" / "src" / "action_library" / "starter"
    for path in sorted(starter.glob("*.gflow")):
        for n, text in gflow_texts(_read(path)):
            add(f"{_rel(path)}:{n}", text)
    notes = _ROOT / "release-notes" / "DRAFT-next.md"
    if notes.exists():
        for n, line in enumerate(_read(notes).splitlines(), 1):
            add(f"{_rel(notes)}:{n}", line)
    for name in ("RELEASING.md", "tools/README.md"):
        path = _ROOT / name
        if path.exists():
            for n, line in enumerate(_read(path).splitlines(), 1):
                add(f"{name}:{n}", line)
    found.extend(scan_python_tools())
    found.extend(scan_rust())
    glossary = _ROOT / "claude" / "glossary.md"
    for n, line in enumerate(_read(glossary).splitlines(), 1):
        cells = line.split("|")
        # | Idea | Use | Instead of |: the last column lists the words to avoid.
        if len(cells) < 5 or any(r in cells[1] for r in _GLOSSARY_RULE_ROWS):
            continue
        add(f"{_rel(glossary)}:{n}", cells[1] + " | " + cells[2])
    for path in sorted((_ROOT / "claude" / "program-map").glob("*.md")):
        for n, line in enumerate(_read(path).splitlines(), 1):
            if line.startswith("- **S") and not any(
                path.name == f and line.startswith(pre) for f, pre in _RULE_STATEMENTS
            ):
                add(f"{_rel(path)}:{n}", line)
    return found


def _is_test_source(path: Path) -> bool:
    if path.name.endswith("tests.rs"):
        return True
    return any(p in _RUST_TEST_PARTS for p in path.parts)


def _code_hits(text: str) -> list[str]:
    """The words of a code literal; a one-word id in _ID_LITERALS is not text."""
    if text in _ID_LITERALS:
        return []
    return find_words(text)


def scan_python_tools() -> list[str]:
    """The Python reader text: tools/soak.py and the MCP server's package."""
    found: list[str] = []
    paths = [_ROOT / "tools" / "soak.py"]
    paths += sorted((_ROOT / "tools" / "gremlin_mcp").glob("*.py"))
    for path in paths:
        if path.exists():
            for n, text in py_texts(_read(path)):
                words = _code_hits(text)
                if path.name == "soak.py":
                    words += [m.group(0) for m in _SOAK_RUN.finditer(text)]
                for w in words:
                    found.append(f"{_rel(path)}:{n}: '{w}': {text.strip()[:140]}")
    return found


def scan_rust() -> list[str]:
    """The Rust string literals of the program (not its test files)."""
    found: list[str] = []
    crates = _ROOT / "native" / "crates"
    if not crates.exists():
        return found
    for path in sorted(crates.rglob("*.rs")):
        if _is_test_source(path):
            continue
        for n, text in rust_texts(_read(path)):
            for w in _code_hits(text):
                found.append(f"{_rel(path)}:{n}: '{w}': {text.strip()[:140]}")
    return found



# ---- tests ----------------------------------------------------------------


def test_matcher_flags_tick_words_for_checkboxes() -> None:
    for text in (
        "Tick the box to turn it on.",
        "Two items are ticked.",
        "Untick it to turn it off",
        "unticked by default",
        "a tick box per control",
        "a tick list of parts",
        "ticking a device",
        "Seven ticks, Device maps and Windows",
    ):
        assert find_words(text), text


def test_matcher_flags_profile_running_words() -> None:
    for text in (
        "Needs a Run",
        "No Run yet",
        "Start the Run first",
        "while Run is on, the card is locked",
        "While Run is on",
        "A call that needs a run",
        "This needs a run first.",
        "Where a button needs a run, say so",
        "start the run first",
        "while run is on, the card is locked",
    ):
        assert find_words(text), text


def test_matcher_allows_the_permitted_forms() -> None:
    for text in (
        "Select the device.  3 selected.  Clear the checkbox.",
        "the field `ticked` and `set_ticked`",
        "Applies on the next call to `tickAll`.",
        "Choose Select All (was: Tick All)",
        "(was: **Tick all**)",
        "the recovery tick runs every 5 s",
        "a tick of the timer",
        "one encoder tick per notch",
        "the clock tick, 15 ms ticks",
        "the loop ticks 100 per second",
        "a Qt timer tick",
        "Qt's timer tick fires",
        "the tick of the clock",
        "a timer's 15 ms tick, then 0.5 ms ticks",
        "Select and clear instead of tick and untick.",
        "no run of the test",
        "If a run didn't end cleanly, the next start warns",
        "the last run ended cleanly",
        "the old wording (was: needs a run)",
        'user: "needs a run"',
        "never `needs a run`",
        "the profile is running",
        # Approved verb phrases (glossary row 253, user 2026-12-23, question 39 a).
        "Start the profile first.",
        "The profile must be running. Stop the profile to change it.",
    ):
        assert find_words(text) == [], text


def test_qml_scan_reads_only_text_people_see() -> None:
    qml = (
        'Item {\n'
        '  // Tick the box\n'
        '  property bool ticked: true\n'
        '  Text { text: "Tick all" }\n'
        '  Button { text: qsTr("Untick it") }\n'
        '  ToolTip.text: "It\'s a ticked box"\n'
        '  onTicked: foo("ticked")\n'
        '}\n'
    )
    assert [t for _n, t in qml_texts(qml)] == [
        "Tick all",
        "Untick it",
        "It's a ticked box",
    ]


def test_scan_finds_an_added_tick_word(tmp_path: Path) -> None:
    """The scan fails when a tick word is added to a QML file."""
    path = tmp_path / "X.qml"
    path.write_text('Text { text: qsTr("Tick the box") }\n', encoding="utf-8")
    texts = qml_texts(_read(path))
    assert texts and find_words(texts[0][1])


def test_gflow_scan_reads_the_built_in_flows_texts(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """scan_all reads a built-in flow's texts, and only them (16 S165, S208)."""
    starter = tmp_path / "native" / "crates" / "core" / "src" / "action_library" / "starter"
    starter.mkdir(parents=True)
    (tmp_path / "claude").mkdir()
    (tmp_path / "claude" / "glossary.md").write_text("", encoding="utf-8")
    (starter / "01-x.gflow").write_text(
        "<gremlin-flow>\n<name>X</name>\n<description>Tick the box.</description>\n"
        "<boxes><action id=\"b1\" type=\"tempo\"><property type=\"string\">"
        "<name>action-label</name><value>Untick it</value></property></action></boxes>\n"
        "<texts><where-to-use>A button.</where-to-use><how-it-flows>\n"
        "<note box=\"b1\">while Run is on</note></how-it-flows>\n"
        "<settings-to-change>The ticked list.</settings-to-change></texts></gremlin-flow>\n",
        encoding="utf-8",
    )
    monkeypatch.setattr(sys.modules[__name__], "_ROOT", tmp_path)
    found = scan_all()
    assert len(found) == 3, found
    assert all("starter/01-x.gflow" in f for f in found)
    assert [f.split(":")[1] for f in found] == ["3", "6", "7"]


def test_iss_scan_reads_only_string_literals() -> None:
    iss = (
        "[Code]\n"
        "{ Tick the box }\n"
        "(* ticked here *)\n"
        "// ticked too\n"
        "; a ticked line comment\n"
        "  Microsoft's newest runtime, when ticked. }\n"
        "  Lbl := CreateOutputProgressPage('Drivers',\n"
        "    'Installing the drivers you ticked.');\n"
        "  Msg := 'It''s ticked';\n"
    )
    assert [t for _n, t in iss_texts(iss)] == [
        "Drivers",
        "Installing the drivers you ticked.",
        "It's ticked",
    ]


def test_json_scan_reads_only_string_values() -> None:
    js = (
        '{\n  "tickSeconds": 30,\n  "help": "Tick the box",\n'
        '  "list": ["Untick it"]\n}\n'
    )
    assert [t for _n, t in json_texts(js)] == ["Tick the box", "Untick it"]


def test_scan_all_covers_plugins_installer_and_plugin_json(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """scan_all reads plugins/**/*.qml, plugins/**/*.json and the installer."""
    (tmp_path / "plugins" / "p" / "ui").mkdir(parents=True)
    (tmp_path / "plugins" / "p" / "data").mkdir()
    (tmp_path / "installer").mkdir()
    (tmp_path / "claude").mkdir()
    (tmp_path / "plugins" / "p" / "ui" / "A.qml").write_text(
        'Text { text: qsTr("Tick the box") }\n', encoding="utf-8"
    )
    (tmp_path / "plugins" / "p" / "data" / "h.json").write_text(
        '{"help": "Untick it"}\n', encoding="utf-8"
    )
    (tmp_path / "installer" / "gremlin_platforms.iss").write_text(
        "[Code]\n  L := 'Installing the drivers you ticked.';\n", encoding="utf-8"
    )
    (tmp_path / "claude" / "glossary.md").write_text("", encoding="utf-8")
    monkeypatch.setattr(sys.modules[__name__], "_ROOT", tmp_path)
    found = scan_all()
    assert len(found) == 3, found
    assert any("plugins/p/ui/A.qml" in f for f in found)
    assert any("plugins/p/data/h.json" in f for f in found)
    assert any("installer/gremlin_platforms.iss" in f for f in found)


def test_no_tick_or_profile_running_words_in_reader_text() -> None:
    found = scan_all()
    assert found == [], (
        f"{len(found)} checkbox / profile-running words (use select, selected, "
        "clear, cleared, checkbox; the profile is running):\n" + "\n".join(found)
    )


def test_matcher_reads_rust_and_mcp_strings() -> None:
    """The Rust and Python readers take the literals and skip the comments."""
    rust = (
        'fn f() { help("Tick the box"); help("the tick argument of ssm.test"); }\n'
        '// "Tick" in a comment, and a lifetime <\'a>\n'
    )
    texts = [t for _n, t in rust_texts(rust)]
    assert texts == ["Tick the box", "the tick argument of ssm.test"], texts
    assert find_words(texts[0]), texts[0]
    assert find_words(texts[1]) == [], texts[1]
    py = (
        'def f():\n'
        '    """Tick the box."""\n'
        '    # tick in a comment\n'
        '    return "ticked"\n'
    )
    assert [t for _n, t in py_texts(py)] == ["Tick the box.", "ticked"]
    assert find_words("Untick Memory, 10 ms later"), "a timed tick is no longer exempt"


def test_the_rust_strings_have_no_tick_words() -> None:
    found = scan_rust()
    assert found == [], (
        f"{len(found)} tick words in Rust strings (use select, clear):\n"
        + "\n".join(found)
    )


def test_the_release_draft_has_no_checked_list() -> None:
    draft = (_ROOT / "release-notes" / "DRAFT-next.md").read_text(encoding="utf-8")
    assert "checked list" not in draft.lower()


def test_the_old_tick_action_ids_are_gone() -> None:
    """Tripwire: the renamed action ids (13 S160, no aliases) never come back."""
    old = (
        "copyTo.tick", "drivers.tick", "liveLog.trace.tick", "osc.import.tick",
        "resetDevices.tick", "screenSaver.wake.tick", "sensitivity.copyTo.tick",
        "library.profiles.tickAll", "moduleSetup.tickAll", "osc.import.tickAll",
        "osc.import.tickNone",
    )
    rx = re.compile(r"(?<![\w.])(?:" + "|".join(re.escape(i) for i in old) + r")(?!\w)")
    me = Path(__file__).resolve()
    hits: list[str] = []
    roots = [_ROOT / "native", _ROOT / "qml", _ROOT / "tools", _ROOT / "test"]
    for root in roots:
        for path in sorted(root.rglob("*")):
            if not path.is_file() or path.resolve() == me:
                continue
            if path.suffix not in (".rs", ".qml", ".js", ".py", ".json", ".md"):
                continue
            text = path.read_text(encoding="utf-8", errors="replace")
            for n, line in enumerate(text.splitlines(), 1):
                if rx.search(line):
                    hits.append(f"{_rel(path)}:{n}: {line.strip()[:120]}")
    assert hits == [], "old action ids are back:\n" + "\n".join(hits)
