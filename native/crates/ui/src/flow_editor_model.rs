// SPDX-License-Identifier: GPL-3.0-only

//! `FlowEditor`: the Binding Flow Editor's Qt object (3.10, 2.1; `FlowEditor {}` in
//! `qml/WindowBindingFlowEditor.qml`, `import Gremlin.Backend`). A thin shell: every rule is
//! [`crate::flow_editor_window::FlowEditor`]'s, the program is the installed
//! [`crate::backends::flow_editor::FlowEditorEnv`].
//!
//! While the object lives it follows the program's notices (16 S87; 05 S29, S30) and has one
//! Run observer added for the lights (06 S202); both are handed to this thread through
//! `qt_thread().queue` and never wait for it. Dropping the object removes both and closes an
//! open settings dialog as Cancel does.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, title, READ = get_title, NOTIFY = changed)]
        #[qproperty(QString, chart_json, READ = get_chart_json, NOTIFY = changed)]
        #[qproperty(QString, selection_json, READ = get_selection_json, NOTIFY = changed)]
        #[qproperty(QString, setup_json, READ = get_setup_json, NOTIFY = changed)]
        #[qproperty(QString, library_json, READ = get_library_json, NOTIFY = changed)]
        #[qproperty(QString, status_json, READ = get_status_json, NOTIFY = view_changed)]
        #[qproperty(QString, lights_json, READ = get_lights_json, NOTIFY = lights_changed)]
        #[qproperty(QString, found_json, READ = get_found_json, NOTIFY = found)]
        #[qproperty(QString, refusal, READ = get_refusal, NOTIFY = changed)]
        #[qproperty(bool, running, READ = get_running, NOTIFY = changed)]
        #[qproperty(bool, paused, READ = get_paused, NOTIFY = changed)]
        #[qproperty(bool, settings_open, READ = get_settings_open, NOTIFY = changed)]
        #[qproperty(bool, can_undo, READ = get_can_undo, NOTIFY = changed)]
        #[qproperty(bool, can_redo, READ = get_can_redo, NOTIFY = changed)]
        #[qproperty(bool, follow_presses, READ = get_follow_presses, NOTIFY = changed)]
        #[qproperty(bool, fade_highlights, READ = get_fade_highlights, NOTIFY = changed)]
        #[qproperty(QString, mode_focus, READ = get_mode_focus, NOTIFY = changed)]
        #[qproperty(QString, undo_text, READ = get_undo_text, NOTIFY = changed)]
        #[qproperty(QString, redo_text, READ = get_redo_text, NOTIFY = changed)]
        #[qproperty(i32, zoom_percent, READ = get_zoom_percent, NOTIFY = view_changed)]
        #[qproperty(QString, save_flow_reason, READ = get_save_flow_reason, NOTIFY = changed)]
        #[qproperty(bool, value_editing, READ = get_value_editing, NOTIFY = changed)]
        // G10, question 68: the editor's Options menu settings by key (`text_sizes.rs`).
        #[qproperty(QString, options_json, READ = get_options_json, NOTIFY = changed)]
        // Leaders (to-do 272 L13): Copy Format holds a format, so Paste Format is offered.
        #[qproperty(bool, leader_format_held, READ = get_leader_format_held, NOTIFY = changed)]
        #[qproperty(QString, clipboard_json, READ = get_clipboard_json, NOTIFY = changed)]
        // The View dropdown (LG18; `flow_editor_window/views.rs`).
        #[qproperty(QString, views_json, READ = get_views_json, NOTIFY = changed)]
        type FlowEditor = super::FlowEditorRust;

        fn get_title(self: &FlowEditor) -> QString;
        fn get_chart_json(self: &FlowEditor) -> QString;
        fn get_selection_json(self: &FlowEditor) -> QString;
        fn get_setup_json(self: &FlowEditor) -> QString;
        fn get_library_json(self: &FlowEditor) -> QString;
        fn get_status_json(self: &FlowEditor) -> QString;
        fn get_lights_json(self: &FlowEditor) -> QString;
        fn get_found_json(self: &FlowEditor) -> QString;
        fn get_refusal(self: &FlowEditor) -> QString;
        fn get_running(self: &FlowEditor) -> bool;
        fn get_paused(self: &FlowEditor) -> bool;
        fn get_settings_open(self: &FlowEditor) -> bool;
        fn get_can_undo(self: &FlowEditor) -> bool;
        fn get_can_redo(self: &FlowEditor) -> bool;
        fn get_follow_presses(self: &FlowEditor) -> bool;
        fn get_fade_highlights(self: &FlowEditor) -> bool;
        fn get_mode_focus(self: &FlowEditor) -> QString;
        fn get_undo_text(self: &FlowEditor) -> QString;
        fn get_redo_text(self: &FlowEditor) -> QString;
        fn get_zoom_percent(self: &FlowEditor) -> i32;
        fn get_save_flow_reason(self: &FlowEditor) -> QString;
        fn get_value_editing(self: &FlowEditor) -> bool;
        fn get_options_json(self: &FlowEditor) -> QString;
        fn get_leader_format_held(self: &FlowEditor) -> bool;
        fn get_clipboard_json(self: &FlowEditor) -> QString;
        fn get_views_json(self: &FlowEditor) -> QString;

        /// The chart, the selection, a panel, the status bar or the Undo state changed.
        #[qsignal]
        fn changed(self: Pin<&mut FlowEditor>);
        /// The zoom or the status bar changed (L20): `changed` sends this too, and a zoom step
        /// sends only this, so it re-reads no chart, selection or panel.
        #[qsignal]
        fn view_changed(self: Pin<&mut FlowEditor>);
        /// A control's lights changed (16 S107, D-16-LIGHTS-PER-CONTROL), or none after a stop
        /// (16 S113).
        #[qsignal]
        fn lights_changed(self: Pin<&mut FlowEditor>);
        /// Press to find found a control (16 S105).
        #[qsignal]
        fn found(self: Pin<&mut FlowEditor>);
        /// A settings dialog opens (or is raised, USER 4 a): `edit_box`'s answer.
        #[qsignal]
        fn open_settings(self: Pin<&mut FlowEditor>, json: QString);
        /// The open settings dialog closed (OK, Cancel, a deleted mode).
        #[qsignal]
        fn close_settings(self: Pin<&mut FlowEditor>);

        #[qinvokable]
        fn show_control(
            self: Pin<&mut FlowEditor>,
            device: &QString,
            control: &QString,
            mode: &QString,
        ) -> QString;
        #[qinvokable]
        fn show_everything(self: Pin<&mut FlowEditor>) -> QString;
        #[qinvokable]
        fn setup_filter(self: Pin<&mut FlowEditor>, filter: &QString, find: &QString) -> QString;
        #[qinvokable]
        fn setup_select(self: Pin<&mut FlowEditor>, row: &QString) -> QString;
        #[qinvokable]
        fn switch_view(self: Pin<&mut FlowEditor>, view: &QString, x: i32, y: i32) -> QString;
        #[qinvokable]
        fn open_view(self: Pin<&mut FlowEditor>, row: &QString, x: i32, y: i32) -> QString;
        #[qinvokable]
        fn close_view(self: Pin<&mut FlowEditor>, view: &QString) -> QString;
        #[qinvokable]
        fn tick(self: Pin<&mut FlowEditor>, row: &QString, state: &QString) -> QString;
        #[qinvokable]
        fn keep_pan(self: Pin<&mut FlowEditor>, x: i32, y: i32);
        #[qinvokable]
        fn select_box(self: Pin<&mut FlowEditor>, id: &QString, add: bool) -> QString;
        #[qinvokable]
        fn select_area(
            self: Pin<&mut FlowEditor>,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
        ) -> QString;
        #[qinvokable]
        fn select_all(self: Pin<&mut FlowEditor>) -> QString;
        #[qinvokable]
        fn select_none(self: Pin<&mut FlowEditor>) -> QString;
        #[qinvokable]
        fn box_named(self: &FlowEditor, name: &QString) -> QString;
        #[qinvokable]
        fn check_connection(
            self: &FlowEditor,
            from: &QString,
            point: &QString,
            to: &QString,
        ) -> QString;
        #[qinvokable]
        fn delete_selection(self: Pin<&mut FlowEditor>) -> QString;
        #[qinvokable]
        fn delete_box(self: Pin<&mut FlowEditor>, id: &QString) -> QString;
        #[qinvokable]
        fn move_earlier(self: Pin<&mut FlowEditor>, connection: &QString) -> QString;
        #[qinvokable]
        fn move_later(self: Pin<&mut FlowEditor>, connection: &QString) -> QString;
        /// Why Move Earlier / Move Later can't move the connection; "" when it can.
        #[qinvokable]
        fn connection_move_reason(
            self: &FlowEditor,
            connection: &QString,
            earlier: bool,
        ) -> QString;
        #[qinvokable]
        fn add_box(
            self: Pin<&mut FlowEditor>,
            kind: &QString,
            at: &QString,
            after: &QString,
        ) -> QString;
        #[qinvokable]
        fn duplicate_box(self: Pin<&mut FlowEditor>, id: &QString) -> QString;
        #[qinvokable]
        fn move_box(self: Pin<&mut FlowEditor>, id: &QString, x: i32, y: i32) -> QString;
        /// `flowEditor.box.resize {id, x, y, w?, h?, invert?}` (gates design pass, 31 a): the
        /// item drawn at (x, y) with the sides given, -1 for a side not given, and the selected
        /// items of its kind with it (LG10); `invert` (Alt held) does the opposite of Options ›
        /// Auto-Adjust Items While Resizing for this drag (LG8); one Undo step.
        #[qinvokable]
        fn resize_item(
            self: Pin<&mut FlowEditor>,
            id: &QString,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            invert: bool,
        ) -> QString;
        /// `flowEditor.box.resetSize {ids?}`: a comma string; "" is the selection.
        #[qinvokable]
        fn reset_sizes(self: Pin<&mut FlowEditor>, ids: &QString) -> QString;
        /// `flowEditor.size.resetAll {}`: every sized item of the profile.
        #[qinvokable]
        fn reset_all_sizes(self: Pin<&mut FlowEditor>) -> QString;
        /// `flowEditor.gate.joinCentral {start, gate}` (16 S70): `{central}` or the sentence.
        #[qinvokable]
        fn join_central(self: Pin<&mut FlowEditor>, start: &QString, gate: &QString) -> QString;
        /// `flowEditor.central.split {central}`.
        #[qinvokable]
        fn split_central(self: Pin<&mut FlowEditor>, central: &QString) -> QString;
        /// `flowEditor.central.move {central, x, y}`: a world point.
        #[qinvokable]
        fn move_central(self: Pin<&mut FlowEditor>, central: &QString, x: i32, y: i32) -> QString;
        #[qinvokable]
        fn tidy_everything(self: Pin<&mut FlowEditor>) -> QString;
        #[qinvokable]
        fn tidy_selection(self: Pin<&mut FlowEditor>) -> QString;
        /// `flowEditor.layout.apply {preset, scope?}` (63 a): "" done, else the refusal.
        #[qinvokable]
        fn apply_layout(self: Pin<&mut FlowEditor>, preset: &QString, scope: &QString) -> QString;
        /// `flowEditor.layout.reset {scope?}` (62 a).
        #[qinvokable]
        fn reset_layout(self: Pin<&mut FlowEditor>, scope: &QString) -> QString;
        /// `flowEditor.unbound.show {id}` (N-UNBOUND, 70 a): Show on Map.
        #[qinvokable]
        fn show_unbound_item(self: Pin<&mut FlowEditor>, id: &QString) -> QString;
        /// The canvas says why a gesture's call failed (71 a): the status bar shows it.
        #[qinvokable]
        fn say_refusal(self: Pin<&mut FlowEditor>, sentence: &QString) -> QString;
        // GRID hook (D-16-NO-BANDS, 16 S339, S340): the ruler guides and Snap to Grid.
        #[qinvokable]
        fn guide_add(self: Pin<&mut FlowEditor>, axis: &QString, at: i32) -> QString;
        #[qinvokable]
        fn guide_move(self: Pin<&mut FlowEditor>, axis: &QString, index: i32, at: i32) -> QString;
        #[qinvokable]
        fn guide_remove(self: Pin<&mut FlowEditor>, axis: &QString, index: i32) -> QString;
        #[qinvokable]
        fn guides_clear(self: Pin<&mut FlowEditor>) -> QString;
        #[qinvokable]
        fn set_snap_grid(self: Pin<&mut FlowEditor>, size: i32) -> QString;
        #[qinvokable]
        fn align(self: Pin<&mut FlowEditor>, how: &QString) -> QString;
        #[qinvokable]
        fn distribute(self: Pin<&mut FlowEditor>, how: &QString) -> QString;
        #[qinvokable]
        fn undo(self: Pin<&mut FlowEditor>) -> QString;
        #[qinvokable]
        fn redo(self: Pin<&mut FlowEditor>) -> QString;
        #[qinvokable]
        fn edit_box(self: Pin<&mut FlowEditor>, id: &QString) -> QString;
        #[qinvokable]
        fn box_ok(self: Pin<&mut FlowEditor>, draft: i64) -> QString;
        #[qinvokable]
        fn box_cancel(self: Pin<&mut FlowEditor>, draft: i64) -> QString;
        /// Edit on the chart (16 S83-S92, S324-S328; contract edit-on-the-chart 4): one value of a
        /// box opened in place, its list, the check as it is typed, the change (`to` is JSON:
        /// the typed text, a number, a list row's value or `{new: name}`; `confirm` answers
        /// 05 S46's question) and Esc. Answers as the rules' (R3).
        #[qinvokable]
        fn value_edit(self: Pin<&mut FlowEditor>, id: &QString, value: &QString) -> QString;
        #[qinvokable]
        fn value_choices(self: &FlowEditor, id: &QString, value: &QString) -> QString;
        #[qinvokable]
        fn value_check(self: &FlowEditor, id: &QString, value: &QString, text: &QString)
            -> QString;
        #[qinvokable]
        fn value_set(
            self: Pin<&mut FlowEditor>,
            id: &QString,
            value: &QString,
            to: &QString,
            confirm: bool,
        ) -> QString;
        #[qinvokable]
        fn value_cancel(self: Pin<&mut FlowEditor>) -> QString;
        /// The settings window of several boxes (3.9): `boxes` is the JSON list of their names;
        /// `boxes_set` changes the window's copy of one value (`to` is JSON) until OK.
        #[qinvokable]
        fn boxes_edit(self: Pin<&mut FlowEditor>, boxes: &QString) -> QString;
        #[qinvokable]
        fn boxes_set(self: Pin<&mut FlowEditor>, value: &QString, to: &QString) -> QString;
        /// The control box dialog's binding model (CONTROLBOX's `new_binding`); null when the
        /// open dialog is not the control box's.
        #[qinvokable]
        fn control_box_model(self: &FlowEditor) -> *mut QObject;
        /// A settings dialog holds edits not applied yet (05 S26, the leave guard).
        #[qinvokable]
        fn settings_have_edits(self: &FlowEditor) -> bool;
        /// Whether an axis reading counts (16 S105, S112; D-16-AXIS-ONE-RULE): the program's
        /// one `Significance` answers.
        #[qinvokable]
        fn axis_significant(self: &FlowEditor, device: &QString, index: i32, value: f64) -> bool;
        #[qinvokable]
        fn insert_menu(self: &FlowEditor, from: &QString, point: &QString) -> QString;
        #[qinvokable]
        fn library_filter(self: Pin<&mut FlowEditor>, find: &QString) -> QString;
        /// The panel's Show and Level (16 S152, S158); an empty word leaves a part as it is.
        /// Answers the panel's list, or `{error, code}` for a word that is not a choice.
        #[qinvokable]
        fn library_view(self: Pin<&mut FlowEditor>, show: &QString, level: &QString) -> QString;
        #[qinvokable]
        fn fits_toggle(self: Pin<&mut FlowEditor>) -> QString;
        #[qinvokable]
        fn insert_item(
            self: Pin<&mut FlowEditor>,
            name: &QString,
            at: &QString,
            onto: &QString,
        ) -> QString;
        #[qinvokable]
        fn check_insert(self: &FlowEditor, name: &QString, onto: &QString) -> QString;
        /// `flowEditor.flow.insert` with the API's own choices (D-Q8 a): `send_to` "" when not
        /// given; `create` -1 not given, 0 every Create cleared, 1 every one selected.
        #[qinvokable]
        fn insert_with(
            self: Pin<&mut FlowEditor>,
            item: &QString,
            at: &QString,
            onto: &QString,
            send_to: &QString,
            create: i32,
        ) -> QString;
        #[qinvokable]
        fn from_setup(
            self: Pin<&mut FlowEditor>,
            device: &QString,
            control: &QString,
            target: &QString,
        ) -> QString;
        #[qinvokable]
        fn check_from_setup(
            self: &FlowEditor,
            device: &QString,
            control: &QString,
            target: &QString,
        ) -> QString;
        #[qinvokable]
        fn press_found(self: Pin<&mut FlowEditor>, device: &QString, control: &QString) -> QString;
        #[qinvokable]
        fn set_zoom(self: Pin<&mut FlowEditor>, percent: i32) -> QString;
        #[qinvokable]
        fn set_follow_presses(self: Pin<&mut FlowEditor>, on: bool) -> QString;
        #[qinvokable]
        fn set_fade_highlights(self: Pin<&mut FlowEditor>, on: bool) -> QString;
        #[qinvokable]
        fn set_mode_focus(self: Pin<&mut FlowEditor>, mode: &QString) -> QString;
        #[qinvokable]
        fn panel_state(self: &FlowEditor, panel: &QString) -> QString;
        #[qinvokable]
        fn set_panel_state(self: Pin<&mut FlowEditor>, panel: &QString, json: &QString) -> QString;
        #[qinvokable]
        fn reset_panels(self: Pin<&mut FlowEditor>) -> QString;
        #[qinvokable]
        fn set_option(self: Pin<&mut FlowEditor>, key: &QString, value: &QString) -> QString;
        #[qinvokable]
        fn reset_text_sizes(self: Pin<&mut FlowEditor>) -> QString;
        #[qinvokable]
        fn measured_rows(self: Pin<&mut FlowEditor>, json: &QString) -> QString;
        #[qinvokable]
        fn place_control(
            self: Pin<&mut FlowEditor>,
            device: &QString,
            control: &QString,
            x: i32,
            y: i32,
        ) -> QString;
        #[qinvokable]
        fn add_binding(
            self: Pin<&mut FlowEditor>,
            device: &QString,
            control: &QString,
            mode: &QString,
            to: &QString,
            kind: &QString,
        ) -> QString;
        #[qinvokable]
        fn move_binding(self: Pin<&mut FlowEditor>, start: &QString, earlier: bool) -> QString;
        /// Why Move Earlier / Move Later can't move the binding among its control's; "" when
        /// it can.
        #[qinvokable]
        fn binding_move_reason(self: &FlowEditor, start: &QString, earlier: bool) -> QString;
        #[qinvokable]
        fn gate_device(self: &FlowEditor, start: &QString) -> QString;
        /// What the Save as Flow box shows when it opens (16 S178, S181).
        #[qinvokable]
        fn save_flow_form(self: &FlowEditor) -> QString;
        /// Save as Flow's Save (16 S178, S183): `{saved}`, `{asked}` or `{refused}`.
        #[qinvokable]
        fn save_flow(
            self: Pin<&mut FlowEditor>,
            name: &QString,
            description: &QString,
            level: &QString,
            clash: &QString,
        ) -> QString;
        /// The chart's right-click rows (LG17 78 a, 79 a; `clipboard.rs`).
        #[qinvokable]
        fn copy_selection(self: Pin<&mut FlowEditor>) -> QString;
        #[qinvokable]
        fn cut_selection(self: Pin<&mut FlowEditor>) -> QString;
        #[qinvokable]
        fn paste_here(self: Pin<&mut FlowEditor>, x: i32, y: i32) -> QString;
        #[qinvokable]
        fn copy_box_format(self: Pin<&mut FlowEditor>, id: &QString) -> QString;
        #[qinvokable]
        fn paste_box_format(self: Pin<&mut FlowEditor>, ids: &QString) -> QString;
        #[qinvokable]
        fn copy_box_settings(self: Pin<&mut FlowEditor>, id: &QString) -> QString;
        #[qinvokable]
        fn paste_box_settings(self: Pin<&mut FlowEditor>, ids: &QString) -> QString;
        #[qinvokable]
        fn select_same_kind(self: Pin<&mut FlowEditor>, id: &QString) -> QString;
        #[qinvokable]
        fn show_in_setup(self: Pin<&mut FlowEditor>, row: &QString) -> QString;
        #[qinvokable]
        fn frame_from_selection(self: Pin<&mut FlowEditor>) -> QString;
        /// Rename… and Clear Name of a control (LG19): the one owner of names (device, control).
        #[qinvokable]
        fn rename_control(
            self: Pin<&mut FlowEditor>,
            device: &QString,
            control: &QString,
            text: &QString,
        ) -> QString;
        #[qinvokable]
        fn clear_control_name(
            self: Pin<&mut FlowEditor>,
            device: &QString,
            control: &QString,
        ) -> QString;
        /// A control's own name, "" when it has none (what the Rename editor starts from).
        #[qinvokable]
        fn control_name(self: &FlowEditor, device: &QString, control: &QString) -> QString;
        /// Import Flow… (16 S185): a JSON list of local paths.
        #[qinvokable]
        fn import_flows(self: Pin<&mut FlowEditor>, paths_json: &QString) -> QString;
        /// Export Flow… (16 S184).
        #[qinvokable]
        fn export_flow(self: &FlowEditor, key: &QString, path: &QString) -> QString;
        /// The Save box's suggested file name (16 S184).
        #[qinvokable]
        fn export_name(self: &FlowEditor, key: &QString) -> QString;

        // Leaders (to-do 272; `flow_editor_window/leaders.rs`): each answers "" or the sentence
        // (also `refusal`). `ids_json` is "c1,c2" (a JSON list as text too); "" is the selected
        // leaders (contract Addendum A).
        #[qinvokable]
        fn draw_leader(self: Pin<&mut FlowEditor>, args_json: &QString) -> QString;
        #[qinvokable]
        fn detach_leader_end(self: Pin<&mut FlowEditor>, id: &QString, end: &QString) -> QString;
        /// `end` "" is the free end (Reconnect to This Box); `x`, `y` where a drag let go, NaN
        /// (left out) for a menu row.
        #[qinvokable]
        fn reconnect_leader_end(
            self: Pin<&mut FlowEditor>,
            id: &QString,
            end: &QString,
            box_id: &QString,
            point: &QString,
            x: f64,
            y: f64,
        ) -> QString;
        #[qinvokable]
        fn move_leader_end(
            self: Pin<&mut FlowEditor>,
            id: &QString,
            end: &QString,
            x: i32,
            y: i32,
        ) -> QString;
        #[qinvokable]
        fn add_spine(
            self: Pin<&mut FlowEditor>,
            id: &QString,
            segment: i32,
            shape: &QString,
            x: i32,
            y: i32,
        ) -> QString;
        #[qinvokable]
        fn move_spine(
            self: Pin<&mut FlowEditor>,
            id: &QString,
            index: i32,
            x: i32,
            y: i32,
        ) -> QString;
        #[qinvokable]
        fn delete_spine(self: Pin<&mut FlowEditor>, id: &QString, index: i32) -> QString;
        #[qinvokable]
        fn clear_spines(self: Pin<&mut FlowEditor>, ids_json: &QString) -> QString;
        /// `segment` -1 is every segment.
        #[qinvokable]
        fn set_leader_shape(
            self: Pin<&mut FlowEditor>,
            id: &QString,
            segment: i32,
            shape: &QString,
        ) -> QString;
        #[qinvokable]
        fn set_leader_style(
            self: Pin<&mut FlowEditor>,
            ids_json: &QString,
            style_json: &QString,
        ) -> QString;
        #[qinvokable]
        fn swap_leader_heads(self: Pin<&mut FlowEditor>, ids_json: &QString) -> QString;
        #[qinvokable]
        fn delete_leaders(self: Pin<&mut FlowEditor>, ids_json: &QString) -> QString;
        /// `spine` -1 for none.
        #[qinvokable]
        fn select_leader(self: Pin<&mut FlowEditor>, id: &QString, spine: i32) -> QString;
        #[qinvokable]
        fn copy_leader_format(self: Pin<&mut FlowEditor>, id: &QString) -> QString;
        #[qinvokable]
        fn paste_leader_format(self: Pin<&mut FlowEditor>, ids_json: &QString) -> QString;
        #[qinvokable]
        fn reset_leader_defaults(self: Pin<&mut FlowEditor>) -> QString;

        // FRAMES hook (pf9/frames, D-16-FRAMES): the labelled frames' declared actions
        // (`qml/flow_frames.js`); every rule is `flow_editor_window/frames.rs`'.
        #[qinvokable]
        fn select_frame(self: Pin<&mut FlowEditor>, id: &QString, add: bool) -> QString;
        #[qinvokable]
        fn add_frame(
            self: Pin<&mut FlowEditor>,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            label: &QString,
        ) -> QString;
        #[qinvokable]
        fn move_frame(
            self: Pin<&mut FlowEditor>,
            id: &QString,
            x: i32,
            y: i32,
            alone: bool,
        ) -> QString;
        #[qinvokable]
        fn resize_frame(
            self: Pin<&mut FlowEditor>,
            id: &QString,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
        ) -> QString;
        #[qinvokable]
        fn rename_frame(self: Pin<&mut FlowEditor>, id: &QString, label: &QString) -> QString;
        #[qinvokable]
        fn delete_frame(self: Pin<&mut FlowEditor>, id: &QString) -> QString;
    }

    impl cxx_qt::Initialize for FlowEditor {}
    impl cxx_qt::Threading for FlowEditor {}
}

