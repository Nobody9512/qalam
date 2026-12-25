//! Tanlash oynasi: fayllar, matn qidiruvi va nvim bergan ro'yxatlar.
//!
//! Qidirish o'z threadida: UI thread faqat tayyor natijani chizadi.

use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use winit::event_loop::EventLoopProxy;

use super::input::{self, Edit};
use super::{bold, fuzzy, icons, marked, plain, scroll_to, text, width};
use crate::app::Wake;
use crate::layout::Area;
use crate::nvim::note::Item;
use crate::render::Scene;
use crate::theme;

const SHOWN: usize = 300;
const PREVIEW_BYTES: u64 = 256 * 1024;

pub enum Source {
    Files,
    Grep,
    Items(Vec<Item>),
}

#[derive(Debug)]
pub struct Hit {
    pub item: Item,
    /// Boshlang'ich ro'yxatdagi o'rni.
    pub index: usize,
    marks: Vec<u32>,
}

#[derive(Debug)]
pub enum Reply {
    Results { query: u64, hits: Vec<Hit>, total: usize },
    Preview { path: String, lines: Vec<String> },
    Failed(String),
}

enum Job {
    Query(u64, String),
    Preview(String),
}

#[derive(Debug)]
pub enum Outcome {
    Open(Item),
    /// nvim ro'yxatidan: 1 dan boshlanadi, 0 — bekor.
    Picked(usize),
    Close,
    /// Natija hali kelmagan: Enter uni kutadi.
    Wait,
}

pub struct Picker {
    pub id: u64,
    title: String,
    query: String,
    sent: u64,
    /// Natijasi kelgan oxirgi so'rov.
    answered: u64,
    enter: bool,
    hits: Vec<Hit>,
    total: usize,
    selected: usize,
    top: usize,
    visible: usize,
    /// nvim tanlovni kutyapti.
    from_nvim: bool,
    has_preview: bool,
    preview: Option<(String, Vec<String>)>,
    error: Option<String>,
    jobs: Sender<Job>,
    /// Ishlab turgan `rg`: yangi so'rov kelganda to'xtatiladi.
    running: Arc<Mutex<Option<Child>>>,
}

impl Picker {
    pub fn new(title: &str, source: Source, wake: EventLoopProxy<Wake>) -> Picker {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let from_nvim = matches!(source, Source::Items(_));
        let has_preview = match &source {
            Source::Items(items) => items.iter().any(|i| i.path.is_some()),
            _ => true,
        };
        let (jobs, rx) = mpsc::channel();
        let running = Arc::new(Mutex::new(None));
        let worker = Worker { id, wake, running: running.clone() };
        thread::spawn(move || worker.run(source, rx));
        let mut picker = Picker {
            id,
            title: title.to_owned(),
            query: String::new(),
            sent: 0,
            answered: 0,
            enter: false,
            hits: Vec::new(),
            total: 0,
            selected: 0,
            top: 0,
            visible: 1,
            from_nvim,
            has_preview,
            preview: None,
            error: None,
            jobs,
            running,
        };
        picker.search();
        picker
    }

    fn search(&mut self) {
        self.stop();
        self.sent += 1;
        let _ = self.jobs.send(Job::Query(self.sent, self.query.clone()));
    }

    fn stop(&self) {
        if let Some(child) = self.running.lock().unwrap().as_mut() {
            let _ = child.kill();
        }
    }

    /// Kutib turgan Enter shu yerda bajariladi.
    pub fn reply(&mut self, reply: Reply) -> Option<Outcome> {
        match reply {
            Reply::Results { query, hits, total } if query == self.sent => {
                (self.hits, self.total) = (hits, total);
                (self.selected, self.top) = (0, 0);
                self.answered = query;
                self.request_preview();
            }
            Reply::Results { .. } => {}
            Reply::Preview { path, lines } => self.preview = Some((path, lines)),
            Reply::Failed(error) => {
                self.error = Some(error);
                self.answered = self.sent;
            }
        }
        if self.answered != self.sent {
            return None;
        }
        std::mem::take(&mut self.enter).then(|| self.choose()).flatten()
    }

