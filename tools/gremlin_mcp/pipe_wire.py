"""gremlin-pipe 1: framing, handshake and security for the local named pipes.

One protocol for the control API pipe and the Device Helper pipe (page 13
S1, S9, S12; page 12 S25; claude/plans/pipe-wire-contract.md). A Rust twin
must match it byte for byte (test/golden_files/pipe_wire_handshake.json).

Wire:
  * byte-mode pipe; every frame is a 4-byte unsigned big-endian length and
    that many bytes of UTF-8 JSON holding one object;
  * a three-frame mutual HMAC-SHA256 handshake over a shared key;
  * the pipe allows the current user only (plus administrators on request),
    rejects remote clients and can't be squatted (first instance);
  * every wait is bounded or wakes on close()/stop.

Standard library only (ctypes on kernel32 and advapi32); no gremlin imports.
"""

from __future__ import annotations

import ctypes
import hashlib
import hmac
import json
import os
import secrets
import struct
import threading
import time
from collections.abc import Callable
from ctypes import wintypes
from typing import Any

WIRE_VERSION = 1
HANDSHAKE_FRAME_MAX = 1024
FRAME_HARD_CAP = 16 * 1024 * 1024
IO_TIMEOUT_S = 5.0
PIPE_PREFIX = "\\\\.\\pipe\\"

PROTO_NAME = "gremlin-pipe"

_CODES = frozenset(
    {
        "auth_failed",
        "version_mismatch",
        "timeout",
        "closed",
        "too_large",
        "wrong_process",
        "bad_frame",
        "os_error",
    }
)


class PipeError(Exception):
    """A pipe failure; ``code`` says which kind."""

    def __init__(self, code: str, message: str, *, winerror: int = 0) -> None:
        super().__init__(message)
        self.code = code
        self.message = message
        # The Windows error number behind an "os_error" (0 otherwise).
        self.winerror = winerror

    def __str__(self) -> str:
        return f"{self.message} (code: {self.code})"


# ---------------------------------------------------------------------------
# Handshake helpers (pure; the golden test pins them)


def client_mac(
    key: bytes, link: str, server_nonce_hex: str, client_nonce_hex: str
) -> str:
    text = (
        f"{PROTO_NAME} {WIRE_VERSION} client|{link}|"
        f"{server_nonce_hex}|{client_nonce_hex}"
    )
    return hmac.new(key, text.encode("utf-8"), hashlib.sha256).hexdigest()


def server_mac(
    key: bytes, link: str, server_nonce_hex: str, client_nonce_hex: str
) -> str:
    text = (
        f"{PROTO_NAME} {WIRE_VERSION} server|{link}|"
        f"{server_nonce_hex}|{client_nonce_hex}"
    )
    return hmac.new(key, text.encode("utf-8"), hashlib.sha256).hexdigest()


def encode_frame(obj: dict) -> bytes:
    try:
        body = json.dumps(
            obj, allow_nan=False, separators=(",", ":"), ensure_ascii=False
        )
    except ValueError:
        raise PipeError("bad_frame", "a frame can't hold NaN or Infinity") from None
    data = body.encode("utf-8")
    return struct.pack(">I", len(data)) + data


def _refuse_constant(name: str) -> None:
    raise ValueError(f"{name} is not valid JSON")


def _decode_body(body: bytes) -> dict:
    try:
        obj = json.loads(body.decode("utf-8"), parse_constant=_refuse_constant)
    except (UnicodeDecodeError, ValueError) as e:
        raise PipeError("bad_frame", f"frame is not JSON: {e}") from None
    if not isinstance(obj, dict):
        raise PipeError("bad_frame", "frame is not a JSON object")
    return obj


def _is_nonce(value: object) -> bool:
    return (
        isinstance(value, str)
        and len(value) == 64
        and all(c in "0123456789abcdef" for c in value)
    )


def _same(a: str, b: object) -> bool:
    if not isinstance(b, str):
        return False
    return hmac.compare_digest(a.encode("utf-8"), b.encode("utf-8"))


def _pipe_path(name: str) -> str:
    return name if name.lower().startswith(PIPE_PREFIX) else PIPE_PREFIX + name


# ---------------------------------------------------------------------------
# Windows declarations (64-bit safe: every argtype and restype is declared)

_k32 = ctypes.WinDLL("kernel32", use_last_error=True)
_adv = ctypes.WinDLL("advapi32", use_last_error=True)

_HANDLE = wintypes.HANDLE
_DWORD = wintypes.DWORD
_BOOL = wintypes.BOOL
_LPVOID = ctypes.c_void_p
_INVALID_HANDLE = ctypes.c_void_p(-1).value


class _OVERLAPPED(ctypes.Structure):
    _fields_ = [
        ("Internal", ctypes.c_size_t),
        ("InternalHigh", ctypes.c_size_t),
        ("Offset", _DWORD),
        ("OffsetHigh", _DWORD),
        ("hEvent", _HANDLE),
    ]


