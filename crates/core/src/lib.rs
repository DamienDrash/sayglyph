//! Sayglyph core: local dictation for macOS, Windows and Linux.
//!
//! Audio is recorded only while the trigger key is held, recognised with
//! whisper.cpp, cleaned up by a local language model and inserted into the
//! focused app. Nothing leaves the computer; the only network access is the
//! explicit, hash-verified model download in [`models`] and the signed update
//! check of the desktop app ([`update`]).

pub mod audio;
pub mod audit;
pub mod context;
pub mod engine;
pub mod hints;
pub mod hotkey;
pub mod insert;
pub mod keymap;
pub mod lang;
pub mod learn;
pub mod llm;
pub mod models;
pub mod paths;
pub mod pipeline;
pub mod platform;
pub mod policy;
pub mod prompt;
pub mod secrets;
pub mod settings;
pub mod shortcut;
pub mod sounds;
pub mod store;
pub mod stt;
pub mod text;
pub mod update;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
