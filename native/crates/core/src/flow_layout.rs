// SPDX-License-Identifier: GPL-3.0-only

//! Places for the boxes of the Binding Flow Editor's chart (16 S69, S96, S99-S103, S121): the
//! canvas is one blank world plane, as in the Device Mapping Editor, with no mode bands
//! (D-16-WORLD-CANVAS, D-16-NO-BANDS), its origin (0, 0) the top left of the map: the first row's
//! top is [`TOP`], the first column's left [`LEFT`]. Items with no place are laid out in straight
//! rows going down: the modes in Manage Modes' order, in each its inherited chip, then its
//! bindings in the profile's order, each binding one block (its start, the control's box, at the
//! left, its Mode and Claim gates beside it, 16 S70, S71, then each box by its depth from the
//! control, left to right, 16 S99), then the mode's boxes that belong to no binding. Same input,
//! same output: nothing here reads a clock, a random number or the order of a hash map.
//!
//! A saved place (16 S96) is a point on the world plane: an item with one is drawn there,
//! wherever that is, and nothing else moves it. An item with no place is laid out once (16 S99),
//! never over an item that has one: the unplaced boxes of a binding whose control box has a place
//! from that control box, every other block on the next free row below the lowest drawn item
//! ([`Laid::next_row`]), from the left edge. There is one layout for every view: the view of one
//! control and a row's hover picture are the view of everything with the rest left out
//! ([`keep_shown`]), the same places, one world. A gate's saved place is measured from its
//! start's drawn place, so the gates follow their control box (D-16-MOVE-ANY);
//! [`Laid::saved_place`] turns a drawn place into the saved one (the same point for every other
//! item); [`tidy`] answers saved places.
//!
//! Items that come from another profile ([`arrival_shift`]) keep their shape and land as one
//! block on the first free rows below everything.
//!
//! Parts: `lanes` which modes and bindings a view draws and what a mode inherits, `order`
//! which block each box is laid out in, how deep it sits and which connections lead back round a
//! loop (the chart's and History's loop mark, 16 S79), `arrange` the rows of a block, Align and
//! Distribute.

mod arrange;
mod arrival;
pub mod central;
pub mod joined;
mod lanes;
pub mod make_room; // LG8, LG10, LG7: what a resize moves and sizes together
mod order;
mod presets; // Reset Layout and the four layouts (62 a, 63 a)
pub mod unbound; // the one definition of unbound (69 a)

pub use central::{CentralGate, CentralRow, GateKind, GateRow};
pub use joined::Joined;
pub use presets::{lay_out_preset, Band, BandKind, Preset};

use std::collections::{HashMap, HashSet};

use crate::flow::grid::snap_up;
use crate::flow::{
    self, BoxId, ConnectionId, FlowGraph, Gate, Item, Lane, Place, SavedSize, StartRef,
};
use crate::profile_xml::{Binding, Mode, Profile};

/// A size in chart units (`flow::Size`, where the saved form keeps it).
pub use crate::flow::Size;
pub use arrange::{align, distribute};
pub use arrival::{arrival_shift, Arriving};

/// The Device Mapping Editor's Align choices (`deviceMap.align.*`, 16 S101): to the left, right,
/// top or bottom edge of the selection, or to its middle across (`Center`) or down (`Middle`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
    Top,
    Bottom,
    Center,
    Middle,
}

/// The Device Mapping Editor's Distribute choices (16 S101): equal gaps across or down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distribute {
    Horizontal,
    Vertical,
}

