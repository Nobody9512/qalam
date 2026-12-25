//! Qalam'ning o'z interfeysi: nvim to'ridan tashqari hamma narsa shu yerda chiziladi.

pub mod chrome;
mod fuzzy;
pub mod icons;
pub mod input;
pub mod menu;
pub mod overlay;
pub mod picker;
pub mod start;
pub mod tree;

use unicode_width::UnicodeWidthChar;

use crate::layout::Area;
use crate::render::{Color, Scene};
use crate::theme;

#[derive(Clone, Copy)]
pub struct Text {
    pub color: Color,
    pub bold: bool,
    pub italic: bool,
}

pub fn plain(color: Color) -> Text {
    Text { color, bold: false, italic: false }
}

pub fn bold(color: Color) -> Text {
    Text { color, bold: true, italic: false }
}

pub fn width(text: &str) -> usize {
    text.chars().map(|c| c.width().unwrap_or(0)).sum()
}

/// `max` katakka sig'maganini `…` bilan kesadi. Matn tugagan joyni (piksel) qaytaradi.
pub fn text(scene: &mut Scene, x: i32, y: i32, max: usize, text: &str, style: Text) -> i32 {
    marked(scene, x, y, max, text, style, &[])
}

/// `marks` — ajratib ko'rsatiladigan belgilarning tartib raqamlari (o'sish tartibida).
pub fn marked(
    scene: &mut Scene,
    x: i32,
    y: i32,
    max: usize,
    text: &str,
    style: Text,
    marks: &[u32],
) -> i32 {
    let cell = scene.cell().width as i32;
    let cut = width(text) > max;
    let room = if cut { max.saturating_sub(1) } else { max };
    let mut col = 0;
    for (i, ch) in text.chars().enumerate() {
        let w = ch.width().unwrap_or(0);
        if col + w > room {
            break;
        }
        let hit = marks.binary_search(&(i as u32)).is_ok();
        let color = if hit { theme::GOLD } else { style.color };
        scene.glyph(x + col as i32 * cell, y, ch, style.bold || hit, style.italic, color);
        col += w;
    }
    if cut && max > 0 {
        scene.glyph(x + col as i32 * cell, y, '…', false, false, theme::MUTED);
        col += 1;
    }
    x + col as i32 * cell
}

/// Uzun yo'lning oxiri muhim: boshini kesadi.
pub fn tail(text: &str, max: usize) -> String {
    let total = width(text);
    if total <= max {
        return text.to_owned();
    }
    let mut skip = total + 1 - max;
    let rest = text.chars().skip_while(|c| {
        let go = skip > 0;
        skip = skip.saturating_sub(c.width().unwrap_or(0));
        go
    });
    std::iter::once('…').chain(rest).collect()
}

/// Suzuvchi oyna: yangi qatlam, soya, chegara va fon.
pub fn float(scene: &mut Scene, a: Area) {
    const RADIUS: u16 = 10;
    scene.next_layer();
    for spread in [12, 6] {
        let (s, grow) = (spread as i32, spread * 2);
        let radius = RADIUS + spread as u16;
        scene.round(a.x - s, a.y - s + 6, a.w + grow, a.h + grow, radius, theme::SHADOW);
    }
    scene.round(a.x - 1, a.y - 1, a.w + 2, a.h + 2, RADIUS + 1, theme::DIVIDER);
    scene.round(a.x, a.y, a.w, a.h, RADIUS, theme::RAISED);
}

/// Tanlangan qatorni ko'rinadigan oraliqda ushlab turadi.
pub fn scroll_to(top: &mut usize, selected: usize, rows: usize) {
    if selected < *top {
        *top = selected;
    } else if rows > 0 && selected >= *top + rows {
        *top = selected + 1 - rows;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_keeps_the_end() {
        assert_eq!(tail("src/ui/mod.rs", 20), "src/ui/mod.rs");
        assert_eq!(tail("src/ui/mod.rs", 7), "…mod.rs");
        assert!(width(&tail("漢字漢字漢字", 5)) <= 5);
    }

    #[test]
    fn scroll_follows_selection() {
        let mut top = 0;
        scroll_to(&mut top, 12, 10);
        assert_eq!(top, 3);
        scroll_to(&mut top, 1, 10);
        assert_eq!(top, 1);
        scroll_to(&mut top, 0, 0);
        assert_eq!(top, 0);
    }
}
