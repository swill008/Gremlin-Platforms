"""Facts read from the Rust driver code's source text, for the installer tests.

The setup script (installer/gremlin_platforms.iss) must agree with the helper's
driver code, native/crates/helper/src/drivers.rs and jobs.rs. ISCC and cargo are
not run in the Python tests, so these helpers read the Rust source with tight,
explicit patterns. Every helper fails with a clear message unless it finds what
it looks for exactly once, so a renamed or moved Rust item fails the test that
reads it instead of letting it pass on stale data.
"""

from __future__ import annotations

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
DRIVERS_RS = ROOT / "native" / "crates" / "helper" / "src" / "drivers.rs"
JOBS_RS = ROOT / "native" / "crates" / "helper" / "src" / "jobs.rs"


def source(path: pathlib.Path = DRIVERS_RS) -> str:
    return path.read_text(encoding="utf-8")


def _once(pattern: str, text: str, what: str, flags: int = 0) -> re.Match[str]:
    found = list(re.finditer(pattern, text, flags))
    assert len(found) == 1, (
        f"{what}: expected exactly one match of /{pattern}/, found {len(found)}"
    )
    return found[0]


def _skip_literal(text: str, i: int) -> int:
    """Index after the string, raw string or comment that starts at i, else i."""
    if text.startswith("//", i):
        end = text.find("\n", i)
        return len(text) if end < 0 else end
    raw = re.compile(r'r(#*)"').match(text, i)
    if raw and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
        end = text.index('"' + raw.group(1), raw.end())
        return end + 1 + len(raw.group(1))
    if text[i] == '"':
        j = i + 1
        while text[j] != '"':
            j += 2 if text[j] == "\\" else 1
        return j + 1
    return i


def _matching(text: str, start: int) -> int:
    """Index of the bracket that closes the one at start (strings skipped)."""
    pairs = {"(": ")", "[": "]", "{": "}"}
    stack = [pairs[text[start]]]
    i = start + 1
    while stack:
        skipped = _skip_literal(text, i)
        if skipped != i:
            i = skipped
            continue
        c = text[i]
        if c in pairs:
            stack.append(pairs[c])
        elif c == stack[-1]:
            stack.pop()
        i += 1
    return i - 1


def fn_body(text: str, name: str) -> str:
    """The text inside the braces of `fn name(` (exactly one in the file)."""
    found = _once(rf"\bfn {re.escape(name)}\b[^{{;]*\{{", text, f"fn {name}")
    start = found.end() - 1
    return text[start + 1:_matching(text, start)]


def _decode(raw: str) -> str:
    raw = re.sub(r"\\\n\s*", "", raw)  # a trailing backslash joins the lines
    raw = re.sub(r"\\u\{([0-9a-fA-F]+)\}", lambda m: chr(int(m.group(1), 16)), raw)
    escapes = {"n": "\n", "r": "\r", "t": "\t", "0": "\0"}
    return re.sub(r"\\(.)", lambda m: escapes.get(m.group(1), m.group(1)), raw)


def literals(text: str) -> list[str]:
    """Every string literal in the text, decoded, in order."""
    out: list[str] = []
    i = 0
    while i < len(text):
        if text.startswith("//", i):
            i = _skip_literal(text, i)
            continue
        raw = re.compile(r'r(#*)"').match(text, i)
        if raw and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            end = _skip_literal(text, i)
            out.append(text[raw.end():end - 1 - len(raw.group(1))])
            i = end
        elif text[i] == '"':
            end = _skip_literal(text, i)
            out.append(_decode(text[i + 1:end - 1]))
            i = end
        else:
            i += 1
    return out


def one_literal(texts: list[str], pattern: str, what: str) -> str:
    """The one literal that matches the pattern (re.search)."""
    hits = [t for t in texts if re.search(pattern, t, re.S)]
    assert len(hits) == 1, f"{what}: {len(hits)} literals match /{pattern}/"
    return hits[0]


# -- named items ---------------------------------------------------------------


def const_str(name: str, text: str | None = None) -> str:
    """`const NAME: &str = "..." or r"...";` (pub or not)."""
    text = source() if text is None else text
    found = _once(
        rf"\bconst {name}: &str =\s*((?:r#*)?\")", text, f"const {name}"
    )
    value = literals(text[found.start(1):])[0]
    return value


def str_array(name: str, text: str | None = None) -> list[str]:
    """`const NAME: [&str; N] = [ "a", "b" ];`, N checked against the items."""
    text = source() if text is None else text
    found = _once(rf"\bconst {name}: \[&str; (\d+)\] =\s*\[", text, f"const {name}")
    start = found.end() - 1
    items = literals(text[start:_matching(text, start) + 1])
    assert len(items) == int(found.group(1)), f"const {name}: length mismatch"
    return items


def const_int(name: str, text: str | None = None) -> int:
    text = source() if text is None else text
    found = _once(rf"\bconst {name}: i64 = (\d+);", text, f"const {name}")
    return int(found.group(1))


def drivers() -> list[dict[str, str]]:
    """The DRIVERS table: key, name, bundled_version, bundled_file, sha256."""
    text = source()
    found = _once(r"\bconst DRIVERS: \[DriverInfo; (\d+)\] =\s*\[", text, "DRIVERS")
    start = found.end() - 1
    block = text[start:_matching(text, start) + 1]
    entries = [
        block[m.end() - 1:_matching(block, m.end() - 1) + 1]
        for m in re.finditer(r"\bDriverInfo \{", block)
    ]
    assert len(entries) == int(found.group(1)), "DRIVERS: length mismatch"
    out = []
    for entry in entries:
        row = {}
        for field in ("key", "name", "bundled_version", "bundled_file", "sha256"):
            hit = _once(rf'\b{field}: ("[^"]*")', entry, f"DRIVERS field {field}")
            row[field] = literals(hit.group(1))[0]
        out.append(row)
    return out


def vigembus_sys_parts() -> list[str]:
    """The folder and file names `vigembus_sys` (jobs.rs) joins onto SystemRoot."""
    body = fn_body(source(JOBS_RS), "vigembus_sys")
    return re.findall(r'\.join\("([^"]+)"\)', body)


def pending_parts() -> list[str]:
    """The names `pending_path` joins onto the app folder."""
    body = fn_body(source(), "pending_path")
    return re.findall(r'\.join\("([^"]+)"\)', body)


def default_buttons_rule() -> tuple[int, int, int]:
    """`(A - vjoy_id).clamp(LOW, HIGH)` of default_buttons: (A, LOW, HIGH)."""
    body = fn_body(source(), "default_buttons")
    found = _once(
        r"\((\d+) - vjoy_id\)\.clamp\((\d+), (\d+)\)", body, "default_buttons rule"
    )
    return tuple(int(g) for g in found.groups())  # type: ignore[return-value]


def presets() -> dict[str, list[int]]:
    """Preset name -> ids of the devices it lists (from `fn preset`'s arms)."""
    body = fn_body(source(), "preset")
    out: dict[str, list[int]] = {}
    for arm in re.finditer(r'"([^"]+)" => Some\(vec!\[([^\]]*)\]\)', body):
        ids = re.findall(r"new_device\((\d+)\)", arm.group(2))
        out[arm.group(1)] = [int(n) for n in ids]
    assert out, "fn preset: no arms found"
    return out
