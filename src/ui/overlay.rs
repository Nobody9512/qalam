//! nvim'dan ma'lumot bo'lib keladigan oynalar: buyruq qatori, kod tugatish, xabarlar.

use std::time::{Duration, Instant};

use super::{bold, plain, text, width};
use crate::layout::{Area, Rect};
use crate::nvim::ui::{Cmdline, MessageKind, Popup, PopupItem, Ui};
use crate::render::{Color, Scene};
use crate::theme;

const POPUP_ROWS: usize = 12;
const PAD: i32 = 12;

fn kind(name: &str) -> (char, Color) {
    match name {
        "Function" | "Method" | "Constructor" => ('ƒ', theme::BLUE),
        "Class" | "Struct" | "Interface" | "Enum" | "TypeParameter" => ('C', theme::TEAL),
        "Variable" | "Value" | "Reference" => ('x', theme::FOREGROUND),
        "Field" | "Property" | "EnumMember" => ('p', theme::VIOLET),
        "Constant" => ('c', theme::GOLD),
        "Keyword" | "Operator" => ('k', theme::VIOLET),
        "Module" | "File" | "Folder" => ('m', theme::GOLD),
        "Snippet" => ('s', theme::GREEN),
        _ => ('·', theme::MUTED),
    }
}

/// Kursor ostida, joy bo'lmasa ustida.
pub fn draw_completion(scene: &mut Scene, popup: &Popup, editor: Rect) {
    let Some((row, col)) = popup.anchor else { return };
    let cell = scene.cell();
    let (cw, ch) = (cell.width as i32, cell.height as i32);
    let rows = popup.items.len().min(POPUP_ROWS);
    let shown = visible(popup, rows);
    let longest = |f: fn(&PopupItem) -> &str| shown.iter().map(|i| width(f(i))).max().unwrap_or(0);
    let word = longest(|i| &i.word).clamp(8, 48);
    let menu = longest(|i| &i.menu).min(32);
    let cols = word + if menu > 0 { menu + 2 } else { 0 } + 4;

    let line = editor.y + row as i32 * ch;
    let h = rows as i32 * ch + 8;
    let bottom = editor.y + editor.rows as i32 * ch;
    let below = line + ch + 4;
    let y = if below + h <= bottom || line - editor.y < h { below } else { line - h - 4 };
    let w = cols as i32 * cw + 8;
    // Takliflar yozilayotgan so'z bilan bir ustunda tursin: chapda belgi va bo'shliq bor.
    let right = editor.x + editor.cols as i32 * cw;
    let x = (editor.x + (col as i32 - 2) * cw - 4).min(right - w).max(editor.x);
    let area = Area { x, y, w: w as u32, h: h as u32 };
    super::float(scene, area);
    let top = first(popup, rows);
    for (i, item) in shown.iter().enumerate() {
        let y = area.y + 4 + i as i32 * ch;
        if popup.selected == Some(top + i) {
            scene.round(area.x + 3, y, area.w - 6, cell.height, 5, theme::SELECTION);
        }
        let (icon, color) = kind(&item.kind);
        let left = area.x + 4;
        scene.glyph(left + cw / 2, y, icon, true, false, color);
        text(scene, left + 2 * cw, y, word, &item.word, plain(theme::FOREGROUND));
        let menu_x = left + (word as i32 + 4) * cw;
        text(scene, menu_x, y, menu, &item.menu, plain(theme::MUTED));
    }
}

fn first(popup: &Popup, rows: usize) -> usize {
    let selected = popup.selected.unwrap_or(0);
    selected.saturating_sub(rows.saturating_sub(1)).min(popup.items.len().saturating_sub(rows))
}

fn visible(popup: &Popup, rows: usize) -> &[PopupItem] {
    &popup.items[first(popup, rows)..][..rows]
}

/// Buyruq qatori, qidiruv va savollar: tepada o'rtada, takliflari pastida.
pub fn draw_cmdline(scene: &mut Scene, ui: &Ui, screen: (u32, u32)) {
    let Some(line) = ui.cmdline.last() else { return };
    let cell = scene.cell();
    let (cw, ch) = (cell.width as i32, cell.height as i32);
    let cols = (screen.0 / cell.width).saturating_sub(8).min(84) as usize;
    let question: Vec<&str> = ui.question.lines().filter(|l| !l.trim().is_empty()).collect();
    let popup = ui.popup.as_ref().filter(|p| p.anchor.is_none());
    let rows = popup.map_or(0, |p| p.items.len().min(POPUP_ROWS));

    let list = if rows > 0 { rows as i32 * ch + 8 } else { 0 };
    let h = PAD * 2 + ch * (question.len() as i32 + 1) + list;
    let w = cols as i32 * cw + PAD * 2;
    let area =
        Area { x: (screen.0 as i32 - w) / 2, y: screen.1 as i32 / 6, w: w as u32, h: h as u32 };
    super::float(scene, area);
    let x = area.x + PAD;
    let mut y = area.y + PAD;
    for line in question {
        text(scene, x, y, cols, line, plain(theme::FOREGROUND));
        y += ch;
    }
    let label = match line {
        Cmdline { first, .. } if first == "/" => "Qidirish ↓ ",
        Cmdline { first, .. } if first == "?" => "Qidirish ↑ ",
        Cmdline { first, prompt, .. } if !prompt.is_empty() || first.is_empty() => &line.prompt,
        Cmdline { first, .. } => first,
    };
    let start = text(scene, x, y, cols * 2 / 3, label.trim_start(), bold(theme::GOLD));
    let room = (cols as i32 - (start - x) / cw).max(2) as usize;
    let before = line.text.get(..line.pos.min(line.text.len())).unwrap_or(&line.text);
    // Uzun buyruqda kursor atrofi ko'rinib turadi.
    let skip = width(before).saturating_sub(room - 1);
    let mut passed = 0;
    let rest: String = line
        .text
        .chars()
        .skip_while(|c| {
            let hidden = passed < skip;
            passed += width(c.encode_utf8(&mut [0; 4]));
            hidden
        })
        .collect();
    text(scene, start, y, room, &rest, plain(theme::BRIGHT));
    let cursor = start + (width(before) - skip) as i32 * cw;
    scene.front(cursor, y + 2, 2, cell.height - 4, theme::CURSOR);

    let Some(popup) = popup else { return };
    y += ch + 8;
    scene.back(area.x, y - 4, area.w, 1, theme::DIVIDER);
    let top = first(popup, rows);
    for (i, item) in visible(popup, rows).iter().enumerate() {
        let y = y + 4 + i as i32 * ch;
        if popup.selected == Some(top + i) {
            scene.round(area.x + 6, y, area.w - 12, cell.height, 5, theme::SELECTION);
        }
        text(scene, x, y, cols, &item.word, plain(theme::FOREGROUND));
    }
}

