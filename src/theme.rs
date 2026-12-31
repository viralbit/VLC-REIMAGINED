use eframe::egui::{self, vec2, Color32, Rounding, Stroke, Visuals};

pub const BG: Color32 = Color32::from_rgb(15, 16, 20);
pub const SURFACE: Color32 = Color32::from_rgb(23, 25, 31);
pub const SURFACE2: Color32 = Color32::from_rgb(33, 36, 44);
pub const HOVER: Color32 = Color32::from_rgb(42, 46, 56);
pub const BORDER: Color32 = Color32::from_rgb(45, 49, 59);
pub const TEXT: Color32 = Color32::from_rgb(232, 234, 240);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(176, 181, 194);
pub const MUTED: Color32 = Color32::from_rgb(120, 127, 142);
pub const ACCENT: Color32 = Color32::from_rgb(108, 140, 255);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(34, 42, 74);
pub const DANGER: Color32 = Color32::from_rgb(255, 107, 107);

pub fn apply(ctx: &egui::Context) {
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SURFACE;
    v.extreme_bg_color = SURFACE2;
    v.faint_bg_color = SURFACE;
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.window_rounding = Rounding::same(12.0);
    v.menu_rounding = Rounding::same(8.0);
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = ACCENT_SOFT;
    v.selection.stroke = Stroke::new(1.0, ACCENT);

    let r = Rounding::same(6.0);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = r;
    }
    v.widgets.noninteractive.bg_fill = SURFACE;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_SOFT);

    v.widgets.inactive.bg_fill = SURFACE2;
    v.widgets.inactive.weak_bg_fill = SURFACE2;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);

    v.widgets.hovered.bg_fill = HOVER;
    v.widgets.hovered.weak_bg_fill = HOVER;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);

    v.widgets.active.bg_fill = ACCENT_SOFT;
    v.widgets.active.weak_bg_fill = ACCENT_SOFT;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);

    v.widgets.open.bg_fill = HOVER;
    v.widgets.open.weak_bg_fill = HOVER;
    ctx.set_visuals(v);

    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.menu_margin = egui::Margin::same(6.0);
    });
}
