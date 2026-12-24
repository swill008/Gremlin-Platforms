page: 16
section: 2
- GATEOPEN (`pf9/gateopen`, 2026-12-24; Spec: 16 S72): `qml/MainWindows.qml` (`openConfigureModule(direction, card, opener)`: the opener owns Module Setup; `_ownedBy`; `_configureModuleSource`), `qml/Main.qml` (forwarder), `qml/WindowBindingFlowEditor.qml` (`openModuleSetup` passes the editor), `test/qml/gremlin_style/tst_module_setup_owner.qml` (2), `test/qml/stand_ins/ModuleSetupStandIn.qml`.

page: 16
section: 11
- `tst_module_setup_owner.qml` (2 cases): Module Setup opened for the editor has the editor as its transientParent; opened with no opener, the main window.