/// What a layout is made from.
pub struct LayoutInput<'a> {
    pub graph: &'a FlowGraph,
    /// The modes in Manage Modes' order (the profile's saved order: each parent before its
    /// children, `ProfileModel::mode_list`).
    pub modes: &'a [Mode],
    pub shown: Shown,
    /// The saved places of boxes, starts, gates and inherited chips (16 S96), by item id
    /// ([`flow::items`]), as [`places_of`] reads them.
    pub placed: &'a HashMap<BoxId, Place>,
    /// The `<lane>` of every box that has one (04 S14), as [`lanes_of`] reads them: the mode a
    /// lane box (one with a `<lane>`, reached by a connection or not) lives in (16 S69) and the
    /// binding it belongs to (the file's element, not a drawn strip).
    pub lanes: &'a HashMap<BoxId, Lane>,
    /// The height an item's lines need when it is taller than [`BOX`] (16 S324, S371: a box
    /// shows up to three value lines, the control box its own value lines, a gate its wrapped
    /// text, L24), by box, start or gate id (`<start>/mode`, `<start>/claim`), and a central
    /// box's head (`central/<id>`, its title, state and count lines; [`central::HEAD`] when not
    /// named). An item it doesn't name is `BOX.h`. A block's row step is its tallest drawn item
    /// plus the gap between rows (`ROW - BOX.h`), so a taller item moves the rows below it down;
    /// every item keeps the top of its row.
    pub heights: &'a HashMap<BoxId, i32>,
    /// The sizes the person gave items by dragging their handles (16, LG3 answer 31 a), by the
    /// same ids as `placed` ([`sizes_of`]): each side its own, a side not given automatic. An
    /// item's drawn size ([`Laid::sizes`]) is its saved width, else [`BOX`]'s, and its saved
    /// height, else the height its lines need (`heights`), at least `BOX.h`.
    pub sizes: &'a HashMap<BoxId, SavedSize>,
    /// The central boxes the person joined that have a saved place (16 S70; D-16-NO-BANDS,
    /// LEAD ADDENDUM 3 answer 2 a), each its place and size ([`central::joined_rects`]): new
    /// items, Tidy and imports keep off them, and [`Laid::next_row`] counts them.
    pub central: &'a [(Place, Size)],
    /// The grid a new block with no place starts on (16 S99, S340: the profile's
    /// `new_item_grid`, Snap to Grid; None: off): its first row's point is rounded up to it
    /// ([`snap_up`]), as [`Laid::next_row`] gives it.
    pub grid: Option<i32>,
    /// The shape items with no place are laid out in (N-LAYOUT, 63 a): Tidy and the first layout
    /// follow it ([`Preset`]).
    pub preset: Preset,
    /// Show Unbound Items (69 a), read only when `shown` is [`Shown::Control`] or
    /// [`Shown::Picked`]: the view of one control and the device view also keep every item no
    /// binding reaches, and the Overview keeps them while its Unbound check is on (the View pass,
    /// 2026-12-25), each mode group of Unbound by its own check (`unbound::keeps_free`).
    pub unbound: bool,
}

/// What the chart shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// Every binding and box.
    Everything,
    /// One control's bindings, in every mode (16 S63). `control` is the control as the
    /// `BindingId` writes it, "<input type> <input id>" from the file ("button 3", "axis 1",
    /// "key 285"); "" shows every control of the device ("Showing: T.16000M (4 controls)").
    Control { device: String, control: String },
    /// One binding, where the view of everything draws it: a row's hover picture (16 S121).
    Binding { start: BoxId },
    /// The Overview with some parts unchecked (16 S62, S63; the View pass, 2026-12-25): the view
    /// of everything less what [`Picked`] hides.
    Picked(Picked),
}

/// The Overview with some parts unchecked: what is HIDDEN (95 a: new parts arrive checked, so a
/// part no list names is shown).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picked {
    /// Device ids (profile spelling; compared with `normalize_uuid`).
    pub devices: Vec<String>,
    /// (device, "<input type> <input id>"), the control as the `BindingId` writes it.
    pub controls: Vec<(String, String)>,
    /// Mode names: the mode's bindings, boxes and chip are left out.
    pub modes: Vec<String>,
    /// Unbound's mode groups unchecked: the unbound items of these modes are left out.
    pub unbound_modes: Vec<String>,
}

