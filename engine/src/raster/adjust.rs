//! A picture made ready before it's traced: a part of it cut out, and
//! its colors moved round the wheel, made stronger or weaker, lighter
//! or darker, so that those that are near are told apart better.

use super::Raster;

impl Raster {
    /// The part of the picture `width` × `height` pixels from `x`, `y`
    /// (its top left), as a picture of its own. What reaches past the
    /// picture's edges is the part within them: at least a pixel.
    pub fn cropped(&self, x: u32, y: u32, width: u32, height: u32) -> Raster {
        let (x, y) = (x.min(self.width - 1), y.min(self.height - 1));
        let width = width.clamp(1, self.width - x);
        let height = height.clamp(1, self.height - y);
        if (x, y, width, height) == (0, 0, self.width, self.height) {
            return self.clone();
        }
        let row = self.width as usize * 4;
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        for down in y..y + height {
            let from = down as usize * row + x as usize * 4;
            rgba.extend_from_slice(&self.rgba[from..from + width as usize * 4]);
        }
        Raster { width, height, rgba }
    }

    /// The picture with its colors adjusted: each hue turned `hue`
    /// degrees round the wheel (red at 120 is green), each made
    /// `saturation` stronger or weaker (from -1, a gray as light, to 1,
    /// twice as far from that gray), then each `brightness` nearer white
    /// (to 1) or black (to -1). Grays stay gray, and how solid each
    /// pixel is stays as it was.
    pub fn adjusted(&self, hue: f64, saturation: f64, brightness: f64) -> Raster {
        let turn = hue.rem_euclid(360.0);
        let (strength, light) = (1.0 + saturation.clamp(-1.0, 1.0), brightness.clamp(-1.0, 1.0));
        if turn == 0.0 && strength == 1.0 && light == 0.0 {
            return self.clone();
        }
        let mut rgba = self.rgba.clone();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            let mut rgb = [pixel[0], pixel[1], pixel[2]].map(f64::from);
            if turn != 0.0 {
                rgb = turned(rgb, turn);
            }
            if strength != 1.0 {
                // (Toward or away from the gray the eye sees it as.)
                let gray = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
                rgb = rgb.map(|part| (gray + (part - gray) * strength).clamp(0.0, 255.0));
            }
            if light > 0.0 {
                rgb = rgb.map(|part| part + (255.0 - part) * light);
            } else if light < 0.0 {
                rgb = rgb.map(|part| part * (1.0 + light));
            }
            for (to, part) in pixel.iter_mut().zip(rgb) {
                *to = part.round().clamp(0.0, 255.0) as u8;
            }
        }
        Raster {
            width: self.width,
            height: self.height,
            rgba,
        }
    }
}

