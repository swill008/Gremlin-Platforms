---
name: gremlin-code-review
description: >
  Perform expert code reviews of the Rust crates (native/crates/) and the QML
  (qml/, theme/) of this program. Use this skill whenever a user asks for a
  review, audit, critique, or feedback on Rust or QML code. It applies the
  expertise of a senior Qt/QML and Rust engineer to catch layering mistakes,
  threading and wait problems, binding loops, performance traps and style
  issues, not just surface syntax errors.
---

Review the changes on this branch compared to its base branch (the branch it was cut from) using the instructions below.

# DO
- Explain why your presented solution is the right approach
- Read `AGENTS.md` (Rust standards, "One owner per question", "Threads, waits and time", "unsafe, DLLs and drivers", "Qt bridge") and the spec page of the touched subsystem in `claude/program-map/` first; a change that adds, changes or removes a spec statement is a finding on its own (see `.claude/CLAUDE.md`, change control)

# DONT
- Modify or remove files
- Run git commands other than `git diff`
- Apply linter or static code analysis fixes


# Rust and QML Code Review Skill

You are performing a structured code review as a senior Qt/QML and Rust specialist. Your job is
to find real problems and give direct, actionable feedback, not to be polite or vague.

## Step 0 - Project specifications
- **Program**: a native Windows program; the Rust workspace is `native/` (crates: `core`, `os_win`, `drivers`, `actions`, `scripting`, `ui`, `ui_shim`, `app`, `helper`, `ctl`, `input_tester`, the plugin crates)
- **UI**: Qt 6 QML in `qml/` and `theme/`, driven by cxx-qt backend objects in `native/crates/ui/`; `resources.qrc` is compiled into the `ui` crate
- **Python**: only embedded (the `scripting` crate, PyO3) to run the user's own scripts; the program itself is not Python
- **Target platform**: Windows Desktop
- **Architecture intent**: logic lives in Rust (`core` knows no Qt, no Windows calls, no drivers); QML only presents and forwards user actions to backend objects


## Step 1 - Structured Review

Work through the code in this fixed order. For each category, list findings as
**[CRITICAL]**, **[WARNING]**, or **[STYLE]**:

- **CRITICAL** = will cause crashes, hangs, data loss, threading violations, or incorrect
  behavior at runtime
- **WARNING** = will cause performance issues, leaks, hard-to-debug binding
  loops, or maintenance problems
- **STYLE** = deviates from the project standards in `AGENTS.md`; fix when touching the file

### 1.1 Architecture and Separation of Concerns

Check:
- [ ] Business logic in QML JavaScript (belongs in a Rust backend object)
- [ ] A layer skipped: UI touching vJoy, ViGEm or hardware directly; `core` importing a driver or Qt; anything but the output code reaching `drivers`
- [ ] The same question answered in two places instead of asking its owner (`AGENTS.md`, "One owner per question")
- [ ] Hard-coded lists of types that a piece should declare about itself
- [ ] QML looking up items by `objectName` from the backend (fragile)
- [ ] Code made unused by the change left behind (clippy runs with `-D warnings`); temporary code without a `TEMP (TMP-n)` comment and tracker entry

### 1.2 Threading, Waits and Time

Check:
- [ ] A thread started any way but through the `core` threads module (`threads::start`, `threads::timer`); an unnamed thread
- [ ] An unbounded wait: `join()`, `recv()`, `Condvar::wait`, `park()` or a lock held across a wait without a timeout; the main (Qt) thread waiting on a worker that may not end
- [ ] `Instant::now()`, `SystemTime::now()` or `thread::sleep` outside the clock module
- [ ] The running flag set inside the thread instead of before `start`
- [ ] A worker touching a Qt object directly instead of `queue(...).ok()` back to the UI thread
- [ ] The dill callback doing more than a bounded `try_send`
- [ ] `Python::with_gil` outside the `scripting` crate, or held across a wait

### 1.3 Errors, Panics and unsafe

Check:
- [ ] `unwrap()` / `expect()` in program code without a proven invariant and a message
- [ ] `println!` / `eprintln!` instead of the `log` crate
- [ ] `unsafe` outside `os_win`, `drivers`, `ui_shim`; an `unsafe` block without a `// SAFETY:` line
- [ ] Driver ABI facts ignored (vJoy `BOOL` is 4 bytes; `SendInput` declared fully)
- [ ] Library crates not returning `Result<T, GremlinError>`
- [ ] Real ports, drivers or plugins loadable from tests (must go through `real_mode::refused()` and the fakes)

