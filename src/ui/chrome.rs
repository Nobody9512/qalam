//! Tablar va holat qatori.

use super::{bold, icons, plain, tail, text, width};
use crate::layout::Area;
use crate::nvim::note::State;
use crate::nvim::ui::Ui;
use crate::render::{Color, Scene};
use crate::theme;

const TAB_PAD: i32 = 14;
/// Claude taklifi ochilgan bufer nomi shunday boshlanadi (`qalam/claude.lua`).
const PROPOSAL: &str = "claude://";

/// Bitta tabning chap chegarasi, kengligi, bufer raqami va ko'rinadigan nomi.
pub struct Tab {
    x: i32,
    w: i32,
    pub id: i64,
    label: String,
    /// `×` belgisining o'rni.
    close: i32,
}

/// Joriy tab doim ko'rinadi: sig'masa boshidagilar suriladi.
pub fn tabs(state: &State, area: Area, cell_width: u32) -> Vec<Tab> {
    let labels = labels(state);
    let cw = cell_width as i32;
    let mut x = 0;
    let mut tabs: Vec<Tab> = state
        .buffers
        .iter()
        .zip(labels)
        .map(|(buffer, label)| {
            // Belgi, nom va yopish/saqlanmagan belgisi.
            let w = (width(&label) as i32 + 5) * cw + TAB_PAD * 2;
            x += w;
            Tab { x: x - w, w, id: buffer.id, label, close: x - TAB_PAD - cw }
        })
        .collect();
    let current = tabs.iter().find(|t| t.id == state.current);
    let overflow = current.map_or(0, |t| (t.x + t.w - area.w as i32).clamp(0, t.x));
    // Chapda yarim tab qolmaydi: u fayl panelining ustiga chiqib ketardi.
    let first = tabs.iter().map(|t| t.x).find(|x| *x >= overflow).unwrap_or(0);
    tabs.retain_mut(|t| {
        let visible = t.x >= first;
        t.x += area.x - first;
        t.close += area.x - first;
        visible && t.x < area.right()
    });
    tabs
}

/// Bir xil nomli fayllarga ota papkasi qo'shiladi.
fn labels(state: &State) -> Vec<String> {
    let name = |path: &str| {
        let name = path.rsplit('/').next().unwrap_or(path);
        if path.starts_with(PROPOSAL) { format!("✻ {name}") } else { name.to_owned() }
    };
    let names: Vec<String> = state.buffers.iter().map(|b| name(&b.path)).collect();
    let label = |i: usize| {
        if names[i].is_empty() {
            return "Nomsiz".to_owned();
        }
        let same = names.iter().filter(|n| **n == names[i]).count() > 1;
        let parent = state.buffers[i].path.rsplit('/').nth(1);
        match parent.filter(|_| same) {
            Some(parent) => format!("{parent}/{}", names[i]),
            None => names[i].clone(),
        }
    };
    (0..names.len()).map(label).collect()
}

pub fn tab_at(tabs: &[Tab], x: f64) -> Option<i64> {
    tabs.iter().find(|t| x >= t.x as f64 && x < (t.x + t.w) as f64).map(|t| t.id)
}

/// `×` ustida bo'lsa o'sha tab. Bosish oson bo'lsin deb belgidan sal kengroq olinadi.
pub fn close_at(tabs: &[Tab], x: f64) -> Option<i64> {
    let hit = |t: &&Tab| x >= t.close as f64 - 8.0 && x < (t.x + t.w - 2) as f64;
    tabs.iter().find(hit).map(|t| t.id)
}

/// Tugmalar va nomni macOS ustidan o'zi chizadi.
pub fn draw_titlebar(scene: &mut Scene, area: Area) {
    if area.h > 0 {
        scene.back(area.x, area.y, area.w, area.h, theme::TITLEBAR);
        scene.back(area.x, area.bottom() - 1, area.w, 1, theme::DIVIDER);
    }
}