class _SECURITY_ATTRIBUTES(ctypes.Structure):
    _fields_ = [
        ("nLength", _DWORD),
        ("lpSecurityDescriptor", _LPVOID),
        ("bInheritHandle", _BOOL),
    ]


def _fn(
    dll: ctypes.WinDLL, name: str, restype: object, *argtypes: object
) -> Callable[..., Any]:
    f = getattr(dll, name)
    f.restype = restype
    f.argtypes = list(argtypes)
    return f


_POV = ctypes.POINTER(_OVERLAPPED)
_PDWORD = ctypes.POINTER(_DWORD)
_PULONG = ctypes.POINTER(wintypes.ULONG)

_CreateNamedPipeW = _fn(
    _k32,
    "CreateNamedPipeW",
    _HANDLE,
    wintypes.LPCWSTR,
    _DWORD,
    _DWORD,
    _DWORD,
    _DWORD,
    _DWORD,
    _DWORD,
    ctypes.POINTER(_SECURITY_ATTRIBUTES),
)
_ConnectNamedPipe = _fn(_k32, "ConnectNamedPipe", _BOOL, _HANDLE, _POV)
_DisconnectNamedPipe = _fn(_k32, "DisconnectNamedPipe", _BOOL, _HANDLE)
_CreateFileW = _fn(
    _k32,
    "CreateFileW",
    _HANDLE,
    wintypes.LPCWSTR,
    _DWORD,
    _DWORD,
    ctypes.POINTER(_SECURITY_ATTRIBUTES),
    _DWORD,
    _DWORD,
    _HANDLE,
)
_WaitNamedPipeW = _fn(_k32, "WaitNamedPipeW", _BOOL, wintypes.LPCWSTR, _DWORD)
_ReadFile = _fn(_k32, "ReadFile", _BOOL, _HANDLE, _LPVOID, _DWORD, _PDWORD, _POV)
_WriteFile = _fn(_k32, "WriteFile", _BOOL, _HANDLE, _LPVOID, _DWORD, _PDWORD, _POV)
_GetOverlappedResult = _fn(
    _k32, "GetOverlappedResult", _BOOL, _HANDLE, _POV, _PDWORD, _BOOL
)
_CancelIoEx = _fn(_k32, "CancelIoEx", _BOOL, _HANDLE, _POV)
_CreateEventW = _fn(
    _k32, "CreateEventW", _HANDLE, _LPVOID, _BOOL, _BOOL, wintypes.LPCWSTR
)
_SetEvent = _fn(_k32, "SetEvent", _BOOL, _HANDLE)
_ResetEvent = _fn(_k32, "ResetEvent", _BOOL, _HANDLE)
_WaitForSingleObject = _fn(_k32, "WaitForSingleObject", _DWORD, _HANDLE, _DWORD)
_WaitForMultipleObjects = _fn(
    _k32,
    "WaitForMultipleObjects",
    _DWORD,
    _DWORD,
    ctypes.POINTER(_HANDLE),
    _BOOL,
    _DWORD,
)
_CloseHandle = _fn(_k32, "CloseHandle", _BOOL, _HANDLE)
_GetCurrentProcess = _fn(_k32, "GetCurrentProcess", _HANDLE)
_LocalFree = _fn(_k32, "LocalFree", _LPVOID, _LPVOID)
_GetNamedPipeClientProcessId = _fn(
    _k32, "GetNamedPipeClientProcessId", _BOOL, _HANDLE, _PULONG
)
_GetNamedPipeServerProcessId = _fn(
    _k32, "GetNamedPipeServerProcessId", _BOOL, _HANDLE, _PULONG
)

_OpenProcessToken = _fn(
    _adv, "OpenProcessToken", _BOOL, _HANDLE, _DWORD, ctypes.POINTER(_HANDLE)
)
_GetTokenInformation = _fn(
    _adv, "GetTokenInformation", _BOOL, _HANDLE, ctypes.c_int, _LPVOID, _DWORD, _PDWORD
)
_ConvertSidToStringSidW = _fn(
    _adv, "ConvertSidToStringSidW", _BOOL, _LPVOID, ctypes.POINTER(wintypes.LPWSTR)
)
_ConvertSddlToSd = _fn(
    _adv,
    "ConvertStringSecurityDescriptorToSecurityDescriptorW",
    _BOOL,
    wintypes.LPCWSTR,
    _DWORD,
    ctypes.POINTER(_LPVOID),
    _PULONG,
)
_GetSecurityDescriptorDacl = _fn(
    _adv,
    "GetSecurityDescriptorDacl",
    _BOOL,
    _LPVOID,
    ctypes.POINTER(_BOOL),
    ctypes.POINTER(_LPVOID),
    ctypes.POINTER(_BOOL),
)
_SetNamedSecurityInfoW = _fn(
    _adv,
    "SetNamedSecurityInfoW",
    _DWORD,
    wintypes.LPWSTR,
    ctypes.c_int,
    _DWORD,
    _LPVOID,
    _LPVOID,
    _LPVOID,
    _LPVOID,
)

