// SPDX-License-Identifier: GPL-3.0-only

//! The views (16 S55, S59, S62, S63, S102; LG18 89 a-99 a; the View contract 2.4): the
//! Overview, the first view of the Setup panel's View dropdown, which shows the checked parts of
//! the profile, and the control and device views opened from the Setup tree, each with its own
//! zoom, pan and selection.
//!
//! One owner: the list lives in the profile's model (`ProfileModel::views`, its own section of
//! the file, never a change: 94 a). The window's `view`, `zoom` and `selection` are the current
//! view's live copy; [`FlowEditor::keep_view`] writes them back after every call and loads the
//! current view when another profile opened. Nothing here makes an Undo step or a History
//! entry (2.5).

use std::collections::HashSet;

use gremlin_core::device_class::UUID_LOGICAL_DEVICE;
use gremlin_core::event::InputType;
use gremlin_core::flow::{FlowGraph, Hidden, ViewKind, ViewRecord, Views};
use gremlin_core::health::Facts;
use gremlin_core::profile_model::{normalize_uuid, ProfileModel};
use serde_json::{json, Value};

use super::chart::start_control;
use super::setup::{self, Lookup};
use super::{lights, FlowEditor, Out, Selection, View, NO_PROFILE, ZOOM_PERCENT};
use crate::backends::flow_editor::{SetupControl, SetupSource};

/// The Overview's view id.
pub const OVERVIEW: &str = "overview";
/// The Overview's name in the dropdown.
pub const OVERVIEW_NAME: &str = "Overview";
/// Closing the Overview (99 a).
pub const OVERVIEW_STAYS: &str = "The Overview can't be closed.";

/// What the window keeps beside the model's views: the profile they were loaded from, the pan
/// QML last told, and the serial QML applies a pan by (it goes up at each switch, open, close
/// and load).
#[derive(Debug, Default)]
pub(super) struct Live {
    loaded: Option<u64>,
    pan: (i32, i32),
    serial: u64,
}

impl View {
    /// The Overview with everything checked.
    pub fn everything() -> View {
        View::Overview {
            hidden: Hidden::default(),
        }
    }

    /// The Overview with nothing hidden (the layout's `Shown::Everything`).
    pub fn is_everything(&self) -> bool {
        matches!(self, View::Overview { hidden } if *hidden == Hidden::default())
    }
}

fn view_of(kind: &ViewKind) -> View {
    match kind {
        ViewKind::Overview(hidden) => View::Overview {
            hidden: hidden.clone(),
        },
        ViewKind::Device { device } => View::Control {
            device: normalize_uuid(device),
            control: String::new(),
        },
        ViewKind::Control { device, control } => View::Control {
            device: normalize_uuid(device),
            control: control.clone(),
        },
    }
}

fn kind_of(view: &View) -> ViewKind {
    match view {
        View::Overview { hidden } => ViewKind::Overview(hidden.clone()),
        View::Control { device, control } if control.is_empty() => ViewKind::Device {
            device: device.clone(),
        },
        View::Control { device, control } => ViewKind::Control {
            device: device.clone(),
            control: control.clone(),
        },
    }
}

fn overview_record() -> ViewRecord {
    ViewRecord {
        kind: ViewKind::Overview(Hidden::default()),
        zoom: 100,
        pan: (0, 0),
        select: Vec::new(),
    }
}

fn no_view(view: &str) -> String {
    format!("No open view is called {view}.")
}

fn no_row(row: &str) -> String {
    format!("No row {row}.")
}

/// A view id as the window spells it: `overview`, `<device>/` or `<device>/<control>`, the
/// device normalized (a file may spell it otherwise).
fn spelled(id: &str) -> String {
    match id.split_once('/') {
        Some((device, control)) => format!("{}/{control}", normalize_uuid(device)),
        None => id.trim().to_lowercase(),
    }
}

fn is(record: &ViewRecord, id: &str) -> bool {
    spelled(&record.id()) == id
}