/// A laid-out chart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Laid {
    /// The modes, in Manage Modes' order (16 S69), each with its inherited chip.
    pub modes: Vec<ModeGroup>,
    /// The drawn place (top left) of every shown box and start: a point on the world plane.
    pub places: HashMap<BoxId, Place>,
    /// The drawn size of every shown box, start, gate (`<start>/mode`, `<start>/claim`) and
    /// free control box that is not [`BOX`] ([`LayoutInput::sizes`], [`LayoutInput::heights`]);
    /// one not named is `BOX`. A central box's is its [`CentralGate::size`].
    pub sizes: HashMap<BoxId, Size>,
    /// The measured head height of each central box (`central/<id>` in
    /// [`LayoutInput::heights`]), for [`central::gather`]; one not named has [`central::HEAD`].
    pub heads: HashMap<String, i32>,
    /// Each shown start's Mode gate and Claim gate (16 S70, S71): their drawn places, each its
    /// saved place from the start's, else in the two columns after it. They follow the start
    /// when it is moved; a path with no Claim gate (16 S71) leaves the second place undrawn.
    pub gates: HashMap<BoxId /* start */, (Place, Place)>,
    /// The mode and the binding every shown box and start lives in.
    pub members: HashMap<BoxId, Member>,
    /// The drawn place of every shown free control box (16 S63, D-16-FREE-CONTROL), by its id:
    /// its saved place.
    pub free: HashMap<String, Place>,
    /// The connections drawn going back round a loop (16 S79: dashed with a loop mark): each
    /// connection the view of everything's walk meets that leads into a box on the way it came,
    /// when that stretch of the way has a Wait box in it. So the mark is on the connection the
    /// view draws right to left; a loop without a Wait box has none (Health and the Run name
    /// it).
    pub loop_backs: HashSet<ConnectionId>,
    /// The gates drawn once (the ones the person joined, `joined`), mode by mode: Mode, then
    /// Claim, then Pause.
    pub central: Vec<CentralGate>,
    /// The Pause gate of each path not in a Claim gate drawn once, while paused.
    pub pause_gates: HashMap<BoxId /* start */, Place>,
    /// A box's drawn x less its laid-out x (COLUMN while paused, else absent).
    pub shift_x: HashMap<BoxId, i32>,
    /// The central boxes the person placed that the layout kept off ([`LayoutInput::central`]):
    /// [`Laid::next_row`] counts them before the gates drawn once are gathered.
    pub joined: Vec<(Place, Size)>,
    /// The boxes moved right to make room for a box the program added to their row (16 S99,
    /// L16), each with its new place: the first layout keeps them (`ProfileModel::keep_room`).
    pub room: Vec<(BoxId, Place)>,
}

/// One mode of the chart (16 S69, S73, S74): its name and, for a child mode, the bindings of its
/// parents it runs and the dashed chip that names them. Not a strip: its items may be drawn
/// anywhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeGroup {
    pub mode: String,
    /// The bindings of its parent modes the mode runs, for the controls it has no bindings of
    /// its own for (16 S73, S74), in the profile's order; only the shown ones.
    pub inherited: Vec<StartRef>,
    /// Where the dashed chip that names them is drawn: its saved place, else laid out first in
    /// its mode's rows (D-16-MOVE-ANY); None when there are none.
    pub inherited_place: Option<Place>,
}

/// The mode and binding a shown box or start lives in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    /// Its mode: an index into [`Laid::modes`].
    pub mode: usize,
    /// The start whose block it is laid out in (a start is in its own); None: the mode's boxes
    /// that belong to no shown binding.
    pub binding: Option<BoxId>,
}

impl Laid {
    /// The saved place (16 S96) of a shown item drawn at `drawn`: a gate's from its start's drawn
    /// place, every other item's (a central box's too) the drawn point itself (the world plane,
    /// D-16-WORLD-CANVAS).
    /// None for an id this chart doesn't draw.
    pub fn saved_place(&self, id: &str, drawn: Place) -> Option<Place> {
        self.saved_place_beside(id, drawn, &HashMap::new())
    }

    /// [`saved_place`](Self::saved_place) of items moved together: `moved` holds the new drawn
    /// places of the others, so a gate whose start moves with it keeps its place from the start.
    pub fn saved_place_beside(
        &self,
        id: &str,
        drawn: Place,
        moved: &HashMap<String, Place>,
    ) -> Option<Place> {
        match flow::item_of(id) {
            // A box drawn one column right while paused (`shift_x`) keeps its place.
            Item::Box(id) => self.members.contains_key(id).then(|| Place {
                x: drawn.x - self.shift_x.get(id).copied().unwrap_or(0),
                y: drawn.y,
            }),
            Item::Gate { start, .. } => {
                self.gates.get(start)?;
                let from = moved
                    .get(start)
                    .or_else(|| self.places.get(start))
                    .copied()?;
                Some(Place {
                    x: drawn.x.saturating_sub(from.x),
                    y: drawn.y.saturating_sub(from.y),
                })
            }
            Item::Chip { mode } => self
                .modes
                .iter()
                .any(|group| group.mode == mode && group.inherited_place.is_some())
                .then_some(drawn),
            Item::Free { .. } => self.free.contains_key(id).then_some(drawn),
            // A central box's `<central-box x y>` is its drawn world point (16 S72).
            Item::Central { .. } => self.drawn_place(id).map(|_| drawn),
        }
    }

