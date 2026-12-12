# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes expected.json (and the two character tables) for core::search_query.

Run from the repository root with the project's Python and a temporary
USERPROFILE (nothing here reads the program's data folder):

    python native/crates/core/src/search_query/testdata/make_search_query.py

Every case is what gremlin/search_query.py answers; the Rust port must give the
same parse results, scores (as the same f64), spans, order and texts.
The label lookups the program supplies (references.input_label and
device_name) are replaced by the fixed rules written in `fake_label` and
`fake_device` below; core::search_query's tests use the same rules.
"""

from __future__ import annotations

import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[5]
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import search_query as sq  # noqa: E402


class Row:
    """The attributes of gremlin/search_index.py SearchRow the query reads."""

    def __init__(self, **kw: object) -> None:
        for k, v in kw.items():
            setattr(self, k, v)


def row(**kw: object) -> dict:
    base = {
        "input_label": "",
        "custom_name": "",
        "action_name": "",
        "action_tag": "",
        "text": "",
        "notes": [],
        "targets": [],
        "target_keys": [],
        "mode": "Default",
        "device_name": "",
        "source_name": "",
        "kinds": [],
    }
    base.update(kw)
    return base


ROWS = [
    row(
        input_label="Button 1",
        custom_name="Gear toggle",
        action_name="Map to vJoy",
        action_tag="map-to-vjoy",
        text="Button 1 -> vJoy 1 Button 3",
        targets=["vJoy 1 Button 3"],
        target_keys=[["vjoy", 1, 1, 3]],
        device_name="T.16000M Joystick",
        source_name="DCS",
        kinds=["vjoy"],
    ),
    row(
        input_label="X Axis",
        action_name="Response Curve",
        action_tag="response-curve",
        text="X Axis curve",
        notes=["Make the roll gentle", "check the deadzone"],
        device_name="T.16000M Joystick",
        source_name="DCS",
        mode="Combat",
    ),
    row(
        input_label="F5",
        custom_name="Quick save",
        action_name="Map to Keyboard",
        action_tag="map-to-keyboard",
        text="F5 -> F5",
        targets=["Keyboard F5"],
        target_keys=[["input", "keyboard-guid", 3, [63, False]]],
        device_name="Keyboard",
        source_name="MSFS",
        kinds=["key"],
    ),
    row(
        input_label="Button 12",
        action_name="Send OSC",
        action_tag="send-osc",
        text="OSC /fader1",
        targets=["OSC lights /fader1"],
        target_keys=[["osc-out", "lights", "/fader1"]],
        device_name="OSC",
        source_name="Lights",
        kinds=["osc"],
    ),
    row(
        input_label="Button 5",
        action_name="Map to Xbox 360",
        action_tag="map-to-xbox",
        text="Button 5 -> A",
        targets=["Xbox 360 Controller A"],
        target_keys=[["xbox", 1, "A"]],
        device_name="Gamepad",
        source_name="Pad",
        mode="Menu Mode",
    ),
    row(
        input_label="Hat 1 Up",
        action_name="Change Mode",
        action_tag="change-mode",
        text="Hat 1 Up switches to Combat",
        targets=["Mode Combat"],
        target_keys=[["mode", "Combat"]],
        device_name="Thrustmaster Warthog",
        source_name="DCS",
    ),
    row(
        input_label="Button 2",
        custom_name="Straße ﬁx",
        action_name="Map to Mouse",
        action_tag="map-to-mouse",
        text="Button 2 -> Mouse Left",
        targets=["Mouse Left"],
        target_keys=[["mouse", "Left"]],
        device_name="Mouse",
        source_name="Desk",
        kinds=["mouse"],
    ),
    row(
        input_label="Button 7",
        custom_name="İstanbul Toggle",
        action_name="Toggle the Landing Gear",
        action_tag="toggle",
        text="CamelCaseWord and snake_case_word 123",
        device_name="Joystick Ünïcode ΣΑΣ",
        source_name="Flight Sim",
    ),
    row(
        input_label="Slider 1",
        action_name="Load Profile",
        action_tag="load-profile",
        targets=["Space Game"],
        target_keys=[["profile", "C:\\profiles\\Space Game.xml"]],
        device_name="Throttle",
        source_name="Space Game",
        kinds=["profile"],
    ),
    row(
        input_label="Button 20",
        action_name="Text to Speech",
        text="toggle the lights",
        notes=["Say: toggle gear", "tggl"],
        device_name="Throttle",
        source_name="DCS (open)",
        mode="Landing",
    ),
    row(),
    row(custom_name="a", device_name="b"),
    row(
        input_label="日本語ボタン",
        custom_name="中文名字",
        action_name="Button",
        device_name="Joystick",
        source_name="Λάμδα",
    ),
    row(
        input_label="Button 3",
        action_name="Map to vJoy",
        action_tag="map-to-vjoy",
        targets=["vJoy 2 X Axis", "vJoy 2 Y Axis", "Mode Default", "Action x"],
        target_keys=[
            ["vjoy", 2, 2, 1],
            ["vjoy", 2, 2, 2],
            ["mode", "Default"],
            ["action", "x"],
        ],
        device_name="T.16000M Joystick",
        source_name="MSFS",
        kinds=["vjoy"],
    ),
    row(
        input_label="Wheel Up",
        action_name="Map to Keyboard",
        text="aaa bbb aaa",
        targets=[],
        target_keys=[["input", "dev-guid", 2, 1], ["vjoy"]],
        device_name="X-Wing Throttle",
        source_name="aXb",
        kinds=["key", "osc"],
        mode="aXb Mode",
    ),
    row(
        input_label="Kelvin K k ſ s ß ẞ ı İ i I",
        custom_name="σ ς Σ µ μ ǆ ǅ Ǆ ι ͅ",
        action_name="e\u0301 caf\u00e9 _x 3 \u0663 \u00b2 \u2167",
        text="ab_c d-e f.g",
        device_name="ΐ ΐ",
        source_name="Kx",
    ),
]

QUERIES = [
    "",
    " ",
    "   ",
    "a",
    "b",
    "A",
    "x",
    "ab",
    "gr tog",
    "gear",
    "Gear toggle",
    "toggle",
    "TOGGLE",
    "tggl",
    "tgg",
    "tg",
    "gt",
    "gtl",
    "gear tog",
    "tog gear",
    "button",
    "button 3",
    "Button 1",
    "btn",
    "bttn 1",
    "but1",
    "b1",
    "vjoy",
    "vjoy 1",
    "vJoy 1 Button 3",
    "xaxis",
    "x axis",
    "X Axis",
    "axis x",
    "deadzone",
    "deadzon",
    "deadzoen",
    "roll",
    "rol gentle",
    "gentle roll",
    "F5",
    "f5",
    "quick",
    "qick save",
    "save",
    "osc",
    "/fader1",
    "fader",
    "fader1",
    "lights",
    "xbox",
    "Xbox 360",
    "controller",
    "ctrl a",
    "hat",
    "hat up",
    "Hat 1 Up",
    "combat",
    "mode",
    "thrustmaster",
    "warthog",
    "thrust",
    "straße",
    "strasse",
    "STRASSE",
    "ß",
    "ﬁx",
    "fix",
    "FIX",
    "istanbul",
    "İstanbul",
    "i̇stanbul",
    "toggle landing",
    "landing gear",
    "land gr",
    "camelcase",
    "camel",
    "CamelCase",
    "Word",
    "word",
    "snake",
    "snake_case",
    "case_word",
    "123",
    "12",
    "1",
    "ünï",
    "ünïcode",
    "unicode",
    "ΣΑΣ",
    "σας",
    "σασ",
    "日本語",
    "日本",
    "ボタン",
    "中文",
    "名字",
    "λάμδα",
    "Λάμδα",
    "dcs",
    "DCS (open)",
    "(open)",
    "open",
    "msfs",
    "flight sim",
    "fsim",
    "space game",
    "space",
    "profile",
    "spacegame",
    "xyz",
    "zzzz",
    "qqq",
    "q",
    "é",
    "e",
    "ee",
    "aaa",
    "aaa bbb",
    "bbb aaa",
    "aXb",
    "axb",
    "AXB",
    "xb",
    "ab ab ab",
    "a b",
    "aa",
    "a a",
    "T.16000M",
    "t16000",
    "t.16",
    "16000m",
    "joystick",
    "joy",
    "jstk",
    "jstick",
    "throttle",
    "thr",
    "thrtl",
    "wheel",
    "wheel up",
    "x-wing",
    "xwing",
    "x wing",
    "X-W",
    "key:F5",
    'key:"F5"',
    "key:f5",
    "key:",
    "key:F",
    'key:"Quick save"',
    "key:quick",
    "key:button",
    "key:wheel",
    "vjoy:",
    "vjoy:1",
    'vjoy:"vJoy 1 Button 3"',
    "vjoy:button",
    "vjoy:axis",
    "vjoy:vJoy",
    'vjoy:"vJoy 2 X"',
    "xbox:A",
    "xbox:",
    "xbox:a",
    "xbox:controller",
    "osc:/fader1",
    "osc:fader",
    "osc:",
    "osc:lights",
    "osc:button",
    "osc:Button 12",
    "mouse:Left",
    "mouse:left",
    "mouse:",
    "mouse:l",
    "mode:Combat",
    "mode:combat",
    "mode:",
    "mode:default",
    "mode:Default",
    'mode:"Menu Mode"',
    "mode:menu",
    "profile:DCS",
    "profile:",
    "profile:dcs",
    'profile:"Space Game"',
    "profile:space",
    "profile:msfs",
    "device:T.16000M",
    'device:"T.16000M"',
    'device:"T.16000M Joystick"',
    "device:",
    "device:throttle",
    "device:keyboard",
    "device:key",
    "device:x-wing",
    "action:Map",
    'action:"Map to vJoy"',
    "action:map-to-vjoy",
    "action:",
    "action:toggle",
    "action:tog",
    "action:action",
    "action:x",
    "KEY:F5",
    "Vjoy:1",
    "Device:throttle",
    "Mode:Combat",
    "device:throttle toggle",
    "toggle device:throttle",
    "mode:Combat roll",
    "gear vjoy:1",
    "vjoy:1 key:F5",
    "profile:DCS mode:Combat",
    "device:T.16000M mode:Default",
    "foo:bar",
    "foo:",
    "foo: bar",
    "foo:bar baz",
    'foo:"bar baz"',
    "a:b:c",
    "http://x",
    "C:\\path",
    "10:30",
    "-x",
    "a-b:c",
    "a-b:",
    "_x:y",
    "1a:b",
    "é:é",
    "key:é",
    '"gear toggle"',
    '"gear',
    '"',
    '""',
    'gear "toggle',
    '"gear" toggle',
    '"a b" c',
    'x"y"z',
    'a"b c"d',
    '"gear"toggle',
    "key:F5key:F5",
    'key:"F5"vjoy:1',
    'device:"abc',
    'device:""',
    'device:"" gear',
    'foo:""',
    'foo:"x y"',
    'key:"',
    "  gear   toggle  ",
    "\tgear\ttoggle",
    "gear\u00a0toggle",
    "gear\u3000toggle",
    "gear\u200btoggle",
    "gear\nVjoy:1",
    "gear\x1ctoggle",
    "gear\x85x",
    ".*",
    "^B",
    "B.*3",
    "(Button|Axis)",
    "[A-Z]",
    "Button \\d+",
    "\\bgear\\b",
    "^$",
    "(",
    ")",
    "(a",
    "a)",
    "[",
    "[a",
    "[]",
    "[^]",
    "*",
    "+",
    "?",
    "a**",
    "a*?",
    "a*+",
    "a{2,1}",
    "a{2}",
    "a{,}",
    "a{",
    "{",
    "\\",
    "\\q",
    "\\z",
    "\\d",
    "[z-a]",
    "[a-z]",
    "(?P<n>a)",
    "(?<n>a)",
    "(?z)",
    "(?i)gear",
    "(?:x)",
    "(?=B)",
    "(?<=B)b",
    "^*",
    "$*",
    "\\b*",
    "(*)",
    "|",
    "a|",
    "|a",
    "()",
    "(|)",
    "x*",
    "x*y",
    ".",
    "..",
    "a.b",
    "\\.",
    "\\w+",
    "\\W",
    "\\s",
    "\\S+",
    "[[]",
    "[\\d]",
    "[\\q]",
    "[\\B]",
    "(?#c)gear",
    "(?#c",
    "ß+",
    "İ",
    "(a)\\1",
    "\\1",
    "a{1}{2}",
    "a{4294967296}",
    "a{4294967295}",
    "(?i)GEAR",
    "(?-i:gear)",
    "(?i:gear) x",
    "(?a)gear",
    "(?<=a)b",
    "(?<=a*)b",
    "(?<=a|bc)x",
    "(a)?(?(1)b|c)",
    "(?(1)b|c)",
    "(?(1)b|c|d)",
    "(a*?)\\1",
    "\\w+",
    "\\W+",
    "\\bgear\\b",
    "\\Bear",
    "k",
    "\u212a",
    "ſ",
    "ß",
    "ẞ",
    "ı",
    "I",
    "σ",
    "µ",
    "[^a-z]",
    "[\\w-]+",
]

# Flags to run each query with: every query plain; a subset with each toggle.
FLAGS = [
    (False, False, False),
    (True, False, False),
    (False, True, False),
    (False, False, True),
    (True, True, False),
    (True, False, True),
    (False, True, True),
    (True, True, True),
]


def fake_ref(kind: int, ident: object) -> str:
    if kind == 99:
        raise ValueError("no label")
    return f"L<{kind}:{ident}>"


def fake_label(kind: object, ident: object) -> str:
    try:
        return fake_ref(int(kind), ident)  # type: ignore[arg-type]
    except Exception:  # noqa: BLE001
        return f"{kind} {ident}"


def fake_device(guid: object) -> str:
    try:
        if guid == "bad":
            raise ValueError("no device")
        return f"D<{guid}>" if guid != "empty" else str(guid)
    except Exception:  # noqa: BLE001
        return str(guid)


sq._input_label = fake_label  # type: ignore[assignment]
sq._device_name = fake_device  # type: ignore[assignment]


def to_row(d: dict) -> Row:
    return Row(
        **{
            k: (
                tuple(tuple(x) if isinstance(x, list) else x for x in v)
                if k == "target_keys"
                else (tuple(v) if isinstance(v, list) else v)
            )
            for k, v in d.items()
        }
    )


def py_rows() -> list[Row]:
    return [to_row(d) for d in ROWS]


def match_json(m: sq.Match | None) -> object:
    if m is None:
        return None
    return {
        "score": repr(m.score),
        "spans": [[k, [list(s) for s in v]] for k, v in m.spans.items()],
    }


def parse_json(q: sq.Query) -> dict:
    return {
        "text": q.text,
        "error": q.error,
        "terms": [
            {
                "text": t.text,
                "prefix": t.prefix,
                "folded": t.folded,
                "pattern": t.pattern is not None,
            }
            for t in q.terms
        ],
    }


def main() -> None:
    rows = py_rows()
    cases = []
    for qi, text in enumerate(QUERIES):
        for case, word, regex in FLAGS:
            # Whole-word patterns are slow to compile: every third query, and the
            # regular-expression tail of the list, run them.
            if word and qi % 3 and qi < len(QUERIES) - 60:
                continue
            q = sq.parse(text, case, word, regex)
            matches = []
            for i, r in enumerate(rows):
                m = sq.match(r, q)
                if m is not None:
                    matches.append([i, match_json(m)])
            cases.append(
                {
                    "q": text,
                    "case": case,
                    "word": word,
                    "regex": regex,
                    "parse": parse_json(q),
                    "matches": matches,
                }
            )

    tokens = [[t, [list(p) for p in sq.tokens(t)]] for t in QUERIES]

    key_cases = [
        ["vjoy", 1, 1, 3],
        ["vjoy", 1, 99, 3],
        ["vjoy", 1],
        ["vjoy"],
        ["xbox", 1, "A"],
        ["xbox", 2, "B"],
        ["xbox", "2", "B"],
        ["xbox", "x", "B"],
        ["xbox", True, "B"],
        ["xbox", 1],
        ["input", "g", 2, 5],
        ["input", "g", 99, [1, True]],
        ["input", "bad", 2, 5],
        ["input", "empty", 2, 5],
        ["input", 7, "3", 5],
        ["input", "g", "z", 5],
        ["input", "g", 2],
        ["mode", "Combat"],
        ["mode"],
        ["action", "Map"],
        ["action"],
        ["action", 5],
        ["osc-out", "t", "/a"],
        ["osc-out", "", "/a"],
        ["osc-out", "t", ""],
        ["osc-out", " t ", " /a "],
        ["osc-out", "t"],
        ["mouse", "Left"],
        ["mouse"],
        ["profile", "C:\\a\\b.xml"],
        ["profile", "C:/a/b.tar.gz"],
        ["profile", "b"],
        ["profile", ".hidden"],
        ["profile", "..x.y"],
        ["profile", "dir\\"],
        ["profile", "C:b.xml"],
        ["profile", ""],
        ["profile", "a.b\\c"],
        ["profile", "a.b/c.d."],
        ["profile"],
        ["profile", 5],
        ["unknown", 1, "x"],
        ["unknown"],
        [],
        ["mode", None],
        ["vjoy", 1, 1, [3, False]],
        [5, 6],
        [None],
    ]
    display = [
        [k, sq.display(tuple(tuple(x) if isinstance(x, list) else x for x in k))]
        for k in key_cases
    ]

    prefix_texts = []
    for name in sq.PREFIXES:
        for i, r in enumerate(rows):
            prefix_texts.append([name, i, [list(t) for t in sq.prefix_texts(name, r)]])

    pairs = [
        ("", ""),
        ("a", ""),
        ("", "abc"),
        ("abc", "abc"),
        ("abc", "acb"),
        ("abc", "bac"),
        ("kitten", "sitting"),
        ("toggle", "togle"),
        ("toggle", "toggel"),
        ("gear", "gaer"),
        ("gear", "geer"),
        ("button", "buton"),
        ("ab", "ba"),
        ("abcd", "badc"),
        ("ca", "abc"),
        ("straße", "strasse"),
        ("日本語", "日本"),
        ("axis", "axes"),
        ("abcdefgh", "abcdefghijklmnop"),
        ("xyz", "zyx"),
        ("deadzone", "deadzoen"),
    ]
    dist = []
    for a, b in pairs:
        for limit in (0, 1, 2, 3, 99):
            dist.append([a, b, limit, sq.distance(a, b, limit)])

    vocab_a = [
        "Button 1",
        "Gear toggle",
        "Map to vJoy",
        "T.16000M Joystick",
        "DCS",
        "Quick save",
        "Throttle",
        "deadzone",
        "Combat",
        "Default",
        "Menu Mode",
        "Straße",
        "X-Wing",
        "snake_case",
        "/fader1",
        "a.b/c+d",
    ]
    vocab_b = ["toggle", "tangle", "gear", "gears", "beer", "gaer"]
    vocab_c = ["", " ", "x"]
    vocabs = [vocab_a, vocab_b, vocab_c, [], vocab_a + vocab_b]
    dtexts = [
        "gaer",
        "gaer toggel",
        "deadzoen",
        "Gear toggle",
        "buton 1",
        "buton",
        "vjoy:buton",
        'device:"T.16000M Joystik"',
        'device:"Throtle"',
        "mode:Combet",
        "mode:combat",
        "foo:bar",
        "strase",
        "straße",
        "xwing",
        "x-wing",
        "dcss",
        "ab",
        "abc",
        "qqqqqqq",
        "",
        " ",
        "togle gaer",
        'key:"quik save"',
        '"gaer toggel"',
        'profile:"DSC"',
        "dzone",
        "deadzon",
        "tangel",
        "begr",
    ]
    dym = []
    for vi, v in enumerate(vocabs):
        for t in dtexts:
            dym.append([vi, t, sq.did_you_mean(t, v)])

    stexts = [
        "",
        " ",
        "g",
        "G",
        "ge",
        "gear",
        "Gear ",
        "gear t",
        "gear tog",
        "k",
        "ke",
        "key",
        "key:",
        "key:F",
        "vj",
        "vjoy:",
        "vjoy:1",
        'vjoy:"',
        'vjoy:"vJ',
        "device:t",
        'device:"T',
        'device:"T.1',
        "mo",
        "mode:",
        "mode:C",
        "pro",
        "profile:D",
        "a",
        "ac",
        "x",
        "x-",
        "ß",
        "STR",
        "str",
        "foo bar m",
        "foo bar mo",
        "m",
        "e",
        "dead",
        ":",
        '"',
        "action:",
        "action:M",
        'action:"Map',
    ]
    recents = [
        [],
        ["gear toggle", "key:F5", "Gear", "vjoy:1", "gear toggle"],
        ["Key:F5", "mode:Combat", "x", "gear", "gear tog"],
    ]
    sugg = []
    for vi, v in enumerate(vocabs):
        for ri, rc in enumerate(recents):
            for t in stexts:
                for limit in (8, 2):
                    sugg.append([vi, ri, t, limit, sq.suggestions(t, v, rc, limit)])

    # Prefix popup lines, in order.
    popup = [[k, line] for k, (_, line) in sq.PREFIXES.items()]

    def ranges_of(cps: list[int]) -> str:
        ranges: list[list[int]] = []
        for cp in cps:
            if ranges and ranges[-1][1] == cp - 1:
                ranges[-1][1] = cp
            else:
                ranges.append([cp, cp])
        return "\n".join(f"{a:x} {b:x}" for a, b in ranges) + "\n"

    # ---- the regular-expression translation (core::search_query::pyre) ----
    import _sre  # pyright: ignore[reportMissingImports]
    import re as _re
    from re._casefix import _EXTRA_CASES

    cps_all = [c for c in range(0x110000) if not 0xD800 <= c <= 0xDFFF]
    group_of: dict[int, int] = {}
    for key, extras in _EXTRA_CASES.items():
        for member in (key, *extras):
            group_of.setdefault(member, key)

    def key_group(ch: int) -> int:
        low = int(_sre.unicode_tolower(ch))
        return group_of.get(low, low)

    classes: dict[int, list[int]] = {}
    for ch in cps_all:
        classes.setdefault(key_group(ch), []).append(ch)
    multi = [m for m in classes.values() if len(m) > 1]
    uncased = sorted(
        m for members in multi for m in members if not _sre.unicode_iscased(m)
    )
    # Check against Python itself: a cased literal matches exactly its class.
    import random

    rnd = random.Random(1)
    for members in multi:
        for c in members:
            if c in uncased:
                continue
            for x in members:
                assert _re.fullmatch(_re.escape(chr(c)), chr(x), _re.I), (c, x)
            for x in rnd.sample(cps_all, 12):
                assert (x in members) == bool(
                    _re.fullmatch(_re.escape(chr(c)), chr(x), _re.I)
                ), (c, x)
    (HERE / "python_icase.txt").write_text(
        "".join(
            "C " + " ".join(f"{m:x}" for m in members) + "\n"
            for members in sorted(multi)
        )
        + "U "
        + " ".join(f"{m:x}" for m in uncased)
        + "\n",
        encoding="utf-8",
        newline="\n",
    )
    (HERE / "python_word.txt").write_text(
        ranges_of([c for c in cps_all if chr(c).isalnum() or c == 0x5F]),
        encoding="utf-8",
        newline="\n",
    )
    (HERE / "python_digit.txt").write_text(
        ranges_of([c for c in cps_all if chr(c).isdecimal()]),
        encoding="utf-8",
        newline="\n",
    )

    # ---- Unicode names for \N{name} (Python 3.13's unicodedata) ----
    import gzip
    import unicodedata

    names: list[str] = []
    algorithmic: dict[str, list[list[int]]] = {}
    for cp in cps_all:
        name = unicodedata.name(chr(cp), "")
        if not name:
            continue
        head, _, tail = name.rpartition("-")
        if head and tail in (f"{cp:04X}", f"{cp:05X}") and len(tail) >= 4:
            spans = algorithmic.setdefault(head, [])
            if spans and spans[-1][1] == cp - 1:
                spans[-1][1] = cp
            else:
                spans.append([cp, cp])
            continue
        names.append(f"{cp:x} {name}")
    candidates = (
        "NULL|START OF HEADING|START OF TEXT|END OF TEXT|END OF TRANSMISSION|ENQUIRY"
        "|ACKNOWLEDGE|ALERT|BACKSPACE|CHARACTER TABULATION|HORIZONTAL TABULATION"
        "|LINE FEED|NEW LINE|END OF LINE|LINE TABULATION|VERTICAL TABULATION|FORM FEED"
        "|CARRIAGE RETURN|SHIFT OUT|LOCKING-SHIFT ONE|SHIFT IN|LOCKING-SHIFT ZERO"
        "|DATA LINK ESCAPE|DEVICE CONTROL ONE|DEVICE CONTROL TWO|DEVICE CONTROL THREE"
        "|DEVICE CONTROL FOUR|NEGATIVE ACKNOWLEDGE|SYNCHRONOUS IDLE"
        "|END OF TRANSMISSION BLOCK|CANCEL|END OF MEDIUM|SUBSTITUTE|ESCAPE"
        "|INFORMATION SEPARATOR FOUR|FILE SEPARATOR|INFORMATION SEPARATOR THREE"
        "|GROUP SEPARATOR|INFORMATION SEPARATOR TWO|RECORD SEPARATOR"
        "|INFORMATION SEPARATOR ONE|UNIT SEPARATOR|DELETE|NUL|SOH|STX|ETX|EOT|ENQ|ACK"
        "|BEL|BS|HT|LF|NL|EOL|VT|FF|CR|SO|SI|DLE|DC1|DC2|DC3|DC4|NAK|SYN|ETB|CAN|EM"
        "|SUB|ESC|FS|GS|RS|US|SP|DEL|PADDING CHARACTER|HIGH OCTET PRESET"
        "|BREAK PERMITTED HERE|NO BREAK HERE|INDEX|NEXT LINE|START OF SELECTED AREA"
        "|END OF SELECTED AREA|CHARACTER TABULATION SET|HORIZONTAL TABULATION SET"
        "|CHARACTER TABULATION WITH JUSTIFICATION"
        "|HORIZONTAL TABULATION WITH JUSTIFICATION|LINE TABULATION SET"
        "|VERTICAL TABULATION SET|PARTIAL LINE FORWARD|PARTIAL LINE DOWN"
        "|PARTIAL LINE BACKWARD|PARTIAL LINE UP|REVERSE LINE FEED|REVERSE INDEX"
        "|SINGLE SHIFT TWO|SINGLE-SHIFT-2|SINGLE SHIFT THREE|SINGLE-SHIFT-3"
        "|DEVICE CONTROL STRING|PRIVATE USE ONE|PRIVATE USE TWO|SET TRANSMIT STATE"
        "|CANCEL CHARACTER|MESSAGE WAITING|START OF GUARDED AREA"
        "|START OF PROTECTED AREA|END OF GUARDED AREA|END OF PROTECTED AREA"
        "|START OF STRING|SINGLE GRAPHIC CHARACTER INTRODUCER"
        "|SINGLE CHARACTER INTRODUCER|CONTROL SEQUENCE INTRODUCER|STRING TERMINATOR"
        "|OPERATING SYSTEM COMMAND|PRIVACY MESSAGE|APPLICATION PROGRAM COMMAND"
        "|PAD|HOP|BPH|NBH|IND|NEL|SSA|ESA|HTS|HTJ|VTS|PLD|PLU|RI|SS2|SS3|DCS|PU1|PU2"
        "|STS|CCH|MW|SPA|EPA|SOS|SGCI|SCI|CSI|ST|OSC|PM|APC|NBSP|SHY|NNBSP|MMSP"
        "|ZWSP|ZWNJ|ZWJ|LRM|RLM|LRE|RLE|PDF|LRO|RLO|WJ|ZWNBSP|BOM|CGJ|FVS1|FVS2"
        "|FVS3|MVS|ALM|VS1|VS2|VS3|VS4|VS5|VS6|VS7|VS8|VS9|VS10|VS11|VS12|VS13|VS14"
        "|VS15|VS16|LRI|RLI|FSI|PDI|BYTE ORDER MARK"
    ).split("|")
    seen = {line.split(" ", 1)[1] for line in names}
    for cand in candidates:
        try:
            ch = unicodedata.lookup(cand)
        except KeyError:
            continue
        if len(ch) == 1 and cand not in seen:
            seen.add(cand)
            names.append(f"{ord(ch):x} {cand}")
    # unicodedata.name() has no Tangut names, but lookup() builds them: probe it.
    for cp in [*range(0x17000, 0x18B00), *range(0x18D00, 0x18D90)]:
        try:
            found = unicodedata.lookup(f"TANGUT IDEOGRAPH-{cp:05X}")
        except KeyError:
            continue
        spans = algorithmic.setdefault("TANGUT IDEOGRAPH", [])
        if ord(found) == cp:
            if spans and spans[-1][1] == cp - 1:
                spans[-1][1] = cp
            else:
                spans.append([cp, cp])
    names.extend(
        f"R {head} {first:x} {last:x}"
        for head, spans in sorted(algorithmic.items())
        for first, last in spans
    )
    for line in rnd.sample(names, 3000):
        if line.startswith("R "):
            continue
        hex_cp, name = line.split(" ", 1)
        assert ord(unicodedata.lookup(name)) == int(hex_cp, 16), line
    for head, spans in algorithmic.items():
        for first, last in spans:
            for cp in (first, last):
                size = 4 if cp < 0x10000 else 5
                assert ord(unicodedata.lookup(f"{head}-{cp:0{size}X}")) == cp
    with (HERE / "python_names.gz").open("wb") as raw:
        with gzip.GzipFile(
            filename="", mode="wb", fileobj=raw, mtime=0, compresslevel=9
        ) as z:
            z.write(("\n".join(names) + "\n").encode("utf-8"))

    ptexts = [
        "gear",
        "Gear GEAR",
        "Kelvin K k \u212a",
        "ſ s S ß ẞ ss SS",
        "ı İ i I",
        "σ ς Σ",
        "µ μ Μ",
        "ǆ ǅ Ǆ",
        "ι ͅ Ι ι ΐ",
        "e\u0301 café",
        "_x_ 3 \u0663 \u00b2 \u2167",
        "ab_c d-e f.g",
        "a b  c",
        "aaa",
        "AaAa",
        "bcx abx",
        "bx cx ab",
        "xyz",
        "",
        " ",
        "ab\ncd\n",
        "12 3.4",
        "Ünï",
        "日本 語",
        "k\u212aK",
    ]
    ppatterns = [
        "i",
        "I",
        "\u0130",
        "\u0131",
        "k",
        "K",
        "\u212a",
        "s",
        "S",
        "\u017f",
        "\u00df",
        "\u1e9e",
        "ss",
        "\u03c3",
        "\u03c2",
        "\u03a3",
        "\u00b5",
        "\u03bc",
        "\u01c6",
        "\u01c5",
        "\u01c4",
        "\u03b9",
        "\u0345",
        "\u0390",
        "[a-z]",
        "[A-Z]",
        "[^a-z]",
        "[^k]",
        "[\u0130]",
        "[i-k]",
        "[\u03c3-\u03c9]",
        "(?i)x",
        "(?i)K",
        "(?i:k)K",
        "(?-i:k)",
        "(?i:k)",
        "(?a)i",
        "(?ai)\u0131",
        "(?ai)k",
        "(?ai)\u212a",
        "(?a)\\w+",
        "(?a)\\bx",
        "(?i)(?-i:g)ear",
        "\\w",
        "\\w+",
        "\\W",
        "\\W+",
        "\\b",
        "\\B",
        "\\bx",
        "\\Bx",
        "x\\b",
        "x\\B",
        "a\\Bb",
        "\\b\\w+\\b",
        "[\\w]",
        "[\\W]",
        "[^\\w]",
        "[\\w-]+",
        "[^\\W]",
        "\\d",
        "\\D",
        "[\\d]",
        "\\d+",
        "\\s",
        "\\S+",
        "[\\s]",
        "\\s+",
        "\\A\\w",
        "\\w\\Z",
        "^\\w",
        "\\w$",
        "(?m)^a",
        "(?m)b$",
        "(?s).",
        ".",
        "a$",
        "^a",
        "(?=a)",
        "(?<=a)b",
        "(?<!a)b",
        "(?<=ab)c",
        "(?<=a|bc)x",
        "(?<=a*)x",
        "(?<=a{2})x",
        "(?<=a{1,2})x",
        "(?<!a+)x",
        "(?<=(a))b",
        "(?<=a(?=b))b",
        "(?<=(?:a|b))x",
        "(?<=a|b)x",
        "(?<=\\w)x",
        "(?<=[ab])x",
        "(?<=a?)x",
        "(?<=x)(?<=a|bc)",
        "(a)\\1",
        "(?<=(a)\\1)b",
        "(?<=\\1(a))b",
        "(a)?(?(1)b|c)",
        "(a)?(?(1)b)",
        "(?(1)b|c)",
        "(a)(?(1)b|c)",
        "(?P<n>a)?(?(n)b|c)",
        "(?(2)b|c)(a)(a)",
        "(?(x)a)",
        "(?(1)a|b|c)",
        "(?(0)a)",
        "(?(-1)a)",
        "(?((1)a)",
        "(?(1",
        "(?(1)",
        "(?()a)",
        "(a)(?(1)(?<=a)|b)",
        "(a*?)\\1",
        "(a|)\\1",
        "(a*?)b\\1",
        "(?P<n>a*?)(?P=n)",
        "(?P<n>a|)(?P=n)",
        "(a)*?\\1",
        "(a*?)(b*?)\\2\\1",
        "(?i)(a*?)\\1",
        "(a)|b\\1",
        "(?P<n>a)(?P=m)",
        "(?P<n>a)(?P<n>b)",
        "(?P<1n>a)",
        "(?P<>a)",
        "(?P<n",
        "(?P=n)",
        "(?P=",
        "(?P",
        "(?P!",
        "(?<n>a)",
        "(?<",
        "(?<!",
        "(?<=",
        "(?",
        "(?#",
        "(?#x",
        "(?z)",
        "(?i",
        "(?i-",
        "(?i-s",
        "(?i-s:",
        "(?-",
        "(?-z:a)",
        "(?ia",
        "(?L)",
        "(?L:a)",
        "(?au)",
        "(?a:u)",
        "(?-a:x)",
        "(?i-i:x)",
        "(?t)",
        "(?x) a b # c\n d",
        "(?x)a b",
        "a(?i)",
        "(?i)(?s)a.",
        "(?m:^)",
        "(?>a+)b",
        "a*+b",
        "a++",
        "a?+",
        "a{2}+",
        "a{1,2}?",
        "\\x41",
        "\\x4",
        "\\x",
        "\\u0041",
        "\\u004",
        "\\U00000041",
        "\\U0011ffff",
        "\\U00110000",
        "\\101",
        "\\0",
        "\\08",
        "\\777",
        "\\400",
        "\\8",
        "\\18",
        "\\10",
        "(a)\\10",
        "\\a",
        "\\e",
        "\\q",
        "\\y",
        "\\",
        "\\.",
        "\\-",
        "\\ ",
        "\\\\",
        "[\\x41-\\x5a]",
        "[\\x4]",
        "[\\101]",
        "[\\777]",
        "[\\8]",
        "[\\e]",
        "[\\b]",
        "[\\n]",
        "[a-\\d]",
        "[\\d-z]",
        "[\\d-]",
        "[z-a]",
        "[\\x5a-\\x41]",
        "[a-]",
        "[-a]",
        "[]]",
        "[]a]",
        "[^]a]",
        "[a",
        "[a-",
        "[a-z",
        "[&&a]",
        "[a&&b]",
        "[a--b]",
        "[~~a]",
        "[[a]",
        "[a[]",
        "[[:alpha:]]",
        "[\\]]",
        "[a\\]b]",
        "[\\",
        "[\\U0011ffff]",
        "a{",
        "a{,",
        "a{,}",
        "a{,3}",
        "a{3,}",
        "a{3,2}",
        "a{ 1}",
        "a{1 }",
        "{1}",
        "{",
        "a{}",
        "x{0}",
        "x{1,1}",
        "a|*",
        "(|a)*",
        "()",
        "(?:)",
        "(",
        ")",
        "())",
        "(()",
        "(?:a",
        "a)",
        "((a)",
        "a|b|",
        "||",
        "^*",
        "$+",
        "\\b*",
        "\\A+",
        "\\Z?",
        "(?=a)*",
        "(?!a)+",
        "(?<=a)*",
        "a**",
        "a*??",
        "a?*",
        "a+?+",
        "a{2}{3}",
        "(?:a{2}){3}",
        "(?:a*)*",
        "(a*)*",
        "(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)\\10",
        "a\nb",
        "(\n",
        "a\n)",
        "\n\n[",
        "(a\n",
        "\\q\n",
        "a\n\\q",
        "[a\n\n",
        ".*",
        ".+",
        "[abc]+",
        "(?s).*",
        "x*",
        "x*?",
        "(x|y)*",
        "(?:x|y)+?",
        "a.c",
        "ab|cd",
        "\\N",
        "\\N{",
        "\\N{x}",
        "\\N{BULLET}",
        "\\N{bullet}",
        "\\N{LINE FEED}",
        "\\N{NBSP}",
        "\\N{CJK UNIFIED IDEOGRAPH-4E00}",
        "\\N{HANGUL SYLLABLE GA}",
        "[\\N{BULLET}-\\N{BLACK STAR}]",
        "\\N{LATIN SMALL LETTER A WITH MACRON AND GRAVE}",
        "\\N{LATIN SMALL LETTER A}+",
        "\\N{BULLET",
        "a{4294967296}",
        "a{4294967295}",
        "a{1,4294967296}",
        "a{4294967296,}",
        "a{99999999999999999999}",
        "a{3,2}",
        "\\N{CJK UNIFIED IDEOGRAPH-4E01}",
        "\\N{CJK UNIFIED IDEOGRAPH-0041}",
        "\\N{CJK UNIFIED IDEOGRAPH-04E00}",
        "\\N{CJK UNIFIED IDEOGRAPH-4e00}",
        "\\N{CJK UNIFIED IDEOGRAPH-20000}",
        "\\N{CJK UNIFIED IDEOGRAPH-020000}",
        "\\N{TANGUT IDEOGRAPH-17000}",
        "\\N{NUSHU CHARACTER-1B170}",
        "\\N{BULLET }",
        "\\N{  BULLET}",
        "\\N{line feed}",
        "\\N{SP}",
        "\\N{ZWJ}",
        "\\N{HANGUL SYLLABLE GAG}",
        "\\N{HANGUL SYLLABLE XX}",
    ]
    patterns = []
    for pi, p in enumerate(ppatterns):
        for case in (False, True):
            # Whole-word variants (two \b each, slow to compile) for a share of them.
            for word in (False, True) if pi < 30 or pi % 5 == 0 else (False,):
                entry: dict = {"p": p, "case": case, "word": word}
                try:
                    compiled = sq._compile(p, case, word, True)
                except (_re.error, OverflowError) as err:
                    entry["error"] = str(err)
                else:
                    found = []
                    for ti, t in enumerate(ptexts):
                        spans = [
                            list(m.span())
                            for m in compiled.finditer(t)
                            if m.end() > m.start()
                        ]
                        if spans:
                            found.append([ti, spans])
                    entry["found"] = found
                patterns.append(entry)

    out = {
        "rows": ROWS,
        "cases": cases,
        "tokens": tokens,
        "display": display,
        "prefix_texts": prefix_texts,
        "distance": dist,
        "vocabs": vocabs,
        "did_you_mean": dym,
        "recents": recents,
        "suggestions": sugg,
        "popup": popup,
        "patterns": patterns,
        "ptexts": ptexts,
        "constants": {
            "fields": [[k, repr(v)] for k, v in sq.FIELDS.items()],
            "scores": [
                repr(x) for x in (sq.EXACT, sq.WORD_START, sq.CONTIGUOUS, sq.SCATTERED)
            ],
        },
    }
    (HERE / "expected.json").write_text(
        json.dumps(out, ensure_ascii=False, indent=0, separators=(",", ":")) + "\n",
        encoding="utf-8",
        newline="\n",
    )

    cps = [c for c in range(0x110000) if not 0xD800 <= c <= 0xDFFF]
    (HERE / "python_isupper.txt").write_text(
        ranges_of([c for c in cps if chr(c).isupper()]), encoding="utf-8", newline="\n"
    )
    (HERE / "python_islower.txt").write_text(
        ranges_of([c for c in cps if chr(c).islower()]), encoding="utf-8", newline="\n"
    )
    n = sum(len(c["matches"]) for c in cases)
    print(
        f"{len(cases)} cases, {n} matches, {len(tokens)} tokens, "
        f"{len(dym)} did-you-mean, "
        f"{len(sugg)} suggestions"
    )


if __name__ == "__main__":
    main()
