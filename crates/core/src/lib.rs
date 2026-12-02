//! Sayglyph core: local dictation pipeline (record → transcribe → insert).
//!
//! Everything runs on this machine. The only network access is the explicit,
//! hash-verified model download in [`model`].

pub mod audio;
pub mod hotkey;
pub mod insert;
pub mod model;
pub mod stt;
pub mod text;
