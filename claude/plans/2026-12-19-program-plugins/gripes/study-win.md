# Gripes 1 and 2: read-only study (S-WIN, 2026-12-19)

Start 17:19, end 17:20 (clock from `date +%H:%M`). Read only: no program file edited, nothing committed.

Gripe wording from claude/audits/2026-12-19-plugins-gripes/README.md:
- Gripe 1: the details pane's **Open** button must say **Settings** (same action, same window).
- Gripe 2: "What it can do", "Files it reads", "Where it is" show each line as its own bordered row, cut off with "…". Wanted: at most one box per section, text wrapped inside, no box per line.

## Gripe 1: the Open button

Button definition: `qml/WindowPlugins.qml` lines 489-499 (`LibraryButtons` with `objectName: "pluginButtons"`, line 485).
- Line 490: `{ id: "open", text: "Open", kind: "main", enabled: _win.picked.state === "on", tip: "Turn the plugin on first." }`
- Line 501: `if (id === "open") _win.openIt(_win.picked)`; `openIt` (lines 116-124) runs the command `plugin.open.<pluginId>`.
- Rendered objectName comes from `qml/LibraryButtons.qml` line 60: `"libraryButton_" + entry.id`, so it stays **`libraryButton_open`** if only the `text` changes (keep `id: "open"`).
- Change needed: line 490 `text: "Open"` to `text: "Settings"`. Nothing else in the QML has to move. Line 121 message ("This plugin has no window to open yet. Enable it first.") has no "Open" button word.
- Other "Open" words in WindowPlugins.qml, not part of this gripe: line 16 (header comment), line 303/310 "Open Plugins Folder" (different button).

Tests that read the Open button (objectName only, none pin its text):
- `test/parity_ui/test_plugins_window.py`: line 271 (wait for enabled), 274 (`rig.ui.press(PLUGINS, "libraryButton_open")`), 316 (enabled is False while Off), 354 (enabled True after On). Helper `open_plugin_window` at about line 268 is named for "Open". Renaming the text does not break these. A rename of the id would.
- `native/crates/app/tests/plugins_qml_guard.rs`: I read only the shared-component list (lines 80-100, `SHARED` includes LibraryCard, LibraryButtons, SectionHeading). I did not read its other assertions, so I cannot say whether it pins the word "Open".
- `test/qml`: no hits for `libraryButton_open`, `pluginCan`, `pluginReads` or `pluginWhere`.
- No test under test/ contains the string "Open" tied to the plugin button.

