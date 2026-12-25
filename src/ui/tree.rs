//! Fayl paneli. Disk va git alohida threadda o'qiladi, natija tayyor ro'yxat bo'lib keladi.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Sender};
use std::{fs, thread};

use winit::event_loop::EventLoopProxy;

use super::input::{self, Edit};
use super::{icons, plain, scroll_to, text};
use crate::app::Wake;
use crate::layout::Area;
use crate::render::{Color, Scene};
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Git {
    New,
    Changed,
    Conflict,
    Ignored,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub dir: bool,
    pub open: bool,
    pub git: Option<Git>,
}

struct Request {
    number: u64,
    root: PathBuf,
    open: HashSet<PathBuf>,
}

/// Matn so'raladigan amal: yangi fayl yoki nomini o'zgartirish.
enum Prompt {
    Create { dir: PathBuf, text: String },
    Rename { from: PathBuf, text: String },
    Delete(PathBuf),
}

/// Panel ilovadan nima so'raydi.
#[derive(Debug, PartialEq)]
pub enum Ask {
    Nothing,
    Open(PathBuf),
    /// Oxiri `/` bo'lsa papka.
    Create(String),
    Move(PathBuf, PathBuf),
    /// Savatga.
    Delete(PathBuf),
    Leave,
    Menu,
}

pub struct Tree {
    root: PathBuf,
    open: HashSet<PathBuf>,
    rows: Vec<Row>,
    selected: PathBuf,
    top: usize,
    visible: usize,
    current: Option<PathBuf>,
    prompt: Option<Prompt>,
    /// Oxirgi so'rov raqami: undan oldingi javoblar eskirgan.
    asked: Cell<u64>,
    worker: Sender<Request>,
}

impl Tree {
    pub fn new(root: PathBuf, wake: EventLoopProxy<Wake>) -> Tree {
        let (worker, requests) = mpsc::channel::<Request>();
        thread::spawn(move || {
            let mut git = HashMap::new();
            while let Ok(mut request) = requests.recv() {
                // Yig'ilib qolgan so'rovlardan faqat oxirgisi kerak.
                while let Ok(newer) = requests.try_recv() {
                    request = newer;
                }
                // Avval eski git holati bilan darhol, git javob bergach yana bir marta.
                let first = list(&request.root, &request.open, &git);
                if wake.send_event(Wake::Tree(request.number, first.clone())).is_err() {
                    return;
                }
                git = git_status(&request.root);
                let second = list(&request.root, &request.open, &git);
                if second != first {
                    let _ = wake.send_event(Wake::Tree(request.number, second));
                }
            }
        });
        let tree = Tree {
            selected: PathBuf::new(),
            root,
            open: HashSet::new(),
            rows: Vec::new(),
            top: 0,
            visible: 1,
            current: None,
            prompt: None,
            asked: Cell::new(0),
            worker,
        };
        tree.refresh();
        tree
    }

    /// Nom yozilyapti: harflar buyruq emas.
    /// Savol ham, matn maydoni ham ochiq emas.
    pub fn idle(&self) -> bool {
        self.prompt.is_none()
    }

    pub fn typing(&self) -> bool {
        matches!(self.prompt, Some(Prompt::Create { .. } | Prompt::Rename { .. }))
    }

    pub fn refresh(&self) {
        let number = self.asked.get() + 1;
        self.asked.set(number);
        let request = Request { number, root: self.root.clone(), open: self.open.clone() };
        let _ = self.worker.send(request);
    }

    pub fn set_root(&mut self, root: PathBuf) {
        if self.root != root {
            self.root = root;
            self.open.clear();
            self.refresh();
        }
    }

    pub fn loaded(&mut self, number: u64, rows: Vec<Row>) {
        // Tanlangan fayl yo'qolgan bo'lsa, tanlov taxminan o'sha joyda qoladi. Eskirgan
        // ro'yxatda u hali bo'lmasligi mumkin: unda tanlovga tegilmaydi.
        let index = self.index();
        self.rows = rows;
        if number == self.asked.get() && self.selected_row().is_none() {
            self.select(index);
        }
    }

