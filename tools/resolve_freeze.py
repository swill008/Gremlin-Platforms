#!/usr/bin/env python
"""Name the frames of a freeze report (Response Times, 01 S205).

A freeze entry in trace.log or a Save Diagnostics file lists where the window thread
was stuck as `module+0xoffset` (for example `gremlin_platforms.exe+0x1a2b3c`). This
prints the same text with the function name and source line after each such frame,
using the .pdb that matches the .exe (and any other module of the folder that has its
.pdb beside it). It reads the files with Windows' dbghelp through ctypes; nothing is
downloaded and no package is needed.

    python tools/resolve_freeze.py <trace-or-diagnostics.txt | -> <folder>
    python tools/resolve_freeze.py <crash-or-requested.dmp> <folder>

A .dmp file (a crash dump or the one `program.dump` writes; recognised by its first
bytes, x64 only) is read here, with no debugger: it prints the exception (if any), the
handles by type, every thread (id, name when the dump has thread names, frames) with
frames named from the .pdb files, and a wait chain of the threads whose frames are in a
wait. A dump holds no stack walk data, so frames are found by scanning each thread's
saved stack for addresses inside loaded modules: the top frame is exact, deeper ones
can include stale entries. A Windows system module (ntdll and so on) is named from its
exports when the same file, by build stamp and size, is on this PC.

The folder holds the .exe and its .pdb. A .pdb that is not the one of the .exe (a
different build) is refused by dbghelp: those frames stay as they are and a note goes
to stderr. Frames that already carry a name are left alone.
"""

from __future__ import annotations

import ctypes
import os
import re
import struct
import sys
from ctypes import wintypes
from dataclasses import dataclass, field
from typing import Protocol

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
        # file name (lower case) -> full path, for modules not in the folder (system
        # files that match a dump's module by build stamp and size).
        self.extra: dict[str, str] = {}
        # file name (lower case) -> (TimeDateStamp, SizeOfImage) the dump recorded; a
        # module of the folder with other values is a different build.
        self.expected: dict[str, tuple[int, int]] = {}

    def base_of(self, module: str) -> int | None:
        key = module.lower()
        if key in self.bases:
            return self.bases[key]
        base = None
        path = os.path.join(self.folder, module)
        quiet = False
        if not os.path.isfile(path) and key in self.extra:
            path = self.extra[key]
            quiet = True
        wrong_build = False
        if os.path.isfile(path) and not quiet and key in self.expected:
            found = _pe_stamp(path)
            wrong_build = found is not None and found != self.expected[key]
        if wrong_build:
            print(
                f"{module}: different build than the dump's (stamp or size differ); "
                "frames stay unnamed",
                file=sys.stderr,
            )
        elif os.path.isfile(path):
            wanted = self.next_base
            self.next_base += 0x1000_0000
            got = self.dbg.SymLoadModuleExW(
                self.process, None, path, None, wanted, 0, None, 0
            )
            if got:
                base = got
            elif not quiet:
                print(
                    f"{module}: no matching symbols (a different build?)",
                    file=sys.stderr,
                )
        elif not quiet:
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


# ---- .dmp files (the dump reader of the future spec, "Repo scripts") ---------------

MDMP = b"MDMP"
ST_THREAD_LIST = 3
ST_MODULE_LIST = 4
ST_EXCEPTION = 6
ST_SYSTEM_INFO = 7
ST_HANDLE_DATA = 12
ST_THREAD_NAMES = 24
ARCH_AMD64 = 9
CTX_RSP = 0x98
CTX_RIP = 0xF8
EXC_CONTEXT_AT = 160  # ThreadContext location after the 152-byte exception record
EXC_STREAM_SIZE = 168
MAX_SCANNED = 48  # frames kept per thread
WAIT_WORDS = ("wait", "sleep", "getmessage", "peekmessage", "acquire", "lock", "park")


@dataclass
class DumpModule:
    base: int
    size: int
    stamp: int
    path: str

    @property
    def file(self) -> str:
        return self.path.replace("\\", "/").rsplit("/", 1)[-1]


@dataclass
class DumpThread:
    tid: int
    name: str | None
    rip: int
    rsp: int
    stack_start: int
    stack: bytes


@dataclass
class DumpException:
    thread_id: int
    code: int
    address: int


@dataclass
class Dump:
    modules: list[DumpModule] = field(default_factory=list)
    threads: list[DumpThread] = field(default_factory=list)
    exception: DumpException | None = None
    handles: dict[str, int] = field(default_factory=dict)  # type name -> count
    handle_stream: bool = False

    def locate(self, address: int) -> tuple[str, int] | None:
        for m in self.modules:
            if m.base <= address < m.base + m.size:
                return m.file, address - m.base
        return None


