//! The tools for art drawn for embroidery: the styles there are, the
//! guide to each, and a whole drawing put in a design at once.

use super::{At, Tool, pair};
use crate::art::STYLES;
use crate::session::Session;
use serde_json::json;

pub(super) fn tools() -> Vec<Tool> {
    let styles: Vec<&str> = STYLES.iter().map(|style| style.id).collect();
    vec![
        Tool {
            name: "list_art_styles",
            title: "List art styles",
            description: "The styles of art there are guides to drawing in for embroidery (flat design, monoline, kawaii…): each with its id, its name and what it looks like, in a line. When art is asked for in no style, these are the ones to offer.".into(),
            arguments: json!({}),
            needed: &[],
            design: false,
            looks: true,
            removes: false,
            at: At::All,
            run: Session::list_art_styles,
        },
        Tool {
            name: "get_art_style",
            title: "Read an art style's guide",
            description: "The guide to drawing art in a style, to read before drawing it (a dog in flat design, a kawaii cat, a botanical spray): how a drawing is made that sews cleanly (the SVG, the smallest sizes, how fills meet, lines, cuts and colors, how it's put in the design with add_drawing, checked and put right), then what makes the style (its look, proportions, palette, stitches and what to aim for). In words, as written: not JSON.".into(),
            arguments: json!({
                "style": {"type": "string", "enum": styles, "description": "The style: its id, as list_art_styles gives it."},
            }),
            needed: &["style"],
            design: false,
            looks: true,
            removes: false,
            at: At::All,
            run: Session::get_art_style,
        },
        Tool {
            name: "add_drawing",
            title: "Add a drawing",
            description: "Puts a whole drawing in the design in one step, written as an SVG: every shape an object, sewn after what's there, in the drawing's order. A filled shape is a fill, a stroke 1 mm wide or wider a satin of its width, a narrower one a running stitch, each in its color; a shape's `id` is its name, and can say how it's sewn (\"body fill a=45\", \"smile run r=2 l=1.3\"). Transforms, `use` and basic shapes are read as drawn; gradients, see-through, masks, pictures and text in fonts there aren't here are left out (`left_out` says what). For art in a style, read get_art_style first. Its answer lists the new objects. One undo takes the whole drawing back.".into(),
            arguments: json!({
                "svg": {"type": "string", "description": "The drawing: a whole SVG document, as text. Its `width` and `height` in mm with a `viewBox` of the same numbers (width=\"80mm\" height=\"80mm\" viewBox=\"0 0 80 80\"), so that one unit is one millimetre."},
                "center": pair("Where the middle of what's drawn goes, mm. The middle of the hoop, [0, 0], where it isn't said."),
                "name": {"type": "string", "description": "What the drawing is called: its objects are made one group by this name (a drawing of one shape: the shape's name, where it has none). Left out: no group."},
            }),
            needed: &["svg"],
            design: true,
            looks: false,
            removes: false,
            at: At::All,
            run: Session::add_drawing,
        },
    ]
}
