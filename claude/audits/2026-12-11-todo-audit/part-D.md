# To-do audit 2026-12-11, part D (todo.md lines 427-543, items 81-104)

Agent TODO-D, read-only audit against the code at e9cbcb99. The range also holds item 33 (OSC defaults, line 513), which sits between 91 and 92 in the file; it is audited here too.

### 81 — Exit took ~5 s (Text to Speech engine not released)
Verdict: DONE
Proof: joystick_gremlin.py:395-397 `manager = SingletonMetaclass._instances.get(tts.TTSManager)` / `manager.close()` in shutdown; gremlin/tts.py:119 `def close(self) -> None:`; test test/unit/test_tts_release.py exists.

### 82 — Reset Devices left gremlin_reset_* temp folders
Verdict: DONE
Proof: commit 387e25e7; gremlin/device_reset.py:344 `folder = tempfile.mkdtemp(prefix="gremlin_reset_")` followed in the same function by `shutil.rmtree(folder, ignore_errors=True)` (about line 364).

### 83 — Script keyboard callbacks and input-module claims
Verdict: DONE
Proof: answered by the CARRY check, no change needed. Keys still reach scripts only through the module runtime: gremlin/modules/runtime.py:233 `def _on_key(self, event: Event) -> None:` reads `claims, dest, passthrough = self._gate` (line 236). Line numbers in the old item have moved (was runtime.py:185-196).

### 84 — Input Tester Xbox rows compared pad number with XInput slot
Verdict: DONE
Proof: commit e414d0b3 "Audit fixes F1-F4 ... T1 ..."; gremlin/input_tester_link.py:268 `"xinput": output.xbox_slot(pad) if on else None,` (the real XInput slot is now sent).

### 85 — Can HidHide hide an Xbox pad from XInput
Verdict: DONE
Proof: user answer 2026-10-12; qml/help/tools.js:165 "Xbox controllers that games read through XInput, this program's own Xbox pads included, aren't HID devices. HidHide doesn't hide them."

### 86 — Reset Devices Xbox note showed "can t"
Verdict: STALE
Proof: closed 2026-10-12, never reproduced (off-screen render drew "can't"). The text still has the apostrophe: gremlin/ui/device_reset_model.py:76 `XBOX_NOTE = "Xbox pads can't be restarted live: unplug and plug back in"`. No new report since.

### 87 — Split Axis editor overflowed the pane
Verdict: DONE
Proof: commit 89bb0bbb "Split Axis editor keeps its Add Action selector inside the pane" (action_plugins/split_axis/SplitAxisAction.qml, test/unit/test_editor_widths.py). Note: qml/LabelValueComboBox.qml:36 `Layout.minimumWidth: Style.dp(250)` is unchanged; the fix was made in the Split Axis editor, and test_editor_widths.py DEFAULT_ONLY is now empty (line 106 `DEFAULT_ONLY: tuple[str, ...] = ()`).

### 88 — Logical Device self-target / loop guard
Verdict: DONE
Proof: commit e71023a1; gremlin/logical_loop.py:33 `MAX_HOPS = 8`.

### 89 — Loop guard missed slow macro self-loops
Verdict: DONE
Proof: commit e414d0b3 "Audit fixes F1-F4 ... L1 ..."; gremlin/logical_loop.py:10-11 docstring "a chain holds at most MAX_HOPS sends" (the chain is carried per event, not timed).

### 90 — Loaded self-targeting Map to Logical Device showed empty picker
Verdict: DONE
Proof: commit e414d0b3 (AD10, same audit batch as 89; item text names AD10 and F2-LDPICK). Not re-run in a live picker; the commit is the proof.

### 91 — One shared page base for the four list pages
Verdict: DONE
Proof: commit e2267c9b "List pages share three building blocks (to-do 91, Method B) ..."; qml/PageAppearance.qml exists; guard test test/unit/test_list_pages_alike.py exists. Method A (qml/ControlPage.qml) was not chosen and does not exist, as intended. The long Method A record in the item can be dropped.

