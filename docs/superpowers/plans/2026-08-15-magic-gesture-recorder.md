# Magic Gesture Recorder Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a pure-Rust Android app that records ("magic word" voice clip + finger gesture) pairs and plays them back, per spec `docs/superpowers/specs/2026-08-15-magic-gesture-recorder-design.md`.

**Architecture:** Single crate using eframe/egui (winit + glow, android-native-activity). Screens: Home / Record / Detail as a state machine in `app.rs`. Pure logic (stroke model, store, resampling) is egui-free and unit-tested; UI is thin. Audio via cpal (oboe on Android) + hound WAV.

**Tech Stack:** Rust stable 1.97, eframe 0.36, cpal 0.18 (feature `oboe`), hound 3.5, serde/serde_json, jni 0.22, winit 0.30, cargo-apk (patched fork), Android SDK platform 35 + NDK 29.0.14206865.

## Global Constraints

- Crate name `magic-gestures`, edition 2024, `[lib] crate-type = ["cdylib", "lib"]` (cdylib for Android, lib+bin for desktop dev).
- `eframe` with `default-features = false, features = ["default_fonts", "glow", "android-native-activity", "wayland", "x11"]` (hello_android + desktop windowing; wayland/x11 added in Task 7 — without them no desktop window opens).
- Android metadata: `min_sdk_version = 26` (raised from 23 in Task 2: cpal 0.18 uses AAudio, which requires API ≥ 26), `target_sdk_version = 35`, `build_targets = ["aarch64-linux-android"]` only, `RECORD_AUDIO` uses-permission.
- cpal 0.18 has no `oboe` feature (Android backend is unconditionally AAudio via ndk 0.9) — depend on plain `cpal = "0.18"`.
- Toolchain pinned: NDK `29.0.14206865`, build-tools `36.0.0`, `platforms;android-35`, cmdline-tools zip `commandlinetools-linux-14742923_latest.zip`, cargo-apk from `https://github.com/parasyte/cargo-apk.git` rev `282639508eeed7d73f2e1eaeea042da2716436d5`.
- Delete on long-press: immediate, NO confirmation dialog.
- Entry names auto-generated `"Magic N"` (N = max existing numeric suffix + 1). No speech-to-text.
- Single-pointer gestures only. Strokes normalized 0..1 with per-point ms timestamps.
- No panics on user action paths: audio/IO failures become `status: String` shown in UI.
- Git commits: the user has NOT authorized git mutations. Skip all commit steps unless the user says otherwise; note skipped commits in the final report.

---

### Task 1: Toolchain & environment setup

**Files:**
- Create: `scripts/env.sh`

**Interfaces:**
- Produces: working `sdkmanager`, `adb`, `cargo apk`, rust target `aarch64-linux-android`; `scripts/env.sh` sourced before every later Android command.

- [ ] **Step 1: Check host prerequisites (Arch Linux)**

Run:
```bash
df -h ~ | tail -1            # need >= 4 GiB free
java -version 2>&1 | head -1 # need JDK 17+; if missing: sudo pacman -S --needed jdk17-openjdk
which unzip || sudo pacman -S --needed unzip
pkg-config --exists alsa && echo alsa-ok || sudo pacman -S --needed alsa-lib
```
Expected: all present after installs. (alsa is needed to compile cpal for desktop dev builds.)

- [ ] **Step 2: Install Android cmdline-tools + SDK components**

Run:
```bash
mkdir -p ~/Android/Sdk/cmdline-tools
curl -sLo /tmp/clt.zip https://dl.google.com/android/repository/commandlinetools-linux-14742923_latest.zip
unzip -q -o -d ~/Android/Sdk/cmdline-tools /tmp/clt.zip
mv ~/Android/Sdk/cmdline-tools/cmdline-tools ~/Android/Sdk/cmdline-tools/latest
export ANDROID_HOME=~/Android/Sdk
yes | ~/Android/Sdk/cmdline-tools/latest/bin/sdkmanager --sdk_root="$ANDROID_HOME" --licenses > /dev/null
~/Android/Sdk/cmdline-tools/latest/bin/sdkmanager --sdk_root="$ANDROID_HOME" --install \
  "build-tools;36.0.0" "ndk;29.0.14206865" "platforms;android-35" "platform-tools"
```
Expected: sdkmanager exits 0; `~/Android/Sdk/ndk/29.0.14206865/` exists.

- [ ] **Step 3: Write `scripts/env.sh`**

```sh
# Source this before Android builds:  source scripts/env.sh
export ANDROID_HOME="$HOME/Android/Sdk"
export ANDROID_NDK_ROOT="$ANDROID_HOME/ndk/29.0.14206865"
export ANDROID_NDK_HOME="$ANDROID_NDK_ROOT"
export PATH="$PATH:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools"
```

- [ ] **Step 4: Install Rust target and cargo-apk**

