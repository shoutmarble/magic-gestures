//! Record screen: paint-style gesture capture + three draggable floating buttons.
//! Red = clear strokes, White = hold-to-record magic word, Orange = save & home.

use std::time::Instant;

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Shape, Stroke as EStroke, Vec2};

use crate::app::RecordState;
use crate::stroke;

pub enum RecordAction {
    SaveAndHome,
    Home,
}

const BTN: f32 = 64.0;      // floating button diameter (dialpad-style)
const BTN_RED: usize = 0;
const BTN_WHITE: usize = 1;
const BTN_ORANGE: usize = 2;

pub fn show(ui: &mut egui::Ui, state: &mut RecordState, status: &mut String) -> Option<RecordAction> {
    let mut action = None;

    // --- gesture canvas (fill the whole panel) ---
    let (canvas_resp, painter) =
        ui.allocate_painter(ui.available_size_before_wrap(), Sense::hover());
    let canvas = canvas_resp.rect;

    if !state.initialized {
        // Default layout: red left, white center, orange right, near bottom.
        let y = canvas.bottom() - 90.0;
        state.buttons[BTN_RED].pos = Pos2::new(canvas.center().x - 120.0, y);
        state.buttons[BTN_WHITE].pos = Pos2::new(canvas.center().x, y);
        state.buttons[BTN_ORANGE].pos = Pos2::new(canvas.center().x + 120.0, y);
        state.initialized = true;
    }

    // Pointer sampling (per frame, ~60 Hz) — skip touches that started on a button.
    let (down, pos) = ui.ctx().input(|i| (i.pointer.primary_down(), i.pointer.latest_pos()));
    match (down, pos) {
        (true, Some(p)) if canvas.contains(p) => {
            if !state.pointer_on_button {
                if state.current.is_none() {
                    let on_button = state.buttons.iter().any(|b| {
                        Rect::from_center_size(b.pos, Vec2::splat(BTN)).contains(p)
                    });
                    if on_button {
                        state.pointer_on_button = true;
                    } else {
                        if state.session_start.is_none() {
                            state.session_start = Some(Instant::now());
                        }
                        state.current = Some(stroke::Stroke::default());
                    }
                }
                if let Some(cur) = &mut state.current {
                    let t = state.session_start.unwrap().elapsed().as_millis() as u32;
                    let lp = p - canvas.min; // local px
                    cur.points.push(stroke::point(lp.x, lp.y, canvas.width(), canvas.height(), t));
                    ui.ctx().request_repaint();
                }
            }
        }
        (false, _) => {
            state.pointer_on_button = false;
            if let Some(cur) = state.current.take() {
                if !cur.points.is_empty() {
                    state.strokes.push(cur);
                }
            }
        }
        _ => {}
    }

    // --- draw recorded strokes (paint-program style: they persist) ---
    let to_px = |p: &stroke::Point| {
        Pos2::new(canvas.min.x + p.x * canvas.width(), canvas.min.y + p.y * canvas.height())
    };
    for s in state.strokes.iter().chain(state.current.iter()) {
        if s.is_tap() {
            if let Some(first) = s.points.first() {
                painter.circle_filled(to_px(first), 8.0, Color32::WHITE);
            }
        } else if s.points.len() >= 2 {
            let pts: Vec<Pos2> = s.points.iter().map(to_px).collect();
            painter.add(Shape::line(pts, EStroke::new(4.0, Color32::WHITE)));
        } else if let Some(first) = s.points.first() {
            painter.circle_filled(to_px(first), 4.0, Color32::WHITE);
        }
    }

    // --- recording indicator ---
    if state.recorder.is_some() {
        let secs = state.rec_started.map(|t| t.elapsed().as_secs()).unwrap_or(0);
        painter.text(
            Pos2::new(canvas.center().x, canvas.top() + 20.0),
            Align2::CENTER_CENTER,
            format!("● recording magic word… {secs}s"),
            egui::FontId::proportional(18.0),
            Color32::RED,
        );
        ui.ctx().request_repaint();
    }

    // --- floating buttons (drawn last = on top) ---
    let red = floating_button(ui, state, BTN_RED, Color32::from_rgb(220, 50, 50), BtnIcon::Cross, false);
    if red.clicked {
        state.strokes.clear();
        state.current = None;
        state.session_start = None;
    }

    let white = floating_button(ui, state, BTN_WHITE, Color32::WHITE, BtnIcon::Dot, state.recorder.is_some());

    // A hold that turns into a drag: stop the recorder and DISCARD the partial
    // clip (leave the previously saved audio untouched).
    if white.dragging && state.recorder.is_some() {
        if let Some(r) = state.recorder.take() {
            let _ = r.stop();
        }
        state.rec_started = None;
    }

    // Permission check / mic start only on the rising edge of a hold (not every frame).
    if white.held && !state.white_attempted {
        state.white_attempted = true;
        match crate::platform::ensure_record_permission() {
            Ok(true) => match crate::audio::Recorder::start() {
                Ok(r) => {
                    state.recorder = Some(r);
                    state.rec_started = Some(Instant::now());
                    status.clear();
                }
                Err(e) => *status = format!("mic error: {e}"),
            },
            Ok(false) => *status = "grant microphone permission, then hold again".into(),
            Err(e) => *status = format!("permission check failed: {e}"),
        }
    }
    if !white.held && !white.dragging {
        state.white_attempted = false;
        // Release after a hold: stop and keep the clip.
        if let Some(r) = state.recorder.take() {
            state.audio = Some(r.stop());
            state.rec_started = None;
        }
    }

    let orange = floating_button(ui, state, BTN_ORANGE, Color32::from_rgb(255, 140, 0), BtnIcon::Home, false);
    if orange.clicked {
        action = Some(if state.strokes.is_empty() && state.audio.is_none() {
            RecordAction::Home
        } else {
            RecordAction::SaveAndHome
        });
    }

    action
}