_PIPE_ACCESS_DUPLEX = 0x00000003
_FILE_FLAG_OVERLAPPED = 0x40000000
_FILE_FLAG_FIRST_PIPE_INSTANCE = 0x00080000
_PIPE_TYPE_BYTE = 0x0
_PIPE_READMODE_BYTE = 0x0
_PIPE_WAIT = 0x0
_PIPE_REJECT_REMOTE_CLIENTS = 0x8
_PIPE_UNLIMITED_INSTANCES = 255
_PIPE_BUFFER = 64 * 1024
_GENERIC_READ = 0x80000000
_GENERIC_WRITE = 0x40000000
_OPEN_EXISTING = 3
_CREATE_NEW = 1
_FILE_ATTRIBUTE_NORMAL = 0x80
_SECURITY_SQOS_PRESENT = 0x00100000
_SECURITY_IDENTIFICATION = 0x00010000
_TOKEN_QUERY = 0x0008
_TOKEN_USER = 1
_SDDL_REVISION_1 = 1
_SE_FILE_OBJECT = 1
_DACL_SECURITY_INFORMATION = 0x00000004
_PROTECTED_DACL_SECURITY_INFORMATION = 0x80000000

_ERROR_FILE_NOT_FOUND = 2
_ERROR_BROKEN_PIPE = 109
_ERROR_PIPE_BUSY = 231
_ERROR_NO_DATA = 232
_ERROR_PIPE_NOT_CONNECTED = 233
_ERROR_PIPE_CONNECTED = 535
_ERROR_OPERATION_ABORTED = 995
_ERROR_IO_INCOMPLETE = 996
_ERROR_IO_PENDING = 997
_ERROR_SEM_TIMEOUT = 121
_ERROR_NOT_FOUND = 1168
_CLOSED_ERRORS = frozenset(
    {
        _ERROR_BROKEN_PIPE,
        _ERROR_NO_DATA,
        _ERROR_PIPE_NOT_CONNECTED,
        _ERROR_OPERATION_ABORTED,
    }
)

_WAIT_OBJECT_0 = 0
_WAIT_TIMEOUT = 258
_WAIT_SLICE_MS = 100  # longest single OS wait; stop flags are polled
_CANCEL_WAIT_MS = 2000  # how long a cancelled I/O may take to finish
_READ_CHUNK = 64 * 1024


def _os_error(what: str, err: int | None = None) -> PipeError:
    if err is None:
        err = ctypes.get_last_error()
    return PipeError(
        "os_error", f"{what} failed: {ctypes.FormatError(err)}", winerror=err
    )


def _new_event() -> int:
    h = _CreateEventW(None, True, False, None)
    if not h:
        raise _os_error("CreateEventW")
    return h


# ---------------------------------------------------------------------------
# Security

_user_sid_cache: str | None = None


def _current_user_sid() -> str:
    """The current process user's SID as text (S-1-5-21-...)."""
    global _user_sid_cache
    if _user_sid_cache is not None:
        return _user_sid_cache
    token = _HANDLE()
    if not _OpenProcessToken(_GetCurrentProcess(), _TOKEN_QUERY, ctypes.byref(token)):
        raise _os_error("OpenProcessToken")
    try:
        size = _DWORD(0)
        _GetTokenInformation(token, _TOKEN_USER, None, 0, ctypes.byref(size))
        buf = ctypes.create_string_buffer(max(size.value, 1))
        if not _GetTokenInformation(token, _TOKEN_USER, buf, size, ctypes.byref(size)):
            raise _os_error("GetTokenInformation")
        # TOKEN_USER starts with SID_AND_ATTRIBUTES, whose first field is
        # the SID pointer.
        psid = ctypes.cast(buf, ctypes.POINTER(_LPVOID))[0]
        text = wintypes.LPWSTR()
        if not _ConvertSidToStringSidW(psid, ctypes.byref(text)):
            raise _os_error("ConvertSidToStringSidW")
        try:
            sid = text.value or ""
        finally:
            _LocalFree(ctypes.cast(text, _LPVOID))
    finally:
        _CloseHandle(token)
    _user_sid_cache = sid
    return sid


