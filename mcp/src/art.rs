//! The styles of art an agent draws for embroidery, and the guide to
//! each: how a drawing is made that sews cleanly, whatever its style,
//! and what makes the style. The guides are the files in `art/`, kept
//! in the server, for an agent that has nothing of the computer but
//! the server's tools.

/// A style of art.
pub struct Style {
    /// What it's asked for by.
    pub id: &'static str,
    /// What it's called.
    pub name: &'static str,
    /// What it looks like, in a line.
    pub look: &'static str,
    /// Its guide.
    pub guide: &'static str,
}

/// How a drawing is made for embroidery, whatever its style.
pub const DRAWING: &str = include_str!("../art/drawing.md");

/// The styles there are, the plainest first.
pub const STYLES: [Style; 9] = [
    Style {
        id: "flat-design",
        name: "Flat Design",
        look: "Solid shapes of flat color with no outline and no shading: simple rounded forms, about three tones a subject, the detail in the silhouette, a patch of another tone or a few plain lines.",
        guide: include_str!("../art/styles/flat-design.md"),
    },
    Style {
        id: "monoline",
        name: "Monoline",
        look: "The whole drawing in one line weight, as if done with one pen. No fills: light, quick to sew, one thread.",
        guide: include_str!("../art/styles/monoline.md"),
    },
    Style {
        id: "silhouette",
        name: "Silhouette",
        look: "The subject as one solid shape in one color, known by its outline alone; detail is cut out of it and shows the cloth.",
        guide: include_str!("../art/styles/silhouette.md"),
    },
    Style {
        id: "minimalist",
        name: "Minimalist",
        look: "The fewest elements that still say the subject, three to eight, with a lot of cloth showing.",
        guide: include_str!("../art/styles/minimalist.md"),
    },
    Style {
        id: "cute-cartoon",
        name: "Cute Cartoon",
        look: "A soft, friendly character of a few flat shapes with no outline: chunky rounded forms, small dot eyes, a tiny smile, a few muted, warm colors.",
        guide: include_str!("../art/styles/cute-cartoon.md"),
    },
    Style {
        id: "kawaii",
        name: "Kawaii",
        look: "The Japanese cute: a small character with a huge head and a pose, a soft dark-brown outline, big eyes with a highlight, pink blush and often an accessory. Even a flower has a face.",
        guide: include_str!("../art/styles/kawaii.md"),
    },
    Style {
        id: "geometric",
        name: "Geometric",
        look: "The subject built from plain geometry: triangles, circles, arcs and straight edges at set angles, faceted in two or three tones.",
        guide: include_str!("../art/styles/geometric.md"),
    },
    Style {
        id: "paper-cut",
        name: "Paper Cut",
        look: "Layers of cut paper stacked on each other, each with a slight shadow under its edge, so the picture seems to stand off the cloth.",
        guide: include_str!("../art/styles/paper-cut.md"),
    },
    Style {
        id: "vintage-botanical",
        name: "Vintage Botanical",
        look: "Plants only: a spray of wild flowers as hand embroidery drew them, the flowers outlined, long leaves half in slanting satin, all growing from one point. Satin and running stitch, no fills.",
        guide: include_str!("../art/styles/vintage-botanical.md"),
    },
];

/// A style by what it's asked for: its id or its name, however it's
/// cased, spaced or hyphenated.
pub fn style(asked: &str) -> Option<&'static Style> {
    let plain = |said: &str| -> String {
        (said.chars().filter(|c| c.is_alphanumeric()))
            .flat_map(char::to_lowercase)
            .collect()
    };
    let asked = plain(asked);
    (STYLES.iter()).find(|style| plain(style.id) == asked || plain(style.name) == asked)
}
