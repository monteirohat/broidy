//! A picture of a design's stitches, for an agent to look at.

use broidy_engine::geom::Rect;
use broidy_engine::io;
use broidy_engine::model::{Color, Hoop};
use broidy_engine::plan::StitchPlan;
use resvg::{tiny_skia, usvg};

/// The cloth a design is shown on where it doesn't say its own.
pub const CLOTH: Color = Color::rgb(244, 241, 234);

/// The picture's longer side, in pixels: the fewest, the most, and what
/// it is where it isn't said.
pub const PIXELS: (u32, u32, u32) = (256, 2048, 1024);

/// A PNG of a plan's stitches: the part of the cloth `view` takes in
/// (mm), its longer side `pixels` long, each thread in its color on
/// cloth of the color `cloth`, with the hoop's edge drawn in dashes.
pub fn png(plan: &StitchPlan, hoop: Hoop, view: Rect, pixels: u32, cloth: Color) -> Result<Vec<u8>, String> {
    let longer = view.width().max(view.height());
    if longer.is_nan() || longer <= 0.0 {
        return Err("There's nothing in that view to draw.".into());
    }
    let per_mm = (f64::from(pixels) / longer) as f32;
    let side = |mm: f64| ((mm as f32 * per_mm).ceil() as u32).max(1);
    let mut picture = tiny_skia::Pixmap::new(side(view.width()), side(view.height()))
        .ok_or("The picture couldn't be made at that size.")?;
    picture.fill(tiny_skia::Color::from_rgba8(cloth.r, cloth.g, cloth.b, 255));
    let place = |x: f64, y: f64| ((x - view.min.x) as f32 * per_mm, (y - view.min.y) as f32 * per_mm);

    // The hoop's edge: grey, so it shows on light cloth and on dark.
    let edge = hoop.rect();
    let ((left, top), (right, bottom)) = (place(edge.min.x, edge.min.y), place(edge.max.x, edge.max.y));
    if let Some(edge) = tiny_skia::Rect::from_ltrb(left, top, right, bottom) {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color_rgba8(128, 128, 128, 200);
        let stroke = tiny_skia::Stroke {
            width: 1.5,
            dash: tiny_skia::StrokeDash::new(vec![8.0, 6.0], 0.0),
            ..tiny_skia::Stroke::default()
        };
        let path = tiny_skia::PathBuilder::from_rect(edge);
        picture.stroke_path(&path, &paint, &stroke, tiny_skia::Transform::identity(), None);
    }

    // The stitches, as the engine draws them on a page that's the hoop.
    let drawing = io::plan_to_svg(plan, hoop);
    let tree = usvg::Tree::from_str(&drawing, &usvg::Options::default())
        .map_err(|e| format!("The stitches couldn't be drawn: {e}"))?;
    let scale = per_mm * hoop.width as f32 / tree.size().width();
    let (x, y) = place(edge.min.x, edge.min.y);
    let onto = tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, x, y);
    resvg::render(&tree, onto, &mut picture.as_mut());
    picture
        .encode_png()
        .map_err(|e| format!("The picture couldn't be written: {e}"))
}

/// Bytes as base64 text, the way a picture is sent to an agent.
pub fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let bits = three.iter().fold(0u32, |bits, &byte| bits << 8 | u32::from(byte)) << (8 * (3 - three.len()));
        for place in 0..4 {
            if place <= three.len() {
                out.push(char::from(LETTERS[(bits >> (18 - 6 * place) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_are_written_as_base64() {
        for (bytes, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
        ] {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
        assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "+//+");
    }
}
