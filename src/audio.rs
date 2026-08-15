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
        let sample_rate = config.sample_rate;
        let channels = config.channels;
        let buf = Arc::new(Mutex::new(Vec::new()));
        let buf2 = buf.clone();
        let stream = device
            .build_input_stream(
                config,
                move |data: &[f32], _| buf2.lock().unwrap().extend_from_slice(data),
                |e| log::error!("mic stream error: {e}"),
                None,
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Recorder { stream, buf, sample_rate, channels })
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
    let data = Arc::new(resample(&samples, spec.sample_rate, spec.channels, config.sample_rate, config.channels));
    let pos = Arc::new(Mutex::new(0usize));
    let pos2 = pos.clone();
    let data2 = data.clone();
    let stream = device
        .build_output_stream(
            config,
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
