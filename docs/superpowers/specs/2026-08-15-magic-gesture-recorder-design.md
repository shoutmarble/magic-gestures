# Magic Gesture Recorder — Design

**Date:** 2026-08-15
**Target device:** OnePlus 6T, LineageOS 22.2 (Android 15), aarch64
**Language:** Rust

## Summary

A pure-Rust Android app that records pairs of ("magic word" voice clip, finger
gesture drawing) and can play them back. Home screen lists saved recordings;
a record screen captures a paint-style gesture and a mic clip via floating,
draggable buttons; a detail screen replays both.

## Tech choices

| Concern | Choice | Why |
|---|---|---|
| UI | eframe/egui (winit + wgpu, android-activity) | Immediate-mode painting fits gesture trails and draggable circles; whole app stays in Rust |
| Audio record/playback | cpal (AAudio backend on Android) + hound (WAV) | Mature, pure-Rust path on Android |
| Persistence | JSON manifest + WAV files in app internal storage | No DB needed; no permissions needed for internal dir |
| Packaging | cargo-apk | Simplest documented eframe→APK path |
| Deploy | adb (platform-tools) | Direct install to the OnePlus 6T |

Rejected: Slint (awkward free-form painting), Kotlin+JNI hybrid (violates
"in Rust" goal, doubles complexity).

## Architecture

Single crate `magic-gestures`, modules:

- `main.rs` — eframe entry point (`#[cfg(target_os = "android")]` android_main + desktop main for dev).
- `app.rs` — `AppState` state machine: `Home | Record | Detail(id)`; owns `Store` and in-memory recording state.
- `home.rs` — home screen UI: "Record new magic word + gesture" row button; scrollable list of entries; tap → Detail; long-press (≥600 ms) → delete immediately, no confirmation.
- `record.rs` — record screen UI: gesture canvas + three floating buttons.
- `detail.rs` — detail screen UI: timed gesture replay + audio playback; back button → Home.
- `stroke.rs` — stroke model + normalization (screen px ↔ 0..1) + resampling for playback. Pure logic, unit-tested.
- `store.rs` — load/save/delete JSON manifest and WAV files. Pure logic, unit-tested.
- `audio.rs` — `Recorder` (cpal input → WAV via hound) and playback (WAV → cpal output). Stubs return `Err` on non-Android dev host if no device; UI shows status text.
- `platform.rs` — data dir from android-activity; RECORD_AUDIO runtime permission check/request via JNI.

## Data model

```rust
struct Entry {
    id: u64,                 // unix millis at creation
    name: String,            // "Magic 1", "Magic 2", ... auto-generated
    strokes: Vec<Stroke>,
    audio_file: Option<String>, // WAV filename relative to data dir
}

struct Stroke {
    points: Vec<Point>,      // in creation order
}

struct Point {
    x: f32,                  // normalized 0..1 of canvas width
    y: f32,                  // normalized 0..1 of canvas height
    t_ms: u32,               // ms since recording session start
}
```

- A tap is a stroke whose points span <150 ms and <2% of screen — rendered as a dot.
- Manifest: `entries.json` in internal data dir. Audio: `<id>.wav` beside it.
- Entry name is auto-generated; the recorded voice clip IS the "magic word"
  (no speech-to-text — out of scope).

## Screen behavior

### Home
- Full-width row button: "Record new magic word + gesture" → `Record`.
- Scrollable list below, newest first: entry name, stroke count, mic icon if audio present.
- Tap entry → `Detail(id)`.
- Long-press entry → delete entry + its WAV, immediately, no confirmation.

### Record
- Full-canvas touch area. Each press/drag/release = one stroke, drawn live as a thick polyline; previous strokes stay visible (paint-program style). Timestamps recorded per point relative to session start (first touch).
- Three circular buttons styled like dialpad number keys, each independently draggable (drag = move button; press without drag = action):
  - **Red** — clear all current strokes (gesture only; audio untouched).
  - **White** — press-and-hold records mic audio; release stops. Holding again overwrites the previous clip. While held, button shows pressed state + elapsed seconds. First hold requests RECORD_AUDIO runtime permission; denial → status text on screen.
  - **Orange** — save-and-home: if strokes non-empty OR audio exists, persist entry and go Home; if both empty, go Home without saving.
- Status line (recording state, permission errors) drawn at top.

### Detail
- Dark canvas; replays strokes sequentially honoring original point timing (cap total replay at 10 s), showing a moving dot plus persistent trail.
- Plays the entry's WAV once, starting with the replay.
- Back button (or Android back) → Home.

## Error handling

- Mic permission denied → inline status text; gesture features keep working.
- Audio device errors → status text; entry saves without audio.
- IO errors on save/load → status message on Home; never panic on user action.
- Corrupt manifest → start with empty list (back up bad file to `entries.json.bad`).

## Testing

- Unit: `store` manifest round-trip (save/load/delete, missing WAV tolerated); `stroke` normalize/denormalize round-trip and tap classification.
- Manual: build APK, `adb install`, run through record/save/replay/delete on the OnePlus 6T.

## Build & setup

1. Android SDK cmdline-tools + `platforms;android-35` + NDK + build-tools into `~/Android/Sdk`.
2. `rustup target add aarch64-linux-android`.
3. `cargo install cargo-apk`.
4. `cargo apk build --release` → `adb install` APK.
5. Desktop `cargo run` (Linux) for fast UI iteration; audio uses host mic/speakers.

## Out of scope (YAGNI)

- Speech-to-text / voice activation of entries.
- Persisting floating-button positions across launches.
- Multi-touch gestures (single pointer only).
- Export/share, renaming entries, confirmations on delete.
