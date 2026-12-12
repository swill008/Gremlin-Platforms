# SPDX-License-Identifier: GPL-3.0-only
"""Expected texts for the Rust module_file_io tests (RUST-H5-STORE).

Run with Poetry's Python from the repository root:

    poetry run python \
        native/crates/core/src/module_file_io/testdata/make_module_file_io.py \
        <repo root> native/crates/core/src/module_file_io/testdata

Writes expected.json: Python's own answers for `encode`, the JSON and UTF-8 error texts,
`damage_reason`, `load_for_update`, the refusal texts, `_long` and the write errors of
`write_bytes`. Paths under the temporary folder are written as `<TMP>`. Runs under a
temporary USERPROFILE: the real Gremlin Platforms folder is never touched.
"""

import ctypes
import hashlib
import json
import os
import pathlib
import random
import re
import shutil
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1]).resolve()
OUT = pathlib.Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
TMP = pathlib.Path(tempfile.mkdtemp(prefix="modfileio-gen-")).resolve()
os.environ["USERPROFILE"] = str(TMP / "home")
os.environ["HOME"] = str(TMP / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import clock  # noqa: E402
from gremlin.modules import module_file  # noqa: E402

B = chr(92)  # a backslash, kept out of the source's string literals


def masked(text: object) -> object:
    """Text with the temporary folder as <TMP> (also as repr doubles backslashes)."""
    root = str(TMP)
    return (
        text.replace(root.replace(B, B * 4), "<TMP>")
        .replace(root.replace(B, B * 2), "<TMP>")
        .replace(root, "<TMP>")
    )


# ---- encode ------------------------------------------------------------------------
TEXTS = [
    "",
    "plain",
    "one\ntwo\n",
    "one\r\ntwo\r\n",
    "mixed\r\nline\nend\r",
    "caf\u00e9 \u20ac \U0001f600\n",
    '{"a": 1}\n',
]
encode_cases = []
for text in TEXTS:
    for encoding in ("utf-8", "utf-8-sig"):
        for newline in (None, "", "\n", "\r\n", "\r", "<br>"):
            data = module_file.encode(text, encoding, newline)
            encode_cases.append(
                {
                    "text": text,
                    "encoding": encoding,
                    "newline": newline,
                    "hex": data.hex(),
                }
            )

# ---- JSON error texts --------------------------------------------------------------
SAMPLE = (
    '{"device": "Stick A", "claim": {"axes": [1, 2.5, -3e2], "ok": true, "none": null},'
    ' "name": "caf\\u00e9 \\"q\\" \\ud83d\\ude00", "list": [[], {}, [1, [2, [3]]]]}\n'
)
json_texts = [
    "",
    " ",
    "\n",
    "{",
    "[",
    "[1,]",
    '{"a":1,}',
    '{"a" 1}',
    '{"a":}',
    "[1 2]",
    '"abc',
    '"a' + B + 'x"',
    '"' + B + 'u12"',
    '"' + B + 'u12zz"',
    '"a\nb"',
    "\ufeff{}",
    "{} x",
    "nul",
    "-",
    "01",
    "[1,",
    '{"a":1',
    "NaN",
    '{"a":1}\n\n x',
    "[tru]",
    "{1:2}",
    '"' + B + 'ud800"',
    '"x' + B,
    "[1," + B + "n",
    "{}",
    "[]",
    "1",
    "-1.5e+3",
    "1.",
    "1e",
    "1.e5",
    "-",
    "-0",
    "true",
    "false",
    "null",
    "nulll",
    "Infinity",
    "-Infinity",
    "-Infinit",
    "[NaN, -Infinity]",
    '{"a": 1}   ',
    '  \n {\n  "a": [1,\n 2,\n x]\n}',
    '{"a":\n\n\n]}',
    '"\t"',
    '"' + B + "ud83d" + B + 'ude00"',
    '"' + B + "ud83d" + B + 'uZZZZ"',
    '"' + B + 'u00e9"',
    '"' + B + "u00e",
    '"' + B + "u00e9",
    '{"a": "' + B + 'q"}',
    "[1,2,3",
    "[1,2,3]]",
    "{'a': 1}",
    '{"a": 1 "b": 2}',
    '{"a" "b"}',
    '{"a": 1,, "b": 2}',
    "[,]",
    "[1,,2]",
    '{"a":1}\x00',
    "\x00",
    "tru",
    "fals",
    "nul",
    "[tru",
    "[true,",
    '{"k": nul}',
    "0x10",
    "+1",
    ".5",
    "1_000",
    "[1e5, 2E-3, 0.0]",
    "123456789012345678901234567890",
    '{"a":\r\n1}',
    "[1,\r\n2",
    '"\u2028"',
    "[" * 5000,
    "{" + '"a":' * 3000,
    "[" * 900 + "]" * 900,
    "[" * 1200 + "]" * 1200,
    # An integer of over 4300 digits (Python 3.13's limit), before and after an error.
    "1" * 4300,
    "1" * 4301,
    "-" + "1" * 4301,
    "[" + "1" * 4301 + ",]",
    "[1,]" + "1" * 4301,
    "[" + "1" * 4301 + ".5, 2]",
    "[" + "1" * 5000 + "e1]",
    '{"a": ' + "9" * 4400 + "}",
    # Nesting about Python's own limit (2998 levels).
    "[" * 2990 + "]" * 2990,
    "[" * 2999 + "]" * 2999,
    '{"a":' * 2990 + "1" + "}" * 2990,
]
for cut in range(len(SAMPLE) + 1):
    json_texts.append(SAMPLE[:cut])
rng = random.Random(20261211)
ALPHABET = list('{}[],:"' + B + " \n\tx1-.eE+tfnuNI0") + ["\u00e9", "\x01"]
for _ in range(900):
    pos = rng.randrange(len(SAMPLE))
    json_texts.append(SAMPLE[:pos] + rng.choice(ALPHABET) + SAMPLE[pos + 1 :])
for _ in range(300):
    pos = rng.randrange(len(SAMPLE))
    json_texts.append(SAMPLE[:pos] + rng.choice(ALPHABET) + SAMPLE[pos:])
json_cases = []
import json as pyjson  # noqa: E402

for text in json_texts:
    try:
        pyjson.loads(text)
        error = None
    except (ValueError, RecursionError) as e:
        error = str(e)
    json_cases.append({"text": text, "error": error})

# ---- UTF-8 error texts -------------------------------------------------------------
utf8_bytes = [
    b"",
    b"abc",
    b"\xff",
    b"\x80",
    b"\xc0\x80",
    b"\xc1\xbf",
    b"\xc2",
    b"\xc2\x80",
    b"{\xe2\x82",
    b"{\xe2\x82\xac}",
    b"\xe0\x80\x80",
    b"\xe0\xa0",
    b"\xed\xa0\x80",
    b"\xed\xbf\xbf",
    b"\xf4\x90\x80\x80",
    b"\xf0\x9f\x98",
    b"abc\xf0\x9f",
    b"\xe2\x82A",
    b"\xf5\x80\x80\x80",
    b"\xf8\x88\x80\x80\x80",
    b"\xfe",
    b"ok\xe2\x28\xa1",
    b"\xf0\x90\x28\xbc",
    b"\xf0\x28\x8c\xbc",
    b"\xef\xbb\xbf{}",
    b"x" * 20 + b"\xff" + b"y" * 5,
]
for _ in range(400):
    n = rng.randrange(1, 12)
    utf8_bytes.append(
        bytes(
            rng.choice([0x41, 0x7B, 0x80, 0xBF, 0xC2, 0xE2, 0xF0, 0xF4, 0xFF, 0xA9])
            for _ in range(n)
        )
    )
utf8_cases = []
for data in utf8_bytes:
    try:
        data.decode("utf-8")
        error = None
    except UnicodeDecodeError as e:
        error = str(e)
    utf8_cases.append({"hex": data.hex(), "error": error})

# ---- Files: damage_reason, load_for_update and the refusal texts --------------------
FILES = TMP / "files"
FILES.mkdir()
file_bytes = {
    "good": b'{"device": "Stick A", "claim": {}}\n',
    "good-crlf": b'{\r\n  "device": "Stick A"\r\n}\r\n',
    "empty": b"",
    "spaces": b"   \n",
    "truncated": b'{"device": "Stick A", "claim": {"axes": [1, 2',
    "garbage": b"\x00\x01\x02binary",
    "bad-utf8": b'{"device": "St\xffick"}',
    "bad-utf8-late": b'{"device": "' + b"x" * 5000 + b'\xe2\x82"}',
    "list": b"[1, 2]",
    "string": b'"just text"',
    "number": b"12",
    "null": b"null",
    "bom": b'\xef\xbb\xbf{"device": "A"}',
    "crlf-error": b'{\r\n  "a": 1,\r\n  "b": x\r\n}\r\n',
    "cr-error": b'{\r  "a": 1,\r  "b": x\r}\r',
    "extra": b'{"a": 1}\r\n{"b": 2}',
    "dup-keys": b'{"a": 1, "b": 2, "a": 3}',
    "nested": b'{"a": {"b": [1, {"c": null}]}}',
    "unicode": '{"device": "caf\u00e9 \U0001f600"}'.encode("utf-8"),
}
file_cases = []
for name, data in file_bytes.items():
    path = FILES / (name + ".json")
    path.write_bytes(data)
    entry = {"name": name, "hex": data.hex(), "reason": module_file.damage_reason(path)}
    try:
        doc = module_file.load_for_update(path)
        entry["load"] = {"ok": True, "doc": doc}
    except module_file.ModuleFileDamaged as e:
        entry["load"] = {"ok": False, "reason": e.reason}
        entry["str"] = masked(str(e))
        entry["message"] = masked(module_file.refused_message(e))
    file_cases.append(entry)
missing = FILES / "missing.json"
(FILES / "adir.json").mkdir()
special = {
    "missing": {
        "reason": module_file.damage_reason(missing),
        "load": module_file.load_for_update(missing),
    },
    "directory": {
        "reason": module_file.damage_reason(FILES / "adir.json"),
        "load": module_file.load_for_update(FILES / "adir.json"),
    },
}
# A file another program holds open with no sharing.
locked = FILES / "locked.json"
locked.write_bytes(b"{}")
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
kernel32.CreateFileW.restype = ctypes.c_void_p
kernel32.CreateFileW.argtypes = [
    ctypes.c_wchar_p,
    ctypes.c_uint32,
    ctypes.c_uint32,
    ctypes.c_void_p,
    ctypes.c_uint32,
    ctypes.c_uint32,
    ctypes.c_void_p,
]
handle = kernel32.CreateFileW(str(locked), 0x80000000, 0, None, 3, 0x80, None)
assert handle not in (None, ctypes.c_void_p(-1).value), "could not lock the file"
try:
    locked_reason = module_file.damage_reason(locked)
    try:
        module_file.load_for_update(locked)
        locked_load = {"ok": True}
    except module_file.ModuleFileDamaged as e:
        locked_load = {"ok": False, "reason": e.reason, "str": masked(str(e))}
finally:
    kernel32.CloseHandle(ctypes.c_void_p(handle))
locked_load["reason"] = masked(locked_load["reason"])
special["locked"] = {"reason": masked(locked_reason), "load": locked_load}

# ---- Values Python reads that serde_json can't hold: read, written back --------------
# "@" stands for a backslash and "u" (the escapes stay out of the source's literals).
SURROGATES = (
    '{"a": "@d800", "b": "x@dc00y", "c": "@d83d@de00", "d": "@d83dx", "e@d800": 1,'
    ' "f": "@d800@d83d@de00", "g": "@de00@d83d", "h": "@D800", "i": "@d83d@D83D",'
    ' "j": "@dfff@0041"}'
)
value_bytes = {
    "nan-infinity": (
        b'{"a": NaN, "b": [Infinity, -Infinity], "c": "NaN", "d": {"e": -Infinity}}'
    ),
    "big-floats": (
        b'{"x": 1e999, "y": -1e999, "z": 1e-999, "w": 1.5e300, "v": 2.50, "u": 1E5}'
    ),
    "surrogates": SURROGATES.replace("@", B + "u").encode(),
    "big-ints": (
        b'{"n": 123456789012345678901234567890, "m": -99999999999999999999,'
        b' "u": 18446744073709551615, "v": 18446744073709551616, "z": -0,'
        b' "i": -9223372036854775808, "j": -9223372036854775809, "f": -0.0}'
    ),
    "int-limit": b'{"n": ' + b"7" * 4300 + b"}",
    "int-over-limit": b'{"n": ' + b"7" * 4301 + b"}",
    "dup-first-place": b'{"a": 1, "b": 2, "a": NaN, "c": 3, "b": 4}',
    "mixed": (
        '{"k": [NaN, "@d800", 123456789012345678901234567890, 1e999, "caf@00e9"],'
        ' "n": {"x": -Infinity}}'
    )
    .replace("@", B + "u")
    .encode(),
}
for depth in (
    100,
    127,
    128,
    129,
    130,
    300,
    500,
    1000,
    2000,
    2990,
    2997,
    2998,
    2999,
    3500,
):
    value_bytes[f"deep-{depth}"] = (
        '{"a": ' + "[" * (depth - 1) + "NaN" + "]" * (depth - 1) + "}"
    ).encode()
for depth in (129, 1000, 2000):
    value_bytes[f"deep-objects-{depth}"] = (
        '{"a":' * depth + "1" + "}" * depth
    ).encode()
VALUES = TMP / "values"
VALUES.mkdir()
value_cases = []
for name, data in value_bytes.items():
    path = VALUES / (name + ".json")
    path.write_bytes(data)
    reason = module_file.damage_reason(path)
    entry = {"name": name, "reason": reason, "dump": None}
    # Big inputs are stored as the rule that builds them plus a SHA-256 of Python's
    # bytes
    # (the Rust test rebuilds them and checks the hash); small ones as hex.
    if name.startswith("deep-objects-"):
        entry["rule"] = ["objects", int(name.rsplit("-", 1)[1])]
    elif name.startswith("deep-"):
        entry["rule"] = ["array", int(name.rsplit("-", 1)[1]) - 1]
    elif name.startswith("int-") and name.endswith("limit"):
        entry["rule"] = ["digits", len(data) - len(b'{"n": }')]
    if "rule" in entry:
        entry["sha256"] = hashlib.sha256(data).hexdigest()
    else:
        entry["hex"] = data.hex()
    if not reason:
        # What `write_json` writes for the file's content (None where Python itself
        # cannot write it: a RecursionError, or an int of over 4300 digits).
        try:
            dump = json.dumps(module_file.load_for_update(path), indent=2) + chr(10)
            if len(dump) > 4000:
                # Too big to keep: its length and SHA-256 (of the UTF-8 bytes).
                entry["dump_len"] = len(dump)
                entry["dump_sha256"] = hashlib.sha256(dump.encode()).hexdigest()
            else:
                entry["dump"] = dump
        except (RecursionError, ValueError):
            pass
    value_cases.append(entry)

# ---- The refusal text for fixed paths -----------------------------------------------
refused_cases = []
P = B
for path in [
    "C:"
    + P
    + "Users"
    + P
    + "Stacie"
    + P
    + "Modules"
    + P
    + "Stick A"
    + P
    + "module.json",
    "C:/Users/Stacie/Modules/Stick A/module.json",
    "C:/Users//Stacie/./Modules/Stick A/module.json",
    "module.json",
    "Stick A" + P + "module.json",
    "Stick A/module.json",
    P + P + "server" + P + "share" + P + "Modules" + P + "Dev" + P + "module.json",
    "C:" + P + "caf\u00e9" + P + "module.json",
    "C:" + P + "Modules" + P + "Stick A" + P,
    "C:" + P + "module.json",
]:
    e = module_file.ModuleFileDamaged(pathlib.Path(path), "it is not a module file")
    shown = []
    from gremlin import signal as gremlin_signal  # noqa: E402

    original = gremlin_signal.display_error
    gremlin_signal.display_error = lambda message, detail: shown.append(
        [message, detail]
    )
    try:
        module_file.report_refused(e)
    finally:
        gremlin_signal.display_error = original
    refused_cases.append(
        {
            "path": path,
            "reason": e.reason,
            "str": str(e),
            "message": module_file.refused_message(e),
            "report": shown[0],
        }
    )

# ---- _long ---------------------------------------------------------------------------
long_cases = []
for path in [
    "C:" + P + "short" + P + "a.json",
    "C:" + P + "a" * 100 + P + "b" * 100 + P + "c.json",
    "C:" + P + "a" * 120 + P + "b" * 110 + P + "module.json",
    "C:" + P + "a" * 120 + P + "b" * 118 + P + "module.json",
    "C:" + P + "a" * 120 + P + "b" * 119 + P + "module.json",
    "C:" + P + "a" * 250 + P + "module.json",
    "C:/" + "a" * 250 + "/module.json",
    P + P + "server" + P + "share" + P + "a" * 260 + P + "m.json",
    P + P + "?" + P + "C:" + P + "a" * 260 + P + "m.json",
    "C:" + P + "x" * 100 + P + ".." + P + "y" * 150 + P + "module.json",
    "C:" + P + "caf\u00e9" * 40 + P + "module.json",
]:
    long_cases.append({"in": path, "out": str(module_file._long(pathlib.Path(path)))})


# ---- write_bytes: results and the errors ------------------------------------
def tmp_name_masked(text: object) -> object:
    return re.sub(r"\.[0-9a-f]{8}\.tmp", ".deadbeef.tmp", masked(text))


def listing(folder: object) -> object:
    found = []
    for item in sorted(pathlib.Path(folder).rglob("*")):
        rel = item.relative_to(folder).as_posix()
        found.append(
            [
                rel + ("/" if item.is_dir() else ""),
                item.read_bytes().hex() if item.is_file() else "",
            ]
        )
    return found


slept = []
real_sleep = clock.sleep
clock.sleep = lambda seconds: slept.append(seconds)
WRITES = TMP / "writes"
WRITES.mkdir()
write_cases = []


def run_write(
    name: object, setup: object, target: object, data: object = b'{"new": true}\n'
) -> object:
    folder = WRITES / name
    folder.mkdir()
    setup(folder)
    slept.clear()
    error = None
    try:
        module_file.write_bytes(folder / target, data)
    except OSError as e:
        error = tmp_name_masked(str(e))
    # The temporary file is gone either way.
    write_cases.append(
        {
            "name": name,
            "target": target,
            "data_hex": data.hex(),
            "error": error,
            "slept": list(slept),
            "after": [[tmp_name_masked(n), h] for n, h in listing(folder)],
        }
    )


def set_none(folder: object) -> object:
    pass


def set_existing(folder: object) -> object:
    (folder / "Stick A").mkdir()
    (folder / "Stick A" / "module.json").write_bytes(b'{"old": true}\n')


def set_parent_is_file(folder: object) -> object:
    (folder / "f").write_bytes(b"x")


def set_target_is_dir(folder: object) -> object:
    (folder / "Stick A" / "module.json").mkdir(parents=True)


def set_deep_parent_is_file(folder: object) -> object:
    (folder / "f").write_bytes(b"x")


run_write("new-file-new-folder", set_none, "Stick A/module.json")
run_write("replace-existing", set_existing, "Stick A/module.json")
run_write("empty-data", set_existing, "Stick A/module.json", b"")
run_write("parent-is-a-file", set_parent_is_file, "f/sub/module.json")
run_write("parent-is-a-file-direct", set_parent_is_file, "f/module.json")
run_write("target-is-a-folder", set_target_is_dir, "Stick A/module.json")
run_write("invalid-name", set_none, "Stick A/mod*ule.json")
clock.sleep = real_sleep

doc = {
    "linesep": os.linesep,
    "encode": encode_cases,
    "json": json_cases,
    "utf8": utf8_cases,
    "files": file_cases,
    "values": value_cases,
    "special": special,
    "refused": refused_cases,
    "long": long_cases,
    "swap_waits": list(module_file._SWAP_WAITS),
    "writes": write_cases,
}
(OUT / "expected.json").write_text(
    json.dumps(doc, indent=1, ensure_ascii=True) + "\n", encoding="utf-8", newline="\n"
)
shutil.rmtree(TMP, ignore_errors=True)
print("module_file_io expected.json written:", len(json_cases), "json cases")