/// `hovered` — sichqoncha qaysi tabning `×` belgisi ustida.
pub fn draw_tabs(scene: &mut Scene, area: Area, state: &State, hovered: Option<i64>) {
    let cell = scene.cell();
    let cw = cell.width as i32;
    scene.back(area.x, area.y, area.w, area.h, theme::CHROME);
    scene.back(area.x, area.bottom() - 1, area.w, 1, theme::DIVIDER);
    let y = area.y + (area.h - cell.height) as i32 / 2;
    for tab in tabs(state, area, cell.width) {
        let active = tab.id == state.current;
        let modified = state.buffers.iter().any(|b| b.id == tab.id && b.modified);
        if active {
            scene.back(tab.x, area.y, tab.w as u32, area.h, theme::BACKGROUND);
            scene.back(tab.x, area.y, tab.w as u32, 2, theme::GOLD);
        }
        let (icon, color) = icons::file(tab.label.rsplit('/').next().unwrap_or(&tab.label));
        let x = tab.x + TAB_PAD;
        scene.glyph(x, y, icon, false, false, if active { color } else { theme::MUTED });
        let style = if active { bold(theme::BRIGHT) } else { plain(theme::MUTED) };
        text(scene, x + 3 * cw, y, width(&tab.label), &tab.label, style);
        let (mark, color) = match (hovered == Some(tab.id), modified) {
            (true, _) => {
                let side = cell.height - 2;
                let left = tab.close - (side as i32 - cw) / 2;
                scene.round(left, y + 1, side, side, 5, theme::SELECTION);
                (icons::CLOSE, theme::BRIGHT)
            }
            // Saqlanmagan: nuqta, ustiga borilganda `×`ga aylanadi.
            (_, true) => ('●', theme::GOLD),
            _ => (icons::CLOSE, if active { theme::SOFT } else { theme::MUTED }),
        };
        scene.glyph(tab.close, y, mark, false, false, color);
        scene.back(tab.x + tab.w - 1, area.y + 8, 1, area.h - 16, theme::DIVIDER);
    }
}

/// Terminal tablari qatoridagi bosiladigan joy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShellTab {
    Shell(usize),
    New,
}

/// Har bir joyning chap chegarasi, kengligi va yozuvi. Ko'p bo'lsa nomlar qisqaradi.
pub fn shell_tabs(
    titles: &[&str],
    area: Area,
    cell_width: u32,
) -> Vec<(i32, i32, ShellTab, String)> {
    let cw = cell_width as i32;
    // `+` tugmasiga 3 katak; tabda nomdan tashqari raqam va oraliqlar.
    let share = (area.w as i32 / cw - 3) / titles.len().max(1) as i32;
    let room = (share - 5).clamp(0, 22) as usize;
    let mut x = area.x;
    let mut tabs = Vec::new();
    let labels = titles.iter().enumerate().map(|(i, title)| {
        let name: String = match width(title) > room {
            true if room < 3 => String::new(),
            true => title.chars().take(room - 1).chain(['…']).collect(),
            false => (*title).to_owned(),
        };
        (ShellTab::Shell(i), format!("{} {name}", i + 1).trim_end().to_owned())
    });
    for (tab, label) in labels.chain([(ShellTab::New, "+".to_owned())]) {
        let w = (width(&label) as i32 + 2) * cw;
        tabs.push((x, w, tab, label));
        x += w;
    }
    tabs
}

pub fn draw_shells(scene: &mut Scene, area: Area, titles: &[&str], active: usize) {
    let cell = scene.cell();
    let cw = cell.width as i32;
    scene.back(area.x, area.y, area.w, area.h, theme::CHROME);
    let y = area.y + (area.h - cell.height) as i32 / 2;
    for (x, w, tab, label) in shell_tabs(titles, area, cell.width) {
        let style = match tab {
            ShellTab::Shell(i) if i == active => {
                scene.back(x, area.y, w as u32, area.h, theme::BACKGROUND);
                scene.back(x, area.y, w as u32, 2, theme::GOLD);
                bold(theme::BRIGHT)
            }
            ShellTab::Shell(_) => plain(theme::MUTED),
            ShellTab::New => bold(theme::GOLD),
        };
        text(scene, x + cw, y, width(&label), &label, style);
    }
}

fn mode(name: &str) -> (&'static str, Color) {
    match name {
        "insert" => ("INSERT", theme::GREEN),
        "visual" | "visual_select" => ("VISUAL", theme::VIOLET),
        "replace" => ("REPLACE", theme::RED),
        n if n.starts_with("cmdline") => ("COMMAND", theme::TEAL),
        _ => ("NORMAL", theme::GOLD),
    }
}