Help and docs that say "Open" for this button (all in plugin help, not the program's Settings wording):
- `qml/help/plugins.js` line 38: `"Choose <b>Open</b> to see the plugin's window. A plugin that is on also has its own item in the <b>Plugins</b> menu."` Change the bold word to **Settings**.
- `qml/help/plugins.js` line 43: `"<b>Enable</b> or <b>Disable</b>, <b>Open</b>, <b>Open Plugins Folder</b> and <b>Remove…</b>."` Change the middle **Open** to **Settings**.
- `qml/help/plugins.js` line 35: `<a href="open:plugins.window">Open ›</a>`. This is a help link to the Plugins window, not the button. Leave it.
- `docs/plugins/guide.md`: no step names the button "Open". Line 183 says "has its own item in the Plugins menu that opens its window" (not the button). No change needed for the gripe, but the guide's step 4-5 words could be read as the button; check during the build.

Command palette (`qml/main_commands.js`): no entry says Open for a plugin.
- Line 114: `plugins.window`, text "Plugins…" (group Plugins). Not Open.
- Per-plugin commands are made at run time in `qml/Main.qml` lines 1351-1365 (`plugin.open.<id>`, `text: p.name`, group "Plugins"). The palette shows the plugin's name, not "Open". No change is needed unless the user wants a "Settings" word there too.

Spec and design wording (CLAUDE.md change control: a spec wording change needs the user's answer, which gripe 1 already gives, then the spec is updated before code):
- `claude/plans/2026-12-19-program-plugins/SPEC.md` line 15 (S4): "Buttons: Open, Turn On / Turn Off, Open Plugins Folder, Remove…". Change to Settings. Note this line also says "Turn On / Turn Off" while the code says Enable / Disable (`WindowPlugins.qml` 494); that mismatch exists already.
- `claude/plans/2026-12-19-program-plugins/DESIGN.md` line 7: "Open, Turn on / Turn off, Open plugins folder, Remove…". Change to Settings.

## Gripe 2: the three detail sections

Section code, `qml/WindowPlugins.qml`:
- "What it can do": `SectionHeading` lines 407-411 (help text line 410). `LibraryCard` `objectName: "pluginCan"` lines 412-416, `rows: lines(picked.can).map(l => ({ text: l }))`.
- "Files it reads": `SectionHeading` lines 424-428 (help line 427). `LibraryCard` `objectName: "pluginReads"` lines 429-433, `rows: lines(picked.reads)...`.
- "Where it is": `SectionHeading` lines 442-446 (help line 445). `LibraryCard` `objectName: "pluginWhere"` lines 447-455. Two fixed rows: the folder (with detail "Comes with the program" when shipped) and the DLL file.
- Each section is a `ColumnLayout` with Layout margins 16 dp (lines 402-456). The picked plugin's description and "Version … Made by …" lines (370-387) use `wrapMode: Text.Wrap`, which is the pattern the user wants. The section rows do not.

Repeater and row component, `qml/LibraryCard.qml`:
- One `CardHeading` (uppercase, `elide: Text.ElideRight`, no wrap) with `title`. The window never sets `title` for the three cards, so an empty heading row still takes its line height.
- `Column { spacing: -1 }` (near the end of the file) holds a `Repeater { model: _card.rows }`.
- Delegate is `CardRow` (a `CardFrame`). Each row is one bordered `Rectangle`: `border.color: Style.line`, `color: Style.bgCard`, radius only on first/last row. Rows overlap by 1 px so they share one line.
- `CardRow` height is fixed: `implicitHeight: Style.dp(30)`. Its text `Label` is `elide: Text.ElideRight` with no `wrapMode`, so long lines are cut with "…". A hover ToolTip shows the full text when truncated.
- `detail` label: `elide: Text.ElideRight`, max width 60% of the row. A `StatePill` and a link label also sit in the row.

Underline under each heading: `qml/SectionHeading.qml` lines 40-47, `Rectangle { objectName: "sectionHeadingRule"; preferredHeight: 1; color: Style.line }`. This is the rule under every heading in every program window (01 S143, shared piece). The gripe's "all underlined" may mean this rule plus the row borders.

Shared-owner warning: `LibraryCard` and its `CardRow` are also used by the Library windows, so a change inside `LibraryCard.qml` changes them too:
- `qml/LibraryOverview.qml` lines 182 and 202 (`LibraryCard` delegate, `LibraryCard.CardRow`).
- `qml/LibraryBindings.qml` lines 153-163 and `qml/LibraryCompare.qml` lines 230-240 use `LibraryCard.CardHeading` / `CardFrame`.
So the change is either (a) a plugin-only component or a flag on `LibraryCard`, or (b) a change to the shared card that also changes the Library. This is a choice for the user (CLAUDE.md: a shared owner fix is preferred, but this changes Library look). `SectionHeading`'s rule is shared by every window; removing it is also a choice for the user.

Tests reading the three sections:
- `test/parity_ui/test_plugins_window.py` reads `pluginName`, `pluginRow_<id>`, `pluginState_<id>`, `libraryButton_*`, `confirm*`, `pluginsList`. It checks text only in the description (line 312: "Offer three keyboard shortcuts…", which is the description line, not a `pluginCan` row) and "1.0.0 · Gremlin-Platforms". No test reads objectNames `pluginCan`, `pluginReads` or `pluginWhere` (grep over test/ found none).
- `test/qml`: no hits for these objectNames.
- `native/crates/app/tests/plugins_qml_guard.rs` lists `LibraryCard`, `SectionHeading`, `LibraryButtons` among shared pieces (lines 80-100). I did not read its full assertions.
- No test checks elide, border or wrap on these rows (grep for `pluginCan|pluginReads|pluginWhere` found no test file).
- `test/parity_ui/test_plugins_window.py` has `has_text` helpers that read item text; a wrapped paragraph would still contain the same text, so a test on text survives a wrap change.

Spec for gripe 2: `claude/plans/2026-12-19-program-plugins/SPEC.md` S4 (line 15) says "The details of the picked plugin say what it can do and which files it reads." It does not name boxes, so the spec wording holds; the box layout is a design choice (the user said examples come later, before any build).

## Summary of what would change (for the gripe batch, not done here)

1. `qml/WindowPlugins.qml` line 490: text "Open" to "Settings" (keep id "open"; objectName stays `libraryButton_open`).
2. `qml/help/plugins.js` lines 38 and 43: **Open** to **Settings**.
3. `SPEC.md` line 15 and `DESIGN.md` line 7: Open to Settings (spec change, record user's 2026-12-19 answer).
4. Gripe 2: new one-box-per-section component or flag, `WindowPlugins.qml` lines 402-456 (three `ColumnLayout`s) and a text-wrapping paragraph (`Label` with `wrapMode: Text.Wrap`, as lines 375/385). Decide: keep `LibraryCard` for the Library (shared) and add a plugin-only component, or change the shared card. Decide also whether the `SectionHeading` underline stays.
5. The empty `CardHeading` that `LibraryCard.qml` always draws when `title` is "" (the three plugin cards never set a title) should go with the change.
6. Tests to check: `test/parity_ui/test_plugins_window.py` (objectNames above stay), `native/crates/app/tests/plugins_qml_guard.rs` (read its assertions before change), and `test/qml` (none found).

Left unread: full `plugins_qml_guard.rs` assertions; `qml/help/plugins.js` lines beyond 46; `docs/plugins/guide.md` beyond the lines grepped.
