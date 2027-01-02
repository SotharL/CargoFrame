//! The microphone, heard until one thing has been said.

use crate::denoise::{Denoiser, DENOISE_RATE};
use crate::detect::{Detector, Heard};
use crate::resample::to_16k;
use crate::VoiceError;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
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

/// Everyone hearing the one open microphone: each gets every chunk (#204).
#[derive(Default, Clone)]
struct Fanout(Arc<Mutex<Vec<Listener>>>);

/// One listener: its number, and where its chunks go.
type Listener = (u64, mpsc::Sender<Vec<f32>>);

impl Fanout {
    fn add(&self, id: u64) -> mpsc::Receiver<Vec<f32>> {
        let (tx, rx) = mpsc::channel();
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, tx));
        rx
    }
    /// Take one away; whether anyone is left.
    fn remove(&self, id: u64) -> bool {
        let mut subs = self.0.lock().unwrap_or_else(|e| e.into_inner());
        subs.retain(|(i, _)| *i != id);
        !subs.is_empty()
    }
    fn send(&self, chunk: Vec<f32>) {
        let mut subs = self.0.lock().unwrap_or_else(|e| e.into_inner());
        // one that is gone without saying so is let go
        subs.retain(|(_, tx)| tx.send(chunk.clone()).is_ok());
    }
}

/// The microphone, open once for everyone who hears it: typing by voice and a recording that
/// records the microphone share it (#204), so neither takes it from the other, and turning
/// typing by voice on or off never touches a recording.
struct Hub {
    rate: u32,
    fanout: Fanout,
    alive: Arc<AtomicBool>,
    next: u64,
}

static HUB: Mutex<Option<Hub>> = Mutex::new(None);

/// One listener of the shared microphone; it closes when the last one is dropped.
pub struct Tap {
    rx: mpsc::Receiver<Vec<f32>>,
    rate: u32,
    id: u64,
}

impl Tap {
    /// A listener fed by `rx` instead of the microphone: for tests of what listens to one.
    #[doc(hidden)]
    pub fn from_channel(rx: mpsc::Receiver<Vec<f32>>, rate: u32) -> Self {
        Self { rx, rate, id: 0 }
    }

    /// The microphone's rate; the chunks are mono.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// The next chunk the microphone gave, waiting at most `wait`.
    pub fn recv_timeout(&self, wait: Duration) -> Result<Vec<f32>, mpsc::RecvTimeoutError> {
        self.rx.recv_timeout(wait)
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        let mut hub = HUB.lock().unwrap_or_else(|e| e.into_inner());
        let last = hub.as_ref().is_some_and(|h| !h.fanout.remove(self.id));
        if last {
            if let Some(h) = hub.take() {
                h.alive.store(false, Ordering::SeqCst);
            }
        }
    }
}

/// Hear the microphone named `name` (empty: the default one). If it is open already (a recording
/// has it, or typing by voice), this joins it as it is: one microphone, heard by both.
pub fn tap(name: &str) -> Result<Tap, VoiceError> {
    let mut hub = HUB.lock().unwrap_or_else(|e| e.into_inner());
    if hub.is_none() {
        *hub = Some(open_hub(name)?);
    }
    let h = hub.as_mut().ok_or(VoiceError::NoMicrophone)?;
    h.next += 1;
    Ok(Tap {
        rx: h.fanout.add(h.next),
        rate: h.rate,
        id: h.next,
    })
}

/// Open the microphone on a thread of its own (the sound system's stream cannot move between
/// threads on every system), handing each chunk to everyone listening.
fn open_hub(name: &str) -> Result<Hub, VoiceError> {
    let fanout = Fanout::default();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, VoiceError>>();
    let alive = Arc::new(AtomicBool::new(true));
    let keep = alive.clone();
    let wanted = name.to_string();
    let to = fanout.clone();
    std::thread::Builder::new()
        .name("microphone".into())
        .spawn(move || {
            let opened = (|| {
                let device = device(&wanted)?;
                let supported = device
                    .default_input_config()
                    .map_err(|e| VoiceError::Microphone(e.to_string()))?;
                let rate = supported.sample_rate().0;
                let channels = supported.channels().max(1) as usize;
                let config: cpal::StreamConfig = supported.config();
                let send = move |chunk: Vec<f32>| to.send(chunk);
                let stream = match supported.sample_format() {
                    cpal::SampleFormat::F32 => open::<f32>(&device, &config, channels, send),
                    cpal::SampleFormat::I16 => open::<i16>(&device, &config, channels, send),
                    cpal::SampleFormat::U16 => open::<u16>(&device, &config, channels, send),
                    cpal::SampleFormat::I32 => open::<i32>(&device, &config, channels, send),
                    cpal::SampleFormat::U8 => open::<u8>(&device, &config, channels, send),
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
        })
        .map_err(|e| VoiceError::Microphone(e.to_string()))?;
    let rate = ready_rx
        .recv()
        .map_err(|_| VoiceError::Microphone("the microphone could not be opened".into()))??;
    Ok(Hub {
        rate,
        fanout,
        alive,
        next: 0,
    })
}

/// The microphone as typing by voice hears it: one thing said at a time, nothing lost between
/// two (#190). It listens through a [`Tap`], so a recording may hear the same microphone.
pub struct Microphone {
    tap: Tap,
    name: String,
    /// kept from one thing said to the next: RNNoise has learnt the room, the detector its level
    denoiser: Option<Denoiser>,
    floor: Option<f32>,
}

impl Microphone {
    /// Open the microphone named `name` (empty: the default one), or join it if it is open.
    pub fn open(name: &str) -> Result<Self, VoiceError> {
        Ok(Self {
            tap: tap(name)?,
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
        let rate = if denoise { DENOISE_RATE } else { self.tap.rate };
        if denoise && self.denoiser.is_none() {
            self.denoiser = Some(Denoiser::new(self.tap.rate));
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
            match self.tap.recv_timeout(Duration::from_millis(30)) {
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
    send: impl Fn(Vec<f32>) + Send + 'static,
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
                send(mono);
            },
            |_| {},
            None,
        )
        .map_err(|e| VoiceError::Microphone(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_hears_every_chunk_and_the_last_one_gone_says_so() {
        let f = Fanout::default();
        let voice = f.add(1);
        let recording = f.add(2);
        f.send(vec![0.5, 0.25]);
        assert_eq!(voice.recv().unwrap(), vec![0.5, 0.25]);
        assert_eq!(recording.recv().unwrap(), vec![0.5, 0.25]);
        // typing by voice turned off: the recording still hears
        assert!(f.remove(1));
        f.send(vec![0.1]);
        assert_eq!(recording.recv().unwrap(), vec![0.1]);
        // one dropped without a word is let go
        drop(recording);
        f.send(vec![0.2]);
        assert!(!f.remove(2));
    }
}