Run:
```bash
rustup target add aarch64-linux-android
cargo install --locked --git https://github.com/parasyte/cargo-apk.git \
  --rev 282639508eeed7d73f2e1eaeea042da2716436d5 cargo-apk
```
(The fork pins a fix for rust-mobile/cargo-subcommand#29, per the egui repo README.)

- [ ] **Step 5: Verify**

Run: `source scripts/env.sh && cargo apk --version && adb version | head -1`
Expected: versions print, no errors.

---

### Task 2: Project scaffold that compiles for desktop AND Android

**Files:**
- Create: `Cargo.toml`
- Create: `src/lib.rs`
- Create: `src/main.rs`
- Create: `src/app.rs`

**Interfaces:**
- Produces: `magic_gestures::App` implementing `eframe::App` with `App::new(cc: &eframe::CreationContext) -> App`; `android_main(app: winit::platform::android::activity::AndroidApp)` in lib.rs. All later tasks hang modules off lib.rs.

- [ ] **Step 1: Write `Cargo.toml`**

```toml
[package]
name = "magic-gestures"
version = "0.1.0"
edition = "2024"
rust-version = "1.95"

[lib]
crate-type = ["cdylib", "lib"]

[dependencies]
eframe = { version = "0.36", default-features = false, features = [
  "default_fonts",
  "glow",
  "android-native-activity",
] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
cpal = { version = "0.18", features = ["oboe"] }
hound = "3.5"
winit = "0.30"
log = "0.4"
android_logger = "0.15"

[target.'cfg(target_os = "android")'.dependencies]
jni = "0.22"

[package.metadata.android]
build_targets = ["aarch64-linux-android"]

[package.metadata.android.sdk]
min_sdk_version = 23
target_sdk_version = 35

[[package.metadata.android.uses_permission]]
name = "android.permission.RECORD_AUDIO"
```

- [ ] **Step 2: Write `src/lib.rs` (placeholder modules grow in later tasks)**

```rust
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
```

For this task only, create empty `audio.rs`, `platform.rs`, `store.rs`, `stroke.rs`, `detail.rs`, `home.rs`, `record.rs` (each containing just `//! placeholder — filled in Task N`).

- [ ] **Step 3: Write `src/main.rs` (desktop entry)**

```rust
fn main() -> eframe::Result {
    eframe::run_native(
        "Magic Gestures",
        Default::default(),
        Box::new(|cc| Ok(Box::new(magic_gestures::App::new(cc)))),
    )
}
```

- [ ] **Step 4: Write `src/app.rs` (state machine skeleton)**

```rust
use std::time::Instant;

use crate::store::Store;

pub struct App {
    pub store: Store,
    pub screen: Screen,
    pub status: String,
    pub home_press: Option<Instant>, // long-press timer for home rows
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
            // Screen dispatch wired in Tasks 7-9.
            ui.heading("Magic Gestures — scaffold OK");
        });
    }
}
```

- [ ] **Step 5: Verify desktop build**

Run: `cargo build`
Expected: compiles. (`cargo run` shows a window with "scaffold OK" — close it.)

- [ ] **Step 6: Verify Android build**

Run: `source scripts/env.sh && cargo apk build --lib`
Expected: APK produced under `target/debug/apk/`. Fix any manifest-metadata errors against cargo-apk's README before proceeding.

---

### Task 3: `stroke.rs` — gesture model (TDD)

**Files:**
- Create: `src/stroke.rs`

**Interfaces:**
- Produces (used by record.rs, detail.rs, store.rs):
  - `pub struct Point { pub x: f32, pub y: f32, pub t_ms: u32 }` (x,y normalized 0..1, serde)
  - `pub struct Stroke { pub points: Vec<Point> }` (serde)
  - `pub fn point(px_x: f32, px_y: f32, w_px: f32, h_px: f32, t_ms: u32) -> Point`
  - `Stroke::is_tap(&self) -> bool`, `Stroke::duration_ms(&self) -> u32`
  - `pub fn total_duration_ms(strokes: &[Stroke]) -> u32`
  - `pub const TAP_MAX_DURATION_MS: u32 = 150;` `pub const TAP_MAX_DISPLACEMENT: f32 = 0.02;`

- [ ] **Step 1: Write the failing tests (bottom of `src/stroke.rs`)**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_normalizes_and_clamps() {
        let p = point(50.0, 200.0, 100.0, 400.0, 7);
        assert_eq!(p, Point { x: 0.5, y: 0.5, t_ms: 7 });
        let p = point(150.0, -5.0, 100.0, 400.0, 0);
        assert_eq!((p.x, p.y), (1.0, 0.0));
    }

    #[test]
    fn tap_classification() {
        let tap = Stroke { points: vec![
            Point { x: 0.5, y: 0.5, t_ms: 0 },
            Point { x: 0.505, y: 0.498, t_ms: 80 },
        ]};
        assert!(tap.is_tap());
        let long = Stroke { points: vec![
            Point { x: 0.5, y: 0.5, t_ms: 0 },
            Point { x: 0.5, y: 0.5, t_ms: 300 },
        ]};
        assert!(!long.is_tap());
        let drag = Stroke { points: vec![
            Point { x: 0.1, y: 0.1, t_ms: 0 },
            Point { x: 0.5, y: 0.5, t_ms: 90 },
        ]};
        assert!(!drag.is_tap());
        assert!(Stroke::default().is_tap() == false);
    }

    #[test]
    fn durations() {
        let s = Stroke { points: vec![
            Point { x: 0.0, y: 0.0, t_ms: 100 },
            Point { x: 0.1, y: 0.0, t_ms: 260 },
        ]};
        assert_eq!(s.duration_ms(), 160);
        assert_eq!(total_duration_ms(&[s]), 260);
        assert_eq!(total_duration_ms(&[]), 0);
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test stroke`
Expected: FAIL (types not defined).

- [ ] **Step 3: Write the implementation**

```rust
//! Gesture stroke model: normalized points with per-point timing.

use serde::{Deserialize, Serialize};

pub const TAP_MAX_DURATION_MS: u32 = 150;
pub const TAP_MAX_DISPLACEMENT: f32 = 0.02;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,    // 0..1 of canvas width
    pub y: f32,    // 0..1 of canvas height
    pub t_ms: u32, // ms since recording session start
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub points: Vec<Point>,
}

pub fn point(px_x: f32, px_y: f32, w_px: f32, h_px: f32, t_ms: u32) -> Point {
    Point {
        x: (px_x / w_px).clamp(0.0, 1.0),
        y: (px_y / h_px).clamp(0.0, 1.0),
        t_ms,
    }
}

impl Stroke {
    pub fn is_tap(&self) -> bool {
        if self.points.is_empty() {
            return false;
        }
        let (mut min_x, mut max_x) = (f32::MAX, f32::MIN);
        let (mut min_y, mut max_y) = (f32::MAX, f32::MIN);
        for p in &self.points {
            min_x = min_x.min(p.x); max_x = max_x.max(p.x);
            min_y = min_y.min(p.y); max_y = max_y.max(p.y);
        }
        let dt = self.points.last().unwrap().t_ms - self.points[0].t_ms;
        let diag = ((max_x - min_x).powi(2) + (max_y - min_y).powi(2)).sqrt();
        dt <= TAP_MAX_DURATION_MS && diag <= TAP_MAX_DISPLACEMENT
    }

    pub fn duration_ms(&self) -> u32 {
        match (self.points.first(), self.points.last()) {
            (Some(a), Some(b)) => b.t_ms.saturating_sub(a.t_ms),
            _ => 0,
        }
    }
}

pub fn total_duration_ms(strokes: &[Stroke]) -> u32 {
    strokes.iter().filter_map(|s| s.points.last()).map(|p| p.t_ms).max().unwrap_or(0)
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test stroke`
Expected: 3 passed.

---

### Task 4: `store.rs` — persistence (TDD)

**Files:**
- Create: `src/store.rs`

**Interfaces:**
- Consumes: `stroke::Stroke` (Task 3).
- Produces (used by app.rs, home.rs, detail.rs):
  - `pub struct Entry { pub id: u64, pub name: String, pub strokes: Vec<Stroke>, pub audio_file: Option<String> }` (serde)
  - `pub struct Store { dir: PathBuf, pub entries: Vec<Entry> }` (newest first)
  - `Store::load(dir: PathBuf) -> Store`
  - `Store::add(&mut self, strokes: Vec<Stroke>, audio: Option<Vec<u8>>) -> std::io::Result<u64>` (returns new id; writes `<id>.wav` + `entries.json`)
  - `Store::delete(&mut self, id: u64) -> std::io::Result<()>`
  - `Store::get(&self, id: u64) -> Option<&Entry>`
  - `Store::audio_path(&self, entry: &Entry) -> Option<PathBuf>`

- [ ] **Step 1: Write the failing tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::stroke::{Point, Stroke};

    fn stroke() -> Stroke {
        Stroke { points: vec![Point { x: 0.1, y: 0.1, t_ms: 0 }, Point { x: 0.2, y: 0.2, t_ms: 100 }] }
    }

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mg-store-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn add_and_reload() {
        let dir = tmpdir("add");
        let mut s = Store::load(dir.clone());
        let id = s.add(vec![stroke()], Some(b"RIFFfake".to_vec())).unwrap();
        assert_eq!(s.entries[0].name, "Magic 1");
        assert_eq!(s.entries[0].audio_file, Some(format!("{id}.wav")));
        assert!(dir.join(format!("{id}.wav")).exists());

        let s2 = Store::load(dir.clone());
        assert_eq!(s2.entries.len(), 1);
        assert_eq!(s2.entries[0].strokes, vec![stroke()]);
        assert_eq!(s2.audio_path(&s2.entries[0]).unwrap(), dir.join(format!("{id}.wav")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_increment_past_deletes() {
        let dir = tmpdir("names");
        let mut s = Store::load(dir.clone());
        let _ = s.add(vec![stroke()], None).unwrap();
        let id2 = s.add(vec![stroke()], None).unwrap();
        s.delete(id2).unwrap();
        let _ = s.add(vec![stroke()], None).unwrap();
        assert_eq!(s.entries[0].name, "Magic 3"); // max suffix + 1, not len + 1
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_removes_wav() {
        let dir = tmpdir("delete");
        let mut s = Store::load(dir.clone());
        let id = s.add(vec![stroke()], Some(vec![1, 2, 3])).unwrap();
        s.delete(id).unwrap();
        assert!(s.entries.is_empty());
        assert!(!dir.join(format!("{id}.wav")).exists());
        let s2 = Store::load(dir.clone());
        assert!(s2.entries.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_manifest_is_backed_up() {
        let dir = tmpdir("corrupt");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("entries.json"), b"not json!!").unwrap();
        let s = Store::load(dir.clone());
        assert!(s.entries.is_empty());
        assert!(dir.join("entries.json.bad").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test store`
Expected: FAIL (types not defined).

- [ ] **Step 3: Write the implementation**

```rust
//! JSON manifest + WAV files in the app's data dir.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::stroke::Stroke;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub id: u64,
    pub name: String,
    pub strokes: Vec<Stroke>,
    pub audio_file: Option<String>,
}

#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    pub entries: Vec<Entry>, // newest first
}

impl Store {
    pub fn load(dir: PathBuf) -> Store {
        let manifest = dir.join("entries.json");
        let entries = match fs::read(&manifest) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| {
                let _ = fs::rename(&manifest, dir.join("entries.json.bad"));
                Vec::new()
            }),
            Err(_) => Vec::new(),
        };
        Store { dir, entries }
    }

    pub fn add(&mut self, strokes: Vec<Stroke>, audio: Option<Vec<u8>>) -> io::Result<u64> {
        fs::create_dir_all(&self.dir)?;
        let id = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
        let audio_file = match audio {
            Some(bytes) => {
                let f = format!("{id}.wav");
                fs::write(self.dir.join(&f), bytes)?;
                Some(f)
            }
            None => None,
        };
        let entry = Entry { id, name: self.next_name(), strokes, audio_file };
        self.entries.insert(0, entry);
        self.save_manifest()?;
        Ok(id)
    }

    pub fn delete(&mut self, id: u64) -> io::Result<()> {
        if let Some(pos) = self.entries.iter().position(|e| e.id == id) {
            let e = self.entries.remove(pos);
            if let Some(f) = e.audio_file {
                let _ = fs::remove_file(self.dir.join(f));
            }
            self.save_manifest()?;
        }
        Ok(())
    }

    pub fn get(&self, id: u64) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn audio_path(&self, entry: &Entry) -> Option<PathBuf> {
        entry.audio_file.as_ref().map(|f| self.dir.join(f))
    }

    fn next_name(&self) -> String {
        let max_n = self.entries.iter().filter_map(|e| e.name.strip_prefix("Magic "))
            .filter_map(|s| s.parse::<u64>().ok()).max().unwrap_or(0);
        format!("Magic {}", max_n + 1)
    }

    fn save_manifest(&self) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        fs::write(self.dir.join("entries.json"), serde_json::to_vec_pretty(&self.entries).unwrap())
    }
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test store`
Expected: 4 passed.

---

### Task 5: `audio.rs` — mic record + WAV playback

**Files:**
- Create: `src/audio.rs`

**Interfaces:**
- Produces (used by record.rs, detail.rs, app.rs):
  - `pub struct Recorder` with `Recorder::start() -> Result<Recorder, String>` and `Recorder::stop(self) -> Vec<u8>` (16-bit WAV bytes)
  - `pub fn play_wav(bytes: Vec<u8>)` (fire-and-forget on a thread; errors logged)
  - `pub fn f32_to_i16(s: f32) -> i16`
  - `pub fn resample(samples: &[f32], src_rate: u32, src_ch: u16, dst_rate: u32, dst_ch: u16) -> Vec<f32>`

- [ ] **Step 1: Write the failing tests (pure functions only)**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f32_to_i16_clamps() {
        assert_eq!(f32_to_i16(0.0), 0);
        assert_eq!(f32_to_i16(1.0), i16::MAX);
        assert_eq!(f32_to_i16(-1.0), -i16::MAX);
        assert_eq!(f32_to_i16(5.0), i16::MAX);
    }

    #[test]
    fn resample_mono_to_stereo() {
        let out = resample(&[0.0, 1.0], 8000, 1, 8000, 2);
        assert_eq!(out, vec![0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn resample_rate_nearest_neighbor() {
        let out = resample(&[0.0, 0.5, 1.0, 0.5], 4000, 1, 8000, 1);
        assert_eq!(out.len(), 8); // doubled
        assert_eq!(out[0], 0.0);
        assert_eq!(out[2], 0.5);
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test audio`
Expected: FAIL.

- [ ] **Step 3: Write the implementation**

```rust
//! Mic recording (cpal input -> 16-bit WAV) and WAV playback (cpal output).

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

pub struct Recorder {
    stream: cpal::Stream,
    buf: Arc<Mutex<Vec<f32>>>,
    sample_rate: u32,
    channels: u16,
}

impl Recorder {
    pub fn start() -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host.default_input_device().ok_or("no audio input device")?;
        let supported = device.default_input_config().map_err(|e| e.to_string())?;
        if supported.sample_format() != cpal::SampleFormat::F32 {
            return Err(format!("unsupported mic sample format {:?}", supported.sample_format()));
        }
        let config: cpal::StreamConfig = supported.into();
        let buf = Arc::new(Mutex::new(Vec::new()));
        let buf2 = buf.clone();
        let stream = device
            .build_input_stream(
                &config,
                move |data: &[f32], _| buf2.lock().unwrap().extend_from_slice(data),
                |e| log::error!("mic stream error: {e}"),
                None,
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Recorder { stream, buf, sample_rate: config.sample_rate.0, channels: config.channels })
    }

    pub fn stop(self) -> Vec<u8> {
        drop(self.stream);
        let samples = std::mem::take(&mut *self.buf.lock().unwrap());
        let spec = hound::WavSpec {
            channels: self.channels,
            sample_rate: self.sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut out = Vec::new();
        let mut w = hound::WavWriter::new(std::io::Cursor::new(&mut out), spec).unwrap();
        for s in samples {
            w.write_sample(f32_to_i16(s)).unwrap();
        }
        w.finalize().unwrap();
        out
    }
}

pub fn f32_to_i16(s: f32) -> i16 {
    (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
}

/// Naive nearest-neighbor resample + channel remap (good enough for voice playback).
pub fn resample(samples: &[f32], src_rate: u32, src_ch: u16, dst_rate: u32, dst_ch: u16) -> Vec<f32> {
    let src_ch = src_ch.max(1) as usize;
    let dst_ch = dst_ch.max(1) as usize;
    let frames = samples.len() / src_ch;
    if frames == 0 || src_rate == 0 || dst_rate == 0 {
        return Vec::new();
    }
    let out_frames = (frames as u64 * dst_rate as u64 / src_rate as u64) as usize;
    let mut out = Vec::with_capacity(out_frames * dst_ch);
    for i in 0..out_frames {
        let src_frame = i * src_rate as usize / dst_rate as usize;
        for c in 0..dst_ch {
            out.push(samples[src_frame * src_ch + c.min(src_ch - 1)]);
        }
    }
    out
}

/// Fire-and-forget playback on a background thread. Errors are logged, never panic.
pub fn play_wav(bytes: Vec<u8>) {
    std::thread::spawn(move || {
        if let Err(e) = play_wav_blocking(&bytes) {
            log::error!("playback failed: {e}");
        }
    });
}

fn play_wav_blocking(bytes: &[u8]) -> Result<(), String> {
    let reader = hound::WavReader::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    let samples: Vec<f32> = reader
        .into_samples::<i16>()
        .map(|s| s.unwrap_or(0) as f32 / i16::MAX as f32)
        .collect();
    let duration = std::time::Duration::from_secs_f32(
        samples.len() as f32 / (spec.sample_rate as f32 * spec.channels.max(1) as f32),
    );

    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("no audio output device")?;
    let config: cpal::StreamConfig =
        device.default_output_config().map_err(|e| e.to_string())?.into();
    let data = Arc::new(resample(&samples, spec.sample_rate, spec.channels, config.sample_rate.0, config.channels));
    let pos = Arc::new(Mutex::new(0usize));
    let pos2 = pos.clone();
    let data2 = data.clone();
    let stream = device
        .build_output_stream(
            &config,
            move |out: &mut [f32], _| {
                let mut p = pos2.lock().unwrap();
                for slot in out.iter_mut() {
                    *slot = data2.get(*p).copied().unwrap_or(0.0);
                    *p += 1;
                }
            },
            |e| log::error!("playback stream error: {e}"),
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    std::thread::sleep(duration + std::time::Duration::from_millis(150));
    Ok(())
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test audio`
Expected: 3 passed. (Live mic/speaker paths are verified manually in Tasks 8 and 10.)

---

### Task 6: `platform.rs` — data dir + mic permission

**Files:**
- Create: `src/platform.rs`

**Interfaces:**
- Produces (used by app.rs, record.rs, lib.rs):
  - `pub fn set_android_app(app: winit::platform::android::activity::AndroidApp)` (android only)
  - `pub fn data_dir() -> std::path::PathBuf`
  - `pub fn ensure_record_permission() -> Result<bool, String>` — true if granted; on Android, requests if not granted (async system dialog), returns false until granted. Desktop: always `Ok(true)`.

- [ ] **Step 1: Write the implementation**

```rust
//! Platform glue: data directory and RECORD_AUDIO runtime permission.

use std::path::PathBuf;

#[cfg(target_os = "android")]
use std::sync::OnceLock;

#[cfg(target_os = "android")]
static ANDROID_APP: OnceLock<winit::platform::android::activity::AndroidApp> = OnceLock::new();

#[cfg(target_os = "android")]
pub fn set_android_app(app: winit::platform::android::activity::AndroidApp) {
    let _ = ANDROID_APP.set(app);
}

pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    return ANDROID_APP
        .get()
        .map(|a| a.internal_data_path())
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp"));
    #[cfg(not(target_os = "android"))]
    PathBuf::from("./magic-gestures-data")
}

pub fn ensure_record_permission() -> Result<bool, String> {
    #[cfg(target_os = "android")]
    return android_check_and_request();
    #[cfg(not(target_os = "android"))]
    Ok(true)
}

#[cfg(target_os = "android")]
fn android_check_and_request() -> Result<bool, String> {
    use jni::objects::{JObject, JValue};

    let app = ANDROID_APP.get().ok_or("android app not initialized")?;
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut _) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr() as *mut _) };

    let perm = env.new_string("android.permission.RECORD_AUDIO").map_err(|e| e.to_string())?;
    let res = env
        .call_method(
            &activity,
            "checkSelfPermission",
            "(Ljava/lang/String;)I",
            &[JValue::Object(&perm)],
        )
        .map_err(|e| e.to_string())?;
    if res.i().map_err(|e| e.to_string())? == 0 {
        return Ok(true);
    }
    let arr = env.new_object_array(1, "java/lang/String", &perm).map_err(|e| e.to_string())?;
    env.call_method(
        &activity,
        "requestPermissions",
        "([Ljava/lang/String;I)V",
        &[JValue::Object(&arr), JValue::Int(1)],
    )
    .map_err(|e| e.to_string())?;
    Ok(false)
}
```

- [ ] **Step 2: Verify desktop build**

Run: `cargo build && cargo test`
Expected: compiles; previous tests still pass (desktop `ensure_record_permission` is `Ok(true)`).

- [ ] **Step 3: Verify Android build (this compiles the JNI code)**

Run: `source scripts/env.sh && cargo apk build --lib`
Expected: compiles. If jni 0.22 signatures differ (e.g. `new_object_array` class argument, `JValueGen`), fix against https://docs.rs/jni/0.22 — do not silence with `unwrap`.

---

### Task 7: `home.rs` + screen dispatch

**Files:**
- Create: `src/home.rs`
- Modify: `src/app.rs` (wire dispatch in `fn ui`)

**Interfaces:**
- Consumes: `Store`, `Entry` (Task 4); `Screen`, `App` (Task 2).
- Produces:
  - `pub enum HomeAction { NewRecording, Open(u64), Delete(u64) }`
  - `pub fn show(ui: &mut egui::Ui, store: &Store, press: &mut Option<Instant>) -> Option<HomeAction>`

- [ ] **Step 1: Write `src/home.rs`**

```rust
//! Home screen: "record new" row button + list of saved entries.

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText};

use crate::store::Store;

pub enum HomeAction {
    NewRecording,
    Open(u64),
    Delete(u64),
}

const LONG_PRESS_MS: u64 = 600;

pub fn show(ui: &mut egui::Ui, store: &Store, press: &mut Option<Instant>) -> Option<HomeAction> {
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
            // Long-press (>=600 ms, while still held) deletes immediately, no confirmation.
            if row.is_pointer_button_down_on() {
                ui.ctx().request_repaint_after(Duration::from_millis(50));
                let start = press.get_or_insert_with(Instant::now);
                if start.elapsed() >= Duration::from_millis(LONG_PRESS_MS) {
                    action = Some(HomeAction::Delete(entry.id));
                    *press = None;
                }
            }
        }
    });

    if !ui.ctx().input(|i| i.pointer.primary_down()) {
        *press = None;
    }
    action
}
```

(Note: `➕`/`🎤` may render as fallback boxes in egui's default fonts on some targets; if so, replace with ASCII `+` and `(mic)`.)

- [ ] **Step 2: Wire dispatch in `src/app.rs` `fn ui`**

Replace the `CentralPanel` closure body with:

```rust
        eframe::egui::CentralPanel::default().show(ui, |ui| {
            if !self.status.is_empty() {
                ui.colored_label(eframe::egui::Color32::YELLOW, &self.status);
            }
            let screen = std::mem::replace(&mut self.screen, Screen::Home);
            self.screen = match screen {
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
                other => other, // Record/Detail wired in Tasks 8-9
            };
        });
```

- [ ] **Step 3: Verify on desktop**

Run: `cargo run`
Expected: window shows the "Record new magic word + gesture" row and the empty-list hint; clicking the row currently does nothing visible (Record screen lands in Task 8 — accept this, or temporarily seed one entry via a unit-test-style fixture run: `cargo test store` already proves listing data works).

Run: `cargo test`
Expected: all tests still pass.

---

### Task 8: `record.rs` — gesture canvas + three floating buttons

**Files:**
- Create: `src/record.rs`
- Modify: `src/app.rs` (add `Screen::Record(state)` arm in dispatch)

**Interfaces:**
- Consumes: `RecordState`, `FloatBtn` (app.rs, Task 2); `stroke::{point, Stroke}` (Task 3); `audio::Recorder` (Task 5); `platform::ensure_record_permission` (Task 6).
- Produces:
  - `pub enum RecordAction { SaveAndHome, Home }`
  - `pub fn show(ui: &mut egui::Ui, state: &mut RecordState, status: &mut String) -> Option<RecordAction>`

- [ ] **Step 1: Write `src/record.rs`**

```rust
//! Record screen: paint-style gesture capture + three draggable floating buttons.
//! Red = clear strokes, White = hold-to-record magic word, Orange = save & home.

use std::time::Instant;

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Shape, Stroke as EStroke, Vec2};

