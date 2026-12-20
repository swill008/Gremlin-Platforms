# vJoy Viewer batch (to-do 211 VIEWER-COMPLAINT): contract

Approved by the user 2026-12-20 ("approved as recommended"). Decisions and pictures:
`claude/audits/2026-12-20-vjoy-viewer-complaint/README.md` and `mockups/`. Spec:
written first by VSPEC on branch vw/spec (refs in its commit). Base: plugins/base
e97531079 + vw/spec. Each agent works in `E:\RustBuild\wt\vw-<name>` on branch
`vw/<name>`. Agents don't run cargo (Rust builds go in batches).

## Owners (one owner per file)

| Agent | Owns |
|---|---|
| RUNTIME | `native/crates/actions/src/change_mode.rs`, `native/crates/core/src/wiring.rs`, `native/crates/app/src/main_run.rs`, `native/crates/app/src/test_mode/main_run.rs`, `native/crates/app/src/osc_feedback.rs` (only if the signature change reaches it), the new mode notice owner `native/crates/core/src/mode_notice.rs` |
| VIEWER | `native/crates/core/src/module_pairing.rs`, `native/crates/app/src/viewer_owners.rs`, `native/crates/ui/src/backends/viewer.rs`, `native/crates/ui/src/input_viewer_window.rs` (and its folder except `claimed.rs`), `qml/InputViewerCard.qml`, `qml/DialogInputViewer.qml` |
| QUICKTAP | `native/crates/core/src/modules.rs` (the `vjoy_state` neighbourhood and the output write path that marks presses), the vJoy writer in `native/crates/drivers` if the mark must live there |
| PILL | new `qml/ModeBadge.qml`, `qml/Main.qml` (Mode box only), `qml/DialogDeviceMappingEditor.qml`, `qml/XboxPadCard.qml` / the Xbox Output View file if it is separate from OutputModuleView.qml, the ui backend property that exposes the mode notice to QML |
| OUTPUTVIEW | `qml/OutputModuleView.qml`, `native/crates/ui/src/input_viewer_window/claimed.rs`, the core count `bound_unclaimed` (new fn in `native/crates/core/src/module_pairing.rs` is VIEWER's file, so put it in new `native/crates/core/src/bound_unclaimed.rs`) |
| HOMECARD | `qml/StatusCard.qml`, `qml/StatusPage.qml` (vJoy card only), its backend rows |
| AUTOMAP | `native/crates/core/src/auto_mapping.rs`, `native/crates/ui/src/backends/auto_mapping.rs`, `qml/DialogAutoMappingTool.qml`, `native/crates/core/src/history.rs`, `native/crates/core/src/history_profile.rs`, `qml/DialogHistory.qml` |
| DIAG | `native/crates/app/src/diag_source.rs`, the diagnostics writer it calls |

A file not listed: ask the lead before editing. `qml/help/*`, the program map and
Help are the lead's after the merge.

## Shared names

**Mode-change record (RUNTIME makes, everyone reads):**

```rust
// native/crates/core/src/mode_notice.rs
pub struct ModeChange {
    pub mode: String,              // new mode
    pub previous: String,          // mode before
    pub held: bool,                // true while a Temporary change holds it
    pub cause: Option<ModeCause>,  // None: Run start, script, temporary release
    pub at_ms: u64,                // gremlin.clock time of the change
}
pub enum ModeCause {
    Input { device: String, input: String, action_label: Option<String> }, // label only if renamed
    Script,
    ModeList,
}
```

- `wiring.rs` `mode_changes: Vec<ModeChange>`, `drain_mode_changes() -> Vec<ModeChange>`.
- `main_run.rs` calls `on_mode_changed(&ModeChange)`; no pill at Run start (`previous`
  empty or a start flag, RUNTIME decides and documents it here).
- QML sees one shared object (PILL's backend property) with
  `modeName`, `held`, `pillText` ("Run → Extra · Boost (EVO R Button 5)"), `pillShown`
  (true for about 1.5 s after a change). Cause text: renamed action label, else
  "<device> <input>"; "script"; "Mode list".
- Hot path: `wiring.rs` runs on the input thread. No allocation-heavy work there
  beyond building the record; tests cover it, plus two temporary switches held and
  released out of order (`change_mode.rs` test
  `a_temporary_release_leaves_a_mode_changed_meanwhile`).

**Mode-change record as built (RUNTIME, 2026-12-20):**

- `gremlin_core::mode_notice`: `ModeChange`, `ModeCause` as above, plus pure text functions
  `header_text(mode: Option<&str>, held) -> String` ("Mode: Extra", "Mode: Extra (held)",
  "Not running" for None), `pill_text(&ModeChange) -> Option<String>`
  ("Run → Extra · Boost (EVO R Button 5)"; None = no pill), `cause_text`, `renamed_label`,
  `input_word`, `now_ms`.
- Causes: a Change Mode action gives `Input { device, input, action_label }` for every
  change type, the press and a Temporary release alike (label only when not empty and not
  "Change Mode"); a script gives `Script`; the Mode box during a Run gives `ModeList`
  (`Wiring::apply_with_cause`). The cause travels as `Request::Cause(ModeCause)`, pushed by
  Change Mode just before its mode request; a mode request a binding makes with no cause
  before it is counted as a script's.
- **No pill at Run start:** the Run-start record has `previous` empty and `cause` None;
  Stop's record (a temporary mode ending) and the Mode box's pick while stopped have cause
  None. `pill_text` gives None whenever `cause` is None or `previous` is empty.
- `held` = the mode the program is in (top of the mode stack) is a temporary one. A Switch
  made while a Temporary button is down is not held; two temporaries released out of order
  leave the first temporary mode on top, still held (tests in `change_mode.rs`).
- App: `RunEvents::on_mode_changed(&ModeChange)`; `main_run.rs` keeps the window call
  `on_mode_changed [name]` and, with the `qt` feature, calls
  `gremlin_ui::mode_notice_model::publish(mode, held, pill_text or "")`, and
  `set_running(ok)` / `set_running(false)` from `on_run_started` / `on_run_stopped`.

**Badge (PILL makes):** `ModeBadge { notice: <the shared object> }` shows "Mode: <name>",
"(held)", and the pill. VIEWER puts it in each card header; OUTPUTVIEW in the
Output View header.

**Viewer rows (VIEWER):** `PairRow` gains `out_kind` (axis, button, hat, mode) and
`out_vjoy` (vJoy number), and a per-mode target list. Rows follow the active mode
(parent-mode inheritance); a row with no target in the active mode is kept, dimmed
"— in <mode>". Axis short names from `dest_text.rs`.

**Quick tap (QUICKTAP makes, VIEWER calls):**
`OutputModule::vjoy_taps(vjoy_id: u32) -> Vec<(Kind, u32)>`: buttons and hat
directions pressed since the last call for that vJoy, cleared by the call. The
viewer's 50 ms poll (`pair_poll_vjoy`) lights those for the 100 ms hold. The viewer
reaches it only through the output module (layer rule).

**Bound but not claimed (OUTPUTVIEW makes, HOMECARD reads):**
`bound_unclaimed(profile, vjoy_guid, claim) -> Vec<Unclaimed { kind, index, sent_by: Vec<String> }>`
in `native/crates/core/src/bound_unclaimed.rs`; `sent_by` names the sending
bindings for the tooltip. Claim goes through the existing claim merge (03 S120),
one History entry. HOMECARD's states: red "⚠ n outputs used but not claimed · Claim",
red "⚠ No output module, not sent · Set up", grey "No output module yet".

**Auto Mapping (AUTOMAP):** lists every vJoy device; one with no module reads
"vJoy n (no output module)" and generating onto it makes the module first. One run =
one Undo step + one History group entry "Auto Mapping Tool: made N actions in <mode>"
whose Restore to before puts back every input and the claims it added.

**Diagnostics (DIAG):** Save Diagnostics adds every device's `module.json` (no
pictures, no maps).

## Tests

Each agent: tests that fail on the old code (say why in the report), Rust tests next
to the code, a window test under `test/parity_ui/` for each QML change. End-to-end on
a copy of the person's exports in a test home: after the batch build (lead).

## Added 2026-12-20 10:40 (spec 6694c2815 + picture 20)

| Agent | Owns |
|---|---|
| OUTPUTVIEW (also) | Button style removal (03 S160): `qml/OutputModuleView.qml`, `native/crates/ui/src/module_window.rs` (the `buttonStyle` default), `native/crates/core/src/device_pack.rs` and `device_pack/describe.rs` (the "Button style" entry) |
| DIAGCOLLECT (replaces DIAG) | `native/crates/os_win/src/diagnostics.rs` (+ folder), `native/crates/app/src/diag_source.rs`: the parts (01 S132, S212) |
| DIAGDIALOG | `qml/DialogSaveDiagnostics.qml`, `native/crates/ui/src/diagnostics_window.rs` (+ folder), `native/crates/ui/src/diagnostics_model.rs`: the dialog of picture 20 and the trace countdown (S213) |

**Diagnostics parts (DIAGCOLLECT makes, DIAGDIALOG shows):** one list, declared once,
in `diagnostics.rs`: `pub struct DiagPart { id: &'static str, label: &'static str, ticked: bool }`
with ids `logs`, `settings`, `devices`, `modules`, `exports`, `history`, `vjoy_report`,
`screenshots`, `profile` (labels as picture 20; `screenshots` and `profile` unticked).
`part_sizes(&Source) -> Vec<(id, bytes)>` (screenshots an estimate) and
`write_zip(&Source, ticked: &[&str], path) -> Result<PathBuf, String>`. Module files at
`modules/<device folder>/module.json`; exports through the existing Device Pack export
code (read only, no new export format); window screenshots through the program's own
window screenshot code, on the main thread; `<user>` replacement for every path.
A guard test fails when a part is added without a label. The dialog's trace tick turns
tracing on for the Trace tab's ticked devices (or all), counts down N minutes, then
saves; Close during the countdown stops it and leaves tracing as it was.