    pub fn waiting(&self) -> bool {
        self.enter
    }

    fn request_preview(&mut self) {
        let path = self.hits.get(self.selected).and_then(|h| h.item.path.clone());
        if let Some(path) = path.filter(|_| self.has_preview)
            && self.preview.as_ref().is_none_or(|(shown, _)| *shown != path)
        {
            let _ = self.jobs.send(Job::Preview(path));
        }
    }

    fn select(&mut self, index: usize) {
        self.selected = index.min(self.hits.len().saturating_sub(1));
        scroll_to(&mut self.top, self.selected, self.visible);
        self.request_preview();
    }

    pub fn wheel(&mut self, lines: i32) {
        self.select(self.selected.saturating_add_signed(-lines as isize));
    }

    fn cancel(&self) -> Outcome {
        if self.from_nvim { Outcome::Picked(0) } else { Outcome::Close }
    }

    fn choose(&self) -> Option<Outcome> {
        let hit = self.hits.get(self.selected)?;
        Some(match self.from_nvim {
            true => Outcome::Picked(hit.index + 1),
            false => Outcome::Open(hit.item.clone()),
        })
    }

    pub fn key(&mut self, edit: Edit) -> Option<Outcome> {
        // `Space Space` ortidan ortiqcha bosilgan bo'shliqlar so'rovga tushmaydi.
        if self.query.is_empty() && matches!(&edit, Edit::Text(t) if t.trim().is_empty()) {
            return None;
        }
        if input::apply(&mut self.query, &edit) {
            self.search();
            return None;
        }
        match edit {
            Edit::Escape => return Some(self.cancel()),
            Edit::Enter if self.answered != self.sent => {
                self.enter = true;
                return Some(Outcome::Wait);
            }
            Edit::Enter => return self.choose(),
            Edit::Down | Edit::Tab => self.select(self.selected + 1),
            Edit::Up => self.select(self.selected.saturating_sub(1)),
            Edit::PageDown => self.select(self.selected + self.visible),
            Edit::PageUp => self.select(self.selected.saturating_sub(self.visible)),
            _ => {}
        }
        None
    }

    fn area(&self, screen: (u32, u32), cell: (u32, u32)) -> Area {
        let (w, h) = screen;
        let wide = if self.has_preview { 160 } else { 80 };
        let aw = (cell.0 * wide).min(w * 9 / 10);
        let ah = (cell.1 * if self.has_preview { 30 } else { 16 }).min(h * 8 / 10);
        Area { x: (w - aw) as i32 / 2, y: (h - ah) as i32 * 2 / 5, w: aw, h: ah }
    }

    /// Oynadan tashqariga bosilsa yopiladi, qatorga bosilsa tanlanadi.
    pub fn click(
        &mut self,
        x: f64,
        y: f64,
        screen: (u32, u32),
        cell: (u32, u32),
    ) -> Option<Outcome> {
        let area = self.area(screen, cell);
        if !area.contains(x, y) {
            return Some(self.cancel());
        }
        let row = (y - (area.y + list_top(cell.1)) as f64) / cell.1 as f64;
        let index = self.top + row.max(0.0) as usize;
        let in_list = !self.has_preview || x < area.x as f64 + area.w as f64 / 2.0;
        if row < 0.0 || !in_list || index >= self.hits.len() || row as usize >= self.visible {
            return None;
        }
        self.selected = index;
        self.choose()
    }