    /// Editordagi fayl: ota papkalari ochiladi va tanlanadi.
    pub fn follow(&mut self, path: Option<&str>) {
        let path = path.map(PathBuf::from);
        if self.current == path {
            return;
        }
        self.current = path;
        let Some(path) = &self.current else { return };
        if !path.starts_with(&self.root) {
            return;
        }
        self.selected.clone_from(path);
        let parents = path.ancestors().skip(1).take_while(|p| *p != self.root);
        let before = self.open.len();
        self.open.extend(parents.map(Path::to_owned));
        if self.open.len() != before {
            self.refresh();
        }
        let index = self.index();
        scroll_to(&mut self.top, index, self.visible);
    }

    /// Amallar faqat shu qatorga tegadi: tanlangani ro'yxatda bo'lmasa, boshqasiga emas.
    fn selected_row(&self) -> Option<&Row> {
        self.rows.iter().find(|r| r.path == self.selected)
    }

    fn index(&self) -> usize {
        self.rows.iter().position(|r| r.path == self.selected).unwrap_or(self.top)
    }

    fn select(&mut self, index: usize) {
        let index = index.min(self.rows.len().saturating_sub(1));
        if let Some(row) = self.rows.get(index) {
            self.selected.clone_from(&row.path);
            scroll_to(&mut self.top, index, self.visible);
        }
    }

    fn toggle(&mut self, path: &Path) {
        if !self.open.remove(path) {
            self.open.insert(path.to_owned());
        }
        self.refresh();
    }

    fn activate(&mut self) -> Ask {
        match self.selected_row().cloned() {
            Some(row) if row.dir => {
                self.toggle(&row.path);
                Ask::Nothing
            }
            Some(row) => Ask::Open(row.path),
            None => Ask::Nothing,
        }
    }

    pub fn wheel(&mut self, lines: i32) {
        let last = self.rows.len().saturating_sub(self.visible);
        self.top = self.top.saturating_add_signed(-lines as isize).min(last);
    }

    /// `y` — panel ichidagi balandlik.
    pub fn click(&mut self, y: f64, cell: u32) -> Ask {
        self.prompt = None;
        let row = (y - HEADER as f64 - cell as f64) / cell as f64;
        let index = self.top + row.max(0.0) as usize;
        if row < 0.0 || index >= self.rows.len() {
            return Ask::Nothing;
        }
        self.selected.clone_from(&self.rows[index].path);
        self.activate()
    }

    pub fn key(&mut self, edit: Edit) -> Ask {
        if let Some(Prompt::Delete(path)) = &self.prompt {
            // Faqat aniq "ha" o'chiradi; tasodifiy klavish yoki `Enter` — yo'q.
            let yes = edit == Edit::Text("h".into());
            let ask = if yes { Ask::Delete(path.clone()) } else { Ask::Nothing };
            if edit != Edit::None {
                self.prompt = None;
            }
            return ask;
        }
        if let Some(Prompt::Create { text, .. } | Prompt::Rename { text, .. }) = &mut self.prompt {
            input::apply(text, &edit);
            return match edit {
                Edit::Escape => {
                    self.prompt = None;
                    Ask::Nothing
                }
                Edit::Enter => finish(self.prompt.take()),
                _ => Ask::Nothing,
            };
        }
        let index = self.index();
        let row = self.selected_row().cloned();
        match edit {
            Edit::Down => self.select(index + 1),
            Edit::Up => self.select(index.saturating_sub(1)),
            Edit::PageDown => self.select(index + self.visible / 2),
            Edit::PageUp => self.select(index.saturating_sub(self.visible / 2)),
            Edit::Enter | Edit::Right => return self.activate(),
            Edit::Left => self.fold(row),
            Edit::Escape => return Ask::Leave,
            Edit::Text(t) => match t.as_str() {
                "j" => self.select(index + 1),
                "k" => self.select(index.saturating_sub(1)),
                "g" => self.select(0),
                "G" => self.select(usize::MAX),
                "l" | "o" => return self.activate(),
                "h" => self.fold(row),
                "R" => self.refresh(),
                " " => return Ask::Menu,
                "n" | "a" => self.create(),
                "d" => self.prompt = row.map(|r| Prompt::Delete(r.path)),
                "r" => {
                    self.prompt = row.map(|r| Prompt::Rename { from: r.path, text: r.name });
                }
                _ => {}
            },
            _ => {}
        }
        Ask::Nothing
    }

