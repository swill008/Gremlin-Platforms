# Program state and fixes, 2026-12-20 17:30

Asked by the user: "audit where the program state is and the fixes ... we will decide from there."
Facts from git, CI and today's test runs. Nothing below has been pushed since 14:01.

## 1. What is on your PC

- **Installed: 2.0.7**, built from rust-port 2f2e2d984, installed 12:15, What's New shows 2.0.7.
- The installed program contains: the program plugins (Elite Dangerous), control API batches 1 and 2, the morning's audit fixes, the vJoy Viewer complaint batch (to-do 211, 212).
- Since that build only test/format lines changed in code (drivers/fakes.rs formatting, one ui_shim test allowance). Program behaviour on GitHub's branch = what you have installed.

## 2. Release 2.0.7 (branch rust-port on GitHub, 564571ca6)

| Item | State |
|---|---|
| Pushed | Yes, 4 times (12:16, 12:40, 13:00, 14:01) |
| Published (Releases page) | **No** |
| CI | Failed 4 times; each failure is fixed except the last |
| Last failure | `ui::backends::hardware_host::tests::the_qt_cases_match_python`: a recorded print-page value differs on GitHub's machine; passes on this PC; passed CI for 2.0.6. Cause not known yet (HWPRINT checking: something changed since 2.0.6, or machine-dependent rendering). |
| Intermittent | `store_host` race test failed once on CI (133 empty reads during file swaps); passed on the next runs and every local run. A lock fix exists on fix/storerace, not reproduced, not in the release. |
| Not belonging to the release | The next build's spec and plans (action list, page 13 S115-S128) were merged into this branch on 12:19 (documents only). |

To publish: fix the print test, run the full CI mirror to the end, push once, wait for CI (about 37 min), run the release workflow.

## 3. The next build: the action list (to-do 214, branch act/merge)

43 commits beyond the release branch; 225 files, +13,321 / -1,863 lines. Not installed, not pushed.

| Part | State |
|---|---|
| `action.list` / `action.run`, the declaration list, `confirm`, row actions, Windows-restart refusal | Written |
| Actions declared | about 670 (640 pinned + the Device Mapping Editor's helper-declared ones) |
| Guard: every control has an action | Written, passing |
| Guard: a control's type can hold `actionId` | Missing; QMLPROP writing it now |
| `window.read` fixes (named items, one state field, popupKind) | Written |
| Map, Help, API reference, to-do 214 | Updated |
| Rust tests | Pass (last run: 66 groups, 0 failed) |
| Python unit tests | Pass (after PYFIX: 1,978 passed) |
| Window + behaviour suites | **Program failed to start** in that build (a plain button given `actionId` on the Xbox page): 284 + 211 errors, 33 + 2 failures. Fix exists (act/exitfix b4ed7745b), not merged. After it, the 31 Device Library and 2 OSC failures are unconfirmed (may be the same cause). |
| Real faults found and fixed by the test rounds | right-click menus did nothing on the four list pages (commands.js owner lookup); new raw colours on the Output View; the program-start fault |

## 4. Side branches waiting

| Branch | What | State |
|---|---|---|
| act/exitfix | the program-start fix | committed, passes the exit tests |
| act/oscfix | the same fix (duplicate) | committed; OSC tests unconfirmed |
| act/libfix | the same fix, uncommitted; no Library fixes yet | stopped by the freeze |
| act/qmlprop | the missing guard rule | in progress |
| fix/hwprint | the 2.0.7 print-test failure | in progress |
| fix/storerace | file-swap lock for the race | done, unproven, held back |

## 5. Open items carried forward

- Input Tester gets its own action list later (user: left out for now).
- The pinned id list misses ids declared through helpers (Device Mapping Editor).
- Home card menus run items by their shown text (`home.card.menu {row, item}`) instead of one id per item.
- The release notes say "many buttons and menus have a control call"; true for 2.0.7 (control API batches), the full action list comes later.
- 121 git worktrees exist on E: from today and earlier; most can be removed once branches are merged.
- Process changes proposed in claude/audits/2026-12-20-process-audit.md (not yet adopted).
