use eframe::egui::{self, vec2, Color32, Rounding, Stroke, Visuals};

// A lighter slate theme: the header and control bar read as clear bars above the content.
pub const BG: Color32 = Color32::from_rgb(31, 34, 43);
pub const SURFACE: Color32 = Color32::from_rgb(43, 47, 59);
pub const SURFACE2: Color32 = Color32::from_rgb(58, 63, 78);
pub const HOVER: Color32 = Color32::from_rgb(72, 78, 96);
pub const BORDER: Color32 = Color32::from_rgb(76, 82, 101);
pub const TEXT: Color32 = Color32::from_rgb(241, 243, 248);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(199, 204, 217);
pub const MUTED: Color32 = Color32::from_rgb(148, 155, 172);
pub const ACCENT: Color32 = Color32::from_rgb(122, 152, 255);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(55, 66, 112);
pub const DANGER: Color32 = Color32::from_rgb(255, 120, 120);
pub const AMBER: Color32 = Color32::from_rgb(255, 178, 66);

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
