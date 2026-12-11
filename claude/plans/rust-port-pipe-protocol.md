# Proposal: one pipe protocol for the Rust port (control API and Device Helper)

Status: proposal only, written 2026-12-11 by agent E-PIPE on the `rust-port` branch.
Nothing here is approved. Section 5 lists spec changes the user must approve before any
code changes. Inputs: claude/plans/rust-port.md, claude/audits/2026-12-11-rust-port-study/
README.md (major item 6), RP-DEPS.md (rows at lines 64 and 85), RP-WINAPI.md (rows at
lines 50 and 75).

Python standard library references are to the copy on this PC,
`C:\Users\Stacie\AppData\Local\Programs\Python\Python313\Lib\multiprocessing\connection.py`
(Python 3.13.15), written below as `mpc.py`.

## 1. What each link sends today

### 1.1 Which code uses the pipes

A search of `gremlin/`, `gremlin_ctl/`, `joystick_gremlin.py`, `input_tester.py`,
`gremlin_device_helper.py` and `tools/gremlin_mcp/` for `multiprocessing.connection` and
`pickle` finds exactly two links (the many `EventListener` hits are Qt signals, not pipes):

| Link | Server (listener) | Client | Code |
|---|---|---|---|
| Control API | the program, `gremlin/control_api.py:452-524` (`_PipeListener`, `_handshake`), `_Server` at 567-640 | `gremlin_ctl/client.py:145-174` (`_open_pipe`), used by `gremlin-ctl.exe` (`gremlin_ctl/cli.py`) and by the MCP server, which only calls `gremlin_ctl.client.connect()` (`tools/gremlin_mcp/server.py:126-131`) | JSON over `send_bytes`/`recv_bytes` |
| Device Helper | the program, `gremlin/device_disable.py:338-383` (`_PipeListener`), `DeviceDisabler._connect` at 552-603, `_ask` at 656-675, `stop_helper` at 634-654 | the elevated helper, `gremlin_device_helper.py:264-268` (`_connect`), `serve` at 234-261 | pickle over `send`/`recv` |

`input_tester.py`, `joystick_gremlin.py` and `gremlin/input_tester_link.py` use neither
`multiprocessing` nor `pickle`. The helper's other mode (driver jobs, `--jobs`/`--results`,
`gremlin_device_helper.py:280-331`) uses JSON files, not a pipe, and is out of scope.

Tests that open real pipes with `multiprocessing.connection` and must move with the
protocol: `test/unit/test_control_api.py:25,194`, `test/unit/test_gremlin_ctl_client.py:16`,
`test/unit/test_gremlin_ctl_cli.py:17`, `test/unit/test_ssm_disable.py:605,630`. Helper
tests (`test_ssm_helper.py` and others) drive `serve()` through the `Connection` protocol
seam and fakes; they were not read line by line here.

### 1.2 Transport and framing (both links)

