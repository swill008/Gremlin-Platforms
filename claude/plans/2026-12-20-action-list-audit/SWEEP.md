# Action-list batch: merge sweep list (lead, 2026-12-20)

Integration gaps the agents reported (not new decisions). One sweep agent works
through these on act/merge after every branch is merged, then the guard test shows
anything left.

## Shared components (no owner in the contract's agent rows)
1. `ThemedMenuItem.qml` and `DropdownRow.qml` (roots `T.MenuItem` / `T.ItemDelegate`)
   lack `property string actionId` / `noAction`: any window setting them fails to load
   (ACTCORE). Also `IconButton`, `DangerButton`, `Compact.RecordButton`, `TesterButton`,
   `TesterSwitch`, `RedToggle` (Gremlin.UI): check each has both properties.
2. `MenuModel.action(text, run, enabled, opts)` must carry `opts.actionId` onto the item
   (B8, B5: right-click menus built in code have no actions: "Remove from Library…",
   "Show in History", "Open Module Setup…" and the other `toMain` items, Home card menu).
   Widen the guard to check menu entries built by MenuModel / control_menu.js.
3. `LibraryButtons` copies `item.actionId`, falling back to the host's `_buttonActions` (B5, B8).
4. Acting controls inside `SearchBox`, `SidePanel`, `FileLinks`, `ConfigGroup`, `HelpMark`,
   `EscapeCloses` have no `actionId` / `noAction` (ACTCORE skipped them).
5. `UndoBar` / `MessageLine` `undoActionId` / `redoActionId` (on act/b1main): check every
   host sets them (B6 did Calibration, Module Setup, Manage Modes).

## Wiring
6. `command:` on `ThemedMenuItem` only knows main-menu commands (ThemedMenuItem.refresh
   reads `Commands.get`): B3's 3 response-curve items, B5's Device Library menu items and
   B7's Health/Search menu items use `command: "<window action>"` → they go dead. Make them
   `actionId` + their own shown/enabled + `runOwn`, or teach ThemedMenuItem to resolve a
   window action (prefer one way; ACTCORE's note: `actionId` + runOwn).
7. Main.qml (B1): `showPage(pageKey)` on the Window object (action.list {page}),
   `Commands.setWindowOpener(fn(name) -> bool)` so action.list opens a closed window,
   `readonly property string actionOwner` (DialogDriverPrompt, Option rows).
   Reconcile `_actions` if both ACTCORE's 3 lines and B1 declare it.
8. `DeviceMapOptionsWindow` (B4) exposes `actionOwner` like DialogOptions; the shared
   Option* rows then declare `options.*` twice when both windows are open: make the ids
   owner-scoped or allow it in the live check.
9. Device Pack's own `_warn` box: route through `Confirm.takeAutoYes(title)` /
   `noteOpen` / `noteClosed` (ACTCORE's hook) so `confirm: true` answers it.
10. `xboxSetup.testDriver` reaches XboxDriverCheck's private `_status`: expose
    `openTest()` on XboxDriverCheck and call that.

## Rules
11. Rows with the same shown name: answer `bad_args` naming the matches (S124) instead of
    the first match (B6, B7): use `Commands.matchRow`.
12. Help declares `shortcut` F3 / Shift+F3 / Escape that don't exist as Shortcut elements:
    drop the `shortcut` field where no Shortcut exists (adding keys is new behaviour).
13. `drivers.restartNow` restarts Windows: confirm the model refuses it in test mode; mark
    it destructive if a click asks first. Never let a test run it for real.
14. Spec 13 S126: plugin ids drop hyphens (`elite-dangerous` → `plugin.eliteDangerous`).
15. Input Tester (separate program): exempt with reasons for now; waiting for the user's
    answer on its own action list.

## After the sweep
16. Run the guard's `write_action_ids` to fill `native/crates/app/tests/data/action_ids.txt`,
    review, commit. Batch build, full suites, fix, map/Help (ACTDOCS), install, commit.

## Added from B2BIND (12:31)
17. `qml/menu_model.js` (no owner): `action`, `entry`, `number`, `toggle`, `pick` copy `opts.actionId` to the item (same as item 2).
18. `findUsesMenu(kind, title, query, act)` / `findUsesItem(textOrQuery, act)` take `act = {owner, id, args}`: callers `DialogManageModes.qml:76`, `InputViewerCard.qml:137`, `XboxPadCard.qml:113` must pass it (reuse `home.card.*` / the window's own ids).
19. `runAction` turns a thrown `Error("not_found: ...")`, `"bad_args: ..."`, `"not_ready: ..."`, `"failed: ..."` into that code (B2 throws these; ACTCORE accepts `{error, code}` and `Commands.fail`: make all three forms work).
20. `Compact.RecordButton` (InputListener, macro, merge axis) and `EmptyState`'s button: give them the properties and ids.
21. `test/unit/test_bind_pages_actions.py`: 4 E501 lines; and once the program-wide guard passes, drop this page-only scan if it duplicates `action_guard.rs` (no two guards for one rule).
