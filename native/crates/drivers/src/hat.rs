// SPDX-License-Identifier: GPL-3.0-only

//! Hat directions and their driver values (Python `HatDirection`, vJoy continuous POV).

/// One of the nine hat positions; `(x, y)` each -1, 0 or 1, north is `(0, 1)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HatDirection {
    #[default]
    Center,
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

/// (direction, (x, y), continuous value in hundredths of a degree; -1 is centred).
const TABLE: [(HatDirection, (i8, i8), i32); 9] = [
    (HatDirection::Center, (0, 0), -1),
    (HatDirection::North, (0, 1), 0),
    (HatDirection::NorthEast, (1, 1), 4500),
    (HatDirection::East, (1, 0), 9000),
    (HatDirection::SouthEast, (1, -1), 13500),
    (HatDirection::South, (0, -1), 18000),
    (HatDirection::SouthWest, (-1, -1), 22500),
    (HatDirection::West, (-1, 0), 27000),
    (HatDirection::NorthWest, (-1, 1), 31500),
];

impl HatDirection {
    /// The direction for `(x, y)`; `None` unless each is -1, 0 or 1.
    pub fn from_xy(x: i8, y: i8) -> Option<Self> {
        TABLE.iter().find(|row| row.1 == (x, y)).map(|row| row.0)
    }

    pub fn xy(self) -> (i8, i8) {
        self.row().1
    }

    /// The vJoy / dill continuous value: hundredths of a degree, -1 when centred.
    pub fn continuous(self) -> i32 {
        self.row().2
    }

    /// The direction for a continuous value; any other value reads as centred
    /// (Python test mode `_hat_xy`).
    pub fn from_continuous(raw: i32) -> Self {
        TABLE
            .iter()
            .find(|row| row.2 == raw)
            .map_or(Self::Center, |row| row.0)
    }

    fn row(self) -> &'static (HatDirection, (i8, i8), i32) {
        // Every variant has a row; Center is the first.
        TABLE.iter().find(|row| row.0 == self).unwrap_or(&TABLE[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_direction_round_trips() {
        for (direction, (x, y), raw) in TABLE {
            assert_eq!(HatDirection::from_xy(x, y), Some(direction));
            assert_eq!(direction.xy(), (x, y));
            assert_eq!(direction.continuous(), raw);
            assert_eq!(HatDirection::from_continuous(raw), direction);
        }
    }

    #[test]
    fn unknown_values() {
        assert_eq!(HatDirection::from_xy(2, 0), None);
        assert_eq!(HatDirection::from_continuous(1234), HatDirection::Center);
    }
}