class _SecurityDescriptor:
    """A self-relative security descriptor made from SDDL; free() it."""

    def __init__(self, sddl: str) -> None:
        psd = _LPVOID()
        if not _ConvertSddlToSd(sddl, _SDDL_REVISION_1, ctypes.byref(psd), None):
            raise _os_error("ConvertStringSecurityDescriptorToSecurityDescriptorW")
        self.ptr = psd.value
        self.attributes = _SECURITY_ATTRIBUTES(
            ctypes.sizeof(_SECURITY_ATTRIBUTES), self.ptr, False
        )

    def dacl(self) -> int | None:
        present = _BOOL()
        pdacl = _LPVOID()
        defaulted = _BOOL()
        if not _GetSecurityDescriptorDacl(
            self.ptr,
            ctypes.byref(present),
            ctypes.byref(pdacl),
            ctypes.byref(defaulted),
        ):
            raise _os_error("GetSecurityDescriptorDacl")
        return pdacl.value

    def free(self) -> None:
        if self.ptr:
            _LocalFree(self.ptr)
            self.ptr = None


def _pipe_sddl(allow_admins: bool) -> str:
    sddl = f"D:P(A;;GA;;;{_current_user_sid()})"
    if allow_admins:
        sddl += "(A;;GA;;;BA)"
    return sddl


def write_private_file(path: str | os.PathLike, data: bytes) -> None:
    """Writes ``data`` to ``path`` readable by the current user only.

    The bytes go to a new file in the same folder that is created with a
    protected, current-user-only DACL, which then replaces ``path``; the
    DACL is set again on the final name so it holds whatever was there.
    """
    target = os.fspath(path)
    tmp = f"{target}.{secrets.token_hex(6)}.tmp"
    sd = _SecurityDescriptor(f"D:P(A;;FA;;;{_current_user_sid()})")
    try:
        h = _CreateFileW(
            tmp,
            _GENERIC_WRITE,
            0,
            ctypes.byref(sd.attributes),
            _CREATE_NEW,
            _FILE_ATTRIBUTE_NORMAL,
            None,
        )
        if h is None or h == _INVALID_HANDLE:
            raise _os_error("CreateFileW")
        try:
            buf = ctypes.create_string_buffer(bytes(data), len(data))
            done = 0
            while done < len(data):
                written = _DWORD(0)
                if not _WriteFile(
                    h,
                    ctypes.byref(buf, done),
                    len(data) - done,
                    ctypes.byref(written),
                    None,
                ):
                    raise _os_error("WriteFile")
                done += written.value
        finally:
            _CloseHandle(h)
        try:
            os.replace(tmp, target)
        except OSError:
            try:
                os.remove(tmp)
            except OSError:
                pass
            raise
        err = _SetNamedSecurityInfoW(
            target,
            _SE_FILE_OBJECT,
            _DACL_SECURITY_INFORMATION | _PROTECTED_DACL_SECURITY_INFORMATION,
            None,
            None,
            sd.dacl(),
            None,
        )
        if err != 0:
            raise _os_error("SetNamedSecurityInfoW", err)
    finally:
        sd.free()


# ---------------------------------------------------------------------------
# Connection