use std::pin::Pin;
use std::sync::Arc;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use gremlin_core::flow::Place;
use gremlin_core::held_layouts::ListenerId;
use gremlin_core::notices::{Delivery, Notice, NoticeHub, SubscriptionId, Topic};
use gremlin_core::profile_model::ItemRef;
use gremlin_core::wiring::observe::ObserverId;

use crate::backends::flow_editor::{self as env_mod, LiveNews, Stamp};
use crate::backends::hardware_layout::ControlNames;
use crate::flow_editor_window::{ControlEdits, FlowEditor as Rules, Out};
use crate::profile_qml::bindings::BindingAt;

mod make_flow; // Save as Flow, Import Flow… and Export Flow…: the bodies of their invokables
mod menu_rows; // the chart's right-click rows (LG17): the bodies of their invokables
mod views; // the View dropdown (LG18): the bodies of its invokables

/// The notices the window follows (2.1's env).
pub(crate) const TOPICS: [Topic; 13] = [
    Topic::ProfileChanged,
    Topic::BindingsChanged,
    Topic::ActionsChanged,
    // Options > Actions > Add Action Menu: the Action Library and Insert menus offer what it says (16 S135).
    Topic::ConfigChanged,
    Topic::ModesChanged,
    Topic::ModeRenamed,
    Topic::ModeDeleted,
    // The main window's mode pick while the profile is stopped (the gates show it).
    Topic::ModeShown,
    Topic::RunStarted,
    Topic::RunStopped,
    Topic::DevicePlugged,
    Topic::DeviceUnplugged,
    // The Action Library's list changed (the window, a file in its folder): the open panel
    // shows the same items (16 S157).
    Topic::ActionLibraryChanged,
];