    /// The saved places of items drawn at new places, moved together (a drag of several, Align,
    /// Distribute): each by [`saved_place_beside`](Self::saved_place_beside) with the others.
    pub fn saved_places(&self, drawn: &[(String, Place)]) -> Vec<(String, Place)> {
        let moved: HashMap<String, Place> = drawn.iter().cloned().collect();
        drawn
            .iter()
            .filter_map(|(id, at)| Some((id.clone(), self.saved_place_beside(id, *at, &moved)?)))
            .collect()
    }

    /// Where a shown item is drawn: a box or start, a gate, a mode's inherited chip, a Mode or
    /// Claim central box (after [`central::gather`]; its Pause box follows its Claim box and is
    /// no item).
    pub fn drawn_place(&self, id: &str) -> Option<Place> {
        match flow::item_of(id) {
            Item::Box(id) => self.places.get(id).copied(),
            Item::Gate { start, gate } => {
                let (mode, claim) = self.gates.get(start)?;
                Some(match gate {
                    Gate::Mode => *mode,
                    Gate::Claim => *claim,
                })
            }
            Item::Chip { mode } => {
                self.modes
                    .iter()
                    .find(|group| group.mode == mode)?
                    .inherited_place
            }
            Item::Free { .. } => self.free.get(id).copied(),
            Item::Central { id } => self
                .central
                .iter()
                .find(|g| g.id == id && matches!(g.kind, GateKind::Mode | GateKind::Claim))
                .map(|g| g.place),
        }
    }

    /// The drawn size of a shown box, start, gate or free control box ([`Laid::sizes`]):
    /// [`BOX`] when it names none.
    pub fn size_of(&self, id: &str) -> Size {
        self.sizes.get(id).copied().unwrap_or(BOX)
    }

    /// The lowest bottom of everything drawn (boxes, starts, gates and free control boxes at
    /// their drawn sizes, the Pause gates, the gates drawn once and the placed central boxes,
    /// the inherited chips); None when nothing is drawn.
    pub fn lowest(&self) -> Option<i32> {
        let tall = |id: &str| self.size_of(id).h;
        let boxes = self
            .places
            .iter()
            .chain(self.free.iter())
            .map(|(id, at)| at.y.saturating_add(tall(id)));
        let gates = self
            .gates
            .iter()
            .flat_map(|(start, (mode, claim))| {
                [
                    mode.y
                        .saturating_add(tall(&flow::gate_id(start, Gate::Mode))),
                    claim
                        .y
                        .saturating_add(tall(&flow::gate_id(start, Gate::Claim))),
                ]
            })
            .chain(
                self.pause_gates
                    .values()
                    .map(|at| at.y.saturating_add(BOX.h)),
            );
        let central = self
            .central
            .iter()
            .map(|g| (g.place, g.size))
            .chain(self.joined.iter().copied())
            .map(|(place, size)| place.y.saturating_add(size.h));
        let chips = self
            .modes
            .iter()
            .filter_map(|group| group.inherited_place)
            .map(|at| at.y.saturating_add(CHIP.h));
        boxes.chain(gates).chain(central).chain(chips).max()
    }

    /// The next free row below the lowest drawn item, from the left edge (16 S99,
    /// D-16-NO-BANDS): `{LEFT, lowest bottom + UNDER_ROW}`, `{LEFT, TOP}` when nothing is drawn;
    /// on `grid` (the profile's [`ProfileModel::new_item_grid`](crate::profile_model::ProfileModel::new_item_grid))
    /// rounded up to its next line ([`snap_up`]). The one owner of where a new item with no
    /// drop point goes: a pending control box, a new binding, an import's block.
    pub fn next_row(&self, grid: Option<i32>) -> Place {
        let y = self
            .lowest()
            .map_or(TOP, |bottom| bottom.saturating_add(UNDER_ROW));
        snap_up(Place { x: LEFT, y }, grid)
    }
}

/// A gate's saved place when it is in its column after the start (16 S99): what a gate with no
/// place is drawn at, and what Tidy puts it back to (stored as none). Its column starts the gap
/// between columns (`COLUMN - BOX.w`) after its control box's drawn right edge (`start_w` wide),
/// and the Claim gate's that gap after the Mode gate's (`mode_w` wide).
pub fn gate_home(gate: Gate, start_w: i32, mode_w: i32) -> Place {
    let gap = COLUMN - BOX.w;
    let mode_x = start_w.saturating_add(gap);
    Place {
        x: match gate {
            Gate::Mode => mode_x,
            Gate::Claim => mode_x.saturating_add(mode_w).saturating_add(gap),
        },
        y: 0,
    }
}

