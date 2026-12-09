//! The unit sizes are shown in. Whichever it is, they're kept in
//! millimetres: the unit changes what's read, never what's sewn.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Unit {
    #[default]
    #[serde(rename = "mm")]
    Millimeters,
    #[serde(rename = "cm")]
    Centimeters,
    #[serde(rename = "in")]
    Inches,
    /// A printer's point: 72 to the inch.
    #[serde(rename = "pt")]
    Points,
    /// A drawing's pixel: 96 to the inch.
    #[serde(rename = "px")]
    Pixels,
}

impl Unit {
    /// Each of them, in the order they're offered.
    pub const ALL: [Unit; 5] = [
        Unit::Millimeters,
        Unit::Centimeters,
        Unit::Inches,
        Unit::Points,
        Unit::Pixels,
    ];

    /// How many millimetres one of it is.
    pub fn mm(self) -> f64 {
        match self {
            Unit::Millimeters => 1.0,
            Unit::Centimeters => 10.0,
            Unit::Inches => 25.4,
            Unit::Points => 25.4 / 72.0,
            Unit::Pixels => 25.4 / 96.0,
        }
    }

    /// A length in millimetres, in this unit.
    pub fn of(self, mm: f64) -> f64 {
        mm / self.mm()
    }

    /// How many places after the point a length in it is shown to: about
    /// a tenth of a millimetre, whichever the unit.
    pub fn places(self) -> usize {
        match self {
            Unit::Millimeters | Unit::Points => 1,
            Unit::Centimeters | Unit::Inches => 2,
            Unit::Pixels => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hoop_of_four_inches_is_the_same_in_each_unit() {
        let side = 101.6;
        let shown: Vec<f64> = Unit::ALL.iter().map(|unit| unit.of(side)).collect();
        for (shown, wanted) in shown.iter().zip([101.6, 10.16, 4.0, 288.0, 384.0]) {
            assert!((shown - wanted).abs() < 1e-9, "{shown} {wanted}");
        }
    }

    #[test]
    fn a_unit_is_remembered_by_its_symbol() {
        let kept = serde_json::to_string(&Unit::ALL).unwrap();
        assert_eq!(kept, r#"["mm","cm","in","pt","px"]"#);
        assert_eq!(serde_json::from_str::<[Unit; 5]>(&kept).unwrap(), Unit::ALL);
    }
}
