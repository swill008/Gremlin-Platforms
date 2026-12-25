# The PC lead's design for RENAME + SAVE-IN-EDITOR (2026-12-25, verbatim)

1. ONE OWNER OF NAMES = HeldLayouts' waiting names (core/src/held_layouts.rs: set_pending_name :332, friendly_name_for :370, save_pending :418). Every rename goes through it, and every view reads names through it (waiting name, else the file's claim "friendly" name, else the system name).
   a. Device Bindings already does: qml/DeviceBindingsPage.qml:771 -> ui/src/binding_pages/control_layout/edit.rs:86 -> hardware_layout.rs:578 set_user_label. The Keyboard page is the same.
   b. MODULE SETUP JOINS IT:
      - qml/DialogConfigureModule.qml:793 setFriendly -> ui/src/driver_input_window.rs:747 set_friendly must write through the owner, not its own copy. Keep the window's Undo working, via the owner.
      - When it opens it must show waiting names too. Today it reads only the file (ui/src/module_model/driver_input.rs:214-222; driver_input_window.rs:120 friendly_of).
      - A Module Setup save must NEVER drop waiting names. Today held_layouts.rs:529-557 drops them with "The layout changed elsewhere...". Its save writes that device's names through the owner along with its own settings.
   c. THE MAP:
      - Rename… and Clear Name (Clear only when renamed) on a control box in qml/FlowCanvasMenu.qml (ability-based rows) and on a control row in FlowSetupMenu.qml.
      - Use the same rename editor Device Bindings uses. One Undo step on the profile's list.
      - Declared control-API actions flowEditor.control.rename / flowEditor.control.clearName.
      - The box title is the custom name when renamed, with the small line "<system name> · <device>"; otherwise the system name as now. Chips show the title.
      - The map, Device Bindings, Keyboard and Module Setup all update at once.
      - The PC's set-aside WIP built on this same waiting path is in review/rename_wip/ (rename_wip.patch, control_names.rs, tests_control_names.rs); reuse what fits.
2. SAVE IN THE EDITOR:
   - File › Save Profile (Ctrl+S, if free in the editor) in qml/FlowMenuBar.qml runs the program's EXISTING save action (the main window's File › Save Profile). It saves everything, renames included.
   - Closing the Binding Flow Editor with unsaved work (WindowBindingFlowEditor.qml:168 hasUnsavedWork) shows the program's EXISTING unsaved-changes dialog component, with its buttons and styling.
   - Closing never loses changes: they stay in the open profile. So if the existing dialog's discard button would revert the profile, word or wire it to fit, and list the exact words for the user's words round.
3. TESTS: these fail on the old code:
   - a map rename shows at once in Device Bindings' and Module Setup's data;
   - a Module Setup rename shows at once on the map;
   - a Module Setup save keeps the waiting names;
   - Undo restores the old name;
   - Save Profile from the editor writes the names to the module file;
   - the close dialog appears only with unsaved work.
   Update the tests (and the hardware_layout/keyboard_layout golden.json files, if touched) that pin the old drop.
4. SPEC: decisions on pages 16, 05 and 03 quoting the user's words. Close gap G-16-LG17-RENAME.
5. Build and test on the VM: fmt, clippy, the core/ui/app suites, the guards, QML and the behaviour tests for the touched paths. Report start/end clock, head, test counts, every new on-screen sentence, and anything that couldn't be done.
Budget: about 45-65 min (rough guess). Never push; no installs on the user's PC.