/// [`gate_home`] of a binding's gate, at the widths the binding's saved sizes draw.
pub fn gate_home_of(binding: &Binding, gate: Gate) -> Place {
    gate_home(
        gate,
        drawn_w(binding.size),
        drawn_w(binding.gate_sizes.mode),
    )
}

/// The drawn width of an item saved at `size`: its saved width (kept within [`flow::MIN_SIZE`]
/// and [`FAR`]), else [`BOX`]'s.
pub fn drawn_w(size: SavedSize) -> i32 {
    size.w.map_or(BOX.w, |w| w.clamp(flow::MIN_SIZE.w, FAR))
}

/// A saved size is kept within this many chart units, so a damaged file's number can't overflow
/// the sums of the layout.
pub const FAR: i32 = 1_000_000;

/// Every box, start and gate is drawn this size or, when [`LayoutInput::heights`] names it,
/// that height (a long name is elided, and a chip drawn below [`CHIP_BELOW_ZOOM`] sits inside
/// the same footprint), so the layout needs no text sizes.
pub const BOX: Size = Size { w: 160, h: 56 };
/// A mode's inherited chip: three boxes wide (16 S74; `qml/FlowInheritedChip.qml`, drawn by
/// `qml/FlowItems.qml`).
pub const CHIP: Size = Size {
    w: 3 * BOX.w,
    h: BOX.h,
};
/// Below this zoom a box is drawn as a chip with its title only (16 S102).
pub const CHIP_BELOW_ZOOM: f64 = 0.6;
/// The canvas zooms from 10% to 400% (16 S102).
pub const ZOOM_MIN: f64 = 0.1;
pub const ZOOM_MAX: f64 = 4.0;
/// From one column's left edge to the next: a box and the room for its connections.
pub const COLUMN: i32 = 200;
/// The gap between two rows: the room the canvas draws under a row's boxes, their live words,
/// a found frame's edges and a Wait box's loop line with its caption (16 S79, S105, S109), sized
/// by `qml/flow_cull.js` (`UNDER_ROW`; `test/unit/test_flow_under_row.py` holds the two together).
pub const UNDER_ROW: i32 = 52;
/// From one row's top to the next in a block of boxes of [`BOX`]'s size (a taller box makes its
/// block's rows taller by the difference, [`LayoutInput::heights`]).
pub const ROW: i32 = BOX.h + UNDER_ROW;
/// The left edge of the first column (the controls).
pub const LEFT: i32 = 24;
/// The columns of a start's two gates, between the start and its first box.
pub const GATES: i32 = 2;
/// The top of the first row (the same margin as [`LEFT`]).
pub const TOP: i32 = 24;

/// The chart of `input` (16 S99): every item with a saved place is drawn at it; every other box
/// is laid out in its binding's block, by its depth from the control, a box's first way out on
/// the row it came from and every other on a new row below, never over an item that has a place.
/// One path for every view: the view of everything laid out, then only what `input.shown` shows
/// kept ([`keep_shown`]).
pub fn lay_out(input: &LayoutInput) -> Laid {
    lay_out_views(input).0
}

/// [`lay_out`], and the view of everything it was made from when `input.shown` is another view
/// (None for the view of everything itself): what the view leaves out is laid out too, so the
/// places it first gave every item can be kept (16 S99: laid out once), not only the shown ones.
pub fn lay_out_views(input: &LayoutInput) -> (Laid, Option<Laid>) {
    let everything = lay_out_everything(input, arrange::Start::BelowAll).0;
    if input.shown == Shown::Everything {
        return (everything, None);
    }
    let mut laid = everything.clone();
    keep_shown(&mut laid, input);
    (laid, Some(everything))
}

/// [`lay_out`] with the blocks whose control box has no place laid out from `at` down as Tidy
/// lays them out (16 S100: each block below the one before, on rows the saved places leave
/// free), not below the lowest item: a picture of its own whose starts are made up (How it
/// flows, 16 S163), each open end beside its saved box.
pub fn lay_out_at(input: &LayoutInput, at: Place) -> Laid {
    let mut laid = lay_out_everything(input, arrange::Start::At(at)).0;
    keep_shown(&mut laid, input);
    laid
}

