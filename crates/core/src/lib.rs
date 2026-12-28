//! Sayglyph core: local dictation for macOS, Windows and Linux.
//!
//! Audio is recorded only while the trigger key is held, recognised with
//! whisper.cpp (or Parakeet, see [`speech`]), cleaned up by a local language model and inserted into the
//! focused app. Nothing leaves the computer; the only network access is the
//! explicit, hash-verified model download in [`models`] and the signed update
//! check of the desktop app ([`update`]).

pub mod audio;
pub mod audit;
pub mod context;
pub mod engine;
pub mod gpu;
pub mod hints;
pub mod hotkey;
pub mod insert;
pub mod keymap;
pub mod lang;
pub mod learn;
pub mod live;
pub mod llm;
pub mod models;
pub mod paths;
pub mod pipeline;
pub mod platform;
pub mod policy;
pub mod procstat;
pub mod prompt;
pub mod secrets;
pub mod settings;
pub mod shortcut;
pub mod sounds;
pub mod speech;
pub mod store;
pub mod stt;
#[cfg(feature = "parakeet")]
mod stt_parakeet;
pub mod text;
pub mod update;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 32 random hexadecimal digits from the system's generator.
pub fn random_hex() -> anyhow::Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("random: {e}"))?;
    Ok(hex::encode(bytes))
}

/// Whether variables meant for tests (`SAYGLYPH_TEST_AUDIO`,
/// `SAYGLYPH_TEST_INSERT_SINK`, `SAYGLYPH_LLM_BIN`, `SAYGLYPH_MODEL_URL_BASE`)
/// are honoured: in debug
/// builds (`cargo test`) and in builds with the `test-hooks` feature (the
/// live test of the bundled app). A release build ignores them, so nobody can
/// feed it a recording instead of the microphone, make it start another
/// program as its model host or fetch models from elsewhere.
pub const TEST_HOOKS: bool = cfg!(debug_assertions) || cfg!(feature = "test-hooks");

// A release build (SAYGLYPH_RELEASE set by release.yml and
// scripts/release-macos.sh) must never carry the test hooks.
const _: () = assert!(
    !(cfg!(feature = "test-hooks") && option_env!("SAYGLYPH_RELEASE").is_some()),
    "the test-hooks feature is not allowed in a release build"
);

/// A variable for tests, read only where [`TEST_HOOKS`] allows it.
pub fn test_var(name: &str) -> Option<std::ffi::OsString> {
    if !TEST_HOOKS {
        return None;
    }
    std::env::var_os(name).filter(|v| !v.is_empty())
}
