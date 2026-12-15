# Size, memory and speed of the Rust program (2.0.2), 2026-12-15

Measured 04:31-04:37 on the user's PC (Ryzen 7 9800X3D). Two sources: the user's running program (read only), and a copy of the
installed 2.0.2 in test mode, off-screen, with fake devices and its own home folder. Python figures are earlier records, named below.

| What | Python | Rust 2.0.2 |
|---|---|---|
| Setup download | 89.5 MB (1.1.3) | 65.2 MB |
| Program folder | 176 MB (2026-12-11, RP-BUILD.md) | 151 MB, 18.7 MB of it driver installers |
| Start on the user's PC, first log line to control pipe open | 3 s median, 2-10 s, 40 starts | 2 s median, 2-3 s, 10 starts |
| Start off-screen, empty profile | window drawn about 0.9 s (part-A.md of the 2026-12-11 to-do audit) | window answering 0.24 s median of 5; 1.6 s the first time |
| Memory off-screen (private bytes) | 172-206 MB warmed up (memory.md, 2026-11-24) | 88 MB after start, 172 MB after 40 rounds of 3 pages and 7 windows |
| Driver to emit, median / p99 (real sticks) | 0.17 / 0.84 ms (50,377 events) | 0.00 / 0.01 ms (27,929 events) |
| Hand-over to the input thread, median / p99 (real sticks) | 0.18 / 0.64 ms (same events) | 0.03 / 0.12 ms |
| Input to finished output, median / p95 / p99 / max (real sticks, real vJoy) | no fair figure, see below | 0.12 / 0.20 / 0.44 / 7.08 ms (27,929 events) |

- The user's program: 262 MB private working set (Task Manager), 499 MB private bytes, 63.5 s of processor time in 86 minutes.
- Windows, first open / again (ms): Options 160/14, Device Library 188/30, Device Mapping Editor 350/75, Search 124/10, Health 26/3.
- Memory over the 40 rounds: 159, 166, 170, 170, 172 MB; it levels off.
- Idle: 0.3 % of one core.
- Source: about 377,000 lines of Rust program files (tests inside them included), 135,000 in test files, 8,300 C++, 71,000 QML.

## Real sticks, 04:37:16-04:38:06

The user ran their test profile for 51 s with the Timing trace on and moved the EVO R and EVO L (axes 1, 2 and 6, hats, buttons), all
sent to real vJoy: 27,929 events, about 550 a second, up to 740. No stall over 50 ms, no watchdog line, no new ERROR or WARNING. Process
use was 17-29 % in the program's own TIMING line, with the trace writing about 57,000 lines at the same time. The test copy with fake vJoy
(400 presses) gave 0.05 / 0.10 / 0.22 ms median / p99 / max.

## Processor use without the trace, 04:42:48-04:44:03

Tracing off; the process's time read from Windows once a second by an outside script. The user moved both sticks for the whole Run.

| | Mean, % of one core | Highest second | Of the whole PC (16 threads) |
|---|---|---|---|
| Window shown (31 s) | 21.3 | 31.2 | 1.3 |
| Window minimized (36 s) | 19.2 | 35.9 | 1.2 |
| Before the Run, sticks at rest | 0.75 | | 0.05 |

The run with the trace on gave 17-29 % (mean 21.6) in the same unit, so neither the trace nor the visible window is the main cost.
The input thread was 3-5 % in those TIMING lines; the rest is split by thread below.
The number of inputs was not counted in this run.

### By thread, 04:46:33-04:47:14 (40 s, window shown, trace off, 22.5 % of one core)

| Thread | % of one core |
|---|---|
| main (windows and screens) | 8.7 (4.6 of it inside Windows) |
| "test driver pump" (the real driver pump, `app/src/test_mode.rs` `start_pump`; the name is left from the test engine) | 3.8 |
| unnamed, starts in ucrtbase (probably dill's) | 3.0 |
| input thread | 2.7 |
| unnamed, starts in dinput8 (DirectInput) | 2.5 |
| render thread and graphics driver | 1.4 |
| everything else | 0.5 |

Getting an input in and out is about 12 %, the main thread about 9 %. Lead, not proven: the pump hands every input to each follower of the
module feed (`module_listeners`: Home, the live device states, the vJoy Viewer's cards, the Xbox page, Logical Device), and their models
queue it to the main thread. Not measured: the main thread with the window minimized, and each follower's share.

**Limits.** The log times are whole seconds, and the Python log starts after Python itself has loaded, so its real start was longer.
The Python logs hold only 93 events with outputs, about 9 at each Run start, when every axis is sent at once and waits its turn
(3.58 ms median end to end). They are not normal use, so they are not a fair end-to-end comparison. The Python driver and hand-over
figures are from an Xbox controller and other sticks in November, not these two sticks.