### 33 — OSC default ports, per-input settings, import types
Verdict: DONE
Proof: built in the 2026-10-09/10 OSC batches (program-map 09). gremlin/osc.py:46 `DEFAULT_PORT = 8001` (input 8001, as decided in D-09-OSC-FAULTS). Item is out of numeric order in the file; the lead may drop it.

### 92 — Hardware Hide opening blocks the window ~0.5 s
Verdict: USER
Proof: WON'T FIX by the user 2026-10-10; still recorded in claude/program-map/02-devices-input.md:544 as gap H1 "WON'T FIX (user 2026-10-10 ...)". Code unchanged: qml/DialogHardwareHide.qml:457 `visible: _hh.deviceCount === 0` (no Loading state).
New item:
92. PARKED (checked 2026-12-11) Opening Hardware Hide blocks the window for about 0.5 s while it reads the devices.
    Moving the read onto a gremlin.threads worker would need a "Loading..." state in qml/DialogHardwareHide.qml, a generation guard for quick clicks, a spec statement and test waits on deviceCount.
    The same entry is gap H1 on program-map page 02.
    Kept: the user's choice, WON'T FIX (user 2026-10-10: record it only). The lead may instead remove it, since the program map already holds it.

### 93 — Open action editor doesn't re-check its red warning
Verdict: DONE
Proof: commit a0584ac3 "Every red ⚠ stays current from one notice; LD events program-made; Script row fits" and b96fab67 "⚠ refresh is not an action edit ...".

### 94 — Map to Logical Device events not marked synthetic
Verdict: DONE
Proof: commit a0584ac3 ("LD events program-made"); action_plugins/map_to_logical_device/__init__.py:158 and :202 `synthetic=True,`.

### 95 — Condition editor vJoy target red warning
Verdict: DONE
Proof: checked 2026-10-11 (COND-95) and covered by the one-notice fix in a0584ac3; the Script-row issue it found became item 98.

### 96 — Map to vJoy / Map to Logical Device cut at minimum pane width
Verdict: DONE
Proof: the item asked to remove the two tags from DEFAULT_ONLY when fixed; test/unit/test_editor_widths.py:106 `DEFAULT_ONLY: tuple[str, ...] = ()` is now empty.

### 97 — Audit of screens listening to raw signals
Verdict: DONE
Proof: the audit ran and produced items 100-103, all built in commit 07b8d891 "Owners announce shared facts: bindings, device names, module files, Logical Device".

### 98 — Script settings warning box 4 px past the window edge
Verdict: DONE
Proof: commit a0584ac3 ("Script row fits"); test/unit/test_vjoy_picker_cant_send_places.py:391 `def test_the_box_is_not_cut(shown: dict, place: str)` has no xfail mark any more (Grep for "xfail" in the file finds nothing).

### 99 — Order-dependent test_config / test_startup_settings_kept failure
Verdict: DONE
Proof: commit e84790ac "Remove the old device tab row ... timer tests immune to load"; item says re-verified in batch M (ORDER-B). No recurrence found; not re-run here.

### 100 — "Driven by" goes stale
Verdict: DONE
Proof: commit 07b8d891; gremlin/signal.py:56 `bindingsChanged = QtCore.Signal()`.

### 101 — Logical Device names not followed by some views
Verdict: DONE
Proof: commit 07b8d891 ("... Logical Device").

### 102 — Device rename not followed
Verdict: DONE
Proof: commit 07b8d891; gremlin/signal.py:60 `deviceNamesChanged = QtCore.Signal()`; follow-up 4ada874f "... vJoy Viewer shows renamed devices".

### 103 — Home output cards keep a stale claim copy
Verdict: DONE
Proof: commit 07b8d891 ("... module files ...").

### 104 — Device Library Swap autosave failed on long paths
Verdict: DONE
Proof: test/unit/test_library_long_path.py exists; gremlin/modules/module_file.py:91-97 writes in extended-length form `return Path("\\\\?\\" + text)`; gremlin/device_library.py:1547 comment 'An autosave's file is "Autosave <time>"'.

## Counts
DONE 21 (81-85, 87-91, 33, 93-104), STALE 1 (86), USER 1 (92), VALID 0, UNPROVEN 0.
