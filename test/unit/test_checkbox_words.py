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
qml/help/*.js, release-notes/DRAFT-next.md, the Idea and Use columns of
claude/glossary.md and the spec statements (lines starting "- **S") in
claude/program-map/*.md.

Allowed: text inside backticks (internal names such as `ticked`), a
"(was: ...)" history part, and a real timer or clock tick (a tick next to
timer, clock, recovery, encoder, heartbeat, interval, per second or a number
with ms). The source
files are read as text; no Qt is needed.
"""

from __future__ import annotations

import re
import sys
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
    r"|\b\d+(?:\.\d+)?\s*ms\b"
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
}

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
    notes = _ROOT / "release-notes" / "DRAFT-next.md"
    if notes.exists():
        for n, line in enumerate(_read(notes).splitlines(), 1):
            add(f"{_rel(notes)}:{n}", line)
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
        "a 15 ms tick, then 0.5 ms ticks",
        "Select and clear instead of tick and untick.",
        "no run of the test",
        "If a run didn't end cleanly, the next start warns",
        "the last run ended cleanly",
        "the old wording (was: needs a run)",
        'user: "needs a run"',
        "never `needs a run`",
        "the profile is running",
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