/// A color, 0 to 255 a part, its hue turned `turn` degrees (0 to 360)
/// round the wheel, as light and as strong as it was (as hue, saturation
/// and value have it).
fn turned(rgb: [f64; 3], turn: f64) -> [f64; 3] {
    let most = rgb[0].max(rgb[1]).max(rgb[2]);
    let least = rgb[0].min(rgb[1]).min(rgb[2]);
    let chroma = most - least;
    if chroma <= 0.0 {
        return rgb;
    }
    let hue = if most == rgb[0] {
        ((rgb[1] - rgb[2]) / chroma).rem_euclid(6.0)
    } else if most == rgb[1] {
        (rgb[2] - rgb[0]) / chroma + 2.0
    } else {
        (rgb[0] - rgb[1]) / chroma + 4.0
    };
    // (In sixths of the way round.)
    let hue = (hue + turn / 60.0).rem_euclid(6.0);
    let rising = chroma * (1.0 - (hue.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hue as u32 {
        0 => (chroma, rising, 0.0),
        1 => (rising, chroma, 0.0),
        2 => (0.0, chroma, rising),
        3 => (0.0, rising, chroma),
        4 => (rising, 0.0, chroma),
        _ => (chroma, 0.0, rising),
    };
    [r + least, g + least, b + least]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture whose every pixel says where it is: red its column,
    /// green its row.
    fn places(across: u32, down: u32) -> Raster {
        Raster::from_fn(across, down, |x, y| [x as u8, y as u8, 7, 255])
    }

    #[test]
    fn a_part_of_a_picture_is_cut_out_of_it_alone() {
        let part = places(6, 5).cropped(1, 2, 3, 2);
        assert_eq!((part.width(), part.height()), (3, 2));
        assert_eq!(part.pixel(0, 0), [1, 2, 7, 255]);
        assert_eq!(part.pixel(2, 1), [3, 3, 7, 255]);
        // What reaches past the edges is the part within them; nothing
        // at all is a pixel.
        let edge = places(6, 5).cropped(4, 3, 10, 10);
        assert_eq!((edge.width(), edge.height()), (2, 2));
        assert_eq!(edge.pixel(1, 1), [5, 4, 7, 255]);
        let least = places(6, 5).cropped(9, 9, 0, 0);
        assert_eq!((least.width(), least.height()), (1, 1));
        assert_eq!(least.pixel(0, 0), [5, 4, 7, 255]);
        // And the whole of it is itself.
        assert_eq!(places(6, 5).cropped(0, 0, 6, 5), places(6, 5));
    }

    /// One pixel of a color, half solid.
    fn one(rgb: [u8; 3]) -> Raster {
        Raster::from_fn(1, 1, |_, _| [rgb[0], rgb[1], rgb[2], 128])
    }

    fn color(picture: &Raster) -> [u8; 4] {
        picture.pixel(0, 0)
    }

    #[test]
    fn hue_saturation_and_brightness_move_a_known_color_as_they_should() {
        let red = one([255, 0, 0]);
        // Round the wheel: a third of the way is green, and back blue;
        // half way, cyan. A gray has no hue to turn.
        assert_eq!(color(&red.adjusted(120.0, 0.0, 0.0)), [0, 255, 0, 128]);
        assert_eq!(color(&red.adjusted(-120.0, 0.0, 0.0)), [0, 0, 255, 128]);
        assert_eq!(color(&red.adjusted(180.0, 0.0, 0.0)), [0, 255, 255, 128]);
        assert_eq!(
            color(&one([200, 120, 40]).adjusted(360.0, 0.0, 0.0)),
            [200, 120, 40, 128]
        );
        let gray = one([128, 128, 128]);
        assert_eq!(color(&gray.adjusted(90.0, 1.0, 0.0)), [128, 128, 128, 128]);
        // No saturation: the gray as light as the color is to the eye;
        // twice as much: twice as far from that gray.
        assert_eq!(color(&red.adjusted(0.0, -1.0, 0.0)), [76, 76, 76, 128]);
        assert_eq!(color(&one([150, 100, 100]).adjusted(0.0, 1.0, 0.0)), [185, 85, 85, 128]);
        assert_eq!(
            color(&one([150, 100, 100]).adjusted(0.0, -0.5, 0.0)),
            [132, 107, 107, 128]
        );
        // Brighter, half way to white; darker, half way to black.
        let violet = one([100, 50, 200]);
        assert_eq!(color(&violet.adjusted(0.0, 0.0, 0.5)), [178, 153, 228, 128]);
        assert_eq!(color(&violet.adjusted(0.0, 0.0, -0.5)), [50, 25, 100, 128]);
        assert_eq!(color(&violet.adjusted(0.0, 0.0, 1.0)), [255, 255, 255, 128]);
        assert_eq!(color(&violet.adjusted(0.0, 0.0, -1.0)), [0, 0, 0, 128]);
        // All three, in that order: red turned green, weakened, lighter.
        assert_eq!(color(&red.adjusted(120.0, -0.5, 0.5)), [165, 229, 165, 128]);
        // And nothing asked is the picture as it was.
        let any = Raster::from_fn(5, 4, |x, y| [x as u8 * 50, y as u8 * 60, 90, 200]);
        assert_eq!(any.adjusted(0.0, 0.0, 0.0), any);
    }
}