/// Rust state behind `FlowEditor`: no rules without an installed env.
#[derive(Default)]
pub struct FlowEditorRust {
    rules: Option<Rules>,
    hub: Option<Arc<dyn NoticeHub>>,
    subscriptions: Vec<SubscriptionId>,
    watch: Option<ObserverId>,
    /// The one owner of control names and what it told this window with (LG19).
    names: Option<(Arc<ControlNames>, ListenerId)>,
}

impl Drop for FlowEditorRust {
    fn drop(&mut self) {
        if let Some(hub) = self.hub.take() {
            for id in self.subscriptions.drain(..) {
                hub.unsubscribe(id);
            }
        }
        let Some(rules) = self.rules.as_mut() else {
            return;
        };
        if let Some(id) = self.watch.take() {
            rules.env().unwatch(id);
        }
        if let Some((names, id)) = self.names.take() {
            names.unlisten(id);
        }
        // A forced close: the open dialog closes as Cancel does (2.1).
        rules.closing();
        for out in rules.take_out() {
            if let Out::FreeModel(address) = out {
                crate::action_editor_models::delete_later(address);
            }
        }
    }
}

impl cxx_qt::Initialize for qobject::FlowEditor {
    fn initialize(mut self: Pin<&mut Self>) {
        let Some(env) = env_mod::env() else {
            return;
        };
        let hub = env.hub();
        let mut subscriptions = Vec::new();
        for topic in TOPICS {
            let handle = self.qt_thread();
            subscriptions.push(hub.subscribe(
                topic,
                Delivery::Direct,
                Arc::new(move |notice: &Notice| {
                    let notice = notice.clone();
                    let _ = handle.queue(move |model| model.notice(notice));
                }),
            ));
        }
        let handle = self.qt_thread();
        let clock = env.clock();
        let watch = env.watch(Arc::new(move |news: LiveNews| {
            // Timed here, on the Run's thread, when the record is made (16 S107).
            let at = Stamp::of(&*clock);
            let _ = handle.queue(move |model| model.live(news, at));
        }));
        // A name changed anywhere (Device Bindings, Keyboard, Configure Module, a save, an Undo):
        // the chart is made again.
        let names = env.control_names().map(|owner| {
            let handle = self.qt_thread();
            let id = owner.listen(Arc::new(move |_, _| {
                let _ = handle.queue(|model| model.names_changed());
            }));
            (owner, id)
        });
        let mut rust = self.as_mut().rust_mut();
        rust.rules = Some(Rules::new(env));
        rust.names = names;
        rust.hub = Some(hub);
        rust.subscriptions = subscriptions;
        rust.watch = Some(watch);
    }
}