fn lifetime(kind: MessageKind) -> Duration {
    match kind {
        MessageKind::Info => Duration::from_secs(3),
        MessageKind::Warning => Duration::from_secs(5),
        MessageKind::Error => Duration::from_secs(8),
        MessageKind::Output => Duration::MAX,
    }
}

/// O'ng yuqoridagi xabarlar. Birinchisi qachon so'nishini qaytaradi: o'shanda yana
/// bitta kadr kerak bo'ladi. `dismissed`dan oldingi buyruq natijalari ko'rsatilmaydi.
pub fn draw_messages(
    scene: &mut Scene,
    ui: &Ui,
    editor: Rect,
    top: i32,
    bottom: i32,
    dismissed: Option<Instant>,
) -> Option<Instant> {
    let now = Instant::now();
    let cell = scene.cell();
    let (cw, ch) = (cell.width as i32, cell.height as i32);
    let right = editor.x + editor.cols as i32 * cw;
    let max = editor.cols.saturating_sub(4).min(70);
    let mut expires: Option<Instant> = None;
    let mut y = top + 10;

    let output: Vec<&str> = ui
        .messages
        .iter()
        .filter(|m| m.kind == MessageKind::Output && dismissed.is_none_or(|d| m.at > d))
        .flat_map(|m| m.text.lines())
        .collect();
    if !output.is_empty() {
        let room = (((bottom - editor.y) * 3 / 5 / ch).max(1) as usize).min(output.len());
        let h = room as i32 * ch + PAD * 2;
        let area =
            Area { x: editor.x, y: bottom - h - 8, w: (right - editor.x) as u32, h: h as u32 };
        super::float(scene, area);
        // Oxiri muhimroq: xato odatda pastda bo'ladi.
        for (i, line) in output[output.len() - room..].iter().enumerate() {
            let line = line.replace('\t', "    ");
            let y = area.y + PAD + i as i32 * ch;
            text(scene, area.x + PAD, y, editor.cols - 3, &line, plain(theme::FOREGROUND));
        }
    }

    for message in ui.messages.iter().rev().filter(|m| m.kind != MessageKind::Output).take(4) {
        let Some(until) = message.at.checked_add(lifetime(message.kind)) else { continue };
        if until <= now {
            continue;
        }
        let lines = wrap(&message.text, max, 6);
        let w = lines.iter().map(|l| width(l)).max().unwrap_or(0) as i32 * cw + PAD * 2 + 4;
        let h = lines.len() as i32 * ch + 14;
        if y + h > bottom {
            break;
        }
        expires = Some(expires.map_or(until, |e| e.min(until)));
        let area = Area { x: right - w, y, w: w as u32, h: h as u32 };
        super::float(scene, area);
        let color = match message.kind {
            MessageKind::Error => theme::RED,
            MessageKind::Warning => theme::GOLD,
            _ => theme::TEAL,
        };
        scene.round(area.x + 5, area.y + 8, 3, area.h - 16, 1, color);
        for (i, line) in lines.iter().enumerate() {
            let y = area.y + 7 + i as i32 * ch;
            text(scene, area.x + PAD + 4, y, max, line, plain(theme::FOREGROUND));
        }
        y += h + 8;
    }
    expires
}

fn wrap(text: &str, max: usize, rows: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let mut current = String::new();
        for word in line.replace('\t', " ").split(' ') {
            if !current.is_empty() && width(&current) + 1 + width(word) > max {
                lines.push(std::mem::take(&mut current));
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
        lines.push(current);
    }
    lines.truncate(rows);
    lines
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn popup_window_follows_selection() {
        let items: Vec<_> =
            (0..30).map(|i| PopupItem { word: i.to_string(), ..PopupItem::default() }).collect();
        let mut popup = Popup { items: Arc::new(items), selected: None, anchor: Some((0, 0)) };
        assert_eq!(visible(&popup, 12)[0].word, "0");
        for selected in 0..30 {
            popup.selected = Some(selected);
            let words = visible(&popup, 12);
            assert_eq!(words.len(), 12);
            assert!(words.iter().any(|i| i.word == selected.to_string()));
        }
    }

    #[test]
    fn wraps_long_messages() {
        assert_eq!(wrap("bir ikki uch", 8, 6), ["bir ikki", "uch"]);
        assert_eq!(wrap("a\n\nb\nc", 8, 2), ["a", "b"]);
    }
}
