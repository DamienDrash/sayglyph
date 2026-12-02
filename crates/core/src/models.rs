//! Model catalogue. Every file has a pinned source revision, size and
//! SHA-256; a download is only moved into place after both match.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, anyhow, bail};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::paths;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Speech,
    Language,
    Vad,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ModelInfo {
    pub id: &'static str,
    pub kind: Kind,
    pub name: &'static str,
    pub description: &'static str,
    pub file: &'static str,
    pub repo: &'static str,
    pub revision: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    pub license: &'static str,
    pub recommended: bool,
}

pub const DEFAULT_SPEECH: &str = "whisper-large-v3-turbo-q5";
pub const DEFAULT_LLM: &str = "qwen3-4b";
pub const VAD: &str = "silero-vad-v5";

const WHISPER_REV: &str = "5359861c739e955e79d9a303bcbc70fb988958b1";

pub const MODELS: &[ModelInfo] = &[
    ModelInfo {
        id: "whisper-large-v3-turbo-q5",
        kind: Kind::Speech,
        name: "Whisper Large v3 Turbo (Q5)",
        description: "Best balance of accuracy and speed; 99 languages.",
        file: "ggml-large-v3-turbo-q5_0.bin",
        repo: "ggerganov/whisper.cpp",
        revision: WHISPER_REV,
        size: 574_041_195,
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        license: "MIT",
        recommended: true,
    },
    ModelInfo {
        id: "whisper-large-v3-turbo",
        kind: Kind::Speech,
        name: "Whisper Large v3 Turbo",
        description: "Full precision; slightly more accurate, three times the size.",
        file: "ggml-large-v3-turbo.bin",
        repo: "ggerganov/whisper.cpp",
        revision: WHISPER_REV,
        size: 1_624_555_275,
        sha256: "1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69",
        license: "MIT",
        recommended: false,
    },
    ModelInfo {
        id: "whisper-small",
        kind: Kind::Speech,
        name: "Whisper Small",
        description: "Faster on older Macs; less accurate with names and accents.",
        file: "ggml-small.bin",
        repo: "ggerganov/whisper.cpp",
        revision: WHISPER_REV,
        size: 487_601_967,
        sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
        license: "MIT",
        recommended: false,
    },
    ModelInfo {
        id: "whisper-base",
        kind: Kind::Speech,
        name: "Whisper Base",
        description: "Smallest; for tests and very old hardware.",
        file: "ggml-base.bin",
        repo: "ggerganov/whisper.cpp",
        revision: WHISPER_REV,
        size: 147_951_465,
        sha256: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
        license: "MIT",
        recommended: false,
    },
    ModelInfo {
        id: "qwen2.5-1.5b",
        kind: Kind::Language,
        name: "Qwen2.5 1.5B Instruct (Q4_K_M)",
        description: "Fast clean-up for older Macs; weaker with self-corrections.",
        file: "qwen2.5-1.5b-instruct-q4_k_m.gguf",
        repo: "Qwen/Qwen2.5-1.5B-Instruct-GGUF",
        revision: "91cad51170dc346986eccefdc2dd33a9da36ead9",
        size: 1_117_320_736,
        sha256: "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e",
        license: "Apache-2.0",
        recommended: false,
    },
    ModelInfo {
        id: "qwen3-4b",
        kind: Kind::Language,
        name: "Qwen3 4B (Q4_K_M)",
        description: "Reliable clean-up, self-corrections and command mode (recommended).",
        file: "Qwen3-4B-Q4_K_M.gguf",
        repo: "Qwen/Qwen3-4B-GGUF",
        revision: "bc640142c66e1fdd12af0bd68f40445458f3869b",
        size: 2_497_280_256,
        sha256: "7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5",
        license: "Apache-2.0",
        recommended: true,
    },
    ModelInfo {
        id: "silero-vad-v5",
        kind: Kind::Vad,
        name: "Silero VAD v5.1.2",
        description: "Detects speech so silence is not transcribed.",
        file: "ggml-silero-v5.1.2.bin",
        repo: "ggml-org/whisper-vad",
        revision: "9ffd54a1e1ee413ddf265af9913beaf518d1639b",
        size: 885_098,
        sha256: "29940d98d42b91fbd05ce489f3ecf7c72f0a42f027e4875919a28fb4c04ea2cf",
        license: "MIT",
        recommended: true,
    },
];

pub fn find(id: &str) -> Result<&'static ModelInfo> {
    MODELS
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| anyhow!("unknown model {id}"))
}

pub fn path(m: &ModelInfo) -> Result<PathBuf> {
    Ok(paths::models_dir()?.join(m.file))
}

pub fn installed(m: &ModelInfo) -> bool {
    path(m).is_ok_and(|p| p.metadata().is_ok_and(|md| md.len() == m.size))
}

impl ModelInfo {
    pub fn url(&self) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repo, self.revision, self.file
        )
    }
}

/// Downloads over HTTPS into a `.part` file, hashing while writing. The file
/// is renamed into place only when size and SHA-256 match. `cancel` aborts.
pub fn download(
    m: &ModelInfo,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<PathBuf> {
    let dest = path(m)?;
    if installed(m) {
        return Ok(dest);
    }
    paths::ensure_home()?;
    let dir = paths::models_dir()?;
    fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!("{}.part", m.file));
    let result = (|| -> Result<()> {
        let url = m.url();
        let mut resp = ureq::get(&url)
            .call()
            .with_context(|| format!("download {}", m.file))?;
        let mut reader = resp.body_mut().with_config().limit(m.size + 1).reader();
        let mut out = File::create(&tmp)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 1 << 20];
        let mut done = 0u64;
        loop {
            if cancel.load(Ordering::Relaxed) {
                bail!("cancelled");
            }
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            done += n as u64;
            progress(done, m.size);
        }
        out.sync_all()?;
        let digest = hex::encode(hasher.finalize());
        if done != m.size || digest != m.sha256 {
            bail!(
                "{} failed verification (size {done}, sha256 {digest})",
                m.file
            );
        }
        Ok(())
    })();
    match result {
        Ok(()) => {
            fs::rename(&tmp, &dest)?;
            Ok(dest)
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// Re-hashes an installed file (used by `doctor` and after imports).
pub fn verify(m: &ModelInfo) -> Result<bool> {
    let mut f = File::open(path(m)?)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()) == m.sha256)
}

pub fn remove(m: &ModelInfo) -> Result<()> {
    match fs::remove_file(path(m)?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_is_consistent() {
        let mut ids = std::collections::HashSet::new();
        for m in MODELS {
            assert!(ids.insert(m.id), "duplicate id {}", m.id);
            assert_eq!(m.sha256.len(), 64);
            assert_eq!(m.revision.len(), 40, "revision must be a pinned commit");
            assert!(m.url().starts_with("https://huggingface.co/"));
        }
        assert_eq!(find(DEFAULT_SPEECH).unwrap().kind, Kind::Speech);
        assert_eq!(find(DEFAULT_LLM).unwrap().kind, Kind::Language);
        assert_eq!(find(VAD).unwrap().kind, Kind::Vad);
    }
}
