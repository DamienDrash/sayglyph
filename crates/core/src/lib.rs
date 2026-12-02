//! Sayglyph core: local dictation for macOS.
//!
//! Audio is recorded only while the trigger key is held, recognised with
//! whisper.cpp, cleaned up by a local language model and inserted into the
//! focused app. Nothing leaves the Mac; the only network access is the
//! explicit, hash-verified model download in [`models`].

pub mod audio;
pub mod audit;
pub mod context;
pub mod engine;
pub mod hotkey;
pub mod insert;
pub mod lang;
pub mod llm;
pub mod models;
pub mod paths;
pub mod pipeline;
pub mod policy;
pub mod prompt;
pub mod secrets;
pub mod settings;
pub mod shortcut;
pub mod sounds;
pub mod store;
pub mod stt;
pub mod text;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
