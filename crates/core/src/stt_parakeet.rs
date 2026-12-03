//! Parakeet TDT through sherpa-onnx (ONNX Runtime, on the processor): the
//! glue to the native library only. What is recognised with it, and how, is
//! decided in [`crate::stt`] and [`crate::speech`].

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig};

pub struct Parakeet {
    recognizer: OfflineRecognizer,
}

impl Parakeet {
    /// Loads the model from its folder (the parts of the catalogue entry).
    pub fn load(dir: &Path, threads: usize) -> Result<Self> {
        let file = |name: &str| -> Result<Option<String>> {
            let p = dir.join(name);
            p.to_str()
                .map(|s| Some(s.to_string()))
                .ok_or_else(|| anyhow!("model path is not UTF-8"))
        };
        let mut config = OfflineRecognizerConfig::default();
        config.model_config.transducer = OfflineTransducerModelConfig {
            encoder: file("encoder.int8.onnx")?,
            decoder: file("decoder.int8.onnx")?,
            joiner: file("joiner.int8.onnx")?,
        };
        config.model_config.tokens = file("tokens.txt")?;
        config.model_config.model_type = Some("nemo_transducer".into());
        config.model_config.provider = Some("cpu".into());
        config.model_config.num_threads = i32::try_from(threads).unwrap_or(4);
        config.decoding_method = Some("greedy_search".into());
        let recognizer = OfflineRecognizer::create(&config)
            .context("sherpa-onnx could not load the Parakeet model")?;
        Ok(Self { recognizer })
    }

    /// Recognises each piece of 16 kHz mono audio, one after the other, so
    /// memory stays that of one piece.
    pub fn recognise(&self, pieces: &[&[f32]]) -> Result<Vec<String>> {
        pieces
            .iter()
            .map(|p| {
                let s = self.recognizer.create_stream();
                s.accept_waveform(crate::audio::TARGET_RATE as i32, p);
                self.recognizer.decode(&s);
                s.get_result()
                    .map(|r| r.text)
                    .ok_or_else(|| anyhow!("Parakeet returned no result"))
            })
            .collect()
    }
}
