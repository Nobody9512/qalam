use std::io;
use std::path::Path;
use std::process::Command;

use objc2_app_kit::NSView;
use winit::keyboard::{KeyCode, ModifiersState};
use winit::platform::macos::WindowAttributesExtMacOS;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Theme, Window, WindowAttributes};

use super::Shortcut;

pub const EMOJI_FONT: &str = "Apple Color Emoji";

pub fn nvim_command() -> Option<Command> {
    None
}

/// Uslubning shriftdagi nomi. Nomsiz so'ralganda crossfont har bir nomzodni hamma zaxira
/// shriftlari bilan ochib tekshiradi: uchta variant ~55 ms.
pub fn font_style(bold: bool, italic: bool) -> Option<&'static str> {
    Some(match (bold, italic) {
        (false, false) => "Regular",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (true, true) => "Bold Italic",
    })
}

/// Shaffof oynada tizim sarlavha qatorining fonini chizmaydi, orqadagi oyna ko'rinib qoladi.
/// Shuning uchun kontent uning ostigacha cho'ziladi va fonni o'zimiz chizamiz; tugmalar, nom
/// va sudrash tizimniki.
///
/// Oyna yashirin yaratiladi: ko'rinib turganini tizim animatsiya bilan kattalashtiradi va UI
/// threadni ~350 ms ushlab turadi. Keyin `set_visible` ko'rsatadi.
pub fn window_attributes(attrs: WindowAttributes) -> WindowAttributes {
    attrs
        .with_titlebar_transparent(true)
        .with_fullsize_content_view(true)
        .with_theme(Some(Theme::Dark))
        .with_visible(false)
}

/// Kontent ustini yopib turgan sarlavha qatorining balandligi, piksel. To'liq ekranda 0.
pub fn titlebar(window: &Window) -> u32 {
    // To'liq ekranda qator yashirin, lekin `contentLayoutRect` uni baribir ayiradi.
    if window.fullscreen().is_some() {
        return 0;
    }
    let Ok(handle) = window.window_handle() else { return 0 };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return 0 };
    // SAFETY: ko'rsatkich tirik `window`niki, chaqiruv esa UI (asosiy) threadda.
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    let Some(ns_window) = view.window() else { return 0 };
    // SAFETY: argumentsiz oddiy xossa.
    let free = unsafe { ns_window.contentLayoutRect() }.size.height;
    let points = (view.frame().size.height - free).max(0.0);
    (points * window.scale_factor()).round() as u32
}

pub fn shortcut(key: KeyCode, mods: ModifiersState) -> Option<Shortcut> {
    const CMD_SHIFT: ModifiersState = ModifiersState::SUPER.union(ModifiersState::SHIFT);
    Some(match (mods, key) {
        (ModifiersState::SUPER, KeyCode::Digit1) => Shortcut::FocusEditor,
        (ModifiersState::SUPER, KeyCode::Digit2 | KeyCode::Slash) => Shortcut::ToggleTerminal,
        (ModifiersState::SUPER, KeyCode::Digit3) => Shortcut::ToggleClaude,
        (ModifiersState::CONTROL, KeyCode::Backquote | KeyCode::Slash) => Shortcut::ToggleTerminal,
        (ModifiersState::SUPER, KeyCode::KeyT) => Shortcut::NewTerminal,
        (ModifiersState::SUPER, KeyCode::KeyW) => Shortcut::Close,
        (CMD_SHIFT, KeyCode::BracketRight) => Shortcut::NextTab,
        (CMD_SHIFT, KeyCode::BracketLeft) => Shortcut::PreviousTab,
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
