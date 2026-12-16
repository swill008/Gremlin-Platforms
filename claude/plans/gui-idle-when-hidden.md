# Plan: no screen updates while nobody can see them (to-do 199)

Written 2026-12-16 after the user chose it ("4, a,b"). **Approved ("Build both") and built 2026-12-16: 01 S207, D-GG8-SEEN.**

## What happens today

- Moving two sticks costs about 20 % of one processor core, 8.7 % of it on the main thread; minimizing saved about 2 % (measured on 2.0.2, `claude/audits/2026-12-15-rust-size-speed.md`).
- In the tray the pages are already unloaded (01 S87). Every input is still handed to each follower of the module feed (Device Bindings rows, vJoy Viewer, Home, Module Setup, the curve editor; `program_screens.rs`, `modules_feed.rs`, `layout_pages/install.rs`, `editor_worlds/curve_world.rs`), and from there to the main thread, whether its window shows or not.
- Upstream develop c479d342 has nothing like it: its tray code only hides the window.

## Steps

1. Measure in a test copy with fake sticks: the main thread with the window shown, minimized and in the tray, and what each follower costs. This says which followers are worth changing.
2. One owner answers "can this be seen?": the main window is shown and not minimized and the page is the one in view, or the tool window is open and not minimized. Each follower declares which window or page it feeds; a guard test fails for one that doesn't.
3. A follower whose window can't be seen is skipped on the input side, so nothing reaches the main thread.
4. When a window is shown again it reads its live values once from the input state the program keeps anyway, so nothing stale shows.
5. Measure again with the same test and report both figures.

## What keeps working while hidden

The Run and all its outputs, the tray icon, notices, Screen Saver Mode, auto-load, tracing and logs, recording and Listen, and every tool window that is still open.

## Draft spec texts

- 01: Live values are sent only to a window that can be seen: not to the main window while it is minimized or in the tray, and not to a page that isn't in view. When it is shown again, its live values are right at once.
- 03: The vJoy Viewer, Module Setup and the Output Views follow the same rule for their own window.

## Effort

`claude/timings.md`, agent fix 3-8 min per piece: measuring about 10 min (rough guess), the owner and the followers 2 agents about 10 min, test run about 10 min, measuring again and trying it out about 10 min. Together about 40 min.