use crate::app::{FloatBtn, RecordState};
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
        painter.text(
            Pos2::new(canvas.center().x, canvas.top() + 20.0),
            Align2::CENTER_CENTER,
            "● recording magic word…",
            egui::FontId::proportional(18.0),
            Color32::RED,
        );
        ui.ctx().request_repaint();
    }

    // --- floating buttons (drawn last = on top) ---
    let red = floating_button(ui, state, BTN_RED, Color32::from_rgb(220, 50, 50), BtnIcon::Cross);
    if red.clicked {
        state.strokes.clear();
        state.current = None;
        state.session_start = if state.audio.is_some() { state.session_start } else { None };
    }

    let white = floating_button(ui, state, BTN_WHITE, Color32::WHITE, BtnIcon::Dot);
    let want_rec = white.held;
    match (want_rec, state.recorder.is_some()) {
        (true, false) => match crate::platform::ensure_record_permission() {
            Ok(true) => match crate::audio::Recorder::start() {
                Ok(r) => {
                    state.recorder = Some(r);
                    status.clear();
                }
                Err(e) => *status = format!("mic error: {e}"),
            },
            Ok(false) => *status = "grant microphone permission, then hold again".into(),
            Err(e) => *status = format!("permission check failed: {e}"),
        },
        (false, true) => {
            if let Some(r) = state.recorder.take() {
                state.audio = Some(r.stop());
            }
        }
        _ => {}
    }

    let orange = floating_button(ui, state, BTN_ORANGE, Color32::from_rgb(255, 140, 0), BtnIcon::Home);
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
    held: bool, // pressed without dragging (for hold-to-record)
}