/// A value QML sends as JSON (`JSON.stringify`); text that isn't JSON is taken as typed text.
fn json_of(text: &QString) -> serde_json::Value {
    let text = text.to_string();
    serde_json::from_str(&text).unwrap_or(serde_json::Value::String(text))
}

fn qs(text: &str) -> QString {
    QString::from(text)
}

/// The point a call carries: "" is no point (laid out), else `{"x": n, "y": n}`, a world point,
/// a negative one too (13 S174, NOBANDS-NEG-DROP).
fn place_of(at: &QString) -> Option<Place> {
    place_from(&at.to_string())
}

/// [`place_of`] on the text.
fn place_from(text: &str) -> Option<Place> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    Some(Place {
        x: i32::try_from(v["x"].as_i64()?).ok()?,
        y: i32::try_from(v["y"].as_i64()?).ok()?,
    })
}

impl qobject::FlowEditor {
    fn read<T: Default>(&self, f: impl FnOnce(&Rules) -> T) -> T {
        self.rules.as_ref().map(f).unwrap_or_default()
    }

    /// Runs a rule, plays what it asks for, and tells the window.
    fn step(mut self: Pin<&mut Self>, f: impl FnOnce(&mut Rules) -> String) -> QString {
        let answer = self
            .as_mut()
            .rust_mut()
            .rules
            .as_mut()
            .map(|r| {
                let answer = f(r);
                // The View contract 2.4: the view shown keeps its zoom, pan and selection;
                // another profile's views are loaded.
                r.keep_view();
                answer
            })
            .unwrap_or_default();
        self.as_mut().play();
        self.as_mut().changed();
        self.view_changed();
        qs(&answer)
    }