    /// Yangi fayl nomini tanlangan joydagi papka uchun so'raydi.
    pub fn create(&mut self) {
        let dir = match self.selected_row() {
            Some(r) if r.dir && r.open => r.path.clone(),
            _ if self.selected != self.root && self.selected.starts_with(&self.root) => {
                self.selected.parent().unwrap_or(&self.root).to_owned()
            }
            _ => self.root.clone(),
        };
        self.prompt = Some(Prompt::Create { dir, text: String::new() });
    }

    /// Ochiq papkani yopadi, aks holda ota papkaga chiqadi.
    fn fold(&mut self, row: Option<Row>) {
        let Some(row) = row else { return };
        if row.dir && row.open {
            self.toggle(&row.path);
        } else if let Some(parent) = row.path.parent().filter(|p| *p != self.root) {
            self.selected = parent.to_owned();
            let index = self.index();
            self.select(index);
        }
    }

    pub fn draw(&mut self, scene: &mut Scene, a: Area, focused: bool) {
        let cell = scene.cell();
        scene.back(a.x, a.y, a.w, a.h, theme::CHROME);
        scene.back(a.right() - 1, a.y, 1, a.h, theme::DIVIDER);
        let cols = (a.w.saturating_sub(PAD * 2) / cell.width) as usize;
        let x = a.x + PAD as i32;
        let title = self.root.file_name().unwrap_or(self.root.as_os_str()).to_string_lossy();
        text(scene, x, a.y + HEADER / 2, cols, &title.to_uppercase(), super::bold(theme::MUTED));

        let first = a.y + HEADER + cell.height as i32;
        self.visible = ((a.bottom() - first).max(0) as u32 / cell.height) as usize;
        // Panel yopiq turganda balandlik noma'lum edi: bo'sh joy qolmasin.
        self.top = self.top.min(self.rows.len().saturating_sub(self.visible));
        for (i, row) in self.rows.iter().enumerate().skip(self.top).take(self.visible) {
            let y = first + ((i - self.top) as u32 * cell.height) as i32;
            let selected = row.path == self.selected;
            if selected {
                let color = if focused { theme::SELECTION } else { [0x2a, 0x35, 0x58, 0x66] };
                scene.round(a.x + 4, y, a.w - 9, cell.height, 5, color);
            }
            if let Some(Prompt::Rename { from, text }) = &self.prompt
                && *from == row.path
            {
                let left = x + (row.depth as u32 * 2 * cell.width) as i32;
                input::draw(scene, left, y, cols.saturating_sub(row.depth * 2), text);
                continue;
            }
            draw_row(scene, x, y, cols, row, self.current.as_deref() == Some(&row.path));
        }
        if let Some(Prompt::Create { dir, text: name }) = &self.prompt {
            let shown = dir.strip_prefix(&self.root).unwrap_or(dir).to_string_lossy();
            let h = cell.height * 2 + 16;
            let area = prompt_area(a, h);
            super::float(scene, area);
            let label = format!("Yangi: {shown}/");
            text(scene, x + 4, area.y + 6, cols - 1, &label, plain(theme::MUTED));
            input::draw(scene, x + 4, area.y + 8 + cell.height as i32, cols - 1, name);
        }
        if let Some(Prompt::Delete(path)) = &self.prompt {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let area = prompt_area(a, cell.height * 2 + 16);
            super::float(scene, area);
            let dir = self.selected_row().is_some_and(|r| r.dir);
            let slash = if dir { "/" } else { "" };
            let name = super::tail(&format!("{name}{slash}"), cols.saturating_sub(15));
            let label = format!("{name} o'chirilsinmi?");
            text(scene, x + 4, area.y + 6, cols - 1, &label, plain(theme::FOREGROUND));
            let y = area.y + 8 + cell.height as i32;
            text(scene, x + 4, y, cols - 1, "(H)a, [Y]o'q", super::bold(theme::GOLD));
        }
    }
}

/// Panel pastidagi savol oynasi.
fn prompt_area(a: Area, h: u32) -> Area {
    Area { x: a.x + 6, y: a.bottom() - h as i32 - 8, w: a.w - 13, h }
}

const HEADER: i32 = 12;
const PAD: u32 = 10;

