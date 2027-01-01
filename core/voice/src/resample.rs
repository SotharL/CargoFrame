/// Mono samples at `rate` as whisper wants them, at 16 kHz. Straight lines between samples: for a
/// voice, nothing is lost that the model would have used.
pub fn to_16k(samples: &[f32], rate: u32) -> Vec<f32> {
    if rate == crate::RATE || samples.is_empty() {
        return samples.to_vec();
    }
    let step = rate as f64 / crate::RATE as f64;
    let len = (samples.len() as f64 / step).floor() as usize;
    (0..len)
        .map(|i| {
            let at = i as f64 * step;
            let j = at.floor() as usize;
            let frac = (at - j as f64) as f32;
            let a = samples[j];
            let b = *samples.get(j + 1).unwrap_or(&a);
            a + (b - a) * frac
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_stays_a_second() {
        assert_eq!(to_16k(&vec![0.5; 48_000], 48_000).len(), 16_000);
        assert_eq!(to_16k(&vec![0.5; 44_100], 44_100).len(), 16_000);
        assert_eq!(to_16k(&[0.1, 0.2], 16_000), vec![0.1, 0.2]);
        let up = to_16k(&[0.0, 1.0, 0.0, 1.0], 8_000);
        assert_eq!(up.len(), 8);
        assert!((up[1] - 0.5).abs() < 1e-6);
    }
}
