//! Bir qatorli matn maydoni va u tushunadigan klavishlar.

use winit::keyboard::{Key, NamedKey};

use crate::keys::Press;
use crate::render::Scene;
use crate::theme;

#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Text(String),
    Backspace,
    DeleteWord,
    Clear,
    Enter,
    Escape,
    Tab,
    Up,
    Down,
    PageUp,
    PageDown,
    Left,
    Right,
    None,
}

impl Edit {
    pub fn from(press: &Press) -> Edit {
        if press.mods.control_key() {
            let Key::Character(c) = &press.base else {
                return match press.key {
                    Key::Named(NamedKey::Backspace) => Edit::DeleteWord,
                    _ => Edit::None,
                };
            };
            return match press.latin.map_or(c.to_string(), |l| l.to_string()).as_str() {
                "n" | "j" => Edit::Down,
                "p" | "k" => Edit::Up,
                "d" => Edit::PageDown,
                "u" => Edit::Clear,
                "w" => Edit::DeleteWord,
                "c" | "[" => Edit::Escape,
                _ => Edit::None,
            };
        }
        match &press.key {
            Key::Named(NamedKey::Enter) => Edit::Enter,
            Key::Named(NamedKey::Escape) => Edit::Escape,
            Key::Named(NamedKey::Backspace) => Edit::Backspace,
            Key::Named(NamedKey::Tab) => Edit::Tab,
            Key::Named(NamedKey::ArrowUp) => Edit::Up,
            Key::Named(NamedKey::ArrowDown) => Edit::Down,
            Key::Named(NamedKey::ArrowLeft) => Edit::Left,
            Key::Named(NamedKey::ArrowRight) => Edit::Right,
            Key::Named(NamedKey::PageUp) => Edit::PageUp,
            Key::Named(NamedKey::PageDown) => Edit::PageDown,
            Key::Named(NamedKey::Space) => Edit::Text(" ".into()),
            Key::Character(_) if !press.mods.alt_key() && !press.mods.super_key() => {
                press.text.map_or(Edit::None, |t| Edit::Text(t.into()))
            }
            _ => Edit::None,
        }
    }
}

/// Matn o'zgargan bo'lsa `true`.
pub fn apply(text: &mut String, edit: &Edit) -> bool {
    match edit {
        Edit::Text(t) => text.push_str(t),
        Edit::Backspace => return text.pop().is_some(),
        Edit::DeleteWord => {
            let trimmed = text.trim_end_matches(|c: char| !c.is_alphanumeric());
            let keep = trimmed.trim_end_matches(char::is_alphanumeric).len();
            text.truncate(keep);
        }
        Edit::Clear => text.clear(),
        _ => return false,
    }
    true
}

/// Matn va oxiridagi kursor. Sig'masa oxiri ko'rinadi.
pub fn draw(scene: &mut Scene, x: i32, y: i32, max: usize, text: &str) {
    let shown = super::tail(text, max.saturating_sub(1));
    let end = super::text(scene, x, y, max, &shown, super::plain(theme::BRIGHT));
    let height = scene.cell().height;
    scene.front(end, y + 2, 2, height - 4, theme::CURSOR);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_text() {
        let mut s = String::from("src/ui mod");
        assert!(apply(&mut s, &Edit::DeleteWord));
        assert_eq!(s, "src/ui ");
        apply(&mut s, &Edit::DeleteWord);
        assert_eq!(s, "src/");
        apply(&mut s, &Edit::Text("ğ".into()));
        apply(&mut s, &Edit::Backspace);
        assert_eq!(s, "src/");
        assert!(!apply(&mut s, &Edit::Up));
        apply(&mut s, &Edit::Clear);
        assert!(!apply(&mut s, &Edit::Backspace));
    }
}
