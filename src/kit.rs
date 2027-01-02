//! Small UI kit: vector icons drawn with the painter (no icon fonts needed),
//! icon buttons and a custom seek/volume bar.

use crate::theme;
use eframe::egui::{
    pos2, vec2, Color32, CursorIcon, Painter, Rect, Response, Sense, Shape, Stroke, Ui,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Play,
    Pause,
    Stop,
    Prev,
    Next,
    Volume,
    Mute,
    Fullscreen,
    Playlist,
    Folder,
    Video,
    Audio,
    Up,
    Drive,
    Pin,
    PinFilled,
    Clock,
}

pub fn draw(p: &Painter, icon: Icon, r: Rect, c: Color32) {
    let pt = |x: f32, y: f32| pos2(r.min.x + r.width() * x, r.min.y + r.height() * y);
    let w = (r.width() * 0.09).max(1.4);
    let st = Stroke::new(w, c);
    let tri = |a: Pos, b: Pos, d: Pos| Shape::convex_polygon(vec![a, b, d], c, Stroke::NONE);
    type Pos = eframe::egui::Pos2;

    match icon {
        Icon::Play => {
            p.add(tri(pt(0.28, 0.14), pt(0.28, 0.86), pt(0.88, 0.5)));
        }
        Icon::Pause => {
            p.rect_filled(Rect::from_min_max(pt(0.22, 0.16), pt(0.42, 0.84)), 1.5, c);
            p.rect_filled(Rect::from_min_max(pt(0.58, 0.16), pt(0.78, 0.84)), 1.5, c);
        }
        Icon::Stop => {
            p.rect_filled(Rect::from_min_max(pt(0.2, 0.2), pt(0.8, 0.8)), 2.0, c);
        }
        Icon::Prev => {
            p.rect_filled(Rect::from_min_max(pt(0.14, 0.18), pt(0.26, 0.82)), 1.0, c);
            p.add(tri(pt(0.86, 0.18), pt(0.86, 0.82), pt(0.34, 0.5)));
        }
        Icon::Next => {
            p.rect_filled(Rect::from_min_max(pt(0.74, 0.18), pt(0.86, 0.82)), 1.0, c);
            p.add(tri(pt(0.14, 0.18), pt(0.14, 0.82), pt(0.66, 0.5)));
        }
        Icon::Volume | Icon::Mute => {
            p.rect_filled(Rect::from_min_max(pt(0.06, 0.38), pt(0.26, 0.62)), 1.0, c);
            p.add(Shape::convex_polygon(
                vec![pt(0.26, 0.38), pt(0.5, 0.16), pt(0.5, 0.84), pt(0.26, 0.62)],
                c,
                Stroke::NONE,
            ));
            if icon == Icon::Volume {
                for rad in [0.2f32, 0.36] {
                    let pts: Vec<Pos> = (-4..=4)
                        .map(|i| {
                            let a = i as f32 * 0.17;
                            pt(0.5 + rad * a.cos(), 0.5 + rad * a.sin())
                        })
                        .collect();
                    p.add(Shape::line(pts, st));
                }
            } else {
                p.line_segment([pt(0.64, 0.36), pt(0.92, 0.64)], st);
                p.line_segment([pt(0.92, 0.36), pt(0.64, 0.64)], st);
            }
        }
        Icon::Fullscreen => {
            let a = 0.16;
            let b = 0.4;
            let (lo, hi) = (a, 1.0 - a);
            p.add(Shape::line(vec![pt(lo, b), pt(lo, lo), pt(b, lo)], st));
            p.add(Shape::line(vec![pt(1.0 - b, lo), pt(hi, lo), pt(hi, b)], st));
            p.add(Shape::line(vec![pt(lo, 1.0 - b), pt(lo, hi), pt(b, hi)], st));
            p.add(Shape::line(vec![pt(1.0 - b, hi), pt(hi, hi), pt(hi, 1.0 - b)], st));
        }
        Icon::Playlist => {
            for y in [0.26, 0.5, 0.74] {
                p.line_segment([pt(0.14, y), pt(0.86, y)], st);
            }
        }
        Icon::Folder => {
            p.rect_filled(Rect::from_min_max(pt(0.08, 0.2), pt(0.46, 0.4)), 2.0, c);
            p.rect_filled(Rect::from_min_max(pt(0.08, 0.3), pt(0.92, 0.8)), 3.0, c);
        }
        Icon::Video => {
            p.rect_stroke(Rect::from_min_max(pt(0.1, 0.2), pt(0.9, 0.8)), 3.0, st);
            p.add(tri(pt(0.42, 0.36), pt(0.42, 0.64), pt(0.66, 0.5)));
        }
        Icon::Audio => {
            p.circle_filled(pt(0.34, 0.72), r.width() * 0.15, c);
            p.line_segment([pt(0.47, 0.72), pt(0.47, 0.18)], st);
            p.line_segment([pt(0.47, 0.18), pt(0.8, 0.34)], st);
        }
        Icon::Up => {
            p.line_segment([pt(0.5, 0.84), pt(0.5, 0.18)], st);
            p.add(Shape::line(vec![pt(0.22, 0.46), pt(0.5, 0.18), pt(0.78, 0.46)], st));
        }
        Icon::Drive => {
            p.rect_stroke(Rect::from_min_max(pt(0.08, 0.34), pt(0.92, 0.74)), 3.0, st);
            p.circle_filled(pt(0.76, 0.54), r.width() * 0.05, c);
        }
        Icon::Pin | Icon::PinFilled => {
            let center = pt(0.5, 0.54);
            let pts: Vec<Pos> = (0..10)
                .map(|i| {
                    let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                    let rad = if i % 2 == 0 { 0.42 } else { 0.18 };
                    pt(0.5 + rad * ang.cos() * 1.0, 0.54 + rad * ang.sin() * 1.0)
                })
                .collect();
            if icon == Icon::PinFilled {
                for i in 0..10 {
                    p.add(Shape::convex_polygon(
                        vec![center, pts[i], pts[(i + 1) % 10]],
                        c,
                        Stroke::NONE,
                    ));
                }
            }
            p.add(Shape::closed_line(pts, st));
        }
        Icon::Clock => {
            p.circle_stroke(pt(0.5, 0.5), r.width() * 0.4, st);
            p.line_segment([pt(0.5, 0.5), pt(0.5, 0.28)], st);
            p.line_segment([pt(0.5, 0.5), pt(0.66, 0.58)], st);
        }
    }
}