/// The view of everything of `input`'s profile laid out from `from`, and every drawn box and
/// start in the order it was placed.
fn lay_out_everything(input: &LayoutInput, from: arrange::Start) -> (Laid, Vec<BoxId>) {
    let everything = LayoutInput {
        graph: input.graph,
        modes: input.modes,
        shown: Shown::Everything,
        placed: input.placed,
        lanes: input.lanes,
        heights: input.heights,
        sizes: input.sizes,
        central: input.central,
        grid: input.grid,
        preset: input.preset,
        unbound: input.unbound,
    };
    let modes = lanes::shown_modes(&everything);
    let plan = order::plan(&everything, &modes);
    let (mut laid, order) = arrange::place(&everything, &modes, &plan, from);
    laid.loop_backs = plan.loop_backs;
    (laid, order)
}

/// Leaves out of `laid` (the view of everything, from [`lay_out`]) what `input.shown` doesn't
/// show: it keeps the shown starts and their gates, the boxes their walk reaches and their
/// `<lane binding>` boxes (the walk of the shown view, `order::plan`), the loop marks of the
/// connections among them, the inherited chips that name a shown start (each naming only the
/// shown ones), and the free control boxes the view shows. Every kept item stays where the view of everything draws it (16 S121: a hover
/// picture's placed and laid-out boxes in one frame). The view of everything is kept whole.
pub fn keep_shown(laid: &mut Laid, input: &LayoutInput) {
    if input.shown == Shown::Everything {
        return;
    }
    let modes = lanes::shown_modes(input);
    let plan = order::plan(input, &modes);
    let kept: HashSet<&str> = plan
        .modes
        .iter()
        .flat_map(|mode| mode.blocks.iter().chain(std::iter::once(&mode.rest)))
        .flat_map(|block| block.visits.iter().map(|visit| visit.id.as_str()))
        .collect();
    laid.places.retain(|id, _| kept.contains(id.as_str()));
    laid.members.retain(|id, _| kept.contains(id.as_str()));
    laid.gates.retain(|id, _| kept.contains(id.as_str()));
    // The marks of the connections the view draws (both ends kept), as the view of everything
    // marks them.
    let drawn: HashSet<&str> = kept
        .iter()
        .flat_map(|id| input.graph.outs(id))
        .filter(|c| kept.contains(c.to.as_str()))
        .map(|c| c.id.as_str())
        .collect();
    laid.loop_backs.retain(|id| drawn.contains(id.as_str()));
    laid.free.retain(|id, _| match flow::item_of(id) {
        Item::Free {
            device,
            input_type,
            input_id,
            mode,
        } => unbound::keeps_free(input, device, input_type, input_id, mode),
        _ => false,
    });
    let free = laid.free.clone();
    laid.sizes.retain(|id, _| match flow::item_of(id) {
        Item::Gate { start, .. } => kept.contains(start),
        Item::Free { .. } => free.contains_key(id),
        _ => kept.contains(id.as_str()),
    });
    for group in &mut laid.modes {
        // An unchecked mode keeps its place in the list (`Member::mode` indexes it) but draws
        // nothing, its chip included.
        if lanes::hides_mode(&input.shown, &group.mode) {
            group.inherited.clear();
        }
        group
            .inherited
            .retain(|start| lanes::shows(&input.shown, start));
        if group.inherited.is_empty() {
            group.inherited_place = None;
        }
    }
}

