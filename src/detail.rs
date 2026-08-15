//! Detail screen: replays the gesture with original timing (trail + moving dot).

use eframe::egui::{self, Align2, Color32, Pos2, Sense, Shape, Stroke as EStroke};

use crate::app::DetailState;
use crate::store::Entry;
use crate::stroke::{Point, Stroke};

pub enum DetailAction {
    Home,
}

pub fn show(ui: &mut egui::Ui, entry: &Entry, state: &DetailState) -> Option<DetailAction> {
    let mut action = None;

    if ui.add_sized([ui.available_width(), 40.0], egui::Button::new("← Back")).clicked() {
        action = Some(DetailAction::Home);
    }
    ui.label(format!("{} — replay", entry.name));

    let (resp, painter) = ui.allocate_painter(ui.available_size_before_wrap(), Sense::hover());
    let canvas = resp.rect;
    painter.rect_filled(canvas, 4.0, Color32::from_gray(20));

    let elapsed = (state.started.elapsed().as_millis() as u32).min(state.total_ms);
    let to_px = |p: &Point| {
        Pos2::new(canvas.min.x + p.x * canvas.width(), canvas.min.y + p.y * canvas.height())
    };

    let mut dot: Option<Pos2> = None;
    for s in &entry.strokes {
        draw_stroke_partial(&painter, s, elapsed, &to_px, &mut dot);
    }
    if let Some(d) = dot {
        painter.circle_filled(d, 10.0, Color32::LIGHT_BLUE);
    }
    if elapsed >= state.total_ms {
        painter.text(
            Pos2::new(canvas.center().x, canvas.bottom() - 24.0),
            Align2::CENTER_CENTER,
            "— replay finished —",
            egui::FontId::proportional(14.0),
            Color32::GRAY,
        );
    }
    if elapsed < state.total_ms {
        ui.ctx().request_repaint();
    }
    action
}

fn draw_stroke_partial(
    painter: &egui::Painter,
    s: &Stroke,
    elapsed: u32,
    to_px: &dyn Fn(&Point) -> Pos2,
    dot: &mut Option<Pos2>,
) {
    if s.points.is_empty() {
        return;
    }
    if s.is_tap() {
        if s.points[0].t_ms <= elapsed {
            painter.circle_filled(to_px(&s.points[0]), 8.0, Color32::WHITE);
        }
        return;
    }
    let mut shown: Vec<Pos2> = Vec::new();
    for w in s.points.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        if a.t_ms <= elapsed {
            shown.push(to_px(a));
        }
        if a.t_ms <= elapsed && elapsed < b.t_ms {
            // interpolate the moving dot inside this segment
            let f = (elapsed - a.t_ms) as f32 / (b.t_ms - a.t_ms).max(1) as f32;
            let p = Point { x: a.x + (b.x - a.x) * f, y: a.y + (b.y - a.y) * f, t_ms: elapsed };
            shown.push(to_px(&p));
            *dot = Some(to_px(&p));
        }
    }
    if let Some(last) = s.points.last() {
        if last.t_ms <= elapsed {
            shown.push(to_px(last));
            *dot = Some(to_px(last));
        }
    }
    if shown.len() >= 2 {
        painter.add(Shape::line(shown, EStroke::new(4.0, Color32::WHITE)));
    } else if let Some(p) = shown.first() {
        painter.circle_filled(*p, 4.0, Color32::WHITE);
    }
}
