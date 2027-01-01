//! The model that turns what was said into text.

use crate::VoiceError;
use std::path::Path;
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
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2)
            .clamp(1, 4);
        params.set_n_threads(threads as i32);
        params.set_language(Some(how.language.as_deref().unwrap_or("auto")));
        params.set_translate(how.translate);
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
        Ok(clean(&text))
    }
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
    fn a_missing_model_says_which() {
        let err = Engine::load(Path::new("/nowhere/ggml-base-q8_0.bin"), "base")
            .err()
            .unwrap();
        assert!(matches!(err, VoiceError::NoModel(m) if m == "base"));
    }
}
