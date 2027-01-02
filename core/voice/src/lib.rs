//! Typing by voice (0.9.5, #182).
//!
//! The microphone is heard on this computer only: [`listen`] keeps what it hears in memory until
//! one thing has been said (speech, then a short silence), and [`Engine`] turns it into text with
//! a whisper model the person downloaded from Preferences ([`MODELS`]). Nothing is sent or kept:
//! the sound is dropped as soon as it is text.

mod denoise;
mod detect;
mod engine;
mod listen;
mod models;
mod resample;

pub use denoise::{Denoiser, Resampler, DENOISE_RATE};
pub use detect::{Detector, Heard};
pub use engine::{recording_runs, Engine, Hearing};
pub use listen::{listen, microphones, tap, Microphone, Stop, Tap};
pub use models::{model, Model, MODELS};
pub use resample::to_16k;

/// The rate whisper listens at.
pub const RATE: u32 = 16_000;

#[derive(Debug, thiserror::Error)]
pub enum VoiceError {
    #[error("no microphone was found")]
    NoMicrophone,
    #[error("the microphone could not be opened: {0}")]
    Microphone(String),
    #[error("the voice model {0} is not downloaded")]
    NoModel(String),
    #[error("the voice model could not be read: {0}")]
    Model(String),
    #[error("what was said could not be written: {0}")]
    Hearing(String),
}
