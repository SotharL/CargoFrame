//! The microphone, heard until one thing has been said.

use crate::denoise::{Denoiser, DENOISE_RATE};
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

/// The names of the microphones of this computer, the default one first.
pub fn microphones() -> Vec<String> {
    let host = cpal::default_host();
    let default = host.default_input_device().and_then(|d| d.name().ok());
    let mut names: Vec<String> = host
        .input_devices()
        .map(|all| all.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default();
    names.dedup();
    if let Some(d) = default {
        names.retain(|n| *n != d);
        names.insert(0, d);
    }
    names
}

/// The microphone of that name, else the default one (a microphone unplugged since it was picked).
fn device(name: &str) -> Result<cpal::Device, VoiceError> {
    let host = cpal::default_host();
    if !name.is_empty() {
        if let Some(found) = host
            .input_devices()
            .ok()
            .and_then(|mut all| all.find(|d| d.name().ok().as_deref() == Some(name)))
        {
            return Ok(found);
        }
    }
    host.default_input_device().ok_or(VoiceError::NoMicrophone)
}

/// A microphone kept open while the button of the window is on, so nothing said between two
/// things heard is lost and no time goes into opening it again (#190). The sound system's stream
/// lives on a thread of its own (it cannot move between threads on every system); closed when
/// this is dropped.
pub struct Microphone {
    rx: mpsc::Receiver<Vec<f32>>,
    rate: u32,
    alive: Arc<AtomicBool>,
    name: String,
    /// kept from one thing said to the next: RNNoise has learnt the room, the detector its level
    denoiser: Option<Denoiser>,
    floor: Option<f32>,
}

impl Microphone {
    /// Open the microphone named `name` (empty: the default one).
    pub fn open(name: &str) -> Result<Self, VoiceError> {
        let (tx, rx) = mpsc::channel::<Vec<f32>>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, VoiceError>>();
        let alive = Arc::new(AtomicBool::new(true));
        let keep = alive.clone();
        let wanted = name.to_string();
        std::thread::spawn(move || {
            let opened = (|| {
                let device = device(&wanted)?;
                let supported = device
                    .default_input_config()
                    .map_err(|e| VoiceError::Microphone(e.to_string()))?;
                let rate = supported.sample_rate().0;
                let channels = supported.channels().max(1) as usize;
                let config: cpal::StreamConfig = supported.config();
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
                Ok((stream, rate))
            })();
            match opened {
                Ok((stream, rate)) => {
                    let _ = ready_tx.send(Ok(rate));
                    while keep.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(40));
                    }
                    drop(stream);
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                }
            }
        });
        let rate = ready_rx
            .recv()
            .map_err(|_| VoiceError::Microphone("the microphone could not be opened".into()))??;
        Ok(Self {
            rx,
            rate,
            alive,
            name: name.to_string(),
            denoiser: None,
            floor: None,
        })
    }

    /// The name it was opened with.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What is heard from the first word to the pause after it (`silence_ms`, shorter once it has
    /// gone on a while), at most `max_ms`, or until `stop`. Mono, 16 kHz; empty when nothing was
    /// said. What comes after it stays for the next call.
    pub fn next(
        &mut self,
        stop: &Stop,
        silence_ms: usize,
        max_ms: usize,
        denoise: bool,
    ) -> Result<Vec<f32>, VoiceError> {
        // with the background noise taken out (#196), the sound is measured and written at
        // RNNoise's rate; without, at the microphone's own
        let rate = if denoise { DENOISE_RATE } else { self.rate };
        if denoise && self.denoiser.is_none() {
            self.denoiser = Some(Denoiser::new(self.rate));
        }
        let before = rate as usize * BEFORE_MS / 1000;
        let mut detector = Detector::new(rate, silence_ms, max_ms);
        if let Some(f) = self.floor {
            detector.set_floor(f);
        }
        let mut kept: Vec<f32> = Vec::new();
        let mut clean: Vec<f32> = Vec::new();
        loop {
            if stop.is_stopped() {
                break;
            }
            match self.rx.recv_timeout(Duration::from_millis(30)) {
                Ok(chunk) => {
                    let chunk: &[f32] = match (denoise, self.denoiser.as_mut()) {
                        (true, Some(d)) => {
                            clean.clear();
                            d.push(&chunk, &mut clean);
                            &clean
                        }
                        _ => &chunk,
                    };
                    kept.extend_from_slice(chunk);
                    let heard = detector.push(chunk);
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
        self.floor = Some(detector.floor());
        if detector.heard() == Heard::Waiting {
            return Ok(Vec::new());
        }
        Ok(to_16k(&kept, rate))
    }
}

impl Drop for Microphone {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::SeqCst);
    }
}

/// Open the microphone named `microphone` (empty: the default one), hear one thing said (see
/// [`Microphone::next`]) and close it.
pub fn listen(
    stop: &Stop,
    microphone: &str,
    silence_ms: usize,
    max_ms: usize,
) -> Result<Vec<f32>, VoiceError> {
    Microphone::open(microphone)?.next(stop, silence_ms, max_ms, true)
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
