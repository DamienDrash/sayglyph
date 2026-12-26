//! Model catalogue. Every file has a pinned source revision, size and
//! SHA-256; a download is only moved into place after both match. A model of
//! several files (Parakeet: encoder, decoder, joiner, tokens) lives in a
//! folder of its own; each of its files is pinned and checked the same way,
//! and the folder is moved into place only when all of them match.
//!
//! Before a model is loaded, [`verified_path`] checks its SHA-256 again,
//! unless the file is unchanged since it was last verified. "Unchanged"
//! means the same size, modification time, change time and file identity
//! (inode and device; on Windows creation and write time), recorded in
//! `model-verification.json` next to the settings. Each record carries an
//! HMAC keyed from the database key (system credential store), so a program
//! that can write the data folder but cannot read the credential store
//! cannot vouch for a file it swapped.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, anyhow, bail};
use hmac::{KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::paths;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Speech,
    Language,
    Vad,
}

/// What runs a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    /// whisper.cpp: speech models.
    Whisper,
    /// NVIDIA Parakeet through sherpa-onnx (ONNX Runtime): speech models,
    /// only in builds with the `parakeet` feature ([`crate::stt::PARAKEET_BUILD`]).
    Parakeet,
    /// llama.cpp in the model host: clean-up models.
    LlamaCpp,
    /// Silero voice activity detection inside whisper.cpp.
    SileroVad,
}

/// One file of a model that consists of several (see [`ModelInfo::parts`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Part {
    pub file: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ModelInfo {
    pub id: &'static str,
    pub kind: Kind,
    pub engine: Engine,
    pub name: &'static str,
    pub description: &'static str,
    /// The file, or for a model of several files the folder that holds them.
    pub file: &'static str,
    pub repo: &'static str,
    pub revision: &'static str,
    /// Bytes; for a model of several files the sum of their sizes.
    pub size: u64,
    /// SHA-256 of the file. For a model of several files: of its manifest,
    /// the lines `<sha256>  <file>\n` of every part in catalogue order (the
    /// format of `sha256sum`), so one value still names the exact content.
    pub sha256: &'static str,
    pub license: &'static str,
    /// For a build that decides about the GPU at run time, see
    /// [`ModelInfo::for_device`].
    pub recommended: bool,
    /// Recognition languages (ISO 639-1) of a speech model that does not
    /// cover all of [`crate::lang::LANGUAGES`]; empty: all of them.
    pub languages: &'static [&'static str],
    /// The files of a model that consists of several, in the folder
    /// [`ModelInfo::file`]; empty for a single file.
    pub parts: &'static [Part],
    /// A byte-identical copy on ModelScope (modelscope.cn), for networks
    /// that cannot reach Hugging Face; `None` when there is none. Its files
    /// have the same names, sizes and SHA-256 as above: a copy only changes
    /// where the bytes come from, never which bytes are accepted. See
    /// docs/research/2026-12-07-china-model-mirror.md.
    pub modelscope: Option<Mirror>,
}

/// A repository on another host with the same files as the catalogue entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Mirror {
    pub repo: &'static str,
    /// A pinned commit of that repository.
    pub revision: &'static str,
}

/// The speech model of a new installation with a GPU.
pub const SPEECH_GPU: &str = "whisper-large-v3-turbo-q5";
/// And on the processor alone, where Large v3 Turbo takes 10–20 s for 10 s
/// of speech; Small (Q5) is about ten times faster. See
/// docs/research/2026-12-02-latency.md.
pub const SPEECH_CPU: &str = "whisper-small-q5";

/// The speech model of a new installation, with or without a GPU.
pub fn default_speech(gpu: bool) -> &'static str {
    if gpu { SPEECH_GPU } else { SPEECH_CPU }
}

pub const DEFAULT_LLM: &str = "qwen3-4b";
pub const VAD: &str = "silero-vad-v5";
/// The Parakeet model (see [`Engine::Parakeet`]).
pub const PARAKEET: &str = "parakeet-tdt-0.6b-v3-int8";

/// The 25 languages of Parakeet TDT 0.6B v3 (NVIDIA's model card).
pub const PARAKEET_LANGUAGES: &[&str] = &[
    "bg", "cs", "da", "de", "el", "en", "es", "et", "fi", "fr", "hr", "hu", "it", "lt", "lv", "mt",
    "nl", "pl", "pt", "ro", "ru", "sk", "sl", "sv", "uk",
];

const WHISPER_REV: &str = "5359861c739e955e79d9a303bcbc70fb988958b1";

/// ModelScope has no repository of the whisper.cpp project itself; this is a
/// complete copy of ggerganov/whisper.cpp made by a ModelScope user. The
/// pinned SHA-256 keeps it safe; if it goes away, the Whisper models are
/// only on Hugging Face and an organisation's own mirror.
const WHISPER_MODELSCOPE: Mirror = Mirror {
    repo: "viggocx/whisper.cpp",
    revision: "4793de03c4717891b57b933711203498b13f5110",
};

