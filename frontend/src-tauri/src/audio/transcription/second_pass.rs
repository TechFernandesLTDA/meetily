//! Second pass: Whisper redoes the segments Parakeet is not sure about.
//!
//! Parakeet is fast and very good on clear speech, but loses about half of the words when
//! other people talk in the background. Its confidence tells those segments apart: below
//! `REDO_BELOW`, redoing them with Whisper large-v3-turbo took the word error rate from
//! 42.0% to 21.6% with voices in the background and from 13.3% to 9.9% with noise (public
//! pt-BR speech kept out of the choice of the limit; see `docs/melhorias-2026-12.md`).
//!
//! It only runs where that was measured to be comfortable: top hardware tier, a turbo model
//! already installed, a known language and memory to spare. Nothing is downloaded, and any
//! failure keeps Parakeet's text.

use log::{info, warn};
use tauri::{AppHandle, Manager, Runtime};

use crate::audio::{HardwareProfile, PerformanceTier};
use crate::whisper_engine::whisper_engine::distinct_words_per_second;
use crate::whisper_engine::{ModelStatus, WhisperEngine};

const REDO_BELOW: f32 = 0.85;
/// Too short for Whisper to do better ("sim", "tá").
const MIN_SAMPLES: usize = 16_000;
/// Same model at different sizes, the measured one first.
const MODELS: [&str; 3] = ["large-v3-turbo-q5_0", "large-v3-turbo-q8_0", "large-v3-turbo"];
/// Whisper makes up a few words on noise: in 100 clips without speech it wrote on 99, and
/// only 1 of them was this dense. Below it Parakeet's text stays, even when it is empty.
const FEWEST_WORDS_PER_SECOND: f64 = 1.0;
/// The model is given up after this many failures in a row.
const MAX_FAILURES: u32 = 2;

/// Its own engine: the one in the settings can be loaded, switched or unloaded at any time.
/// Dropping this frees the model.
pub struct SecondPass {
    engine: WhisperEngine,
    model: String,
    language: String,
    loaded: bool,
    failures: u32,
    redone: u32,
}

impl SecondPass {
    /// `None` when this computer or this meeting should stay with Parakeet alone.
    pub async fn prepare<R: Runtime>(app: &AppHandle<R>, parakeet_model: Option<&str>) -> Option<Self> {
        if HardwareProfile::detect().performance_tier != PerformanceTier::Ultra {
            return None;
        }
        let language = known_language(crate::get_language_preference_internal().as_deref(), parakeet_model)?;
        let folder = app.path().app_data_dir().ok()?.join("models");
        let engine = WhisperEngine::new_with_models_dir(Some(folder)).ok()?;
        let installed: Vec<String> = engine
            .discover_models()
            .await
            .ok()?
            .into_iter()
            .filter(|model| matches!(model.status, ModelStatus::Available))
            .map(|model| model.name)
            .collect();
        let model = MODELS.iter().find(|name| installed.iter().any(|other| other == *name))?.to_string();
        info!("Second pass ready with {model}; it loads on the first doubtful segment");
        Some(Self { engine, model, language, loaded: false, failures: 0, redone: 0 })
    }

    fn wants(&self, samples: usize, confidence: f32) -> bool {
        self.failures < MAX_FAILURES && needs_redo(samples, confidence)
    }

    /// Whisper's text and confidence, or `None` to keep what Parakeet wrote.
    async fn redo(&mut self, samples: Vec<f32>) -> Option<(String, f32)> {
        let seconds = samples.len() as f64 / 16_000.0;
        if crate::live_assist::memory_is_low() {
            return None;
        }
        if !self.loaded {
            if let Err(error) = self.engine.load_model(&self.model).await {
                warn!("Second pass off: {} did not load: {error}", self.model);
                self.failures = MAX_FAILURES;
                return None;
            }
            self.loaded = true;
        }
        match self.engine.transcribe_audio_with_confidence(samples, Some(self.language.clone())).await {
            Ok((text, confidence, _)) => {
                self.failures = 0;
                is_trustworthy(&text, seconds).then(|| {
                    self.redone += 1;
                    (text, confidence)
                })
            }
            Err(error) => {
                self.failures += 1;
                warn!("Second pass failed on one segment: {error}");
                None
            }
        }
    }
}

impl Drop for SecondPass {
    fn drop(&mut self) {
        info!("Second pass finished: {} segment(s) redone", self.redone);
    }
}

