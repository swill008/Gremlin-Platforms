# Wording for "catch an input" in Joystick Gremlin and GremlinEx

Research date 2026-12-19, read-only, via `gh api` on GitHub. Refs used:
- JG R13 = tag `Release_13` (old Qt-widgets program; the later tags Release_13.1/13.2/13.3 and v13.1 were not read).
- JG develop = WhiteMagic/JoystickGremlin branch `develop`, commit c479d342c2ed (QML program).
- GremlinEx = muchimi/JoystickGremlinEx branch `develop`, commit ac95977e4eb5 (no release tag read).

## Table

| Version | Start word (button) | Waiting prompt | Cancel / abort | Caught |
|---|---|---|---|---|
| JG R13 | "Add Key" (keyboard list); swap-devices button shows "Assigned to: <guid> - <name>"; map-to-keyboard "Record keys". No joystick start button found. | "Please press the desired {Axis, Button, Hat, Key}." | "Hold ESC for one second to abort." (no cancel button) | Overlay closes, callback gets the input. No text shown. |
| JG develop (QML) | Default text "Record Inputs"; per use "Add Key", "Record keys", "Record input", or the bound value's label | "Waiting for user input. Hold ESC to abort." | "Hold ESC to abort." (popup has no button; ESC held 1000 ms) | Popup shows the live `currentInput` text; the button then shows the bound value (e.g. key combination). |
| GremlinEx | "Listen" (label), tooltip "Listen for input"; also "Choose input…" | "Please press the desired {Axis, Button, Hat, Key/Mouse}."; multi-key: "Multi-Key/Mouse Listen Mode" and "waiting for input..." | "Press ESC and hold for one second to abort."; multi-key mode has "Ok" and "Cancel" buttons, text "Press Ok to accept, Cancel to quit." | Closes and fires `item_selected`; multi-key mode shows the pressed keys in a keys widget. Joystick selection dialogs say "Select Joystick Input" / "Select Momentary Input". |

## Details

### JG R13 (`Release_13`)
- `gremlin/ui/common.py:970` class `InputListenerWidget`, docstring "Widget overlaying the main gui while waiting for the user".
- `gremlin/ui/common.py:1010-1014`: label `"<center>Please press the desired {}."` then `"Hold ESC for one second to abort.</center>"`. The `{}` is filled by `_valid_event_types_string` (`common.py:1138-1153`): "Axis", "Button", "Hat", "Key", joined by ", ".
- `common.py:1005` abort timer `threading.Timer(1.0, self.close)`. ESC handling `common.py:~1120-1150`.
- `gremlin/ui/device_tab.py:490`: `NoKeyboardPushButton("Add Key")`, calls `_record_keyboard_key_cb` (`device_tab.py:550`, "Asks the user to press the key they wish to add bindings for").
- `gremlin/ui/dialogs.py:1103-1105`: swap-devices button text `"Assigned to: {} - {}"`; click calls `_request_user_input` (`dialogs.py:1148`, "Prompts the user for the input to bind to this item"). Window title "Swap Devices" (`dialogs.py:1074`).
- `action_plugins/map_to_keyboard/__init__.py:46`: `QPushButton("Record keys")`; docstring line 75 "Prompts the user to press the desired key combination."
- `dialogs.py:591`: `QPushButton("Select")` is a list-picker button, not input capture.
- Inside `InputListenerWidget` there is no title bar (frameless) and no cancel button.

### JG develop (QML)
- `style/qml/Kobold/Controls/InputCaptureButton.qml:13` comment "UI element triggering the recording of user inputs".
- `:37` `text: "Record Inputs"` (default); `:50` click opens the popup.
- `:187` `text: "Waiting for user input. Hold ESC to abort."`; `:190` second label `control._listener.currentInput` (live caught input).
- No cancel button; popup has `closePolicy: Popup.NoAutoClose` (`:174`).
- `gremlin/ui/util.py:48` class `InputListenerModel`; `:69-72` abort timer 1000 ms; `:195-200` ESC held starts it; `:123-126` abort emits `listeningTerminated([])`; `:275` property `currentInput`.
- Per-use button texts: `style/qml/Kobold/Views/KeyboardInputList.qml:79` "Add Key"; `action_plugins/map_to_keyboard/MapToKeyboardAction.qml:34-35` key combination, else "Record keys"; `action_plugins/macro/MacroAction.qml:260,299,372` bound label, else "Record input"; `ScriptConfiguration.qml:138,289` the value's label.
- The button icon is named "assign" (`InputCaptureButton.qml:67`).

### GremlinEx (`gremlin/ui/ui_common.py` on develop)
- `:2359-2361` `Buttons.getListenWidget(label="Listen", tooltip="Listen for input")` with a listen icon; used at `:16421` and `:16634` (joystick input selectors) and `gremlin/ui/joystick_device.py:205` (`getEditWidget(label="Listen", ...)`).
- `:2493-2495` `getCancelWidget(label="Cancel")`; `:2340-2342` `getGrabWidget` tooltip "Grab Value"; `:2624` `getRecordWidget` tooltip "Record" (icon button, used for recording, not input catching).
- `:4771` `InputListenerWidget` docstring "Widget overlaying the main gui while waiting for the user to press a key or a joystick button - input listener".
- `:4846` "Multi-Key/Mouse Listen Mode"; `:4851` "waiting for input..."; `:4868` "Press Ok to accept, Cancel to quit."; `:4870` "Please press the desired {types}. Press ESC [and hold for one second] to abort."; `:4875` button "Choose input…" with tooltip "Select a joystick device and input from a list."
- `_valid_event_types_string` `:5250-5265`: "Axis", "Button", "Hat", "Key/Mouse".
- `:5030` dialog title "Select Momentary Input" / "Select Joystick Input"; `:5039` status "Choose an input available for this mapping."; `:16618` window title "Select Joystick Input"; Ok/Cancel buttons at `:16636-16639`.
- `:5204` `key_widget.setKeys(self.selection)` shows caught keys in multi-key mode.

## Not confirmed
- `gh search code` hit its rate limit (10 per minute) midway; later searches were replaced by reading the repo tree and fetching files. The develop (JG) and GremlinEx file scan covered `gremlin/ui/*.py` and all `.qml` for JG; for GremlinEx only ui_common, ui_gremlin, keyboard_device, joystick_device, keyboard_input, dialogs, device_remap, virtual_button, mapping_search, momentary_input and midi_device were fetched. Other GremlinEx files (plugins, obs_overlay, streamdeck, osc_device) may use other words; not checked.
- Exact line numbers for the R13 ESC handling (`~1120-1150`) and abort timer (`1005`) are approximate; the other numbers were read directly.
- Release_13.1-13.3 and v13.1 not diffed against Release_13; wording may differ.
- Whether JG develop's "Hold ESC" has any visible countdown: not found.
- GremlinEx: what is displayed once a joystick input is caught (beyond closing the overlay) was not traced; only the multi-key keys widget was confirmed.
- No program was run; nothing visual was seen.
