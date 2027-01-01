//! The microphone, heard until one thing has been said.

use crate::detect::{Detector, Heard};
use crate::resample::to_16k;
use crate::VoiceError;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

/// Asks a [`listen`] running on another thread to stop: what was said so far is still heard.
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn stop(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn reset(&self) {
        self.0.store(false, Ordering::SeqCst);
    }
    pub fn is_stopped(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// How much sound before the first word is kept, so its first sound is not cut.
const BEFORE_MS: usize = 300;

/// Open the default microphone and keep what it hears from the first word to the pause after
/// it (`silence_ms`), at most `max_ms`, or until `stop`. Mono, 16 kHz; empty when nothing was
/// said. The microphone is closed when this returns.
pub fn listen(stop: &Stop, silence_ms: usize, max_ms: usize) -> Result<Vec<f32>, VoiceError> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or(VoiceError::NoMicrophone)?;
    let supported = device
        .default_input_config()
        .map_err(|e| VoiceError::Microphone(e.to_string()))?;
    let rate = supported.sample_rate().0;
    let channels = supported.channels().max(1) as usize;
    let config: cpal::StreamConfig = supported.config();
    let (tx, rx) = mpsc::channel::<Vec<f32>>();

    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => open::<f32>(&device, &config, channels, tx),
        cpal::SampleFormat::I16 => open::<i16>(&device, &config, channels, tx),
        cpal::SampleFormat::U16 => open::<u16>(&device, &config, channels, tx),
        cpal::SampleFormat::I32 => open::<i32>(&device, &config, channels, tx),
        cpal::SampleFormat::U8 => open::<u8>(&device, &config, channels, tx),
        other => Err(VoiceError::Microphone(format!("{other} samples"))),
    }?;
    stream
        .play()
        .map_err(|e| VoiceError::Microphone(e.to_string()))?;

    let before = rate as usize * BEFORE_MS / 1000;
    let mut detector = Detector::new(rate, silence_ms, max_ms);
    let mut kept: Vec<f32> = Vec::new();
    loop {
        if stop.is_stopped() {
            break;
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(chunk) => {
                kept.extend_from_slice(&chunk);
                let heard = detector.push(&chunk);
                if heard == Heard::Waiting && kept.len() > before * 2 {
                    // only the last moment before a word is worth keeping
                    kept.drain(..kept.len() - before);
                }
                if heard == Heard::Done {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(VoiceError::Microphone("the microphone stopped".into()))
            }
        }
    }
    drop(stream);
    if detector.heard() == Heard::Waiting {
        return Ok(Vec::new());
    }
    Ok(to_16k(&kept, rate))
}

fn open<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    tx: mpsc::Sender<Vec<f32>>,
) -> Result<cpal::Stream, VoiceError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                let mono: Vec<f32> = data
                    .chunks(channels)
                    .map(|frame| {
                        frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / frame.len() as f32
                    })
                    .collect();
                let _ = tx.send(mono);
            },
            |_| {},
            None,
        )
        .map_err(|e| VoiceError::Microphone(e.to_string()))
}
