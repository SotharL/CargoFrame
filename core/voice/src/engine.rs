//! The model that turns what was said into text.

use crate::VoiceError;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

/// How to hear what was said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hearing {
    /// The language spoken (`fr`), or `None` for the model to guess it.
    pub language: Option<String>,
    /// Write it in English whatever was spoken.
    pub translate: bool,
    /// Words that may be said (a dropdown's choices, the tags): they help the model spell them.
    pub hints: Vec<String>,
}

/// A loaded model. Loading takes a moment and the memory of the model, so the app keeps one
/// while the microphone is in use and drops it after a while without use.
pub struct Engine {
    context: WhisperContext,
    model: String,
}

impl Engine {
    /// Load the model at `path`; `id` says which it is.
    pub fn load(path: &Path, id: &str) -> Result<Self, VoiceError> {
        if !path.is_file() {
            return Err(VoiceError::NoModel(id.to_string()));
        }
        whisper_rs::install_logging_hooks();
        let context = WhisperContext::new_with_params(path, WhisperContextParameters::default())
            .map_err(|e| VoiceError::Model(e.to_string()))?;
        Ok(Self {
            context,
            model: id.to_string(),
        })
    }

    /// Which model this is.
    pub fn model(&self) -> &str {
        &self.model
    }

    /// The text of `samples` (mono, 16 kHz).
    pub fn hear(&self, samples: &[f32], how: &Hearing) -> Result<String, VoiceError> {
        if samples.len() < crate::RATE as usize / 4 {
            return Ok(String::new());
        }
        let mut state = self
            .context
            .create_state()
            .map_err(|e| VoiceError::Hearing(e.to_string()))?;
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        // half the processor's threads (its cores, where each has two), at most eight; a quarter,
        // at most four, while a recording runs, so its encoder keeps every picture (#205)
        let all = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let threads = if RECORDING.load(Ordering::SeqCst) {
            (all / 4).clamp(1, 4)
        } else {
            (all / 2).clamp(1, 8)
        };
        params.set_n_threads(threads as i32);
        // whisper hears 30 s at a time; a short thing said needs only its own length (the
        // encoder's time grows with it), which makes a few words several times faster
        params.set_audio_ctx(audio_ctx(samples.len()));
        // one pass, unless it goes wrong: whisper looks again at a higher temperature only when
        // what it wrote repeats itself or is unsure (#196: a sentence written twenty times)
        params.set_temperature(0.0);
        params.set_temperature_inc(0.2);
        params.set_entropy_thold(2.4);
        params.set_logprob_thold(-1.0);
        params.set_suppress_nst(true);
        // no more words than could be said in that time: a loop cannot run on (#196)
        params.set_max_tokens(max_tokens(samples.len()));
        let language = how.language.as_deref().unwrap_or("auto");
        params.set_language(Some(language));
        // English into English is not a translation, and the translating model loops more
        params.set_translate(how.translate && language != "en");
        params.set_no_context(true);
        params.set_no_timestamps(true);
        params.set_single_segment(true);
        params.set_suppress_blank(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        let prompt = how.hints.join(", ");
        if !prompt.is_empty() {
            params.set_initial_prompt(&prompt);
        }
        state
            .full(params, samples)
            .map_err(|e| VoiceError::Hearing(e.to_string()))?;
        let text: String = state
            .as_iter()
            .filter_map(|s| s.to_str_lossy().ok().map(|t| t.into_owned()))
            .collect::<Vec<_>>()
            .join(" ");
        Ok(drop_repeats(&clean(&text)))
    }
}

/// A recording runs: whisper leaves it most of the processor.
static RECORDING: AtomicBool = AtomicBool::new(false);

/// Say that a recording starts (`true`) or ends (`false`).
pub fn recording_runs(on: bool) {
    RECORDING.store(on, Ordering::SeqCst);
}

/// How much of whisper's 30 s window to hear for `samples` (16 kHz): 50 frames a second, with a
/// wide margin, never under 5 s. Past 10 s the whole window: a window cut close to the sound is
/// where whisper starts to repeat itself (#196), and a long thing said gains little from it.
fn audio_ctx(samples: usize) -> i32 {
    let frames = samples * 50 / crate::RATE as usize;
    if frames > 500 {
        return 1500;
    }
    (frames + 192).clamp(256, 1500) as i32
}

/// The most tokens `samples` can hold: fast speech is about four a second; eight, and a few more.
fn max_tokens(samples: usize) -> i32 {
    let secs = samples / crate::RATE as usize + 1;
    (secs * 8 + 16).min(224) as i32
}

/// A word lower case, without what is around it, to compare two.
fn word_key(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// The same words said again and again, one after the other, kept once (#196): "And the fan is
/// noisy. And the fan is noisy. And the fan is noisy." is "And the fan is noisy." A run of four
/// words or more is kept once from its second copy; a shorter one from its third ("very very"
/// and "bye bye" are what people say).
fn drop_repeats(text: &str) -> String {
    let mut words: Vec<&str> = text.split_whitespace().collect();
    // the shortest runs first, so "Thank you." said four times is seen as one run four times,
    // not as a run of two said twice
    for n in 1..=words.len() / 2 {
        let copies = if n >= 4 { 2 } else { 3 };
        let mut i = 0;
        while i + n * copies <= words.len() {
            let same = |a: usize, b: usize| {
                (0..n).all(|k| word_key(words[a + k]) == word_key(words[b + k]))
            };
            if (1..copies).all(|c| same(i, i + c * n)) {
                // drop every copy after the first, as many as there are
                let mut end = i + n;
                while end + n <= words.len() && same(i, end) {
                    end += n;
                }
                words.drain(i + n..end);
                // the copy kept ends with the last one's punctuation
                continue;
            }
            i += 1;
        }
    }
    words.join(" ")
}

/// What the model writes for a silence or a noise, and the spaces around the rest.
fn clean(text: &str) -> String {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let bracketed =
        (t.starts_with('[') && t.ends_with(']')) || (t.starts_with('(') && t.ends_with(')'));
    if bracketed || t == "..." {
        return String::new();
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noises_are_not_text() {
        assert_eq!(clean(" [BLANK_AUDIO] "), "");
        assert_eq!(clean("(music)"), "");
        assert_eq!(clean("  Hello   there. "), "Hello there.");
    }

    #[test]
    fn a_short_thing_said_is_heard_in_a_short_window() {
        assert_eq!(audio_ctx(16_000), 256);
        assert_eq!(audio_ctx(16_000 * 5), 442);
        assert_eq!(audio_ctx(16_000 * 11), 1500);
        assert_eq!(max_tokens(16_000 * 3), 48);
        assert_eq!(max_tokens(16_000 * 40), 224);
    }

    #[test]
    fn a_sentence_written_again_and_again_is_kept_once() {
        // #196, as it came
        let said = "So this is a test with the mic and see how it goes. Issue here is that when I speak \
            And the fan is doing some noise in the background. And the fan is doing some noise in the background. \
            And the fan is doing some noise in the background. And the fan is doing some noise in the background. \
            And the fan is doing some noise in the background. And the fan is doing some noise in the background. \
            And the fan is doing some noise in the background. It writes some text.";
        assert_eq!(
            drop_repeats(said),
            "So this is a test with the mic and see how it goes. Issue here is that when I speak \
             And the fan is doing some noise in the background. It writes some text."
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        );
        assert_eq!(
            drop_repeats("Thank you. Thank you. Thank you. Thank you."),
            "Thank you."
        );
        assert_eq!(
            drop_repeats("it is very very good, bye bye"),
            "it is very very good, bye bye"
        );
        assert_eq!(drop_repeats("no no no no"), "no");
        assert_eq!(
            drop_repeats("the cat sat on the mat"),
            "the cat sat on the mat"
        );
    }

    #[test]
    fn a_missing_model_says_which() {
        let err = Engine::load(Path::new("/nowhere/ggml-base-q8_0.bin"), "base")
            .err()
            .unwrap();
        assert!(matches!(err, VoiceError::NoModel(m) if m == "base"));
    }
}