pub const MODELS: &[ModelInfo] = &[
    ModelInfo {
        id: "whisper-large-v3-turbo-q5",
        kind: Kind::Speech,
        engine: Engine::Whisper,
        name: "Whisper Large v3 Turbo (Q5)",
        description: "Best balance of accuracy and speed; 99 languages.",
        file: "ggml-large-v3-turbo-q5_0.bin",
        repo: "ggerganov/whisper.cpp",
        revision: WHISPER_REV,
        size: 574_041_195,
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        license: "MIT",
        recommended: crate::gpu::BUILT_IN,
        languages: &[],
        parts: &[],
        modelscope: Some(WHISPER_MODELSCOPE),
    },
    ModelInfo {
        id: "whisper-large-v3-turbo",
        kind: Kind::Speech,
        engine: Engine::Whisper,
        name: "Whisper Large v3 Turbo",
        description: "Full precision; slightly more accurate, three times the size.",
        file: "ggml-large-v3-turbo.bin",
        repo: "ggerganov/whisper.cpp",
        revision: WHISPER_REV,
        size: 1_624_555_275,
        sha256: "1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69",
        license: "MIT",
        recommended: false,
        languages: &[],
        parts: &[],
        modelscope: Some(WHISPER_MODELSCOPE),
    },
    ModelInfo {
        id: "whisper-small-q5",
        kind: Kind::Speech,
        engine: Engine::Whisper,
        name: "Whisper Small (Q5)",
        description: "Fast without a graphics card (Windows, Linux); less accurate with names and rare words.",
        file: "ggml-small-q5_1.bin",
        repo: "ggerganov/whisper.cpp",
        revision: WHISPER_REV,
        size: 190_085_487,
        sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
        license: "MIT",
        recommended: !crate::gpu::BUILT_IN,
        languages: &[],
        parts: &[],
        modelscope: Some(WHISPER_MODELSCOPE),
    },
    ModelInfo {
        id: "whisper-base-q5",
        kind: Kind::Speech,
        engine: Engine::Whisper,
        name: "Whisper Base (Q5)",
        description: "Fastest on older processors; noticeably less accurate.",
        file: "ggml-base-q5_1.bin",
        repo: "ggerganov/whisper.cpp",
        revision: WHISPER_REV,
        size: 59_707_625,
        sha256: "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898",
        license: "MIT",
        recommended: false,
        languages: &[],
        parts: &[],
        modelscope: Some(WHISPER_MODELSCOPE),
    },
    ModelInfo {
        id: "whisper-small",
        kind: Kind::Speech,
        engine: Engine::Whisper,
        name: "Whisper Small",
        description: "Faster on older Macs; less accurate with names and accents.",
        file: "ggml-small.bin",
        repo: "ggerganov/whisper.cpp",
        revision: WHISPER_REV,
        size: 487_601_967,
        sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
        license: "MIT",
        recommended: false,
        languages: &[],
        parts: &[],
        modelscope: Some(WHISPER_MODELSCOPE),
    },
    ModelInfo {
        id: "whisper-base",
        kind: Kind::Speech,
        engine: Engine::Whisper,
        name: "Whisper Base",
        description: "Smallest; for tests and very old hardware.",
        file: "ggml-base.bin",
        repo: "ggerganov/whisper.cpp",
        revision: WHISPER_REV,
        size: 147_951_465,
        sha256: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
        license: "MIT",
        recommended: false,
        languages: &[],
        parts: &[],
        modelscope: Some(WHISPER_MODELSCOPE),
    },
    ModelInfo {
        id: "parakeet-tdt-0.6b-v3-int8",
        kind: Kind::Speech,
        engine: Engine::Parakeet,
        name: "Parakeet TDT 0.6B v3 (int8)",
        description: "Fastest without a graphics card; 25 European languages. Other languages use a Whisper model.",
        file: "parakeet-tdt-0.6b-v3-int8",
        repo: "csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8",
        revision: "ed5d745623472f97cfc2e6c2916ee248798fc5a8",
        size: 670_576_784,
        sha256: "bb1d06a895b197cd69f0790ddb458a43c48200639d9ff72d39cde203058df1c8",
        license: "CC-BY-4.0",
        recommended: false,
        languages: PARAKEET_LANGUAGES,
        parts: &[
            Part {
                file: "encoder.int8.onnx",
                size: 652_282_294,
                sha256: "1afbe69c1ffdabee94755f42e4daf1d93549131a3da11356bda84fcef0f2c479",
            },
            Part {
                file: "decoder.int8.onnx",
                size: 11_845_274,
                sha256: "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5",
            },
            Part {
                file: "joiner.int8.onnx",
                size: 6_355_277,
                sha256: "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98",
            },
            Part {
                file: "tokens.txt",
                size: 93_939,
                sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
            },
        ],
        modelscope: None,
    },
    ModelInfo {
        id: "qwen2.5-1.5b",
        kind: Kind::Language,
        engine: Engine::LlamaCpp,
        name: "Qwen2.5 1.5B Instruct (Q4_K_M)",
        description: "Fast clean-up for older Macs; weaker with self-corrections.",
        file: "qwen2.5-1.5b-instruct-q4_k_m.gguf",
        repo: "Qwen/Qwen2.5-1.5B-Instruct-GGUF",
        revision: "91cad51170dc346986eccefdc2dd33a9da36ead9",
        size: 1_117_320_736,
        sha256: "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e",
        license: "Apache-2.0",
        recommended: false,
        languages: &[],
        parts: &[],
        modelscope: Some(Mirror {
            repo: "Qwen/Qwen2.5-1.5B-Instruct-GGUF",
            revision: "e8b19c78f775ccbcf6df15ceace6bb5276f09765",
        }),
    },
    ModelInfo {
        id: "qwen3-4b",
        kind: Kind::Language,
        engine: Engine::LlamaCpp,
        name: "Qwen3 4B (Q4_K_M)",
        description: "Reliable clean-up, self-corrections and command mode (recommended).",
        file: "Qwen3-4B-Q4_K_M.gguf",
        repo: "Qwen/Qwen3-4B-GGUF",
        revision: "bc640142c66e1fdd12af0bd68f40445458f3869b",
        size: 2_497_280_256,
        sha256: "7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5",
        license: "Apache-2.0",
        recommended: true,
        languages: &[],
        parts: &[],
        modelscope: Some(Mirror {
            repo: "Qwen/Qwen3-4B-GGUF",
            revision: "8cca206c792af04f8d452368bd30b43ec18007f1",
        }),
    },
    ModelInfo {
        id: "silero-vad-v5",
        kind: Kind::Vad,
        engine: Engine::SileroVad,
        name: "Silero VAD v5.1.2",
        description: "Detects speech so silence is not transcribed.",
        file: "ggml-silero-v5.1.2.bin",
        repo: "ggml-org/whisper-vad",
        revision: "9ffd54a1e1ee413ddf265af9913beaf518d1639b",
        size: 885_098,
        sha256: "29940d98d42b91fbd05ce489f3ecf7c72f0a42f027e4875919a28fb4c04ea2cf",
        license: "MIT",
        recommended: true,
        languages: &[],
        parts: &[],
        modelscope: Some(Mirror {
            repo: "ggml-org/whisper-vad",
            revision: "5b021bba178e741a98e4cfed06476d13117adcfb",
        }),
    },
];

