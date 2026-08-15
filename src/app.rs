use std::time::Instant;

use crate::store::Store;

pub struct App {
    pub store: Store,
    pub screen: Screen,
    pub status: String,
    pub home_press: Option<(u64, Instant, eframe::egui::Pos2)>, // long-press timer: (row id, since, press origin)
}

pub enum Screen {
    Home,
    Record(crate::app::RecordState),
    Detail(DetailState),
}

pub struct RecordState {
    pub strokes: Vec<crate::stroke::Stroke>,
    pub current: Option<crate::stroke::Stroke>,
    pub session_start: Option<Instant>,
    pub audio: Option<Vec<u8>>,
    pub recorder: Option<crate::audio::Recorder>,
    pub buttons: [FloatBtn; 3],
    pub pointer_on_button: bool,
    pub initialized: bool,
    pub rec_started: Option<Instant>, // set when the mic starts, for elapsed-seconds display
    pub white_attempted: bool,        // mic start/permission attempted on this white-button hold
}

pub struct FloatBtn {
    pub pos: eframe::egui::Pos2,
    pub drag_from: Option<eframe::egui::Pos2>,
}

pub struct DetailState {
    pub id: u64,
    pub started: Instant,
    pub total_ms: u32,
}

impl App {
    pub fn new(_cc: &eframe::CreationContext) -> Self {
        let _ = crate::platform::ensure_record_permission(); // prompts once on Android
        Self {
            store: Store::load(crate::platform::data_dir()),
            screen: Screen::Home,
            status: String::new(),
            home_press: None,
        }
    }
}

impl RecordState {
    pub fn new() -> Self {
        Self {
            strokes: Vec::new(),
            current: None,
            session_start: None,
            audio: None,
            recorder: None,
            buttons: [FloatBtn::default(), FloatBtn::default(), FloatBtn::default()],
            pointer_on_button: false,
            initialized: false,
            rec_started: None,
            white_attempted: false,
        }
    }
}

impl Default for FloatBtn {
    fn default() -> Self {
        Self { pos: eframe::egui::Pos2::ZERO, drag_from: None }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        // Reserve top space so UI isn't hidden behind the Android status bar
        // (workaround until winit safe-area support lands).
        eframe::egui::Panel::top("status_bar_space").show(ui, |ui| {
            ui.set_height(32.0);
        });
        eframe::egui::CentralPanel::default().show(ui, |ui| {
            if !self.status.is_empty() {
                ui.colored_label(eframe::egui::Color32::YELLOW, &self.status);
            }
            let screen = std::mem::replace(&mut self.screen, Screen::Home);
            // winit maps Android back to Escape: Detail → Home; Record → discard & Home (no save).
            let esc = ui.ctx().input(|i| i.key_pressed(eframe::egui::Key::Escape));
            self.screen = if esc && !matches!(screen, Screen::Home) {
                Screen::Home
            } else {
                match screen {
                Screen::Home => {
                    match crate::home::show(ui, &self.store, &mut self.home_press) {
                        Some(crate::home::HomeAction::NewRecording) => {
                            self.status.clear();
                            Screen::Record(RecordState::new())
                        }
                        Some(crate::home::HomeAction::Open(id)) => {
                            if let Some(entry) = self.store.get(id) {
                                let total_ms = crate::stroke::total_duration_ms(&entry.strokes).min(10_000);
                                if let Some(path) = self.store.audio_path(entry) {
                                    if let Ok(bytes) = std::fs::read(path) {
                                        crate::audio::play_wav(bytes);
                                    }
                                }
                                Screen::Detail(DetailState { id, started: std::time::Instant::now(), total_ms })
                            } else {
                                Screen::Home
                            }
                        }
                        Some(crate::home::HomeAction::Delete(id)) => {
                            if let Err(e) = self.store.delete(id) {
                                self.status = format!("delete failed: {e}");
                            }
                            Screen::Home
                        }
                        None => Screen::Home,
                    }
                }
                Screen::Record(mut state) => {
                    match crate::record::show(ui, &mut state, &mut self.status) {
                        Some(crate::record::RecordAction::SaveAndHome) => {
                            if let Some(r) = state.recorder.take() {
                                state.audio = Some(r.stop());
                            }
                            match self.store.add(state.strokes, state.audio) {
                                Ok(_) => self.status.clear(),
                                Err(e) => self.status = format!("save failed: {e}"),
                            }
                            Screen::Home
                        }
                        Some(crate::record::RecordAction::Home) => Screen::Home,
                        None => Screen::Record(state),
                    }
                }
                Screen::Detail(state) => {
                    let entry = self.store.get(state.id).cloned();
                    match entry {
                        Some(entry) => match crate::detail::show(ui, &entry, &state) {
                            Some(crate::detail::DetailAction::Home) => Screen::Home,
                            None => Screen::Detail(state),
                        },
                        None => Screen::Home,
                    }
                }
            }
            };
        });
    }
}
