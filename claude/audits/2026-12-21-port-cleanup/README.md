# Port clean-up audits (2026-12-21)

Read-only sweeps after the Rust port was finished and the Python program retired, then the review, audit and fix waves that followed. The review/ files are agent-written records, kept as they were written.

## Sweeps (this folder)

- `SWEEP-RUST.md` — port-only code, Python-emulation copies, docs pointing at retired Python, dead code
- `SWEEP-QML.md` — unused QML/JS, Python-era leftovers, copied helpers
- `SWEEP-TOOLS.md` — tools, CI, installer, docs, config
- `SWEEP-SIZE.md` — files over 1,500 lines with split suggestions, temporary and one-time code check
- `INPUT-THREAD-TRACE.md` — trace of the input thread

## Review wave (review/)

- `review/RULES.md` — the rules every clean-up agent read first (safety, testing, change control)
- `review/REVIEW-RULES.md` — rules for the review wave
- `review/REVIEW-DOCS.md` — review of docs against the code
- `review/REVIEW-SPLITS-QML.md` — review of the file splits and the QML clean-up
- `review/REVIEW-TESTS.md` — review of the tests
- `review/REVIEW-UNUSED.md` — review of unused code
- `review/REVIEW-3.md` — review of the "program's own error words" change (13 a) on merge-pyerr
- `review/SCOUT-OSERR2.md` — six Windows file-error callers traced to the screen (22 a)
- `review/REVIEW-OSERR2.md` — review of the second 22 a error-text wave
- `review/SCOUT-PYFORM.md` — sweep for Python-style text still shown on screen
- `review/SCOUT-OLDNAMES.md` — comments citing the old code by name, without the word Python
- `review/WHOLE-DAY-REVIEW.md` — whole-day review workflow: 20 findings, 14 confirmed by skeptics

## Spec audits (review/)

- `review/AUDIT-GAPS-A.md` — gaps audit, pages 01-05 and 15
- `review/AUDIT-GAPS-B.md` — gaps audit, pages 06-09
- `review/AUDIT-GAPS-C.md` — gaps audit, pages 10, 12, 13, 14
- `review/AUDIT-TAGS-A.md` — Rust coverage of the "Python test removed" tags, pages 01-07
- `review/AUDIT-TAGS-B.md` — the same for pages 08, 09, 10, 12, 13

## Agent rules for the later waves (review/)

- `review/FIX-RULES.md` — fix wave
- `review/GAPFIX-RULES.md` — gap-fix wave
- `review/WAVE3-RULES.md` — wave 3 agents
- `review/FIXER-RULES.md` — test fixers
- `review/SPLIT-RULES.md` — split wave (large files split by content)
- `review/PYERR-RULES.md` — error-type (PyError) replacement wave