/// What each transcription path calls after Parakeet: the better text, or the same one.
pub async fn improve(
    second_pass: Option<&mut SecondPass>,
    samples: Option<Vec<f32>>,
    text: String,
    confidence: f32,
) -> (String, f32) {
    let (Some(second_pass), Some(samples)) = (second_pass, samples) else { return (text, confidence) };
    if !second_pass.wants(samples.len(), confidence) {
        return (text, confidence);
    }
    second_pass.redo(samples).await.unwrap_or((text, confidence))
}

fn needs_redo(samples: usize, confidence: f32) -> bool {
    samples >= MIN_SAMPLES && confidence < REDO_BELOW
}

fn is_trustworthy(text: &str, seconds: f64) -> bool {
    distinct_words_per_second(text, seconds) >= FEWEST_WORDS_PER_SECOND
}

/// Whisper guesses the language badly on the very segments that come here, so it must be
/// known: chosen by the user, or the one the Parakeet model was trained for.
fn known_language(preference: Option<&str>, parakeet_model: Option<&str>) -> Option<String> {
    match preference {
        Some("auto") | Some("") | None => parakeet_model.filter(|name| name.contains("ptbr")).map(|_| "pt".to_string()),
        Some("auto-translate") => None,
        Some(language) => Some(language.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_doubtful_segments_long_enough_are_redone() {
        assert!(needs_redo(5 * 16_000, 0.6));
        assert!(needs_redo(5 * 16_000, 0.0));
        assert!(!needs_redo(5 * 16_000, 0.93));
        assert!(!needs_redo(8_000, 0.3));
    }

    #[test]
    fn invented_text_never_replaces_the_first_one() {
        assert!(!is_trustworthy("E aí", 6.0));
        assert!(!is_trustworthy("E aí E aí E aí E aí E aí E aí", 5.0));
        assert!(!is_trustworthy("", 5.0));
        assert!(is_trustworthy("a gente fecha o contrato na sexta de manhã", 4.0));
    }

    #[test]
    fn the_language_must_be_known() {
        let tagarela = Some("parakeet-tdt-0.6b-v3-ptbr-tagarela-int8");
        assert_eq!(known_language(Some("pt"), None).as_deref(), Some("pt"));
        assert_eq!(known_language(Some("auto"), tagarela).as_deref(), Some("pt"));
        assert_eq!(known_language(Some("auto"), Some("parakeet-tdt-0.6b-v3-int8")), None);
        assert_eq!(known_language(Some("auto-translate"), tagarela), None);
    }

    #[tokio::test]
    async fn without_a_second_pass_the_text_is_the_same() {
        assert_eq!(improve(None, None, "oi".into(), 0.2).await, ("oi".to_string(), 0.2));
    }

    /// The app's own code with the real models, over public audio (see `scripts/qualidade`):
    /// `MEETILY_MODELOS=<models> MEETILY_PARAKEET=<name> MEETILY_MANIFESTO=<id\tfile.f32> \
    ///  cargo test -p meetily --lib real_models_second_pass -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn real_models_second_pass() {
        let variable = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
        let models = std::path::PathBuf::from(variable("MEETILY_MODELOS"));
        let folder = models.join("parakeet").join(variable("MEETILY_PARAKEET"));
        let mut parakeet = crate::parakeet_engine::ParakeetModel::new(folder, true).unwrap();
        let mut second = SecondPass {
            engine: WhisperEngine::new_with_models_dir(Some(models)).unwrap(),
            model: MODELS[0].to_string(),
            language: "pt".into(),
            loaded: false,
            failures: 0,
            redone: 0,
        };
        second.engine.discover_models().await.unwrap();
        let clean = |text: &str| text.replace(['\t', '\n'], " ");
        for line in std::fs::read_to_string(variable("MEETILY_MANIFESTO")).unwrap().lines() {
            let (id, file) = line.split_once('\t').unwrap();
            let samples: Vec<f32> =
                std::fs::read(file).unwrap().chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
            let first = parakeet.transcribe_samples(samples.clone()).unwrap();
            let (text, _) = improve(Some(&mut second), Some(samples), first.text.clone(), first.confidence).await;
            println!("SAIDA\t{id}\t{:.4}\t{}\t{}", first.confidence, clean(&first.text), clean(&text));
        }
        assert_eq!(second.failures, 0);
    }
}