class Connection:
    """One connected pipe end, server or client side.

    send() and recv() may run on different threads at once; close() is
    safe from any thread and wakes both. The handle itself is closed by
    whichever of close() or the last running I/O comes last, so a handle
    value is never reused under a running call.
    """

    def __init__(self, handle: int, peer_pid: int) -> None:
        self.peer_pid = peer_pid
        self._h = handle
        self._lock = threading.Lock()
        self._read_lock = threading.Lock()
        self._write_lock = threading.Lock()
        self._busy = 0
        self._closed = False
        self._freed = False
        self._close_event = _new_event()
        self._read_event = _new_event()
        self._write_event = _new_event()
        # Buffers of I/O that didn't finish cancelling: the kernel may still
        # write to them, so they live as long as the connection object.
        self._stuck: list = []

    # -- life cycle --------------------------------------------------------

    @property
    def closed(self) -> bool:
        return self._closed

    def close(self) -> None:
        with self._lock:
            if self._closed:
                return
            self._closed = True
            _SetEvent(self._close_event)
            if self._busy:
                _CancelIoEx(self._h, None)
                return
        self._free()

    def _free(self) -> None:
        with self._lock:
            if self._freed:
                return
            self._freed = True
        _CloseHandle(self._h)
        # Events stay valid while a waiter may still hold them: only the
        # thread that frees (no I/O running) gets here.
        for ev in (self._close_event, self._read_event, self._write_event):
            _CloseHandle(ev)

    def _enter(self) -> None:
        with self._lock:
            if self._closed:
                raise PipeError("closed", "the pipe is closed")
            self._busy += 1

    def _leave(self) -> None:
        with self._lock:
            self._busy -= 1
            last = self._closed and self._busy == 0
        if last:
            self._free()

    def __del__(self) -> None:
        try:
            self.close()
        except Exception:
            pass

    # -- low-level I/O -----------------------------------------------------

    def _wait(self, event: int, deadline: float | None) -> str:
        """Waits for ``event`` or close(); returns "io", "closed" or "timeout"."""
        handles = (_HANDLE * 2)(event, self._close_event)
        while True:
            if deadline is None:
                ms = _WAIT_SLICE_MS
            else:
                left = deadline - time.monotonic()
                if left <= 0:
                    return "timeout"
                ms = max(1, min(_WAIT_SLICE_MS, int(left * 1000)))
            rc = _WaitForMultipleObjects(2, handles, False, ms)
            if rc == _WAIT_OBJECT_0:
                return "io"
            if rc == _WAIT_OBJECT_0 + 1:
                return "closed"
            if rc != _WAIT_TIMEOUT:
                raise _os_error("WaitForMultipleObjects")

    def _io(
        self, write: bool, buf: object, nbytes: int, deadline: float | None
    ) -> tuple[int, str]:
        """One overlapped ReadFile/WriteFile; returns (bytes, how it ended).

        "how" is "io" when it finished, or "timeout"/"closed" when it was
        cancelled (bytes may still be above 0 if it finished in the race).
        """
        event = self._write_event if write else self._read_event
        ov = _OVERLAPPED()
        ov.hEvent = event
        _ResetEvent(event)
        try:
            return self._io_posted(write, ov, event, buf, nbytes, deadline)
        except PipeError:
            raise
        except BaseException:
            # Interrupted (Ctrl-C, a test's stall watch) with the I/O still
            # posted: stop it and close, or the next read would queue behind
            # it and the interrupted call's late answer be read as the next.
            self._abandon(ov, event, buf)
            raise

    def _abandon(self, ov: _OVERLAPPED, event: int, buf: object) -> None:
        """Cancels an interrupted I/O, keeps its memory if the kernel may
        still write to it, and closes the connection."""
        if (
            _CancelIoEx(self._h, ctypes.byref(ov))
            or ctypes.get_last_error() != _ERROR_NOT_FOUND
        ):
            _WaitForSingleObject(event, _CANCEL_WAIT_MS)
        done = _DWORD(0)
        if (
            not _GetOverlappedResult(
                self._h, ctypes.byref(ov), ctypes.byref(done), False
            )
            and ctypes.get_last_error() == _ERROR_IO_INCOMPLETE
        ):
            _leaked.append((ov, buf))
        self.close()

    def _io_posted(
        self,
        write: bool,
        ov: _OVERLAPPED,
        event: int,
        buf: object,
        nbytes: int,
        deadline: float | None,
    ) -> tuple[int, str]:
        op = _WriteFile if write else _ReadFile
        how = "io"
        if not op(self._h, buf, nbytes, None, ctypes.byref(ov)):
            err = ctypes.get_last_error()
            if err != _ERROR_IO_PENDING:
                if err in _CLOSED_ERRORS:
                    raise PipeError("closed", "the other end closed the pipe")
                raise _os_error("WriteFile" if write else "ReadFile", err)
            how = self._wait(event, deadline)
            if how != "io":
                _CancelIoEx(self._h, ctypes.byref(ov))
                _WaitForSingleObject(event, _CANCEL_WAIT_MS)
        done = _DWORD(0)
        if not _GetOverlappedResult(
            self._h, ctypes.byref(ov), ctypes.byref(done), False
        ):
            err = ctypes.get_last_error()
            if err == _ERROR_IO_INCOMPLETE:
                self._stuck.append((ov, buf))
                self.close()
                raise PipeError("closed", "pipe I/O did not stop")
            if err == _ERROR_OPERATION_ABORTED and how == "timeout":
                return 0, "timeout"
            if err in _CLOSED_ERRORS or self._closed:
                raise PipeError("closed", "the pipe is closed")
            raise _os_error("GetOverlappedResult", err)
        if how != "io" and done.value == 0:
            if how == "closed":
                raise PipeError("closed", "the pipe is closed")
            return 0, how
        return done.value, "io"

    def _read_exact(self, n: int, deadline: float | None) -> bytes:
        out = bytearray()
        buf = ctypes.create_string_buffer(min(max(n, 1), _READ_CHUNK))
        while len(out) < n:
            want = min(n - len(out), len(buf))
            got, how = self._io(False, buf, want, deadline)
            if how == "timeout":
                self.close()
                raise PipeError("timeout", "the frame did not arrive in time")
            out += buf.raw[:got]
        return bytes(out)

    def _skip(self, n: int, deadline: float) -> None:
        buf = ctypes.create_string_buffer(min(max(n, 1), _READ_CHUNK))
        left = n
        while left > 0:
            got, how = self._io(False, buf, min(left, len(buf)), deadline)
            if how == "timeout":
                self.close()
                raise PipeError("timeout", "the frame did not arrive in time")
            left -= got

    def _write_raw(self, data: bytes, timeout: float = IO_TIMEOUT_S) -> None:
        """Writes bytes as they are (tests use it to send broken frames)."""
        self._enter()
        try:
            with self._write_lock:
                deadline = time.monotonic() + timeout
                buf = ctypes.create_string_buffer(data, len(data))
                done = 0
                while done < len(data):
                    got, how = self._io(
                        True, ctypes.byref(buf, done), len(data) - done, deadline
                    )
                    if how == "timeout":
                        self._stuck.append(buf)
                        self.close()
                        raise PipeError("timeout", "the other end did not read in time")
                    done += got
        finally:
            self._leave()

    # -- frames ------------------------------------------------------------

    def send(self, obj: dict, timeout: float = IO_TIMEOUT_S) -> None:
        if not isinstance(obj, dict):
            raise TypeError("a frame must be a dict")
        data = encode_frame(obj)
        if len(data) - 4 > FRAME_HARD_CAP:
            raise PipeError(
                "too_large",
                f"frame of {len(data) - 4} bytes is over the "
                f"{FRAME_HARD_CAP} byte limit",
            )
        self._write_raw(data, timeout)

    def recv(self, timeout: float | None, max_size: int = FRAME_HARD_CAP) -> dict:
        return self._recv(timeout, max_size, discard=True)

    def _recv(self, timeout: float | None, max_size: int, discard: bool) -> dict:
        self._enter()
        try:
            with self._read_lock:
                start_deadline = (
                    None if timeout is None else time.monotonic() + max(0.0, timeout)
                )
                # Wait for the frame to start without giving up the
                # connection on a timeout.
                hbuf = ctypes.create_string_buffer(4)
                got, how = self._io(False, hbuf, 4, start_deadline)
                if how == "timeout":
                    raise PipeError("timeout", "no frame arrived in time")
                frame_deadline = time.monotonic() + IO_TIMEOUT_S
                header = hbuf.raw[:got]
                if got < 4:
                    header += self._read_exact(4 - got, frame_deadline)
                (size,) = struct.unpack(">I", header)
                if size > FRAME_HARD_CAP:
                    self.close()
                    raise PipeError(
                        "too_large",
                        f"frame of {size} bytes is over the "
                        f"{FRAME_HARD_CAP} byte limit",
                    )
                if size > max_size:
                    if not discard:
                        self.close()
                        raise PipeError(
                            "too_large", f"frame of {size} bytes is over {max_size}"
                        )
                    self._skip(size, frame_deadline)
                    raise PipeError(
                        "too_large", f"frame of {size} bytes is over {max_size}"
                    )
                body = self._read_exact(size, frame_deadline) if size else b""
                return _decode_body(body)
        finally:
            self._leave()


