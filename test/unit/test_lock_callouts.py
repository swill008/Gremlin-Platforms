# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""No call-out while a lock is held (LOCK-GUARD, 2026-12-13; audit
claude/audits/2026-12-13-lock-callout-audit.md).

Two freezes on 2026-12-13 were lock-order bugs: code that held a Mutex guard
called out (a Tracer method, a hook, a notice send, ...) and the call-out came
back to take a lock the same thread already held, or one held the other way
round. This test reads every non-test `.rs` file under `native/crates` and fails
on two shapes:

(a) head: an `if let` / `while let` / `match` / `for` head that holds a lock
    temporary (`lock(..)`, `.lock()`, `.read()`, `.write()`, `.state()`) and a
    call-out in the body or the `else` branches (edition 2021 keeps that guard
    alive for the whole statement);
(b) bound guard: `let g = lock(..);` (or `.lock()`, `.state()`, `.read()`,
    `.write()`, plus `.unwrap()` / `.expect(..)` / `?`) with a call-out before
    the block ends or `drop(g)`.

Call-outs: Tracer methods (`.raw(`, `.wiring(`, `.output(`, `.event(`,
`.snapshot_*(`, `.write_snapshot(` on a trace/tracer receiver or `trace::global()`),
a Config write (`config.set(..)`, which runs the `on_change` hook), a
notice `.send(` on a hub/notice receiver, `send_notice(`, `call_wait(` /
`wait_main(`, `log::` while a Config lock is held (the HANG-FIX rule), a stored
hook or closure field (`(self.x)(`, `.hook(`, `on_change`), `with_gil`, the Device
Library's `background(` (it turns the event loop while it waits).

A reviewed exception is `// LOCK-OK: <reason>` on the line of the call-out or
the line above it.

What it cannot see: a call-out made through a helper function or a trait method
with another name (the guard is alive across `self.do_it()` and the scan does
not look inside); a guard held through a struct field or returned from a
function (`fn state(&self) -> MutexGuard`) other than `.state()`; a guard moved
into a closure; macros that expand to locks; closures passed to the
closure-under-lock helpers (`with`, `with_open`, `with_profile`, `edit`) unless
they bind the guard themselves; tokens split over lines in an unusual way; lock
order between two named locks (that is the debug lock-order checker's job,
audit recommendation 2). It is textual: strings and comments are blanked, braces
are counted, nothing is parsed.

