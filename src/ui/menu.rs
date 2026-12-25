//! Leader (`Space`): bosiladigan klavishlar va amallar. Ro'yxati `?` bilan ko'rinadi.

use super::input::Edit;
use super::{bold, plain, text, width};
use crate::layout::Area;
use crate::render::Scene;
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Files,
    Grep,
    ToggleTree,
    ToggleTerminal,
    NewTerminal,
    NewFile,
    Claude,
    /// Ichki Lua modulidagi funksiya: `modul.funksiya`.
    Lua(&'static str),
}

pub struct Entry {
    key: &'static str,
    label: &'static str,
    target: Target,
}

enum Target {
    Do(Action),
    Group(&'static [Entry]),
}

const fn run(key: &'static str, label: &'static str, action: Action) -> Entry {
    Entry { key, label, target: Target::Do(action) }
}

const fn lua(key: &'static str, label: &'static str, function: &'static str) -> Entry {
    run(key, label, Action::Lua(function))
}

const fn group(key: &'static str, label: &'static str, entries: &'static [Entry]) -> Entry {
    Entry { key, label, target: Target::Group(entries) }
}

static ROOT: &[Entry] = &[
    run(" ", "Fayl topish", Action::Files),
    run("/", "Matn qidirish", Action::Grep),
    lua(",", "Ochiq fayllar", "actions.buffers"),
    run("e", "Fayl paneli", Action::ToggleTree),
    run("t", "Terminal", Action::ToggleTerminal),
    group(
        "a",
        "AI",
        &[
            run("a", "Claude paneli", Action::Claude),
            lua("s", "Claude'ga yuborish", "claude.send"),
            lua("e", "Kodni o'zgartirish", "rewrite.start"),
        ],
    ),
    group(
        "n",
        "Yangi",
        &[run("n", "Fayl", Action::NewFile), run("t", "Terminal", Action::NewTerminal)],
    ),
    group(
        "b",
        "Tab",
        &[
            lua("b", "Oldingi faylga qaytish", "actions.buffer_other"),
            lua("d", "Yopish", "actions.buffer_close"),
            lua("o", "Boshqalarini yopish", "actions.buffer_only"),
        ],
    ),
    group(
        "c",
        "Kod",
        &[
            lua("a", "Tuzatish takliflari", "actions.code_action"),
            lua("r", "Nomini o'zgartirish", "actions.rename"),
            lua("f", "Formatlash", "actions.format"),
            lua("d", "Shu qatordagi xato", "actions.line_diagnostic"),
        ],
    ),
    group(
        "f",
        "Fayl",
        &[
            run("f", "Topish", Action::Files),
            lua("r", "Oxirgi fayllar", "actions.recent"),
            lua("s", "Saqlash", "actions.save"),
        ],
    ),
    group(
        "g",
        "Git",
        &[
            lua("d", "Diff (yonma-yon)", "git.diff"),
            lua("s", "O'zgargan fayllar", "git.changed"),
            lua("r", "O'zgarishni qaytarish", "git.reset_hunk"),
        ],
    ),
    group(
        "s",
        "Qidirish",
        &[
            run("g", "Matn", Action::Grep),
            lua("s", "Funksiya va klasslar", "actions.symbols"),
            lua("r", "Ishlatilgan joylar", "actions.references"),
        ],
    ),
    group(
        "u",
        "Ko'rinish",
        &[
            lua("a", "AI takliflari", "ai.toggle"),
            lua("h", "Tur maslahatlari", "actions.toggle_hints"),
            lua("w", "Qatorni o'rash", "actions.toggle_wrap"),
            lua("n", "Nisbiy raqamlar", "actions.toggle_numbers"),
        ],
    ),
    group(
        "w",
        "Oyna",
        &[
            lua("|", "O'ngga bo'lish", "actions.split_right"),
            lua("-", "Pastga bo'lish", "actions.split_below"),
            lua("w", "Keyingisiga o'tish", "actions.window_next"),
            lua("h", "Chapga o'tish", "actions.window_left"),
            lua("j", "Pastga o'tish", "actions.window_down"),
            lua("k", "Tepaga o'tish", "actions.window_up"),
            lua("l", "O'ngga o'tish", "actions.window_right"),
            lua("d", "Yopish", "actions.window_close"),
        ],
    ),
    group(
        "x",
        "Xatolar",
        &[
            lua("x", "Hammasi", "actions.diagnostics"),
            lua("b", "Shu fayldagi", "actions.diagnostics_buffer"),
        ],
    ),
    lua("q", "Chiqish", "actions.quit"),
];

pub struct Menu {
    /// Holat qatoridagi bosilgan klavishlar.
    pub path: String,
    pub shown: bool,
    title: &'static str,
    entries: &'static [Entry],
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Stay,
    Close,
    Run(Action),
}

impl Menu {
    pub fn new() -> Menu {
        Menu { path: "SPACE".into(), shown: false, title: "", entries: ROOT }
    }