def _peer_pid(handle: int, server_side: bool) -> int:
    pid = wintypes.ULONG(0)
    fn = _GetNamedPipeClientProcessId if server_side else _GetNamedPipeServerProcessId
    if not fn(handle, ctypes.byref(pid)):
        raise _os_error("GetNamedPipe*ProcessId")
    return pid.value


# ---------------------------------------------------------------------------
# Handshake


def _refuse(conn: Connection, code: str, text: str) -> PipeError:
    try:
        conn.send(
            {"ok": False, "code": code, "error": text, "v": WIRE_VERSION}, timeout=1.0
        )
    except PipeError:
        pass
    return PipeError(code, text)


def _server_handshake(conn: Connection, key: bytes, link: str) -> None:
    server_nonce = secrets.token_hex(32)
    conn.send(
        {"proto": PROTO_NAME, "v": WIRE_VERSION, "link": link, "nonce": server_nonce}
    )
    try:
        msg = conn._recv(IO_TIMEOUT_S, HANDSHAKE_FRAME_MAX, discard=False)
    except PipeError as e:
        if e.code in ("bad_frame", "too_large"):
            raise _refuse(conn, "auth_failed", "malformed handshake") from None
        raise
    v = msg.get("v")
    if type(v) is not int or v != WIRE_VERSION:
        raise _refuse(
            conn, "version_mismatch", f"pipe protocol {WIRE_VERSION} expected, got {v}"
        )
    client_nonce = msg.get("nonce")
    if not _is_nonce(client_nonce):
        raise _refuse(conn, "auth_failed", "malformed handshake")
    assert isinstance(client_nonce, str)
    expected = client_mac(key, link, server_nonce, client_nonce)
    if not _same(expected, msg.get("mac")):
        raise _refuse(conn, "auth_failed", "the key check failed")
    conn.send({"ok": True, "mac": server_mac(key, link, server_nonce, client_nonce)})


