# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The dump reader of tools/resolve_freeze.py: a .dmp file prints its exception,
handles by type, threads with stacks named from symbol files, and a wait chain, with
no debugger (future spec, "Repo scripts: Dump reader").

The dumps here are built by hand, byte for byte, in the minidump layout, so the tests
need no Windows, no dbghelp and no symbol files; names come from a fake symbol source.
Every test fails on the old script, which has no `parse_dump`, `describe` or
`main_dump` (and sends a .dmp through the text path, which prints binary garbage).

Spec: none (test-only).
"""

from __future__ import annotations

import pathlib
import struct
import sys

import pytest

TOOLS = pathlib.Path(__file__).resolve().parents[2] / "tools"
sys.path.insert(0, str(TOOLS))

import resolve_freeze  # noqa: E402  # pyright: ignore[reportMissingImports]

EXE_BASE = 0x7FF6_0000_0000
EXE_SIZE = 0x20_0000
NTDLL_BASE = 0x7FFA_0000_0000
NTDLL_SIZE = 0x20_0000
STACK_START = 0x0000_00A0_0000_0000


def _str(text: str) -> bytes:
    raw = text.encode("utf-16-le")
    return struct.pack("<I", len(raw)) + raw + b"\0\0"


def dump_bytes(
    *,
    arch: int = resolve_freeze.ARCH_AMD64,
    exception: tuple[int, int, int] | None = None,
    handles: list[str] | None = None,
    threads: list[dict] | None = None,
    names: dict[int, str] | None = None,
    crash_context: tuple[int, int] | None = None,  # (rsp, rip) at the crash
) -> bytes:
    threads = threads if threads is not None else []
    names = names or {}
    n_streams = 3  # system info, module list, thread list
    n_streams += 1 if exception else 0
    n_streams += 1 if handles is not None else 0
    n_streams += 1 if names else 0
    dir_rva = 32
    area = dir_rva + 12 * n_streams  # first free offset
    body = bytearray()

    def put(raw: bytes) -> int:
        nonlocal body
        at = area + len(body)
        body += raw
        while len(body) % 8:
            body += b"\0"
        return at

    sysinfo = put(struct.pack("<HHHBB", arch, 0, 0, 0, 0) + b"\0" * 40)
    mod_strings = [
        put(_str(r"C:\prog\gremlin_platforms.exe")),
        put(_str(r"C:\Windows\System32\ntdll.dll")),
    ]
    mods = struct.pack("<I", 2)
    for base, size, stamp, name_rva in (
        (EXE_BASE, EXE_SIZE, 0x1111, mod_strings[0]),
        (NTDLL_BASE, NTDLL_SIZE, 0x2222, mod_strings[1]),
    ):
        entry = struct.pack("<QIIII", base, size, 0, stamp, name_rva)
        mods += entry + b"\0" * (108 - len(entry))
    modlist = put(mods)

    thread_blob = struct.pack("<I", len(threads))
    for t in threads:
        stack = b"".join(struct.pack("<Q", w) for w in t["stack"])
        stack_rva = put(stack)
        ctx = bytearray(1232)
        struct.pack_into("<Q", ctx, resolve_freeze.CTX_RSP, t["rsp"])
        struct.pack_into("<Q", ctx, resolve_freeze.CTX_RIP, t["rip"])
        ctx_rva = put(bytes(ctx))
        thread_blob += struct.pack("<IIIIQ", t["tid"], 0, 0, 0, 0)
        thread_blob += struct.pack("<QII", t["start"], len(stack), stack_rva)
        thread_blob += struct.pack("<II", len(ctx), ctx_rva)
    threadlist = put(thread_blob)

    streams = [
        (7, 56, sysinfo),
        (4, len(mods), modlist),
        (3, len(thread_blob), threadlist),
    ]
    if exception:
        tid, code, address = exception
        # MINIDUMP_EXCEPTION_STREAM: thread id, pad, 152-byte record, ThreadContext.
        record = struct.pack("<IIQQ", code, 0, 0, address) + b"\0" * 128
        raw = struct.pack("<II", tid, 0) + record
        if crash_context:
            ctx = bytearray(1232)
            struct.pack_into("<Q", ctx, resolve_freeze.CTX_RSP, crash_context[0])
            struct.pack_into("<Q", ctx, resolve_freeze.CTX_RIP, crash_context[1])
            raw += struct.pack("<II", len(ctx), put(bytes(ctx)))
        else:
            raw += struct.pack("<II", 0, 0)
        assert len(raw) == 168
        streams.append((6, len(raw), put(raw)))
    if handles is not None:
        type_rvas = {t: put(_str(t)) for t in sorted(set(handles))}
        raw = struct.pack("<IIII", 16, 40, len(handles), 0)
        for t in handles:
            raw += struct.pack("<QIIIIII", 4, type_rvas[t], 0, 0, 0, 1, 1) + b"\0" * 8
        streams.append((12, len(raw), put(raw)))
    if names:
        raw = struct.pack("<I", len(names))
        for tid, name in names.items():
            raw += struct.pack("<IQ", tid, put(_str(name)))
        streams.append((24, len(raw), put(raw)))

    header = struct.pack("<4sIIIIIQ", b"MDMP", 0xA793, len(streams), dir_rva, 0, 0, 0)
    directory = b"".join(struct.pack("<III", *s) for s in streams)
    assert len(header) == 32 and 32 + len(directory) == area
    return header + directory + bytes(body)


def sample_dump() -> bytes:
    def exe(off: int) -> int:
        return EXE_BASE + off

    def nt(off: int) -> int:
        return NTDLL_BASE + off

    return dump_bytes(
        exception=(11, 0xC0000005, exe(0x40)),
        handles=["Event", "Event", "Mutant"],
        names={11: "window", 22: "device-reader"},
        threads=[
            {  # the window thread: stuck in the exe, called from the exe
                "tid": 11,
                "start": STACK_START,
                "rsp": STACK_START + 16,
                "rip": exe(0x40),
                "stack": [0x1234, 0, exe(0x100), 0xDEAD_BEEF, exe(0x200)],
            },
            {  # a thread in a wait
                "tid": 22,
                "start": STACK_START,
                "rsp": STACK_START,
                "rip": nt(0x9000),
                "stack": [nt(0x9100), exe(0x300), 5],
            },
        ],
    )


class FakeSymbols:
    def name_of(self, module: str, offset: int) -> str | None:
        return {
            ("gremlin_platforms.exe", 0x40): "crash_here (a.rs:7)",
            ("gremlin_platforms.exe", 0x100): "poll_window (b.rs:9)",
            ("ntdll.dll", 0x9000): "NtWaitForSingleObject+0x14",
        }.get((module, offset))


def test_parse_reads_modules_threads_names_exception_and_handles() -> None:
    dump = resolve_freeze.parse_dump(sample_dump())
    assert [m.file for m in dump.modules] == ["gremlin_platforms.exe", "ntdll.dll"]
    assert {t.tid: t.name for t in dump.threads} == {11: "window", 22: "device-reader"}
    assert dump.exception is not None
    assert (dump.exception.thread_id, dump.exception.code) == (11, 0xC0000005)
    assert dump.handles == {"Event": 2, "Mutant": 1}


def test_frames_are_top_frame_then_module_addresses_from_the_stack_scan() -> None:
    dump = resolve_freeze.parse_dump(sample_dump())
    window = next(t for t in dump.threads if t.tid == 11)
    # rsp is 16 bytes into the stack: the two words before it are not scanned.
    assert resolve_freeze.thread_frames(dump, window) == [
        ("gremlin_platforms.exe", 0x40),
        ("gremlin_platforms.exe", 0x100),
        ("gremlin_platforms.exe", 0x200),
    ]


def test_describe_names_frames_and_lists_the_waiting_thread() -> None:
    dump = resolve_freeze.parse_dump(sample_dump())
    text = resolve_freeze.describe(dump, FakeSymbols())
    assert (
        "Exception 0xc0000005 on thread 11 at gremlin_platforms.exe+0x40  crash_here"
        in text
    )
    assert "Handles: 3 (Event 2, Mutant 1)" in text
    assert 'Thread 11 "window"' in text
    assert "  gremlin_platforms.exe+0x100  poll_window (b.rs:9)" in text
    assert "  gremlin_platforms.exe+0x300\n" in text  # no name: the offset stays
    wait = text.split("Wait chain", 1)[1]
    assert 'Thread 22 "device-reader" waits in NtWaitForSingleObject+0x14' in wait
    assert "Thread 11" not in wait


def test_a_dump_without_names_says_how_to_get_them() -> None:
    class NoSymbols:
        def name_of(self, module: str, offset: int) -> None:
            return None

    dump = resolve_freeze.parse_dump(sample_dump())
    text = resolve_freeze.describe(dump, NoSymbols())
    assert "put the .pdb files beside the .exe" in text


def test_requested_dump_without_exception_or_handle_stream() -> None:
    dump = resolve_freeze.parse_dump(dump_bytes())
    text = resolve_freeze.describe(dump, FakeSymbols())
    assert "No exception (a requested dump)." in text
    assert "no handle stream" in text


def test_refuses_what_is_not_an_x64_dump() -> None:
    with pytest.raises(ValueError, match="MDMP"):
        resolve_freeze.parse_dump(b"not a dump at all")
    with pytest.raises(ValueError, match="x64"):
        resolve_freeze.parse_dump(dump_bytes(arch=0))
    with pytest.raises(ValueError):
        resolve_freeze.parse_dump(sample_dump()[:40])


def test_system_module_is_used_only_when_stamp_and_size_match(
    tmp_path: pathlib.Path,
) -> None:
    dump = resolve_freeze.parse_dump(sample_dump())
    pe = bytearray(0x200)
    struct.pack_into("<I", pe, 0x3C, 0x80)
    pe[0x80:0x84] = b"PE\0\0"
    struct.pack_into("<I", pe, 0x80 + 8, 0x2222)
    struct.pack_into("<I", pe, 0x80 + 80, NTDLL_SIZE)
    (tmp_path / "ntdll.dll").write_bytes(pe)
    assert resolve_freeze.system_modules(dump, str(tmp_path)) == {
        "ntdll.dll": str(tmp_path / "ntdll.dll")
    }
    struct.pack_into("<I", pe, 0x80 + 8, 0x9999)  # another build
    (tmp_path / "ntdll.dll").write_bytes(pe)
    assert resolve_freeze.system_modules(dump, str(tmp_path)) == {}


def test_main_reads_a_dmp_file_by_its_signature(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    class Fake(FakeSymbols):
        def __init__(self, folder: str) -> None:
            self.extra: dict[str, str] = {}

        def close(self) -> None:
            pass

    monkeypatch.setattr(resolve_freeze, "Symbols", Fake)
    path = tmp_path / "crash.dmp"
    path.write_bytes(sample_dump())
    assert resolve_freeze.is_dump_file(str(path))
    assert resolve_freeze.main(["resolve_freeze.py", str(path), str(tmp_path)]) == 0
    out = capsys.readouterr().out
    assert "crash_here (a.rs:7)" in out and "Wait chain" in out

    text_file = tmp_path / "trace.log"
    text_file.write_text("nothing here\n", encoding="utf-8")
    assert not resolve_freeze.is_dump_file(str(text_file))


def test_crash_frames_come_from_the_exception_streams_context() -> None:
    """The thread list holds the crash handler's context for the faulting thread;
    the exception stream's ThreadContext is the crash site."""
    handler = EXE_BASE + 0x900
    crash = EXE_BASE + 0x40
    dump = resolve_freeze.parse_dump(
        dump_bytes(
            exception=(11, 0xC0000005, crash),
            crash_context=(STACK_START, crash),
            threads=[
                {
                    "tid": 11,
                    "start": STACK_START,
                    "rsp": STACK_START + 8,
                    "rip": handler,
                    "stack": [0, EXE_BASE + 0x100],
                }
            ],
        )
    )
    thread = dump.threads[0]
    assert (thread.rip, thread.rsp) == (crash, STACK_START)
    assert resolve_freeze.thread_frames(dump, thread)[:2] == [
        ("gremlin_platforms.exe", 0x40),
        ("gremlin_platforms.exe", 0x100),
    ]


def test_a_folder_module_of_another_build_is_not_named(
    tmp_path: pathlib.Path, capsys: pytest.CaptureFixture[str]
) -> None:
    pe = bytearray(0x200)
    struct.pack_into("<I", pe, 0x3C, 0x80)
    pe[0x80:0x84] = b"PE\0\0"
    struct.pack_into("<I", pe, 0x80 + 8, 0x9999)  # the dump says 0x1111
    struct.pack_into("<I", pe, 0x80 + 80, EXE_SIZE)
    (tmp_path / "gremlin_platforms.exe").write_bytes(pe)
    symbols = resolve_freeze.Symbols.__new__(resolve_freeze.Symbols)
    symbols.folder = str(tmp_path)
    symbols.bases = {}
    symbols.extra = {}
    symbols.expected = {"gremlin_platforms.exe": (0x1111, EXE_SIZE)}
    assert symbols.base_of("gremlin_platforms.exe") is None
    assert "different build" in capsys.readouterr().err
