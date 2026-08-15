# RESUME — where to pick this up next time

**Parked:** 2026-08-15. Project is working, device-verified, and fully pushed.
Nothing is in a broken or half-finished state — this file exists only so
future-me doesn't have to reconstruct context.

## What this is

Android app (Rust, single crate): hold a white button to record a "magic word"
(audio), draw a gesture stroke on screen, save both as one entry; replay them
later from a list. Entries persist as WAV + `entries.json` in the app data dir.

- Repo: https://github.com/shoutmarble/magic-gestures
- Stack: Rust 2024 edition, eframe/egui 0.36 (glow, android-native-activity),
  cpal 0.18 (AAudio backend on Android), hound (WAV), winit 0.30, jni 0.22.
- Package `rust.magic_gestures`, RECORD_AUDIO, minSdk 26, targetSdk 35,
  arm64-v8a only.

## Status at parking time

- All 10 plan tasks complete; final review + fix wave + re-review all PASS.
- On-device verified (OnePlus 6T, LineageOS 22.2, API 35): record, save,
  replay, delete, button dragging, 3s hold-to-record.
- `cargo test` → 11/11 green; `cargo build` warning-free; APK builds + signs.
- Last commit: `9c112af` "Fix on-device bugs: button dragging and 0.8s
  hold-to-record cap" (on `main`, pushed).

## Build / run (this host)

```bash
source scripts/env.sh                 # ANDROID_HOME, NDK 29.0.14206865, local JRE 17, PATH
cargo test                            # native unit tests (fast, no phone needed)
cargo run                             # native desktop window (Wayland/X11) for quick UI checks
cargo apk build --lib                 # debug APK
cargo apk build --release             # release APK
cargo apk run --lib                   # build + install + launch on attached phone
adb devices                           # phone must show 'device' (accept RSA prompt)
adb logcat | grep -iE 'magic|rust|panic|egui'   # watch app logs
adb shell pm grant rust.magic_gestures android.permission.RECORD_AUDIO  # if perm dialog misbehaves
```

No system JDK on this host — `scripts/env.sh` points JAVA_HOME at the local
JRE under `~/.local/jdk/`. If Java/Android SDK got wiped, Task 1 of the plan
doc has the full bootstrap steps.

## Known limitations / follow-up candidates (in priority order)

1. **Hardware Back does nothing in Record** — winit in this build does not
   deliver Escape from the Android back button, so Record exits only via the
   orange on-screen button; Detail has an on-screen '< Back'. Escape handling
   code exists (`app.rs`) and works on desktop. Investigate winit 0.30 Android
   back-key mapping (or an egui/winit upgrade) next session.
2. **Tofu glyphs on device** — "●" and "←" rendered as boxes on the OnePlus.
   Replace with drawn shapes or bundled font glyphs.
3. **Permission timing UX** — RECORD_AUDIO is asked at startup rather than on
   first hold (deferred minor from device testing).
4. Deferred minors from reviews (all judged fine-as-is, revisit only if
   touched): `attach_current_thread` permanently attaches the thread;
   `onRequestPermissionsResult` unhandled (callers re-poll); entry ids are
   millis timestamps (same-ms collision theoretical); per-frame Entry clone in
   Detail; button hit-test is bounding square not circle.

## Key docs

- `docs/superpowers/specs/2026-08-15-magic-gesture-recorder-design.md` — full design spec.
- `docs/superpowers/plans/2026-08-15-magic-gesture-recorder.md` — 10-task implementation plan with per-task verification commands.
- Local only (gitignored): `.superpowers/sdd/2026-08-15-magic-gesture-recorder/`
  — session ledger (`progress.md`), per-task briefs/reports/reviews, final
  review + fix report. `progress.md` is the fastest catch-up read.
- Local only (gitignored): `magic-gestures-data/` — sample runtime data
  (test WAV + entries.json) from desktop runs.

## Source map

`src/app.rs` (screens/state) · `home.rs` (entry list, long-press delete) ·
`record.rs` (record screen: white hold-to-record, red clear, orange save,
draggable buttons) · `detail.rs` (replay) · `stroke.rs` (stroke model, tap
classification) · `audio.rs` (cpal recorder/player, resample, WAV) ·
`store.rs` (entries.json + WAV persistence) · `platform.rs` (data dir,
Android permission via jni) · `lib.rs`/`main.rs` (entry points).