    /// Plays the rules' requests, oldest first.
    fn play(mut self: Pin<&mut Self>) {
        let outs = self
            .as_mut()
            .rust_mut()
            .rules
            .as_mut()
            .map(Rules::take_out)
            .unwrap_or_default();
        for out in outs {
            match out {
                Out::OpenSettings(json) => self.as_mut().open_settings(qs(&json)),
                Out::CloseSettings => self.as_mut().close_settings(),
                Out::MakeControlModel => self.as_mut().make_control_model(),
                Out::FreeModel(address) => crate::action_editor_models::delete_later(address),
                Out::Lights => self.as_mut().lights_changed(),
                Out::Found => self.as_mut().found(),
            }
        }
    }

    /// CONTROLBOX's binding model for the open control box dialog, a child of this object: it
    /// tells the open profile while it holds edits (USER 1 a; `ProfileModel::set_held_edits`).
    fn make_control_model(mut self: Pin<&mut Self>) {
        let Some((key, start)) = self.rules.as_ref().and_then(Rules::control_binding) else {
            return;
        };
        let me = std::ptr::from_ref(&*self).addr();
        let at = BindingAt {
            item: ItemRef::Input(key),
            root: start,
        };
        let address = crate::profile_qml_model::new_binding(me, at, -1);
        if let Some(rules) = self.as_mut().rust_mut().rules.as_mut() {
            rules.set_control_model(address);
        }
    }

    fn notice(mut self: Pin<&mut Self>, notice: Notice) {
        self.as_mut().step(|r| {
            r.on_notice(&notice);
            String::new()
        });
    }

    /// A record asks only for the lights (`lightsChanged`); `changed` only when the rules say
    /// the rest of the window moved too (a stop, a mode switch or Pause during a Run).
    fn live(mut self: Pin<&mut Self>, news: LiveNews, at: Stamp) {
        let whole = self
            .as_mut()
            .rust_mut()
            .rules
            .as_mut()
            .is_some_and(|rules| rules.live(news, at));
        self.as_mut().play();
        if whole {
            self.as_mut().changed();
            self.view_changed();
        }
    }

    fn get_title(&self) -> QString {
        qs(&self.read(Rules::title))
    }

    fn get_chart_json(&self) -> QString {
        qs(&self
            .rules
            .as_ref()
            .map_or_else(|| "{}".to_owned(), Rules::chart_json))
    }

    fn get_selection_json(&self) -> QString {
        qs(&self.read(Rules::selection_json))
    }

    fn get_setup_json(&self) -> QString {
        qs(&self.read(Rules::setup_json))
    }

    fn get_library_json(&self) -> QString {
        qs(&self.read(Rules::library_json))
    }

    fn get_status_json(&self) -> QString {
        qs(&self.read(Rules::status_json))
    }

    fn get_options_json(&self) -> QString {
        qs(&self.read(Rules::options_json))
    }

    fn get_leader_format_held(&self) -> bool {
        self.read(Rules::leader_format_held)
    }

    // ---- leaders (to-do 272): the bodies are `flow_editor_window/leaders.rs`' ----------------

    fn draw_leader(self: Pin<&mut Self>, args_json: &QString) -> QString {
        let args = args_json.to_string();
        self.step(|r| r.draw_leader(&args))
    }

    fn detach_leader_end(self: Pin<&mut Self>, id: &QString, end: &QString) -> QString {
        let (id, end) = (id.to_string(), end.to_string());
        self.step(|r| r.detach_leader_end(&id, &end))
    }

    fn reconnect_leader_end(
        self: Pin<&mut Self>,
        id: &QString,
        end: &QString,
        box_id: &QString,
        point: &QString,
        x: f64,
        y: f64,
    ) -> QString {
        let (id, end) = (id.to_string(), end.to_string());
        let (box_id, point) = (box_id.to_string(), point.to_string());
        let at = (x.is_finite() && y.is_finite()).then(|| Place {
            x: x.round() as i32,
            y: y.round() as i32,
        });
        self.step(|r| r.reconnect_leader_end(&id, &end, &box_id, &point, at))
    }

    fn move_leader_end(
        self: Pin<&mut Self>,
        id: &QString,
        end: &QString,
        x: i32,
        y: i32,
    ) -> QString {
        let (id, end) = (id.to_string(), end.to_string());
        self.step(|r| r.move_leader_end(&id, &end, x, y))
    }

    fn add_spine(
        self: Pin<&mut Self>,
        id: &QString,
        segment: i32,
        shape: &QString,
        x: i32,
        y: i32,
    ) -> QString {
        let (id, shape) = (id.to_string(), shape.to_string());
        self.step(|r| r.add_spine(&id, i64::from(segment), &shape, x, y))
    }

