//! Broidy's look: its colors, its type and the shapes of its parts, as
//! `docs/ui-direction.md` sets them down.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Theme};
use std::sync::Arc;

/// A color as it's written: `0x2B6CC4`.
pub const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// A color let through by `share`, from 0 to 1.
pub fn faded(color: Color32, share: f32) -> Color32 {
    color.gamma_multiply(share)
}

/// What's picked on the cloth, and the lines the tools draw over it: a
/// blue stronger than either look's accent, the same in light and dark,
/// the cloth being as light in both.
pub const ON_CLOTH: Color32 = hex(0x0F74FF);

/// Where a satin's columns meet, over the cloth: a violet, told from the
/// cloth's blue of what's picked, the same in light and dark.
pub const JOIN: Color32 = hex(0xA15CFF);

/// The blue a thin line laid over a thread is drawn in, to be told from
/// the thread under it: the cloth's strong one, or, over a thread that's
/// near that blue itself (within [`NEAR`]), the dark look's pale one.
pub fn over_thread(under: Color32) -> Color32 {
    if apart(ON_CLOTH, under) >= NEAR {
        ON_CLOTH
    } else {
        DARK.accent
    }
}

/// How far apart two colors are to the eye, by the weighted distance
/// between them that leans on the red they have: 0 for the same, about
/// 765 from black to white.
fn apart(a: Color32, b: Color32) -> f32 {
    let part = |of: fn(&Color32) -> u8| f32::from(of(&a)) - f32::from(of(&b));
    let red = (f32::from(a.r()) + f32::from(b.r())) / 2.0;
    let (r, g, b) = (part(Color32::r), part(Color32::g), part(Color32::b));
    ((2.0 + red / 256.0) * r * r + 4.0 * g * g + (2.0 + (255.0 - red) / 256.0) * b * b).sqrt()
}

/// How near the cloth's blue a thread is for a line in it to be lost.
const NEAR: f32 = 150.0;

/// The colors of the window's parts, light or dark.
pub struct Palette {
    /// What's chosen, and the one button that goes ahead.
    pub accent: Color32,
    /// Text and icons on a solid accent.
    pub on_accent: Color32,
    /// Behind the gallery's pages.
    pub window: Color32,
    /// A card or a tile on the window.
    pub card: Color32,
    /// The bars: where the iPad has frosted glass, a solid color.
    pub bar: Color32,
    /// A menu, a popover, a dialog.
    pub popover: Color32,
    pub field: Color32,
    pub divider: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub error: Color32,
    /// What's on, and what went well.
    pub success: Color32,
    /// What's likely to come out badly.
    pub warning: Color32,
    /// Round the hoop.
    pub table: Color32,
    pub ruler: Color32,
}

/// The hoop's outline, the same in light and dark.
pub const HOOP_EDGE: Color32 = hex(0x8C8C8C);

/// The mark's cloth and thread.
pub const MARK_CLOTH: Color32 = hex(0x1E3A66);
pub const MARK_THREAD: Color32 = hex(0xC9945F);

const LIGHT: Palette = Palette {
    accent: hex(0x2B6CC4),
    on_accent: Color32::WHITE,
    window: hex(0xF2F2F7),
    card: Color32::WHITE,
    bar: hex(0xF6F6F6),
    popover: hex(0xFBFBFB),
    field: Color32::from_rgba_premultiplied(14, 14, 15, 31),
    divider: Color32::from_rgba_premultiplied(17, 17, 19, 74),
    text: Color32::BLACK,
    text_secondary: hex(0x77777B),
    error: hex(0xFF3B30),
    success: hex(0x34C759),
    warning: hex(0xFF9500),
    table: hex(0xE6E3DE),
    ruler: hex(0xFBFBFA),
};

const DARK: Palette = Palette {
    accent: hex(0x8FB4EE),
    on_accent: Color32::WHITE,
    // (Not the iPad's black: on a desk's screen, the table's dark.)
    window: hex(0x1A1A1C),
    card: hex(0x242426),
    bar: hex(0x2A2A2C),
    popover: hex(0x323234),
    field: Color32::from_rgba_premultiplied(29, 29, 31, 61),
    divider: Color32::from_rgba_premultiplied(50, 50, 53, 153),
    text: Color32::WHITE,
    text_secondary: hex(0x98989F),
    error: hex(0xFF453A),
    success: hex(0x30D158),
    warning: hex(0xFF9F0A),
    table: hex(0x1A1A1C),
    ruler: hex(0x2B2B2E),
};

impl Palette {
    /// Behind a chosen button.
    pub fn accent_wash(&self) -> Color32 {
        faded(self.accent, 0.16)
    }

    /// Behind a chosen row.
    pub fn accent_wash_soft(&self) -> Color32 {
        faded(self.accent, 0.14)
    }

    /// Behind something the pointer is over, and an unchosen chip.
    pub fn quiet_fill(&self) -> Color32 {
        faded(self.text, 0.07)
    }

    /// Behind something being pressed.
    pub fn pressed_fill(&self) -> Color32 {
        faded(self.text, 0.12)
    }

    /// An icon that isn't chosen.
    pub fn icon(&self) -> Color32 {
        faded(self.text, 0.78)
    }
}

/// The colors to draw in now.
pub fn palette(ctx: &egui::Context) -> &'static Palette {
    match ctx.theme() {
        Theme::Light => &LIGHT,
        Theme::Dark => &DARK,
    }
}

