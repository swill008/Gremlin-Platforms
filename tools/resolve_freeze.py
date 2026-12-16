#!/usr/bin/env python
"""Name the frames of a freeze report (Response Times, 01 S205).

A freeze entry in trace.log or a Save Diagnostics file lists where the window thread
was stuck as `module+0xoffset` (for example `gremlin_platforms.exe+0x1a2b3c`). This
prints the same text with the function name and source line after each such frame,
using the .pdb that matches the .exe (and any other module of the folder that has its
.pdb beside it). It reads the files with Windows' dbghelp through ctypes; nothing is
downloaded and no package is needed.

    python tools/resolve_freeze.py <trace-or-diagnostics.txt | -> <folder>

The folder holds the .exe and its .pdb. A .pdb that is not the one of the .exe (a
different build) is refused by dbghelp: those frames stay as they are and a note goes
to stderr. Frames that already carry a name are left alone.
"""

from __future__ import annotations

import ctypes
import os
import re
import sys
from ctypes import wintypes

FRAME = re.compile(
    r"^(?P<indent>(?:.*\s)?)(?P<module>[^\s+!]+\.(?:exe|dll))"
    r"\+0x(?P<offset>[0-9A-Fa-f]+)(?P<rest>\s*)$"
)

SYMOPT_UNDNAME = 0x2
SYMOPT_LOAD_LINES = 0x10
SYMOPT_EXACT_SYMBOLS = 0x400
NAME_CHARS = 1024
HANDLE = ctypes.c_void_p
FAKE_PROCESS = 0x4652_4545  # only a key for dbghelp: no process is opened
FIRST_BASE = 0x1000_0000


class SymbolInfoW(ctypes.Structure):
    _fields_ = [
        ("SizeOfStruct", wintypes.ULONG),
        ("TypeIndex", wintypes.ULONG),
        ("Reserved", ctypes.c_uint64 * 2),
        ("Index", wintypes.ULONG),
        ("Size", wintypes.ULONG),
        ("ModBase", ctypes.c_uint64),
        ("Flags", wintypes.ULONG),
        ("Value", ctypes.c_uint64),
        ("Address", ctypes.c_uint64),
        ("Register", wintypes.ULONG),
        ("Scope", wintypes.ULONG),
        ("Tag", wintypes.ULONG),
        ("NameLen", wintypes.ULONG),
        ("MaxNameLen", wintypes.ULONG),
        ("Name", ctypes.c_wchar * NAME_CHARS),
    ]


class ImagehlpLineW64(ctypes.Structure):
    _fields_ = [
        ("SizeOfStruct", wintypes.DWORD),
        ("Key", ctypes.c_void_p),
        ("LineNumber", wintypes.DWORD),
        ("FileName", ctypes.c_wchar_p),
        ("Address", ctypes.c_uint64),
    ]


class Symbols:
    def __init__(self, folder: str) -> None:
        self.folder = folder
        self.dbg = ctypes.WinDLL("dbghelp", use_last_error=True)
        d = self.dbg
        d.SymSetOptions.argtypes = [wintypes.DWORD]
        d.SymSetOptions.restype = wintypes.DWORD
        d.SymInitializeW.argtypes = [HANDLE, wintypes.LPCWSTR, wintypes.BOOL]
        d.SymInitializeW.restype = wintypes.BOOL
        d.SymLoadModuleExW.argtypes = [
            HANDLE,
            HANDLE,
            wintypes.LPCWSTR,
            wintypes.LPCWSTR,
            ctypes.c_uint64,
            wintypes.DWORD,
            ctypes.c_void_p,
            wintypes.DWORD,
        ]
        d.SymLoadModuleExW.restype = ctypes.c_uint64
        d.SymFromAddrW.argtypes = [
            HANDLE,
            ctypes.c_uint64,
            ctypes.POINTER(ctypes.c_uint64),
            ctypes.POINTER(SymbolInfoW),
        ]
        d.SymFromAddrW.restype = wintypes.BOOL
        d.SymGetLineFromAddrW64.argtypes = [
            HANDLE,
            ctypes.c_uint64,
            ctypes.POINTER(wintypes.DWORD),
            ctypes.POINTER(ImagehlpLineW64),
        ]
        d.SymGetLineFromAddrW64.restype = wintypes.BOOL
        d.SymCleanup.argtypes = [HANDLE]
        self.process = HANDLE(FAKE_PROCESS)
        d.SymSetOptions(
            SYMOPT_UNDNAME
            | SYMOPT_LOAD_LINES
            | SYMOPT_EXACT_SYMBOLS
        )
        if not d.SymInitializeW(self.process, folder, False):
            raise OSError(f"SymInitializeW failed ({ctypes.get_last_error()})")
        self.bases: dict[str, int | None] = {}  # file name (lower case) -> base
        self.next_base = FIRST_BASE

    def base_of(self, module: str) -> int | None:
        key = module.lower()
        if key in self.bases:
            return self.bases[key]
        base = None
        path = os.path.join(self.folder, module)
        if os.path.isfile(path):
            wanted = self.next_base
            self.next_base += 0x1000_0000
            got = self.dbg.SymLoadModuleExW(
                self.process, None, path, None, wanted, 0, None, 0
            )
            if got:
                base = got
            else:
                print(
                    f"{module}: no matching symbols (a different build?)",
                    file=sys.stderr,
                )
        else:
            print(f"{module}: not in {self.folder}", file=sys.stderr)
        self.bases[key] = base
        return base

    def name_of(self, module: str, offset: int) -> str | None:
        base = self.base_of(module)
        if base is None:
            return None
        address = base + offset
        info = SymbolInfoW()
        info.SizeOfStruct = 88  # sizeof(SYMBOL_INFOW) without the name buffer
        info.MaxNameLen = NAME_CHARS
        displacement = ctypes.c_uint64(0)
        if not self.dbg.SymFromAddrW(
            self.process, address, ctypes.byref(displacement), ctypes.byref(info)
        ):
            return None
        if info.Size and displacement.value >= info.Size:
            return None  # past the symbol: not a name to stand behind
        text = f"{info.Name}+0x{displacement.value:x}"
        line = ImagehlpLineW64()
        line.SizeOfStruct = ctypes.sizeof(ImagehlpLineW64)
        line_disp = wintypes.DWORD(0)
        if self.dbg.SymGetLineFromAddrW64(
            self.process, address, ctypes.byref(line_disp), ctypes.byref(line)
        ):
            text += f" ({line.FileName}:{line.LineNumber})"
        return text

    def close(self) -> None:
        self.dbg.SymCleanup(self.process)


def resolve(text: str, symbols: Symbols) -> str:
    """The text, each `module+0xoffset` frame followed by its function and line."""
    out = []
    for raw in text.splitlines(keepends=True):
        body = raw.rstrip("\r\n")
        ending = raw[len(body):]
        match = FRAME.match(body)
        if match:
            name = symbols.name_of(match["module"], int(match["offset"], 16))
            if name:
                head = f"{match['indent']}{match['module']}+0x{match['offset']}"
                body = f"{head}  {name}"
        out.append(body + ending)
    return "".join(out)


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    source, folder = argv[1], argv[2]
    if not os.path.isdir(folder):
        print(f"{folder}: not a folder", file=sys.stderr)
        return 2
    if source == "-":
        text = sys.stdin.read()
    else:
        with open(source, encoding="utf-8", errors="replace") as handle:
            text = handle.read()
    # Traces hold arrows and device names the console code page may lack.
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    symbols = Symbols(os.path.abspath(folder))
    try:
        sys.stdout.write(resolve(text, symbols))
    finally:
        symbols.close()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