enum BtnIcon {
    Cross,
    Dot,
    Home,
}

struct BtnOutcome {
    clicked: bool,
    held: bool,    // pressed without dragging (for hold-to-record)
    dragging: bool,
}

fn floating_button(
    ui: &mut egui::Ui,
    state: &mut RecordState,
    idx: usize,
    color: Color32,
    icon: BtnIcon,
    pressed: bool,
) -> BtnOutcome {
    let btn = &mut state.buttons[idx];
    let start_pos = btn.pos;
    let area_id = egui::Id::new(("float_btn", idx));
    let mut outcome = BtnOutcome { clicked: false, held: false, dragging: false };

    egui::Area::new(area_id)
        .current_pos(start_pos - Vec2::splat(BTN / 2.0))
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            let (resp, painter) = ui.allocate_painter(Vec2::splat(BTN), Sense::click_and_drag());
            let rect = resp.rect;
            let center = rect.center();

            if resp.drag_started() {
                state.buttons[idx].drag_from = Some(start_pos);
            }
            if resp.dragged() {
                outcome.dragging = true;
                if let Some(from) = state.buttons[idx].drag_from {
                    state.buttons[idx].pos = from + resp.drag_delta();
                }
            } else {
                state.buttons[idx].drag_from = None;
                outcome.held = resp.is_pointer_button_down_on();
                outcome.clicked = resp.clicked();
            }

            // dialpad-style circle (pressed: greyed fill + darker, thicker ring)
            let (fill, ring) = if pressed {
                (Color32::from_gray(200), EStroke::new(3.5, Color32::from_gray(60)))
            } else {
                (color, EStroke::new(2.0, Color32::DARK_GRAY))
            };
            painter.circle(center, BTN / 2.0 - 2.0, fill, ring);
            let icon_color = if icon_is_light(&icon) { Color32::from_rgb(200, 30, 30) } else { Color32::WHITE };
            match icon {
                BtnIcon::Cross => {
                    let d = BTN * 0.2;
                    painter.line_segment([center - Vec2::splat(d), center + Vec2::splat(d)], EStroke::new(4.0, icon_color));
                    painter.line_segment(
                        [center + Vec2::new(-d, d), center + Vec2::new(d, -d)],
                        EStroke::new(4.0, icon_color),
                    );
                }
                BtnIcon::Dot => {
                    let r = if pressed { BTN * 0.14 } else { BTN * 0.2 };
                    painter.circle_filled(center, r, icon_color);
                }
                BtnIcon::Home => {
                    let w = BTN * 0.28;
                    let roof = EStroke::new(3.5, Color32::from_rgb(90, 40, 0));
                    // Painter::line_segment takes [Pos2; 2]; open polylines go through Shape::line.
                    painter.add(Shape::line(
                        vec![center + Vec2::new(-w, 0.0), center + Vec2::new(0.0, -w), center + Vec2::new(w, 0.0)],
                        roof,
                    ));
                    painter.add(Shape::line(
                        vec![
                            center + Vec2::new(-w * 0.7, 0.0),
                            center + Vec2::new(-w * 0.7, w),
                            center + Vec2::new(w * 0.7, w),
                            center + Vec2::new(w * 0.7, 0.0),
                        ],
                        roof,
                    ));
                }
            }
        });

    outcome
}

fn icon_is_light(icon: &BtnIcon) -> bool {
    matches!(icon, BtnIcon::Dot)
}
