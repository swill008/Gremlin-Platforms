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
| Hand-over to the input thread, median | 0.15-0.18 ms (real sticks, trace.log) | 0.03 ms (injected inputs) |
| Input to finished output, median / p99 / max | 3.58 / 4.65 / 8.11 ms (93 events, real vJoy) | 0.05 / 0.10 / 0.22 ms (400 events, fake vJoy) |

- The user's program: 262 MB private working set (Task Manager), 499 MB private bytes, 63.5 s of processor time in 86 minutes.
- Windows, first open / again (ms): Options 160/14, Device Library 188/30, Device Mapping Editor 350/75, Search 124/10, Health 26/3.
- Memory over the 40 rounds: 159, 166, 170, 170, 172 MB; it levels off.
- Idle: 0.3 % of one core.
- Source: about 377,000 lines of Rust program files (tests inside them included), 135,000 in test files, 8,300 C++, 71,000 QML.

**Limits.** The log times are whole seconds, and the Python log starts after Python itself has loaded, so its real start was longer.
The input figures are not like for like: the Rust run used fake vJoy, so the real driver's time is missing. A fair figure needs the
Timing trace on during a Run with a real stick (`gremlin-ctl trace on timing`, then `tools/latency_report.py`).