class SymbolSource(Protocol):
    def name_of(self, module: str, offset: int) -> str | None: ...


def _string(data: bytes, rva: int) -> str:
    (length,) = struct.unpack_from("<I", data, rva)
    return data[rva + 4 : rva + 4 + length].decode("utf-16-le", errors="replace")


def parse_dump(data: bytes) -> Dump:
    """The threads, modules, exception and handles of an x64 minidump.

    Raises ValueError for anything that is not one (or is not x64, or is cut short).
    """
    try:
        return _parse_dump(data)
    except struct.error as error:
        raise ValueError(f"not a complete minidump ({error})") from error


def _parse_dump(data: bytes) -> Dump:
    if data[:4] != MDMP:
        raise ValueError("not a minidump (no MDMP signature)")
    count, dir_rva = struct.unpack_from("<II", data, 8)
    streams: dict[int, tuple[int, int]] = {}
    for i in range(count):
        kind, size, rva = struct.unpack_from("<III", data, dir_rva + 12 * i)
        streams.setdefault(kind, (size, rva))
    if ST_SYSTEM_INFO in streams:
        (arch,) = struct.unpack_from("<H", data, streams[ST_SYSTEM_INFO][1])
        if arch != ARCH_AMD64:
            raise ValueError(f"only x64 dumps are read (processor architecture {arch})")
    dump = Dump()
    if ST_MODULE_LIST in streams:
        rva = streams[ST_MODULE_LIST][1]
        (n,) = struct.unpack_from("<I", data, rva)
        for i in range(n):
            at = rva + 4 + 108 * i
            base, size, _sum, stamp, name_rva = struct.unpack_from("<QIIII", data, at)
            dump.modules.append(DumpModule(base, size, stamp, _string(data, name_rva)))
    names: dict[int, str] = {}
    if ST_THREAD_NAMES in streams:
        rva = streams[ST_THREAD_NAMES][1]
        (n,) = struct.unpack_from("<I", data, rva)
        for i in range(n):
            tid, name_rva = struct.unpack_from("<IQ", data, rva + 4 + 12 * i)
            if name_rva:
                names[tid] = _string(data, name_rva)
    if ST_THREAD_LIST in streams:
        rva = streams[ST_THREAD_LIST][1]
        (n,) = struct.unpack_from("<I", data, rva)
        for i in range(n):
            at = rva + 4 + 48 * i
            (tid,) = struct.unpack_from("<I", data, at)
            start, size, stack_rva = struct.unpack_from("<QII", data, at + 24)
            ctx_size, ctx_rva = struct.unpack_from("<II", data, at + 40)
            rsp = rip = 0
            if ctx_size > CTX_RIP + 8:
                (rsp,) = struct.unpack_from("<Q", data, ctx_rva + CTX_RSP)
                (rip,) = struct.unpack_from("<Q", data, ctx_rva + CTX_RIP)
            stack = data[stack_rva : stack_rva + size]
            dump.threads.append(
                DumpThread(tid, names.get(tid), rip, rsp, start, stack)
            )
    if ST_EXCEPTION in streams:
        rva = streams[ST_EXCEPTION][1]
        tid, _pad, code, _flags, _record, address = struct.unpack_from(
            "<IIIIQQ", data, rva
        )
        dump.exception = DumpException(tid, code, address)
        # The thread list holds the crash handler's context for the faulting thread;
        # the crash-time one is the exception stream's ThreadContext (as .ecxr).
        if streams[ST_EXCEPTION][0] >= EXC_STREAM_SIZE:
            ctx_size, ctx_rva = struct.unpack_from("<II", data, rva + EXC_CONTEXT_AT)
            if ctx_size > CTX_RIP + 8:
                (rsp,) = struct.unpack_from("<Q", data, ctx_rva + CTX_RSP)
                (rip,) = struct.unpack_from("<Q", data, ctx_rva + CTX_RIP)
                for thread in dump.threads:
                    if thread.tid == tid:
                        thread.rsp, thread.rip = rsp, rip
    if ST_HANDLE_DATA in streams:
        dump.handle_stream = True
        rva = streams[ST_HANDLE_DATA][1]
        head, desc, n, _ = struct.unpack_from("<IIII", data, rva)
        for i in range(n):
            at = rva + head + desc * i
            _handle, type_rva = struct.unpack_from("<QI", data, at)
            kind = _string(data, type_rva) if type_rva else "(no type)"
            dump.handles[kind] = dump.handles.get(kind, 0) + 1
    return dump


