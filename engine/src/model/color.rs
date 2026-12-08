//! Thread colors.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A thread's color. Kept in a file as `"#rrggbb"`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b }
    }

    /// Reads `#rrggbb`, `rrggbb` or the short `#rgb`.
    pub fn from_hex(text: &str) -> Option<Color> {
        let hex = text.trim().trim_start_matches('#');
        if !hex.is_ascii() {
            return None;
        }
        let byte = |s: &str| u8::from_str_radix(s, 16).ok();
        match hex.len() {
            6 => Some(Color::rgb(byte(&hex[0..2])?, byte(&hex[2..4])?, byte(&hex[4..6])?)),
            3 => {
                let wide = |s: &str| byte(s).map(|v| v * 17);
                Some(Color::rgb(wide(&hex[0..1])?, wide(&hex[1..2])?, wide(&hex[2..3])?))
            }
            _ => None,
        }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// How far apart two colors look, for picking the nearest thread of
    /// a chart: 0 for the same color, larger the more they differ. (A
    /// weighted distance in RGB that leans on the mean red, cheap and
    /// close enough to the eye for choosing among a few dozen threads.)
    pub fn distance(self, o: Color) -> u32 {
        let mean_r = (self.r as i32 + o.r as i32) / 2;
        let (dr, dg, db) = (
            self.r as i32 - o.r as i32,
            self.g as i32 - o.g as i32,
            self.b as i32 - o.b as i32,
        );
        ((((512 + mean_r) * dr * dr) >> 8) + 4 * dg * dg + (((767 - mean_r) * db * db) >> 8)) as u32
    }

    /// The entry of `palette` nearest this color (the first, of equals).
    pub fn nearest_in(self, palette: &[Color]) -> Option<usize> {
        (0..palette.len()).min_by_key(|&i| self.distance(palette[i]))
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Color, D::Error> {
        let text = String::deserialize(d)?;
        Color::from_hex(&text).ok_or_else(|| serde::de::Error::custom(format!("not a color: {text:?}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_hex() {
        assert_eq!(Color::from_hex("#1d2238"), Some(Color::rgb(0x1d, 0x22, 0x38)));
        assert_eq!(Color::from_hex("FFF"), Some(Color::WHITE));
        assert_eq!(Color::from_hex("#12345"), None);
        assert_eq!(Color::from_hex("#12é45"), None);
        assert_eq!(Color::rgb(255, 0, 16).to_hex(), "#ff0010");
        assert_eq!(serde_json::to_string(&Color::BLACK).unwrap(), "\"#000000\"");
    }

    #[test]
    fn picks_the_nearest() {
        let palette = [Color::BLACK, Color::rgb(250, 10, 10), Color::WHITE];
        assert_eq!(Color::rgb(200, 0, 0).nearest_in(&palette), Some(1));
        assert_eq!(Color::rgb(240, 240, 240).nearest_in(&palette), Some(2));
        assert_eq!(Color::BLACK.nearest_in(&[]), None);
    }
}