    fn move_spine(self: Pin<&mut Self>, id: &QString, index: i32, x: i32, y: i32) -> QString {
        let id = id.to_string();
        self.step(|r| r.move_spine(&id, i64::from(index), x, y))
    }

    fn delete_spine(self: Pin<&mut Self>, id: &QString, index: i32) -> QString {
        let id = id.to_string();
        self.step(|r| r.delete_spine(&id, i64::from(index)))
    }

    fn clear_spines(self: Pin<&mut Self>, ids_json: &QString) -> QString {
        let ids = ids_json.to_string();
        self.step(|r| r.clear_spines(&ids))
    }

    fn set_leader_shape(
        self: Pin<&mut Self>,
        id: &QString,
        segment: i32,
        shape: &QString,
    ) -> QString {
        let (id, shape) = (id.to_string(), shape.to_string());
        self.step(|r| r.set_leader_shape(&id, i64::from(segment), &shape))
    }

    fn set_leader_style(self: Pin<&mut Self>, ids_json: &QString, style_json: &QString) -> QString {
        let (ids, style) = (ids_json.to_string(), style_json.to_string());
        self.step(|r| r.set_leader_style(&ids, &style))
    }

    fn swap_leader_heads(self: Pin<&mut Self>, ids_json: &QString) -> QString {
        let ids = ids_json.to_string();
        self.step(|r| r.swap_leader_heads(&ids))
    }

    fn delete_leaders(self: Pin<&mut Self>, ids_json: &QString) -> QString {
        let ids = ids_json.to_string();
        self.step(|r| r.delete_leaders(&ids))
    }

    fn select_leader(self: Pin<&mut Self>, id: &QString, spine: i32) -> QString {
        let id = id.to_string();
        self.step(|r| r.select_leader(&id, i64::from(spine)))
    }

    fn copy_leader_format(self: Pin<&mut Self>, id: &QString) -> QString {
        let id = id.to_string();
        self.step(|r| r.copy_leader_format(&id))
    }

    fn paste_leader_format(self: Pin<&mut Self>, ids_json: &QString) -> QString {
        let ids = ids_json.to_string();
        self.step(|r| r.paste_leader_format(&ids))
    }

    fn reset_leader_defaults(self: Pin<&mut Self>) -> QString {
        self.step(Rules::reset_leader_defaults)
    }

    fn get_lights_json(&self) -> QString {
        qs(&self.read(Rules::lights_json))
    }

    fn get_found_json(&self) -> QString {
        qs(&self.read(Rules::found_json))
    }

    fn get_refusal(&self) -> QString {
        qs(&self.read(|r| r.refusal().to_owned()))
    }

    fn get_running(&self) -> bool {
        self.read(Rules::running)
    }

    fn get_paused(&self) -> bool {
        self.read(Rules::paused)
    }

    fn get_settings_open(&self) -> bool {
        self.read(Rules::settings_open)
    }

    fn settings_have_edits(&self) -> bool {
        self.read(Rules::settings_have_edits)
    }

    fn axis_significant(&self, device: &QString, index: i32, value: f64) -> bool {
        let device = device.to_string();
        self.read(|r| r.axis_significant(&device, index, value))
    }

    fn get_can_undo(&self) -> bool {
        self.read(Rules::can_undo)
    }

    fn get_can_redo(&self) -> bool {
        self.read(Rules::can_redo)
    }

    fn get_follow_presses(&self) -> bool {
        self.read(Rules::follow_presses)
    }

    fn get_fade_highlights(&self) -> bool {
        self.read(Rules::fade_highlights)
    }

    fn get_mode_focus(&self) -> QString {
        qs(&self.read(Rules::mode_focus))
    }

    fn get_undo_text(&self) -> QString {
        qs(&self.read(Rules::undo_text))
    }

    fn get_redo_text(&self) -> QString {
        qs(&self.read(Rules::redo_text))
    }

    fn get_zoom_percent(&self) -> i32 {
        self.read(Rules::zoom_percent)
    }

    fn get_value_editing(&self) -> bool {
        self.read(|r| r.open_value().is_some())
    }

    fn value_edit(self: Pin<&mut Self>, id: &QString, value: &QString) -> QString {
        let (id, value) = (id.to_string(), value.to_string());
        self.step(|r| r.value_edit(&id, &value))
    }

    fn value_choices(&self, id: &QString, value: &QString) -> QString {
        let (id, value) = (id.to_string(), value.to_string());
        qs(&self.read(|r| r.value_choices(&id, &value)))
    }

    fn value_check(&self, id: &QString, value: &QString, text: &QString) -> QString {
        let (id, value, text) = (id.to_string(), value.to_string(), text.to_string());
        qs(&self.read(|r| r.value_check(&id, &value, &text)))
    }

    fn value_set(
        self: Pin<&mut Self>,
        id: &QString,
        value: &QString,
        to: &QString,
        confirm: bool,
    ) -> QString {
        let (id, value, to) = (id.to_string(), value.to_string(), json_of(to));
        self.step(|r| r.value_set(&id, &value, &to, confirm))
    }

    fn value_cancel(self: Pin<&mut Self>) -> QString {
        self.step(Rules::value_cancel)
    }

    fn boxes_edit(self: Pin<&mut Self>, boxes: &QString) -> QString {
        let ids: Vec<String> = serde_json::from_str(&boxes.to_string()).unwrap_or_default();
        self.step(|r| r.boxes_edit(&ids))
    }

    fn boxes_set(self: Pin<&mut Self>, value: &QString, to: &QString) -> QString {
        let (value, to) = (value.to_string(), json_of(to));
        self.step(|r| r.boxes_set(&value, &to))
    }

    fn setup_filter(self: Pin<&mut Self>, filter: &QString, find: &QString) -> QString {
        let (filter, find) = (filter.to_string(), find.to_string());
        self.step(|r| r.setup_filter(&filter, &find))
    }

    fn select_box(self: Pin<&mut Self>, id: &QString, add: bool) -> QString {
        let id = id.to_string();
        self.step(|r| r.select_box(&id, add))
    }

    fn select_area(self: Pin<&mut Self>, x: i32, y: i32, width: i32, height: i32) -> QString {
        self.step(|r| r.select_area(x, y, width, height))
    }

    fn select_all(self: Pin<&mut Self>) -> QString {
        self.step(Rules::select_all)
    }

    fn select_none(self: Pin<&mut Self>) -> QString {
        self.step(Rules::select_none)
    }

    fn box_named(&self, name: &QString) -> QString {
        let name = name.to_string();
        qs(&self.read(|r| r.box_named(&name)))
    }

    fn check_connection(&self, from: &QString, point: &QString, to: &QString) -> QString {
        let (from, point, to) = (from.to_string(), point.to_string(), to.to_string());
        qs(&self.read(|r| r.check_connection(&from, &point, &to)))
    }

    fn delete_selection(self: Pin<&mut Self>) -> QString {
        self.step(Rules::delete_selection)
    }

    fn delete_box(self: Pin<&mut Self>, id: &QString) -> QString {
        let id = id.to_string();
        self.step(|r| r.delete_box(&id))
    }

    fn move_earlier(self: Pin<&mut Self>, connection: &QString) -> QString {
        let connection = connection.to_string();
        self.step(|r| r.move_earlier(&connection))
    }

