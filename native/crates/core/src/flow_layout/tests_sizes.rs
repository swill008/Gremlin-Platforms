// SPDX-License-Identifier: GPL-3.0-only

//! Sizes in the layout (LG3 answers 30 b, 31 a, 33 a; L24; the gates contract 2.4): an item's
//! drawn size is its saved width, else `BOX.w`, and its saved height, else the height its
//! lines need, at least `BOX.h`; a block's row step is its tallest drawn item (gates included)
//! and its column step its widest; a start's gates stand after its drawn right edge; Tidy keeps
//! every size and lays out by them. Old code: `LayoutInput` has no `sizes` and `Laid` no
//! `sizes`, so every test here fails to build on it; the gate-height test also fails on it with
//! the field added, because the old row step read only boxes and starts (`row_step`).

use std::collections::HashMap;

use super::*;
use crate::flow::SavedSize;
use crate::profile_xml::read;

const DEV: &str = "11111111-1111-4111-8111-111111111111";

/// Button 1: s1 → Smart Toggle `a` → Map to vJoy `b`; Button 2: s2 → Map to vJoy `c`.
fn profile() -> Profile {
    read(&format!(
        r#"<profile version="17"><inputs>
<input><device-id>{DEV}</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id><binding id="s1"><behavior>button</behavior><connect id="s1-a" to="a"/></binding></input>
<input><device-id>{DEV}</device-id><input-type>button</input-type><mode>Default</mode><input-id>2</input-id><binding id="s2"><behavior>button</behavior><connect id="s2-c" to="c"/></binding></input>
</inputs><library><action id="a" type="smart-toggle"><connect id="a-b" point="out" to="b"/></action><action id="b" type="map-to-vjoy"/><action id="c" type="map-to-vjoy"/></library><modes><mode>Default</mode></modes></profile>"#
    ))
    .unwrap()
}

struct Chart {
    profile: Profile,
    graph: FlowGraph,
    placed: HashMap<BoxId, Place>,
    lanes: HashMap<BoxId, Lane>,
    heights: HashMap<BoxId, i32>,
    sizes: HashMap<BoxId, SavedSize>,
}

impl Chart {
    fn new() -> Self {
        let profile = profile();
        Self {
            graph: FlowGraph::of(&profile),
            placed: places_of(&profile),
            lanes: lanes_of(&profile),
            heights: HashMap::new(),
            sizes: HashMap::new(),
            profile,
        }
    }

    fn input(&self) -> LayoutInput<'_> {
        LayoutInput {
            graph: &self.graph,
            modes: &self.profile.modes,
            shown: Shown::Everything,
            placed: &self.placed,
            lanes: &self.lanes,
            heights: &self.heights,
            sizes: &self.sizes,
            central: &[],
            grid: None,
            preset: Preset::LeftToRight,
            unbound: false,
        }
    }

    fn laid(&self) -> Laid {
        lay_out(&self.input())
    }

    fn sized(mut self, id: &str, w: Option<i32>, h: Option<i32>) -> Self {
        self.sizes.insert(id.to_owned(), SavedSize { w, h });
        self
    }
}

fn at(laid: &Laid, id: &str) -> Place {
    *laid
        .places
        .get(id)
        .unwrap_or_else(|| panic!("{id} is not drawn"))
}

/// 2.4: a wider box moves the column after it right by the difference; the drawn size is in
/// `Laid::sizes`, and an item of the normal size is not named there.
#[test]
fn a_wider_box_moves_the_next_column_right() {
    let today = Chart::new().laid();
    assert_eq!(at(&today, "b").x - at(&today, "a").x, COLUMN);
    let laid = Chart::new().sized("a", Some(300), None).laid();
    assert_eq!(at(&laid, "a"), at(&today, "a"), "its own column stays");
    assert_eq!(
        at(&laid, "b").x,
        at(&laid, "a").x + 300 + (COLUMN - BOX.w),
        "the next column starts the gap after its drawn right edge"
    );
    assert_eq!(laid.size_of("a"), Size { w: 300, h: BOX.h });
    assert!(!laid.sizes.contains_key("b"));
    assert_eq!(
        at(&laid, "c"),
        at(&today, "c"),
        "another block keeps its columns"
    );
}

