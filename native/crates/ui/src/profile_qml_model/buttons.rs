// SPDX-License-Identifier: GPL-3.0-only

//! `VirtualButtonModel` and `HatDirectionModel` (rules in [`crate::profile_qml::buttons`]).

use super::*;

// ---- VirtualButtonModel -------------------------------------------------------------------

/// Rust state behind `VirtualButtonModel`.
#[derive(Default)]
pub struct VirtualButtonModelRust {
    st: Option<VirtualButton>,
}

impl cxx_qt::Initialize for qobject::VirtualButtonModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(Init::VirtualButton(at, hold)) = take_init() {
            self.as_mut().rust_mut().st = Some(VirtualButton::held(at, hold));
        }
    }
}

macro_rules! hat_property {
    ($model:ty, $get:ident, $set:ident, $dir:expr) => {
        impl $model {
            pub(super) fn $get(&self) -> bool {
                self.hat($dir)
            }

            pub(super) fn $set(self: Pin<&mut Self>, on: bool) {
                self.set_hat($dir, on);
            }
        }
    };
}

impl qobject::VirtualButtonModel {
    fn with<T: Default>(&self, f: impl FnOnce(&VirtualButton, &dyn ProfilePort) -> T) -> T {
        match (&self.st, port()) {
            (Some(vb), Some(p)) => f(vb, p.as_ref()),
            _ => T::default(),
        }
    }

    fn edit(
        mut self: Pin<&mut Self>,
        slot: &str,
        f: impl FnOnce(&VirtualButton, &dyn ProfilePort) -> Result<Vec<Out>, SlotError>,
    ) {
        let outs = match (&self.st, port()) {
            (Some(vb), Some(p)) => f(vb, p.as_ref()),
            _ => return,
        };
        match outs {
            Ok(outs) => {
                if let Some(hold) = self.st.as_ref().and_then(VirtualButton::hold) {
                    report_held(hold);
                }
                replay(outs, |name| match name {
                    "lowerLimitChanged" => self.as_mut().lower_limit_changed(),
                    "upperLimitChanged" => self.as_mut().upper_limit_changed(),
                    "directionChanged" => self.as_mut().direction_changed(),
                    _ => self.as_mut().hat_direction_changed(),
                });
            }
            Err(e) => raised(slot, &e),
        }
    }

    pub(super) fn get_lower_limit(&self) -> f64 {
        self.with(|vb, p| vb.lower_limit(p))
    }

    pub(super) fn set_lower_limit(self: Pin<&mut Self>, value: f64) {
        self.edit("lowerLimit", |vb, p| vb.set_lower_limit(p, value));
    }

    pub(super) fn get_upper_limit(&self) -> f64 {
        self.with(|vb, p| vb.upper_limit(p))
    }

    pub(super) fn set_upper_limit(self: Pin<&mut Self>, value: f64) {
        self.edit("upperLimit", |vb, p| vb.set_upper_limit(p, value));
    }

    pub(super) fn get_direction(&self) -> QString {
        QString::from(self.with(|vb, p| vb.direction(p)).as_str())
    }

    pub(super) fn set_direction(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.edit("direction", |vb, p| vb.set_direction(p, &value));
    }

    fn hat(&self, direction: HatDirection) -> bool {
        self.with(|vb, p| vb.hat_state(p, direction))
    }

    fn set_hat(self: Pin<&mut Self>, direction: HatDirection, on: bool) {
        self.edit("hat direction", |vb, p| vb.set_hat_state(p, direction, on));
    }
}

hat_property!(
    qobject::VirtualButtonModel,
    get_hat_north,
    set_hat_north,
    HatDirection::North
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_north_east,
    set_hat_north_east,
    HatDirection::NorthEast
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_east,
    set_hat_east,
    HatDirection::East
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_south_east,
    set_hat_south_east,
    HatDirection::SouthEast
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_south,
    set_hat_south,
    HatDirection::South
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_south_west,
    set_hat_south_west,
    HatDirection::SouthWest
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_west,
    set_hat_west,
    HatDirection::West
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_north_west,
    set_hat_north_west,
    HatDirection::NorthWest
);

// ---- HatDirectionModel --------------------------------------------------------------------

/// Rust state behind `HatDirectionModel`.
#[derive(Default)]
pub struct HatDirectionModelRust {
    st: HatDirections,
}

impl cxx_qt::Initialize for qobject::HatDirectionModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(Init::Hat(directions)) = take_init() {
            self.as_mut().rust_mut().st = HatDirections { directions };
        }
    }
}

impl qobject::HatDirectionModel {
    fn hat(&self, direction: HatDirection) -> bool {
        self.st.state(direction)
    }

    fn set_hat(mut self: Pin<&mut Self>, direction: HatDirection, on: bool) {
        let outs = self.as_mut().rust_mut().st.set_state(direction, on);
        replay(outs, |_| self.as_mut().directions_changed());
    }
}

hat_property!(
    qobject::HatDirectionModel,
    get_hat_north,
    set_hat_north,
    HatDirection::North
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_north_east,
    set_hat_north_east,
    HatDirection::NorthEast
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_east,
    set_hat_east,
    HatDirection::East
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_south_east,
    set_hat_south_east,
    HatDirection::SouthEast
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_south,
    set_hat_south,
    HatDirection::South
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_south_west,
    set_hat_south_west,
    HatDirection::SouthWest
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_west,
    set_hat_west,
    HatDirection::West
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_north_west,
    set_hat_north_west,
    HatDirection::NorthWest
);