    pub fn draw(&mut self, scene: &mut Scene, screen: (u32, u32)) {
        let cell = scene.cell();
        let a = self.area(screen, (cell.width, cell.height));
        super::float(scene, a);
        let (cw, ch) = (cell.width as i32, cell.height as i32);
        let list_w = if self.has_preview { a.w / 2 } else { a.w };
        let cols = (list_w / cell.width) as usize;
        let x = a.x + PAD;

        let end = text(scene, x, a.y + PAD, cols, &self.title, bold(theme::GOLD)) + cw;
        let count = match self.total {
            0 => String::new(),
            n if n > SHOWN => format!("{SHOWN}+"),
            n => n.to_string(),
        };
        let count_x = a.x + list_w as i32 - PAD - width(&count) as i32 * cw;
        text(scene, count_x, a.y + PAD, 8, &count, plain(theme::MUTED));
        let room = ((count_x - end) / cw).max(2) as usize - 1;
        input::draw(scene, end, a.y + PAD, room, &self.query);
        scene.back(a.x, a.y + PAD * 2 + ch - 4, a.w, 1, theme::DIVIDER);

        let first = a.y + list_top(cell.height);
        self.visible = ((a.bottom() - first - 6).max(0) / ch) as usize;
        if let Some(error) = &self.error {
            text(scene, x, first, cols.saturating_sub(3), error, plain(theme::RED));
        }
        let cols = cols.saturating_sub(3);
        for (i, hit) in self.hits.iter().enumerate().skip(self.top).take(self.visible) {
            let y = first + (i - self.top) as i32 * ch;
            if i == self.selected {
                scene.round(a.x + 6, y, list_w - 12, cell.height, 5, theme::SELECTION);
            }
            draw_hit(scene, x, y, cols, hit);
        }
        if self.has_preview {
            let left = a.x + list_w as i32;
            scene.back(
                left,
                a.y + PAD * 2 + ch - 4,
                1,
                (a.bottom() - first) as u32 + 4,
                theme::DIVIDER,
            );
            self.draw_preview(scene, left + PAD, first, ((a.w - list_w) / cell.width) as usize - 2);
        }
    }

    fn draw_preview(&self, scene: &mut Scene, x: i32, y: i32, cols: usize) {
        let Some(hit) = self.hits.get(self.selected) else { return };
        let Some((_, lines)) =
            self.preview.as_ref().filter(|(p, _)| hit.item.path.as_ref() == Some(p))
        else {
            return;
        };
        let cell = scene.cell();
        let target = (hit.item.line as usize).saturating_sub(1);
        let top =
            target.saturating_sub(self.visible / 3).min(lines.len().saturating_sub(self.visible));
        for (i, line) in lines.iter().enumerate().skip(top).take(self.visible) {
            let row = y + (i - top) as i32 * cell.height as i32;
            let here = hit.item.line > 0 && i == target;
            if here {
                let w = (cols as u32 + 1) * cell.width;
                scene.round(x - 4, row, w, cell.height, 4, theme::SELECTION);
            }
            let number = format!("{:>4} ", i + 1);
            let color = if here { theme::GOLD } else { theme::DIVIDER };
            let end = text(scene, x, row, 6, &number, plain(color));
            let color = if here { theme::BRIGHT } else { theme::SOFT };
            text(scene, end, row, cols.saturating_sub(6), line, plain(color));
        }
    }
}

impl Drop for Picker {
    fn drop(&mut self) {
        self.stop();
    }
}

const PAD: i32 = 12;

fn list_top(cell_height: u32) -> i32 {
    PAD * 2 + cell_height as i32 + 2
}

fn draw_hit(scene: &mut Scene, x: i32, y: i32, cols: usize, hit: &Hit) {
    let cw = scene.cell().width as i32;
    let item = &hit.item;
    let mut left = x;
    let mut room = cols;
    if let Some(path) = &item.path {
        let name = path.rsplit('/').next().unwrap_or(path);
        let (icon, color) = icons::file(name);
        scene.glyph(x, y, icon, false, false, color);
        left += 3 * cw;
        room = room.saturating_sub(3);
    }
    // Tafsilot o'ngda turadi, lekin asosiy matnga kamida yarim joy qoladi.
    let detail = super::tail(&item.detail, (room / 2).max(8).min(room));
    let detail_w = width(&detail);
    let text_room = room.saturating_sub(if detail_w > 0 { detail_w + 2 } else { 0 });
    if item.path.as_ref() == Some(&item.text) {
        // Yo'lning oxiri, ya'ni fayl nomi ko'rinsin; belgilar ham shunga suriladi.
        let (shown, marks) = tail_marked(&item.text, text_room, &hit.marks);
        marked(scene, left, y, text_room, &shown, plain(theme::FOREGROUND), &marks);
    } else {
        marked(scene, left, y, text_room, &item.text, plain(theme::FOREGROUND), &hit.marks);
    }
    let detail_x = x + (cols - detail_w) as i32 * cw;
    text(scene, detail_x, y, detail_w, &detail, plain(theme::MUTED));
}

