//! When one thing has been said: speech, then a short silence.
//!
//! The level of each short frame is compared with the room's own (the quietest frames heard so
//! far), so a fan or a busy street does not count as speech and a quiet voice still does.

/// What the detector makes of the sound so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// Nothing said yet.
    Waiting,
    /// Someone is speaking.
    Speaking,
    /// Something was said and a silence followed it, or it went on as long as one thing may.
    Done,
}

/// Fed mono samples at one rate, says when one thing has been said.
#[derive(Debug, Clone)]
pub struct Detector {
    frame: usize,
    pending: Vec<f32>,
    floor: f32,
    speech_frames: usize,
    quiet_frames: usize,
    heard: Heard,
    /// frames of speech before it counts (a click or a cough is shorter)
    min_speech: usize,
    /// frames of silence that end it
    end_after: usize,
    /// frames it may last at most
    max_frames: usize,
    /// after this many frames of speech, a shorter pause ends it, so a long sentence is
    /// written phrase by phrase instead of all at the end
    long_after: usize,
    /// that shorter pause
    short_end: usize,
    spoken: usize,
    frames: usize,
}

/// Each frame is 30 ms.
const FRAME_MS: usize = 30;

impl Detector {
    /// `rate` is the samples' rate; `silence_ms` how long a pause ends what is said.
    pub fn new(rate: u32, silence_ms: usize, max_ms: usize) -> Self {
        let frame = (rate as usize * FRAME_MS / 1000).max(1);
        Self {
            frame,
            pending: Vec::with_capacity(frame),
            floor: f32::MAX,
            speech_frames: 0,
            quiet_frames: 0,
            heard: Heard::Waiting,
            min_speech: 150 / FRAME_MS,
            end_after: (silence_ms / FRAME_MS).max(1),
            max_frames: (max_ms / FRAME_MS).max(1),
            long_after: 4_000 / FRAME_MS,
            short_end: (300 / FRAME_MS).min((silence_ms / FRAME_MS).max(1)),
            spoken: 0,
            frames: 0,
        }
    }

    pub fn heard(&self) -> Heard {
        self.heard
    }

    /// The level of the room as heard so far, to start the next thing said from (#196): a new
    /// detector that starts while someone already speaks would take their voice for the room.
    pub fn floor(&self) -> f32 {
        self.floor
    }

    /// Start from the room's level heard before.
    pub fn set_floor(&mut self, floor: f32) {
        if floor.is_finite() {
            self.floor = floor;
        }
    }

    /// Add what the microphone gave, and say where that leaves it.
    pub fn push(&mut self, samples: &[f32]) -> Heard {
        for &s in samples {
            if self.heard == Heard::Done {
                break;
            }
            self.pending.push(s);
            if self.pending.len() == self.frame {
                let level = rms(&self.pending);
                self.pending.clear();
                self.frame_of(level);
            }
        }
        self.heard
    }

    fn frame_of(&mut self, level: f32) {
        self.frames += 1;
        // the room: the quietest frames, rising slowly so it follows a noise that starts
        self.floor = if level < self.floor {
            level
        } else {
            self.floor + (level - self.floor) * 0.002
        };
        let loud = level > (self.floor * 3.0).max(0.008);
        match self.heard {
            Heard::Waiting => {
                if loud {
                    self.speech_frames += 1;
                    if self.speech_frames >= self.min_speech {
                        self.heard = Heard::Speaking;
                        self.quiet_frames = 0;
                    }
                } else {
                    self.speech_frames = 0;
                }
            }
            Heard::Speaking => {
                self.spoken += 1;
                let end = if self.spoken >= self.long_after {
                    self.short_end
                } else {
                    self.end_after
                };
                if loud {
                    self.quiet_frames = 0;
                } else {
                    self.quiet_frames += 1;
                    if self.quiet_frames >= end {
                        self.heard = Heard::Done;
                    }
                }
                if self.frames >= self.max_frames {
                    self.heard = Heard::Done;
                }
            }
            Heard::Done => {}
        }
    }
}

fn rms(frame: &[f32]) -> f32 {
    (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(ms: usize, level: f32) -> Vec<f32> {
        (0..16 * ms)
            .map(|i| level * (i as f32 * 0.2).sin())
            .collect()
    }

    #[test]
    fn speech_then_a_pause_is_one_thing_said() {
        let mut d = Detector::new(16_000, 800, 30_000);
        assert_eq!(d.push(&tone(500, 0.001)), Heard::Waiting);
        assert_eq!(d.push(&tone(600, 0.3)), Heard::Speaking);
        assert_eq!(d.push(&tone(400, 0.001)), Heard::Speaking);
        assert_eq!(d.push(&tone(500, 0.001)), Heard::Done);
    }

    #[test]
    fn a_click_is_not_speech_and_the_room_is_not_either() {
        let mut d = Detector::new(16_000, 800, 30_000);
        d.push(&tone(300, 0.02));
        assert_eq!(d.push(&tone(60, 0.5)), Heard::Waiting);
        // a steady noise, louder than the first frames, becomes the room
        assert_eq!(d.push(&tone(3_000, 0.02)), Heard::Waiting);
    }

    #[test]
    fn a_long_sentence_ends_at_a_shorter_pause() {
        let mut d = Detector::new(16_000, 700, 30_000);
        d.push(&tone(300, 0.001));
        assert_eq!(d.push(&tone(1_000, 0.3)), Heard::Speaking);
        // early on, a breath does not end it
        assert_eq!(d.push(&tone(350, 0.001)), Heard::Speaking);
        assert_eq!(d.push(&tone(3_500, 0.3)), Heard::Speaking);
        // past four seconds, a third of a second does
        assert_eq!(d.push(&tone(350, 0.001)), Heard::Done);
    }

    #[test]
    fn it_stops_at_the_longest_one_thing_may_last() {
        let mut d = Detector::new(16_000, 800, 2_000);
        d.push(&tone(200, 0.001));
        assert_eq!(d.push(&tone(3_000, 0.3)), Heard::Done);
    }
}
