"""Makes expected.json: the bytes Python writes for values Python also reads.

Run with the venv interpreter and a temporary USERPROFILE:
  python make_writers.py
"""
import json
import pathlib

HERE = pathlib.Path(__file__).parent

# What Python wrote and reads back: NaN, Infinity, a big int, a lone surrogate, text
# beyond ASCII, DEL and control characters, floats in both notations, key order.
SOURCE = (
    '{"z": NaN, "a": [1, 2.5, 1e16, -0.0, 1.5e-07, Infinity, -Infinity, '
    '123456789012345678901234567890, {"y": "\\ud800", "b": []}, {}], '
    '"text": "caf\\u00e9 \\u20ac \\ud83d\\ude00 \\u007f \\u0001 \\"q\\" \\\\ \\n\\t", '
    '"n": null, "t": true, "o": {"k2": 1, "k1": {"x": NaN}}}'
)
# The same without the lone surrogate (ensure_ascii=False can't write it to a
# UTF-8 file)
# and without NaN / Infinity (allow_nan=False in a pipe frame).
PLAIN = (
    '{"z": 7, "a": [1, 2.5, 1e16, -0.0, 1.5e-07, '
    '123456789012345678901234567890, {"y": "x", "b": []}, {}], '
    '"text": "caf\\u00e9 \\u20ac \\ud83d\\ude00 \\u007f \\u0001 \\"q\\" \\\\ \\n\\t", '
    '"n": null, "t": true, "o": {"k2": 1, "k1": {"x": 3}}}'
)

src = json.loads(SOURCE)
plain = json.loads(PLAIN)
cases = {
    "indent2": json.dumps(src, indent=2),
    "indent2_utf8": json.dumps(plain, indent=2, ensure_ascii=False),
    "indent4_sorted": json.JSONEncoder(sort_keys=True, indent=4).encode(src),
    "default": json.dumps(src),
    "default_utf8": json.dumps(plain, ensure_ascii=False),
    "recovery": json.dumps(
        {"path": "C:\pé.xml", "savedAt": "2026-12-11T19:00:00", "xml": plain["text"]}
    ),
    "string_utf8": json.dumps("café \u007f \u0001 \"q\" \\ \n\t", ensure_ascii=False),
    "compact_utf8": json.dumps(
        plain, allow_nan=False, separators=(",", ":"), ensure_ascii=False
    ),
}
out = {"source": SOURCE, "plain": PLAIN, "cases": cases}
(HERE / "expected.json").write_text(
    json.dumps(out, indent=1, ensure_ascii=True), encoding="utf-8"
)
print("wrote", HERE / "expected.json")
