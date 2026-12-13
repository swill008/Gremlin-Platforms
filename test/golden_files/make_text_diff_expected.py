# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes test/golden_files/text_diff_expected.json: `gremlin.text_diff.rows` and `blocks`
for tricky texts (repeats, odd line ends, accents, spaces, long lines), read by the Rust port
`gremlin_core::text_diff` (J2-W8).

python test/golden_files/make_text_diff_expected.py <repo root> test/golden_files/text_diff_expected.json"""
import json, pathlib, random, sys

ROOT = pathlib.Path(sys.argv[1])
sys.path.insert(0, str(ROOT))
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import text_diff  # noqa: E402

CASES = [
    ("", ""), ("a", ""), ("", "a\nb"), ("a\nb\nc", "a\nb\nc"),
    ("a\nb\nc", "a\nx\nc"), ("a\nb\nc\nd", "a\nc"), ("a\nc", "a\nb\nc\nd"),
    ("x\ny\nx\ny\nx", "y\nx\ny\nx\ny"), ("a\r\nb\rc\x0bd\x0ce\x1cf\u2028g\x85h", "a\nb\nc\nd\ne\nf\ng\nh\n\n"),
    ("buttons (1, 2)", "buttons (1, 3, 4)"), ("  lead  and   trail  ", "lead and trail"),
    ("caf\u00e9 \u00fcber 日本語 text", "cafe \u00fcber 日本 text!"), ("a_b c-d", "a_b  c+d"),
    ("one two three four five", "one 2 three 4 five"), ("same\n\n\nsame", "same\n\nsame"),
    ("tab\tsep\there", "tab sep here"), ("a" * 40 + " b", "a" * 41 + " b"),
]
random.seed(7)
words = ["alpha", "beta", "x", "1", "(", ")", ",", " ", "  ", "\u00e9", "_", "-"]
for _ in range(40):
    def line():
        return "".join(random.choice(words) for _ in range(random.randint(0, 6)))
    a = "\n".join(line() for _ in range(random.randint(0, 6)))
    b = "\n".join(random.choice([line(), *a.split("\n")]) for _ in range(random.randint(0, 6)))
    CASES.append((a, b))
out = []
for before, after in CASES:
    rows = text_diff.rows(before, after)
    out.append({"before": before, "after": after, "rows": rows, "blocks": text_diff.blocks(rows)})
pathlib.Path(sys.argv[2]).write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print(f"wrote {sys.argv[2]}: {len(out)} cases")
