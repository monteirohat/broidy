//! A picture of a design's stitches, for an agent to look at; and one
//! of where it's heavy with thread.

use broidy_engine::checks::{DensityMap, density_color};
use broidy_engine::geom::{Point, Rect, Transform};
use broidy_engine::io;
use broidy_engine::model::{Color, Hoop};
use broidy_engine::plan::StitchPlan;
use broidy_engine::raster::Raster;
use resvg::{tiny_skia, usvg};

/// The cloth a design is shown on where it doesn't say its own.
pub const CLOTH: Color = Color::rgb(244, 241, 234);

/// The picture's longer side, in pixels: the fewest, the most, and what
/// it is where it isn't said.
pub const PIXELS: (u32, u32, u32) = (256, 2048, 1024);

/// A square of a density map shows in full from this much thread on,
/// mm to the square millimetre, and fades toward the cloth with less;
/// and how much of the cloth under it it covers, at most.
const SHOWS_FROM: f64 = 1.5;
const COVERS: f64 = 0.94;

/// Cloth of the color `cloth` to draw on: the part `view` takes in (mm),
/// its longer side `pixels` long. With how many pixels a millimetre is.
fn ground(view: Rect, pixels: u32, cloth: Color) -> Result<(tiny_skia::Pixmap, f32), String> {
    let longer = view.width().max(view.height());
    if longer.is_nan() || longer <= 0.0 {
        return Err("There's nothing in that view to draw.".into());
    }
    let per_mm = (f64::from(pixels) / longer) as f32;
    let side = |mm: f64| ((mm as f32 * per_mm).ceil() as u32).max(1);
    let mut picture = tiny_skia::Pixmap::new(side(view.width()), side(view.height()))
        .ok_or("The picture couldn't be made at that size.")?;
    picture.fill(tiny_skia::Color::from_rgba8(cloth.r, cloth.g, cloth.b, 255));
    Ok((picture, per_mm))
}

/// The hoop's edge, in dashes: grey, so it shows on light cloth and on
/// dark.
fn edge(picture: &mut tiny_skia::Pixmap, hoop: Hoop, view: Rect, per_mm: f32) {
    let place = |x: f64, y: f64| ((x - view.min.x) as f32 * per_mm, (y - view.min.y) as f32 * per_mm);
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
}

/// A PNG of where a design is heavy with thread: the part of the cloth
/// `view` takes in (mm), its longer side `pixels` long, each place in
/// the color of the thread `map` has round it (see
/// [`broidy_engine::checks::density_color`]) on cloth of the color
/// `cloth`, the hoop's edge in dashes, and a ring round `heaviest`.
pub fn density_png(
    map: &DensityMap,
    heaviest: Option<Point>,
    hoop: Hoop,
    view: Rect,
    pixels: u32,
    cloth: Color,
) -> Result<Vec<u8>, String> {
    let (mut picture, per_mm) = ground(view, pixels, cloth)?;
    let (wide, a_pixel) = (picture.width() as usize, 1.0 / f64::from(per_mm));
    let under = [f64::from(cloth.r), f64::from(cloth.g), f64::from(cloth.b)];
    for (k, pixel) in picture.pixels_mut().iter_mut().enumerate() {
        let (x, y) = ((k % wide) as f64 + 0.5, (k / wide) as f64 + 0.5);
        let thread = map.smoothed(Point::new(view.min.x + x * a_pixel, view.min.y + y * a_pixel));
        if thread <= 0.0 {
            continue;
        }
        let shows = (thread / SHOWS_FROM).min(1.0) * COVERS;
        let ink = density_color(thread);
        let mix = |over: u8, under: f64| (under + (f64::from(over) - under) * shows).round() as u8;
        let mixed = [mix(ink.r, under[0]), mix(ink.g, under[1]), mix(ink.b, under[2])];
        if let Some(mixed) = tiny_skia::PremultipliedColorU8::from_rgba(mixed[0], mixed[1], mixed[2], 255) {
            *pixel = mixed;
        }
    }
    edge(&mut picture, hoop, view, per_mm);
    // The ring: a dark line with a white one under it, to show on any
    // of the map's colors and on the cloth.
    if let Some(at) = heaviest {
        let (x, y) = ((at.x - view.min.x) as f32 * per_mm, (at.y - view.min.y) as f32 * per_mm);
        let across = (pixels as f32 / 64.0).clamp(12.0, 28.0);
        if let Some(ring) = tiny_skia::PathBuilder::from_circle(x, y, across / 2.0) {
            for (rgb, width) in [((255, 255, 255), 4.5), ((30, 30, 30), 2.0)] {
                let mut paint = tiny_skia::Paint::default();
                paint.set_color_rgba8(rgb.0, rgb.1, rgb.2, 255);
                paint.anti_alias = true;
                let stroke = tiny_skia::Stroke {
                    width,
                    ..tiny_skia::Stroke::default()
                };
                picture.stroke_path(&ring, &paint, &stroke, tiny_skia::Transform::identity(), None);
            }
        }
    }
    picture
        .encode_png()
        .map_err(|e| format!("The picture couldn't be written: {e}"))
}

