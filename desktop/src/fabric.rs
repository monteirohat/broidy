//! The cloth a design is previewed on, as pictures: a tile of each weave
//! in the cloth's color, to lay side by side over the hoop and to choose
//! a weave by. The weaves and what each looks like are the engine's.
//!
//! A tile takes a moment to work out the first time, so it's worked out
//! aside, and shown once it's there; dyeing it another color takes none.

use broidy_engine::model::Color;
use broidy_engine::weave::{Tile, Weave};
use eframe::egui::{self, ColorImage, TextureHandle, TextureId, TextureOptions, TextureWrapMode};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// How fine a tile laid over the hoop can be, places a side: the
/// coarsest that's as fine as there's any seeing is the one laid.
pub const SIDES: [usize; 6] = [16, 32, 64, 128, 256, 512];
/// How fine a tile to choose a weave by is.
pub const CHOICE: usize = 128;
/// No more pictures than this are kept: the ones made longest ago go
/// first.
const MOST: usize = 40;

/// What a picture is of.
type Dyed = (Weave, usize, Color);
/// A tile worked out, in no color yet: of which weave, and how fine.
type Made = (Weave, usize, Tile);

/// The weaves' tiles.
pub struct Fabrics {
    /// The tiles worked out, in no color yet.
    plain: HashMap<(Weave, usize), Arc<Tile>>,
    /// The ones being worked out.
    making: HashSet<(Weave, usize)>,
    made: (Sender<Made>, Receiver<Made>),
    /// The pictures there are, and the order they were made in.
    pictures: HashMap<Dyed, TextureHandle>,
    order: Vec<Dyed>,
}

impl Default for Fabrics {
    fn default() -> Self {
        Fabrics {
            plain: HashMap::new(),
            making: HashSet::new(),
            made: channel(),
            pictures: HashMap::new(),
            order: Vec::new(),
        }
    }
}

impl Fabrics {
    /// Whether any tile is still being worked out.
    pub fn is_making(&self) -> bool {
        !self.making.is_empty()
    }

    /// A weave's tile in a cloth's color, `side` places a side: laid side
    /// by side, tiles show no seam. Where it isn't worked out yet it's
    /// set to be, and the nearest there is of the weave is given until
    /// it is: none, with none of it yet.
    pub fn tile(&mut self, ctx: &egui::Context, weave: Weave, cloth: Color, side: usize) -> Option<TextureId> {
        while let Ok((weave, side, tile)) = self.made.1.try_recv() {
            self.making.remove(&(weave, side));
            self.plain.insert((weave, side), Arc::new(tile));
        }
        if !self.plain.contains_key(&(weave, side)) && self.making.insert((weave, side)) {
            let (made, ctx) = (self.made.0.clone(), ctx.clone());
            std::thread::spawn(move || {
                if made.send((weave, side, weave.tile(side))).is_ok() {
                    ctx.request_repaint();
                }
            });
        }
        // The one asked for, or the one nearest it in fineness.
        let side = (self.plain.keys())
            .filter(|(other, _)| *other == weave)
            .map(|(_, there)| *there)
            .min_by_key(|there| there.abs_diff(side))?;
        let dyed = (weave, side, cloth);
        if !self.pictures.contains_key(&dyed) {
            let tile = self.plain.get(&(weave, side))?;
            let picture = ColorImage::from_rgba_unmultiplied([tile.side, tile.side], &tile.colored(cloth));
            // (Laid side by side: it goes round at its edges.)
            let options = TextureOptions {
                wrap_mode: TextureWrapMode::Repeat,
                ..TextureOptions::LINEAR
            };
            let name = format!("fabric-{}-{side}-{}", weave.key(), cloth.to_hex());
            self.pictures.insert(dyed, ctx.load_texture(name, picture, options));
            self.order.push(dyed);
            while self.order.len() > MOST {
                let old = self.order.remove(0);
                self.pictures.remove(&old);
            }
        }
        self.pictures.get(&dyed).map(TextureHandle::id)
    }
}
