# GAP09: gap audit of page 09 (OSC, sound, misc), 2026-12-11

Section 10 of `claude/program-map/09-osc-sound-misc.md`. Gaps already marked fixed, done, built, resolved or closed were skipped. Counts: VALID 7, FIXED 4, STALE 5, USER 6, UNPROVEN 0 (22 entries). The shared-widgets note was closed as not a concern (lead decision); the leftover-table note (accepted, Q20) was left unchanged on the page.

### 09 G-OSC15 — dataChanged range one past the end
Verdict: FIXED
Proof: `gremlin/ui/osc_device_model.py` 844-845 `self.dataChanged.emit(self.createIndex(0, 0), self.createIndex(self.rowCount() - 1, 0))`; 850 uses the row's own index.

### 09 G-OSC17 — tools_osc/README.md describes the old flow
Verdict: VALID
Proof: `tools_osc/README.md` 23 "Tools → Options → osc: host `127.0.0.1`, port `9000`", 24 "Activate the profile (power icon)", 16 "OSC tab next to Logical Device".

### 09 G-OSC18 — OSC Module Setup claims ignored at run time
Verdict: USER
Proof: open question Q4 (keep OSC outside the module system or claim its inputs) has no section 12 answer. The gap still holds: `gremlin/ui/module_model.py` 2729-2744 `_load_osc` reads `claim.get("buttons")` / `claim.get("axes")` into "claimed"; `gremlin/modules/runtime.py` `always_forwarded()` passes OSC with no claim.

### 09 G-OSC24 — Feedback polled every 10 ms
Verdict: VALID
Proof: `gremlin/osc_feedback.py` 35 `POLL_MS = 10`; 346-348 `QtCore.QTimer`, `setInterval(POLL_MS)`, `timeout.connect(self.poll)`.

### 09 G-OSC25 — Mode-name row with a numeric type sends text
Verdict: VALID
Proof: `gremlin/osc_feedback.py` 194-196 returns `[value]` for text; `gremlin/osc_output.py` 194-203 `convert` falls back to `_text(value)` ("is not {kind}: sent as text").

### 09 G-OSC26 — Export Companion Page not built
Verdict: USER
Proof: parked by decision; a feature the user would have to start once a safe format exists.

### 09 G-OSC27 — Screenshot faults (Monitor headers, 0.0.0.0, stray text, scrolling, empty side)
Verdict: FIXED
Proof: 5c1dc480 "OSC: setup tabs, Companion helpers, OSC Help chapter, Button Map look"; `gremlin/ui/osc_option.py` 459-461 leaves 0.0.0.0 out; S118 no pane until a row is picked (shared `ActionPane`, G-OSC28); tests `test/unit/test_osc_tabs.py`, `test/unit/test_osc_pc_addresses.py`. The look parts (header overlap, stray "Re…") rest on that commit, not on a fresh screenshot.

### 09 G-OSC65 — Xbox writes not traced
Verdict: VALID
Proof: `gremlin/modules/output.py` 1004-1032 `write_xbox` has no `trace` call; vJoy calls `trace.output(...)` at 622-624.

### 09 G6 — Action images ignore UI scale and light theme grey
Verdict: USER
Proof: needs a hands-on look (GL-200).

### 09 G7 — 200 % on a small screen cuts off contents
Verdict: USER
Proof: on hold by the user (GL-201, AU-56); needs a check on a small screen.

### 09 OSC-MACRO-HOP — Macro OSC step hops through the main thread
Verdict: VALID
Proof: `gremlin/osc.py` 1796 `play` emits `_playRequested`, connected at 719 to `_play_main` on `OscRuntime`, moved to the main thread at 729 (`moveToThread(app.thread())`); `_play_main` 1798-1824 sends from there.

### 09 OSC-SWAP-SIGNAL — library_swap write of OSC's file emits no signal
Verdict: STALE
Proof: Swap never writes OSC's file: `gremlin/library_swap.py` 84 refuses devices without `device_class.can("swap", ident)`; `gremlin/modules/device_class.py` 231 `"swap": frozenset({_EXT})`.

### 09 TEST-LEAK-OSC-SEND — test_osc_batch2_e2e replaces osc_output.send at module level
Verdict: STALE
Proof: the replacement (`test/unit/test_osc_batch2_e2e.py` 122, from `story` 377) runs inside the journey child process: the pytest fixture calls `run_journey(__file__, ...)`, which "Runs a journey script in its own process" (`test/journeys/_harness.py` 66-67).

### 09 APP5 (part) — Port open on every Run with no OSC inputs
Verdict: STALE
Proof: replaced by D-09-OSC-ALWAYS-LISTEN (page 09 section 12, row S172a / Q5 / G-OSC7).

### 09 AU-58 — OSC empty-state text
Verdict: FIXED
Proof: `qml/OscPage.qml` 579 `emptyText: "No OSC inputs yet. Right-click here to add some."`.

### 09 AU-56 — 200 % UI scale cut-off
Verdict: USER
Proof: same item as G7, on hold by the user.

### 09 AU-116 / AU-117 — OSC timers and listener at Stop
Verdict: FIXED (OSC part only)
Proof: `gremlin/osc.py` 1123-1141 `stop` calls `release_held()`, which cancels pending auto-releases (1101-1105 `self._cancel_release(key)`); the listener stays open by design (D-09-OSC-ALWAYS-LISTEN, S172a). Other devices' parts belong to the Run lifecycle page.

### 09 Things nothing owns — Configuration.set patched by OSC (R2)
Verdict: STALE
Proof: section 7 R2 FIXED 2026-10-10 (F4, AD7); a search for `Configuration.set\s*=` in `gremlin/` finds nothing.

### 09 Things nothing owns — InputIdentifier.label / linear_index replaced (R3)
Verdict: VALID
Proof: `gremlin/osc_persist.py` 100-104 `InputIdentifier.label = QtCore.Property(...)`, `InputIdentifier.linear_index = property(_linear_index)`.

### 09 Things nothing owns — listenForInput has no caller
Verdict: VALID
Proof: `gremlin/ui/osc_device_model.py` 749 `def listenForInput`; callers only `test/unit/test_osc_e2e.py` 128, 196 and `tools/osc_functional_check.py` 446; none in `gremlin/`, `qml/`, `action_plugins/`.

### 09 Things nothing owns — shared QML widgets and Python foundations
Verdict: STALE
Proof: not a concern: an ownership note; no fault shown. The entry already names this page as owner (GL-280), with tests in `test/unit/test_batch3_C1.py`. Closed in place on the page (lead decision, 2026-12-11).

### 09 Things nothing owns — leftover table in section 2
Verdict: USER (accepted, Q20)
Proof: accepted by the user (Q20); left unchanged.

### 09 G-OSC71 — OSC card's second line
Verdict: FIXED
Proof: bb89aebd "OSC card line and full name; vJoy Viewer shows every source as a quick check". It was already built before this audit, so it is not counted and the page entry is unchanged.