pub fn find(id: &str) -> Result<&'static ModelInfo> {
    MODELS
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| anyhow!("unknown model {id}"))
}

/// Where the model is: its file, or the folder of a model of several files.
pub fn path(m: &ModelInfo) -> Result<PathBuf> {
    Ok(paths::models_dir()?.join(m.file))
}

/// Every file of the model with the size and hash it must have.
pub fn installed(m: &ModelInfo) -> bool {
    path(m).is_ok_and(|p| {
        m.files().iter().all(|f| {
            fs::metadata(local(m, &p, f)).is_ok_and(|md| md.is_file() && md.len() == f.size)
        })
    })
}

/// The download source a person or an organisation chose (settings key
/// `model_source`, policy key `ModelSource`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ModelSource {
    /// huggingface.co, where the publishers put the models.
    #[default]
    #[serde(rename = "huggingface")]
    HuggingFace,
    /// modelscope.cn: reachable from mainland China, where Hugging Face
    /// usually is not. Only models with a [`ModelInfo::modelscope`] copy.
    #[serde(rename = "modelscope")]
    ModelScope,
    /// An organisation's own mirror ([`check_mirror_url`]) with the layout
    /// of Hugging Face: `<base>/<repo>/resolve/<revision>/<file>`.
    #[serde(rename = "custom")]
    Custom,
}

impl ModelSource {
    pub const ALL: [ModelSource; 3] = [Self::HuggingFace, Self::ModelScope, Self::Custom];

    /// The name in the settings file, the policy and on the command line.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HuggingFace => "huggingface",
            Self::ModelScope => "modelscope",
            Self::Custom => "custom",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.as_str() == s)
    }
}

/// Where [`download`] fetches the files, resolved and checked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Source {
    #[default]
    HuggingFace,
    ModelScope,
    /// The base URL of a mirror, checked by [`check_mirror_url`], without a
    /// trailing `/`.
    Mirror(String),
}

/// The longest mirror URL accepted.
const MAX_MIRROR_URL: usize = 2048;

/// Checks the base URL of an organisation's model mirror and returns it
/// without a trailing `/`. It must be `https://` with a host, and must not
/// carry credentials (`user@`), a query or a fragment, or white space. Test
/// builds ([`crate::TEST_HOOKS`]) also accept `http://` on this computer
/// (127.0.0.1, localhost, [::1]) for the local download tests; a release
/// build accepts HTTPS only.
///
/// The reasons never quote the URL: they may go to the audit log.
pub fn check_mirror_url(url: &str) -> Result<String> {
    let url = url.trim();
    if url.is_empty() {
        bail!("the mirror address is empty");
    }
    if url.len() > MAX_MIRROR_URL {
        bail!("the mirror address is longer than {MAX_MIRROR_URL} characters");
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        bail!("the mirror address contains spaces or control characters");
    }
    if url.contains(['?', '#', '\\']) {
        bail!("the mirror address must not contain a query (?), a fragment (#) or a backslash");
    }
    let (rest, plain_http) = if let Some(r) = url.strip_prefix("https://") {
        (r, false)
    } else if let Some(r) = url.strip_prefix("http://") {
        (r, true)
    } else {
        bail!("the mirror address must start with https://");
    };
    let authority = rest.split('/').next().unwrap_or_default();
    if authority.contains('@') {
        bail!("the mirror address must not contain credentials");
    }
    let host = if let Some(v6) = authority.strip_prefix('[') {
        v6.split(']').next().unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or_default()
    };
    if host.is_empty() {
        bail!("the mirror address has no host");
    }
    if plain_http && !(crate::TEST_HOOKS && matches!(host, "127.0.0.1" | "localhost" | "::1")) {
        bail!("the mirror address must start with https:// (plain http is not accepted)");
    }
    Ok(url.trim_end_matches('/').to_string())
}