/// The view a Setup row opens (93 a): a device row its device view, a control row its control
/// view; None for any other row.
fn row_kind(row: &str) -> Option<ViewKind> {
    let (device, control) = row.split_once('/')?;
    if device.is_empty() || ["mode", "output", "unbound", "unbound-mode"].contains(&device) {
        return None;
    }
    let device = normalize_uuid(device);
    if control.is_empty() {
        return Some(ViewKind::Device { device });
    }
    let (kind, id) = setup::parse_control(control)?;
    Some(ViewKind::Control {
        device,
        control: setup::control_text(kind, id),
    })
}

/// Whether the Overview's checks show a control (`device` normalized) in `mode` ("" for any).
pub(super) fn checked(hidden: &Hidden, device: &str, control: &str, mode: &str) -> bool {
    !hidden.devices.iter().any(|d| normalize_uuid(d) == device)
        && !hidden
            .controls
            .iter()
            .any(|(d, c)| normalize_uuid(d) == device && c == control)
        && (mode.is_empty() || !hidden.modes.iter().any(|m| m == mode))
}

/// The group a control is listed under in the Setup tree: the words of `setup.rs`'s groups
/// ("Axes (3)"), which a group row's id carries (`<uuid>#Axes`, contract 2.6).
fn group_word(kind: InputType) -> &'static str {
    match kind {
        InputType::JoystickAxis => "Axes",
        InputType::JoystickButton => "Buttons",
        InputType::JoystickHat => "Hats",
        InputType::Keyboard => "Keys",
        _ => "Other",
    }
}

