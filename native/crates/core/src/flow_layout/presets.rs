// SPDX-License-Identifier: GPL-3.0-only

//! The four layouts (63 a: Left to Right, Top to Bottom, Bands by Mode, Bands by Device) and
//! what Reset Layout returns to (62 a). A layout is Tidy's walk in the shape of
//! [`LayoutInput::preset`]: Left to Right and Top to Bottom are the shapes
//! [`arrange`](super::arrange) lays out items with no place in; both Bands shapes are Left to
//! Right with each band's blocks stacked in a titled frame ([`Band`]), the mode's (in Manage
//! Modes' order) or the device's (in the order the walk meets them). A band's blocks keep
//! their own shape; only where each block stands changes.

use std::collections::{HashMap, HashSet};

use super::{tidy, Laid, LayoutInput, CHIP, UNDER_ROW};
use crate::flow::{self, BoxId, Gate, Item, Place};
use crate::profile_model::normalize_uuid;

/// The shape a layout gives the chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Preset {
    #[default]
    LeftToRight,
    TopToBottom,
    BandsByMode,
    BandsByDevice,
}

impl Preset {
    /// Every preset, in the menus' order.
    pub const ALL: [Preset; 4] = [
        Preset::LeftToRight,
        Preset::TopToBottom,
        Preset::BandsByMode,
        Preset::BandsByDevice,
    ];

    /// The option value and the declared action's `preset` argument.
    pub fn key(self) -> &'static str {
        match self {
            Preset::LeftToRight => "left-to-right",
            Preset::TopToBottom => "top-to-bottom",
            Preset::BandsByMode => "bands-by-mode",
            Preset::BandsByDevice => "bands-by-device",
        }
    }

    pub fn of_key(key: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.key() == key)
    }

    /// The menu words, and the end of the Undo label ("Layout: Left to Right").
    pub fn label(self) -> &'static str {
        match self {
            Preset::LeftToRight => "Left to Right",
            Preset::TopToBottom => "Top to Bottom",
            Preset::BandsByMode => "Bands by Mode",
            Preset::BandsByDevice => "Bands by Device",
        }
    }
}

/// What a band of a Bands layout groups by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandKind {
    Mode,
    Device,
}

impl BandKind {
    /// The `band` attribute of a saved frame.
    pub fn key(self) -> &'static str {
        match self {
            BandKind::Mode => "mode",
            BandKind::Device => "device",
        }
    }

    pub fn of_key(key: &str) -> Option<BandKind> {
        match key.trim() {
            "mode" => Some(BandKind::Mode),
            "device" => Some(BandKind::Device),
            _ => None,
        }
    }
}

/// One titled frame of a Bands layout: its label (the mode's name, or the device's uuid, which
/// the editor swaps for the device's name) and its rectangle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Band {
    pub label: String,
    pub band: BandKind,
    pub rect: (i32, i32, i32, i32),
}

/// The room round a band's blocks, and the title's above them.
const PAD: i32 = 16;
const HEAD: i32 = 36;
const BAND_GAP: i32 = 24;

/// The layout of what the view shows (`which` None) or of the items named, in `input.preset`'s
/// shape: Tidy's saved places, and for a Bands preset the frames round each band.
pub fn lay_out_preset(
    input: &LayoutInput,
    which: Option<&[&str]>,
) -> (Vec<(BoxId, Place)>, Vec<Band>) {
    let places = tidy(input, which);
    let kind = match input.preset {
        Preset::BandsByMode => BandKind::Mode,
        Preset::BandsByDevice => BandKind::Device,
        Preset::LeftToRight | Preset::TopToBottom => return (places, Vec::new()),
    };
    bands(input, places, kind)
}

/// One block of the layout: what moves together.
struct Unit {
    ids: Vec<BoxId>,
    /// The mode the block lives in, by the order of the modes.
    mode: usize,
    /// The band it goes in: a mode's index or a device; None for what no band holds (a mode's
    /// loose boxes in Bands by Device, an inherited chip).
    key: Option<String>,
    rect: (i32, i32, i32, i32),
}

