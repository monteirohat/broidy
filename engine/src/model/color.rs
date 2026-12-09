//! Thread colors.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A thread's color. Kept in a file as `"#rrggbb"`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Which spool a thread is, as its maker has it: what someone is told
/// to put on the machine. It only names the thread; the color a design
/// is shown and sewn in is the object's `thread`, and the two are set
/// together.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Spool {
    /// The maker's chart ("Madeira Polyneon"). Nothing, for a color of
    /// one's own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub chart: String,
    /// Its number in the chart ("1990").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub number: String,
    /// What it's called ("Pink Rose").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
}

impl Spool {
    /// As it's said to someone looking for it: "Madeira Polyneon 1990".
    pub fn label(&self) -> String {
        let said: Vec<&str> = [&self.chart, &self.number, &self.name]
            .into_iter()
            .map(|part| part.trim())
            .filter(|part| !part.is_empty())
            .collect();
        said.join(" ")
    }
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

    /// The color as the eye measures it (CIE L\*a\*b\*, D65): lightness,
    /// green to red, blue to yellow.
    pub fn lab(self) -> [f64; 3] {
        let linear = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let (r, g, b) = (linear(self.r), linear(self.g), linear(self.b));
        let x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047;
        let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
        let z = (0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / 1.08883;
        let f = |t: f64| {
            if t > 216.0 / 24389.0 {
                t.cbrt()
            } else {
                (24389.0 / 27.0 * t + 16.0) / 116.0
            }
        };
        let (fx, fy, fz) = (f(x), f(y), f(z));
        [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
    }

    /// The color nearest what's measured as `lab` (see [`Color::lab`]):
    /// what a screen can't show is shown as near as it can.
    pub fn from_lab(lab: [f64; 3]) -> Color {
        let fy = (lab[0] + 16.0) / 116.0;
        let (fx, fz) = (fy + lab[1] / 500.0, fy - lab[2] / 200.0);
        let back = |t: f64| {
            if t.powi(3) > 216.0 / 24389.0 {
                t.powi(3)
            } else {
                (116.0 * t - 16.0) * 27.0 / 24389.0
            }
        };
        let (x, y, z) = (back(fx) * 0.95047, back(fy), back(fz) * 1.08883);
        let shown = |c: f64| {
            let c = c.clamp(0.0, 1.0);
            let c = if c <= 0.0031308 {
                12.92 * c
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            };
            (c * 255.0).round() as u8
        };
        Color::rgb(
            shown(3.2404542 * x - 1.5371385 * y - 0.4985314 * z),
            shown(-0.9692660 * x + 1.8760108 * y + 0.0415560 * z),
            shown(0.0556434 * x - 0.2040259 * y + 1.0572252 * z),
        )
    }

    /// A dark tone of the same color, not black: the thread a border is
    /// sewn in round something of this color (round a caramel bear, a
    /// dark brown). As dark as a third of the way from black to white is
    /// to the eye, and darker than that round what's dark already, so it
    /// shows.
    pub fn dark_tone(self) -> Color {
        let [light, a, b] = self.lab();
        // Lightness 32 of 100, its color nine tenths as strong; three
        // fifths as light as it was, where that's darker still.
        Color::from_lab([(light * 0.6).min(32.0), a * 0.9, b * 0.9])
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

    #[test]
    fn a_dark_tone_is_the_same_color_darker_and_never_black() {
        // Round the caramel bear, a dark brown.
        assert_eq!(Color::from_hex("#d0a660").unwrap().dark_tone().to_hex(), "#63460a");
        // Never lighter than what it goes round, and not black either.
        let light = |c: Color| u32::from(c.r) * 299 + u32::from(c.g) * 587 + u32::from(c.b) * 114;
        for hex in ["#ffffff", "#d62828", "#1d2f5f", "#2e8b57", "#303030", "#f2c94c"] {
            let color = Color::from_hex(hex).unwrap();
            let tone = color.dark_tone();
            assert!(light(tone) < light(color), "{} round {hex}", tone.to_hex());
            assert_ne!(tone, Color::BLACK);
        }
        // As measured and back, a color is itself.
        for hex in ["#000000", "#ffffff", "#d0a660", "#1d2f5f", "#00ff00"] {
            let color = Color::from_hex(hex).unwrap();
            assert_eq!(Color::from_lab(color.lab()), color, "{hex}");
        }
    }
}
