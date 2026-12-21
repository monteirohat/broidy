//! The pictures laid on the cloth to draw over, as the window draws
//! them. Each is read once from its file in the design, and kept as two
//! pictures, one for the cloth and a small one for its row in the
//! layers' panel, for as long as a design that's open has it.
//!
//! What they are, where they lie and how strongly they show is the
//! engine's ([`broidy_engine::model::Reference`]).

use broidy_engine::model::{Design, Image};
use broidy_engine::raster::Raster;
use eframe::egui::{self, Color32, ColorImage, Id, TextureHandle, TextureId, TextureOptions, Vec2, vec2};
use std::sync::{Arc, Mutex};

/// No more pixels a side than this are kept of a picture for the
/// cloth: as fine as a screen shows it across the hoop.
const MOST: usize = 2048;
/// And of the small one, for a row.
const SMALL: usize = 96;

/// A reference picture, to draw: on the cloth, and small; and how many
/// pixels its file has, across and down, for its proportions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub whole: TextureId,
    pub small: TextureId,
    pub size: Vec2,
}

/// A picture that's been read: the one in the design it was read from,
/// and what was made of it. Nothing, of a file that couldn't be read.
struct Kept {
    image: Image,
    made: Option<(TextureHandle, TextureHandle, Vec2)>,
}

/// The pictures read so far.
#[derive(Default)]
struct Read {
    kept: Vec<Kept>,
}

/// Whether two of a design's pictures are the one file: the same bytes,
/// where they're kept. (A design and its copies share them.)
fn same(one: &Image, other: &Image) -> bool {
    std::ptr::eq(one.data(), other.data())
}

fn read(ctx: &egui::Context) -> Arc<Mutex<Read>> {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Arc<Mutex<Read>>>(Id::unique("broidy-references"))
            .clone()
    })
}

/// One of a design's pictures, to draw. Its file is read the first time
/// it's asked for, and not again while a design that's open has it.
/// None, of a file that can't be read.
pub fn drawn(ctx: &egui::Context, image: &Image) -> Option<Drawn> {
    let read = read(ctx);
    let mut read = read.lock().ok()?;
    let at = match read.kept.iter().position(|kept| same(&kept.image, image)) {
        Some(at) => at,
        None => {
            let most = MOST.min(ctx.input(|input| input.max_texture_side));
            let made = Raster::decode(image.data()).ok().map(|raster| {
                let name = format!("reference-{}", read.kept.len());
                let size = vec2(raster.width() as f32, raster.height() as f32);
                let whole = ctx.load_texture(name.clone(), scaled(&raster, most), TextureOptions::LINEAR);
                let small = ctx.load_texture(name + "-small", scaled(&raster, SMALL), TextureOptions::LINEAR);
                (whole, small, size)
            });
            read.kept.push(Kept {
                image: image.clone(),
                made,
            });
            read.kept.len() - 1
        }
    };
    (read.kept[at].made.as_ref()).map(|(whole, small, size)| Drawn {
        whole: whole.id(),
        small: small.id(),
        size: *size,
    })
}

/// Lets go of the pictures none of these designs has any more: the
/// designs that are open.
pub fn keep_only<'a>(ctx: &egui::Context, designs: impl Iterator<Item = &'a Design>, also: Option<&Image>) {
    let read = read(ctx);
    let Ok(mut read) = read.lock() else {
        return;
    };
    if read.kept.is_empty() {
        return;
    }
    // (And a picture shown early, which is in no design yet.)
    let had: Vec<&Image> = designs.flat_map(|design| &design.images).chain(also).collect();
    read.kept
        .retain(|kept| had.iter().any(|image| same(image, &kept.image)));
}

/// A picture's pixels, no more than `most` of them a side: where it
/// has more, each is the average of the ones it stands for.
pub(crate) fn scaled(raster: &Raster, most: usize) -> ColorImage {
    let (wide, tall) = (raster.width() as usize, raster.height() as usize);
    let longer = wide.max(tall);
    if longer <= most.max(1) {
        return ColorImage::from_rgba_unmultiplied([wide, tall], raster.rgba());
    }
    let side = |side: usize| (side * most).div_ceil(longer).max(1);
    let (across, down) = (side(wide), side(tall));
    let rgba = raster.rgba();
    let mut pixels = Vec::with_capacity(across * down);
    for y in 0..down {
        let rows = (y * tall / down)..((y + 1) * tall / down);
        for x in 0..across {
            let columns = (x * wide / across)..((x + 1) * wide / across);
            // (Each color by how solid it is: what's see-through
            // doesn't darken what's beside it.)
            let mut sum = [0u64; 4];
            for row in rows.clone() {
                for column in columns.clone() {
                    let at = (row * wide + column) * 4;
                    let solid = u64::from(rgba[at + 3]);
                    for part in 0..3 {
                        sum[part] += u64::from(rgba[at + part]) * solid;
                    }
                    sum[3] += solid;
                }
            }
            let count = (rows.len() * columns.len()).max(1) as u64;
            let color = |sum: u64| (sum / (255 * count)) as u8;
            pixels.push(Color32::from_rgba_premultiplied(
                color(sum[0]),
                color(sum[1]),
                color(sum[2]),
                (sum[3] / count) as u8,
            ));
        }
    }
    ColorImage::new([across, down], pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_within_the_most_is_kept_as_it_is() {
        let raster = Raster::from_fn(8, 4, |x, _| [x as u8 * 30, 0, 0, 255]);
        let kept = scaled(&raster, 8);
        assert_eq!(kept.size, [8, 4]);
        assert_eq!(kept.pixels[3], Color32::from_rgb(90, 0, 0));
    }

    #[test]
    fn a_larger_picture_is_averaged_down_at_its_proportions() {
        // Left half red, right half blue; its last row see-through.
        let raster = Raster::from_fn(8, 4, |x, y| {
            let solid = if y == 3 { 0 } else { 255 };
            if x < 4 { [200, 0, 0, solid] } else { [0, 0, 200, solid] }
        });
        let kept = scaled(&raster, 4);
        assert_eq!(kept.size, [4, 2]);
        assert_eq!(kept.pixels[0], Color32::from_rgb(200, 0, 0));
        assert_eq!(kept.pixels[3], Color32::from_rgb(0, 0, 200));
        // Half see-through, where half of what it stands for is: and
        // as red as the half that's there.
        let under = kept.pixels[4];
        assert_eq!((under.r(), under.g(), under.b(), under.a()), (100, 0, 0, 127));
        // One that's taller than wide keeps to the most down.
        let tall = scaled(&Raster::from_fn(3, 9, |_, _| [9, 9, 9, 255]), 4);
        assert_eq!(tall.size, [2, 4]);
    }
}