/// A PNG of a plan's stitches: the part of the cloth `view` takes in
/// (mm), its longer side `pixels` long, each thread in its color on
/// cloth of the color `cloth`, with the hoop's edge drawn in dashes.
pub fn png(plan: &StitchPlan, hoop: Hoop, view: Rect, pixels: u32, cloth: Color) -> Result<Vec<u8>, String> {
    png_over(plan, hoop, view, pixels, cloth, &[])
}

/// [`png`], with pictures laid on the cloth under the stitches: each
/// with what takes it, as a square of one by one, to its place on the
/// page (mm), as a design keeps the pictures it's drawn over.
pub fn png_over(
    plan: &StitchPlan,
    hoop: Hoop,
    view: Rect,
    pixels: u32,
    cloth: Color,
    under: &[(Raster, Transform)],
) -> Result<Vec<u8>, String> {
    let (mut picture, per_mm) = ground(view, pixels, cloth)?;
    let place = |x: f64, y: f64| ((x - view.min.x) as f32 * per_mm, (y - view.min.y) as f32 * per_mm);
    for (laid, at) in under {
        let (wide, tall) = (laid.width(), laid.height());
        let Some(mut pixmap) = tiny_skia::Pixmap::new(wide, tall) else {
            continue;
        };
        for (to, [red, green, blue, alpha]) in pixmap.pixels_mut().iter_mut().zip(laid.rgba().as_chunks::<4>().0) {
            *to = tiny_skia::ColorU8::from_rgba(*red, *green, *blue, *alpha).premultiply();
        }
        // From its own pixels to the square, to the page, to the picture.
        let per = f64::from(per_mm);
        let (across, down) = (per / f64::from(wide), per / f64::from(tall));
        let onto = tiny_skia::Transform::from_row(
            (at.a * across) as f32,
            (at.b * across) as f32,
            (at.c * down) as f32,
            (at.d * down) as f32,
            ((at.e - view.min.x) * per) as f32,
            ((at.f - view.min.y) * per) as f32,
        );
        let paint = tiny_skia::PixmapPaint {
            quality: tiny_skia::FilterQuality::Bilinear,
            ..tiny_skia::PixmapPaint::default()
        };
        picture.draw_pixmap(0, 0, pixmap.as_ref(), &paint, onto, None);
    }
    edge(&mut picture, hoop, view, per_mm);
    let edge = hoop.rect();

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

    #[test]
    fn the_thread_is_as_wide_in_the_picture_as_it_lies_on_the_cloth() {
        use broidy_engine::plan::{ColorBlock, Run, THREAD_WIDTH};
        // A black thread across the middle of a 100 mm hoop, in a
        // picture of ten pixels to the millimetre.
        let across: Vec<Point> = (-10..=10).map(|k| Point::new(2.0 * f64::from(k), 0.0)).collect();
        let plan = StitchPlan {
            blocks: vec![ColorBlock {
                color: Color::BLACK,
                spool: None,
                stop_before: false,
                stop_asked: false,
                runs: vec![Run {
                    points: across,
                    ..Run::default()
                }],
            }],
            ..StitchPlan::default()
        };
        let hoop = Hoop::new(100.0, 100.0);
        let png = png(&plan, hoop, hoop.rect(), 1000, CLOTH).expect("a picture");
        let picture = tiny_skia::Pixmap::decode_png(&png).expect("a PNG");
        // How much of the cloth the thread hides, down a column through
        // it (a pixel half hidden where it's drawn half over it): as many
        // pixels as the thread is wide, which is what the app's work
        // area draws it as.
        let hidden: f64 = (450..550)
            .map(|y| {
                let pixel = picture.pixel(500, y).expect("in the picture");
                1.0 - f64::from(pixel.red()) / f64::from(CLOTH.r)
            })
            .sum();
        let wide = THREAD_WIDTH * 10.0;
        assert!((hidden - wide).abs() < 0.25, "{hidden} pixels, not {wide}");
    }
}
