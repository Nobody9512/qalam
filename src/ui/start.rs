//! Boshlash sahifasi: bo'sh, nomsiz bufer turganda editor o'rnida chiziladi.

use super::menu::Action;
use super::{bold, icons, plain, tail, text, width};
use crate::layout::{Area, Rect};
use crate::nvim::note::State;
use crate::nvim::ui::Ui;
use crate::render::{Color, Scene};
use crate::theme;

const LOGO: [&str; 6] = [
    " ██████╗  █████╗ ██╗      █████╗ ███╗   ███╗",
    "██╔═══██╗██╔══██╗██║     ██╔══██╗████╗ ████║",
    "██║   ██║███████║██║     ███████║██╔████╔██║",
    "██║▄▄ ██║██╔══██║██║     ██╔══██║██║╚██╔╝██║",
    "╚██████╔╝██║  ██║███████╗██║  ██║██║ ╚═╝ ██║",
    " ╚══▀▀═╝ ╚═╝  ╚═╝╚══════╝╚═╝  ╚═╝╚═╝     ╚═╝",
];
/// Hamma narsa shu kenglikdagi ustunga tekislanadi, katak.
const COLS: usize = 44;
pub const RECENT: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Item {
    Act(Action),
    /// Hamma amallar ro'yxati.
    Menu,
    /// `State::recent`dagi tartib raqami.
    Recent(usize),
}

struct Entry {
    icon: char,
    color: Color,
    label: &'static str,
    /// `Space`dan keyingi klavishlar: `menu.rs` bilan mosligini test tekshiradi.
    keys: &'static [&'static str],
    item: Item,
}

const fn entry(
    icon: char,
    color: Color,
    label: &'static str,
    keys: &'static [&'static str],
    item: Item,
) -> Entry {
    Entry { icon, color, label, keys, item }
}

static ENTRIES: [Entry; 6] = [
    entry('\u{f002}', theme::BLUE, "Fayl topish", &["Space"], Item::Act(Action::Files)),
    entry('\u{f13b8}', theme::TEAL, "Matn qidirish", &["/"], Item::Act(Action::Grep)),
    entry('\u{f0224}', theme::GREEN, "Yangi fayl", &["n", "n"], Item::Act(Action::NewFile)),
    entry('\u{f489}', theme::SOFT, "Terminal", &["t"], Item::Act(Action::ToggleTerminal)),
    entry('\u{f069}', theme::RED, "Claude", &["a", "a"], Item::Act(Action::Claude)),
    entry('\u{f0c9}', theme::VIOLET, "Hamma amallar", &["?"], Item::Menu),
];
static HISTORY: Entry = entry(
    '\u{f1da}',
    theme::GOLD,
    "Oxirgi fayllar",
    &["f", "r"],
    Item::Act(Action::Lua("actions.recent")),
);

/// Yozish boshlanishi bilan sahifa yo'qoladi va oddiy bufer ko'rinadi.
pub fn shown(state: &State, ui: &Ui) -> bool {
    let typing = ["insert", "replace", "visual", "select", "terminal"];
    state.start && !typing.iter().any(|m| ui.mode_name.starts_with(m))
}

/// Qismlarning joyi. Sichqoncha ham, chizish ham shundan foydalanadi.
pub struct Page {
    x: i32,
    logo: Option<i32>,
    path: i32,
    rows: Vec<(Area, Item)>,
}