/// Arrange › Tidy Everything (`which` None) and Tidy Selection (16 S100): the saved places that
/// lay out the shown items (or only the ones named) as if they had none, in walk order (Manage
/// Modes' order, then the profile's order of bindings, rows going down, one empty row between
/// one mode and the next), each block on the first rows from the cursor that no kept item
/// covers; the others are kept as they are (an item the view doesn't show keeps its place, and
/// nothing is laid over it; an item with no place that Tidy doesn't lay out stays where it is
/// drawn). The rows start at the top left of the map for Tidy Everything in
/// the view of everything, else at the top left of where the tidied items are drawn now
/// (answer 15 a). A start's gates follow it; a gate goes back to its home ([`gate_home`]) and an
/// inherited chip to the left of its row: every shown one with Tidy Everything, the named ones
/// with Tidy Selection (D-16-MOVE-ANY). Free control boxes stay where they are
/// (D-16-FREE-CONTROL), and nothing is laid over them. Every size the person gave stays (LG3
/// answer 33 a): Tidy answers places only, and lays out by the drawn sizes.
pub fn tidy(input: &LayoutInput, which: Option<&[&str]>) -> Vec<(BoxId, Place)> {
    let stays = |id: &str| matches!(flow::item_of(id), Item::Free { .. });
    let all = lay_out_everything(input, arrange::Start::BelowAll).0;
    let mut now = all.clone();
    keep_shown(&mut now, input);
    let tidied = |id: &str| {
        !stays(id)
            && match which {
                None => shows(&now, id),
                Some(ids) => ids.contains(&id),
            }
    };
    // What Tidy doesn't lay out stays where it is drawn now, placed or laid out ("moving nothing
    // else"): its saved place, else the place it is drawn at.
    let mut kept: HashMap<BoxId, Place> = input
        .placed
        .iter()
        .filter(|(id, _)| !tidied(id.as_str()))
        .map(|(id, place)| (id.clone(), *place))
        .collect();
    for (id, drawn) in &all.places {
        if !tidied(id) && !kept.contains_key(id) {
            if let Some(saved) = all.saved_place(id, *drawn) {
                kept.insert(id.clone(), saved);
            }
        }
    }
    for group in &all.modes {
        let chip = flow::chip_id(&group.mode);
        if let (false, Some(at)) = (tidied(&chip), group.inherited_place) {
            kept.entry(chip).or_insert(at);
        }
    }
    // The Overview with parts unchecked (`Shown::Picked`) starts where its items are drawn, as
    // the view of one control does.
    let anchor = if which.is_none() && input.shown == Shown::Everything {
        Place { x: LEFT, y: TOP }
    } else {
        top_left_of(&now, &tidied)
    };
    let fresh = LayoutInput {
        graph: input.graph,
        modes: input.modes,
        shown: input.shown.clone(),
        placed: &kept,
        lanes: input.lanes,
        heights: input.heights,
        sizes: input.sizes,
        central: input.central,
        grid: input.grid,
        preset: input.preset,
        unbound: input.unbound,
    };
    let (laid, order) = lay_out_everything(&fresh, arrange::Start::At(anchor));
    let named = |id: &str| which.is_none_or(|ids| ids.contains(&id)) && tidied(id);
    let mut out: Vec<(BoxId, Place)> = Vec::new();
    for id in order {
        if named(id.as_str()) {
            if let Some(saved) = laid
                .places
                .get(&id)
                .and_then(|drawn| laid.saved_place(&id, *drawn))
            {
                out.push((id.clone(), saved));
            }
        }
        if laid.gates.contains_key(&id) {
            for gate in Gate::ALL {
                let gate_id = flow::gate_id(&id, gate);
                if named(gate_id.as_str()) {
                    let home = gate_home(
                        gate,
                        laid.size_of(&id).w,
                        laid.size_of(&flow::gate_id(&id, Gate::Mode)).w,
                    );
                    out.push((gate_id, home));
                }
            }
        }
    }
    for group in &laid.modes {
        let chip = flow::chip_id(&group.mode);
        if let (true, Some(home)) = (named(chip.as_str()), group.inherited_place) {
            out.push((chip, home));
        }
    }
    out
}

/// The top left of the drawn bounds of `now`'s items that `tidied` names (a gate counts with its
/// start); `{LEFT, TOP}` when it names none.
fn top_left_of(now: &Laid, tidied: &dyn Fn(&str) -> bool) -> Place {
    let mut points: Vec<Place> = Vec::new();
    for (id, at) in &now.places {
        if tidied(id) {
            points.push(*at);
        }
        if let Some((mode, claim)) = now.gates.get(id) {
            for (gate, at) in [(Gate::Mode, mode), (Gate::Claim, claim)] {
                if tidied(&flow::gate_id(id, gate)) {
                    points.push(*at);
                }
            }
        }
    }
    for group in &now.modes {
        if let Some(at) = group.inherited_place {
            if tidied(&flow::chip_id(&group.mode)) {
                points.push(at);
            }
        }
    }
    match (
        points.iter().map(|p| p.x).min(),
        points.iter().map(|p| p.y).min(),
    ) {
        (Some(x), Some(y)) => Place { x, y },
        _ => Place { x: LEFT, y: TOP },
    }
}

/// True when `laid` draws the item `id` (a box, start, gate, inherited chip or free box).
fn shows(laid: &Laid, id: &str) -> bool {
    match flow::item_of(id) {
        Item::Gate { start, .. } => laid.gates.contains_key(start),
        _ => laid.drawn_place(id).is_some(),
    }
}

