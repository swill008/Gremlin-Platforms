# action_plugins

One folder per action, holding only its editor QML (and the QML/JS/SVG pieces only that
editor uses). There is no Python here.

- **The action itself** is Rust in `native/crates/actions/src/<name>.rs`: its data, XML
  reading and writing, the "is it set up correctly" feedback, and the functor that runs when
  an input arrives. A new action that names something outside itself (sticks, outputs, modes,
  files) is added to `native/crates/core/src/pack_refs.rs` (see "One owner per question" in
  the top-level `AGENTS.md`).
- **The editor model** is a cxx-qt object in `native/crates/ui/src/action_editor_models.rs`;
  it exposes the action's values and the operations a user needs to the editor QML.
- **The editor QML** is `<Name>Action.qml` in this folder. It follows the QML rules in the
  top-level `AGENTS.md` (no business logic, `_`-prefixed ids) and uses the shared pieces in
  `qml/` and `theme/`.
- **Shipping:** `tools/package_native.py` copies this folder into the program folder as
  loose QML.
