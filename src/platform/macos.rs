// Mac'da hali sinalmagan (2-bosqich).

use std::io;
use std::path::Path;
use std::process::Command;

use winit::keyboard::{KeyCode, ModifiersState};

use super::Shortcut;

pub const EMOJI_FONT: &str = "Apple Color Emoji";

pub fn nvim_command() -> Option<Command> {
    None
}

pub fn shortcut(key: KeyCode, mods: ModifiersState) -> Option<Shortcut> {
    Some(match (mods, key) {
        (ModifiersState::SUPER, KeyCode::Digit1) => Shortcut::FocusEditor,
        (ModifiersState::SUPER, KeyCode::Digit2) => Shortcut::FocusTerminal,
        (ModifiersState::SUPER, KeyCode::Digit3) => Shortcut::ToggleClaude,
        (ModifiersState::CONTROL, KeyCode::Backquote | KeyCode::Slash) => Shortcut::ToggleTerminal,
        (ModifiersState::SUPER, KeyCode::KeyC) => Shortcut::Copy,
        (ModifiersState::SUPER, KeyCode::KeyV) => Shortcut::Paste,
        (ModifiersState::SUPER, KeyCode::Equal) => Shortcut::FontBigger,
        (ModifiersState::SUPER, KeyCode::Minus) => Shortcut::FontSmaller,
        (ModifiersState::CONTROL, KeyCode::KeyQ) => Shortcut::Quit,
        _ => return None,
    })
}

/// Finder savati: undan qaytarib olinadi.
pub fn trash(path: &Path) -> io::Result<()> {
    let out = Command::new("osascript")
        .args(["-e", "on run argv", "-e"])
        .arg("tell application \"Finder\" to delete (POSIX file (item 1 of argv) as alias)")
        .args(["-e", "end run"])
        .arg(path)
        .output()?;
    match out.status.success() {
        true => Ok(()),
        false => Err(io::Error::other(String::from_utf8_lossy(&out.stderr).trim().to_owned())),
    }
}