    pub fn key(&mut self, edit: &Edit) -> Outcome {
        match edit {
            Edit::Text(t) if t == "?" => {
                self.shown = !self.shown;
                Outcome::Stay
            }
            Edit::Text(t) => match self.entries.iter().find(|e| e.key == t) {
                Some(Entry { target: Target::Do(action), .. }) => Outcome::Run(*action),
                Some(Entry { target: Target::Group(entries), label, .. }) => {
                    (self.title, self.entries) = (label, entries);
                    self.path = format!("SPACE {t}");
                    Outcome::Stay
                }
                None => Outcome::Close,
            },
            Edit::Backspace => {
                *self = Menu { shown: self.shown, ..Menu::new() };
                Outcome::Stay
            }
            // Shift yoki Ctrl'ning o'zi menyuni yopmaydi.
            Edit::None => Outcome::Stay,
            _ => Outcome::Close,
        }
    }

    pub fn draw(&self, scene: &mut Scene, screen: (u32, u32), bottom: i32) {
        if !self.shown {
            return;
        }
        let cell = scene.cell();
        let (cw, ch) = (cell.width as i32, cell.height as i32);
        let widest = self.entries.iter().map(|e| width(e.label)).max().unwrap_or(0);
        let (rows, columns) = (self.entries.len().min(7), self.entries.len().div_ceil(7));
        let column = (widest as i32 + 7) * cw;
        let title = if self.title.is_empty() { 0 } else { ch + 4 };
        let area = Area {
            w: (column * columns as i32) as u32 + 16,
            h: (rows as i32 * ch + title) as u32 + 20,
            ..Area::default()
        };
        let area = Area {
            x: (screen.0 as i32 - area.w as i32 - 16).max(0),
            y: (bottom - area.h as i32 - 14).max(0),
            ..area
        };
        super::float(scene, area);
        if title > 0 {
            text(scene, area.x + 16, area.y + 10, 40, self.title, bold(theme::GOLD));
        }
        for (i, entry) in self.entries.iter().enumerate() {
            let x = area.x + 16 + (i / 7) as i32 * column;
            let y = area.y + 10 + title + (i % 7) as i32 * ch;
            let key = if entry.key == " " { "␣" } else { entry.key };
            text(scene, x, y, 2, key, bold(theme::GOLD));
            let end = text(scene, x + 3 * cw, y, widest, entry.label, plain(theme::FOREGROUND));
            if matches!(entry.target, Target::Group(_)) {
                text(scene, end + cw / 2, y, 1, "›", plain(theme::MUTED));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn visit(entries: &[Entry], check: &mut impl FnMut(&Entry)) {
        let keys: HashSet<_> = entries.iter().map(|e| e.key).collect();
        assert_eq!(keys.len(), entries.len(), "takror klavish");
        for entry in entries {
            check(entry);
            if let Target::Group(inner) = entry.target {
                visit(inner, check);
            }
        }
    }

    #[test]
    fn keys_are_unique_and_lua_functions_exist() {
        visit(ROOT, &mut |entry| {
            if let Target::Do(Action::Lua(function)) = entry.target {
                let (module, name) = function.split_once('.').unwrap();
                let path = format!("{}/nvim/lua/qalam/{module}.lua", env!("CARGO_MANIFEST_DIR"));
                let code = std::fs::read_to_string(path).unwrap();
                assert!(code.contains(&format!("function M.{name}(")), "{function}");
            }
        });
    }

    #[test]
    fn walks_groups() {
        let mut menu = Menu::new();
        let key = |k: &str| Edit::Text(k.into());
        assert_eq!(menu.key(&key("g")), Outcome::Stay);
        assert_eq!(menu.key(&key("d")), Outcome::Run(Action::Lua("git.diff")));
        assert_eq!(menu.key(&Edit::Backspace), Outcome::Stay);
        assert_eq!(menu.key(&key(" ")), Outcome::Run(Action::Files));
        assert_eq!(menu.key(&key("z")), Outcome::Close);
    }

    #[test]
    fn list_is_shown_only_when_asked() {
        let mut menu = Menu::new();
        let key = |k: &str| Edit::Text(k.into());
        assert!(!menu.shown);
        menu.key(&key("g"));
        assert_eq!((menu.shown, menu.path.as_str()), (false, "SPACE g"));
        assert_eq!(menu.key(&key("?")), Outcome::Stay);
        menu.key(&Edit::Backspace);
        assert_eq!((menu.shown, menu.path.as_str()), (true, "SPACE"));
    }
}