impl Page {
    /// Sig'masa avval oxirgi fayllar, keyin logotip tashlanadi; umuman sig'masa `None`.
    pub fn new(rect: Rect, cell: (u32, u32), recent: usize) -> Option<Page> {
        let (cw, ch) = (cell.0 as i32, cell.1 as i32);
        let row = ch * 4 / 3;
        let logo_h = LOGO.len() as i32 * ch + ch * 2;
        let actions_h = ch * 2 + ENTRIES.len() as i32 * row;
        // Joy doim to'liq ro'yxatga ajratiladi: u kechroq kelganda sahifa sakramaydi.
        let recent_h = ch + (RECENT as i32 + 1) * row;
        let room = rect.rows as i32 * ch;
        let (logo, history) = [(true, true), (true, false), (false, false)]
            .into_iter()
            .find(|(l, r)| actions_h + *l as i32 * logo_h + *r as i32 * recent_h <= room)?;
        if rect.cols < COLS + 2 {
            return None;
        }
        let total = actions_h + logo as i32 * logo_h + history as i32 * recent_h;
        let x = rect.x + (rect.cols - COLS) as i32 / 2 * cw;
        let top = rect.y + (room - total) * 2 / 5;
        let path = top + logo as i32 * logo_h;
        let mut rows = Vec::new();
        let mut y = path + ch * 2;
        let mut push = |y: &mut i32, item: Item| {
            // Belgilangan qatorning foni matndan bir katak kengroq.
            let w = (COLS as i32 + 2) * cw;
            rows.push((Area { x: x - cw, y: *y, w: w as u32, h: row as u32 }, item));
            *y += row;
        };
        for entry in &ENTRIES {
            push(&mut y, entry.item);
        }
        if history && recent > 0 {
            y += ch;
            push(&mut y, HISTORY.item);
            for i in 0..recent.min(RECENT) {
                push(&mut y, Item::Recent(i));
            }
        }
        Some(Page { x, logo: logo.then_some(top), path, rows })
    }

    pub fn at(&self, x: f64, y: f64) -> Option<Item> {
        self.rows.iter().find(|(area, _)| area.contains(x, y)).map(|(_, item)| *item)
    }

    pub fn draw(&self, scene: &mut Scene, state: &State, hovered: Option<Item>) {
        let cell = scene.cell();
        let (cw, ch) = (cell.width as i32, cell.height as i32);
        if let Some(y) = self.logo {
            draw_logo(scene, self.x, y);
        }
        let path = tail(&short(&state.cwd, ""), COLS);
        let left = self.x + (COLS - width(&path)) as i32 / 2 * cw;
        text(scene, left, self.path, COLS, &path, plain(theme::MUTED));

        for (area, item) in &self.rows {
            let active = hovered == Some(*item);
            if active {
                scene.round(area.x, area.y, area.w, area.h, 6, theme::SELECTION);
            }
            let y = area.y + (area.h as i32 - ch) / 2;
            let color = if active { theme::BRIGHT } else { theme::FOREGROUND };
            let Item::Recent(index) = item else {
                let entry = ENTRIES.iter().find(|e| e.item == *item).unwrap_or(&HISTORY);
                scene.glyph(self.x, y, entry.icon, false, false, entry.color);
                text(scene, self.x + 3 * cw, y, 24, entry.label, plain(color));
                draw_keys(scene, self.x + COLS as i32 * cw, y, entry.keys);
                continue;
            };
            let Some(path) = state.recent.get(*index) else { continue };
            let shown = short(path, &state.cwd);
            let (dir, name) = shown.rsplit_once('/').unwrap_or(("", &shown));
            let (icon, tint) = icons::file(name);
            scene.glyph(self.x, y, icon, false, false, tint);
            let end = text(scene, self.x + 3 * cw, y, COLS - 7, name, plain(color)) + cw;
            // Raqam uchun ikki katak qoladi.
            let room = ((self.x - end) / cw + COLS as i32 - 2).max(0) as usize;
            if room > 3 && !dir.is_empty() {
                text(scene, end, y, room, &tail(dir, room), plain(theme::MUTED));
            }
            let digit = (index + 1).to_string();
            text(scene, self.x + (COLS as i32 - 1) * cw, y, 1, &digit, bold(theme::GOLD));
        }
    }
}

/// Harflar yuqoridan pastga feruzadan binafshaga o'tadi, soyasi xira. Ostida qalam chizgan chiziq.
fn draw_logo(scene: &mut Scene, x: i32, y: i32) {
    let cell = scene.cell();
    let (cw, ch) = (cell.width as i32, cell.height as i32);
    for (row, line) in LOGO.iter().enumerate() {
        let color = match row {
            0..3 => mix(theme::TEAL, theme::BLUE, row, 2),
            _ => mix(theme::BLUE, theme::VIOLET, row - 2, 3),
        };
        for (col, c) in line.chars().enumerate() {
            let solid = matches!(c, '█' | '▄' | '▀');
            let color = if solid { color } else { theme::dim(theme::MUTED) };
            scene.glyph(x + col as i32 * cw, y + row as i32 * ch, c, false, false, color);
        }
    }
    let y = y + LOGO.len() as i32 * ch;
    let line = COLS - 2;
    for col in 0..line {
        let [r, g, b, _] = theme::GOLD;
        let alpha = (255 * (col + 1) / line) as u8;
        let middle = y + ch / 2;
        scene.back(x + col as i32 * cw, middle, cell.width, cell.stroke, [r, g, b, alpha]);
    }
    scene.glyph(x + line as i32 * cw, y, '\u{f0d12}', false, false, theme::GOLD);
}