fn tail_marked(text: &str, max: usize, marks: &[u32]) -> (String, Vec<u32>) {
    let shown = super::tail(text, max);
    if shown == text {
        return (shown, marks.to_vec());
    }
    let dropped = (text.chars().count() + 1 - shown.chars().count()) as u32;
    let marks = marks.iter().filter(|m| **m >= dropped).map(|m| m - dropped + 1).collect();
    (shown, marks)
}

struct Worker {
    id: u64,
    wake: EventLoopProxy<Wake>,
    running: Arc<Mutex<Option<Child>>>,
}

impl Worker {
    fn send(&self, reply: Reply) {
        let _ = self.wake.send_event(Wake::Picker(self.id, reply));
    }

    fn run(self, source: Source, jobs: Receiver<Job>) {
        let items = match source {
            Source::Grep => None,
            Source::Items(items) => Some(items),
            Source::Files => match files() {
                Ok(items) => Some(items),
                Err(e) => return self.send(Reply::Failed(e)),
            },
        };
        while let Ok(job) = jobs.recv() {
            let (mut query, mut preview) = (None, None);
            // Yig'ilib qolganidan har turning faqat oxirgisi bajariladi.
            for job in std::iter::once(job).chain(jobs.try_iter()) {
                match job {
                    Job::Query(id, text) => query = Some((id, text)),
                    Job::Preview(path) => preview = Some(path),
                }
            }
            if let Some((query, text)) = query {
                let (hits, total) = match &items {
                    Some(items) => rank(items, &text),
                    None => match self.grep(&text) {
                        Ok(hits) => hits,
                        Err(e) => return self.send(Reply::Failed(e)),
                    },
                };
                self.send(Reply::Results { query, hits, total });
            }
            if let Some(path) = preview {
                let lines = read_preview(&path);
                self.send(Reply::Preview { path, lines });
            }
        }
    }

    fn grep(&self, query: &str) -> Result<(Vec<Hit>, usize), String> {
        if query.chars().count() < 2 {
            return Ok((Vec::new(), 0));
        }
        let mut child = rg()
            .args(["--line-number", "--column", "--no-heading", "--null", "--smart-case"])
            .args(["--max-columns", "300", "--sort", "path", "--fixed-strings", "--", query, "."])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(missing_rg)?;
        let out = child.stdout.take().expect("stdout piped");
        *self.running.lock().unwrap() = Some(child);
        let mut hits = Vec::new();
        for line in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            if let Some(item) = parse_grep(&String::from_utf8_lossy(&line)) {
                let marks = occurrence(&item.text, query);
                hits.push(Hit { item, index: hits.len(), marks });
            }
            if hits.len() > SHOWN {
                break;
            }
        }
        if let Some(mut child) = self.running.lock().unwrap().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let total = hits.len();
        hits.truncate(SHOWN);
        Ok((hits, total))
    }
}

fn rg() -> Command {
    let mut command = Command::new("rg");
    command.args(["--color", "never", "--hidden", "--glob", "!.git"]).stdin(Stdio::null());
    command
}

fn missing_rg(e: std::io::Error) -> String {
    format!("ripgrep (rg) ishga tushmadi: {e}")
}

