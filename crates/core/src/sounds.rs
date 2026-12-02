//! Short system sounds for start, stop, cancel and error.

#[derive(Debug, Clone, Copy)]
pub enum Cue {
    Start,
    Stop,
    Cancel,
    Error,
}

#[cfg(target_os = "macos")]
pub fn play(cue: Cue) {
    use objc2_app_kit::NSSound;
    use objc2_foundation::NSString;
    let name = match cue {
        Cue::Start => "Tink",
        Cue::Stop => "Pop",
        Cue::Cancel => "Bottle",
        Cue::Error => "Basso",
    };
    if let Some(sound) = NSSound::soundNamed(&NSString::from_str(name)) {
        sound.setVolume(0.35);
        sound.play();
    }
}

#[cfg(not(target_os = "macos"))]
pub fn play(_: Cue) {}
