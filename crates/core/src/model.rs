//! Whisper model catalogue with pinned revision and SHA-256, downloaded once
//! into the user's Application Support folder.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;

use anyhow::{Context, Result, anyhow, bail};
use directories::ProjectDirs;
use sha2::{Digest, Sha256};

/// Commit of huggingface.co/ggerganov/whisper.cpp the hashes belong to.
const REVISION: &str = "5359861c739e955e79d9a303bcbc70fb988958b1";

#[derive(Debug, Clone, Copy)]
pub struct ModelInfo {
    pub id: &'static str,
    pub file: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

pub const MODELS: &[ModelInfo] = &[
    ModelInfo {
        id: "large-v3-turbo-q5",
        file: "ggml-large-v3-turbo-q5_0.bin",
        size: 574_041_195,
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
    },
    ModelInfo {
        id: "large-v3-turbo",
        file: "ggml-large-v3-turbo.bin",
        size: 1_624_555_275,
        sha256: "1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69",
    },
    ModelInfo {
        id: "small",
        file: "ggml-small.bin",
        size: 487_601_967,
        sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
    },
    ModelInfo {
        id: "base",
        file: "ggml-base.bin",
        size: 147_951_465,
        sha256: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
    },
];

pub const DEFAULT_MODEL: &str = "large-v3-turbo-q5";

pub fn find(id: &str) -> Result<&'static ModelInfo> {
    MODELS
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| anyhow!("unknown model {id}; known: {}", ids()))
}

pub fn ids() -> String {
    MODELS.iter().map(|m| m.id).collect::<Vec<_>>().join(", ")
}

pub fn models_dir() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("dev", "Sayglyph", "Sayglyph")
        .ok_or_else(|| anyhow!("no home directory"))?;
    Ok(dirs.data_dir().join("models"))
}

pub fn path(model: &ModelInfo) -> Result<PathBuf> {
    Ok(models_dir()?.join(model.file))
}

/// Downloads the model over HTTPS, verifies size and SHA-256, and only then
/// moves it into place. A wrong file never ends up at the final path.
pub fn download(model: &ModelInfo, mut progress: impl FnMut(u64, u64)) -> Result<PathBuf> {
    let dest = path(model)?;
    if dest.exists() {
        return Ok(dest);
    }
    let dir = models_dir()?;
    fs::create_dir_all(&dir)?;
    let url = format!(
        "https://huggingface.co/ggerganov/whisper.cpp/resolve/{REVISION}/{}",
        model.file
    );
    let tmp = dir.join(format!("{}.part", model.file));
    let mut resp = ureq::get(&url)
        .call()
        .with_context(|| format!("GET {url}"))?;
    let mut reader = resp.body_mut().with_config().limit(model.size + 1).reader();
    let mut out = File::create(&tmp)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n])?;
        done += n as u64;
        progress(done, model.size);
    }
    out.sync_all()?;
    let digest = hex(&hasher.finalize());
    if done != model.size || digest != model.sha256 {
        let _ = fs::remove_file(&tmp);
        bail!(
            "{} failed verification (size {done}, sha256 {digest})",
            model.file
        );
    }
    fs::rename(&tmp, &dest)?;
    Ok(dest)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