- **Pipe.** `PipeListener._new_handle` (`mpc.py:697-707`) calls `CreateNamedPipe` with
  `PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED` (plus `FILE_FLAG_FIRST_PIPE_INSTANCE` for the
  first instance), `PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT`,
  `PIPE_UNLIMITED_INSTANCES`, 8192-byte buffers (`BUFSIZE`, `mpc.py:42`) and a **NULL
  security descriptor** (Windows' default permissions). No `PIPE_REJECT_REMOTE_CLIENTS`.
- **Client open.** `PipeClient` (`mpc.py:738-763`) calls `WaitNamedPipe`, then `CreateFile`
  with `GENERIC_READ | GENERIC_WRITE` and only `FILE_FLAG_OVERLAPPED` (no
  `SECURITY_SQOS_PRESENT`, so the server may impersonate the client), then switches to
  message read mode.
- **Framing.** On Windows there is **no length prefix**: `PipeConnection._send_bytes`
  (`mpc.py:289-313`) writes the whole buffer as one pipe message, and `_recv_bytes`
  (`mpc.py:315-345`) reads one message (more data on `ERROR_MORE_DATA`). The 4-byte
  `!i` length prefix at `mpc.py:411-421` belongs to the socket `Connection` class, which
  these links do not use. So a Rust peer would have to use message-mode pipes and one
  `WriteFile` per message to be compatible. (RP-DEPS row 64 calls this "framing"; it is
  pipe message boundaries.)
- **Writes are unbounded.** `_send_bytes` waits `INFINITE` (`mpc.py:298-299`). A peer that
  stops reading while an answer larger than the pipe buffer is in flight holds the
  writing thread for good. Neither link bounds this today (see section 2.4).

### 1.3 The key handshake (both links)

The key is 32 random bytes (`control_api.py:572`, `device_disable.py:555`). The handshake
is `deliver_challenge` then `answer_challenge` on the listener (`mpc.py:498-500`) and the
reverse on the client (`mpc.py:542-543`), so it runs both ways: six pipe messages.

| # | Direction | Bytes |
|---|---|---|
| 1 | listener to client | `#CHALLENGE#` + `{sha256}` + 40 random bytes (`mpc.py:769-771, 959-964`) |
| 2 | client to listener | `{sha256}` + HMAC-SHA256(key, `{sha256}` + the 40 bytes), 32 bytes (`mpc.py:901-926`); the listener reads at most 256 bytes (`mpc.py:965`) |
| 3 | listener to client | `#WELCOME#` or `#FAILURE#` (`mpc.py:772-773, 966-972`) |
| 4-6 | client to listener, then back | the same three messages with the roles swapped (`mpc.py:975-990`) |

The digest is compared with `hmac.compare_digest` (`mpc.py:950`). A legacy HMAC-MD5 path
exists for 16- and 20-byte messages (`mpc.py:866-872, 884-889`).

Per link:

- **Control API.** The listener is opened **without** an authkey (`control_api.py:464`) so
  `accept()` returns at once; `_handshake` (`control_api.py:512-524`) then runs the same
  `deliver_challenge` + `answer_challenge` on the connection's own thread, with each read
  bounded by `HANDSHAKE_S = 5.0` s through `_Bounded` (`control_api.py:496-509, 65`). The
  client runs `Client(address, family="AF_PIPE", authkey=key)` on a helper thread joined
  with the connect timeout, default 5 s (`gremlin_ctl/client.py:145-160, 260`), because the
  library's handshake has no time limit. A wrong key surfaces as `AuthenticationError`
  and becomes "The endpoint file is out of date" (`client.py:165-170`).
- **Device Helper.** The listener is opened **with** the authkey
  (`device_disable.py:352`), so the handshake runs inside `accept()` with no time limit;
  the accept runs on its own thread and the program stops waiting after
  `CONNECT_TIMEOUT_S = 60` s (`device_disable.py:46, 569, 582-592`). `close()` wakes a
  waiting `accept()` by connecting without a key (`device_disable.py:367-383`). The helper
  connects with `Client(address, family="AF_PIPE", authkey=authkey)`
  (`gremlin_device_helper.py:264-268`), which also has no time limit.

### 1.4 Key and address hand-over

- **Control API.** `endpoint.json` in `%USERPROFILE%\Gremlin Platforms\api\`
  (`control_api.py:527-533`), written atomically with `{"address", "key" (hex),
  "version": 1, "pid"}` (`control_api.py:536-555`). Address `\\.\pipe\gremlin-platforms-api-`
  + 32 hex characters (`control_api.py:51, 571`). The client reads it
  (`client.py:111-122`), refuses a file whose `pid` is dead (`client.py:269-271`) and a
  file `version` other than 1 (`client.py:272-274`).
- **Device Helper.** The key's raw 32 bytes go to a key file made fresh
  (`device_disable.py:1096-1106`; `<data folder>\screen saver mode\helper.key`, page 12
  section 3 table) and the pipe name, journal path, key path and parent process id go on
  the helper's command line (`device_disable.py:280-290`), launched with
  `ShellExecuteExW` "runas" (`device_disable.py:310-335`). The helper reads the key file
  and deletes it (`gremlin_device_helper.py:118-130`). Address
  `\\.\pipe\gremlin-device-helper-` + 32 hex characters (`device_helper_protocol.py:19`,
  `device_disable.py:553-554`).

### 1.5 Message shapes

- **Control API** (UTF-8 JSON, one call at a time per connection):
  request `{"call": name, "args": {...}}` (`client.py:196`); answer `{"ok": true,
  "result": ...}` or `{"ok": false, "error": text, "code": code}` (`control_api.py:398,
  406-422`). A request over `MAX_REQUEST_BYTES = 1 MiB` gets a `too_large` answer
  (`control_api.py:64, 408-409, 425-427`); `recv_bytes()` is called without `maxlength`
  for that reason (`control_api.py:618-620`). The version call `hello` answers
  `{"version": 1, "program_version": ...}` (`control_api.py:823-826`); the client sends
  it right after connecting and closes on a mismatch (`client.py:280-293`).
  Other limits: idle connection dropped after `IDLE_S = 120` s, at most
  `MAX_CONNECTIONS = 4`, poll every 0.5 s (`control_api.py:66-68, 594-600, 612-617`);
  call limits 10 s / 30 s (`control_api.py:69-70`); client gives up after 40 s
  (`client.py:34`).
- **Device Helper** (pickle via `Connection.send`/`recv`, `mpc.py:207-211, 251-256`):
  request `{"op": "ping"|"disable"|"enable"|"quit", "ids": [str, ...]}`
  (`device_helper_protocol.py:28, 56-60`); answer `{"ok": bool, "results": {id: "done" |
  "refused: <why>" | "error: <text>"}}`, plus `"error": "bad request"` or
  `"unknown operation"` when the request is malformed (`gremlin_device_helper.py:203-231`).
  So pickle carries **only dicts, lists and strings** (and a bool); nothing needs pickle.
  The program sends with `conn.send` and waits `conn.poll(timeout)` before `recv`
  (`device_disable.py:663-668`): ping 10 s, per device 30 s plus 10 s slack
  (`device_disable.py:47-50`). "quit" is sent without waiting for its answer
  (`device_disable.py:648-653`). The helper polls every 1 s and checks the parent process
  between polls (`gremlin_device_helper.py:46, 243-251`).
- **Why pickle matters.** The helper runs with administrator rights and unpickles what
  arrives on the pipe (`gremlin_device_helper.py:249`). Anyone who can pass the key check
  can make an administrator process run code of their choosing. The key file and the key
  check stand in the way today; removing pickle removes the risk itself.

## 2. Proposed framing, handshake, security and limits

One small protocol, called "gremlin-pipe 1" below, used by both links. Both ends are
written once per language: a Python module (section 6) and a Rust module (stage E).

### 2.1 Framing

**Choice 1. Framing.**

- a) **(recommended)** A byte-mode pipe (`PIPE_TYPE_BYTE | PIPE_READMODE_BYTE`); every
  frame is a 4-byte unsigned length, big-endian, then that many bytes of UTF-8 JSON (one
  JSON object per frame). It does not depend on pipe message boundaries, so the same code
  could later run over a socket in tests, and Rust's and Python's readers are a dozen lines
  each.
- b) Message-mode pipe, one JSON object per pipe message, no length prefix (today's
  framing). Simpler on paper, but every reader must handle `ERROR_MORE_DATA` and partial
  messages, and the size check happens only after the message has been read.
- c) Newline-delimited JSON. Simple to read by hand, but a reader can't refuse an
  oversized message before reading it, and binary-safe embedding needs care.

### 2.2 Handshake

**Choice 2. Key check.**

- a) **(recommended)** Mutual HMAC-SHA256 (Hash-based Message Authentication Code with
  SHA-256) challenge-response in three JSON frames, over the same 32-byte key as today:
  1. Server to client: `{"proto": "gremlin-pipe", "v": 1, "link": "control" | "helper",
     "nonce": <32 random bytes, hex>}`.
  2. Client to server: `{"v": 1, "nonce": <32 random bytes, hex>, "mac": hex(HMAC-SHA256(key,
     "gremlin-pipe 1 client|" + link + "|" + server_nonce + "|" + client_nonce))}`.
  3. Server to client: `{"ok": true, "mac": hex(HMAC-SHA256(key, "gremlin-pipe 1 server|" +
     link + "|" + server_nonce + "|" + client_nonce))}`, or `{"ok": false, "code":
     "auth_failed" | "version_mismatch", "error": text, "v": 1}` and the server closes.
  The client checks the server's MAC before sending anything else. Both sides compare
  with a constant-time compare. The "client"/"server" labels stop one side's answer
  being replayed as the other's, and the `link` name stops a control-API answer being
  used on the helper pipe. Handshake frames are limited to 1 KiB.
- b) Keep Python's exact six-message `#CHALLENGE#` exchange (section 1.3) and reimplement
  it in Rust. No change for Python peers, but it ties the wire to a Python library detail
  (including the MD5 fallback) and needs message-mode pipes.
- c) No key; rely on the pipe's permissions alone (section 2.3). Fewer moving parts, but
  any program running as the user could drive the program, which the spec's S1 and S12
  rule out today.