fn floating_button(
    ui: &mut egui::Ui,
    state: &mut RecordState,
    idx: usize,
    color: Color32,
    icon: BtnIcon,
) -> BtnOutcome {
    let btn = &mut state.buttons[idx];
    let start_pos = btn.pos;
    let area_id = egui::Id::new(("float_btn", idx));
    let mut outcome = BtnOutcome { clicked: false, held: false };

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
                if let Some(from) = state.buttons[idx].drag_from {
                    state.buttons[idx].pos = from + resp.drag_delta();
                }
            } else {
                state.buttons[idx].drag_from = None;
                outcome.held = resp.is_pointer_button_down_on();
                outcome.clicked = resp.clicked();
            }

            // dialpad-style circle
            painter.circle(center, BTN / 2.0 - 2.0, color, EStroke::new(2.0, Color32::DARK_GRAY));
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
                    painter.circle_filled(center, BTN * 0.2, icon_color);
                }
                BtnIcon::Home => {
                    let w = BTN * 0.28;
                    let roof = EStroke::new(3.5, Color32::from_rgb(90, 40, 0));
                    painter.line_segment(
                        [center + Vec2::new(-w, 0.0), center + Vec2::new(0.0, -w), center + Vec2::new(w, 0.0)],
                        roof,
                    );
                    painter.line_segment(
                        [center + Vec2::new(-w * 0.7, 0.0), center + Vec2::new(-w * 0.7, w), center + Vec2::new(w * 0.7, w), center + Vec2::new(w * 0.7, 0.0)],
                        roof,
                    );
                }
            }
        });

    outcome
}

