"""Writes the character tables behind Rust's core::pytext (Python 3.13's text rules).

python test/golden_files/make_pytext_tables.py <output folder>
(the checked-in tables live in native/crates/core/src/pytext/)

- python_alnum.txt: `<first> <last>` (hex) ranges of the characters str.isalnum accepts.
- python_lower.txt: `<code point> <lower-cased code points>` (hex) for every
  character str.lower changes on its own (the final-sigma rule needs a
  neighbour and is not in it).
- python_upper.txt: `<code point> <upper-cased code points>` (hex) for every
  character str.upper changes (full mapping, so some give several: ß to SS).
- python_casefold.txt: `<code point> <folded code points>` (hex) for every
  character str.casefold changes (full folding, so some give several).
- python_unprintable.txt: `<first> <last>` (hex) ranges of the characters
  str.isprintable rejects (what repr escapes), surrogates left out.
- python_decimal.txt: `<zero>` (hex), one per run of ten decimal digits (the digits of a
  regex digit class in `re`,
  accepted by `int()`): the code point of the run's digit 0; digit n is zero + n.
- python_digit.txt: `<first> <last>` (hex) ranges of the characters str.isdigit accepts
  (the decimal digits and the other digit forms: superscripts, circled digits, ...)."""

import pathlib
import sys
import unicodedata

out = pathlib.Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)


def ranges_of(cps: object) -> str:
    ranges = []
    for cp in cps:
        if ranges and ranges[-1][1] == cp - 1:
            ranges[-1][1] = cp
        else:
            ranges.append([cp, cp])
    return "\n".join(f"{a:x} {b:x}" for a, b in ranges) + "\n"


lower, upper, fold, alnum, unprintable, zeros, digit = [], [], [], [], [], [], []
for cp in range(0x110000):
    if 0xD800 <= cp <= 0xDFFF:
        continue
    ch = chr(cp)
    low = ch.lower()
    if low != ch and cp != 0x3A3:
        lower.append(f"{cp:x} " + " ".join(f"{ord(c):x}" for c in low))
    up = ch.upper()
    if up != ch:
        upper.append(f"{cp:x} " + " ".join(f"{ord(c):x}" for c in up))
    folded = ch.casefold()
    if folded != ch:
        fold.append(f"{cp:x} " + " ".join(f"{ord(c):x}" for c in folded))
    if ch.isalnum():
        alnum.append(cp)
    if not ch.isprintable():
        unprintable.append(cp)
    if ch.isdigit():
        digit.append(cp)
    if ch.isdecimal():
        value = unicodedata.decimal(ch)
        assert unicodedata.decimal(chr(cp - value)) == 0
        if value == 0:
            zeros.append(f"{cp:x}")

(out / "python_lower.txt").write_text("\n".join(lower) + "\n")
(out / "python_upper.txt").write_text("\n".join(upper) + "\n")
(out / "python_casefold.txt").write_text("\n".join(fold) + "\n")
(out / "python_alnum.txt").write_text(ranges_of(alnum))
(out / "python_unprintable.txt").write_text(ranges_of(unprintable))
(out / "python_decimal.txt").write_text("\n".join(zeros) + "\n")
(out / "python_digit.txt").write_text(ranges_of(digit))
counts = (lower, upper, fold, alnum, unprintable, zeros, digit)
print(*(len(table) for table in counts))