    fn move_later(self: Pin<&mut Self>, connection: &QString) -> QString {
        let connection = connection.to_string();
        self.step(|r| r.move_later(&connection))
    }

    fn connection_move_reason(&self, connection: &QString, earlier: bool) -> QString {
        let connection = connection.to_string();
        qs(&self.read(|r| r.connection_move_reason(&connection, earlier)))
    }

    fn add_box(self: Pin<&mut Self>, kind: &QString, at: &QString, after: &QString) -> QString {
        let (kind, after) = (kind.to_string(), after.to_string());
        let at = place_of(at);
        self.step(|r| r.add_box(&kind, at, &after))
    }

    fn duplicate_box(self: Pin<&mut Self>, id: &QString) -> QString {
        let id = id.to_string();
        self.step(|r| r.duplicate_box(&id))
    }

    /// `flowEditor.box.move {box, x, y}`: saved-place units (USER 16 a).
    fn move_box(self: Pin<&mut Self>, id: &QString, x: i32, y: i32) -> QString {
        let id = id.to_string();
        self.step(|r| r.move_box(&id, x, y))
    }

    fn resize_item(
        self: Pin<&mut Self>,
        id: &QString,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        invert: bool,
    ) -> QString {
        let id = id.to_string();
        self.step(|r| r.resize_item(&id, x, y, w, h, invert))
    }

    fn reset_sizes(self: Pin<&mut Self>, ids: &QString) -> QString {
        let ids = ids.to_string();
        self.step(|r| r.reset_sizes(&ids))
    }

    fn reset_all_sizes(self: Pin<&mut Self>) -> QString {
        self.step(Rules::reset_all_sizes)
    }

    fn join_central(self: Pin<&mut Self>, start: &QString, gate: &QString) -> QString {
        let (start, gate) = (start.to_string(), gate.to_string());
        self.step(|r| r.join_central(&start, &gate))
    }

    fn split_central(self: Pin<&mut Self>, central: &QString) -> QString {
        let central = central.to_string();
        self.step(|r| r.split_central(&central))
    }

    fn move_central(self: Pin<&mut Self>, central: &QString, x: i32, y: i32) -> QString {
        let central = central.to_string();
        self.step(|r| r.move_central(&central, x, y))
    }

    fn tidy_everything(self: Pin<&mut Self>) -> QString {
        self.step(Rules::tidy_everything)
    }

    fn apply_layout(self: Pin<&mut Self>, preset: &QString, scope: &QString) -> QString {
        let (preset, scope) = (preset.to_string(), scope.to_string());
        self.step(|r| r.apply_layout(&preset, &scope))
    }

    fn reset_layout(self: Pin<&mut Self>, scope: &QString) -> QString {
        let scope = scope.to_string();
        self.step(|r| r.reset_layout(&scope))
    }

    fn show_unbound_item(self: Pin<&mut Self>, id: &QString) -> QString {
        let id = id.to_string();
        self.step(|r| r.show_unbound_item(&id))
    }

    fn say_refusal(self: Pin<&mut Self>, sentence: &QString) -> QString {
        let sentence = sentence.to_string();
        self.step(|r| r.say_refusal(&sentence))
    }

    fn tidy_selection(self: Pin<&mut Self>) -> QString {
        self.step(Rules::tidy_selection)
    }

    // GRID hook (D-16-NO-BANDS): the ruler guides (16 S339) and Snap to Grid (16 S340).
    fn guide_add(self: Pin<&mut Self>, axis: &QString, at: i32) -> QString {
        let axis = axis.to_string();
        self.step(|r| r.guide_add(&axis, at))
    }

    fn guide_move(self: Pin<&mut Self>, axis: &QString, index: i32, at: i32) -> QString {
        let axis = axis.to_string();
        self.step(|r| r.guide_move(&axis, index, at))
    }

    fn guide_remove(self: Pin<&mut Self>, axis: &QString, index: i32) -> QString {
        let axis = axis.to_string();
        self.step(|r| r.guide_remove(&axis, index))
    }

    fn guides_clear(self: Pin<&mut Self>) -> QString {
        self.step(Rules::guides_clear)
    }

    fn set_snap_grid(self: Pin<&mut Self>, size: i32) -> QString {
        self.step(|r| r.set_snap_grid(size))
    }

    fn align(self: Pin<&mut Self>, how: &QString) -> QString {
        let how = how.to_string();
        self.step(|r| r.align(&how))
    }

    fn distribute(self: Pin<&mut Self>, how: &QString) -> QString {
        let how = how.to_string();
        self.step(|r| r.distribute(&how))
    }

    fn undo(self: Pin<&mut Self>) -> QString {
        self.step(Rules::undo)
    }

    fn redo(self: Pin<&mut Self>) -> QString {
        self.step(Rules::redo)
    }

    fn edit_box(self: Pin<&mut Self>, id: &QString) -> QString {
        let id = id.to_string();
        self.step(|r| r.edit_box(&id))
    }

    /// OK: a box's draft, or (`draft` 0) the control box model's held edits (USER 1 a).
    fn box_ok(self: Pin<&mut Self>, draft: i64) -> QString {
        let draft = u64::try_from(draft).unwrap_or(u64::MAX);
        // The several-box window's OK is draft 0 too (3.9): its held drafts, not a model's.
        if draft != 0 || self.read(Rules::boxes_open) {
            return self.step(|r| r.box_ok(draft));
        }
        let model = self.read(Rules::control_box_model);
        let edits = crate::profile_qml_model::held_binding_edits(model)
            .map(|held| ControlEdits {
                behavior: held.behavior,
                virtual_button: held.virtual_button,
                note: held.note,
            })
            .unwrap_or_default();
        self.step(|r| r.box_ok_control(edits))
    }

    fn box_cancel(self: Pin<&mut Self>, draft: i64) -> QString {
        let draft = u64::try_from(draft).unwrap_or(u64::MAX);
        self.step(|r| r.box_cancel(draft))
    }

    fn control_box_model(&self) -> *mut cxx_qt::QObject {
        self.read(Rules::control_box_model) as *mut cxx_qt::QObject
    }

    fn insert_menu(&self, from: &QString, point: &QString) -> QString {
        let (from, point) = (from.to_string(), point.to_string());
        qs(&self.read(|r| r.insert_menu(&from, &point)))
    }

    fn library_filter(self: Pin<&mut Self>, find: &QString) -> QString {
        let find = find.to_string();
        self.step(|r| r.library_filter(&find))
    }

    fn library_view(self: Pin<&mut Self>, show: &QString, level: &QString) -> QString {
        let (show, level) = (show.to_string(), level.to_string());
        self.step(|r| r.library_view(&show, &level))
    }

    fn fits_toggle(self: Pin<&mut Self>) -> QString {
        self.step(Rules::fits_toggle)
    }

    fn insert_item(self: Pin<&mut Self>, name: &QString, at: &QString, onto: &QString) -> QString {
        let (name, onto) = (name.to_string(), onto.to_string());
        let at = place_of(at);
        self.step(|r| r.insert_item(&name, at, &onto))
    }

    fn check_insert(&self, name: &QString, onto: &QString) -> QString {
        let (name, onto) = (name.to_string(), onto.to_string());
        qs(&self.read(|r| r.check_insert(&name, &onto)))
    }

