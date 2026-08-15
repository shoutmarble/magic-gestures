pub mod app;
pub mod audio;
pub mod platform;
pub mod store;
pub mod stroke;

mod detail;
mod home;
mod record;

pub use app::App;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info),
    );
    platform::set_android_app(app.clone());
    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };
    eframe::run_native(
        "Magic Gestures",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
    .unwrap()
}
