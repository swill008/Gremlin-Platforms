# INV-PIPE: why the control pipe "stopped answering" in the tray (2026-12-22, 19:02 to 19:17)

Asked by the lead after the user said "look into it" (CHECK-SEGMENT-HEAP.md, section 3,
"Side finding"). In the long memory runs (M-SEG's 4 processor copies and CHECK-SEG's long
pair, both the default and the segment-heap variant) a call made 3.5-4 minutes into the tray
timed out at the client's 40 s, `system.log` had no API line after the last earlier call,
`program.exit` did not end the copy, the process still used 0.5-0.6 % of a core, and its
thread count fell from 20-21 to 15-16. No program code was changed and nothing was committed.

## 1. Answer in short

- **It reproduces, but it has nothing to do with the tray.** A control-pipe connection that
  makes no call for 120 s is ended by the program (the idle limit), but the program keeps the
  pipe handle open, so the client is not told. The client's next request is written into a pipe
  that nobody reads any more, and the client waits its full 40 s and reports "The program
  stopped answering". The program itself, its other connections and any new connection keep
  working normally.
- **The memory runs hit it** because their tool (`tools/memory_parts.py` `Run`) keeps one
  connection for the whole run and made no call for 150-210 s while it waited in the tray.
- **The thread drop is normal:** one of the lost threads is that connection's thread (it ends
  at the 120 s idle limit, as designed), and the rest are idle pool threads (Windows' thread
  pool, Qt's pooled threads, COM) that end by themselves. None of the program's own
  long-lived threads ended.
- **`program.exit` "not ending the copy"** was the tool sending it on the connection the client
  had already dropped after the timeout. It never reached the program. Sent on a new
  connection, `program.exit` ended all three of my copies at once.

## 2. Method

- **Program:** dev 2.0.7 in `E:\RustBuild\act-stage2-deploy\app` (not changed). The copies were
  started only through `tools/memory_parts.py` `Run` (that is, `tools/test_copy.py --test-home`
  with `--test-screen`). Each had its own marked test home under
  `E:\RustBuild\mem\answers\INV-PIPE\runs\<tag>\home`, with data copied from
  `E:\RustBuild\backup-2026-12-22-devinstall`. `Run.start` checked `program.paths` before any
  step, and no path is under `C:\Users\Stacie\Gremlin Platforms`. `test_copy.RealDataGuard`
  fingerprinted the real data folder before and after each copy, and it raised nothing.
- **Screens:** `tray-1` on DISPLAY5, and `shown-1` and `purge-1` on DISPLAY6. At most 2 of my
  copies ran at once. Free RAM was 36.1-36.8 GB at each start.
- **Driver:** `E:\RustBuild\mem\answers\INV-PIPE\inv.py` (raw results in `runs\<tag>\inv.json`,
  `rows.jsonl` and `logs\`, plus `tray-1.out`, `shown-1.out` and `purge-1.out`). The thread
  lists are the operating system's: each thread's id, its description (the thread name that
  Rust and Qt set) and the module its start address lies in. They were read with Toolhelp,
  `GetThreadDescription` and `NtQueryInformationThread`, without attaching a debugger.
  `threads.list` was read over a new connection. A debugger was not needed, because the API
  still answered on a new connection.
- **Three copies:**

| Copy | Window | What it did (T0 = tray-in, or the start of the wait for `shown-1`/`purge-1`) |
|---|---|---|
| `tray-1` | in the tray (minimized the way M-SEG and CHECK-SEG did: `ShowWindow` minimize, the program hides it) | The asked check: connection `main` called `state` every 20 s for 300 s. Two more connections called `state` at T0, then again after 100 s idle (`c100`) and after 135 s idle (`c135`) |
| `shown-1` | shown, not in the tray | One connection, the long runs' pattern: a call at T0, the next at T0+150 s. Thread lists at T110, T115 and T125 |
| `purge-1` | shown | One connection idle for 126 s, then a **second** connection is made, then the first one calls (the mechanism proof, section 4) |

## 3. Results

| Copy | Connection | Idle before the call | Answer | Time taken |
|---|---|---|---|---|
| `tray-1` | `main` (every 20 s, 15 calls up to 300 s in the tray) | 20 s | all ok | 0.0 s each |
| `tray-1` | `c100` | 100 s | ok | 0.0 s |
| `tray-1` | `c135` | 135 s | **StoppedAnswering** | **40.01 s** (19:08:52 to 19:09:32), while `main` on the same program answered at 19:08:57, 19:09:17 and 19:09:37 |
| `shown-1` | `main` | 150 s (window shown, never in the tray) | **StoppedAnswering** | **40.0 s** (19:09:10 to 19:09:50) |
| `shown-1` | new connection right after | none | ok (`state`, `threads.list`, later `program.exit`) | 0.0 s |
| `purge-1` | `main`, after a second connection was accepted | 128 s | StoppedAnswering | **0.0 s** (fails at once instead of after 40 s) |

- **`system.log` shows the hung requests were never read.** In `tray-1` there is no API line at
  19:08:52 (only `main`'s calls at 19:08:37 and 19:08:57). In `shown-1` there is no line between
  19:06:40 and 19:09:50, although the request was written at 19:09:10. That matches the long
  runs, where the request at 210 s never appeared.
- **Thread lists (shown-1):** the thread `Gremlin-Platforms: Control API connection` (tid 33024)
  was alive at T115 and gone at T125: it ended at the 120 s idle limit. In `tray-1`, `c135`'s
  connection thread was gone by T130 (idle since T0, so it ended at T120). `c100`'s thread was
  gone by T230 (idle since T100, so it ended at T220). `main`'s thread stayed alive the whole
  300 s.
- **The other threads that ended were idle pool threads.** The rest of the drop is threads
  starting in `ntdll.dll+0x24990` (by start address most likely Windows thread-pool workers;
  not symbol-checked), 8 `Thread (pooled)` (Qt's thread pool, `Qt6Core.dll`), 2 in
  `combase.dll` (COM), 1 in `crypt32.dll`, and the short-lived `Profile recovery copy` thread,
  which ends and starts again. Most of them were gone within the first 110 s in both the
  tray and the shown copy.
- **All 11 named program threads were alive at the end** of every copy (`threads.list` over a
  new connection): Control API, Home output poll, Profile recovery copy, Qt log, activity-log,
  control API window events, input thread, not-responding beat, not-responding watchdog, test
  driver pump, plus one `Control API connection` per open connection.
- **The tray counts match the long runs.** `tray-1`: 20 threads at T110 (with 2 extra
  connection threads) and 16 at T230 (1 connection thread). With one idle connection, as in the
  long runs, that is the 20 to 15 they saw.
- **The same pattern explains the earlier runs.** M-SEG `cpu-def-1`'s last API line is the tray
  check at 14:57:29, followed by 210 s with no call. CHECK-SEG `nom-long-1`'s last API line is
  15:30:37, followed by 150 s with no call. Both are over 120 s.

## 4. The cause, in the code

The program side is `native/crates/app/src/server.rs` and `native/crates/os_win/src/pipe.rs`
in the act-stage2 tree.

1. **The idle limit.** `serve` waits for each request with `conn.recv(Some(IDLE), ...)`
   (`server.rs:402`), where `IDLE` is `Duration::from_secs(120)` (`core/src/control.rs:28`). A
   connection that sends nothing for 120 s gets a `Timeout` error, `serve` returns at
   `Err(_) => return` (`server.rs:412`), and the thread calls `served.close()` (`server.rs:388`)
   and ends. The idle limit itself is intended: it frees the thread of an abandoned connection
   (`MAX_CONNECTIONS` is 4).
2. **`Connection::close()` does not close the handle** (`pipe.rs:520-526`). It only sets the
   `closed` flag, sets the close event and calls `CancelIoEx` on its own I/O. The kernel handle
   is closed only when the `Connection` is dropped (`impl Drop for Handle`, `pipe.rs:78-82`),
   that is, when the last `Arc<Connection>` goes.
3. **The server's connection list keeps that last `Arc`.** `accept_loop` pushes every accepted
   connection into `conns` (`type Conns = Arc<Mutex<Vec<Arc<Connection>>>>`, `server.rs:40`, and
   `list.push(Arc::clone(&conn))` at `server.rs:369`). Closed connections are removed only by
   `list.retain(|c| !c.is_closed())` (`server.rs:366`), which runs only when the **next**
   connection is accepted. When the serving thread ends, its own `Arc` and the thread
   registry's stop hook (`closer`, `server.rs:390`, dropped by `EndGuard` in
   `core/src/threads.rs`) go, but the list's `Arc` stays. So the server end of the pipe stays
   open for as long as no other client connects.
4. **What the client sees** (`tools/gremlin_mcp/mcp_ctl_client.py`, `Client.call`, lines
   209-233). Its `send` succeeds, because the small request fits in the 64 KiB pipe buffer
   (`PIPE_BUFFER`, `pipe.rs:57`) and the other end is still open. Its
   `recv(timeout=self.call_timeout_s)` (line 219) then waits the full 40 s
   (`DEFAULT_CALL_TIMEOUT_S`, line 43), because no thread reads that pipe any more. It then
   drops the connection (line 226) and raises `StoppedAnswering`. Any later call on that
   `Client` raises `StoppedAnswering` at once (`if conn is None`, line 215).
5. **Proof that the list is what keeps the handle open (`purge-1`).** When a second connection
   was accepted after the idle close, its accept ran the `retain`, the last `Arc` went,
   `CloseHandle` ran, and the old connection's call failed **at once (0.0 s)** instead of after
   40 s. In `shown-1`, where no other connection came, the same call waited 40.0 s.
6. **Why `program.exit` did not end the long-run copies.** `tools/memory_parts.py`
   `Run.record` swallows `ctl.ClientError` (line 382), so the 40 s timeout was not logged.
   `Run.stop` then sent `program.exit` (line 456) on the client the timeout had already dropped.
   That raised `StoppedAnswering` at once, `Run.stop` swallowed it as well (line 458), and the
   copy was killed after the 30 s wait (line 468). My copies sent `program.exit` over a new
   connection, and each ended by itself (`program.exit: the program ends now` in all three
   `system.log` files, no kill).

This goes against spec 13 S9: "the program always answers before the client gives up (S28)".
Here the client gives up on a request that the program never reads.

## 5. The user's installed copy (read-only reasoning; not run, not touched)

- **It has the same code.** The installed program is the Rust build
  (`C:\Users\Stacie\AppData\Local\Programs\Gremlin-Platforms\gremlin_platforms.exe`, version
  2.0.7, file dated 2026-12-22 08:03; `tools/package_native.py` renames `gremlin_app.exe` to
  `gremlin_platforms.exe`). The list-and-close pattern dates from the first Rust port commits
  (2026-12-11), and `server.rs` has had no logic change since 2026-12-20 (`50c6e6791`). So the
  installed copy behaves the same way while "Allow control from other programs" is on.
- **The user's own tools are not affected.** The MCP server opens a new connection for every
  call (`tools/gremlin_mcp/server.py` `_connect`, lines 126-131, used at line 146), and
  `gremlin-ctl` makes one connection per command. Only a client that keeps one connection open
  and waits over 2 minutes between calls hits it: the memory tool (`memory_parts.Run`) and the
  long-lived test harnesses (`test/behaviour/harness.py`, `test/parity_ui/harness.py`) if a test
  waits that long.
- **The program itself is not harmed.** Its Run, the tray, its windows and other connections
  are unaffected. The cost is one pipe handle, three event handles and a few KB per
  idle-closed connection, held only until the next connection is accepted. That is bounded,
  not a growing leak.

## 6. Proposed fix (not made; needs the lead's and the user's go)

- **a) (recommended) Let the server's connection list stop owning the connections**
  (`server.rs`, the shared owner).
  - Change `Conns` to `Arc<Mutex<Vec<Weak<Connection>>>>`.
  - In `accept_loop`, prune with `list.retain(|w| w.upgrade().is_some_and(|c| !c.is_closed()))`,
    count only live ones against `MAX_CONNECTIONS`, and push `Arc::downgrade(&conn)`.
  - In `Server::close`, `upgrade()` each entry and close it.
  - The serving thread's `served` and the stop hook's `closer` then hold the last `Arc`s. When
    the thread ends (idle limit, error, or a closed peer), the `Connection` drops on that thread,
    `CloseHandle` runs, and the client's next write fails at once with "the pipe is being
    closed" (`ERROR_NO_DATA`, one of the client's `_CLOSED_ERRORS`). It no longer waits 40 s.
  - Data the program already wrote stays readable after `CloseHandle`. Today's quit already
    relies on this: the `program.exit` answer reaches the client although the process ends
    straight after.
  - Effort: 1-4 min for the code and tests (timings.md: agent fix, "Rust fixes without cargo"),
    plus its share of the next batch build.
  - Upstream comparison: upstream R13 and develop are the Python program, which has no Rust
    gremlin-pipe server. This problem is specific to the Rust port's `server.rs` and was not
    checked with git against upstream.
- **b) Also make long-lived clients recover** (Python tools, not program code). With a) in
  place, `mcp_ctl_client.Client.call` can reconnect once and send again when `send` fails with
  `closed`, because the request never left. `memory_parts.Run.record` should print the error it
  now swallows, and `Run.stop` should reconnect before `program.exit`. On its own (without a)),
  b) cannot detect the dead connection: the send succeeds. It could only reconnect after more
  than about 100 s idle, which is a workaround. Effort: 3-8 min (timings.md: agent fix).
- **Not recommended: `DisconnectNamedPipe` inside `Connection::close()`** (`pipe.rs`). It would
  tell every peer at once, but Windows throws away data the peer has not read yet. That could
  lose a `program.exit` answer or a final error answer. Making it safe needs
  `FlushFileBuffers`, an unbounded wait on a close path, which goes against the program's
  thread rules (bounded waits).
- **Tests that fail on today's code:**
  1. `native/crates/app/src/server/tests.rs` (new; `server.rs` is 428 lines, so the file-size
     rule is fine), a test named
     `a_connection_the_server_ends_is_seen_closed_by_the_client_at_once`. It compiles on
     today's code.
     - Set-up: `Server::start(ControlApi::new(Arc::new(SystemClock), || true, "v"), temp_dir)`,
       read `api/endpoint.json`, and connect with `gremlin_os_win::pipe::connect(name, key,
       "control", ...)`.
     - Action: end the serving thread through a real path that needs no 120 s wait. Write a
       4-byte frame header that claims more than `FRAME_HARD_CAP` with `write_raw`; `recv_inner`
       closes the connection and `serve` returns once its answer cannot be sent.
     - Assert: `client.recv(Some(3 s), ...)` is `PipeErrorCode::Closed` within 2 s.
     - Today it is `Timeout` after 3 s, because the list keeps the handle open, so the test
       fails on today's code.
  2. The idle path itself, `an_idle_connection_is_closed_and_the_client_is_told_at_once`, with
     the idle limit passed into `accept_loop`/`serve`. `Server::start` passes `IDLE`; a
     crate-private `start_with_idle` is used by the test with 300 ms. Wait 600 ms, then the
     client's next `send`/`recv` must be `Closed` at once. This one needs the new parameter, so
     it does not compile on today's code; test 1 is the old-code proof.
  3. Python (for b)): in `test/unit/test_ctl_client.py`, a fake pipe whose `send` raises
     `closed` makes `Client.call` reconnect once and return the answer.
- **Spec and map (change control):**
  - The fix brings the code back in line with S9, so it is a gap to fix. It belongs in
    section 10 of `claude/program-map/13-control-api.md` as a new gap entry, for example
    "CTL-IDLE-HANDLE: a connection the program ends at its 120 s idle limit keeps its pipe
    handle until the next connection is accepted, so the client waits 40 s".
  - The 120 s idle limit itself is not on page 13. Adding a statement ("a connection with no
    request for 2 minutes is closed; the client sees it closed at once") is a spec addition, so
    the user must be asked first.
  - The `os_win` pipe page does not change under a).

## 7. Incidents (mine)

- Three copies, at most two at a time: `tray-1` (pid 31684, DISPLAY5), `shown-1` (pid 13276,
  DISPLAY6) and `purge-1` (pid 25896, DISPLAY6). Each ended by its own `program.exit` sent over
  a new connection (exit code 0). None was killed.
- Each copy had one brief window on DISPLAY1 (`Qt6112QWindowIcon (1500, 360, 3622, 1766)`). The
  screen guard moved it at once, 1 move per copy. This is the same known `--test-home` placement
  bug that CHECK-SEG saw. The main windows were on DISPLAY5 or DISPLAY6 every time.
- Two `gremlin_app.exe` processes that were not mine (pids 30304 and 34328) were running at
  19:06. I did not touch them, and they had ended by themselves by 19:15. The user's
  `gremlin_platforms.exe` (pid 30560) was not touched: I only read its path and file version.
- Nothing was changed in the deploy folder, the registry, GFlags or Image File Execution
  Options. Nothing was downloaded or built (no cargo), and nothing was committed.