### 2.3 Named-pipe security

**Choice 3. Pipe permissions and checks.**

- a) **(recommended)** For both links:
  - The server creates the pipe with an explicit security descriptor, built from SDDL
    (Security Descriptor Definition Language) with
    `ConvertStringSecurityDescriptorToSecurityDescriptorW`: control API
    `D:P(A;;GA;;;<current user SID>)` (the current user only; SID is the Security
    Identifier); helper pipe `D:P(A;;GA;;;<current user SID>)(A;;GA;;;BA)` (the user and
    elevated administrators, because with "over the shoulder" elevation a standard user's
    helper runs as a different, administrator account; unverified on this PC).
  - Flags: `FILE_FLAG_FIRST_PIPE_INSTANCE` (no other program can take the name),
    `PIPE_REJECT_REMOTE_CLIENTS` (local PC only), `FILE_FLAG_OVERLAPPED` (every wait
    bounded).
  - The client opens with `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION`, so the server
    can't act with the client's rights. This matters most for the elevated helper.
  - Process checks: the gremlin-ctl client compares `GetNamedPipeServerProcessId` with
    `endpoint.json`'s `pid`; the helper compares it with its `--parent` id; the program
    compares `GetNamedPipeClientProcessId` with the id of the helper it launched
    (`GetProcessId` on the `ShellExecuteExW` process handle). A mismatch closes the pipe
    before the handshake. These checks sit beside the key, not instead of it.
  - `endpoint.json` and `helper.key` get an explicit current-user-only access list when
    written (the `0o600` mode at `control_api.py:552` and `device_disable.py:1104` has no
    effect on Windows; page 13 S12 says so).
  This closes CTL-PIPE-HARDENING (page 13 section 10).
