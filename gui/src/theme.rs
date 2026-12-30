//! Colours and spacing. White sheets on a quiet grey-green desk, one petrol accent for what is
//! active; red and amber are kept for errors and warnings.

use eframe::egui::{self, Color32, CornerRadius, Margin, Shadow, Stroke, Theme, Visuals, vec2};

pub struct Palette {
    pub desk: Color32,
    pub sheet: Color32,
    /// Rows of titles; deeper levels get the lighter one.
    pub band: Color32,
    pub band_light: Color32,
    pub control: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_tint: Color32,
    pub on_accent: Color32,
    pub warning: Color32,
    pub error: Color32,
    pub error_tint: Color32,
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

const LIGHT: Palette = Palette {
    desk: rgb(0xF0_F3F1),
    sheet: rgb(0xFF_FFFF),
    band: rgb(0xDF_E7E3),
    band_light: rgb(0xEE_F3F0),
    control: rgb(0xE3_E9E6),
    border: rgb(0xCB_D4CF),
    text: rgb(0x1A_2420),
    muted: rgb(0x56_635D),
    accent: rgb(0x0B_6A5B),
    accent_tint: rgb(0xD3_EAE4),
    on_accent: rgb(0xFF_FFFF),
    warning: rgb(0x8A_5200),
    error: rgb(0xB3_261E),
    error_tint: rgb(0xFB_E4E1),
};

const DARK: Palette = Palette {
    desk: rgb(0x14_1918),
    sheet: rgb(0x1C_2221),
    band: rgb(0x2E_3835),
    band_light: rgb(0x25_2D2B),
    control: rgb(0x2F_3936),
    border: rgb(0x3C_4743),
    text: rgb(0xE4_EAE7),
    muted: rgb(0xA8_B5AF),
    accent: rgb(0x5C_C2AE),
    accent_tint: rgb(0x1F_463F),
    on_accent: rgb(0x0C_1F1B),
    warning: rgb(0xE5_AC52),
    error: rgb(0xF4_8C83),
    error_tint: rgb(0x48_2320),
};

pub fn palette(ui: &egui::Ui) -> &'static Palette {
    if ui.visuals().dark_mode { &DARK } else { &LIGHT }
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_visuals_of(Theme::Light, visuals(Visuals::light(), &LIGHT));
    ctx.set_visuals_of(Theme::Dark, visuals(Visuals::dark(), &DARK));
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(10.0, 5.0);
        style.spacing.interact_size.y = 28.0;
        style.spacing.menu_margin = Margin::same(8);
        style.interaction.selectable_labels = false;
        for (kind, size) in [
            (egui::TextStyle::Small, 12.0),
            (egui::TextStyle::Body, 14.0),
            (egui::TextStyle::Button, 14.0),
            (egui::TextStyle::Heading, 20.0),
        ] {
            style.text_styles.insert(kind, egui::FontId::proportional(size));
        }
    });
}

fn visuals(mut v: Visuals, p: &Palette) -> Visuals {
    let radius = CornerRadius::same(4);
    let widget = |fill: Color32, border: Color32, text: Color32| egui::style::WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(1.0, border),
        corner_radius: radius,
        fg_stroke: Stroke::new(1.0, text),
        expansion: 0.0,
    };
    v.widgets.noninteractive = widget(p.sheet, p.border, p.text);
    v.widgets.inactive = widget(p.control, p.control, p.text);
    v.widgets.hovered = widget(p.band, p.accent, p.text);
    v.widgets.active = widget(p.accent_tint, p.accent, p.text);
    v.widgets.open = widget(p.accent_tint, p.accent, p.text);
    v.selection.bg_fill = p.accent_tint;
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.weak_text_color = Some(p.muted);
    v.panel_fill = p.desk;
    v.window_fill = p.sheet;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    v.extreme_bg_color = p.sheet;
    v.text_edit_bg_color = Some(p.sheet);
    v.faint_bg_color = p.band_light;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.error;
    v.hyperlink_color = p.accent;
    v.window_shadow = Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(60) };
    v.popup_shadow = Shadow { offset: [0, 3], blur: 12, spread: 0, color: Color32::from_black_alpha(40) };
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contrast as WCAG defines it, from 1 to 21.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let linear = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b()) + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn all_writing_is_readable_on_what_it_stands_on() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        for (theme, p) in [("light", &LIGHT), ("dark", &DARK)] {
            let pairs = [
                ("text on desk", p.text, p.desk),
                ("text on sheet", p.text, p.sheet),
                ("text on band", p.text, p.band),
                ("text on light band", p.text, p.band_light),
                ("text on control", p.text, p.control),
                ("text on selection", p.text, p.accent_tint),
                ("muted on desk", p.muted, p.desk),
                ("muted on sheet", p.muted, p.sheet),
                ("muted on selection", p.muted, p.accent_tint),
                ("accent on sheet", p.accent, p.sheet),
                ("accent on selection", p.accent, p.accent_tint),
                ("button", p.on_accent, p.accent),
                ("delete button", p.on_accent, p.error),
                ("warning on desk", p.warning, p.desk),
                ("warning on sheet", p.warning, p.sheet),
                ("error on sheet", p.error, p.sheet),
                ("error on its tint", p.error, p.error_tint),
            ];
            for (what, ink, ground) in pairs {
                let found = contrast(ink, ground);
                assert!(found >= 4.5, "{theme}: {what} has {found:.2}, 4.5 is the least");
            }
        }
    }
}