pub fn draw_status(scene: &mut Scene, a: Area, ui: &Ui, state: &State, panel: Option<&str>) {
    let cell = scene.cell();
    let cw = cell.width as i32;
    scene.back(a.x, a.y, a.w, a.h, theme::CHROME);
    scene.back(a.x, a.y, a.w, 1, theme::DIVIDER);
    let y = a.y + (a.h - cell.height) as i32 / 2 + 1;

    let (label, color) = panel.map_or_else(|| mode(&ui.mode_name), |p| (p, theme::BLUE));
    let pill = (width(label) as u32 + 2) * cell.width;
    scene.back(a.x, a.y + 1, pill, a.h - 1, color);
    let mut x = text(scene, a.x + cw, y, 20, label, bold(theme::BACKGROUND)) + 2 * cw;

    let right_edge = a.right() - 12;
    let mut right = right_edge;
    let mut put_right = |scene: &mut Scene, s: &str, color: Color| {
        if !s.is_empty() {
            let start = right - width(s) as i32 * cw;
            if start > a.x + pill as i32 {
                text(scene, start, y, width(s), s, plain(color));
                right = start - 2 * cw;
            }
        }
    };
    put_right(scene, &ui.ruler, theme::SOFT);
    put_right(scene, &state.filetype, theme::MUTED);
    put_right(scene, &state.servers, theme::MUTED);
    put_right(scene, ui.showcmd.trim(), theme::VIOLET);
    put_right(scene, ui.recording.trim(), theme::RED);

    let mut put = |scene: &mut Scene, s: &str, color: Color, gap: i32| {
        let room = ((right - x) / cw).max(0) as usize;
        if room >= 4 {
            x = text(scene, x, y, room, s, plain(color)) + gap * cw;
        }
    };
    if !state.branch.is_empty() {
        put(scene, &format!("{} {}", icons::BRANCH, state.branch), theme::VIOLET, 2);
    }
    if let Some(path) = state.current_path() {
        let file = path.strip_prefix(PROPOSAL);
        let path = file.unwrap_or(path);
        let shown = path.strip_prefix(&state.cwd).map_or(path, |p| p.trim_start_matches('/'));
        let mark = if file.is_some() { "✻ " } else { "" };
        put(scene, &format!("{mark}{}", tail(shown, 60)), theme::SOFT, 2);
    }
    for (count, icon, color) in
        [(state.errors, icons::ERROR, theme::RED), (state.warnings, icons::WARNING, theme::GOLD)]
    {
        if count > 0 {
            put(scene, &format!("{icon} {count}"), color, 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nvim::note::Buffer;

    fn state(paths: &[&str], current: i64) -> State {
        let buffer =
            |(i, p): (usize, &&str)| Buffer { id: i as i64, path: p.to_string(), modified: false };
        State {
            buffers: paths.iter().enumerate().map(buffer).collect(),
            current,
            ..State::default()
        }
    }

    #[test]
    fn same_names_get_parent() {
        let s = state(&["/a/x/mod.rs", "/a/y/mod.rs", "/a/main.rs", ""], 0);
        assert_eq!(labels(&s), ["x/mod.rs", "y/mod.rs", "main.rs", "Nomsiz"]);
        let s = state(&["/a/x/mod.rs", "claude:///a/x/mod.rs"], 0);
        assert_eq!(labels(&s), ["mod.rs", "✻ mod.rs"]);
    }

    #[test]
    fn shell_tabs_fit() {
        let area = Area { x: 100, y: 0, w: 800, h: 30 };
        for count in [1, 2, 5, 12] {
            let titles = vec!["cargo run --release -- papka"; count];
            let tabs = shell_tabs(&titles, area, 10);
            assert_eq!(tabs.len(), count + 1);
            assert_eq!(tabs[count].2, ShellTab::New);
            assert!(tabs.windows(2).all(|t| t[0].0 + t[0].1 == t[1].0));
            assert!(tabs[count].0 + tabs[count].1 <= area.right(), "{count}");
        }
        assert_eq!(shell_tabs(&["zsh"], area, 10)[0].3, "1 zsh");
    }

    #[test]
    fn current_tab_is_always_visible() {
        let paths: Vec<String> = (0..30).map(|i| format!("/p/file{i}.rs")).collect();
        let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        let area = Area { x: 100, y: 0, w: 800, h: 37 };
        for current in [0, 15, 29] {
            let tabs = tabs(&state(&paths, current), area, 10);
            let tab = tabs.iter().find(|t| t.id == current).unwrap();
            assert!(tab.x >= area.x && tab.x + tab.w <= area.right());
            assert_eq!(tab_at(&tabs, tab.x as f64 + 1.0), Some(current));
            assert_eq!(close_at(&tabs, tab.x as f64 + 1.0), None);
            assert_eq!(close_at(&tabs, tab.close as f64 + 5.0), Some(current));
            assert!(tabs.iter().all(|t| t.x >= area.x && t.close < t.x + t.w));
        }
    }
}
