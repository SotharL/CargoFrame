//! The models that can listen, with the fingerprint each download must have.

use serde::Serialize;

/// One whisper model (whisper.cpp's own, 8-bit), downloaded from its publisher on Hugging Face.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Model {
    /// `tiny`, `base`, `small`: what `general.json` keeps.
    pub id: &'static str,
    /// What Preferences calls it: what it is for, not the model's own name (#191).
    pub name: &'static str,
    /// The file's name, in the voice folder and at the address.
    pub file: &'static str,
    /// SHA-256 of the file (lower-case hex): a download with any other is thrown away.
    pub sha256: &'static str,
    /// About how big it is, to say before downloading.
    pub bytes: u64,
    /// Said in Preferences next to its name.
    pub label: &'static str,
}

impl Model {
    /// Where it is downloaded from.
    pub fn url(&self) -> String {
        format!(
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}",
            self.file
        )
    }
}

/// The three a person can choose between: faster, or more exact.
pub const MODELS: &[Model] = &[
    Model {
        id: "tiny",
        name: cargoframe_i18n::msg!("Fast"),
        file: "ggml-tiny-q8_0.bin",
        sha256: "c2085835d3f50733e2ff6e4b41ae8a2b8d8110461e18821b09a15c40c42d1cca",
        bytes: 43_537_433,
        label: cargoframe_i18n::msg!(
            "Words appear almost at once; best for short texts and choices"
        ),
    },
    Model {
        id: "base",
        name: cargoframe_i18n::msg!("Balanced"),
        file: "ggml-base-q8_0.bin",
        sha256: "c577b9a86e7e048a0b7eada054f4dd79a56bbfa911fbdacf900ac5b567cbb7d9",
        bytes: 81_768_585,
        label: cargoframe_i18n::msg!("Quick and reliable for whole sentences. Recommended"),
    },
    Model {
        id: "small",
        name: cargoframe_i18n::msg!("Accurate"),
        file: "ggml-small-q8_0.bin",
        sha256: "49c8fb02b65e6049d5fa6c04f81f53b867b5ec9540406812c643f177317f779f",
        bytes: 264_464_607,
        label: cargoframe_i18n::msg!(
            "Fewest mistakes, for long texts and accents; a little slower"
        ),
    },
];

/// The model of that name.
pub fn model(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_model_has_a_whole_fingerprint_and_its_own_file() {
        for m in MODELS {
            assert_eq!(m.sha256.len(), 64, "{}", m.id);
            assert!(m
                .sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
            assert!(m.url().ends_with(m.file));
            assert!(m.url().starts_with("https://huggingface.co/ggerganov/"));
        }
        assert_eq!(model("base").unwrap().file, "ggml-base-q8_0.bin");
        assert!(model("large").is_none());
    }
}