fn finish(prompt: Option<Prompt>) -> Ask {
    match prompt {
        Some(Prompt::Create { dir, text }) if !text.trim_matches('/').is_empty() => {
            Ask::Create(format!("{}/{}", dir.display(), text.trim_start_matches('/')))
        }
        Some(Prompt::Rename { from, text }) => {
            let to = from.with_file_name(text.trim_end_matches('/'));
            if text.trim_matches('/').is_empty() || to == from {
                return Ask::Nothing;
            }
            Ask::Move(from, to)
        }
        _ => Ask::Nothing,
    }
}

fn draw_row(scene: &mut Scene, x: i32, y: i32, cols: usize, row: &Row, current: bool) {
    let cell = scene.cell().width as i32;
    let color: Color = match row.git {
        Some(Git::New) => theme::GREEN,
        Some(Git::Changed) => theme::BLUE,
        Some(Git::Conflict) => theme::RED,
        Some(Git::Ignored) => theme::MUTED,
        None if current => theme::BRIGHT,
        None => theme::SOFT,
    };
    let left = x + (row.depth as i32 * 2) * cell;
    let (icon, icon_color) = match (row.dir, row.open) {
        (true, true) => (icons::FOLDER_OPEN, theme::BLUE),
        (true, false) => (icons::FOLDER, theme::BLUE),
        _ => icons::file(&row.name),
    };
    let faded = row.git == Some(Git::Ignored);
    scene.glyph(left, y, icon, false, false, if faded { theme::MUTED } else { icon_color });
    let room = cols.saturating_sub(row.depth * 2 + 3);
    let style = super::Text { color, bold: current, italic: false };
    text(scene, left + 3 * cell, y, room, &row.name, style);
}

fn list(root: &Path, open: &HashSet<PathBuf>, git: &HashMap<PathBuf, Git>) -> Vec<Row> {
    let mut rows = Vec::new();
    walk(root, 0, false, open, git, &mut rows);
    rows
}

fn walk(
    dir: &Path,
    depth: usize,
    ignored: bool,
    open: &HashSet<PathBuf>,
    git: &HashMap<PathBuf, Git>,
    rows: &mut Vec<Row>,
) {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut entries: Vec<_> = entries
        .filter(|e| e.file_name() != ".git")
        .map(|e| {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            // Symlink papkaga ko'rsatsa ham ochiladi, lekin faqat foydalanuvchi ochsa.
            (!path.is_dir(), name.to_lowercase(), name, path)
        })
        .collect();
    entries.sort();
    for (file, _, name, path) in entries {
        let is_open = !file && open.contains(&path);
        let status = if ignored { Some(Git::Ignored) } else { git.get(&path).copied() };
        rows.push(Row { path: path.clone(), name, depth, dir: !file, open: is_open, git: status });
        if is_open {
            walk(&path, depth + 1, status == Some(Git::Ignored), open, git, rows);
        }
    }
}

fn git_status(root: &Path) -> HashMap<PathBuf, Git> {
    let git = |args: &[&str]| {
        let out = Command::new("git").arg("-C").arg(root).args(args).output().ok()?;
        out.status.success().then_some(out.stdout)
    };
    let Some(top) = git(&["rev-parse", "--show-toplevel"]) else { return HashMap::new() };
    let top = PathBuf::from(String::from_utf8_lossy(&top).trim_end());
    let out = git(&["status", "--porcelain", "-z", "--ignored"]).unwrap_or_default();
    parse_status(&top, &String::from_utf8_lossy(&out))
}

