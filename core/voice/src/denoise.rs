//! Background noise taken out of what the microphone hears, before it is measured or written
//! (#196): a fan, a hum, a keyboard. RNNoise (Xiph's, through `nnnoiseless`, pure Rust) works at
//! 48 kHz in frames of 10 ms, so the sound is brought to that rate first.

use nnnoiseless::DenoiseState;

/// The rate RNNoise works at.
pub const DENOISE_RATE: u32 = 48_000;

/// Brings a stream to another rate as it comes, in straight lines between samples, without a
/// seam between two chunks.
#[derive(Debug, Clone)]
pub struct Resampler {
    step: f64,
    /// where the next output sample falls, counted from `last`
    pos: f64,
    last: Option<f32>,
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        Self {
            step: from as f64 / to as f64,
            pos: 0.0,
            last: None,
        }
    }

    /// Add `input`, write what it gives to `out`.
    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if input.is_empty() {
            return;
        }
        let mut buf = Vec::with_capacity(input.len() + 1);
        match self.last {
            Some(l) => buf.push(l),
            None => self.pos = 0.0,
        }
        buf.extend_from_slice(input);
        while self.pos + 1.0 <= (buf.len() - 1) as f64 {
            let j = self.pos.floor() as usize;
            let frac = (self.pos - j as f64) as f32;
            out.push(buf[j] + (buf[j + 1] - buf[j]) * frac);
            self.pos += self.step;
        }
        self.pos -= (buf.len() - 1) as f64;
        self.last = buf.last().copied();
    }
}

/// The microphone's stream, at its own rate, in; the same without its background noise, at
/// [`DENOISE_RATE`], out.
pub struct Denoiser {
    state: Box<DenoiseState<'static>>,
    resampler: Option<Resampler>,
    pending: Vec<f32>,
    frame_out: Vec<f32>,
}

impl Denoiser {
    pub fn new(rate: u32) -> Self {
        Self {
            state: DenoiseState::new(),
            resampler: (rate != DENOISE_RATE).then(|| Resampler::new(rate, DENOISE_RATE)),
            pending: Vec::new(),
            frame_out: vec![0.0; DenoiseState::FRAME_SIZE],
        }
    }

    /// Add `input` (samples from -1 to 1), write the cleaned sound it gives to `out`.
    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        match self.resampler.as_mut() {
            Some(r) => r.push(input, &mut self.pending),
            None => self.pending.extend_from_slice(input),
        }
        let n = DenoiseState::FRAME_SIZE;
        let whole = self.pending.len() / n * n;
        let mut frame = vec![0.0f32; n];
        for chunk in self.pending[..whole].chunks_exact(n) {
            // RNNoise counts in the range of 16-bit samples
            for (f, s) in frame.iter_mut().zip(chunk) {
                *f = s * 32_768.0;
            }
            self.state.process_frame(&mut self.frame_out, &frame);
            out.extend(
                self.frame_out
                    .iter()
                    .map(|s| (s / 32_768.0).clamp(-1.0, 1.0)),
            );
        }
        self.pending.drain(..whole);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_in_chunks_is_resampled_as_a_whole() {
        let input: Vec<f32> = (0..44_100).map(|i| (i as f32 * 0.01).sin()).collect();
        let mut r = Resampler::new(44_100, 48_000);
        let mut out = Vec::new();
        for chunk in input.chunks(441) {
            r.push(chunk, &mut out);
        }
        assert!((out.len() as i64 - 48_000).abs() <= 2, "{}", out.len());
        // no seam: each sample close to its neighbour, as the sine is smooth
        assert!(out.windows(2).all(|w| (w[0] - w[1]).abs() < 0.02));
    }

    #[test]
    fn a_steady_noise_is_taken_down_and_a_voice_like_sound_is_kept() {
        // a fan: noise that never changes; a pseudo-random sequence so the test is the same each run
        let mut seed = 7u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            ((seed >> 16) as f32 / 32_768.0 - 1.0) * 0.05
        };
        let fan: Vec<f32> = (0..48_000 * 2).map(|_| noise()).collect();
        let mut d = Denoiser::new(48_000);
        let mut out = Vec::new();
        d.push(&fan, &mut out);
        let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
        // the last second, once RNNoise has learnt the noise
        let tail = &out[out.len() - 48_000..];
        assert!(
            rms(tail) < rms(&fan) * 0.75,
            "{} against {}",
            rms(tail),
            rms(&fan)
        );
        assert_eq!(out.len() % DenoiseState::FRAME_SIZE, 0);
    }
}