impl Source {
    /// The source for a choice and, for [`ModelSource::Custom`], its URL.
    pub fn new(kind: ModelSource, mirror_url: Option<&str>) -> Result<Self> {
        Ok(match kind {
            ModelSource::HuggingFace => Self::HuggingFace,
            ModelSource::ModelScope => Self::ModelScope,
            ModelSource::Custom => match mirror_url {
                Some(u) => Self::Mirror(check_mirror_url(u)?),
                None => bail!("the custom download source needs a mirror address (https://…)"),
            },
        })
    }

    /// The source the (effective) settings choose.
    pub fn from_settings(s: &crate::settings::Settings) -> Result<Self> {
        Self::new(s.model_source, s.model_mirror_url.as_deref())
    }

    pub fn kind(&self) -> ModelSource {
        match self {
            Self::HuggingFace => ModelSource::HuggingFace,
            Self::ModelScope => ModelSource::ModelScope,
            Self::Mirror(_) => ModelSource::Custom,
        }
    }

    /// The host that is contacted first (downloads may be redirected to the
    /// host's own content network, over HTTPS).
    pub fn host(&self) -> &str {
        match self {
            Self::HuggingFace => "huggingface.co",
            Self::ModelScope => "modelscope.cn",
            Self::Mirror(base) => {
                let rest = base.split_once("://").map_or(base.as_str(), |(_, r)| r);
                rest.split('/').next().unwrap_or(rest)
            }
        }
    }

    /// Whether `m` can be downloaded from here. A mirror is expected to
    /// hold the whole catalogue.
    pub fn has(&self, m: &ModelInfo) -> bool {
        !matches!(self, Self::ModelScope) || m.modelscope.is_some()
    }

    /// The URL of one file of `m`; `None` when this source has no copy.
    pub fn file_url(&self, m: &ModelInfo, file: &str) -> Option<String> {
        Some(match self {
            Self::HuggingFace => format!(
                "https://huggingface.co/{}/resolve/{}/{file}",
                m.repo, m.revision
            ),
            Self::ModelScope => {
                let ms = m.modelscope?;
                format!(
                    "https://modelscope.cn/models/{}/resolve/{}/{file}",
                    ms.repo, ms.revision
                )
            }
            Self::Mirror(base) => format!("{base}/{}/resolve/{}/{file}", m.repo, m.revision),
        })
    }

    /// What to try when this source cannot be reached, for error messages.
    fn advice(&self, locked: bool) -> String {
        if locked {
            return "The download source is set by your organisation; ask your administrator."
                .into();
        }
        match self {
            Self::HuggingFace => "If huggingface.co cannot be reached from your network (it usually cannot from mainland China), switch the download source to ModelScope: Settings → Models, or `sayglyph models download --source modelscope <id>`.".into(),
            Self::ModelScope => "If modelscope.cn cannot be reached from your network, switch the download source to Hugging Face: Settings → Models, or `sayglyph models download --source huggingface <id>`.".into(),
            Self::Mirror(_) => "Check the mirror address, or switch the download source to Hugging Face or ModelScope: Settings → Models, or `sayglyph models download --source <huggingface|modelscope> <id>`.".into(),
        }
    }
}

impl ModelInfo {
    /// The entry with `recommended` as it applies on this computer: which
    /// speech model depends on whether there is a GPU.
    pub fn for_device(&self) -> Self {
        self.for_gpu(crate::gpu::available())
    }

    fn for_gpu(&self, gpu: bool) -> Self {
        Self {
            recommended: match self.kind {
                Kind::Speech => self.id == default_speech(gpu),
                _ => self.recommended,
            },
            ..*self
        }
    }

    /// Where the file comes from; for a model of several files, the
    /// pinned revision of its repository.
    pub fn url(&self) -> String {
        if self.parts.is_empty() {
            self.part_url(self.file)
        } else {
            format!(
                "https://huggingface.co/{}/tree/{}",
                self.repo, self.revision
            )
        }
    }

    fn part_url(&self, file: &str) -> String {
        Source::HuggingFace.file_url(self, file).unwrap_or_default()
    }

    /// The files to download and check: the model's file, or its parts.
    pub fn files(&self) -> Vec<Part> {
        if self.parts.is_empty() {
            vec![Part {
                file: self.file,
                size: self.size,
                sha256: self.sha256,
            }]
        } else {
            self.parts.to_vec()
        }
    }

    /// Whether this speech model recognises `code` (ISO 639-1).
    pub fn supports_language(&self, code: &str) -> bool {
        self.languages.is_empty() || self.languages.contains(&code)
    }

    /// Whether this build can run the model.
    pub fn available(&self) -> bool {
        self.engine != Engine::Parakeet || crate::stt::PARAKEET_BUILD
    }
}

/// The path of one file of `m`, installed at `root` ([`path`]).
fn local(m: &ModelInfo, root: &Path, f: &Part) -> PathBuf {
    if m.parts.is_empty() {
        root.to_path_buf()
    } else {
        root.join(f.file)
    }
}

/// The name a file's record has in the verification cache: the file name,
/// or `<folder>/<file>` for a part.
fn cache_name(m: &ModelInfo, f: &Part) -> String {
    if m.parts.is_empty() {
        m.file.to_string()
    } else {
        format!("{}/{}", m.file, f.file)
    }
}