    fn insert_with(
        self: Pin<&mut Self>,
        item: &QString,
        at: &QString,
        onto: &QString,
        send_to: &QString,
        create: i32,
    ) -> QString {
        let (item, onto, send_to) = (item.to_string(), onto.to_string(), send_to.to_string());
        let send_to = (!send_to.is_empty()).then_some(send_to);
        let create = match create {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        };
        let at = place_of(at);
        self.step(|r| r.insert_library_item(&item, at, &onto, send_to.as_deref(), create))
    }

    fn from_setup(
        self: Pin<&mut Self>,
        device: &QString,
        control: &QString,
        target: &QString,
    ) -> QString {
        let (device, control, target) =
            (device.to_string(), control.to_string(), target.to_string());
        self.step(|r| r.from_setup(&device, &control, &target))
    }

    fn check_from_setup(&self, device: &QString, control: &QString, target: &QString) -> QString {
        let (device, control, target) =
            (device.to_string(), control.to_string(), target.to_string());
        qs(&self.read(|r| r.check_from_setup(&device, &control, &target)))
    }

    fn press_found(self: Pin<&mut Self>, device: &QString, control: &QString) -> QString {
        let (device, control) = (device.to_string(), control.to_string());
        self.step(|r| r.press_found(&device, &control))
    }

    /// A zoom step tells only the zoom and the status bar (L20): `changed` would make the window
    /// read and parse the chart, the selection and every panel again.
    fn set_zoom(mut self: Pin<&mut Self>, percent: i32) -> QString {
        let answer = self
            .as_mut()
            .rust_mut()
            .rules
            .as_mut()
            .map(|r| r.set_zoom(percent))
            .unwrap_or_default();
        self.view_changed();
        qs(&answer)
    }

    fn set_follow_presses(self: Pin<&mut Self>, on: bool) -> QString {
        self.step(|r| r.set_follow_presses(on))
    }

    fn set_fade_highlights(self: Pin<&mut Self>, on: bool) -> QString {
        self.step(|r| r.set_fade_highlights(on))
    }

    fn set_mode_focus(self: Pin<&mut Self>, mode: &QString) -> QString {
        let mode = mode.to_string();
        self.step(|r| r.set_mode_focus(&mode))
    }

    fn panel_state(&self, panel: &QString) -> QString {
        let panel = panel.to_string();
        qs(&self.read(|r| r.panel_state(&panel)))
    }

    fn set_panel_state(self: Pin<&mut Self>, panel: &QString, json: &QString) -> QString {
        let (panel, json) = (panel.to_string(), json.to_string());
        self.step(|r| r.set_panel_state(&panel, &json))
    }

    fn reset_panels(self: Pin<&mut Self>) -> QString {
        self.step(Rules::reset_panels)
    }

    fn set_option(self: Pin<&mut Self>, key: &QString, value: &QString) -> QString {
        let (key, value) = (key.to_string(), value.to_string());
        self.step(|r| r.set_option(&key, &value))
    }

    fn reset_text_sizes(self: Pin<&mut Self>) -> QString {
        self.step(Rules::reset_text_sizes)
    }

    /// 16 S371 (L24 a): the rows the canvas measured each box's wrapped lines to need.
    fn measured_rows(self: Pin<&mut Self>, json: &QString) -> QString {
        let json = json.to_string();
        self.step(|r| r.measured_rows(&json))
    }

    fn add_binding(
        self: Pin<&mut Self>,
        device: &QString,
        control: &QString,
        mode: &QString,
        to: &QString,
        kind: &QString,
    ) -> QString {
        let args = [device, control, mode, to, kind].map(QString::to_string);
        self.step(|r| r.add_binding(&args[0], &args[1], &args[2], &args[3], &args[4]))
    }

    fn place_control(
        self: Pin<&mut Self>,
        device: &QString,
        control: &QString,
        x: i32,
        y: i32,
    ) -> QString {
        let (device, control) = (device.to_string(), control.to_string());
        self.step(|r| r.place_control(&device, &control, x, y))
    }

    fn move_binding(self: Pin<&mut Self>, start: &QString, earlier: bool) -> QString {
        let start = start.to_string();
        self.step(|r| r.move_binding(&start, earlier))
    }

    fn binding_move_reason(&self, start: &QString, earlier: bool) -> QString {
        let start = start.to_string();
        qs(&self.read(|r| r.binding_move_reason(&start, earlier)))
    }

    fn gate_device(&self, start: &QString) -> QString {
        let start = start.to_string();
        qs(&self.read(|r| r.gate_device(&start)))
    }

    // ---- FRAMES hook (pf9/frames): the labelled frames ------------------------------------

    fn select_frame(self: Pin<&mut Self>, id: &QString, add: bool) -> QString {
        let id = id.to_string();
        self.step(|r| r.select_frame(&id, add))
    }

    fn add_frame(
        self: Pin<&mut Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        label: &QString,
    ) -> QString {
        let label = label.to_string();
        self.step(|r| r.add_frame(x, y, width, height, &label))
    }

    fn move_frame(self: Pin<&mut Self>, id: &QString, x: i32, y: i32, alone: bool) -> QString {
        let id = id.to_string();
        self.step(|r| r.move_frame(&id, x, y, alone))
    }

    fn resize_frame(
        self: Pin<&mut Self>,
        id: &QString,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> QString {
        let id = id.to_string();
        self.step(|r| r.resize_frame(&id, x, y, width, height))
    }

    fn rename_frame(self: Pin<&mut Self>, id: &QString, label: &QString) -> QString {
        let (id, label) = (id.to_string(), label.to_string());
        self.step(|r| r.rename_frame(&id, &label))
    }

    fn delete_frame(self: Pin<&mut Self>, id: &QString) -> QString {
        let id = id.to_string();
        self.step(|r| r.delete_frame(&id))
    }
}

#[cfg(test)]
mod tests {
    use gremlin_core::notices::Topic;

    /// C cleanup (EDBACK gap): the window follows the main window's mode pick, so the gates
    /// of a stopped profile follow it. Fails on the old code: no such topic.
    #[test]
    fn the_window_follows_the_mode_the_main_window_shows() {
        assert!(super::TOPICS.contains(&Topic::ModeShown));
    }

    /// 16 S51, S135: an open editor follows a change of the Add Action Menu option. Fails on the
    /// old code: `ConfigChanged` was not followed, so the Action Library kept its old list.
    #[test]
    fn the_window_follows_the_options() {
        assert!(super::TOPICS.contains(&Topic::ConfigChanged));
    }

    /// NOBANDS-NEG-DROP (13 S174): the bridge says no point with "" and nothing else; a pair below
    /// 0, even (-1, -1), is a point. Fails on 0013c4124: the call took x and y as numbers and
    /// read a pair below 0 as no point.
    #[test]
    fn only_empty_text_is_no_point() {
        use gremlin_core::flow::Place;
        assert_eq!(super::place_from(""), None);
        assert_eq!(
            super::place_from(r#"{"x": -120, "y": -80}"#),
            Some(Place { x: -120, y: -80 })
        );
        assert_eq!(
            super::place_from(r#"{"x": -1, "y": -1}"#),
            Some(Place { x: -1, y: -1 })
        );
    }

    /// S157 (S2-B-PANEL-CHANGES-LIST): a change made in the Action Library window shows in
    /// the open panel at once. Fails on the old code: the topic is not followed.
    #[test]
    fn the_panel_follows_the_action_librarys_changes() {
        assert!(super::TOPICS.contains(&Topic::ActionLibraryChanged));
    }
}