fn bands(
    input: &LayoutInput,
    mut places: Vec<(BoxId, Place)>,
    kind: BandKind,
) -> (Vec<(BoxId, Place)>, Vec<Band>) {
    // Where Tidy put everything, as the chart draws it.
    let mut placed = input.placed.clone();
    for (id, at) in &places {
        placed.insert(id.clone(), *at);
    }
    let laid_with = LayoutInput {
        graph: input.graph,
        modes: input.modes,
        shown: input.shown.clone(),
        placed: &placed,
        lanes: input.lanes,
        heights: input.heights,
        sizes: input.sizes,
        central: input.central,
        grid: input.grid,
        preset: Preset::LeftToRight,
        unbound: input.unbound,
    };
    let laid = super::lay_out(&laid_with);
    let devices: HashMap<&str, String> = input
        .graph
        .starts()
        .iter()
        .map(|s| (s.start.as_str(), normalize_uuid(&s.device)))
        .collect();
    let moved: HashSet<&str> = places.iter().map(|(id, _)| id.as_str()).collect();
    let mut units: Vec<Unit> = Vec::new();
    let mut at_unit: HashMap<String, usize> = HashMap::new();
    for (id, _) in &places {
        let (name, mode, key) = match flow::item_of(id) {
            Item::Gate { .. } => continue,
            Item::Chip { mode } => {
                let index = laid.modes.iter().position(|g| g.mode == mode).unwrap_or(0);
                (format!("chip/{mode}"), index, None)
            }
            Item::Box(_) => {
                let Some(member) = laid.members.get(id) else {
                    continue;
                };
                match &member.binding {
                    Some(start) => {
                        let key = match kind {
                            BandKind::Mode => Some(member.mode.to_string()),
                            BandKind::Device => devices.get(start.as_str()).cloned(),
                        };
                        (start.clone(), member.mode, key)
                    }
                    None => {
                        let key = (kind == BandKind::Mode).then(|| member.mode.to_string());
                        (format!("rest/{}", member.mode), member.mode, key)
                    }
                }
            }
            _ => continue,
        };
        // A chip stands over the first block of its mode in a Mode band.
        let key = match (&key, flow::item_of(id), kind) {
            (None, Item::Chip { .. }, BandKind::Mode) => Some(mode.to_string()),
            _ => key,
        };
        let at = *at_unit.entry(name).or_insert_with(|| {
            units.push(Unit {
                ids: Vec::new(),
                mode,
                key,
                rect: (0, 0, 0, 0),
            });
            units.len() - 1
        });
        units[at].ids.push(id.clone());
    }
    for unit in &mut units {
        unit.rect = rect_of(&laid, &unit.ids, &moved);
    }
    if units.iter().all(|u| u.key.is_none()) {
        return (places, Vec::new());
    }
    let (left, top) = units.iter().fold((i32::MAX, i32::MAX), |(x, y), u| {
        (x.min(u.rect.0), y.min(u.rect.1))
    });
    // The bands in order: by mode, or by the first block of each device; then what no band holds.
    let mut keys: Vec<String> = Vec::new();
    for unit in &units {
        if let Some(key) = &unit.key {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
    }
    if kind == BandKind::Mode {
        keys.sort_by_key(|k| k.parse::<usize>().unwrap_or(usize::MAX));
    }
    let mut groups: Vec<(Option<String>, Vec<usize>)> =
        keys.into_iter().map(|k| (Some(k), Vec::new())).collect();
    groups.push((None, Vec::new()));
    for (index, unit) in units.iter().enumerate() {
        if let Some(group) = groups.iter_mut().find(|(k, _)| *k == unit.key) {
            group.1.push(index);
        }
    }
    let mut out: Vec<Band> = Vec::new();
    let mut shift: HashMap<String, (i32, i32)> = HashMap::new();
    let mut y = top;
    for (key, members) in &mut groups {
        if members.is_empty() {
            continue;
        }
        if kind == BandKind::Device {
            members.sort_by_key(|i| (units[*i].mode, *i));
        }
        let framed = key.is_some();
        let x = if framed { left + PAD } else { left };
        let band_top = y;
        let mut cursor = if framed { y + HEAD } else { y };
        let mut widest = 0;
        for index in members.iter() {
            let unit = &units[*index];
            let (ux, uy, uw, uh) = unit.rect;
            for id in &unit.ids {
                shift.insert(id.clone(), (x - ux, cursor - uy));
            }
            cursor += uh + UNDER_ROW;
            widest = widest.max(uw);
        }
        let bottom = cursor - UNDER_ROW + if framed { PAD } else { 0 };
        if let Some(key) = key {
            let label = match kind {
                BandKind::Mode => key
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| laid.modes.get(i))
                    .map(|g| g.mode.clone())
                    .unwrap_or_default(),
                BandKind::Device => key.clone(),
            };
            out.push(Band {
                label,
                band: kind,
                rect: (left, band_top, widest + 2 * PAD, bottom - band_top),
            });
        }
        y = bottom + BAND_GAP;
    }
    for (id, at) in &mut places {
        if let (Some((dx, dy)), Some(drawn)) = (shift.get(id), laid.drawn_place(id)) {
            let to = Place {
                x: drawn.x + dx,
                y: drawn.y + dy,
            };
            if let Some(saved) = laid.saved_place(id, to) {
                *at = saved;
            }
        }
    }
    (places, out)
}

/// The rectangle the items `ids` cover as `laid` draws them (a start with its gates, a chip at
/// its size): x, y, w, h.
fn rect_of(laid: &Laid, ids: &[BoxId], moved: &HashSet<&str>) -> (i32, i32, i32, i32) {
    let mut low = (i32::MAX, i32::MAX);
    let mut high = (i32::MIN, i32::MIN);
    let mut take = |at: Place, w: i32, h: i32| {
        low = (low.0.min(at.x), low.1.min(at.y));
        high = (high.0.max(at.x + w), high.1.max(at.y + h));
    };
    for id in ids.iter().filter(|id| moved.contains(id.as_str())) {
        if let Some(at) = laid.drawn_place(id) {
            let size = match flow::item_of(id) {
                Item::Chip { .. } => CHIP,
                _ => laid.size_of(id),
            };
            take(at, size.w, size.h);
        }
        if let Some((mode, claim)) = laid.gates.get(id) {
            for (gate, at) in [(Gate::Mode, mode), (Gate::Claim, claim)] {
                let size = laid.size_of(&flow::gate_id(id, gate));
                take(*at, size.w, size.h);
            }
        }
    }
    if low.0 > high.0 {
        return (0, 0, 0, 0);
    }
    (low.0, low.1, high.0 - low.0, high.1 - low.1)
}