/// Where [`download`] fetches a file from `source`. Test builds
/// ([`crate::TEST_HOOKS`]) take `SAYGLYPH_MODEL_URL_BASE` + `/` + file name
/// instead for Hugging Face and ModelScope, so the download and its checks
/// run against a local server; a release build ignores the variable. A
/// mirror always gets its own URL. Size and SHA-256 are checked either way.
fn download_url(m: &ModelInfo, source: &Source, f: &Part) -> Option<String> {
    match crate::test_var("SAYGLYPH_MODEL_URL_BASE") {
        Some(base) if !matches!(source, Source::Mirror(_)) && source.has(m) => Some(format!(
            "{}/{}",
            base.to_string_lossy().trim_end_matches('/'),
            f.file
        )),
        _ => source.file_url(m, f.file),
    }
}

/// Downloads over HTTPS from `source` into a `.part` file (a `.part` folder
/// for a model of several files), hashing while writing. It is renamed into
/// place only when the size and SHA-256 of every file match: the source
/// decides only where the bytes come from, never which bytes are accepted.
/// `cancel` aborts. `progress` gets the bytes so far and [`ModelInfo::size`].
///
/// Refused before anything is fetched: an organisation policy that cannot
/// be used, one that switches downloads off or sets another source, and a
/// model that `source` has no copy of.
pub fn download(
    m: &ModelInfo,
    source: &Source,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<PathBuf> {
    let dest = path(m)?;
    if installed(m) {
        return Ok(dest);
    }
    // Fail closed, whoever calls: an organisation policy that is installed
    // but cannot be used blocks every download.
    let policy = crate::policy::Policy::load()?;
    policy.check_download(source)?;
    if !source.has(m) {
        bail!(
            "{} has no copy on {}; download it from Hugging Face or your organisation's mirror",
            m.id,
            source.host()
        );
    }
    let locked = policy.forced_source().is_some();
    paths::ensure_home()?;
    let dir = paths::models_dir()?;
    fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!("{}.part", m.file));
    let folder = !m.parts.is_empty();
    let result = (|| -> Result<()> {
        if folder {
            remove_any(&tmp)?;
            fs::create_dir(&tmp)?;
        }
        let mut before = 0u64;
        for f in m.files() {
            let out = if folder {
                tmp.join(f.file)
            } else {
                tmp.clone()
            };
            fetch(m, source, locked, &f, &out, cancel, |done| {
                progress(before + done, m.size)
            })?;
            before += f.size;
        }
        Ok(())
    })();
    match result {
        Ok(()) => {
            if folder {
                // An incomplete folder of an earlier version or a failed
                // removal is replaced as a whole.
                remove_any(&dest)?;
            }
            fs::rename(&tmp, &dest)?;
            // Hashed while downloading: the first load needs no second pass.
            for f in m.files() {
                remember_verified(m, &f, &local(m, &dest, &f));
            }
            Ok(dest)
        }
        Err(e) => {
            let _ = remove_any(&tmp);
            Err(e)
        }
    }
}

/// Fetches one file into `out`; fails unless size and SHA-256 match. A
/// request to an `https://` URL follows redirects to `https://` only.
fn fetch(
    m: &ModelInfo,
    source: &Source,
    locked: bool,
    f: &Part,
    out: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<()> {
    let url = download_url(m, source, f)
        .ok_or_else(|| anyhow!("{} has no copy on {}", m.id, source.host()))?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(url.starts_with("https://"))
        .build()
        .into();
    let mut resp = agent.get(&url).call().map_err(|e| {
        anyhow!(
            "download {} from {}: {e}. {}",
            f.file,
            source.host(),
            source.advice(locked)
        )
    })?;
    let mut reader = resp.body_mut().with_config().limit(f.size + 1).reader();
    let mut file = File::create(out)?;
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
        file.write_all(&buf[..n])?;
        done += n as u64;
        progress(done);
    }
    file.sync_all()?;
    let digest = hex::encode(hasher.finalize());
    if done != f.size || digest != f.sha256 {
        bail!(
            "{} failed verification (size {done}, sha256 {digest})",
            f.file
        );
    }
    Ok(())
}

