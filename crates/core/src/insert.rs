//! Inserts text into the focused app: clipboard + ⌘V, then restores the
//! previous clipboard text.

use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use arboard::Clipboard;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};

/// Needs the "Accessibility" permission to post the ⌘V keystroke.
pub fn paste(text: &str) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    let mut clipboard = Clipboard::new().context("open clipboard")?;
    let previous = clipboard.get_text().ok();
    clipboard.set_text(text).context("set clipboard")?;
    // Give the pasteboard server a moment before the target app reads it.
    sleep(Duration::from_millis(30));

    let mut enigo = Enigo::new(&Settings::default()).map_err(|e| anyhow!("enigo: {e}"))?;
    let result = (|| {
        enigo.key(Key::Meta, Direction::Press)?;
        enigo.key(Key::Unicode('v'), Direction::Click)?;
        enigo.key(Key::Meta, Direction::Release)
    })();
    result.map_err(|e| anyhow!("post ⌘V: {e}"))?;

    // Restore only after the target app had time to read the pasteboard.
    sleep(Duration::from_millis(250));
    match previous {
        Some(prev) => clipboard.set_text(prev).ok(),
        None => clipboard.clear().ok(),
    };
    Ok(())
}
