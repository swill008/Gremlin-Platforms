// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules (05 S155-S160, S126, S127; moved from
//! The old sensitivity_window code): what one axis's Normal and Precision curves are, how
//! each setter changes them, the Stick at table and graph lines, the window's own Undo/Redo,
//! the save problem and the Output now line.
//!
//! No Qt. The curve maths are the owners' in `gremlin_actions::math` (Axis Sensitivity,
//! Response Curve with its Cubic Bezier Spline); this file only ports `basic_to_bezier`
//! (`the old axis_shaping code) and `bezier_through` (`the old spline code, with slopes given).
//!
//! What the window's model and the program's owners hold (see the contract in the report):
//! reading the axis back from the profile (`recognise`), writing it (Save, Remove, one Undo
//! step on the page), the page's pane checks, the Advanced curve editors
//! (`ResponseCurveModel`: the live dot, the faint other curve, the kept curves per Curve
//! type), Press… and the input feed, the live-value timer, and the Run state. They reach the
//! rules through the plain inputs below (`running`, `live`, `item_present`, `pane_holds`, the
//! button test and the Advanced curves the editors hand back).
//!
//! Every method that is a slot or a property getter has the same name in snake
//! case. Signals the model emits are counted in [`Rules::signals`] so the model can
//! emit them again in the same order; the trace lines it writes are collected in
//! [`Rules::trace`] (the model drains them when the Window row is selected).

use gremlin_actions::math::{
    clamp_curvature, clamp_output_range, py_max, py_min, response_value, sensitivity,
    try_response_value, Curve, GentleEnd, SensitivityShape,
};
use gremlin_core::pytext;

mod errors;
mod history;
mod inputs;
mod kinds;
mod maths;
mod parts;
mod poll;
mod properties;
mod rules;
mod setters;
mod snapshot;
#[cfg(test)]
mod tests;
mod texts;

pub use errors::*;
pub use kinds::*;
pub use maths::*;
pub use parts::*;
pub use rules::*;
pub use snapshot::*;
pub use texts::*;