/// Removes a file, a symbolic link or a folder; nothing there is no error.
fn remove_any(p: &Path) -> Result<()> {
    let r = match fs::symlink_metadata(p) {
        Ok(md) if md.is_dir() => fs::remove_dir_all(p),
        Ok(_) => fs::remove_file(p),
        Err(e) => Err(e),
    };
    match r {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// SHA-256 of a file, as lower-case hex.
fn sha256_file(path: &Path) -> Result<String> {
    let mut f = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// SHA-256 of the manifest of `parts` ([`ModelInfo::sha256`]).
pub fn manifest_sha256(parts: &[Part]) -> String {
    let mut hasher = Sha256::new();
    for p in parts {
        hasher.update(format!("{}  {}\n", p.sha256, p.file).as_bytes());
    }
    hex::encode(hasher.finalize())
}

/// Re-hashes every file of an installed model (used by `doctor` and after
/// imports). A match is remembered, so the next load needs no second pass.
pub fn verify(m: &ModelInfo) -> Result<bool> {
    let root = path(m)?;
    let mut ok = true;
    for f in m.files() {
        let p = local(m, &root, &f);
        if fs::metadata(&p).is_ok_and(|md| md.is_file()) && sha256_file(&p)? == f.sha256 {
            remember_verified(m, &f, &p);
        } else {
            ok = false;
        }
    }
    if !ok {
        forget_verified(m);
    }
    Ok(ok)
}

/// The path of an installed model whose content is the catalogue's (the
/// folder, for a model of several files). Hashes each file unless it is
/// unchanged since its last verification; call it right before loading a
/// model. Fails if a file is missing, has the wrong size or the wrong SHA-256.
pub fn verified_path(m: &ModelInfo) -> Result<PathBuf> {
    let root = path(m)?;
    let key = cache_key();
    for f in m.files() {
        let p = local(m, &root, &f);
        let md = fs::metadata(&p)
            .ok()
            .filter(fs::Metadata::is_file)
            .ok_or_else(|| anyhow!("model {} is not installed", m.id))?;
        if md.len() != f.size {
            bail!("model {} has the wrong size; download it again", m.id);
        }
        let name = cache_name(m, &f);
        let fp = Fingerprint::of(&md);
        if let Some(key) = &key
            && with_cache(|c| c.vouches(key, &name, f.sha256, &fp))
        {
            continue;
        }
        let started = std::time::Instant::now();
        let digest = sha256_file(&p)?;
        log::info!("verified {name} in {} ms", started.elapsed().as_millis());
        if digest != f.sha256 {
            forget_verified(m);
            bail!(
                "model {} failed verification: its SHA-256 is not the catalogue's; remove it and download it again",
                m.id
            );
        }
        if let Some(key) = &key {
            with_cache(|c| c.record(key, &name, f.sha256, fp));
        }
    }
    Ok(root)
}

/// What changes when a file's content can have changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fingerprint {
    len: u64,
    modified_ns: i128,
    /// Unix: inode change time (cannot be set by programs); Windows:
    /// creation time.
    changed_ns: i128,
    /// Unix: device and inode; Windows: 0.
    dev: u64,
    ino: u64,
}

impl Fingerprint {
    fn of(md: &fs::Metadata) -> Self {
        let modified_ns = md
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(-1, |d| d.as_nanos() as i128);
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            Self {
                len: md.len(),
                modified_ns,
                changed_ns: i128::from(md.ctime()) * 1_000_000_000 + i128::from(md.ctime_nsec()),
                dev: md.dev(),
                ino: md.ino(),
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            Self {
                len: md.len(),
                modified_ns,
                changed_ns: i128::from(md.creation_time()),
                dev: 0,
                ino: 0,
            }
        }
        #[cfg(not(any(unix, windows)))]
        {
            Self {
                len: md.len(),
                modified_ns,
                changed_ns: -1,
                dev: 0,
                ino: 0,
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    sha256: String,
    fingerprint: Fingerprint,
    /// HMAC-SHA256 over file name, hash and fingerprint, hex.
    mac: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Cache {
    /// By model file name.
    models: BTreeMap<String, Entry>,
}

type HmacSha256 = hmac::Hmac<Sha256>;

fn entry_mac(key: &[u8; 32], file: &str, sha256: &str, fp: &Fingerprint) -> String {
    let mut mac = <HmacSha256 as KeyInit>::new_from_slice(key).expect("any key length");
    let msg = format!(
        "sayglyph-model-v1\0{file}\0{sha256}\0{}\0{}\0{}\0{}\0{}",
        fp.len, fp.modified_ns, fp.changed_ns, fp.dev, fp.ino
    );
    mac.update(msg.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

impl Cache {
    /// The file `name` was verified with this exact fingerprint, and the
    /// record is authentic and for the catalogue's hash.
    fn vouches(&self, key: &[u8; 32], name: &str, sha256: &str, fp: &Fingerprint) -> bool {
        let Some(e) = self.models.get(name) else {
            return false;
        };
        if e.sha256 != sha256 || e.fingerprint != *fp {
            return false;
        }
        let expected = entry_mac(key, name, sha256, fp);
        // Constant time is not needed against a local file, but costs nothing.
        expected.len() == e.mac.len()
            && expected
                .bytes()
                .zip(e.mac.bytes())
                .fold(0u8, |acc, (a, b)| acc | (a ^ b))
                == 0
    }

    fn record(&mut self, key: &[u8; 32], name: &str, sha256: &str, fp: Fingerprint) {
        let mac = entry_mac(key, name, sha256, &fp);
        self.models.insert(
            name.to_string(),
            Entry {
                sha256: sha256.to_string(),
                fingerprint: fp,
                mac,
            },
        );
    }
}

fn cache_file() -> Result<PathBuf> {
    Ok(paths::home()?.join("model-verification.json"))
}

/// Serialises reading and writing the cache file within this process; a
/// lost update between two processes only costs one more hash.
static CACHE_LOCK: Mutex<()> = Mutex::new(());

fn with_cache<T>(f: impl FnOnce(&mut Cache) -> T) -> T {
    let _guard = CACHE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let file = cache_file().ok();
    let mut cache: Cache = file
        .as_ref()
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let before = serde_json::to_vec(&cache).unwrap_or_default();
    let out = f(&mut cache);
    let after = serde_json::to_vec(&cache).unwrap_or_default();
    if before != after
        && let Some(p) = file
        && let Err(e) = write_private(&p, &after)
    {
        log::warn!("model verification cache: {e:#}");
    }
    out
}

/// Writes `bytes` to `path` through a temporary file (owner-only on Unix).
fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    paths::ensure_home()?;
    let tmp = path.with_extension("json.tmp");
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    fs::rename(&tmp, path)?;
    Ok(())
}

/// The MAC key, derived from the database key so it lives in the system
/// credential store too. `None` when that store is not available: every
/// load then hashes the file.
fn cache_key() -> Option<[u8; 32]> {
    static KEY: Mutex<Option<[u8; 32]>> = Mutex::new(None);
    let mut guard = KEY.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        match crate::secrets::database_key() {
            Ok(db) => {
                let mut mac = <HmacSha256 as KeyInit>::new_from_slice(&db).expect("any key length");
                mac.update(b"sayglyph model verification key v1");
                *guard = Some(mac.finalize().into_bytes().into());
            }
            Err(e) => log::warn!("model verification cache off: {e:#}"),
        }
    }
    *guard
}

fn remember_verified(m: &ModelInfo, f: &Part, p: &Path) {
    if let (Some(key), Ok(md)) = (cache_key(), fs::metadata(p)) {
        with_cache(|c| c.record(&key, &cache_name(m, f), f.sha256, Fingerprint::of(&md)));
    }
}

fn forget_verified(m: &ModelInfo) {
    with_cache(|c| {
        for f in m.files() {
            c.models.remove(&cache_name(m, &f));
        }
    });
}

/// Removes the model's file or folder (and a download left behind).
pub fn remove(m: &ModelInfo) -> Result<()> {
    forget_verified(m);
    let p = path(m)?;
    if !m.parts.is_empty() {
        remove_any(&p.with_file_name(format!("{}.part", m.file)))?;
    }
    remove_any(&p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verification_cache_vouches_only_for_the_same_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("m.bin");
        fs::write(&p, b"model bytes").unwrap();
        let sha = sha256_file(&p).unwrap();
        let sha: &'static str = Box::leak(sha.into_boxed_str());
        let key = [7u8; 32];
        let fp = Fingerprint::of(&fs::metadata(&p).unwrap());
        let mut c = Cache::default();
        assert!(!c.vouches(&key, "m.bin", sha, &fp));
        c.record(&key, "m.bin", sha, fp.clone());
        assert!(c.vouches(&key, "m.bin", sha, &fp));
        // Another key (another user's or a forged record) does not vouch.
        assert!(!c.vouches(&[8u8; 32], "m.bin", sha, &fp));
        // A forged MAC does not either.
        let mut forged = Cache::default();
        forged.record(&key, "m.bin", sha, fp.clone());
        forged.models.get_mut("m.bin").unwrap().mac = "00".repeat(32);
        assert!(!forged.vouches(&key, "m.bin", sha, &fp));
        // The catalogue's hash changed (a new model revision): hash again.
        assert!(!c.vouches(&key, "m.bin", "ab", &fp));
        // Another file of a folder with the same hash does not either.
        assert!(!c.vouches(&key, "dir/m.bin", sha, &fp));
        // Rewritten in place (same size): the fingerprint differs.
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(&p, b"MODEL BYTES").unwrap();
        let fp2 = Fingerprint::of(&fs::metadata(&p).unwrap());
        assert_ne!(fp, fp2);
        assert!(!c.vouches(&key, "m.bin", sha, &fp2));
        // Replaced by another file (rename over it): another inode.
        let q = dir.path().join("other.bin");
        fs::write(&q, b"model bytes").unwrap();
        fs::rename(&q, &p).unwrap();
        let fp3 = Fingerprint::of(&fs::metadata(&p).unwrap());
        assert_ne!(fp, fp3);
        assert!(!c.vouches(&key, "m.bin", sha, &fp3));
        // The cache survives a round trip through JSON.
        let json = serde_json::to_vec(&c).unwrap();
        let back: Cache = serde_json::from_slice(&json).unwrap();
        assert!(back.vouches(&key, "m.bin", sha, &fp));
    }

    #[test]
    fn every_source_has_its_url() {
        let turbo = find("whisper-large-v3-turbo-q5").unwrap();
        let file = turbo.file;
        assert_eq!(
            Source::HuggingFace.file_url(turbo, file).unwrap(),
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin"
        );
        assert_eq!(
            Source::ModelScope.file_url(turbo, file).unwrap(),
            "https://modelscope.cn/models/viggocx/whisper.cpp/resolve/4793de03c4717891b57b933711203498b13f5110/ggml-large-v3-turbo-q5_0.bin"
        );
        let mirror =
            Source::new(ModelSource::Custom, Some("https://models.corp.example/hf/")).unwrap();
        assert_eq!(
            mirror.file_url(turbo, file).unwrap(),
            "https://models.corp.example/hf/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin"
        );
        assert_eq!(mirror.host(), "models.corp.example");
        assert_eq!(Source::ModelScope.host(), "modelscope.cn");
        let qwen = find(DEFAULT_LLM).unwrap();
        assert_eq!(
            Source::ModelScope.file_url(qwen, qwen.file).unwrap(),
            "https://modelscope.cn/models/Qwen/Qwen3-4B-GGUF/resolve/8cca206c792af04f8d452368bd30b43ec18007f1/Qwen3-4B-Q4_K_M.gguf"
        );
        // Parakeet: no byte-identical copy on ModelScope.
        let p = find(PARAKEET).unwrap();
        assert!(!Source::ModelScope.has(p));
        assert_eq!(Source::ModelScope.file_url(p, "tokens.txt"), None);
        assert!(Source::HuggingFace.has(p) && mirror.has(p));
        assert_eq!(
            mirror.file_url(p, "tokens.txt").unwrap(),
            "https://models.corp.example/hf/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/ed5d745623472f97cfc2e6c2916ee248798fc5a8/tokens.txt"
        );
        // Every other model of the catalogue has a copy.
        for m in MODELS.iter().filter(|m| m.id != PARAKEET) {
            assert!(Source::ModelScope.has(m), "{}", m.id);
        }
    }

    #[test]
    fn mirror_urls_must_be_https_without_credentials() {
        for ok in [
            "https://models.corp.example",
            "https://models.corp.example:8443/hf/",
            "https://[2001:db8::1]/mirror",
            " https://hf-mirror.com ",
        ] {
            check_mirror_url(ok).unwrap_or_else(|e| panic!("{ok}: {e}"));
        }
        assert_eq!(
            check_mirror_url("https://m.example/hf///").unwrap(),
            "https://m.example/hf"
        );
        for bad in [
            "",
            "http://models.corp.example",
            "ftp://models.corp.example",
            "models.corp.example",
            "https://",
            "https:///path",
            "https://user:pw@models.corp.example",
            "https://models.corp.example/?token=x",
            "https://models.corp.example/#x",
            "https://models corp.example",
            "https://models.corp.example\\x",
            "file:///etc/passwd",
        ] {
            let err = check_mirror_url(bad).expect_err(bad);
            // The reason never quotes the address.
            if bad.len() > 12 {
                assert!(!err.to_string().contains(bad), "{err}");
            }
        }
        assert!(check_mirror_url(&format!("https://m.example/{}", "a".repeat(3000))).is_err());
        // Plain http only on this computer and only in test builds.
        assert_eq!(
            check_mirror_url("http://127.0.0.1:8080").is_ok(),
            crate::TEST_HOOKS
        );
        assert!(Source::new(ModelSource::Custom, None).is_err());
    }

    #[test]
    fn source_names_round_trip() {
        for s in ModelSource::ALL {
            assert_eq!(ModelSource::parse(s.as_str()), Some(s));
            let json = serde_json::to_string(&s).unwrap();
            assert_eq!(json, format!("\"{}\"", s.as_str()));
            assert_eq!(serde_json::from_str::<ModelSource>(&json).unwrap(), s);
        }
        assert_eq!(ModelSource::parse("HuggingFace"), None);
        assert_eq!(ModelSource::default(), ModelSource::HuggingFace);
    }

    #[test]
    fn catalogue_is_consistent() {
        let mut ids = std::collections::HashSet::new();
        for m in MODELS {
            assert!(ids.insert(m.id), "duplicate id {}", m.id);
            assert_eq!(m.sha256.len(), 64);
            assert_eq!(m.revision.len(), 40, "revision must be a pinned commit");
            assert!(m.url().starts_with("https://huggingface.co/"));
            if let Some(ms) = m.modelscope {
                assert_eq!(ms.revision.len(), 40, "ModelScope revision of {}", m.id);
                assert!(ms.repo.split('/').count() == 2, "{}", ms.repo);
            }
            if m.parts.is_empty() {
                assert!(m.languages.is_empty() || m.kind == Kind::Speech);
            } else {
                // A folder: the size is the sum, the hash the manifest's.
                assert_eq!(m.size, m.parts.iter().map(|p| p.size).sum::<u64>());
                assert_eq!(m.sha256, manifest_sha256(m.parts), "{}", m.id);
                for p in m.parts {
                    assert_eq!(p.sha256.len(), 64);
                    assert!(!p.file.contains(['/', '\\']) && p.file != "..");
                }
            }
            for l in m.languages {
                assert!(crate::lang::is_known(l) || l.len() == 2, "{l}");
            }
            assert_eq!(
                m.engine == Engine::Whisper || m.engine == Engine::Parakeet,
                m.kind == Kind::Speech
            );
        }
        for gpu in [true, false] {
            let recommended = |k| {
                MODELS
                    .iter()
                    .map(|m| m.for_gpu(gpu))
                    .filter(|m| m.kind == k && m.recommended)
                    .map(|m| m.id)
                    .collect::<Vec<_>>()
            };
            assert_eq!(recommended(Kind::Speech), [default_speech(gpu)]);
            assert_eq!(recommended(Kind::Language), [DEFAULT_LLM]);
            let speech = find(default_speech(gpu)).unwrap();
            assert_eq!(speech.kind, Kind::Speech);
            assert!(speech.supports_language("zh"));
        }
        // The catalogue itself says what holds without asking the drivers.
        assert!(
            find(default_speech(crate::gpu::BUILT_IN))
                .unwrap()
                .recommended
        );
        assert_eq!(find(DEFAULT_LLM).unwrap().kind, Kind::Language);
        assert_eq!(find(VAD).unwrap().kind, Kind::Vad);
        let p = find(PARAKEET).unwrap();
        assert_eq!(p.engine, Engine::Parakeet);
        assert!(p.supports_language("de") && !p.supports_language("zh"));
        assert_eq!(p.available(), crate::stt::PARAKEET_BUILD);
        assert_eq!(p.files().len(), 4);
        assert_eq!(find(VAD).unwrap().files()[0].file, find(VAD).unwrap().file);
    }
}
