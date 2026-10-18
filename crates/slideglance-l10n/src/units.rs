//! The length units the apps offer, a closed vocabulary with a screen text for each.

use crate::Key;
use crate::keys::{
    UNIT_CENTIMETER, UNIT_CENTIMETER__SYMBOL, UNIT_INCH, UNIT_INCH__SYMBOL, UNIT_POINT,
    UNIT_POINT__SYMBOL,
};

/// A length unit for the values the apps show and read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    /// Centimeters.
    Centimeter,
    /// Inches.
    Inch,
    /// Points.
    Point,
}

/// The regions CLDR measures in US units, where the default unit is the inch.
const INCH_REGIONS: [&str; 3] = ["US", "LR", "MM"];

impl Unit {
    /// Every unit.
    pub const ALL: [Unit; 3] = [Unit::Centimeter, Unit::Inch, Unit::Point];

    /// Its name's key (`unit-<unit>`).
    #[must_use]
    pub fn key(self) -> Key {
        match self {
            Unit::Centimeter => UNIT_CENTIMETER,
            Unit::Inch => UNIT_INCH,
            Unit::Point => UNIT_POINT,
        }
    }

    /// Its symbol's key.
    #[must_use]
    pub fn symbol_key(self) -> Key {
        match self {
            Unit::Centimeter => UNIT_CENTIMETER__SYMBOL,
            Unit::Inch => UNIT_INCH__SYMBOL,
            Unit::Point => UNIT_POINT__SYMBOL,
        }
    }

    /// The default unit for the region `region` (an ISO 3166 code): the inch where CLDR
    /// measures in US units, the centimeter elsewhere and when no region is known.
    #[must_use]
    pub fn default_for_region(region: Option<&str>) -> Unit {
        match region {
            Some(r) if INCH_REGIONS.iter().any(|i| i.eq_ignore_ascii_case(r)) => Unit::Inch,
            _ => Unit::Centimeter,
        }
    }
}
