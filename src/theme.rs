//! Colours, fonts and widget styling.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke,
    TextStyle, Theme, Visuals,
};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub surface_2: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub success: Color32,
    pub error: Color32,
}

impl Palette {
    pub const DARK: Self = Self {
        bg: Color32::from_rgb(0x0F, 0x0F, 0x10),
        surface: Color32::from_rgb(0x17, 0x17, 0x19),
        surface_2: Color32::from_rgb(0x1E, 0x1E, 0x21),
        hover: Color32::from_rgb(0x27, 0x27, 0x2A),
        border: Color32::from_rgb(0x26, 0x26, 0x29),
        border_strong: Color32::from_rgb(0x34, 0x34, 0x38),
        text: Color32::from_rgb(0xED, 0xED, 0xED),
        muted: Color32::from_rgb(0x9A, 0x9A, 0xA0),
        accent: Color32::from_rgb(0x4C, 0x8D, 0xFF),
        accent_hover: Color32::from_rgb(0x6A, 0xA1, 0xFF),
        accent_soft: Color32::from_rgb(0x1A, 0x24, 0x38),
        on_accent: Color32::WHITE,
        success: Color32::from_rgb(0x4C, 0xC3, 0x8A),
        error: Color32::from_rgb(0xE5, 0x48, 0x4D),
    };

    pub const LIGHT: Self = Self {
        bg: Color32::from_rgb(0xFA, 0xFA, 0xFA),
        surface: Color32::WHITE,
        surface_2: Color32::from_rgb(0xF4, 0xF4, 0xF5),
        hover: Color32::from_rgb(0xE9, 0xE9, 0xEB),
        border: Color32::from_rgb(0xE4, 0xE4, 0xE7),
        border_strong: Color32::from_rgb(0xD0, 0xD0, 0xD4),
        text: Color32::from_rgb(0x17, 0x17, 0x17),
        muted: Color32::from_rgb(0x60, 0x60, 0x66),
        accent: Color32::from_rgb(0x25, 0x63, 0xEB),
        accent_hover: Color32::from_rgb(0x1D, 0x4E, 0xD8),
        accent_soft: Color32::from_rgb(0xE8, 0xEF, 0xFD),
        on_accent: Color32::WHITE,
        success: Color32::from_rgb(0x16, 0xA3, 0x4A),
        error: Color32::from_rgb(0xDC, 0x26, 0x26),
    };

    pub fn get(dark: bool) -> Self {
        if dark { Self::DARK } else { Self::LIGHT }
    }
}

/// Blends `a` towards `b` by `t` (0 to 1).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

pub fn body(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn icon(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

/// Glyphs from Segoe Fluent Icons / Segoe MDL2 Assets.
pub mod glyph {
    pub const SUN: &str = "\u{E706}";
    pub const MOON: &str = "\u{E708}";
    pub const OPEN: &str = "\u{E8A7}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const FOLDER: &str = "\u{E838}";
    pub const BUG: &str = "\u{EBE8}";
    pub const INFO: &str = "\u{E946}";
    pub const CHEVRON_DOWN: &str = "\u{E70D}";
    pub const KEYBOARD: &str = "\u{E765}";
    pub const WARNING: &str = "\u{E7BA}";
}

/// Loads Segoe UI and the Windows icon font. Any font that's missing just
/// falls back to egui's built-in one.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let fonts_dir = std::path::Path::new(&std::env::var("WINDIR").unwrap_or("C:\\Windows".into()))
        .join("Fonts");

    let mut load = |name: &str, file: &str| {
        let bytes = std::fs::read(fonts_dir.join(file)).ok()?;
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_owned(bytes)));
        Some(name.to_string())
    };
    let regular = load("segoe", "segoeui.ttf");
    let semibold = load("segoe-semibold", "seguisb.ttf");
    let symbols = load("segoe-symbol", "seguisym.ttf");
    let icons = load("icons", "SegoeIcons.ttf").or_else(|| load("icons", "segmdl2.ttf"));

    let builtin = fonts.families[&FontFamily::Proportional].clone();
    let mut text: Vec<String> = regular.into_iter().collect();
    text.extend(builtin);
    text.extend(symbols);

    let mut bold: Vec<String> = semibold.into_iter().collect();
    bold.extend(text.clone());
    let mut icon: Vec<String> = icons.into_iter().collect();
    icon.extend(text.clone());

    fonts.families.insert(FontFamily::Proportional, text);
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), bold);
    fonts
        .families
        .insert(FontFamily::Name("icons".into()), icon);
    ctx.set_fonts(fonts);
}

fn visuals(p: &Palette, dark: bool) -> Visuals {
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let radius = CornerRadius::same(8);

    v.override_text_color = Some(p.text);
    v.weak_text_color = Some(p.muted);
    v.hyperlink_color = p.accent;
    v.faint_bg_color = p.surface_2;
    v.extreme_bg_color = p.surface_2;
    v.text_edit_bg_color = Some(p.surface_2);
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(8);
    v.error_fg_color = p.error;
    v.selection.bg_fill = mix(p.accent, p.surface, 0.55);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.text_cursor.stroke = Stroke::new(1.5, p.accent);

    let w = &mut v.widgets;
    for (state, fill, border) in [
        (&mut w.noninteractive, p.surface, p.border),
        (&mut w.inactive, p.surface_2, p.border),
        (&mut w.hovered, p.hover, p.border_strong),
        (&mut w.active, p.hover, p.accent),
        (&mut w.open, p.surface_2, p.accent),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, border);
        state.fg_stroke = Stroke::new(1.0, p.text);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }

    v.popup_shadow = egui::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 100 } else { 16 }),
    };
    v.window_shadow = v.popup_shadow;
    v
}

/// Sets up the dark and light styles and switches to one of them.
pub fn apply(ctx: &egui::Context, dark: bool) {
    ctx.options_mut(|opt| {
        for (style, is_dark) in [
            (Arc::make_mut(&mut opt.dark_style), true),
            (Arc::make_mut(&mut opt.light_style), false),
        ] {
            style.visuals = visuals(&Palette::get(is_dark), is_dark);
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(12.0, 8.0);
            style.spacing.interact_size.y = 36.0;
            style.spacing.menu_margin = Margin::same(4);
            style.spacing.combo_height = 320.0;
            style.animation_time = 0.15;
            style.text_styles.insert(TextStyle::Body, body(14.0));
            style.text_styles.insert(TextStyle::Button, body(14.0));
            style.text_styles.insert(TextStyle::Small, body(12.0));
            style.text_styles.insert(TextStyle::Heading, strong(18.0));
        }
    });
    ctx.set_theme(if dark { Theme::Dark } else { Theme::Light });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mix_blends_colors() {
        let black = Color32::from_rgb(0, 0, 0);
        let color = Color32::from_rgb(200, 100, 50);
        assert_eq!(mix(black, color, 0.0), black);
        assert_eq!(mix(black, color, 1.0), color);
        assert_eq!(mix(black, color, 0.5), Color32::from_rgb(100, 50, 25));
        assert_eq!(mix(black, color, 7.0), color);
    }
}
