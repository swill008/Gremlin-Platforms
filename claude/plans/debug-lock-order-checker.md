# Debug lock-order checker (documented, not scheduled)

Status: user 2026-12-13: "no we can document the approach, but I rather not for now." Not built; revisit only if the user asks. Source: the guard recommendation in claude/audits/2026-12-13-lock-callout-audit.md.

## Why

Two freezes on 2026-12-13 were lock-order bugs (claude/audits/2026-12-13-hang-0733.md): Screen Saver Mode's tick held its lock while the trace called its snapshot provider, which locked it again on the same thread. They were found only from a memory dump. A checked lock would have failed a test with a backtrace instead.

## Approach

1. `core::sync::lock` (test and debug builds only; release uses plain `std::sync::Mutex` with no cost): each lock is created with a name; each thread keeps a stack of the names it holds.
2. On lock: panic if the thread already holds this lock (same-thread re-lock: today's freeze); record the pair (held -> wanted) in a process-wide order graph and panic if it closes a cycle with orders seen before (lock-order inversion between threads).
3. Switch the program's ~1,000 raw `.lock()` calls to the checked lock (mostly mechanical; one agent per crate in parallel).
4. A guard test (source scan) fails on a new raw `Mutex::lock` outside `core::sync`.

## What is in place instead

- `test/unit/test_lock_callouts.py` (LOCK-GUARD): a textual scan that fails when a held lock's scope calls out (trace, notice sends, waits, hooks), with `// LOCK-OK: <reason>` for reviewed exceptions.
- clippy `significant_drop_in_scrutinee` and `significant_drop_tightening` (workspace lints).
- Regression tests for each fixed path (SSM-DEADLOCK, HANG-FIX, LOCK-FIX).

## Effort if taken up

No timing data; rough guess 1-2 hours with agents in parallel (mechanical switch per crate, plus the checker and its guard).
