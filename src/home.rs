//! Home screen: "record new" row button + list of saved entries.

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Pos2, RichText};

use crate::store::Store;

pub enum HomeAction {
    NewRecording,
    Open(u64),
    Delete(u64),
}

const LONG_PRESS_MS: u64 = 600;
const LONG_PRESS_MAX_DRIFT_PX: f32 = 20.0;

pub fn show(ui: &mut egui::Ui, store: &Store, press: &mut Option<(u64, Instant, Pos2)>) -> Option<HomeAction> {
    let mut action = None;

    let new_btn = ui.add_sized(
        [ui.available_width(), 56.0],
        egui::Button::new(RichText::new("➕ Record new magic word + gesture").size(18.0)),
    );
    if new_btn.clicked() {
        action = Some(HomeAction::NewRecording);
    }

    ui.separator();
    if store.entries.is_empty() {
        ui.label(RichText::new("No magic yet. Record your first gesture!").color(Color32::GRAY));
    }

    egui::ScrollArea::vertical().show(ui, |ui| {
        for entry in &store.entries {
            let audio_mark = if entry.audio_file.is_some() { " 🎤" } else { "" };
            let label = format!("{} — {} strokes{}", entry.name, entry.strokes.len(), audio_mark);
            let row = ui.add_sized(
                [ui.available_width(), 48.0],
                egui::Button::new(RichText::new(label).size(16.0)),
            );
            if row.clicked() {
                action = Some(HomeAction::Open(entry.id));
            }
            // Long-press (>=600 ms on the SAME row, without drifting >20 px)
            // deletes immediately, no confirmation.
            if row.is_pointer_button_down_on() {
                ui.ctx().request_repaint_after(Duration::from_millis(50));
                let pos = ui.ctx().input(|i| i.pointer.latest_pos());
                match (*press, pos) {
                    (Some((id, start, origin)), Some(p)) if id == entry.id => {
                        if p.distance(origin) > LONG_PRESS_MAX_DRIFT_PX {
                            *press = None; // finger wandered: cancel (scroll/jitter safety)
                        } else if start.elapsed() >= Duration::from_millis(LONG_PRESS_MS) {
                            action = Some(HomeAction::Delete(entry.id));
                            *press = None;
                        }
                    }
                    (Some((id, _, _)), _) if id != entry.id => *press = None, // press slid to another row
                    (None, Some(p)) => *press = Some((entry.id, Instant::now(), p)),
                    _ => *press = None,
                }
            }
        }
    });

    if !ui.ctx().input(|i| i.pointer.primary_down()) {
        *press = None;
    }
    action
}
