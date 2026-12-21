// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules: the curve slot, kind and button-works enums and the
//! names of the shapes and gentle ends.

use super::*;

/// Normal or Precision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Normal,
    Precision,
}

impl Slot {
    pub const ALL: [Slot; 2] = [Slot::Normal, Slot::Precision];

    /// The QML's name ("normal" / "precision"); anything else is not a curve.
    pub fn parse(name: &str) -> Option<Slot> {
        match name {
            "normal" => Some(Slot::Normal),
            "precision" => Some(Slot::Precision),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Slot::Normal => "normal",
            Slot::Precision => "precision",
        }
    }

    pub(super) fn index(self) -> usize {
        self as usize
    }

    pub(super) fn other(self) -> Slot {
        match self {
            Slot::Normal => Slot::Precision,
            Slot::Precision => Slot::Normal,
        }
    }
}

/// Basic (Axis Sensitivity) or Advanced (Response Curve) for one curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Basic,
    Advanced,
}

impl Kind {
    pub fn parse(name: &str) -> Option<Kind> {
        match name {
            "basic" => Some(Kind::Basic),
            "advanced" => Some(Kind::Advanced),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Basic => "basic",
            Kind::Advanced => "advanced",
        }
    }
}

/// How the precision button works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Works {
    Held,
    Switched,
}

impl Works {
    pub fn parse(name: &str) -> Option<Works> {
        match name {
            "held" => Some(Works::Held),
            "switched" => Some(Works::Switched),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Works::Held => "held",
            Works::Switched => "switched",
        }
    }
}

/// Control style as the window writes it ("center" / "one-end").
pub fn parse_shape(name: &str) -> Option<SensitivityShape> {
    match name {
        "center" => Some(SensitivityShape::Center),
        "one-end" => Some(SensitivityShape::OneEnd),
        _ => None,
    }
}

pub fn shape_name(shape: SensitivityShape) -> &'static str {
    match shape {
        SensitivityShape::Center => "center",
        SensitivityShape::OneEnd => "one-end",
    }
}

/// Gentle at end ("start" / "end").
pub fn parse_gentle_end(name: &str) -> Option<GentleEnd> {
    match name {
        "start" => Some(GentleEnd::Start),
        "end" => Some(GentleEnd::End),
        _ => None,
    }
}

pub fn gentle_end_name(end: GentleEnd) -> &'static str {
    match end {
        GentleEnd::Start => "start",
        GentleEnd::End => "end",
    }
}