Pure file reading; no Qt."""

from __future__ import annotations

import re
from pathlib import Path

import pytest

_ROOT = Path(__file__).resolve().parents[2]
_CRATES = _ROOT / "native" / "crates"
_SKIP_DIRS = {"target", "tests", "testdata", "benches", "examples"}

# A lock call: the crate helper `lock(&m)` / `sync::lock(&m)`, `.lock()`,
# `.read()`, `.write()` and the Tracer's `.state()`.
_LOCK_CALL = re.compile(r"(?<![\w.])(?:[\w]+::)*lock\s*\(|\.(?:lock|read|write|state)\s*\(\s*\)")
_HEAD = re.compile(r"\b(if\s+let|while\s+let|match|for)\b")
_LET = re.compile(r"\blet\s+(?:mut\s+)?(\w+)\s*(?::[^=;]*)?=\s*", re.S)

_CALLOUTS: tuple[tuple[str, re.Pattern[str]], ...] = (
    (
        "Tracer method",
        re.compile(
            r"\b\w*trac\w*(?:\(\))?\s*\.\s*(?:raw|wiring|output|event|input_add|"
            r"snapshot_\w+|write_snapshot|register_\w+)\s*\(|\.\s*snapshot_changed\s*\)?\s*\(|"
            r"\btrace::global\s*\(\s*\)\s*\.\s*(?:raw|wiring|output|event|input_add|snapshot_\w+|write_snapshot)\s*\("
        ),
    ),
    (
        "Config write (runs on_change)",
        re.compile(r"\bconfig\w*(?:\(\))?\s*\.\s*set(?:_\w+)?\s*\("),
    ),
    (
        "notice send",
        re.compile(r"\b\w*(?:hub|notice)\w*(?:\(\))?\s*\.\s*send\s*\(|\bsend_notice\s*\("),
    ),
    ("main-thread wait", re.compile(r"\bcall_wait\s*\(|\bwait_main\s*\(")),
    ("stored hook or closure", re.compile(r"\(\s*self\s*\.\s*\w+\s*\)\s*\(|\.\s*hook\s*\(|\bon_change\s*\(|\bon_change\s*\)\s*\(")),
    ("Python (with_gil)", re.compile(r"\bwith_gil\b")),
    # The Device Library's `library_profiles::background` turns the event loop while it waits
    # (LIB-BG-PACKS, 2026-12-13): a repaint or timer could take the held lock again.
    ("event-loop turn (background)", re.compile(r"(?<![\w.])(?:\w+::)*background\s*\(")),
)
_LOG = re.compile(r"\blog::(?:error|warn|info|debug|trace)\s*!")
_OK = re.compile(r"//\s*LOCK-OK:\s*\S")


def _blank(src: str) -> str:
    """Replace comments, strings and char literals with spaces (newlines kept)."""
    out: list[str] = []
    i, n = 0, len(src)
    while i < n:
        c = src[i]
        two = src[i : i + 2]
        if two == "//":
            j = src.find("\n", i)
            j = n if j < 0 else j
            out.append(" " * (j - i))
            i = j
        elif two == "/*":
            depth, j = 1, i + 2
            while j < n and depth:
                if src[j : j + 2] == "/*":
                    depth, j = depth + 1, j + 2
                elif src[j : j + 2] == "*/":
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            out.append("".join(ch if ch == "\n" else " " for ch in src[i:j]))
            i = j
        elif c == "r" and re.match(r'r#*"', src[i : i + 12]) and (i == 0 or not (src[i - 1].isalnum() or src[i - 1] == "_")):
            m = re.match(r'r(#*)"', src[i:])
            assert m
            end = '"' + m.group(1)
            j = src.find(end, i + m.end())
            j = n if j < 0 else j + len(end)
            out.append("".join(ch if ch == "\n" else " " for ch in src[i:j]))
            i = j
        elif c == '"':
            j = i + 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            j = min(j + 1, n)
            out.append("".join(ch if ch == "\n" else " " for ch in src[i:j]))
            i = j
        elif c == "'":
            m = re.match(r"'(?:\\.[^']*|[^\\'])'", src[i:])
            if m:
                out.append(" " * m.end())
                i += m.end()
            else:  # lifetime
                out.append(c)
                i += 1
        else:
            out.append(c)
            i += 1
    return "".join(out)


def _match(text: str, start: int, open_c: str, close_c: str) -> int:
    """Index just past the bracket that closes the one at `start`, or -1."""
    depth = 0
    for i in range(start, len(text)):
        if text[i] == open_c:
            depth += 1
        elif text[i] == close_c:
            depth -= 1
            if depth == 0:
                return i + 1
    return -1


def _line_of(text: str, pos: int) -> int:
    return text.count("\n", 0, pos) + 1


def _callouts(code: str, base: int, config_lock: bool) -> list[tuple[int, str]]:
    """Call-outs in `code` (a slice of the blanked text starting at offset `base`)."""
    found: list[tuple[int, str]] = []
    for name, rx in _CALLOUTS:
        for m in rx.finditer(code):
            found.append((base + m.start(), name))
    if config_lock:
        for m in _LOG.finditer(code):
            found.append((base + m.start(), "log line under a Config lock"))
    return found


def _is_config(text: str) -> bool:
    return bool(re.search(r"\bconfig\b|\bcfg\b|\bconf\b", text, re.I))


def _guard_end_of_stmt(text: str, start: int) -> tuple[str, int] | None:
    """If the statement at `start` (after `=`) is just a lock guard, return (expr, end)."""
    end = text.find(";", start)
    if end < 0:
        return None
    expr = text[start:end].strip()
    # Strip the trailing handling of a poisoned lock.
    while True:
        new = re.sub(r"(?:\.\s*unwrap\s*\(\s*\)|\?|\.\s*expect\s*\([^()]*\))\s*$", "", expr).strip()
        if new == expr:
            break
        expr = new
    m = None
    for m in _LOCK_CALL.finditer(expr):
        pass
    if not m:
        return None
    first = _LOCK_CALL.search(expr)
    assert first
    open_i = expr.find("(", first.start() if expr[first.start()] != "." else first.start())
    close = _match(expr, open_i, "(", ")")
    if close < 0:
        return None
    # Only a guard when nothing but the lock call (and its unwrap) is bound.
    if expr[close:].strip():
        return None
    if first.start() > 0 and expr[: first.start()].strip() and not re.search(r"[\w:]\s*$|[&*]$", expr[: first.start()]):
        return None
    return expr, end


def scan_source(path: str, src: str) -> list[str]:
    """Findings for one file, as `path:line: what`."""
    code = _blank(src)
    raw_lines = src.splitlines()

    def ok(line: int) -> bool:
        for ln in (line, line - 1):
            if 1 <= ln <= len(raw_lines) and _OK.search(raw_lines[ln - 1]):
                return True
        return False

    findings: dict[tuple[int, str], str] = {}
    norm = path.replace("\\", "/")
    file_is_config = norm.endswith("/config.rs") or "/core/src/config/" in norm

    def report(pos: int, kind: str, why: str) -> None:
        line = _line_of(code, pos)
        if not ok(line):
            findings.setdefault((line, kind), f"{path}:{line}: {kind} while {why}")

    # (a) heads that hold a lock temporary.
    for h in _HEAD.finditer(code):
        brace = -1
        depth = 0
        for i in range(h.end(), len(code)):
            ch = code[i]
            if ch in "([":
                depth += 1
            elif ch in ")]":
                depth -= 1
            elif ch == "{" and depth <= 0:
                brace = i
                break
            elif ch == ";" and depth <= 0:
                break
        if brace < 0:
            continue
        head = code[h.start() : brace]
        if h.group(1) == "for":
            head = head[head.find(" in ") :] if " in " in head else ""
        if h.group(1) == "if let" and "=" in head:
            head = head[head.find("=") :]
        lock = _LOCK_CALL.search(head)
        if not lock:
            continue
        # Skip heads where a `let ... = lock(..).clone();`-style statement ends the temporary:
        # not possible for these forms, the temporary lives to the end of the statement.
        end = _match(code, brace, "{", "}")
        while end > 0 and h.group(1) == "if let":
            m = re.match(r"\s*else\s*(if\b[^{]*)?\{", code[end:])
            if not m:
                break
            end = _match(code, end + m.end() - 1, "{", "}")
        if end < 0:
            continue
        cfg = file_is_config or _is_config(head)
        for pos, kind in _callouts(code[brace:end], brace, cfg):
            report(pos, kind, "a lock temporary in the head is alive")

    # (b) bound guards.
    for m in _LET.finditer(code):
        name = m.group(1)
        got = _guard_end_of_stmt(code, m.end())
        if not got:
            continue
        expr, stmt_end = got
        # The block the let lives in: scan forward until depth goes below 0.
        depth = 0
        stop = len(code)
        for i in range(stmt_end, len(code)):
            ch = code[i]
            if ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
                if depth < 0:
                    stop = i
                    break
        dm = re.search(rf"\bdrop\s*\(\s*{re.escape(name)}\s*\)", code[stmt_end:stop])
        if dm:
            stop = stmt_end + dm.start()
        cfg = file_is_config or _is_config(expr)
        for pos, kind in _callouts(code[stmt_end:stop], stmt_end, cfg):
            report(pos, kind, f"guard `{name}` is alive")

    return [findings[k] for k in sorted(findings)]


def _sources() -> list[Path]:
    out: list[Path] = []
    for p in sorted(_CRATES.rglob("*.rs")):
        rel = p.relative_to(_CRATES).parts
        if _SKIP_DIRS.intersection(rel[:-1]):
            continue
        if p.name in {"tests.rs", "test_support.rs"} or p.name.endswith("_tests.rs"):
            continue
        out.append(p)
    return out


def _non_test_code(src: str) -> str:
    """Drop `#[cfg(test)] mod x { .. }` blocks (kept as blank lines)."""
    code = _blank(src)
    out = list(src)
    for m in re.finditer(r"#\[cfg\(test\)\]\s*(?:pub\s+)?mod\s+\w+\s*\{", code):
        end = _match(code, m.end() - 1, "{", "}")
        if end < 0:
            continue
        for i in range(m.start(), end):
            if out[i] != "\n":
                out[i] = " "
    return "".join(out)


def test_no_call_out_under_a_lock() -> None:
    findings: list[str] = []
    for p in _sources():
        rel = p.relative_to(_ROOT).as_posix()
        src = p.read_text(encoding="utf-8", errors="replace")
        # `// LOCK-OK` comments must survive the test-module blanking, so scan
        # the text with test modules removed but comments kept.
        findings.extend(scan_source(rel, _non_test_code(src)))
    assert not findings, (
        "A call-out while a lock is held (audit 2026-12-13-lock-callout-audit.md). Take what you need "
        "under the lock, drop it, then call out; or, when reviewed safe, add `// LOCK-OK: <reason>` on the "
        "line or the line above:\n" + "\n".join(findings)
    )


# ---- the scan itself ----


def _scan(src: str) -> list[str]:
    return scan_source("x.rs", src)


def test_a_call_out_in_an_if_let_head_with_a_lock_is_found() -> None:
    src = "fn f(&self) {\n    if let Some(c) = self.state().config.clone() {\n        c.set(1);\n        self.tracer.raw(\"x\");\n    }\n}\n"
    assert any("Tracer method" in f for f in _scan(src))


def test_a_clone_taken_first_is_clear() -> None:
    src = "fn f(&self) {\n    let c = self.state().config.clone();\n    if let Some(c) = c {\n        self.tracer.raw(\"x\");\n    }\n}\n"
    assert _scan(src) == []


def test_a_bound_guard_with_a_call_out_is_found_until_drop() -> None:
    bad = "fn f(m: &Mutex<u8>, hub: &Hub) {\n    let g = lock(m);\n    hub.send(1);\n}\n"
    assert any("notice send" in f for f in _scan(bad))
    good = "fn f(m: &Mutex<u8>, hub: &Hub) {\n    let g = lock(m);\n    let v = *g;\n    drop(g);\n    hub.send(v);\n}\n"
    assert _scan(good) == []
    scoped = "fn f(m: &Mutex<u8>, hub: &Hub) {\n    let v = {\n        let g = lock(m);\n        *g\n    };\n    hub.send(v);\n}\n"
    assert _scan(scoped) == []


def test_a_hook_call_and_with_gil_are_found() -> None:
    src = "fn f(&self) {\n    let g = lock(&self.m);\n    (self.cb)(1);\n    with_gil(|p| p);\n}\n"
    kinds = " ".join(_scan(src))
    assert "stored hook" in kinds and "with_gil" in kinds


def test_a_background_step_under_a_lock_is_found() -> None:
    """LIB-BG-PACKS: `background` turns the event loop, so it never runs under a lock."""
    src = "fn f(&self) {\n    let g = lock(&self.lock);\n    background(\"write\", move || 1);\n}\n"
    assert any("background" in f for f in _scan(src))
    after = "fn f(&self) {\n    {\n        let g = lock(&self.lock);\n    }\n    background(\"w\", || 1);\n}\n"
    assert _scan(after) == []


def test_a_log_line_is_only_a_finding_under_a_config_lock() -> None:
    cfg = "fn f(&self) {\n    let inner = lock(&self.config);\n    log::warn!(\"x\");\n}\n"
    assert any("Config lock" in f for f in _scan(cfg))
    other = "fn f(&self) {\n    let inner = lock(&self.state_x);\n    log::warn!(\"x\");\n}\n"
    assert _scan(other) == []


def test_a_lock_ok_comment_allows_the_line() -> None:
    src = "fn f(m: &Mutex<u8>, hub: &Hub) {\n    let g = lock(m);\n    // LOCK-OK: the hub queues\n    hub.send(1);\n}\n"
    assert _scan(src) == []
    same = "fn f(m: &Mutex<u8>, hub: &Hub) {\n    let g = lock(m);\n    hub.send(1); // LOCK-OK: queued\n}\n"
    assert _scan(same) == []


def test_strings_and_comments_do_not_count() -> None:
    src = 'fn f(m: &Mutex<u8>) {\n    let g = lock(m);\n    // hub.send(1)\n    let s = "hub.send(2)";\n}\n'
    assert _scan(src) == []


def test_a_clone_out_of_the_lock_is_not_a_guard() -> None:
    src = "fn f(m: &Mutex<Hub>) {\n    let h = lock(m).clone();\n    h.send(1);\n}\n"
    assert _scan(src) == []


def test_the_scan_reads_some_sources() -> None:
    assert len(_sources()) > 100
    assert pytest is not None
