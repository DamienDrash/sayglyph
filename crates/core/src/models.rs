//! Model catalogue. Every file has a pinned source revision, size and
//! SHA-256; a download is only moved into place after both match.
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

use anyhow::{Context, Result, anyhow, bail};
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

/// Builds that recognise speech on a GPU (see [`crate::stt::GPU_BUILD`]).
const GPU: bool = crate::stt::GPU_BUILD;

/// The speech model of a new installation. Large v3 Turbo with a GPU; on the
/// processor alone it takes 10–20 s for 10 s of speech, so CPU-only builds
/// (the released Windows and Linux builds) start with Small (Q5), about ten
/// times faster. See docs/research/2026-12-02-latency.md.
pub const DEFAULT_SPEECH: &str = if GPU {
    "whisper-large-v3-turbo-q5"
} else {
    "whisper-small-q5"
};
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
        recommended: GPU,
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
        id: "whisper-small-q5",
        kind: Kind::Speech,
        name: "Whisper Small (Q5)",
        description: "Fast without a graphics card (Windows, Linux); less accurate with names and rare words.",
        file: "ggml-small-q5_1.bin",
        repo: "ggerganov/whisper.cpp",
        revision: WHISPER_REV,
        size: 190_085_487,
        sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
        license: "MIT",
        recommended: !GPU,
    },
    ModelInfo {
        id: "whisper-base-q5",
        kind: Kind::Speech,
        name: "Whisper Base (Q5)",
        description: "Fastest on older processors; noticeably less accurate.",
        file: "ggml-base-q5_1.bin",
        repo: "ggerganov/whisper.cpp",
        revision: WHISPER_REV,
        size: 59_707_625,
        sha256: "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898",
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

/// Where [`download`] fetches a model: [`ModelInfo::url`]. Test builds
/// ([`crate::TEST_HOOKS`]) take `SAYGLYPH_MODEL_URL_BASE` + `/` + file name
/// instead, so the download and its checks run against a local server; a
/// release build ignores the variable. Size and SHA-256 are checked either way.
fn download_url(m: &ModelInfo) -> String {
    match crate::test_var("SAYGLYPH_MODEL_URL_BASE") {
        Some(base) => format!(
            "{}/{}",
            base.to_string_lossy().trim_end_matches('/'),
            m.file
        ),
        None => m.url(),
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
    // Fail closed, whoever calls: an organisation policy that is installed
    // but cannot be used blocks every download.
    crate::policy::Policy::load()?;
    paths::ensure_home()?;
    let dir = paths::models_dir()?;
    fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!("{}.part", m.file));
    let result = (|| -> Result<()> {
        let url = download_url(m);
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
            // Hashed while downloading: the first load needs no second pass.
            remember_verified(m, &dest);
            Ok(dest)
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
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

/// Re-hashes an installed file (used by `doctor` and after imports). A
/// match is remembered, so the next load needs no second pass.
pub fn verify(m: &ModelInfo) -> Result<bool> {
    let p = path(m)?;
    let ok = sha256_file(&p)? == m.sha256;
    if ok {
        remember_verified(m, &p);
    } else {
        forget_verified(m);
    }
    Ok(ok)
}

/// The path of an installed model whose content is the catalogue's file.
/// Hashes it unless it is unchanged since its last verification; call it
/// right before loading a model. Fails if the file is missing, has the
/// wrong size or the wrong SHA-256.
pub fn verified_path(m: &ModelInfo) -> Result<PathBuf> {
    let p = path(m)?;
    let md = fs::metadata(&p).with_context(|| format!("model {} is not installed", m.id))?;
    if md.len() != m.size {
        bail!("model {} has the wrong size; download it again", m.id);
    }
    let key = cache_key();
    let fp = Fingerprint::of(&md);
    if let Some(key) = &key
        && with_cache(|c| c.vouches(key, m, &fp))
    {
        return Ok(p);
    }
    let started = std::time::Instant::now();
    let digest = sha256_file(&p)?;
    log::info!(
        "verified {} in {} ms",
        m.file,
        started.elapsed().as_millis()
    );
    if digest != m.sha256 {
        forget_verified(m);
        bail!(
            "model {} failed verification: its SHA-256 is not the catalogue's; remove it and download it again",
            m.id
        );
    }
    if let Some(key) = &key {
        with_cache(|c| c.record(key, m, fp));
    }
    Ok(p)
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
    /// The file was verified with this exact fingerprint, and the record is
    /// authentic and for the catalogue's hash.
    fn vouches(&self, key: &[u8; 32], m: &ModelInfo, fp: &Fingerprint) -> bool {
        let Some(e) = self.models.get(m.file) else {
            return false;
        };
        if e.sha256 != m.sha256 || e.fingerprint != *fp {
            return false;
        }
        let expected = entry_mac(key, m.file, m.sha256, fp);
        // Constant time is not needed against a local file, but costs nothing.
        expected.len() == e.mac.len()
            && expected
                .bytes()
                .zip(e.mac.bytes())
                .fold(0u8, |acc, (a, b)| acc | (a ^ b))
                == 0
    }

    fn record(&mut self, key: &[u8; 32], m: &ModelInfo, fp: Fingerprint) {
        let mac = entry_mac(key, m.file, m.sha256, &fp);
        self.models.insert(
            m.file.to_string(),
            Entry {
                sha256: m.sha256.to_string(),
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

fn remember_verified(m: &ModelInfo, p: &Path) {
    if let (Some(key), Ok(md)) = (cache_key(), fs::metadata(p)) {
        with_cache(|c| c.record(&key, m, Fingerprint::of(&md)));
    }
}

fn forget_verified(m: &ModelInfo) {
    with_cache(|c| {
        c.models.remove(m.file);
    });
}

pub fn remove(m: &ModelInfo) -> Result<()> {
    forget_verified(m);
    match fs::remove_file(path(m)?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_model(file: &'static str, sha256: &'static str, size: u64) -> ModelInfo {
        ModelInfo {
            file,
            sha256,
            size,
            ..MODELS[0]
        }
    }

    #[test]
    fn verification_cache_vouches_only_for_the_same_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("m.bin");
        fs::write(&p, b"model bytes").unwrap();
        let sha = sha256_file(&p).unwrap();
        let sha: &'static str = Box::leak(sha.into_boxed_str());
        let m = test_model("m.bin", sha, 11);
        let key = [7u8; 32];
        let fp = Fingerprint::of(&fs::metadata(&p).unwrap());
        let mut c = Cache::default();
        assert!(!c.vouches(&key, &m, &fp));
        c.record(&key, &m, fp.clone());
        assert!(c.vouches(&key, &m, &fp));
        // Another key (another user's or a forged record) does not vouch.
        assert!(!c.vouches(&[8u8; 32], &m, &fp));
        // A forged MAC does not either.
        let mut forged = Cache::default();
        forged.record(&key, &m, fp.clone());
        forged.models.get_mut("m.bin").unwrap().mac = "00".repeat(32);
        assert!(!forged.vouches(&key, &m, &fp));
        // The catalogue's hash changed (a new model revision): hash again.
        let m2 = test_model("m.bin", "ab", 11);
        assert!(!c.vouches(&key, &m2, &fp));
        // Rewritten in place (same size): the fingerprint differs.
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(&p, b"MODEL BYTES").unwrap();
        let fp2 = Fingerprint::of(&fs::metadata(&p).unwrap());
        assert_ne!(fp, fp2);
        assert!(!c.vouches(&key, &m, &fp2));
        // Replaced by another file (rename over it): another inode.
        let q = dir.path().join("other.bin");
        fs::write(&q, b"model bytes").unwrap();
        fs::rename(&q, &p).unwrap();
        let fp3 = Fingerprint::of(&fs::metadata(&p).unwrap());
        assert_ne!(fp, fp3);
        assert!(!c.vouches(&key, &m, &fp3));
        // The cache survives a round trip through JSON.
        let json = serde_json::to_vec(&c).unwrap();
        let back: Cache = serde_json::from_slice(&json).unwrap();
        assert!(back.vouches(&key, &m, &fp));
    }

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
        assert!(find(DEFAULT_SPEECH).unwrap().recommended);
        let recommended = |k| {
            MODELS
                .iter()
                .filter(|m| m.kind == k && m.recommended)
                .count()
        };
        assert_eq!(recommended(Kind::Speech), 1);
        assert_eq!(recommended(Kind::Language), 1);
        assert_eq!(find(DEFAULT_LLM).unwrap().kind, Kind::Language);
        assert_eq!(find(VAD).unwrap().kind, Kind::Vad);
    }
}
