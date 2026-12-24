//! Цвета, шрифты и размеры.

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle};
use std::sync::Arc;

pub const PANEL: Color32 = Color32::from_rgb(28, 35, 41);
pub const RAISED: Color32 = Color32::from_rgb(41, 51, 59);
pub const LINE: Color32 = Color32::from_rgb(58, 70, 80);
pub const INK: Color32 = Color32::from_rgb(236, 240, 242);
pub const MUTED: Color32 = Color32::from_rgb(154, 169, 179);
pub const ACCENT: Color32 = Color32::from_rgb(244, 125, 92);
pub const ON_ACCENT: Color32 = Color32::from_rgb(38, 15, 8);

pub const ROUND: CornerRadius = CornerRadius::same(9);

pub fn text(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();
    for (name, bytes) in [("regular", include_bytes!("../fonts/GolosText-400.ttf").as_slice()), ("semibold", include_bytes!("../fonts/GolosText-600.ttf"))] {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    fonts.families.insert(FontFamily::Proportional, vec!["regular".into()]);
    fonts.families.insert(FontFamily::Monospace, vec!["regular".into()]);
    fonts.families.insert(FontFamily::Name("bold".into()), vec!["semibold".into()]);
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        for (kind, font) in [(TextStyle::Body, text(15.5)), (TextStyle::Button, text(15.5)), (TextStyle::Small, text(12.5)), (TextStyle::Heading, bold(19.0)), (TextStyle::Monospace, text(13.0))] {
            style.text_styles.insert(kind, font);
        }
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(14.0, 9.0);
        style.spacing.interact_size.y = 38.0;
        style.spacing.scroll.floating = true;
        style.interaction.selectable_labels = false;
        let v = &mut style.visuals;
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.extreme_bg_color = Color32::from_rgb(20, 25, 30);
        v.override_text_color = Some(INK);
        v.selection.bg_fill = ACCENT.gamma_multiply(0.45);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
            w.corner_radius = ROUND;
            w.bg_fill = RAISED;
            w.weak_bg_fill = RAISED;
            w.bg_stroke = Stroke::NONE;
            w.fg_stroke = Stroke::new(1.0, INK);
            w.expansion = 0.0;
        }
        v.widgets.hovered.weak_bg_fill = LINE;
        v.widgets.active.weak_bg_fill = LINE;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    });
}
