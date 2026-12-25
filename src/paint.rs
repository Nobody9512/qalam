//! Panellar uchun umumiy: bitta katak va kursorni `Scene`ga chizish.

use crate::render::{Color, Scene};
use crate::theme;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Underline {
    #[default]
    None,
    Line,
    Double,
    Curl,
    Dotted,
    Dashed,
}

#[derive(Clone, Copy)]
pub struct Style {
    pub fg: Color,
    /// `None` — panel foni ko'rinadi.
    pub bg: Option<Color>,
    pub line: Color,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub underline: Underline,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Cursor {
    Block,
    /// Fokussiz panel.
    Hollow,
    /// Katak o'lchamining foizi.
    Bar(u32),
    Underscore(u32),
}

/// Ekrandagi katak: yuqori chap burchagi va kengligi (keng belgilar uchun 2).
#[derive(Clone, Copy)]
pub struct Slot {
    pub x: i32,
    pub y: i32,
    pub span: u32,
}

pub fn cell(scene: &mut Scene, at: Slot, ch: char, marks: &[char], s: &Style) {
    let m = scene.cell();
    let width = m.width * at.span;
    if let Some(bg) = s.bg {
        scene.back(at.x, at.y, width, m.height, bg);
    }
    scene.glyph(at.x, at.y, ch, s.bold, s.italic, s.fg);
    for mark in marks {
        scene.glyph(at.x, at.y, *mark, s.bold, s.italic, s.fg);
    }
    if s.strike {
        scene.front(at.x, at.y + m.strikeout, width, m.stroke, s.fg);
    }
    underline(scene, at, s);
}

fn underline(scene: &mut Scene, at: Slot, s: &Style) {
    let m = scene.cell();
    let (width, stroke) = ((m.width * at.span) as i32, m.stroke as i32);
    let y = at.y + m.underline;
    let mut dashes = |on: i32, period: i32| {
        // Naqsh ekran bo'yicha hisoblanadi, shunda qo'shni kataklarda uzilmaydi.
        for x in (at.x..at.x + width).filter(|x| x.rem_euclid(period) < on) {
            scene.front(x, y, 1, m.stroke, s.line);
        }
    };
    match s.underline {
        Underline::None => {}
        Underline::Line => scene.front(at.x, y, width as u32, m.stroke, s.line),
        Underline::Double => {
            scene.front(at.x, y - stroke * 2, width as u32, m.stroke, s.line);
            scene.front(at.x, y, width as u32, m.stroke, s.line);
        }
        Underline::Dotted => dashes(stroke, stroke * 2),
        Underline::Dashed => dashes(stroke * 4, stroke * 6),
        Underline::Curl => {
            let half = stroke * 2;
            for x in at.x..at.x + width {
                let wave = (x.rem_euclid(half * 2) - half).abs();
                scene.front(x, y - half + 1 + wave, 1, m.stroke, s.line);
            }
        }
    }
}

/// Kursor ostidagi katak uslubini va kursor shaklini chizadi. Blok kursorda
/// chaqiruvchi katakni teskari ranglar bilan chizishi kerak: `block_style`.
pub fn cursor(scene: &mut Scene, at: Slot, shape: Cursor, color: Color) {
    let m = scene.cell();
    let (w, h, stroke) = (m.width * at.span, m.height, m.stroke);
    match shape {
        Cursor::Block => {}
        Cursor::Bar(percent) => {
            scene.front(at.x, at.y, (m.width * percent / 100).max(stroke), h, color);
        }
        Cursor::Underscore(percent) => {
            let thick = (h * percent / 100).max(stroke);
            scene.front(at.x, at.y + (h - thick) as i32, w, thick, color);
        }
        Cursor::Hollow => {
            let (right, bottom) = ((w - stroke) as i32, (h - stroke) as i32);
            scene.front(at.x, at.y, w, stroke, color);
            scene.front(at.x, at.y + bottom, w, stroke, color);
            scene.front(at.x, at.y, stroke, h, color);
            scene.front(at.x + right, at.y, stroke, h, color);
        }
    }
}

pub fn block_style(style: Style, colors: Option<(Color, Color)>) -> Style {
    let (bg, fg) = colors.unwrap_or((theme::CURSOR, theme::CURSOR_TEXT));
    Style { fg, bg: Some(bg), line: fg, ..style }
}