/// 2.4: a wider control box puts its gates the gap after its drawn right edge, and its first
/// box after them.
#[test]
fn a_wider_control_puts_its_gates_after_it() {
    let laid = Chart::new().sized("s1", Some(260), None).laid();
    let s1 = at(&laid, "s1");
    let (mode, claim) = laid.gates["s1"];
    let gap = COLUMN - BOX.w;
    assert_eq!(mode.x, s1.x + 260 + gap);
    assert_eq!(claim.x, mode.x + BOX.w + gap);
    assert_eq!(at(&laid, "a").x, claim.x + BOX.w + gap);
    assert_eq!(gate_home(Gate::Mode, 260, BOX.w).x, 260 + gap);
}

/// L24: a gate whose text wraps (its id in `heights`) makes its block's row taller, so the next
/// block starts below it; the gate's drawn size is in `Laid::sizes`. Fails on the old code with
/// the field added: the row step read only boxes and starts.
#[test]
fn a_taller_gate_moves_the_next_row_down() {
    let today = Chart::new().laid();
    let mut chart = Chart::new();
    chart.heights.insert("s1/claim".to_owned(), 100);
    let laid = chart.laid();
    assert_eq!(at(&laid, "s2").y, at(&laid, "s1").y + 100 + UNDER_ROW);
    assert_eq!(at(&laid, "s2").y, at(&today, "s2").y + (100 - BOX.h));
    assert_eq!(laid.size_of("s1/claim"), Size { w: BOX.w, h: 100 });
    assert_eq!(laid.lowest(), Some(at(&laid, "s2").y + BOX.h));
}

/// 2.4: a saved height is drawn as given, even below the height the lines need (QML cuts the
/// last line with "…"), and never below `MIN_SIZE`; a saved width alone keeps the lines' height.
#[test]
fn a_saved_height_wins_over_the_lines() {
    let mut chart = Chart::new()
        .sized("a", None, Some(30))
        .sized("b", Some(220), None);
    chart.heights.insert("a".to_owned(), 88);
    chart.heights.insert("b".to_owned(), 88);
    let laid = chart.laid();
    assert_eq!(laid.size_of("a"), Size { w: BOX.w, h: 30 });
    assert_eq!(laid.size_of("b"), Size { w: 220, h: 88 });
    let tiny = Chart::new().sized("a", Some(1), Some(1)).laid();
    assert_eq!(tiny.size_of("a"), crate::flow::MIN_SIZE);
}

/// 33 a: Tidy answers places only (every size stays) and lays the rows and columns out by the
/// drawn sizes.
#[test]
fn tidy_keeps_sizes_and_lays_out_by_them() {
    let mut chart = Chart::new().sized("a", Some(300), Some(120));
    chart
        .placed
        .insert("b".to_owned(), Place { x: 5_000, y: 5_000 });
    let tidied: HashMap<BoxId, Place> = tidy(&chart.input(), None).into_iter().collect();
    assert_eq!(
        tidied["b"].x,
        tidied["a"].x + 300 + (COLUMN - BOX.w),
        "b back after the wide box"
    );
    assert_eq!(tidied["s2"].y, tidied["s1"].y + 120 + UNDER_ROW);
    assert_eq!(
        chart.sizes.get("a"),
        Some(&SavedSize {
            w: Some(300),
            h: Some(120)
        }),
        "Tidy changes no size"
    );
}

/// 2.3: `sizes_of` names every item the person sized by its chart id, and nothing else.
#[test]
fn sizes_of_names_only_the_sized_items() {
    let mut profile = profile();
    assert!(sizes_of(&profile).is_empty());
    let wide = SavedSize {
        w: Some(240),
        h: None,
    };
    profile.inputs[0].bindings[0].size = wide;
    profile.inputs[1].bindings[0].gate_sizes.claim = wide;
    let sizes = sizes_of(&profile);
    assert_eq!(sizes.len(), 2);
    assert_eq!(sizes.get("s1"), Some(&wide));
    assert_eq!(sizes.get("s2/claim"), Some(&wide));
}