- b) As a), without the process-id checks. Less code; the key and the access list still
  guard the pipe.
- c) Keep Windows' default permissions and today's flags (the CTL-PIPE-HARDENING limits
  stay recorded, not fixed).

### 2.4 Limits and timeouts (every wait bounded)

**Choice 4. Limits.**

- a) **(recommended)** One table, the same numbers in Python and Rust:

  | Limit | Value | Today |
  |---|---|---|
  | Handshake: each read | 5 s | control API 5 s (`control_api.py:65`); helper none inside `accept` |
  | Handshake frame | 1 KiB | 256 bytes per message (`mpc.py:965, 979, 988`) |
  | Frame header to frame end | 5 s once the length has arrived | none |
  | Every write | 5 s, then the connection is dropped | `INFINITE` (`mpc.py:298-299`) |
  | Control request | 1 MiB; a larger one is read and discarded up to the hard cap, answered `too_large`, and the connection stays open (keeps S9) | 1 MiB, answered (`control_api.py:408`) |
  | Any frame (hard cap) | 16 MiB; over it the reader answers `too_large` where it can and closes | none |
  | Control idle / connections / call | 120 s / 4 / 10-30 s, client 40 s | unchanged (`control_api.py:66-70`, `client.py:34`) |
  | Client connect | 5 s including the handshake | 5 s (`client.py:260`) |
  | Helper connect / ping / per device | 60 s / 10 s / 30 s + 10 s slack | unchanged (`device_disable.py:46-50`) |
  | Accept wake-up | the accept waits on its connect event and a stop event together; no self-connect | self-connect (`control_api.py:479-493`, `device_disable.py:367-383`) |