/// The corners of small controls, of tiles, and of cards.
pub const SMALL: f32 = 9.0;
pub const TILE: f32 = 14.0;

/// The weights of the interface's font past regular.
pub const MEDIUM: &str = "medium";
pub const SEMIBOLD: &str = "semibold";
pub const BOLD: &str = "bold";

/// Text of a size, in one of the weights.
pub fn font(size: f32, weight: &str) -> FontId {
    FontId::new(size, FontFamily::Name(weight.into()))
}

/// Text of a size, regular.
pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Code: file types, colors as numbers.
pub fn code(size: f32) -> FontId {
    FontId::monospace(size)
}

/// The interface's font, in its regular weight: the file itself.
pub const INTER: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");

/// Gives the window Broidy's fonts and colors.
pub fn apply(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::empty();
    let files: [(&str, &[u8], FontFamily); 5] = [
        ("inter", INTER, FontFamily::Proportional),
        (
            "inter-medium",
            include_bytes!("../assets/fonts/Inter-Medium.ttf"),
            FontFamily::Name(MEDIUM.into()),
        ),
        (
            "inter-semibold",
            include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
            FontFamily::Name(SEMIBOLD.into()),
        ),
        (
            "inter-bold",
            include_bytes!("../assets/fonts/Inter-Bold.ttf"),
            FontFamily::Name(BOLD.into()),
        ),
        (
            "jetbrains-mono",
            include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
            FontFamily::Monospace,
        ),
    ];
    for (name, file, family) in files {
        fonts
            .font_data
            .insert(name.to_string(), Arc::new(egui::FontData::from_static(file)));
        // (A letter a weight doesn't have is taken from the regular.)
        let mut faces = vec![name.to_string()];
        if name != "inter" {
            faces.push("inter".to_string());
        }
        fonts.families.insert(family, faces);
    }
    // (A family for each writing the computer's fonts are for, where a
    // language is named in its own: Inter, and then that writing's font.)
    for writing in crate::script_fonts::Writing::ALL {
        (fonts.families).insert(writing.family(), vec!["inter".to_string()]);
    }
    ctx.set_fonts(fonts);
    // (And, for the letters Inter hasn't, the computer's own fonts.)
    crate::script_fonts::give(ctx);

    for (theme, colors) in [(Theme::Light, &LIGHT), (Theme::Dark, &DARK)] {
        ctx.style_mut_of(theme, |style| {
            style.text_styles = [
                (TextStyle::Heading, font(16.0, BOLD)),
                (TextStyle::Body, regular(13.0)),
                (TextStyle::Button, regular(13.0)),
                (TextStyle::Small, regular(11.0)),
                (TextStyle::Monospace, code(12.0)),
            ]
            .into();
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.spacing.button_padding = egui::vec2(10.0, 5.0);
            style.spacing.menu_margin = egui::Margin::same(6);
            style.spacing.interact_size.y = 26.0;

            let visuals = &mut style.visuals;
            visuals.dark_mode = theme == Theme::Dark;
            visuals.override_text_color = Some(colors.text);
            visuals.panel_fill = colors.bar;
            visuals.window_fill = colors.popover;
            visuals.extreme_bg_color = colors.field;
            visuals.faint_bg_color = colors.quiet_fill();
            visuals.hyperlink_color = colors.accent;
            visuals.selection.bg_fill = colors.accent_wash();
            visuals.selection.stroke = Stroke::new(1.0, colors.accent);
            visuals.window_corner_radius = CornerRadius::same(TILE as u8);
            visuals.menu_corner_radius = CornerRadius::same(SMALL as u8);
            visuals.window_stroke = Stroke::new(1.0, colors.divider);
            // The one shadow a panel has: black 14%, blur 14, down 4.
            let shadow = egui::Shadow {
                offset: [0, 4],
                blur: 14,
                spread: 0,
                color: Color32::from_black_alpha(36),
            };
            visuals.window_shadow = shadow;
            visuals.popup_shadow = shadow;

            let corners = CornerRadius::same(6);
            let quiet = Stroke::NONE;
            let widgets = &mut visuals.widgets;
            widgets.noninteractive.bg_stroke = Stroke::new(1.0, colors.divider);
            widgets.noninteractive.fg_stroke = Stroke::new(1.0, colors.text);
            widgets.noninteractive.corner_radius = corners;
            for (state, fill) in [
                (&mut widgets.inactive, colors.quiet_fill()),
                (&mut widgets.hovered, colors.pressed_fill()),
                (&mut widgets.active, colors.accent_wash()),
                (&mut widgets.open, colors.accent_wash()),
            ] {
                state.bg_fill = fill;
                state.weak_bg_fill = fill;
                state.bg_stroke = quiet;
                state.fg_stroke = Stroke::new(1.0, colors.text);
                state.corner_radius = corners;
                state.expansion = 0.0;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line over a thread is in the cloth's strong blue, on navy, on
    /// black, on white and on red; over a thread that's about that blue
    /// itself, it's in the pale one.
    #[test]
    fn a_line_over_a_thread_is_in_the_blue_thats_told_from_it() {
        for thread in [0x1D2F5F, 0x000000, 0xFFFFFF, 0xC8102E, 0x8FB4EE] {
            assert_eq!(over_thread(hex(thread)), ON_CLOTH, "{thread:06X}");
        }
        for thread in [0x0F74FF, 0x2B6CC4, 0x1E90FF] {
            assert_eq!(over_thread(hex(thread)), DARK.accent, "{thread:06X}");
        }
    }
}