fn files() -> Result<Vec<Item>, String> {
    let out = rg().args(["--files", "--null"]).output().map_err(missing_rg)?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut paths: Vec<&str> = text.split('\0').filter(|p| !p.is_empty()).collect();
    paths.sort_unstable();
    let item = |p: &str| Item { text: p.to_owned(), path: Some(p.to_owned()), ..Item::default() };
    Ok(paths.into_iter().map(item).collect())
}

/// `yo'l\0qator:ustun:matn`
fn parse_grep(line: &str) -> Option<Item> {
    let (path, rest) = line.split_once('\0')?;
    let mut parts = rest.splitn(3, ':');
    let (line, col) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    let path = path.strip_prefix("./").unwrap_or(path);
    Some(Item {
        text: parts.next()?.trim().replace('\t', " "),
        detail: format!("{path}:{line}"),
        path: Some(path.to_owned()),
        line,
        col,
    })
}

/// `query`ning matndagi birinchi uchrashi, belgilar tartib raqami bilan.
fn occurrence(text: &str, query: &str) -> Vec<u32> {
    let fold = |s: &str| -> Vec<char> {
        s.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect()
    };
    let (text, query) = (fold(text), fold(query));
    let at = text.windows(query.len().max(1)).position(|w| w == query);
    at.map_or(Vec::new(), |at| (at as u32..(at + query.len()) as u32).collect())
}

fn rank(items: &[Item], query: &str) -> (Vec<Hit>, usize) {
    let mut found: Vec<(i32, usize, Vec<u32>)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| {
            if let Some(m) = fuzzy::find(query, &item.text) {
                return Some((m.score, i, m.at));
            }
            // Matnda bo'lmasa tafsilotda: masalan xatolarni fayl nomi bilan topish.
            fuzzy::find(query, &item.detail).map(|m| (m.score - 100, i, Vec::new()))
        })
        .collect();
    let total = found.len();
    if !query.trim().is_empty() {
        found.sort_by_key(|(score, i, _)| (-score, *i));
    }
    found.truncate(SHOWN);
    let hit = |(_, index, marks): (i32, usize, _)| Hit { item: items[index].clone(), index, marks };
    (found.into_iter().map(hit).collect(), total)
}

fn read_preview(path: &str) -> Vec<String> {
    let mut bytes = Vec::new();
    let read = File::open(path).and_then(|f| f.take(PREVIEW_BYTES).read_to_end(&mut bytes));
    if read.is_err() || bytes.contains(&0) {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    text.lines().map(|l| l.replace('\t', "    ").chars().take(300).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_grep_lines() {
        let item = parse_grep("./src/a:b.rs\x0012:5:  let x = \"a:b\";").unwrap();
        assert_eq!((item.path.as_deref(), item.line, item.col), (Some("src/a:b.rs"), 12, 5));
        assert_eq!(item.text, "let x = \"a:b\";");
        assert_eq!(occurrence(&item.text, "X = "), [4, 5, 6, 7]);
        assert!(parse_grep("Binary file matches").is_none());
    }

    #[test]
    fn long_paths_keep_name_and_marks() {
        let (shown, marks) = tail_marked("src/ui/mod.rs", 7, &[0, 7, 9]);
        assert_eq!((shown.as_str(), marks), ("…mod.rs", vec![1, 3]));
        assert_eq!(tail_marked("mod.rs", 7, &[0]), ("mod.rs".into(), vec![0]));
    }

    #[test]
    fn ranks_and_keeps_original_index() {
        let item = |t: &str, d: &str| Item { text: t.into(), detail: d.into(), ..Item::default() };
        let items = [item("beta", "x.py"), item("alpha", "y.py"), item("alp", "beta.py")];
        let (hits, total) = rank(&items, "beta");
        assert_eq!((total, hits[0].index, hits[1].index), (2, 0, 2));
        let (hits, _) = rank(&items, "");
        assert_eq!(hits.iter().map(|h| h.index).collect::<Vec<_>>(), [0, 1, 2]);
    }
}