- b) As a), but without the write limit (writes stay as today). Less code, but a client
  that stops reading can hold a server thread.

## 3. What replaces pickle on the helper link

**Choice 5. Helper messages.**

- a) **(recommended)** The same shapes as today, as JSON frames, defined once in
  `gremlin/device_helper_protocol.py` (and its Rust twin):
  - request `{"op": "ping" | "disable" | "enable" | "quit", "ids": ["HID\\...", ...]}`;
  - answer `{"ok": true | false, "results": {"<id>": "done" | "refused: <why>" |
    "error: <text>"}}`, with `"error": "bad request" | "unknown operation"` when the
    request is malformed;
  - "quit" gets an answer, as `serve` already sends one (`gremlin_device_helper.py:255-261`);
    the program may still not wait for it.
  A frame that is not a JSON object becomes today's "bad request" answer
  (`gremlin_device_helper.py:205-207, 252-255`). The id checks in `check_request` and
  `valid_device_id` (`device_helper_protocol.py:35-103`) are unchanged.
- b) As a), and also move the answer's per-id text into fields (`{"id": {"result":
  "refused", "why": "..."}}`). Cleaner for Rust, but changes `handle()` and every test that
  reads the strings; no behaviour gain.

## 4. Versioning, and how mismatched peers fail

Two versions exist today, both 1: the `version` in `endpoint.json`
(`control_api.py:543`, checked at `client.py:272-274`) and the `hello` call's `version`
(`control_api.py:826`, checked at `client.py:289-292`). They are the same constant
(`PROTOCOL_VERSION`, `control_api.py:50`, `client.py:27`).

**Choice 6. Versions.**

- a) **(recommended)** Two separate numbers with separate jobs:
  - the **wire version** `v` in the handshake (section 2.2), 1 for gremlin-pipe 1, for
    framing and handshake;
  - the **control API version** in `hello` and `endpoint.json`, raised from 1 to **2**
    with this change, for the calls.
  How peers fail:
  - an old `gremlin-ctl.exe` (multiprocessing client) reads `endpoint.json`, sees version 2
    and stops with its own clear "Gremlin-Platforms speaks control protocol 2; this
    client speaks 1" (`client.py:272-274, 297-302`, exit 3), before it touches the pipe;
  - a new client and an old program: `endpoint.json` says 1, the new client gives the same
    clear text the other way round;
  - a new client and a new program with different wire versions: the server answers
    frame 3 with `"code": "version_mismatch"` and its `v`; the client reports it as a
    version mismatch (exit 3);
  - the helper always ships with the program, so a mismatch there means a broken install:
    the helper logs "pipe protocol N expected, got M" to `device_helper.log` and exits 3,
    and the program shows its existing "The helper did not connect" text
    (`device_disable.py:596`).
- b) Keep one number for both (raise it to 2). One number fewer, but a future wire change
  would force a call-API bump and the other way round.
- c) Keep version 1 everywhere (the program is unreleased, so there are no old peers).
  Simplest, but a stale `gremlin-ctl.exe` on this PC would fail with a confusing pipe
  error instead of the clear version text.
- d) (compatibility alternative, offered only because the rules ask; not recommended for
  an unreleased program) The Python program listens with both protocols for one release.

## 5. Migration order and spec changes

### 5.1 Can Python switch first?

Yes. Nothing in the new protocol needs Rust. Recommended order (each step one batch):

**Choice 7. Order.**

- a) **(recommended)**
  1. Spec changes approved (section 5.2).
  2. New Python module with framing, handshake, pipe creation and open (ctypes only) and
     its own tests, including a byte-level golden test of the handshake (fixed key and
     nonces, expected MACs) that the Rust module must later pass too.
  3. Control API switched: `gremlin/control_api.py` server, `gremlin_ctl/client.py`;
     the MCP server needs no change (it only calls `connect()`); the control API tests and
     `gremlin_ctl` tests move to the new module.
  4. Device Helper switched: `gremlin/device_disable.py`, `gremlin_device_helper.py`,
     `gremlin/device_helper_protocol.py`; pickle is gone; the SSM (Screen Saver Mode)
     helper tests move.
  5. Build, silent install and a live test (the user's "build, install, test before CI"
     rule), including the User Account Control prompt for the helper.
  6. Stage E: the Rust module, held to the same golden test; the Python `gremlin-ctl` and
     the behaviour suite then drive the Rust program unchanged.
  Steps 3 and 4 touch different files and could run as two agents once step 2 is done.
- b) Switch the helper first. The helper is the higher risk (pickle into an administrator
  process), but it needs the build-install-live test with User Account Control every
  time, so it is slower to iterate on.
- c) Leave Python on `multiprocessing.connection` and write the new protocol only in Rust.
  Then the Python tools can't talk to the Rust program until the end, and the behaviour
  suite can't run against both (study stage J).

### 5.2 Spec statements that change (need the user's approval)

Page 13 (control API):

- **S1** today: "a private Windows named pipe with a secret key (the same method as the
  device helper)". Proposed: "a private Windows named pipe, open to the current user only,
  with a secret key checked both ways (the gremlin-pipe protocol, shared with the device
  helper)". The "(2) The client library ... the only code that knows the protocol" part
  changes to "the only code that knows the calls; the pipe protocol itself lives in one
  shared module" (see choice 8 for where).
- **S9** today: "A JSON request {"call", "args"} and answer ... An API version the clients
  check (`hello`, version 1)." Proposed: add "Each message is one frame: a 4-byte length
  and UTF-8 JSON." and change "version 1" to "version 2". The `too_large` rule stays.
- **S12** today: "Protection: the pipe is made with Python's `multiprocessing.connection`
  (first-instance flag ...; the key checked both ways by HMAC; JSON messages, never
  pickle). Known limits, recorded not fixed (CTL-PIPE-HARDENING): ..." Proposed:
  "Protection: the pipe uses the gremlin-pipe protocol (claude/plans/rust-port-pipe-protocol.md):
  first-instance flag; refuses clients from other PCs; open to the current user only; the
  key checked both ways by HMAC-SHA256 in the opening handshake; the client opens it
  without letting the program act with its rights and checks that the pipe belongs to the
  process `endpoint.json` names; JSON messages only. `endpoint.json` is written readable by
  the current user only. Every read and write on the pipe has a time limit." The
  "Known limits" sentence goes, and CTL-PIPE-HARDENING closes (with choice 3 a).
- Section 2 (files) and 4/5 (entry points, talks to) entries for `control_api.py` and
  `gremlin_ctl/client.py` change with the code (the lead updates the map in the batch).
- If choice 8 a is taken: the page-13 section 2 note "`gremlin_ctl/client.py` ... pure
  Python, no Qt, no `gremlin` imports" becomes "no `gremlin` imports except the pipe
  module".

Page 12 (Screen Saver Mode, the Device Helper):

- **S25** today: "It takes requests only from Gremlin, over a private channel only the
  same Windows user can open". Proposed: "It takes requests only from Gremlin, over a
  private pipe that only the same Windows user (and, for an over-the-shoulder
  elevation, the administrator account that approved it) can open, with a secret key
  checked both ways and JSON messages only (the gremlin-pipe protocol); each side checks
  that the other end is the process it expects." The rest of S25 is unchanged.
- Section 3 table row "The helper's connection and key (S25, batch 5)" and section 5 row
  "The helper, Gremlin Device Helper.exe" (which names `multiprocessing.connection`, family
  "AF_PIPE") change to the new protocol; section 2's `gremlin_device_helper.py` entry
  gains "JSON frames, no pickle".

**Choice 8. Where the shared Python module lives.**

- a) **(recommended)** `gremlin/pipe_wire.py`, importing nothing from the rest of the
  program, exactly like `gremlin/device_helper_protocol.py` today (the helper "imports from
  the program only gremlin.device_helper_protocol", `gremlin_device_helper.py:25`). The
  helper and `gremlin_ctl` import only this module; `joystick_gremlin.spec` lists it as a
  hidden import (as it does `gremlin.device_helper_protocol`, `joystick_gremlin.spec:291`).
  Needs the page-13 wording change above.
- b) `gremlin_ctl/wire.py`, imported by the program and the helper. Keeps `gremlin_ctl`
  free of `gremlin` imports, but makes the program and the administrator helper depend on
  the command-line package.
- c) Two copies (one in `gremlin_ctl`, one in `gremlin`), kept equal by a guard test. No
  cross-package import, but two copies to keep in step.

## 6. Implementation libraries

**Choice 9. Rust side.**

- a) **(recommended)** The `windows` crate (features `Win32_System_Pipes`,
  `Win32_Storage_FileSystem`, `Win32_System_IO`, `Win32_System_Threading`,
  `Win32_Security`, `Win32_Security_Authorization`, `Win32_Foundation`) with overlapped I/O
  on the program's own threads, which fits the thread rules (bounded waits, a stop for
  every thread); `hmac` and `sha2` (RustCrypto) for HMAC-SHA256 with `verify_slice` for
  the constant-time compare; `serde` and `serde_json` for messages; `getrandom` for keys
  and nonces; `hex`. The `windows` crate is already on the study's list (RP-WINAPI.md
  line 95).
- b) `tokio::net::windows::named_pipe` (from memory: `ServerOptions` has
  `first_pipe_instance`, `reject_remote_clients` and a raw security-attributes create;
  `ClientOptions` has `security_qos_flags`; to be checked at stage E). Less hand-written
  I/O, but brings an async runtime into a program that has none planned.
- c) The `interprocess` crate. Portable, but hides the Windows flags this proposal relies
  on (unverified which it exposes).

**Choice 10. Python side.**

- a) **(recommended)** Standard library only, no new dependency: `ctypes` calls to
  kernel32 and advapi32 (`CreateNamedPipeW`, `ConnectNamedPipe`, `CreateFileW`,
  `ReadFile`/`WriteFile` overlapped, `WaitForMultipleObjects`, `CancelIoEx`,
  `GetNamedPipeServerProcessId`/`GetNamedPipeClientProcessId`,
  `ConvertStringSecurityDescriptorToSecurityDescriptorW`), plus `hmac`, `hashlib`,
  `secrets`, `struct` and `json`. The program already uses `ctypes` for Windows calls
  (`client.py:129-142`, `device_disable.py:293-335`).
- b) The private `_winapi` module that `multiprocessing` uses. Less code, but it is not a
  public interface, has no `GetNamedPipeServerProcessId` on this PC (checked: `hasattr`
  is False), and whether its `CreateNamedPipe` takes a security descriptor was not
  verified.
- c) `pywin32`. Complete, but a new dependency in the installer and in `gremlin-ctl.exe`.

## 7. Summary of recommendations

1 a length-prefixed JSON frames; 2 a mutual HMAC-SHA256 handshake in three frames;
3 a current-user access list, remote clients refused, identification-only clients,
process-id checks, files locked to the user; 4 a every read and write bounded; 5 a the
helper's messages as JSON with today's shapes; 6 a wire version 1 and control API version
2; 7 a Python switches first, control API then helper, Rust later against the same golden
test; 8 a `gremlin/pipe_wire.py`; 9 a `windows` + `hmac`/`sha2` + `serde_json`;
10 a `ctypes` with no new Python dependency.

Effort: no timing data yet for a pipe-protocol rewrite; rough guess 1-2 sessions for
steps 2-4 of choice 7 a, plus the build, install and live test.
