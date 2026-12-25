# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Reader-facing text follows claude/writing-guide.md (section 8).

Checks Help topics (qml/help/*.js), What's New (release-notes/*.md),
sentence-like string literals in qml/*.qml and the built-in flows' texts
(native/crates/core/src/action_library/starter/*.gflow: What it does, Where to
use it, the How it flows notes and Settings you'll want to change) for: a sentence over 25 words, a
Help paragraph over 3 sentences, a spec or decision number, a filler word, an
exclamation mark, and glossary "instead of" words. Text inside straight
quotes is on-screen text quoted from the program and is not checked."""

from __future__ import annotations

import html
import re
import sys
from pathlib import Path

import pytest

_ROOT = Path(__file__).resolve().parents[2]

MAX_WORDS = 25
MAX_SENTENCES = 3

# Filler words (writing guide): whole words only.
_FILLER = re.compile(
    r"\b(please|simply|just|easily|basically|note that|in order to)\b", re.IGNORECASE
)

# Spec and decision numbers: S123, S39a, D-01-NAME, D-FIXLIST-B4.
_SPEC_REF = re.compile(r"\b(S\d{2,4}[a-z]?|D-[A-Z0-9]+(?:-[A-Z0-9]+)+)\b")

# Glossary "Instead of" words that must not appear in reader text. Kept
# explicit on purpose; extend by hand when the glossary retires another word.
_BANNED = [
    (
        re.compile(r"\bButton Map(s|ping)?\b"),
        "Button Map (now Device Mapping Editor / device map)",
    ),
    (re.compile(r"\bAuto Mapper\b"), "Auto Mapper"),
    (re.compile(r"\bUnmapped\b"), "Unmapped (now: No actions)"),
    (re.compile(r"\bNot bound\b"), "Not bound (now: No actions)"),
    # Glossary row "Unbound item" (D-16-NEXT-BATCH, 70 a): the Binding Flow Editor's map items
    # keep the word ("Unbound items", "Show Unbound Items", the Setup group "Unbound (N)"); an
    # input with none is still No actions.
    (re.compile(r"\bUnbound\b(?! (?:[Ii]tems?|group)\b)(?! \()"), "Unbound (now: No actions)"),
    (re.compile(r"\bwires?\b", re.IGNORECASE), "wire/Wires (now: actions)"),
    (re.compile(r"\bToggle Active\b"), "Toggle Active (now: Run / Stop)"),
    (re.compile(r"\bActivate Gremlin\b"), "Activate Gremlin (now: Run)"),
    (
        re.compile(r"\bRelease notes window\b", re.IGNORECASE),
        "Release notes window (now: What's New)",
    ),
    (re.compile(r"\bChangelog\b", re.IGNORECASE), "Changelog (now: What's New)"),
]

# Genuine exceptions: (area, substring of the sentence) -> reason. Keep empty
# unless a sentence truly must break a rule; give the reason.
ALLOW: dict[tuple[str, str], str] = {
    # The heading is the user's approved wording (spec 01 S253, tour item T15).
    ("help", "Please describe your issue here"): "approved heading, S253 / T15",
    ("news", "Please describe your issue here"): "approved heading, S253 / T15",
}

# Release notes before 2.0.0 describe the old names when they were current
# (and the entry that renames them), so the banned-word check skips them.
_OLD_NEWS = re.compile(r"1\.\d+\.\d+\.md:")

_ABBREV = re.compile(r"\b(e\.g|i\.e|etc|vs|approx|Fig|No)\.", re.IGNORECASE)


def _allowed(area: str, sentence: str) -> bool:
    return any(a == area and s in sentence for (a, s) in ALLOW)


def _sentences(text: str) -> list[str]:
    text = _ABBREV.sub(lambda m: m.group(0).replace(".", "\x00"), text)
    text = re.sub(r"(?<=\d)\.(?=\d)", "\x00", text)  # 2.0.4, 1.5
    text = re.sub(r"(?<=\w)\.(?=\w)", "\x00", text)  # .gmap, file.txt
    parts = re.split(r"(?<=[.!?])\s+(?=[A-Z\"'(\[<])|(?<=[.!?])$", text)
    return [p.replace("\x00", ".").strip() for p in parts if p.strip()]


def _prose(text: str) -> str:
    """Drop quoted on-screen text and inline code, tidy whitespace."""
    text = re.sub(r'"[^"]*"', " ", text)
    text = re.sub(r"“[^”]*”", " ", text)
    text = re.sub(r"`[^`]*`", " ", text)
    return re.sub(r"\s+", " ", text).strip()


def _check(area: str, where: str, block: str, check_count: bool) -> list[str]:
    """Return failure lines for one paragraph or bullet."""
    block = _prose(block)
    out: list[str] = []
    sents = _sentences(block)
    if check_count and len(sents) > MAX_SENTENCES:
        out.append(
            f"{where}: {len(sents)} sentences (max {MAX_SENTENCES}) "
            f"[sentence-count]: {block[:140]}"
        )
    for s in sents:
        if _allowed(area, s):
            continue
        words = len(s.split())
        if words > MAX_WORDS:
            out.append(f"{where}: {words} words (max {MAX_WORDS}) [long-sentence]: {s}")
        if _SPEC_REF.search(s):
            out.append(f"{where}: spec/decision number [spec-ref]: {s}")
        # "just" as a place or time ("just above", "just before") is meant.
        m = _FILLER.search(
            re.sub(r"\bjust (before|above|below|after|now)\b", "", s, flags=re.I)
        )
        if m:
            out.append(f"{where}: filler word '{m.group(0)}' [filler]: {s}")
        if "!" in s:
            out.append(f"{where}: exclamation mark [exclamation]: {s}")
        for rx, label in _BANNED:
            if rx.search(s) and not (area == "news" and _OLD_NEWS.match(where)):
                out.append(f"{where}: banned word {label} [banned-word]: {s}")
    return list(dict.fromkeys(out))


# ---- Help -----------------------------------------------------------------

_STR = re.compile(r'"((?:[^"\\]|\\.)*)"')


def _join_literals(code: str) -> str:
    """Join the string literals of a JS expression. `+` joins them as is; a
    comma (array items such as the Good to know list) starts a new line."""
    out: list[str] = []
    last_end = None
    for m in _STR.finditer(code):
        if last_end is not None and re.search(r"[,)]", code[last_end : m.start()]):
            out.append("\n")
        s = m.group(1).replace('\\"', '"').replace("\\n", " ").replace("\\\\", "\\")
        s = re.sub(r"\\u([0-9a-fA-F]{4})", lambda u: chr(int(u.group(1), 16)), s)
        out.append(s)
        last_end = m.end()
    return "".join(out)


def _help_blocks() -> list[tuple[str, str]]:
    """(where, paragraph text) for every <p> and <li> of every Help topic."""
    blocks: list[tuple[str, str]] = []
    for path in sorted((_ROOT / "qml" / "help").glob("*.js")):
        if path.name == "index.js":
            continue
        src = path.read_text(encoding="utf-8")
        for m in re.finditer(
            r'\bid:\s*"([^"]+)"(.*?)(?=\brelated:|\bid:\s*"|\Z)', src, re.S
        ):
            topic, rest = m.group(1), m.group(2)
            bm = re.search(r"\bbody:(.*)", rest, re.S)
            if not bm:
                continue
            # Concatenated string literals; JS names (_good, _manageModes)
            # stand for fragments of HTML and are skipped.
            body = _join_literals(bm.group(1))
            body = re.sub(
                r"</?(p|li|ul|ol|h\d|table|tr|td|th|thead|tbody|div|br)\b[^>]*>",
                "\n",
                body,
            )
            for piece in body.split("\n"):
                text = html.unescape(re.sub(r"<[^>]+>", "", piece)).strip()
                if text and len(text.split()) > 1:
                    blocks.append((f"{path.name}:{topic}", text))
    return blocks


def test_help_text_follows_guide() -> None:
    fails: list[str] = []
    for where, text in _help_blocks():
        fails += _check("help", where, text, True)
    assert not fails, f"{len(fails)} Help text problems:\n" + "\n".join(fails)


# ---- What's New -------------------------------------------------------------


def _news_blocks() -> list[tuple[str, str]]:
    blocks: list[tuple[str, str]] = []
    for path in sorted((_ROOT / "release-notes").glob("*.md")):
        if path.name == "README.md":
            continue
        for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            s = line.strip()
            if (
                not s
                or s.startswith("#")
                or s.startswith("Released")
                or s.startswith("<!--")
            ):
                continue
            s = re.sub(r"^[-*]\s+", "", s)
            s = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", s)
            s = s.replace("**", "")
            blocks.append((f"{path.name}:{n}", s))
    return blocks


def test_whats_new_follows_guide() -> None:
    fails: list[str] = []
    for where, text in _news_blocks():
        fails += _check("news", where, text, False)
    assert not fails, f"{len(fails)} What's New problems:\n" + "\n".join(fails)


# ---- Built-in flows -----------------------------------------------------------

_FLOW_TEXT = re.compile(
    r"<(description|where-to-use|note|settings-to-change)\b[^>]*>([^<]*)</\1>"
)


def _flow_blocks() -> list[tuple[str, str]]:
    """(where, text) of each built-in flow's description, texts and notes."""
    starter = _ROOT / "native" / "crates" / "core" / "src" / "action_library" / "starter"
    blocks: list[tuple[str, str]] = []
    for path in sorted(starter.glob("*.gflow")):
        src = path.read_text(encoding="utf-8")
        for m in _FLOW_TEXT.finditer(src):
            n = src.count("\n", 0, m.start()) + 1
            blocks.append((f"{path.name}:{n}", html.unescape(m.group(2))))
    return blocks


def test_built_in_flow_text_follows_guide() -> None:
    fails: list[str] = []
    for where, text in _flow_blocks():
        fails += _check("flow", where, text, True)
    assert not fails, f"{len(fails)} built-in flow text problems:\n" + "\n".join(fails)


def test_the_flow_scan_reads_each_text_of_a_built_in(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A long sentence in a flow file's text is found, on its line."""
    starter = tmp_path / "native" / "crates" / "core" / "src" / "action_library" / "starter"
    starter.mkdir(parents=True)
    long = " ".join(["word"] * 26) + "."
    (starter / "01-x.gflow").write_text(
        f"<gremlin-flow>\n<name>{long}</name>\n<description>Fine.</description>\n"
        f"<texts><where-to-use>{long}</where-to-use></texts></gremlin-flow>\n",
        encoding="utf-8",
    )
    monkeypatch.setattr(sys.modules[__name__], "_ROOT", tmp_path)
    fails = [f for w, s in _flow_blocks() for f in _check("flow", w, s, True)]
    assert len(fails) == 1 and fails[0].startswith("01-x.gflow:4: 26 words"), fails


# ---- Window text ------------------------------------------------------------

_QML_STR = re.compile(r'"((?:[^"\\]|\\.)*)"')
_QML_SKIP = re.compile(
    r"^\s*(import |//|id:|objectName:|source:|color:|font\.|property (url|color))"
)


def _qml_sentences() -> list[tuple[str, str]]:
    found: list[tuple[str, str]] = []
    for path in sorted((_ROOT / "qml").rglob("*.qml")):
        if "help" in path.parts:
            continue
        rel = path.relative_to(_ROOT / "qml").as_posix()
        for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            if _QML_SKIP.match(line):
                continue
            for lit in _QML_STR.findall(line):
                lit = lit.replace('\\"', '"')
                if (
                    re.match(r"[A-Z]", lit)
                    and " " in lit
                    and lit[-1] in ".!?"
                    and not re.search(r"[<>{}\\/_]|://", lit)
                ):
                    found.append((f"{rel}:{n}", lit))
    return found


def test_window_text_follows_guide() -> None:
    fails: list[str] = []
    for where, text in _qml_sentences():
        fails += _check("qml", where, text, False)
    assert not fails, f"{len(fails)} window text problems:\n" + "\n".join(fails)


def test_log_files_window_says_show_opens_file_explorer() -> None:
    text = (_ROOT / "qml" / "WindowLogFiles.qml").read_text(encoding="utf-8")
    text = text.replace("\r\n", "\n")
    assert "Show opens File Explorer with the file selected." in text
    assert "Show opens a file." not in text


# ---- Words the glossary retired (after-checkpoint questions 36 and 37) ----------
# The checks above skip text inside quotes (on-screen text quoted from the program), so
# a retired word on the chip, or quoted in Help and What's New, needs its own check.


def _text(rel: str) -> str:
    return (_ROOT / rel).read_text(encoding="utf-8").replace("\r\n", "\n")


def test_the_unplugged_device_chip_reads_not_connected() -> None:
    """Glossary row 69: Not connected ("Unplugged" is in its Instead-of list). The
    row's tool tip sentence ("Not plugged in. Last seen ...") stays."""
    chip = _text("qml/LiveLogTraceList.qml")
    assert 'text: "Not connected"' in chip
    assert 'text: "not plugged in"' not in chip
    help_text = _text("qml/help/tools_live_log.js")
    assert "marked <b>Not connected</b>" in help_text
    assert "marked <b>not plugged in</b>" not in help_text
    draft = _text("release-notes/DRAFT-next.md")
    assert 'with a "Not connected" chip' in draft
    assert 'a "not plugged in" chip' not in draft


def test_the_setup_filter_reads_no_actions() -> None:
    """16 S62 and glossary row 12: the Setup panel's third filter is No actions
    ("Not bound" is for a plugin's game command only, row 425). The key stays
    notBound, so ids and object names are unchanged."""
    panel = _text("qml/FlowSetupPanel.qml")
    assert '["No actions", "notBound"]' in panel
    assert '["Not bound", "notBound"]' not in panel


# "click" is for a step in Help only; a tool tip, an about: line and a release note
# say select. These lines wait for the user's wording or belong to other owners; an
# entry goes when its line is reworded (the test after this one fails if it is stale).
_WAITS = "question 37 a): the wording waits for the user"
_OTHER = "not among question 37's four places: another owner's file"
_CLICK_PENDING: dict[tuple[str, str], str] = {
    ("qml/DialogSaveDiagnostics.qml", "The heading clicked"): _WAITS,
    ("release-notes/DRAFT-next.md", "Clicks now reach the right row"): _WAITS,
    ("qml/DeviceMapColorPopup.qml", "a click outside closes"): _OTHER,
    ("qml/DeviceMapOptionsWindow.qml", "when you click elsewhere"): _OTHER,
    ("qml/ShortcutsWindow.qml", "when you click elsewhere"): _OTHER,
    ("qml/SidePanel.qml", "when you click the map"): _OTHER,
    ("qml/OscPage.qml", "as a click does"): _OTHER,
}
_CLICK = re.compile(r"\bclick(?:s|ed|ing)?\b", re.IGNORECASE)
_TIP_OR_ABOUT = re.compile(r"\b(?:ToolTip\.text|about)\s*:")


def _click_lines() -> list[tuple[str, str]]:
    """(file, line) for every QML tool tip or about: line and every line of the draft
    release notes that has a click word."""
    found: list[tuple[str, str]] = []
    for path in sorted((_ROOT / "qml").rglob("*.qml")):
        rel = path.relative_to(_ROOT).as_posix()
        for line in _text(rel).splitlines():
            if _TIP_OR_ABOUT.search(line) and _CLICK.search(line):
                found.append((rel, line.strip()))
    for line in _text("release-notes/DRAFT-next.md").splitlines():
        if _CLICK.search(line):
            found.append(("release-notes/DRAFT-next.md", line.strip()))
    return found


def test_click_is_not_used_in_tool_tips_about_lines_and_release_notes() -> None:
    fails = [
        f"{rel}: {line[:140]}"
        for rel, line in _click_lines()
        if not any(f == rel and sub in line for (f, sub) in _CLICK_PENDING)
    ]
    assert not fails, "click (the glossary says select):\n" + "\n".join(fails)


def test_every_pending_click_line_still_exists() -> None:
    lines = _click_lines()
    stale = [
        key
        for key in _CLICK_PENDING
        if not any(key[0] == rel and key[1] in line for rel, line in lines)
    ]
    assert not stale, f"reworded already, remove from _CLICK_PENDING: {stale}"
