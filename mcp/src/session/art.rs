//! Art drawn for embroidery: the styles there are guides to, a style's
//! guide, and a drawing put in a design whole.

use super::{Said, Session, said};
use crate::args::{self, Args};
use crate::art::{self, STYLES};
use broidy_engine::geom::{Point, Transform};
use broidy_engine::io::{self, SvgOptions};
use serde_json::{Value, json};

impl Session {
    pub fn list_art_styles(&mut self, _: &Args) -> Said {
        let styles: Vec<Value> = (STYLES.iter())
            .map(|style| json!({"id": style.id, "name": style.name, "look": style.look}))
            .collect();
        Ok(said(json!({
            "styles": styles,
            "note": "get_art_style gives a style's guide: read it before drawing in that style. A style asked for loosely, or in another language, is the nearest of these.",
        })))
    }

    /// A style's guide, in words as they're written: how any drawing is
    /// made for embroidery, then the style's own.
    pub fn get_art_style(&mut self, args: &Args) -> Said {
        let asked = args::need_string(args, "style")?;
        let style = art::style(asked)
            .ok_or_else(|| format!("There's no art style called `{asked}`. list_art_styles says which there are."))?;
        let guide = format!("{}\n---\n\n{}", art::DRAWING, style.guide);
        Ok(vec![json!({"type": "text", "text": guide})])
    }

    /// A drawing's shapes added to the design, as [`io::add_svg`]
    /// brings them in: the middle of what's drawn at the middle of the
    /// hoop, or where it's asked for; by a name, one group.
    pub fn add_drawing(&mut self, args: &Args) -> Said {
        let svg = args::need_string(args, "svg")?;
        let center = args::point(args, "center")?.unwrap_or(Point::ZERO);
        let name = (args::string(args, "name")?.map(str::trim)).filter(|name| !name.is_empty());
        // Its words are set in the fonts there are here.
        let options = SvgOptions {
            fonts: self.library().fonts.clone(),
            ..SvgOptions::default()
        };
        let (ids, notes) = self.change(args, |design| {
            let (ids, notes) = io::add_svg(design, svg.as_bytes(), &options).map_err(|why| format!("`svg`: {why}"))?;
            for id in &ids {
                let Some(object) = design.object_mut(*id) else {
                    continue;
                };
                object.transform(Transform::translate(center));
                if let (Some(name), [_], true) = (name, ids.as_slice(), object.name.is_empty()) {
                    object.name = name.to_string();
                }
            }
            if let (Some(name), true) = (name, ids.len() > 1) {
                design.group(&ids, name);
            }
            Ok((ids, notes))
        })?;
        let mut added = self.rows(args, &ids)?;
        if !notes.is_empty() {
            added["left_out"] = json!(notes);
        }
        Ok(said(added))
    }
}
