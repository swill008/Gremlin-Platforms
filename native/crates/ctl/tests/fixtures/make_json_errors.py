# SPDX-License-Identifier: GPL-3.0-only
# Writes json_errors.json: [[text, python_message_or_null], ...], the text of the
# error Python's json.loads raises for each text (null when it parses). Run with
# the program's Python (3.13): python make_json_errors.py
import json
import random
from pathlib import Path

SEEDS = [
    '{"address": "x", "key": "ab", "pid": 12, "version": 1}',
    '[1, 2.5e3, -0, "a\\u00e9\\ud83d\\ude00", true, false, null, {"k": []}]',
    '{"a": {"b": [1, 2, {"c": "d"}]}, "e": "f\\n\\t\\"\\\\\\/"}',
    '\n  {\n "a": 1,\n "b": [\n 2\n ]\n}\n',
]
FIXED = [
    "", " ", "{", "[", '"abc', '"\\x"', '"\\u12"', '"\\u12zz"', "tru", "-", "1.", "1e",
    "[1 2]", '{"a" 1}', "{1:2}", "﻿{}", '"a\nb"', "{} x", "nul", "[1,]", '{"a":1,}',
    "[1,\n 2,\n x]", '"\\ud800\\uzzzz and more text here"', '"\\ud800\\u12"',
    "01", "-01", "1.e5", "NaN", "Infinity", "-Infinity", "-I", "[nan]", '{"a":',
    '{"a"', '{"a":1', "[1", "[1,",
    '"\\', '"\\u', '"\\u1234', '"\\u1234"', '"\x01"', "{'a': 1}", "é", "[é]",
    '{\n\n"a" :\n  }', "1 2", "[]]", "{}}", '"a" "b"', "\t\r\n", "0x10", "+1",
]
ALPHABET = list('{}[]:,"\\ \n\tabnultrfe0123456789.+-eE/uUé\x01') + [
    "\\u",
    "\\ud83d",
    "null",
    "true",
]


def message(text: str) -> str | None:
    try:
        json.loads(text)
    except ValueError as e:
        return str(e)
    return None


def main() -> None:
    rng = random.Random(20261211)
    texts = list(FIXED) + list(SEEDS)
    for _ in range(4000):
        t = list(rng.choice(SEEDS))
        for _ in range(rng.randint(1, 3)):
            kind = rng.randint(0, 2)
            pos = rng.randint(0, max(len(t) - 1, 0))
            if kind == 0 and t:
                del t[pos]
            elif kind == 1:
                t.insert(pos, rng.choice(ALPHABET))
            elif t:
                t[pos] = rng.choice(ALPHABET)
        if rng.random() < 0.3:
            t = t[: rng.randint(0, len(t))]
        texts.append("".join(t))
    out = [[t, message(t)] for t in dict.fromkeys(texts)]
    Path(__file__).with_name("json_errors.json").write_text(
        json.dumps(out, ensure_ascii=True, indent=0), encoding="utf-8")
    print(len(out), "cases,", sum(1 for _, m in out if m is None), "parse")


main()