fn icon_is_light(icon: &BtnIcon) -> bool {
    matches!(icon, BtnIcon::Dot)
}
```

- [ ] **Step 2: Wire the `Screen::Record` arm in `src/app.rs` dispatch**

Insert before the `other => other,` arm:

```rust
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
```

- [ ] **Step 3: Verify on desktop (manual)**

Run: `cargo run`
Expected:
- "Record new…" row opens the record screen; dragging the mouse paints white strokes; quick clicks leave dots.
- All three circles drag independently and keep their new positions.
- Red click clears strokes. White hold records the host mic (watch "● recording…"), release stops; hold again overwrites.
- Orange click returns home; the entry appears in the list. Orange with nothing recorded returns home with no new entry.

Run: `cargo test`
Expected: all tests still pass.

---

### Task 9: `detail.rs` — timed replay + audio

**Files:**
- Create: `src/detail.rs`
- Modify: `src/app.rs` (add `Screen::Detail(state)` arm)

**Interfaces:**
- Consumes: `Entry` (Task 4), `DetailState` (Task 2).
- Produces:
  - `pub enum DetailAction { Home }`
  - `pub fn show(ui: &mut egui::Ui, entry: &Entry, state: &DetailState) -> Option<DetailAction>`

(Audio already fires when the Home arm opens Detail — Task 7 Step 2. This task is visual replay + back.)

- [ ] **Step 1: Write `src/detail.rs`**

```rust
//! Detail screen: replays the gesture with original timing (trail + moving dot).

