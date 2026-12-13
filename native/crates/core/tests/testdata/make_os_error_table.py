# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""D78 OS-ERROR-TABLE: Python's OSError texts for every Windows error code a file call can
return, for the Rust `library::os_error_text` (core/src/library.rs).

python make_os_error_table.py <golden json out> <rust table out>

The golden holds, per code: [code, text, errno, class, winStr, errnoStr]. The text is the winerror text as CPython's `PyErr_SetExcFromWindowsErr`
words it (FormatMessageW with MAKELANGID(LANG_NEUTRAL, SUBLANG_DEFAULT), then trailing
control characters, spaces and dots cut; "Windows Error 0x<code>" when there is no text), the
errno `OSError` maps the code to, the class `OSError(...)` becomes, and the
`str()` of the error for a path of `p\\'q` in both styles. The Rust table has the codes
whose errno is not EINVAL, the errno texts and the errno classes."""

import ctypes
import json
import os
import sys

OUT = sys.argv[1]
RUST = sys.argv[2]
k32 = ctypes.WinDLL("kernel32", use_last_error=True)
k32.FormatMessageW.argtypes = [ctypes.c_uint32, ctypes.c_void_p, ctypes.c_uint32, ctypes.c_uint32,
                               ctypes.c_wchar_p, ctypes.c_uint32, ctypes.c_void_p]
k32.FormatMessageW.restype = ctypes.c_uint32
FROM_SYSTEM, IGNORE_INSERTS = 0x1000, 0x200
LANG = (0x01 << 10) | 0x00  # MAKELANGID(LANG_NEUTRAL=0, SUBLANG_DEFAULT=1) = (1 << 10) | 0
buf = ctypes.create_unicode_buffer(4096)


def winerror_text(code):
    n = k32.FormatMessageW(FROM_SYSTEM | IGNORE_INSERTS, None, code, LANG, buf, 4096, None)
    if n == 0:
        return f"Windows Error 0x{code:x}"
    text = buf.value[:n]
    while text and (text[-1] <= " " or text[-1] == "."):
        text = text[:-1]
    return text


PATH = "p\\'q"
# beyond 1400 every 29th code, and these (sockets, the ones a file call meets)
SPECIAL = {1450, 1460, 1816, 4390, 5023, 6118, 10048, 10054, 10060, 10061, 13800, 17002}
rows = []
default = OSError(0, "x", None, 60000).errno
assert default == 22, default
errnos = set()
for code in range(0, 65536):
    e = OSError(0, "x", None, code)
    text = winerror_text(code)
    if text.startswith("Windows Error 0x") and code > 2000 and e.errno == default:
        continue
    errnos.add(e.errno)
    if not (code <= 1400 or code % 29 == 0 or code in SPECIAL):
        continue
    # [code, text, errno, class, str() of the winerror form, str() of the errno form]
    rows.append([code, text, e.errno, type(e).__name__, str(OSError(0, text, PATH, code)),
                 str(OSError(e.errno, os.strerror(e.errno), PATH))])
with open(OUT, "w", encoding="utf-8") as f:
    json.dump(rows, f, separators=(",", ":"), ensure_ascii=False)
# the Rust table: every code whose errno is not the EINVAL default
codes = [(c, OSError(0, "x", None, c).errno) for c in range(0, 65536)]
lines = [f"    ({c}, {e})," for c, e in codes if e != default]
all_errnos = sorted({e for _, e in codes} | {default})
classes = sorted({(n, type(OSError(n, "x")).__name__) for n in (set(range(0, 200)) | set(all_errnos))
                  if type(OSError(n, "x")).__name__ != "OSError"})
with open(RUST, "w", encoding="utf-8") as f:
    f.write(f"static WIN_TO_ERRNO: [(i32, i32); {len(lines)}] = [\n" + "\n".join(lines) + "\n];\n\n")
    f.write(f"static ERRNO_TEXT: [(i32, &str); {len([n for n in all_errnos if os.strerror(n) != 'Unknown error'])}] = [\n")
    for n in all_errnos:
        if os.strerror(n) == "Unknown error":
            continue  # os.strerror's own fallback
        f.write(f'    ({n}, "{os.strerror(n)}"),\n')
    f.write("];\n\n")
    f.write(f"static ERRNO_CLASS: [(i32, &str); {len(classes)}] = [\n")
    for n, c in classes:
        f.write(f'    ({n}, "{c}"),\n')
    f.write("];\n")
print("rows", len(rows), "table", len(lines), "errnos", len(all_errnos), "classes", len(classes))
os._exit(0)