/// `git status --porcelain -z`. O'zgarish ota papkalarga ham ko'chadi.
fn parse_status(top: &Path, out: &str) -> HashMap<PathBuf, Git> {
    let mut found = HashMap::new();
    let mut entries = out.split('\0').filter(|e| e.len() > 3);
    while let Some(entry) = entries.next() {
        let (code, path) = entry.split_at(3);
        let code = &code[..2];
        if code.contains(['R', 'C']) {
            // Keyingi yozuv — eski nomi.
            entries.next();
        }
        let status = match code {
            "!!" => Git::Ignored,
            "??" | "A " | "AM" => Git::New,
            "UU" | "AA" | "DD" | "AU" | "UA" | "DU" | "UD" => Git::Conflict,
            _ => Git::Changed,
        };
        let path = top.join(path.trim_end_matches('/'));
        if status != Git::Ignored {
            for parent in path.ancestors().skip(1).take_while(|p| p.starts_with(top) && *p != top) {
                found.entry(parent.to_owned()).or_insert(Git::Changed);
            }
        }
        found.insert(path, status);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_marks_files_and_parents() {
        let out = " M src/a.rs\0?? new/\0R  b.txt\0old.txt\0!! target/\0UU c.rs\0";
        let s = parse_status(Path::new("/r"), out);
        let get = |p: &str| s.get(Path::new(p)).copied();
        assert_eq!(get("/r/src/a.rs"), Some(Git::Changed));
        assert_eq!(get("/r/src"), Some(Git::Changed));
        assert_eq!(get("/r/new"), Some(Git::New));
        assert_eq!(get("/r/b.txt"), Some(Git::Changed));
        assert_eq!(get("/r/old.txt"), None);
        assert_eq!(get("/r/target"), Some(Git::Ignored));
        assert_eq!(get("/r/c.rs"), Some(Git::Conflict));
        assert_eq!(get("/r"), None);
    }

    #[test]
    fn prompt_builds_paths() {
        let dir = PathBuf::from("/r/src");
        let create =
            |text: &str| finish(Some(Prompt::Create { dir: dir.clone(), text: text.into() }));
        assert_eq!(create("a/b.rs"), Ask::Create("/r/src/a/b.rs".into()));
        assert_eq!(create("yangi/"), Ask::Create("/r/src/yangi/".into()));
        assert_eq!(create(""), Ask::Nothing);
        let rename =
            |text: &str| finish(Some(Prompt::Rename { from: "/r/a.rs".into(), text: text.into() }));
        assert_eq!(rename("b.rs"), Ask::Move("/r/a.rs".into(), "/r/b.rs".into()));
        assert_eq!(rename("a.rs"), Ask::Nothing);
        assert_eq!(rename(""), Ask::Nothing);
    }

    #[test]
    fn stale_list_does_not_move_the_selection() {
        let (worker, _requests) = mpsc::channel();
        let row = |path: &str| Row {
            path: path.into(),
            name: path.rsplit('/').next().unwrap().into(),
            depth: 0,
            dir: false,
            open: false,
            git: None,
        };
        let mut tree = Tree {
            root: "/r".into(),
            open: HashSet::new(),
            rows: vec![row("/r/a")],
            selected: "/r/a".into(),
            top: 0,
            visible: 5,
            current: None,
            prompt: None,
            asked: Cell::new(1),
            worker,
        };
        tree.follow(Some("/r/yangi/b"));
        assert_eq!(tree.asked.get(), 2);
        tree.loaded(1, vec![row("/r/a")]);
        assert_eq!(tree.selected, Path::new("/r/yangi/b"));
        // Tanlangani hali ro'yxatda yo'q: nom o'zgartirish boshqa faylga tushmaydi.
        tree.key(Edit::Text("r".into()));
        assert!(!tree.typing());
        assert_eq!(tree.key(Edit::Enter), Ask::Nothing);
        tree.loaded(2, vec![row("/r/a"), row("/r/yangi/b")]);
        assert_eq!(tree.key(Edit::Enter), Ask::Open("/r/yangi/b".into()));
        // Haqiqatan o'chgan bo'lsa, tanlov yaqin qatorga o'tadi.
        tree.loaded(2, vec![row("/r/a")]);
        assert_eq!(tree.selected, Path::new("/r/a"));
    }

    #[test]
    fn delete_needs_an_explicit_yes() {
        let (worker, _requests) = mpsc::channel();
        let mut tree = Tree {
            root: "/r".into(),
            open: HashSet::new(),
            rows: vec![Row {
                path: "/r/a".into(),
                name: "a".into(),
                depth: 0,
                dir: false,
                open: false,
                git: None,
            }],
            selected: "/r/a".into(),
            top: 0,
            visible: 5,
            current: None,
            prompt: None,
            asked: Cell::new(0),
            worker,
        };
        let key = |k: &str| Edit::Text(k.into());
        for no in [key("y"), key("d"), key("x"), Edit::Enter, Edit::Escape] {
            assert_eq!(tree.key(key("d")), Ask::Nothing);
            assert_eq!(tree.key(no), Ask::Nothing);
            assert!(tree.prompt.is_none());
        }
        tree.key(key("d"));
        // Shift'ning o'zi savolni yopmaydi.
        assert_eq!(tree.key(Edit::None), Ask::Nothing);
        assert_eq!(tree.key(key("h")), Ask::Delete("/r/a".into()));
    }
}