/// `Space` va undan keyingi klavishlar, o'ngdan tekislangan tugmachalar.
fn draw_keys(scene: &mut Scene, right: i32, y: i32, keys: &[&str]) {
    let cell = scene.cell();
    let cw = cell.width as i32;
    let mut x = right;
    for key in keys.iter().rev().chain(&["Space"]) {
        let w = (width(key) as i32 + 1) * cw;
        x -= w;
        scene.round(x, y, w as u32, cell.height, 5, theme::RAISED);
        text(scene, x + cw / 2, y, 5, key, plain(theme::GOLD));
        x -= cw / 2;
    }
}

fn mix(from: Color, to: Color, step: usize, steps: usize) -> Color {
    std::array::from_fn(|i| {
        ((from[i] as usize * (steps - step) + to[i] as usize * step) / steps) as u8
    })
}

/// Loyiha ichida — nisbiy yo'l, uy papkasida — `~`.
fn short(path: &str, cwd: &str) -> String {
    let inside = |root: &str| {
        let rest = path.strip_prefix(root).filter(|_| !root.is_empty())?;
        (rest.is_empty() || rest.starts_with('/')).then(|| rest.to_owned())
    };
    if let Some(rest) = inside(cwd) {
        return rest.trim_start_matches('/').to_owned();
    }
    let home = std::env::home_dir().unwrap_or_default();
    match inside(&home.to_string_lossy()) {
        Some(rest) => format!("~{rest}"),
        None => path.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::input::Edit;
    use crate::ui::menu::{Menu, Outcome};

    #[test]
    fn logo_is_aligned() {
        assert!(LOGO.iter().all(|l| width(l) == COLS));
    }

    #[test]
    fn keys_match_the_menu() {
        for entry in ENTRIES.iter().chain([&HISTORY]) {
            let mut menu = Menu::new();
            let mut last = Outcome::Stay;
            for key in entry.keys {
                let key = if *key == "Space" { " " } else { key };
                last = menu.key(&Edit::Text(key.into()));
            }
            match entry.item {
                Item::Act(action) => assert_eq!(last, Outcome::Run(action), "{}", entry.label),
                _ => assert!(menu.shown),
            }
        }
    }

    #[test]
    fn fits_or_drops_parts() {
        let page = |cols, rows| Page::new(Rect { x: 50, y: 40, cols, rows }, (10, 24), 9);
        for rows in 0..60 {
            let Some(p) = page(100, rows) else { continue };
            let (first, last) = (&p.rows[0].0, &p.rows.last().unwrap().0);
            assert!(p.logo.unwrap_or(p.path) >= 40 && p.path < first.y);
            assert!(last.bottom() <= 40 + rows as i32 * 24, "{rows}");
            assert_eq!(p.at(first.x as f64 + 1.0, first.y as f64 + 1.0), Some(p.rows[0].1));
        }
        assert_eq!(page(100, 60).unwrap().rows.len(), ENTRIES.len() + 1 + RECENT);
        assert!(page(100, 12).unwrap().logo.is_none());
        assert!(page(COLS, 60).is_none() && page(100, 3).is_none());
    }

    #[test]
    fn paths_are_shortened() {
        assert_eq!(short("/a/b/c.rs", "/a"), "b/c.rs");
        assert_eq!(short("/ab/c.rs", "/a"), "/ab/c.rs");
        let home = std::env::home_dir().unwrap();
        assert_eq!(short(&home.join("x/y").to_string_lossy(), "/yo'q"), "~/x/y");
    }
}
