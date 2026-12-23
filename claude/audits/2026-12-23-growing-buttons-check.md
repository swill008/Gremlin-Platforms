# Check: buttons and drop-downs whose text grows (2026-12-23)

Asked by the user after T25 (the Trace tab's Points button) in the feature tour list (2026-12-23-feature-tour-list.md): "check the other buttons to see if they also have the issue".
How: a read-only workflow (06:36-06:41). FIND-QML swept qml/ and theme/ for controls whose text is built from a list or a user-chosen name, and FIND-RUST swept native/crates/ui/src and app/src for joined text shown on controls. A verifier for each read every candidate's code and decided whether its text grows with nothing limiting it, and whether the window's minimum width follows it. Nothing was clicked live.

Result: only the Points button (T25) is built from a joined list, and only it makes its window grow. Four other places grow with a long user name, with nothing limiting them, but their windows do not grow. Nothing else was found in Rust.

| Verdict | Window grows | Window | Control | File | Worst case |
|---|---|---|---|---|---|
| grows without limit | yes | Live Log Reader, Trace tab | Button _pointsButton (Points menu) | `qml/LiveLogTrace.qml:291` | Points: RAW · WIRING · OUTPUT · BLOCKED · EVENT · ... (18 of 19 point names joined with ' · ') ▾; 'All' only when all 19 are ticked |
| grows without limit | no | Device Library, Active page | RadioButton replace edits | `qml/LibraryPageActive.qml:153` | 'Replace “<very long title>” with my edits' on one line; it overflows or clips the page, not the window |
| grows without limit | no | Sensitivity bottom bar | Button sensitivityRemove | `qml/SensitivityBottomBar.qml:45` | 'Remove from <long user axis name>' as one line; it squeezes the note and spacer and can overflow |
| grows without limit | no | Sensitivity header | Label sensitivityAxisName (not a button) | `qml/SensitivityHeader.qml:25` | A long user axis name; the summary is capped by ElideRight |
| grows without limit | no | Device Library, Before page | ComboBox libraryBeforeOutput:<name> | `qml/LibraryBefore.qml:149` | A long output name plus ' (not on this PC)' sets the combo width; it overflows the pane |
| bounded | no | Screen Saver Mode wake rows | Label ssmWakeName + ssmWakeKinds | `qml/WindowScreenSaverMode.qml:1208` | Name elided in the middle; kinds is a short fixed-vocabulary string plus 'not connected' |
| bounded | no | Device Library, Copy page | ComboBox libraryCopyTo | `qml/LibraryPageCopy.qml:234` | Long stick label, cut by the default ComboBox text elide |
| bounded | no | Device Library, Swap page | ComboBox librarySwapOther | `qml/LibraryPageSwap.qml:136` | Long stick label, cut at the page width |
| bounded | no | Device Library, Import page | ComboBox libraryPageStick | `qml/LibraryPageImport.qml:163` | Long stick label, cut at the page width |
| bounded | no | Device Library, Save page | ComboBox libraryPageProfile | `qml/LibraryPageSave.qml:195` | Long profile name, cut at the page width |
| bounded | no | Device Library, Compare view | ComboBox libraryCompareWith | `qml/LibraryCompare.qml:153` | Fixed 300 dp wide; long title cut |
| bounded | no | Device Pack import page | ComboBox packImportDevice | `qml/DevicePackImportPage.qml:144` | Long device name, cut at the page width |
| bounded | unknown | OSC feedback editor | FieldPicker ComboBox x3 | `qml/OscFeedbackEditor.qml:136` | Long control, OSC input or action name, cut at the field width |
| bounded | unknown | Script configuration | TooltipComboBox OSC input | `qml/ScriptConfiguration.qml:210` | Long OSC input name, cut at the field width |
| bounded | no | Manage Modes dialog | ComboBox _parentMode | `qml/DialogManageModes.qml:374` | Long mode name; the combo stays 200 dp wide |
| bounded | unknown | Main window mode bar | TooltipComboBox mode picker | `qml/MainModeBar.qml:61` | Long mode name; capped by _modeListWidth |
| bounded | unknown | Main window device title | Label _configTitle | `qml/MainPageTitle.qml:102` | Long device name, elided on the right |
| bounded | no | Device Library button bar | Button libraryButton_<id> | `qml/LibraryButtons.qml:91` | First slot capped by _bar._firstRoom; tooltip when cut |
| bounded | unknown | Input Tester, Logs view | TesterCombo logPicker | `qml/tester/LogsView.qml:76` | Long log label, cut at 270 dp |
| bounded | no | Device Library, Output page | ComboBox libraryOutputTo_<n> | `qml/LibraryPageOutput.qml:162` | 'vJoy 16' at 150 dp |
| bounded | unknown | Search window nothing-found hints | Button searchFix:<action> in a Flow | `qml/DialogSearch.qml:953` | A short hint sentence; the Flow wraps rows |
| not a list | unknown | Appearance panel | Button copyAppearanceFrom | `qml/ListAppearancePanel.qml:696` | 'Copy from\ndevice…' (literal) |
| not a list | unknown | Live Log Reader tab bar | TabButtons Trace, Input Monitor, Debug, Config | `qml/DialogLiveLog.qml:547` | 'Input Monitor ●' (short, fixed) |
| not a list | no | Live Log Reader, Trace tab | ComboBox traceShow | `qml/LiveLogTrace.qml:278` | 'Warnings' |
| not a list | no | Live Log Reader, Debug tab | ComboBox liveLogFile and liveLogLevel | `qml/DialogLiveLog.qml:627` | Longest fixed log source name |
| not a list | unknown | OSC add dialog | ComboBox oscAcceleration | `qml/OscAddDialog.qml:90` | 'Differs' or a fixed label |
| not a list | unknown | Help window | Button viewChapterOnly | `qml/DialogHelp.qml:619` | 'Only <longest Help chapter title>' |
| not a list | unknown | Options, voice settings | downloadText | `qml/OptionVoiceSettings.qml:249` | A download status line |

## Evidence for the ones that grow

- **Live Log Reader, Trace tab, Button _pointsButton (Points menu)** (`qml/LiveLogTrace.qml:291`): LiveLogTrace.qml:287-292: plain Button, text bound to view.pointsText, no elide, no Layout.maximumWidth/preferredWidth, no fixed width. trace_window.rs:818-826 points_text() returns self.points().join(" · ") for any partial selection. Window growth: LiveLogTrace.qml:224 neededWidth = _bar.implicitWidth - _find.implicitWidth + findRoom, and _bar (line 227 RowLayout) contains the Points button, so its implicit width feeds neededWidth; DialogLiveLog.qml:37 minimumWidth = Style.fitWidth(max(dp(720), _traceTab.neededWidth + dp(24)), Screen) so the window's minimum width follows it (capped only by the screen via fitWidth). Other bar controls are bounded: Show ComboBox uses WidestText, Options/Clear View/Show Trace File are literals, traceSince label (line 256-261) is sinceText, not list-driven (not examined further), checkbox/switch texts are literals or two fixed states.
- **Device Library, Active page, RadioButton replace edits** (`qml/LibraryPageActive.qml:153`): LibraryPageActive.qml:153 text has the user title, no elide or wrap. Page is in a ScrollView with contentWidth: availableWidth (line 104), and WindowDeviceLibrary.qml:32 minimumWidth is a fixed dp 860, so the window does not follow.
- **Sensitivity bottom bar, Button sensitivityRemove** (`qml/SensitivityBottomBar.qml:45`): SensitivityBottomBar.qml:45 text from win._axisName; no elide, maximumWidth or fixed width (lines 40-47). SensitivityWindow.qml:55 minimumWidth = Style.fitWidth(_fitWidth); _fitWidth (line 659) is built from fixed dp values (chart, table, margins) and does not include the bottom bar, so the window does not follow.
- **Sensitivity header, Label sensitivityAxisName (not a button)** (`qml/SensitivityHeader.qml:25`): Candidate notes the axis name Label has no elide. It is a Label, not a button, and SensitivityWindow._fitWidth ignores the header (SensitivityWindow.qml:659-661). I did not re-read SensitivityHeader.qml; the cap claim is from the candidate.
- **Device Library, Before page, ComboBox libraryBeforeOutput:<name>** (`qml/LibraryBefore.qml:149`): LibraryBefore.qml:147-152 sits in a RowLayout with no fillWidth, maximumWidth or WidestText policy, so it sizes to its content. Window minimum is fixed (WindowDeviceLibrary.qml:32), and the page uses contentWidth: availableWidth.

## Shown on test copies (06:44-06:46)

Two agents each started one off-screen test copy with a copy of the backup data and gave the names long values. Highlighted pictures are in 2026-12-23-growing-pictures/, drawn with highlight.py.

- Device Library Make Active, "Replace “<title>” with my edits": **confirmed**. A configuration name is cut at 40 characters (10 S73), and that is still enough for the text to run past the window's edge at 760 px.
- Device Library "Send them to" drop-down: **false alarm**. Output names are only "vJoy N" or "Xbox N" (core/src/library_copy.rs `output_uses`), so it stays 120 px.
- Sensitivity "Remove from <axis name>": **confirmed**. With a 57-character name it is 480 px wide, and the note keeps 245 px.
- Sensitivity axis name: **confirmed, and worse than the code check said**. It runs past the edge, pushes the summary entirely outside the window, and cuts the Curve rows on the right.
