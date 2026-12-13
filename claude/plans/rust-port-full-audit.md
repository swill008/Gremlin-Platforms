# Full window and behaviour audit (saved, not scheduled)

Status: STARTED 2026-12-13 08:48 (user: "do the behaviour audit and code audit on the python program vs the rust program as we discussed before"). Wave 1: code audit A/B/C (claude/audits/2026-12-13-code-audit-{A,B,C}.md) + window audit; wave 2: behaviour walk per page; soak asked first (needs the user test program closed). Earlier: saved for later 2026-12-13. Soak (step 3) DROPPED from this audit: user 2026-12-13 "we will skip the soak testing. I will do that myself."

## Why

The user's early look found nine issues in a few hours that the tests did not: the red debug frame, the live device state (row fill and slider), six start-up steps, three QML types (Device Mapping Editor), the editor's side panels (drawn ajar), OSC input not received, and a freeze (lock order, real mode only). Causes (claude/audits/2026-12-13-early-look-findings.md):
1. Wiring gaps, not logic gaps: during the port the windows ran in the hybrid, where Python's glue (gremlin/ui/rust_install.py) connected each Rust part to its window. Unit tests and goldens prove each part's logic; nothing proved the pure-Rust program connects them. The coverage map checked that an owner exists, not that something calls it (WIRE-AUDIT was the first "is it called" check).
2. The behaviour suite (188 tests, parity corpus clean) tests input -> output through the control API, not windows, panels or lists.
3. Real mode (drivers, hooks, timers) is never tested; tests refuse real ports. The freeze needed real mode + Screen Saver Mode + tracing.
4. QML problems are silent: a missing type or a NaN width logs at most a qt.log line no test reads.

## Method (recommended)

1. **Window audit, made a permanent test.** Open every window and dialog off-screen in the Rust program (test mode, temp user folder). Fail on any qt.log warning or QML error, unknown type, NaN or zero size of a declared visible part, or a panel the QML marks open drawn closed. Compare each window's visible items with what its QML declares. One agent per window group; then a guard test that runs in every batch build.
2. **Behaviour walk.** Every spec page's section 8 statements as a checklist (claude/program-map/01-14). For each: exercise it in the Rust program through the control API in test mode, read the result (state, window read, logs, outputs), and compare with Python's behaviour (frozen reference copy / goldens / the statement). One agent per spec page in parallel; findings become fixes with tests.
3. **Real-mode soak.** 10 minutes in normal mode (real drivers, hooks, test profile, temp user folder) with tracing, Screen Saver Mode and the trace watch on, input sent through the control API; fail on not-responding (watchdog), a blocked thread or a growing memory use. Dump with symbols on any freeze.
4. Fixes from all three in batches; the window audit and the soak become permanent (batch build / pre-release).

## Effort

No timing data for audits this size; rough guess 1.5-3 hours with agents in parallel, plus fixes. Options also offered: window audit only (rough guess 30-60 min), or continue finding-by-finding (current choice).