def thread_frames(dump: Dump, thread: DumpThread) -> list[tuple[str, int]]:
    """`(module file, offset)` of the top frame, then the module addresses found by
    scanning the saved stack upward from the stack pointer (stale ones may be among
    them)."""
    frames: list[tuple[str, int]] = []
    top = dump.locate(thread.rip) if thread.rip else None
    if top:
        frames.append(top)
    start = thread.rsp - thread.stack_start if thread.rsp else 0
    start = start if 0 <= start <= len(thread.stack) else 0
    start -= start % 8
    for at in range(start, len(thread.stack) - 7, 8):
        (word,) = struct.unpack_from("<Q", thread.stack, at)
        found = dump.locate(word)
        if found:
            frames.append(found)
            if len(frames) >= MAX_SCANNED:
                break
    return frames


def _pe_stamp(path: str) -> tuple[int, int] | None:
    """(TimeDateStamp, SizeOfImage) of a PE file, or None."""
    try:
        with open(path, "rb") as handle:
            head = handle.read(0x400)
            (pe,) = struct.unpack_from("<I", head, 0x3C)
            if pe + 84 > len(head):
                return None
            if head[pe : pe + 4] != b"PE\0\0":
                return None
            (stamp,) = struct.unpack_from("<I", head, pe + 8)
            (size,) = struct.unpack_from("<I", head, pe + 80)
            return stamp, size
    except (OSError, struct.error):
        return None


def system_modules(dump: Dump, system_dir: str) -> dict[str, str]:
    """Module files of the dump found in `system_dir` with the same build stamp and
    size, by lower-case file name."""
    found: dict[str, str] = {}
    for module in dump.modules:
        path = os.path.join(system_dir, module.file)
        if _pe_stamp(path) == (module.stamp, module.size):
            found[module.file.lower()] = path
    return found


def describe(dump: Dump, symbols: SymbolSource) -> str:
    """The report text. `symbols` has `name_of(module, offset) -> str | None`."""

    def named(frame: tuple[str, int]) -> tuple[str, str]:
        module, offset = frame
        name = symbols.name_of(module, offset) or ""
        return f"{module}+0x{offset:x}", name

    def joined(frame: tuple[str, int]) -> str:
        place, name = named(frame)
        return f"{place}  {name}" if name else place

    out: list[str] = []
    if dump.exception:
        e = dump.exception
        where = dump.locate(e.address)
        place = joined(where) if where else f"0x{e.address:x}"
        out.append(f"Exception 0x{e.code:08x} on thread {e.thread_id} at {place}")
    else:
        out.append("No exception (a requested dump).")
    if dump.handle_stream:
        total = sum(dump.handles.values())
        kinds = ", ".join(f"{k} {n}" for k, n in sorted(dump.handles.items()))
        out.append(f"Handles: {total}" + (f" ({kinds})" if kinds else ""))
    else:
        out.append("Handles: the dump has no handle stream.")
    out.append(
        f"Threads: {len(dump.threads)} "
        "(frames after the first come from a stack scan and can include stale entries)"
    )
    waits: list[str] = []
    for thread in dump.threads:
        label = f'"{thread.name}"' if thread.name else "(unnamed)"
        out.append("")
        out.append(f"Thread {thread.tid} {label}")
        frames = [named(f) for f in thread_frames(dump, thread)]
        for place, name in frames:
            out.append(f"  {place}  {name}" if name else f"  {place}")
        if not frames:
            out.append("  (no frames in the dump)")
        for _place, name in frames[:8]:
            if any(word in name.lower() for word in WAIT_WORDS):
                waits.append(f"Thread {thread.tid} {label} waits in {name}")
                break
    out.append("")
    out.append(
        "Wait chain (threads with a wait among their first 8 frames; a dump does "
        "not say who holds a lock):"
    )
    if waits:
        out.extend(f"  {w}" for w in waits)
    else:
        out.append(
            "  none named; put the .pdb files beside the .exe to name the frames"
        )
    return "\n".join(out) + "\n"


def is_dump_file(path: str) -> bool:
    try:
        with open(path, "rb") as handle:
            return handle.read(4) == MDMP
    except OSError:
        return False


def main_dump(source: str, folder: str) -> int:
    with open(source, "rb") as handle:
        data = handle.read()
    try:
        dump = parse_dump(data)
    except ValueError as error:
        print(f"{source}: {error}", file=sys.stderr)
        return 1
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    symbols = Symbols(os.path.abspath(folder))
    try:
        windir = os.environ.get("SystemRoot", r"C:\Windows")
        symbols.extra = system_modules(dump, os.path.join(windir, "System32"))
        symbols.expected = {
            m.file.lower(): (m.stamp, m.size) for m in dump.modules
        }
        sys.stdout.write(describe(dump, symbols))
    finally:
        symbols.close()
    return 0


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    source, folder = argv[1], argv[2]
    if not os.path.isdir(folder):
        print(f"{folder}: not a folder", file=sys.stderr)
        return 2
    if source != "-" and is_dump_file(source):
        return main_dump(source, folder)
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