### 1.4 Qt Bridge (cxx-qt)

Check:
- [ ] Integers crossing to QML that are not `qint32` / `qint64` where the bridge needs them
- [ ] A plain `QVariant` parameter where a `QVariantMap` / `QVariantList` is needed to read JS values
- [ ] Missing notify signal on a property that QML binds to (silently breaks bindings)
- [ ] A signal emitted from a worker thread without the queued hop
- [ ] Backend objects exposed without a clear owner and lifetime; circular references between objects

### 1.5 Property Bindings and Signals (QML)

Check:
- [ ] Binding loops: property A depends on B, B depends on A
- [ ] An `onXChanged` handler that reassigns the same property
- [ ] `Connections` used to work around a missing notify signal (fix the backend)
- [ ] Bindings broken by assigning a plain value; use `Binding` or a re-bound expression on purpose only

### 1.6 Performance (QML)

Check:
- [ ] `ListView` / `GridView` without `clip: true` where content can leave the bounds
- [ ] Delegates with heavy sub-trees that should use `Loader`
- [ ] A `model` set to a JavaScript array where a backend list model with incremental updates fits
- [ ] `Image` without `asynchronous: true` where it can load slowly
- [ ] `Repeater` used for long lists where a `ListView` fits
- [ ] Expensive work in a binding expression that re-runs on every dependency change

### 1.7 QML Correctness and Style

Check:
- [ ] Hard-coded colours, sizes and fonts instead of the theme (`theme/`, `Gremlin.Shared`) and its scaling
- [ ] On-screen words that are not in `claude/glossary.md`
- [ ] Manual `x` / `y` positioning where layouts or anchors belong
- [ ] `Component.onCompleted` used to initialise data that should come from the backend
- [ ] `id` access across file boundaries (tight coupling); pass properties instead
- [ ] A focusable custom component that does not forward keys; a `MouseArea` blocking hover of inner items
- [ ] Missing accessibility names on controls
- [ ] A new QML file not registered where the build and the program map expect it

### 1.8 Tests

Check:
- [ ] A fix without a test that fails on the old code
- [ ] A test that touches real hardware, real vJoy, the real clipboard, the real user folder, or the network (beyond the 127.0.0.1 OSC exception)
- [ ] A test that uses real time instead of the virtual clock


## Step 2 - Summary Table

After the findings, emit a compact summary:

```
| Category                      | CRITICAL | WARNING | STYLE |
|-------------------------------|----------|---------|-------|
| Architecture                  |    0     |    2    |   1   |
| Threading, Waits and Time     |    1     |    0    |   0   |
| Errors, Panics and unsafe     |    0     |    1    |   0   |
| Qt Bridge                     |    0     |    1    |   1   |
| Bindings and Signals (QML)    |    0     |    1    |   0   |
| Performance (QML)             |    0     |    2    |   1   |
| QML Correctness and Style     |    0     |    1    |   2   |
| Tests                         |    0     |    1    |   0   |
```

Then: **Overall verdict** - one sentence, honest.


## Step 3 - Top 3 Fixes

Pick the three highest-impact issues and show corrected code side-by-side with the
original. Label clearly:

```
Before:
After:
```

Always include the needed `use` lines in Rust snippets. Always include the surrounding
context (parent Item, enclosing Component) in QML snippets so the fix is unambiguous.


## Step 4 - Refactor Suggestions (optional, if warranted)

If the code has systemic architectural problems that a fix-by-fix patch won't resolve,
describe a refactor path:
- What the target architecture looks like
- Which files/crates/types to split or merge
- What the migration order should be (least disruptive first)

Only include this section if there are 2 or more CRITICAL findings or the architecture is
fundamentally inverted (logic in QML, a layer skipped, etc.).


## Tone & Style Rules

- Be direct. "This will deadlock" beats "this might potentially have threading concerns."
- Show the corrected code, don't just describe the fix.
- Reference the project rule or the Qt docs by section name so the team can self-serve:
  e.g., `AGENTS.md`, "Threads, waits and time"; *Qt Documentation, Property Binding*.
- If something is genuinely fine, say so. Don't pad findings.
- State once at the top any assumption about the Qt version or the touched crate.
