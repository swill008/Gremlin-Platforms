# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Reader-facing text follows claude/writing-guide.md (section 8).

Checks Help topics (qml/help/*.js), What's New (release-notes/*.md) and
sentence-like string literals in qml/*.qml for: a sentence over 25 words, a
Help paragraph over 3 sentences, a spec or decision number, a filler word, an
exclamation mark, and glossary "instead of" words. Text inside straight
quotes is on-screen text quoted from the program and is not checked."""

from __future__ import annotations

import html
import re
from pathlib import Path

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
    (re.compile(r"\bUnbound\b"), "Unbound (now: No actions)"),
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
