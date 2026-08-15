fn main() -> eframe::Result {
    eframe::run_native(
        "Magic Gestures",
        Default::default(),
        Box::new(|cc| Ok(Box::new(magic_gestures::App::new(cc)))),
    )
}
