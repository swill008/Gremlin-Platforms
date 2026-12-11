# gremlin/pipe_wire.py contract (lead, 2026-12-11; D-PIPE-PROTOCOL)
Spec: claude/program-map/13-control-api.md S1, S9, S12 (and page 12 S25); full design: claude/plans/rust-port-pipe-protocol.md sections 2-4 (choices 1a-10a, all approved).
Imports only the standard library (ctypes, hmac, hashlib, secrets, struct, json, threading, os). No gremlin imports.

Constants:
  WIRE_VERSION = 1
  HANDSHAKE_FRAME_MAX = 1024          # bytes
  FRAME_HARD_CAP = 16 * 1024 * 1024
  IO_TIMEOUT_S = 5.0                  # handshake reads, frame body after its length, every write
  PIPE_PREFIX = "\\.\pipe\\"

class PipeError(Exception):
    code: str   # one of: "auth_failed", "version_mismatch", "timeout", "closed", "too_large", "wrong_process", "bad_frame", "os_error"
    def __init__(self, code: str, message: str) -> None

class Connection:
    peer_pid: int                                   # the other end's process id (GetNamedPipeClient/ServerProcessId)
    def send(self, obj: dict, timeout: float = IO_TIMEOUT_S) -> None      # one frame; PipeError("timeout") drops the connection
    def recv(self, timeout: float | None, max_size: int = FRAME_HARD_CAP) -> dict
        # timeout = wait for the frame to start (None = until close() / stop); then IO_TIMEOUT_S for the rest.
        # A frame over max_size but within FRAME_HARD_CAP: body read and discarded, raises PipeError("too_large"), connection stays usable.
        # Over FRAME_HARD_CAP: PipeError("too_large") and the connection is closed. A frame that is not a JSON object raises PipeError("bad_frame"); the connection stays usable.
    def close(self) -> None                         # safe from any thread; wakes a blocked recv/send

class Listener:
    def __init__(self, name: str, key: bytes, link: str, *, allow_admins: bool = False) -> None
        # link: "control" or "helper". Creates the first pipe instance at once (FILE_FLAG_FIRST_PIPE_INSTANCE,
        # PIPE_REJECT_REMOTE_CLIENTS, byte mode, overlapped) with SDDL D:P(A;;GA;;;<user SID>) [+ (A;;GA;;;BA) if allow_admins].
    def accept(self, stop: threading.Event, timeout: float | None = None,
               expect_pid: int | None = None) -> Connection | None
        # Waits on the connect event and `stop` together (no self-connect). None when stop is set or timeout passes.
        # If expect_pid is given and the client's pid differs: close that instance, raise PipeError("wrong_process").
        # Runs the server side of the handshake (bounded reads). Failed handshake: raises PipeError(code); the listener stays usable.
    def close(self) -> None

def connect(name: str, key: bytes, link: str, *, timeout: float = 5.0,
            expect_pid: int | None = None) -> Connection
    # Opens with SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION; checks GetNamedPipeServerProcessId == expect_pid if given
    # (PipeError("wrong_process")); runs the client handshake; checks the server's MAC before returning.

def write_private_file(path: str | os.PathLike, data: bytes) -> None
    # Writes the file and sets a current-user-only DACL (protected) on it.

Handshake (exact bytes matter: a Rust twin must match the golden test):
  1 S->C {"proto": "gremlin-pipe", "v": 1, "link": link, "nonce": hex(32 random bytes)}
  2 C->S {"v": 1, "nonce": hex(32), "mac": hex(HMAC-SHA256(key, ("gremlin-pipe 1 client|" + link + "|" + server_nonce + "|" + client_nonce).encode()))}
  3 S->C {"ok": true, "mac": hex(HMAC-SHA256(key, "gremlin-pipe 1 server|" + link + "|" + server_nonce + "|" + client_nonce))}
       or {"ok": false, "code": "auth_failed"|"version_mismatch", "error": text, "v": 1} then close.
  Frames: 4-byte unsigned big-endian length + UTF-8 JSON object, json.dumps(obj, separators=(",", ":"), ensure_ascii=False).
  Constant-time compares (hmac.compare_digest). Handshake frames <= HANDSHAKE_FRAME_MAX.
  Helper functions exposed for the golden test: client_mac(key, link, server_nonce_hex, client_nonce_hex) -> str, server_mac(...) -> str, encode_frame(obj) -> bytes.