/// What a check's row expands to: every device of the tree with its controls (all of them,
/// whatever Find and the filter show) and the profile's modes.
#[derive(Debug, Default)]
pub(super) struct Parts {
    /// (device, [(group word, control text)]).
    pub devices: Vec<(String, Vec<(&'static str, String)>)>,
    pub modes: Vec<String>,
}

impl Parts {
    pub(super) fn of(source: &SetupSource, model: &ProfileModel, facts: &dyn Facts) -> Parts {
        let listed = |controls: &[SetupControl]| {
            controls
                .iter()
                .map(|c| {
                    let text = setup::control_text(c.input_type, i64::from(c.index));
                    (group_word(c.input_type), text)
                })
                .collect::<Vec<_>>()
        };
        let mut devices: Vec<_> = setup::tree_devices(source, model, facts)
            .iter()
            .map(|d| (d.guid.clone(), listed(&d.controls)))
            .collect();
        devices.push((normalize_uuid(UUID_LOGICAL_DEVICE), listed(&source.logical)));
        Parts {
            devices,
            modes: model.mode_list().iter().map(|m| m.name.clone()).collect(),
        }
    }

    fn controls(&self, device: &str) -> Option<&[(&'static str, String)]> {
        self.devices
            .iter()
            .find(|(d, _)| d == device)
            .map(|(_, c)| c.as_slice())
    }
}

/// A device's controls on (shown) or off: in a hidden device, on un-hides the device and hides
/// its other controls; off leaves it hidden.
fn set_controls(h: &mut Hidden, device: &str, all: &[String], these: &[String], on: bool) {
    if h.devices.iter().any(|d| d == device) {
        if on {
            h.devices.retain(|d| d != device);
            for c in all.iter().filter(|c| !these.contains(c)) {
                let pair = (device.to_owned(), c.clone());
                if !h.controls.contains(&pair) {
                    h.controls.push(pair);
                }
            }
        }
        return;
    }
    if on {
        h.controls
            .retain(|(d, c)| !(d == device && these.contains(c)));
    } else {
        for c in these {
            let pair = (device.to_owned(), c.clone());
            if !h.controls.contains(&pair) {
                h.controls.push(pair);
            }
        }
    }
}

/// The Overview's checks after `row` was checked `on` (None toggles: a row that is on turns off,
/// one off or partly on turns on); None when there is no such row (rows as contract 2.6).
pub(super) fn check_rows(
    hidden: &Hidden,
    row: &str,
    on: Option<bool>,
    parts: &Parts,
) -> Option<Hidden> {
    let mut h = hidden.clone();
    for d in &mut h.devices {
        *d = normalize_uuid(d);
    }
    for (d, _) in &mut h.controls {
        *d = normalize_uuid(d);
    }
    let toggle = |is_on: bool| on.unwrap_or(!is_on);
    let known_mode = |name: &str| parts.modes.iter().any(|m| m == name);
    if row == "modes" {
        if toggle(h.modes.is_empty()) {
            h.modes.clear();
        } else {
            h.modes.clone_from(&parts.modes);
        }
    } else if row == "unbound" {
        h.unbound = !toggle(!h.unbound);
    } else if let Some(mode) = row.strip_prefix("mode/") {
        if !known_mode(mode) {
            return None;
        }
        let is_on = !h.modes.iter().any(|m| m == mode);
        h.modes.retain(|m| m != mode);
        if !toggle(is_on) {
            h.modes.push(mode.to_owned());
        }
    } else if let Some(mode) = row.strip_prefix("unbound-mode/") {
        if !known_mode(mode) {
            return None;
        }
        let is_on = !h.unbound_modes.iter().any(|m| m == mode);
        h.unbound_modes.retain(|m| m != mode);
        if !toggle(is_on) {
            h.unbound_modes.push(mode.to_owned());
        }
    } else {
        let (device, these) = match (row.split_once('#'), row.split_once('/')) {
            (Some((device, word)), _) => {
                let device = normalize_uuid(device);
                let these: Vec<String> = parts
                    .controls(&device)?
                    .iter()
                    .filter(|(w, _)| *w == word)
                    .map(|(_, c)| c.clone())
                    .collect();
                if these.is_empty() {
                    return None;
                }
                (device, Some(these))
            }
            (None, Some((device, ""))) => (normalize_uuid(device), None),
            (None, Some((device, control))) => {
                let (kind, id) = setup::parse_control(control)?;
                (
                    normalize_uuid(device),
                    Some(vec![setup::control_text(kind, id)]),
                )
            }
            (None, None) => return None,
        };
        let all: Vec<String> = parts
            .controls(&device)?
            .iter()
            .map(|(_, c)| c.clone())
            .collect();
        let device_hidden = h.devices.contains(&device);
        match these {
            None => {
                let is_on = !device_hidden && !h.controls.iter().any(|(d, _)| *d == device);
                let on = toggle(is_on);
                h.controls.retain(|(d, _)| *d != device);
                h.devices.retain(|d| *d != device);
                if !on {
                    h.devices.push(device);
                }
            }
            Some(these) => {
                if these.iter().any(|c| !all.contains(c)) {
                    return None;
                }
                let is_on = !device_hidden
                    && !these
                        .iter()
                        .any(|c| h.controls.contains(&(device.clone(), c.clone())));
                set_controls(&mut h, &device, &all, &these, toggle(is_on));
            }
        }
    }
    Some(h)
}

impl FlowEditor {
    /// The current view's record as the window holds it.
    fn live_record(&self) -> ViewRecord {
        ViewRecord {
            kind: kind_of(&self.view),
            zoom: self.zoom,
            pan: self.views.pan,
            select: self.selection.boxes.clone(),
        }
    }

    /// After every call (the bridge's `step`, `on_notice`): when the open profile is the one
    /// the views were loaded from, the live zoom, pan and selection go into its current view
    /// (only when they differ; never a change, 94 a); when another profile opened, its current
    /// view is loaded instead.
    pub(crate) fn keep_view(&mut self) {
        let record = self.live_record();
        let loaded = self.views.loaded;
        let same = self.read(|m| {
            if loaded != Some(m.id()) {
                return false;
            }
            let views = m.views();
            if views.list.get(views.current) != Some(&record) {
                let mut views = views.clone();
                let current = views.current;
                if let Some(at) = views.list.get_mut(current) {
                    *at = record;
                }
                m.set_views(views);
            }
            true
        });
        match same {
            None => self.views.loaded = None,
            Some(false) => self.load_view(),
            Some(true) => {}
        }
    }

    /// The open profile's current view into the window: its kind, zoom and selection; its pan
    /// goes to QML through `views_json` (the serial goes up).
    fn load_view(&mut self) {
        let Some((id, record)) = self.read(|m| {
            let views = m.views();
            let record = views.list.get(views.current).cloned();
            (m.id(), record.unwrap_or_else(overview_record))
        }) else {
            return;
        };
        self.views.loaded = Some(id);
        self.views.pan = record.pan;
        self.views.serial += 1;
        self.view = view_of(&record.kind);
        self.zoom = record.zoom.clamp(ZOOM_PERCENT.0, ZOOM_PERCENT.1);
        self.selection = Selection {
            boxes: record.select,
            ..Selection::default()
        };
        self.picked_mode.clear();
        self.pressed = None;
        self.refresh();
    }

    /// `f` over a copy of the open profile's views, kept when it answers Some.
    fn change_views<T>(
        &self,
        f: impl FnOnce(&mut Views, &ProfileModel) -> Option<T>,
    ) -> Option<Option<T>> {
        self.read(|m| {
            let mut views = m.views().clone();
            let out = f(&mut views, m)?;
            m.set_views(views);
            Some(out)
        })
    }

    /// The view `view` (an id of `views_json`) is shown; the one left keeps `pan` (QML's), the
    /// zoom and the selection.
    pub fn switch_view(&mut self, view: &str, pan: (i32, i32)) -> String {
        self.views.pan = pan;
        self.keep_view();
        let id = spelled(view);
        let switched = self.change_views(|views, _| {
            let at = views.list.iter().position(|r| is(r, &id))?;
            let switch = at != views.current;
            views.current = at;
            Some(switch)
        });
        match switched {
            None => self.refuse(NO_PROFILE.to_owned()),
            Some(None) => self.refuse(no_view(view)),
            Some(Some(switch)) => {
                if switch {
                    self.load_view();
                }
                String::new()
            }
        }
    }

    /// Double-click or Open View on a Setup row (93 a): its view is switched to when open,
    /// else added at the end of the dropdown (97 a); the view left keeps `pan`.
    pub fn open_view(&mut self, row: &str, pan: (i32, i32)) -> String {
        let Some(kind) = row_kind(row) else {
            return self.refuse(no_row(row));
        };
        self.views.pan = pan;
        if self.open_kind(kind) {
            String::new()
        } else {
            self.refuse(NO_PROFILE.to_owned())
        }
    }

    /// Shows the view of `kind`, added at the end when it isn't open; false with no profile.
    fn open_kind(&mut self, kind: ViewKind) -> bool {
        self.keep_view();
        let record = ViewRecord {
            kind,
            zoom: 100,
            pan: (0, 0),
            select: Vec::new(),
        };
        let id = spelled(&record.id());
        let switched = self.change_views(|views, _| {
            let at = match views.list.iter().position(|r| is(r, &id)) {
                Some(at) => at,
                None => {
                    views.list.push(record);
                    views.list.len() - 1
                }
            };
            let switch = at != views.current;
            views.current = at;
            Some(switch)
        });
        if switched.flatten() == Some(true) {
            self.load_view();
        }
        switched.is_some()
    }

    /// × on a view (99 a): it leaves the dropdown; closing the view shown shows the Overview.
    pub fn close_view(&mut self, view: &str) -> String {
        let id = spelled(view);
        if id == OVERVIEW {
            return self.refuse(OVERVIEW_STAYS.to_owned());
        }
        self.keep_view();
        let closed = self.change_views(|views, _| {
            let at = views.list.iter().position(|r| is(r, &id))?;
            let shown = at == views.current;
            views.list.remove(at);
            if shown {
                views.current = 0;
            } else if at < views.current {
                views.current -= 1;
            }
            Some(shown)
        });
        match closed {
            None => self.refuse(NO_PROFILE.to_owned()),
            Some(None) => self.refuse(no_view(view)),
            Some(Some(shown)) => {
                if shown {
                    self.load_view();
                }
                String::new()
            }
        }
    }

    /// A checkbox of the Overview (S62, 95 a; rows as contract 2.6): `state` "on", "off", or ""
    /// to toggle. It changes the Overview from any view; the map is drawn again when the
    /// Overview is shown.
    pub fn check(&mut self, row: &str, state: &str) -> String {
        let on = match state {
            "on" => Some(true),
            "off" => Some(false),
            "" => None,
            _ => return self.refuse(format!("No checkbox state {state}.")),
        };
        self.keep_view();
        let source = self.env.setup_source();
        let known = self.known();
        let checked = self.change_views(|views, m| {
            let first = views.list.first_mut()?;
            let ViewKind::Overview(hidden) = &first.kind else {
                return None;
            };
            let parts = Parts::of(&source, m, known.facts());
            let hidden = check_rows(hidden, row, on, &parts)?;
            first.kind = ViewKind::Overview(hidden.clone());
            Some((hidden, views.current == 0))
        });
        match checked {
            None => self.refuse(NO_PROFILE.to_owned()),
            Some(None) => self.refuse(no_row(row)),
            Some(Some((hidden, shown))) => {
                if shown {
                    self.view = View::Overview { hidden };
                    self.refresh();
                }
                String::new()
            }
        }
    }

    /// A pan ended (QML's `panX/panY`): kept with the view shown, so a Save writes it.
    pub fn keep_pan(&mut self, pan: (i32, i32)) {
        self.views.pan = pan;
        self.keep_view();
    }

    /// The View dropdown (contract 2.4): the views in the order opened, the Overview first.
    pub fn views_json(&self) -> String {
        let known = self.known();
        let facts = known.facts();
        let rows = self.read(|m| {
            let m: &ProfileModel = m;
            let views = m.views();
            let named: Vec<(String, String)> = views
                .list
                .iter()
                .map(|r| view_names(m, facts, &r.kind))
                .collect();
            let rows: Vec<Value> = views
                .list
                .iter()
                .zip(&named)
                .map(|(r, (name, device_name))| {
                    let shared = named.iter().filter(|(n, _)| n == name).count() > 1;
                    let (kind, name) = match &r.kind {
                        ViewKind::Overview(_) => ("overview", name.clone()),
                        ViewKind::Device { .. } => ("device", name.clone()),
                        ViewKind::Control { .. } if shared => {
                            ("control", format!("{name} · {device_name}"))
                        }
                        ViewKind::Control { .. } => ("control", name.clone()),
                    };
                    json!({
                        "id": r.id(),
                        "kind": kind,
                        "name": name,
                        "closable": kind != "overview",
                    })
                })
                .collect();
            let current = views.list.get(views.current).map(ViewRecord::id);
            (current.unwrap_or_else(|| OVERVIEW.to_owned()), rows)
        });
        let (current, rows) = rows.unwrap_or_else(|| {
            let row = json!({"id": OVERVIEW, "kind": "overview", "name": OVERVIEW_NAME,
                             "closable": false});
            (OVERVIEW.to_owned(), vec![row])
        });
        json!({
            "current": current,
            "serial": self.views.serial,
            "zoom": self.zoom,
            "panX": self.views.pan.0,
            "panY": self.views.pan.1,
            "views": rows,
        })
        .to_string()
    }

    /// Shows one control (16 S59, S63; 13 S162): its view is opened or switched to (97 a), "" when
    /// shown, else `{"error", "code"}`. `control` is R5's text or the control's shown name on
    /// that device, any case; `device` is its id or its shown name (`device_match::find`).
    pub fn show_control(&mut self, device: &str, control: &str, mode: &str) -> String {
        let source = self.env.setup_source();
        let known = self.known();
        let found = self
            .read(|m| setup::find_control(&source, m, known.facts(), device, control))
            .unwrap_or_else(|| Lookup::Missing(NO_PROFILE.to_owned()));
        match found {
            Lookup::One(device, text) => {
                self.setup.selected = format!("{device}/{text}");
                self.open_kind(ViewKind::Control {
                    device,
                    control: text,
                });
                mode.clone_into(&mut self.picked_mode);
                self.pressed = None;
                self.refresh();
                String::new()
            }
            Lookup::Missing(sentence) => {
                json!({"error": sentence, "code": "not_found"}).to_string()
            }
            Lookup::Several(sentence) => json!({"error": sentence, "code": "bad_args"}).to_string(),
        }
    }

    /// View › Show Everything (16 S63, 98 a): the Overview with everything checked; the other
    /// views stay open.
    pub fn show_everything(&mut self) -> String {
        self.keep_view();
        let kept = self.change_views(|views, _| {
            let first = views.list.first_mut()?;
            first.kind = ViewKind::Overview(Hidden::default());
            views.current = 0;
            Some(())
        });
        if kept.flatten().is_some() {
            self.load_view();
        } else {
            self.view = View::everything();
            self.picked_mode.clear();
            self.pressed = None;
            self.refresh();
        }
        String::new()
    }

    /// A Setup row clicked (92 a; R5's ids): it is selected; a control the map draws has its
    /// boxes selected and brought into view, as press to find does. A device, mode or output
    /// row only selects.
    pub fn setup_select(&mut self, row: &str) -> String {
        if row.starts_with("mode/") || row.starts_with("output/") {
            row.clone_into(&mut self.setup.selected);
            return String::new();
        }
        let Some((device, control)) = row.split_once('/') else {
            return self.refuse(no_row(row));
        };
        if control.is_empty() {
            self.setup.selected = format!("{}/", normalize_uuid(device));
            return String::new();
        }
        let source = self.env.setup_source();
        let known = self.known();
        let found = self
            .read(|m| setup::find_control(&source, m, known.facts(), device, control))
            .unwrap_or_else(|| Lookup::Missing(NO_PROFILE.to_owned()));
        let (device, control) = match found {
            Lookup::One(device, text) => (device, text),
            Lookup::Missing(sentence) | Lookup::Several(sentence) => return self.refuse(sentence),
        };
        self.setup.selected = format!("{device}/{control}");
        if self.shows(&device, &control) {
            self.select_control(&device, &control);
        }
        String::new()
    }

    /// The control's drawn starts are selected and found (`Out::Found`, press to find's way of
    /// bringing it into view); nothing when none is drawn.
    fn select_control(&mut self, device: &str, control: &str) {
        let Some(drawn) = self.with_chart(|c| c.drawn.clone()) else {
            return;
        };
        let starts: Vec<String> = self
            .read(|m| {
                FlowGraph::of(m.document())
                    .starts()
                    .iter()
                    .filter(|s| normalize_uuid(&s.device) == device && start_control(s) == control)
                    .map(|s| s.start.clone())
                    .filter(|id| drawn.contains(id))
                    .collect()
            })
            .unwrap_or_default();
        if starts.is_empty() {
            return;
        }
        self.selection = Selection {
            boxes: starts,
            ..Selection::default()
        };
        self.found = Some(lights::found_json(device, control));
        self.out.push(Out::Found);
    }

    /// The Overview's hidden parts while it is shown, for the Setup tree's checkboxes.
    pub(super) fn overview_checks(&self) -> Option<&Hidden> {
        match &self.view {
            View::Overview { hidden } => Some(hidden),
            View::Control { .. } => None,
        }
    }
}

/// A view's name in the dropdown and its device's name.
fn view_names(m: &ProfileModel, facts: &dyn Facts, kind: &ViewKind) -> (String, String) {
    let device_name = |device: &str| {
        let device = normalize_uuid(device);
        setup::device_name(facts, &device, &setup::held_name(m.document(), &device))
    };
    match kind {
        ViewKind::Overview(_) => (OVERVIEW_NAME.to_owned(), String::new()),
        ViewKind::Device { device } => (device_name(device), device_name(device)),
        ViewKind::Control { device, control } => {
            let label = setup::parse_control(control).map_or_else(
                || control.clone(),
                |(k, id)| setup::control_label(facts, &normalize_uuid(device), k, id),
            );
            (label, device_name(device))
        }
    }
}

/// What the Overview's checks show: the devices of the bindings shown, the modes shown and the
/// bindings shown (the status bar, 16 S66).
pub(super) fn shown_counts(
    model: &ProfileModel,
    hidden: &Hidden,
) -> (HashSet<String>, usize, usize) {
    let graph = FlowGraph::of(model.document());
    let starts: Vec<_> = graph
        .starts()
        .iter()
        .filter(|s| {
            checked(
                hidden,
                &normalize_uuid(&s.device),
                &start_control(s),
                &s.mode,
            )
        })
        .collect();
    let devices = starts.iter().map(|s| normalize_uuid(&s.device)).collect();
    let modes = model
        .mode_list()
        .iter()
        .filter(|m| !hidden.modes.contains(&m.name))
        .count();
    (devices, modes, starts.len())
}