def _client_handshake(conn: Connection, key: bytes, link: str, deadline: float) -> None:
    def left() -> float:
        return max(0.0, min(IO_TIMEOUT_S, deadline - time.monotonic()))

    hello = conn._recv(left(), HANDSHAKE_FRAME_MAX, discard=False)
    if hello.get("proto") != PROTO_NAME:
        raise PipeError("bad_frame", "the pipe does not speak gremlin-pipe")
    v = hello.get("v")
    if type(v) is not int or v != WIRE_VERSION:
        raise PipeError(
            "version_mismatch", f"pipe protocol {WIRE_VERSION} expected, got {v}"
        )
    server_nonce = hello.get("nonce")
    if not _is_nonce(server_nonce):
        raise PipeError("bad_frame", "malformed handshake")
    assert isinstance(server_nonce, str)
    # A different link name is not refused here: the MAC then fails on
    # the server, which answers auth_failed and logs it.
    client_nonce = secrets.token_hex(32)
    conn.send(
        {
            "v": WIRE_VERSION,
            "nonce": client_nonce,
            "mac": client_mac(key, link, server_nonce, client_nonce),
        },
        timeout=max(left(), 0.001),
    )
    answer = conn._recv(left(), HANDSHAKE_FRAME_MAX, discard=False)
    if answer.get("ok") is True:
        expected = server_mac(key, link, server_nonce, client_nonce)
        if not _same(expected, answer.get("mac")):
            raise PipeError("auth_failed", "the server failed the key check")
        return
    code = answer.get("code")
    text = answer.get("error")
    if code not in ("auth_failed", "version_mismatch"):
        code = "auth_failed"
    raise PipeError(str(code), str(text) if text else "handshake refused")


# ---------------------------------------------------------------------------
# Listener (server)


class Listener:
    """The server end of one pipe name.

    It always holds one waiting instance, so the name can't be taken by
    another program while the listener lives.
    """

    def __init__(
        self, name: str, key: bytes, link: str, *, allow_admins: bool = False
    ) -> None:
        self.name = _pipe_path(name)
        self._key = bytes(key)
        self._link = link
        self._lock = threading.Lock()
        self._accept_lock = threading.Lock()
        self._closed = False
        self._accepting = False
        self._sd = _SecurityDescriptor(_pipe_sddl(allow_admins))
        self._close_event = _new_event()
        self._connect_event = _new_event()
        try:
            self._pending: int | None = self._create(first=True)
        except BaseException:
            self._sd.free()
            _CloseHandle(self._close_event)
            _CloseHandle(self._connect_event)
            raise

    def _create(self, first: bool) -> int:
        mode = _PIPE_ACCESS_DUPLEX | _FILE_FLAG_OVERLAPPED
        if first:
            mode |= _FILE_FLAG_FIRST_PIPE_INSTANCE
        h = _CreateNamedPipeW(
            self.name,
            mode,
            _PIPE_TYPE_BYTE
            | _PIPE_READMODE_BYTE
            | _PIPE_WAIT
            | _PIPE_REJECT_REMOTE_CLIENTS,
            _PIPE_UNLIMITED_INSTANCES,
            _PIPE_BUFFER,
            _PIPE_BUFFER,
            0,
            ctypes.byref(self._sd.attributes),
        )
        if h is None or h == _INVALID_HANDLE:
            raise _os_error(f"CreateNamedPipeW({self.name})")
        return h

    def _wait_connect(self, stop: threading.Event, deadline: float | None) -> str:
        handles = (_HANDLE * 2)(self._connect_event, self._close_event)
        while True:
            if stop.is_set():
                return "stop"
            ms = _WAIT_SLICE_MS
            if deadline is not None:
                left = deadline - time.monotonic()
                if left <= 0:
                    return "stop"
                ms = max(1, min(ms, int(left * 1000)))
            rc = _WaitForMultipleObjects(2, handles, False, ms)
            if rc == _WAIT_OBJECT_0:
                return "io"
            if rc == _WAIT_OBJECT_0 + 1:
                return "stop"
            if rc != _WAIT_TIMEOUT:
                raise _os_error("WaitForMultipleObjects")

    def _accept_raw(
        self,
        stop: threading.Event,
        timeout: float | None = None,
        expect_pid: int | None = None,
    ) -> Connection | None:
        """Waits for a client; no handshake (accept() adds it)."""
        deadline = None if timeout is None else time.monotonic() + timeout
        with self._accept_lock:
            with self._lock:
                if self._closed:
                    raise PipeError("closed", "the listener is closed")
                self._accepting = True
            try:
                handle = self._connected_instance(stop, deadline)
            finally:
                with self._lock:
                    self._accepting = False
                    closed = self._closed
                if closed:
                    self._free()
            if handle is None:
                return None
        try:
            peer = _peer_pid(handle, server_side=True)
        except PipeError:
            _CloseHandle(handle)
            raise
        conn = Connection(handle, peer)
        if expect_pid is not None and peer != expect_pid:
            conn.close()
            raise PipeError(
                "wrong_process", f"pipe client is process {peer}, expected {expect_pid}"
            )
        return conn

    def _connected_instance(
        self, stop: threading.Event, deadline: float | None
    ) -> int | None:
        while True:
            if self._closed or stop.is_set():
                return None
            if self._pending is None:
                self._pending = self._create(first=False)
            handle = self._pending
            ov = _OVERLAPPED()
            ov.hEvent = self._connect_event
            _ResetEvent(self._connect_event)
            connected = bool(_ConnectNamedPipe(handle, ctypes.byref(ov)))
            if not connected:
                err = ctypes.get_last_error()
                if err == _ERROR_PIPE_CONNECTED:
                    connected = True
                elif err == _ERROR_NO_DATA:
                    # The client came and went already: reuse the instance.
                    _DisconnectNamedPipe(handle)
                    continue
                elif err != _ERROR_IO_PENDING:
                    raise _os_error("ConnectNamedPipe", err)
            if not connected:
                how = self._wait_connect(stop, deadline)
                if how != "io":
                    _CancelIoEx(handle, ctypes.byref(ov))
                    _WaitForSingleObject(self._connect_event, _CANCEL_WAIT_MS)
                done = _DWORD(0)
                ok = _GetOverlappedResult(
                    handle, ctypes.byref(ov), ctypes.byref(done), False
                )
                if not ok:
                    err = ctypes.get_last_error()
                    if err == _ERROR_IO_INCOMPLETE:
                        # Cancel didn't finish: drop the instance with
                        # its OVERLAPPED kept alive.
                        self._pending = None
                        _leaked.append(ov)
                        _CloseHandle(handle)
                        return None
                    if err == _ERROR_OPERATION_ABORTED and how != "io":
                        return None
                    if err == _ERROR_NO_DATA:
                        _DisconnectNamedPipe(handle)
                        continue
                    raise _os_error("ConnectNamedPipe", err)
                if how != "io":
                    # A client got in during the cancel; let it go so the
                    # instance stays free for the next accept().
                    _DisconnectNamedPipe(handle)
                    return None
            # Connected: hand this instance out and keep a fresh one
            # waiting so the name stays ours.
            self._pending = None
            try:
                self._pending = self._create(first=False)
            except PipeError:
                pass
            return handle

    def accept(
        self,
        stop: threading.Event,
        timeout: float | None = None,
        expect_pid: int | None = None,
    ) -> Connection | None:
        conn = self._accept_raw(stop, timeout, expect_pid)
        if conn is None:
            return None
        try:
            _server_handshake(conn, self._key, self._link)
        except BaseException:
            conn.close()
            raise
        return conn

    def close(self) -> None:
        with self._lock:
            if self._closed:
                return
            self._closed = True
            _SetEvent(self._close_event)
            if self._accepting:
                return  # the running accept frees the handles
        self._free()

    def _free(self) -> None:
        if self._pending is not None:
            _CloseHandle(self._pending)
            self._pending = None
        if self._sd.ptr:
            self._sd.free()
            _CloseHandle(self._close_event)
            _CloseHandle(self._connect_event)

    def __del__(self) -> None:
        try:
            self.close()
        except Exception:
            pass