use eframe::egui::{self, Align2, Color32, Pos2, Sense, Shape, Stroke as EStroke, Vec2};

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
```

- [ ] **Step 2: Wire the `Screen::Detail` arm in `src/app.rs` dispatch**

Replace the `other => other,` arm with:

```rust
                Screen::Detail(state) => {
                    match self.store.get(state.id) {
                        Some(entry) => match crate::detail::show(ui, entry, &state) {
                            Some(crate::detail::DetailAction::Home) | None => Screen::Detail(state),
                        },
                        None => Screen::Home,
                    }
                }
```

Note: `DetailAction::Home` must actually navigate — since `detail::show` returns `Some(Home)` only on back click, map it:

```rust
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
```

(Use this second version; `Entry` derives `Clone`.)

- [ ] **Step 3: Verify on desktop (manual end-to-end)**

Run: `cargo run`
Expected:
- Record a gesture + word, save, tap the entry: strokes replay in sequence with the moving dot at original speed, and the recorded word plays through the speakers.
- "← Back" returns home. Long-press the entry: it vanishes immediately, no dialog. Its `.wav` is gone from `./magic-gestures-data/`.

Run: `cargo test`
Expected: all tests pass.

---

### Task 10: On-device build, install, verification

**Files:** none (device flow)

**Interfaces:**
- Consumes: everything above.

- [ ] **Step 1: Connect the OnePlus 6T**

On the phone: Settings → About → tap Build number 7× → Developer options → enable USB debugging. Plug in USB.

Run: `source scripts/env.sh && adb devices`
Expected: device listed as `device` (accept the RSA prompt on the phone if asked). If `unauthorized`, replug and accept. If empty, try `adb kill-server && adb start-server`.

- [ ] **Step 2: Build and deploy**

Run: `source scripts/env.sh && cargo apk run --lib`
Expected: APK builds, installs, and launches on the phone.

- [ ] **Step 3: Watch logs while testing**

Run (in a second shell): `source scripts/env.sh && adb logcat | grep -iE 'magic|rust|panic|egui'`
Expected: no panics during the flows below.

- [ ] **Step 4: Manual device checklist**

- App launches to home; "Record new magic word + gesture" row visible.
- Record screen: finger drags paint strokes; taps leave dots.
- All three circles drag independently.
- First white hold triggers the system mic permission dialog; after granting, hold again: "● recording…" shows; speak a word; release.
- Red clears strokes only (audio kept). Orange saves; entry appears on home.
- Tap entry: gesture replays with moving dot; magic word plays through the speaker.
- Long-press entry: deleted immediately, no confirmation.
- Orange with nothing recorded: returns home, no entry added.

If mic permission was denied permanently, recover with:
`adb shell pm grant rust.magic_gestures android.permission.RECORD_AUDIO`
(package name printed by `cargo apk run` / `adb shell pm list packages | grep -i magic`.)

- [ ] **Step 5: Final gate**

Run: `cargo test && cargo build --release`
Expected: all tests pass, release compiles.

---

## Self-review notes (filled by plan author)

- Spec coverage: home list ✓ (T7), record screen + 3 buttons ✓ (T8), paint-style capture ✓ (T8), hold-to-record word ✓ (T5/T8), red/white/orange semantics ✓ (T8), tap→replay+word ✓ (T7/T9), long-press delete no confirmation ✓ (T7), persistence ✓ (T4), permission ✓ (T6), 10s replay cap ✓ (T7 DetailState total_ms min(10_000)).
- Type consistency: `HomeAction`/`RecordAction`/`DetailAction` names and `RecordState`/`FloatBtn`/`DetailState` fields match between definition (T2) and use (T7–T9). `Store::add` returns `io::Result<u64>` everywhere used.
- Known soft spot: exact `jni` 0.22 call signatures (T6 Step 3) are compile-gated on Android; desktop builds don't check them. Fix-forward against docs.rs is the intended escape hatch.
