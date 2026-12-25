//! Linux va macOS farqlari. OS'ga bog'liq kod faqat shu papkada.

use std::path::PathBuf;
use std::process::Command;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as os;

pub use os::{EMOJI_FONT, font_style, shortcut, titlebar, trash, window_attributes};

/// Dastur o'zi oladigan klavishlar. Qolgani nvim yoki terminalga ketadi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shortcut {
    FocusEditor,
    /// Ochadi yoki o'tadi; fokus shu panelda bo'lsa yashiradi. `ToggleClaude` ham shunday.
    ToggleTerminal,
    ToggleClaude,
    NewTerminal,
    /// Fokus turgan narsani yopadi: terminal yoki fayl tabi, panel.
    Close,
    /// Fokus turgan paneldagi tablar.
    NextTab,
    PreviousTab,
    Copy,
    Paste,
    FontBigger,
    FontSmaller,
    Quit,
}

/// `PATH`dagi yoki odatdagi joyga o'rnatilgan `claude`.
pub fn claude() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let home = std::env::home_dir().map(|h| h.join(".local/bin"));
    std::env::split_paths(&path).chain(home).map(|d| d.join("claude")).find(|p| p.is_file())
}

/// Ishga tushiriladigan nvim: `QALAM_NVIM`, keyin OS'ga xos yo'l, keyin `PATH`.
pub fn nvim_command() -> Command {
    match std::env::var_os("QALAM_NVIM") {
        Some(path) => Command::new(path),
        None => os::nvim_command().unwrap_or_else(|| Command::new("nvim")),
    }
}
