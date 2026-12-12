"""Writes the character tables the Rust fingerprint code reads (R-FINGERPRINT).

python test/golden_files/make_fingerprint_tables.py <output folder>

- windows_lower.txt: `<code point> <lower-cased code point>` (hex) for every
  character os.path.normcase changes on Windows (it calls LCMapStringEx with
  LCMAP_LOWERCASE, not str.lower, so its table is the machine's Windows one),
  slash excluded.
(Python's own text tables are made by make_pytext_tables.py.)"""

import ntpath
import pathlib
import sys

out = pathlib.Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)

windows = []
for cp in range(0x110000):
    if 0xD800 <= cp <= 0xDFFF:
        continue
    ch = chr(cp)
    if cp != 0x2F:
        mapped = ntpath.normcase(ch)
        if mapped != ch:
            assert len(mapped) == 1, hex(cp)
            windows.append(f"{cp:x} {ord(mapped):x}")

(out / "windows_lower.txt").write_text("\n".join(windows) + "\n")
print(len(windows))