_leaked: list = []


# ---------------------------------------------------------------------------
# Client


def _open_client(name: str, deadline: float) -> Connection:
    """Opens the pipe (no handshake); waits while every instance is busy."""
    path = _pipe_path(name)
    while True:
        h = _CreateFileW(
            path,
            _GENERIC_READ | _GENERIC_WRITE,
            0,
            None,
            _OPEN_EXISTING,
            _FILE_FLAG_OVERLAPPED | _SECURITY_SQOS_PRESENT | _SECURITY_IDENTIFICATION,
            None,
        )
        if h is not None and h != _INVALID_HANDLE:
            break
        err = ctypes.get_last_error()
        if err != _ERROR_PIPE_BUSY:
            if err == _ERROR_FILE_NOT_FOUND:
                raise PipeError("os_error", f"no pipe named {path}", winerror=err)
            raise _os_error(f"CreateFileW({path})", err)
        left = deadline - time.monotonic()
        if left <= 0:
            raise PipeError("timeout", f"pipe {path} stayed busy")
        if not _WaitNamedPipeW(path, max(1, int(min(left, 1.0) * 1000))):
            err = ctypes.get_last_error()
            if err not in (_ERROR_SEM_TIMEOUT, _ERROR_FILE_NOT_FOUND, _ERROR_PIPE_BUSY):
                raise _os_error("WaitNamedPipeW", err)
    try:
        peer = _peer_pid(h, server_side=False)
    except PipeError:
        _CloseHandle(h)
        raise
    return Connection(h, peer)


def connect(
    name: str,
    key: bytes,
    link: str,
    *,
    timeout: float = 5.0,
    expect_pid: int | None = None,
) -> Connection:
    deadline = time.monotonic() + timeout
    conn = _open_client(name, deadline)
    try:
        if expect_pid is not None and conn.peer_pid != expect_pid:
            raise PipeError(
                "wrong_process",
                f"pipe server is process {conn.peer_pid}, expected {expect_pid}",
            )
        _client_handshake(conn, bytes(key), link, deadline)
    except BaseException:
        conn.close()
        raise
    return conn