/// Flat icon button. `active` tints it with the accent colour.
pub fn button(ui: &mut Ui, icon: Icon, size: f32, tip: &str, active: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(rect, size * 0.25, theme::HOVER);
        }
        let col = if active {
            theme::ACCENT
        } else if resp.hovered() {
            theme::TEXT
        } else {
            theme::TEXT_SOFT
        };
        draw(p, icon, rect.shrink(size * 0.22), col);
    }
    resp.on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand)
}

/// Filled round button (used for the main play/pause).
pub fn round_button(ui: &mut Ui, icon: Icon, size: f32, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if resp.hovered() {
            Color32::from_rgb(132, 160, 255)
        } else {
            theme::ACCENT
        };
        p.circle_filled(rect.center(), size * 0.5, fill);
        draw(p, icon, rect.shrink(size * 0.28), Color32::from_rgb(12, 14, 22));
    }
    resp.on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand)
}

/// Slim seek / volume bar: a thin line that thickens on hover, with a small handle.
/// `boost_from` marks where the amplified zone starts (drawn in amber).
/// Returns the new position (0..1) while the user drags or clicks.
pub fn bar(
    ui: &mut Ui,
    width: f32,
    frac: f32,
    enabled: bool,
    boost_from: Option<f32>,
) -> Option<f32> {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 16.0), Sense::click_and_drag());
    let active = enabled && (resp.hovered() || resp.dragged());
    let thick = if active { 5.0 } else { 3.0 };
    let track = Rect::from_center_size(rect.center(), vec2(rect.width(), thick));
    let frac = frac.clamp(0.0, 1.0);
    let x = track.min.x + track.width() * frac;
    {
        let p = ui.painter();
        let r = thick / 2.0;
        p.rect_filled(track, r, theme::BORDER);
        let base_col = if enabled { theme::ACCENT } else { theme::MUTED };
        match boost_from {
            Some(b) if frac > b => {
                let bx = track.min.x + track.width() * b;
                p.rect_filled(Rect::from_min_max(track.min, pos2(bx, track.max.y)), r, base_col);
                p.rect_filled(Rect::from_min_max(pos2(bx, track.min.y), pos2(x, track.max.y)), r, theme::AMBER);
            }
            _ => {
                p.rect_filled(Rect::from_min_max(track.min, pos2(x, track.max.y)), r, base_col);
            }
        }
        if active {
            p.circle_filled(pos2(x, rect.center().y), 5.5, Color32::WHITE);
        }
    }
    if enabled && (resp.dragged() || resp.clicked()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            return Some(((pos.x - track.min.x) / track.width()).clamp(0.0, 1.0));
        }
    }
    None
}
