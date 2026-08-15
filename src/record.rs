//! Record screen: paint-style gesture capture + three draggable floating buttons.
//! Red = clear strokes, White = hold-to-record magic word, Orange = save & home.

use std::time::Instant;

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke as EStroke, Vec2};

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
        // egui's bundled fonts lack U+25CF (●) and U+2026-adjacent glyphs on
        // device — draw the dot and keep the text plain ASCII.
        let galley = painter.layout_no_wrap(
            format!("recording magic word... {secs}s"),
            egui::FontId::proportional(18.0),
            Color32::RED,
        );
        let dot_r = 6.0;
        let gap = 10.0;
        let total_w = dot_r * 2.0 + gap + galley.size().x;
        let cy = canvas.top() + 20.0;
        let left = canvas.center().x - total_w / 2.0;
        painter.circle_filled(Pos2::new(left + dot_r, cy), dot_r, Color32::RED);
        painter.galley(
            Pos2::new(left + dot_r * 2.0 + gap, cy - galley.size().y / 2.0),
            galley,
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

    // A hold that turns into a real drag (actual displacement): stop the
    // recorder and DISCARD the partial clip (leave the previously saved audio
    // untouched). Checked before the release-save below; after a discard the
    // recorder is None, so a subsequent drag-end can never save.
    if white.dragging && state.recorder.is_some() {
        if let Some(r) = state.recorder.take() {
            let _ = r.stop();
        }
        state.rec_started = None;
    }

    // Permission check / mic start only on the RISING edge of a press — the
    // button's own down state is reliable here. (It goes false after
    // max_click_duration = 0.8 s even for a stationary hold, so it must NOT
    // gate the release edge below.)
    if white.held && !state.white_attempted && state.recorder.is_none() {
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
    }

    // Release edge: GLOBAL pointer state. A stationary hold keeps
    // primary_down true for its whole duration (unlike the per-button down
    // state), so recording now survives past 0.8 s and stops + saves only on
    // actual release.
    if state.recorder.is_some() && !ui.ctx().input(|i| i.pointer.primary_down()) {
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
            // egui 0.36: drag_delta() is PER-FRAME; total_drag_delta() is
            // cumulative since drag start (Option, Some only while dragged).
            let total_delta = resp.total_drag_delta();
            // egui also "decides" a stationary hold is a drag once it exceeds
            // max_click_duration (0.8 s) — only treat it as a real drag when
            // the pointer actually left the click area.
            let move_thresh = ui.ctx().options(|o| o.input_options.max_click_dist);
            let really_dragging = total_delta.is_some_and(|d| d.length() > move_thresh);
            if resp.dragged() {
                outcome.dragging = really_dragging;
                if let (Some(from), Some(delta)) = (state.buttons[idx].drag_from, total_delta) {
                    state.buttons[idx].pos = from + delta;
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