/// Every saved place of a profile (16 S96), by item id: its starts', their gates', its boxes',
/// its modes' inherited chips' and its free control boxes' (D-16-FREE-CONTROL).
pub fn places_of(profile: &Profile) -> HashMap<BoxId, Place> {
    let bindings = profile.inputs.iter().flat_map(|input| &input.bindings);
    let starts = bindings
        .clone()
        .filter_map(|binding| Some((binding.id.clone(), binding.place?)));
    let gates = bindings.flat_map(|binding| {
        Gate::ALL.into_iter().filter_map(move |gate| {
            let place = binding.gate_places.get(gate)?;
            Some((flow::gate_id(&binding.id, gate), place))
        })
    });
    let boxes = profile
        .library
        .iter()
        .filter_map(|action| Some((action.attribute("id")?.to_owned(), flow::place_of(action)?)));
    let chips = profile
        .lane_places
        .iter()
        .map(|(mode, place)| (flow::chip_id(mode), *place));
    let free = profile
        .free_controls
        .iter()
        .map(|free| (flow::free_id(free), free.place));
    starts
        .chain(gates)
        .chain(boxes)
        .chain(chips)
        .chain(free)
        .collect()
}

/// Every saved size of a profile (LG3 answer 31 a), by the ids [`places_of`] gives: its starts',
/// their gates', its boxes', its free control boxes' and its central boxes' (`central/<id>`);
/// an item the person never sized is left out.
pub fn sizes_of(profile: &Profile) -> HashMap<BoxId, SavedSize> {
    let bindings = profile.inputs.iter().flat_map(|input| &input.bindings);
    let starts = bindings
        .clone()
        .map(|binding| (binding.id.clone(), binding.size));
    let gates = bindings.flat_map(|binding| {
        Gate::ALL.into_iter().map(move |gate| {
            (
                flow::gate_id(&binding.id, gate),
                gate_size_of(binding, gate),
            )
        })
    });
    let boxes = profile.library.iter().filter_map(|action| {
        Some((
            action.attribute("id")?.to_owned(),
            flow::xml::size_of(action),
        ))
    });
    let free = profile
        .free_controls
        .iter()
        .map(|free| (flow::free_id(free), free.size));
    let central = joined::joined_of(profile)
        .into_iter()
        .map(|j| (flow::central_id(&j.id), j.size));
    starts
        .chain(gates)
        .chain(boxes)
        .chain(free)
        .chain(central)
        .filter(|(_, size)| !size.is_auto())
        .collect()
}

/// A binding's saved size of its `gate`.
pub fn gate_size_of(binding: &Binding, gate: Gate) -> SavedSize {
    match gate {
        Gate::Mode => binding.gate_sizes.mode,
        Gate::Claim => binding.gate_sizes.claim,
    }
}

/// The `<lane>` of every box of a profile that has one (04 S14).
pub fn lanes_of(profile: &Profile) -> HashMap<BoxId, Lane> {
    profile
        .library
        .iter()
        .filter_map(|action| Some((action.attribute("id")?.to_owned(), flow::lane_of(action)?)))
        .collect()
}

/// The loop marks (16 S79, [`Laid::loop_backs`]) of a graph drawn with no modes: History's one
/// input, whose starts are walked in their order as one unnamed mode, then the lane boxes, then the
/// rest, as the view of everything walks them.
pub fn loop_backs_of(graph: &FlowGraph) -> HashSet<ConnectionId> {
    let lanes: HashMap<BoxId, Lane> = graph
        .boxes()
        .iter()
        .filter_map(|id| Some((id.clone(), graph.lane(id)?.clone())))
        .collect();
    let placed = HashMap::new();
    let heights = HashMap::new();
    let sizes = HashMap::new();
    let input = LayoutInput {
        graph,
        modes: &[],
        shown: Shown::Everything,
        placed: &placed,
        lanes: &lanes,
        heights: &heights,
        sizes: &sizes,
        central: &[],
        grid: None,
        preset: Preset::LeftToRight,
        unbound: false,
    };
    let mode = lanes::ShownMode {
        mode: String::new(),
        starts: graph.starts().to_vec(),
        inherited: Vec::new(),
    };
    order::plan(&input, &[mode]).loop_backs
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_central;
#[cfg(test)]
mod tests_central_concept;
#[cfg(test)]
mod tests_items;
#[cfg(test)]
mod tests_joined;
#[cfg(test)]
mod tests_loop_backs;
#[cfg(test)]
mod tests_picked;
#[cfg(test)]
mod tests_presets;
#[cfg(test)]
mod tests_sizes;
#[cfg(test)]
mod tests_unbound;
#[cfg(test)]
mod tests_world;
