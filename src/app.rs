//! Oyna, panellar joylashuvi, fokus va kiritishni taqsimlash.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use alacritty_terminal::index::Side;
use rmpv::Value;
use winit::application::ApplicationHandler;
use winit::event::{
    ElementState, KeyEvent, MouseButton, MouseScrollDelta, StartCause, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::keyboard::{ModifiersState, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::clipboard;
use crate::font::{Font, FontConfig};
use crate::keys::Press;
use crate::layout::{Layout, Open, Rect};
use crate::nvim::Nvim;
use crate::nvim::note::{Note, State};
use crate::nvim::ui::{Shape, Ui};
use crate::paint::{self, Cursor, Slot, Style};
use crate::perf::{self, Perf};
use crate::platform::{self, Shortcut};
use crate::render::{Color, Frame, Renderer, Scene, rgb};
use crate::term::{Program, Terminal};
use crate::theme;
use crate::ui::input::Edit;
use crate::ui::menu::{self, Action, Menu};
use crate::ui::picker::{self, Picker, Source};
use crate::ui::tree::{Ask, Row, Tree};
use crate::ui::{chrome, overlay, start};

const FONT_STEP: f32 = 0.5;

/// Boshqa threadlardan UI threadga xabarlar.
#[derive(Debug)]
pub enum Wake {
    NvimRedraw,
    NvimExit,
    /// Panel va undagi terminal raqami.
    TermRedraw(Panel, u32),
    TermExit(Panel, u32),
    /// Yopilayotgan terminalda dastur ishlayaptimi.
    TermBusy(u32, bool),
    /// Dastur o'rnatgan sarlavha.
    TermTitle(u32, String),
    /// Savatga tashlash natijasi.
    Trashed(PathBuf, Result<(), String>),
    Paste(String),
    Note(Note),
    /// So'rov raqami va qatorlar.
    Tree(u64, Vec<Row>),
    Picker(u64, picker::Reply),
    /// O'lchov rejimidagi klavish.
    Bench(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Panel {
    Editor,
    Terminal,
    Claude,
    Tree,
}

/// Terminal panelidagi bitta tab.
struct Shell {
    id: u32,
    title: String,
    terminal: Terminal,
}

/// Hamma klavishni oladigan suzuvchi oyna.
enum Overlay {
    Menu(Menu),
    Picker(Picker),
}

/// Sichqoncha ostidagi joy.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Tabs,
    /// Terminal tablari.
    Shells,
    Tree,
    /// Panel, qator, ustun, katakning qaysi yarmi.
    Grid(Panel, usize, usize, Side),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Awaiting {
    Nothing,
    /// nvim yoki terminal javobi.
    Answer,
    /// Javob keldi, kadr chizilishi kerak.
    Frame,
}

/// nvim javob berguncha ushlab turilgan klavishlar.
struct Held {
    since: Instant,
    /// `true` — amal chaqirilgan, `false` — klavish yuborilgan.
    call: bool,
    keys: VecDeque<(KeyEvent, ModifiersState)>,
}

/// Band terminalni yopish uchun ikkinchi bosish shu vaqt ichida bo'lishi kerak.
const CONFIRM: Duration = Duration::from_secs(4);

/// Shuncha vaqt javob bo'lmasa `Esc` va `Ctrl+C` navbatni bekor qiladi.
const STUCK: Duration = Duration::from_secs(2);

struct Mouse {
    x: f64,
    y: f64,
    /// Tugma bosilgan panel: surish shu panelda davom etadi.
    held: Option<(Panel, MouseButton)>,
    at: (usize, usize),
    clicks: u32,
    last_click: Option<Instant>,
    scroll: f64,
    /// Qaysi tabning `×` belgisi ustida.
    close: Option<i64>,
    /// Boshlash sahifasining qaysi qatori ustida.
    start: Option<start::Item>,
}

struct View {
    window: Arc<Window>,
    renderer: Renderer,
    layout: Layout,
    /// Shrift shu masshtabda yuklangan.
    scale: f64,
    frame_time: Duration,
}

pub struct App {
    proxy: EventLoopProxy<Wake>,
    clipboard: Sender<clipboard::Request>,
    nvim: Nvim,
    shells: Vec<Shell>,
    /// Ko'rinib turgan terminal: `shells`dagi o'rni.
    shell: usize,
    next_shell: u32,
    /// Band terminalni yopish so'ralgan: raqami va vaqti.
    closing: Option<(u32, Instant)>,
    claude: Option<Terminal>,
    open: Open,
    focus: Panel,
    tree: Tree,
    overlay: Option<Overlay>,
    held: Option<Held>,
    state: State,
    /// Shu paytgacha chiqqan buyruq natijalari yopilgan.
    dismissed: Option<Instant>,
    /// Ekrandagi xabar shu paytda so'nadi.
    toast_until: Option<Instant>,
    font: FontConfig,
    view: Option<View>,
    mods: ModifiersState,
    mouse: Mouse,
    dirty: bool,
    last_frame: Option<Instant>,
    /// Foydalanuvchi harakatiga javob hali chizilmagan.
    awaiting: Awaiting,
    perf: Perf,
    error: Option<String>,
}

impl App {
    pub fn new(proxy: EventLoopProxy<Wake>, nvim: Nvim, tree_open: bool, start: Instant) -> App {
        let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        App {
            tree: Tree::new(root, proxy.clone()),
            open: Open { tree: tree_open, ..Open::default() },
            overlay: None,
            held: None,
            // Birinchi kadrdayoq bo'sh bufer emas, boshlash sahifasi ko'rinsin.
            state: State { start: tree_open, ..State::default() },
            dismissed: None,
            toast_until: None,
            clipboard: clipboard::spawn(proxy.clone()),
            proxy,
            nvim,
            shells: Vec::new(),
            shell: 0,
            next_shell: 1,
            closing: None,
            claude: None,
            focus: if tree_open { Panel::Tree } else { Panel::Editor },
            font: FontConfig {
                family: "JetBrainsMono Nerd Font".into(),
                size: 12.5,
                line_height: 1.12,
            },
            view: None,
            mods: ModifiersState::empty(),
            mouse: Mouse {
                x: 0.0,
                y: 0.0,
                held: None,
                at: (0, 0),
                clicks: 0,
                last_click: None,
                scroll: 0.0,
                close: None,
                start: None,
            },
            dirty: false,
            last_frame: None,
            awaiting: Awaiting::Nothing,
            perf: Perf::new(start),
            error: None,
        }
    }

    pub fn finish(mut self) -> Result<(), String> {
        self.perf.report();
        self.error.map_or(Ok(()), Err)
    }

    fn open(&mut self, el: &ActiveEventLoop) -> Result<View, Box<dyn std::error::Error>> {
        let attrs = Window::default_attributes()
            .with_title("Qalam")
            .with_transparent(true)
            .with_maximized(true);
        let window = Arc::new(el.create_window(platform::window_attributes(attrs))?);
        window.set_visible(true);
        let scale = window.scale_factor();
        let font = Font::load(&self.font, scale as f32)?;
        let cell = font.cell;
        let renderer = Renderer::new(window.clone(), font)?;
        let (w, h) = renderer.size();
        let layout = Layout::new(w, h, platform::titlebar(&window), cell, self.open);
        self.nvim.attach(layout.editor.cols, layout.editor.rows);
        perf::bench(self.proxy.clone());
        let millihertz = window
            .current_monitor()
            .and_then(|m| m.refresh_rate_millihertz())
            .filter(|r| *r > 0)
            .unwrap_or(60_000);
        let frame_time = Duration::from_secs_f64(1000.0 / millihertz as f64);
        Ok(View { window, renderer, layout, scale, frame_time })
    }

    /// Oyna, shrift yoki panellar o'zgargach joylashuvni qayta hisoblaydi.
    fn relayout(&mut self) {
        let Some(view) = &mut self.view else { return };
        let (w, h) = view.renderer.size();
        let cell = view.renderer.scene.cell();
        let new = Layout::new(w, h, platform::titlebar(&view.window), cell, self.open);
        let old = std::mem::replace(&mut view.layout, new);
        if (old.editor.cols, old.editor.rows) != (new.editor.cols, new.editor.rows) {
            self.nvim.resize(new.editor.cols, new.editor.rows);
        }
        let shells = self.shells.iter().map(|s| (&s.terminal, new.terminal));
        for (terminal, place) in shells.chain(self.claude.iter().map(|c| (c, new.claude))) {
            if let Some((_, rect)) = place {
                terminal.resize(rect, (cell.width, cell.height));
            }
        }
        self.dirty = true;
        // Oyna toraysa panel ko'rinmay qoladi: klavishlar ko'rinmas joyga ketmasin.
        if self.focus == Panel::Claude && new.claude.is_none() {
            self.set_focus(Panel::Editor);
        }
        // Sichqoncha joyida turibdi, ostidagi narsa surildi.
        self.hover();
    }

    fn set_focus(&mut self, panel: Panel) {
        if self.focus == panel {
            return;
        }
        if matches!(self.focus, Panel::Terminal | Panel::Claude) {
            // Terminaldagi dastur fayllarni o'zgartirgan bo'lishi mumkin.
            self.tree.refresh();
        }
        if let Some(terminal) = self.term(self.focus) {
            terminal.focus(false);
        }
        self.focus = panel;
        self.nvim.focus(panel == Panel::Editor);
        if let Some(terminal) = self.term(panel) {
            terminal.focus(true);
        }
        self.dirty = true;
    }

    fn term(&self, panel: Panel) -> Option<&Terminal> {
        match panel {
            Panel::Terminal => self.shells.get(self.shell).map(|s| &s.terminal),
            Panel::Claude => self.claude.as_ref(),
            Panel::Editor | Panel::Tree => None,
        }
    }

    /// Yopiq bo'lsa ochadi, fokus boshqa joyda bo'lsa o'tadi, aks holda yashiradi.
    fn toggle_claude(&mut self) {
        if self.open.claude && self.focus == Panel::Claude {
            self.open.claude = false;
            self.relayout();
            self.set_focus(Panel::Editor);
        } else if self.claude.is_some() {
            self.open_claude(0);
        } else {
            // nvim ulanish serverini ochib, `Note::Claude` bilan javob beradi.
            self.run("claude.start", vec![]);
        }
    }

    fn open_claude(&mut self, port: u16) {
        self.open.claude = true;
        self.relayout();
        let Some(view) = &self.view else { return };
        let Some((_, rect)) = view.layout.claude else {
            self.open.claude = false;
            return self.warn("Claude paneli uchun oyna tor");
        };
        if self.claude.is_none() {
            let cell = view.renderer.scene.cell();
            let size = (cell.width, cell.height);
            let env = match port {
                0 => vec![],
                port => vec![
                    ("CLAUDE_CODE_SSE_PORT".into(), port.to_string()),
                    ("ENABLE_IDE_INTEGRATION".into(), "true".into()),
                    ("FORCE_CODE_TERMINAL".into(), "true".into()),
                ],
            };
            let spawned =
                platform::claude().ok_or("dastur topilmadi".to_owned()).and_then(|path| {
                    // So'raydigan rejim: aks holda (masalan, foydalanuvchi sozlamasida `auto`)
                    // Claude faylni diff ko'rsatmasdan yozadi. `Shift+Tab` almashtiradi.
                    let args = ["--permission-mode", "default"].map(String::from).to_vec();
                    let command = Some((path.to_string_lossy().into_owned(), args));
                    let program = Program { panel: Panel::Claude, id: 0, command, env };
                    Terminal::spawn(program, rect, size, self.proxy.clone(), self.clipboard.clone())
                        .map_err(|e| e.to_string())
                });
            match spawned {
                Ok(terminal) => self.claude = Some(terminal),
                Err(e) => {
                    self.open.claude = false;
                    self.relayout();
                    return self.warn(&format!("Claude ochilmadi: {e}"));
                }
            }
        }
        self.set_focus(Panel::Claude);
    }

    fn warn(&self, message: &str) {
        self.nvim.call("ui.warn", vec![message.into()]);
    }

    fn open_terminal(&mut self) {
        self.show_terminal(false);
    }

    /// `new` — ochiq terminallar yoniga yana bittasi.
    fn show_terminal(&mut self, new: bool) {
        self.open.terminal = true;
        self.relayout();
        let Some(view) = &self.view else { return };
        let Some((_, rect)) = view.layout.terminal else {
            self.open.terminal = false;
            return;
        };
        if new || self.shells.is_empty() {
            let cell = view.renderer.scene.cell();
            let size = (cell.width, cell.height);
            let id = self.next_shell;
            let program = Program { panel: Panel::Terminal, id, command: None, env: vec![] };
            match Terminal::spawn(program, rect, size, self.proxy.clone(), self.clipboard.clone()) {
                Ok(terminal) => {
                    self.next_shell += 1;
                    self.shells.push(Shell { id, title: shell_title(""), terminal });
                    self.switch_shell(self.shells.len() - 1);
                }
                Err(e) => {
                    eprintln!("qalam: terminal ochilmadi: {e}");
                    if self.shells.is_empty() {
                        self.close_terminal();
                    }
                    return self.warn(&format!("Terminal ochilmadi: {e}"));
                }
            }
        }
        self.set_focus(Panel::Terminal);
    }

    fn switch_shell(&mut self, index: usize) {
        if index == self.shell || index >= self.shells.len() {
            return;
        }
        let focused = self.focus == Panel::Terminal;
        if let Some(old) = self.term(Panel::Terminal).filter(|_| focused) {
            old.focus(false);
        }
        self.shell = index;
        if let Some(new) = self.term(Panel::Terminal).filter(|_| focused) {
            new.focus(true);
        }
        self.dirty = true;
    }

    /// Fokus turgan narsani yopadi.
    fn close_focused(&mut self) {
        match self.focus {
            Panel::Terminal => self.close_shell(),
            Panel::Claude => self.toggle_claude(),
            Panel::Tree => self.toggle_tree(),
            // Boshlash sahifasida yopiladigan narsa yo'q.
            Panel::Editor if self.state.start => {}
            Panel::Editor => self.run("actions.buffer_close", vec![]),
        }
    }

    /// Dastur ishlab turgan bo'lsa ikkinchi marta bosish kerak.
    fn close_shell(&mut self) {
        let Some(Shell { id, terminal, .. }) = self.shells.get(self.shell) else { return };
        let id = *id;
        if self.closing.take().is_some_and(|(asked, at)| asked == id && at.elapsed() < CONFIRM) {
            terminal.close();
            return self.shell_exited(id);
        }
        let (busy, wake) = (terminal.busy_check(), self.proxy.clone());
        std::thread::spawn(move || {
            let _ = wake.send_event(Wake::TermBusy(id, busy()));
        });
    }

    fn shell_checked(&mut self, id: u32, busy: bool) {
        let Some(shell) = self.shells.iter().find(|s| s.id == id) else { return };
        if busy {
            self.warn(&format!("{} ishlayapti. Yopish uchun yana bir marta bosing", shell.title));
            self.closing = Some((id, Instant::now()));
        } else {
            shell.terminal.close();
            self.shell_exited(id);
        }
    }

    /// Terminalda — terminallar, qolgan joyda — ochiq fayllar orasida.
    fn cycle_tab(&mut self, back: bool) {
        match self.focus {
            Panel::Terminal => self.cycle_shell(back),
            Panel::Claude => {}
            Panel::Editor | Panel::Tree => {
                self.nvim.command(if back { "silent! bprevious" } else { "silent! bnext" });
                self.set_focus(Panel::Editor);
            }
        }
    }

    /// Keyingi yoki oldingi terminal, aylana bo'ylab.
    fn cycle_shell(&mut self, back: bool) {
        let count = self.shells.len().max(1);
        self.switch_shell((self.shell + if back { count - 1 } else { 1 }) % count);
        self.open_terminal();
    }

    /// Shell tugadi: tabi yopiladi, oxirgisi bo'lsa panel ham.
    fn shell_exited(&mut self, id: u32) {
        let Some(index) = self.shells.iter().position(|s| s.id == id) else { return };
        let current = index == self.shell;
        self.shells.remove(index);
        if index < self.shell || self.shell == self.shells.len() {
            self.shell = self.shell.saturating_sub(1);
        }
        self.dirty = true;
        let focused = self.focus == Panel::Terminal;
        if self.shells.is_empty() {
            self.open.terminal = false;
            self.relayout();
            if focused {
                self.set_focus(Panel::Editor);
            }
        } else if let Some(next) = self.term(Panel::Terminal).filter(|_| current && focused) {
            next.focus(true);
        }
    }

    /// Panelni yashiradi, shell ishlashda davom etadi.
    fn close_terminal(&mut self) {
        self.open.terminal = false;
        self.relayout();
        self.set_focus(Panel::Editor);
    }

    /// Yopiq bo'lsa ochadi, fokus boshqa joyda bo'lsa o'tadi, aks holda yopadi.
    fn toggle_tree(&mut self) {
        if self.open.tree && self.focus == Panel::Tree {
            self.open.tree = false;
            self.set_focus(Panel::Editor);
        } else {
            self.open.tree = true;
            self.tree.refresh();
            self.set_focus(Panel::Tree);
        }
        self.relayout();
    }

    fn open_picker(&mut self, title: &str, source: Source) {
        self.close_overlay();
        self.overlay = Some(Overlay::Picker(Picker::new(title, source, self.proxy.clone())));
        self.dirty = true;
    }

    fn close_overlay(&mut self) {
        // nvim tanlovni kutib qolmasligi kerak.
        if let Some(Overlay::Picker(mut picker)) = self.overlay.take()
            && let Some(outcome) = picker.key(Edit::Escape)
        {
            self.picked(outcome);
        }
        self.dirty = true;
    }

    fn picked(&mut self, outcome: picker::Outcome) {
        if matches!(outcome, picker::Outcome::Wait) {
            return self.hold(true);
        }
        self.overlay = None;
        match outcome {
            picker::Outcome::Wait => {}
            picker::Outcome::Close => {}
            picker::Outcome::Picked(index) => self.run("ui.picked", vec![index.into()]),
            picker::Outcome::Open(item) => {
                let path = item.path.unwrap_or_default();
                self.run("ui.open", vec![path.into(), item.line.into(), item.col.into()]);
            }
        }
        if !matches!(self.focus, Panel::Terminal | Panel::Claude) {
            self.set_focus(Panel::Editor);
        }
    }

    /// Amalni bajaradi; undan keyin bosilgan klavishlar natijasini kutadi.
    fn run(&mut self, function: &str, args: Vec<Value>) {
        // Yarim qolgan buyruq (`d`, `f`) turganda nvim amalni bajarmay kutib qoladi.
        let ui = self.nvim.ui.lock().unwrap();
        let pending = match ui.mode_name.as_str() {
            "operator" => true,
            "normal" => !ui.showcmd.trim().is_empty(),
            _ => false,
        };
        drop(ui);
        if pending {
            self.nvim.input("<Esc>");
        }
        self.nvim.call("ui.run", vec![function.into(), Value::Array(args)]);
        self.hold(true);
    }

    fn hold(&mut self, call: bool) {
        let keys = self.held.take().map_or_else(VecDeque::new, |h| h.keys);
        self.held = Some(Held { since: Instant::now(), call, keys });
    }

    /// Navbatdagi klavishlar tartib bilan boradi; oradagi `Space` navbatni qayta boshlaydi.
    fn release(&mut self) {
        let Some(held) = self.held.take() else { return };
        for (event, mods) in held.keys {
            self.key(event, mods);
        }
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::Files => self.open_picker("Fayllar", Source::Files),
            Action::Grep => self.open_picker("Matn", Source::Grep),
            Action::ToggleTree => self.toggle_tree(),
            Action::ToggleTerminal => self.shortcut(Shortcut::ToggleTerminal),
            Action::NewTerminal => self.show_terminal(true),
            Action::Claude => self.toggle_claude(),
            Action::NewFile if self.focus == Panel::Tree => self.tree.create(),
            Action::NewFile => self.act(Action::Lua("actions.new")),
            // Panel eng chapda turadi: undan o'ngda — editor, qolgan tomonda hech narsa yo'q.
            Action::Lua("actions.window_right") if self.focus == Panel::Tree => {
                self.set_focus(Panel::Editor);
            }
            Action::Lua("actions.window_left" | "actions.window_down" | "actions.window_up")
                if self.focus == Panel::Tree => {}
            Action::Lua(function) => {
                self.set_focus(Panel::Editor);
                self.run(function, vec![]);
            }
        }
    }

    fn ask(&mut self, ask: Ask) {
        let text = |p: PathBuf| p.to_string_lossy().into_owned().into();
        match ask {
            Ask::Nothing => {}
            Ask::Open(path) => {
                self.run("ui.open", vec![text(path)]);
                self.set_focus(Panel::Editor);
            }
            Ask::Create(path) => {
                let file = !path.ends_with('/');
                self.run("actions.create", vec![path.into()]);
                if file {
                    self.set_focus(Panel::Editor);
                }
            }
            Ask::Move(from, to) => self.run("actions.move", vec![text(from), text(to)]),
            Ask::Delete(path) => {
                let wake = self.proxy.clone();
                std::thread::spawn(move || {
                    let result = platform::trash(&path).map_err(|e| e.to_string());
                    let _ = wake.send_event(Wake::Trashed(path, result));
                });
            }
            Ask::Leave => self.set_focus(Panel::Editor),
            Ask::Menu => self.overlay = Some(Overlay::Menu(Menu::new())),
        }
        self.dirty = true;
    }

    fn note(&mut self, note: Note) {
        match note {
            Note::State(state) => {
                if state.cwd != self.state.cwd && std::env::set_current_dir(&state.cwd).is_ok() {
                    self.tree.set_root(PathBuf::from(&state.cwd));
                }
                self.tree.follow(state.current_path());
                self.state = state;
                // Tab yopilgach sichqoncha ostiga boshqasi suriladi.
                self.hover();
            }
            Note::Pick { title, items } => self.open_picker(&title, Source::Items(items)),
            Note::Files => self.tree.refresh(),
            Note::Claude(port) => self.open_claude(port),
            Note::Action(name) => match name.as_str() {
                "ready" => return self.release(),
                // `Esc` navbatni bekor qilgan bo'lsa, kechikkan javob kerak emas.
                "menu" if self.held.is_none() => return,
                "menu" => {
                    self.overlay = Some(Overlay::Menu(Menu::new()));
                    self.awaiting = Awaiting::Frame;
                }
                "files" => self.act(Action::Files),
                "edge_h" if self.open.tree => self.set_focus(Panel::Tree),
                "edge_j" if self.open.terminal => self.set_focus(Panel::Terminal),
                _ => {}
            },
        }
        self.dirty = true;
    }

    /// Qalam'ning o'z oynasi yoki fayl paneli olgan klavish.
    fn ui_key(&mut self, press: &Press, repeat: bool) {
        // Bu yerda nvim javobi kutilmaydi, kadr darhol chiziladi.
        self.dirty = true;
        self.awaiting = Awaiting::Frame;
        let mut edit = Edit::from(press);
        let command = match self.overlay {
            Some(Overlay::Menu(_)) => true,
            Some(Overlay::Picker(_)) => false,
            None => !self.tree.typing(),
        };
        if command
            && matches!(edit, Edit::Text(_))
            && let Some(latin) = press.command()
        {
            edit = Edit::Text(latin);
        }
        match &mut self.overlay {
            // Bosib turilgan `Space` menyuni yurgizib yubormasin.
            Some(Overlay::Menu(_)) if repeat => {}
            Some(Overlay::Menu(menu)) => match menu.key(&edit) {
                menu::Outcome::Stay => {}
                menu::Outcome::Close => self.overlay = None,
                menu::Outcome::Run(action) => {
                    self.overlay = None;
                    self.act(action);
                }
            },
            Some(Overlay::Picker(picker)) => {
                if let Some(outcome) = picker.key(edit) {
                    self.picked(outcome);
                }
            }
            None => {
                let ask = self.tree.key(edit);
                self.ask(ask);
            }
        }
    }

    fn shortcut(&mut self, shortcut: Shortcut) {
        if self.overlay.is_some() && !matches!(shortcut, Shortcut::Paste | Shortcut::Copy) {
            self.close_overlay();
            if shortcut == Shortcut::Close {
                return;
            }
        }
        match shortcut {
            Shortcut::FocusEditor => self.set_focus(Panel::Editor),
            Shortcut::ToggleTerminal if self.open.terminal && self.focus == Panel::Terminal => {
                self.close_terminal();
            }
            Shortcut::ToggleTerminal => self.open_terminal(),
            Shortcut::NewTerminal => self.show_terminal(true),
            Shortcut::Close => self.close_focused(),
            Shortcut::NextTab => self.cycle_tab(false),
            Shortcut::PreviousTab => self.cycle_tab(true),
            Shortcut::ToggleClaude => self.toggle_claude(),
            Shortcut::Copy => self.copy(),
            Shortcut::Paste => drop(self.clipboard.send(clipboard::Request::Paste)),
            Shortcut::FontBigger => self.zoom(FONT_STEP),
            Shortcut::FontSmaller => self.zoom(-FONT_STEP),
            Shortcut::Quit => self.quit(),
        }
    }

    /// Saqlanmagan fayl bo'lsa nvim o'zi so'raydi; u yopilgach dastur ham yopiladi.
    fn quit(&mut self) {
        self.close_overlay();
        self.set_focus(Panel::Editor);
        self.run("actions.quit", vec![]);
    }

    fn copy(&mut self) {
        match self.term(self.focus) {
            Some(terminal) => {
                if let Some(text) = terminal.selection() {
                    let _ = self.clipboard.send(clipboard::Request::Copy(text));
                }
            }
            // Faqat visual rejimda: aks holda `"+y` keyingi klavishni kutib qoladi.
            _ => self
                .nvim
                .command("if mode() =~# \"[vV\\<C-v>]\" | call feedkeys('\"+y', 'n') | endif"),
        }
    }

    fn zoom(&mut self, step: f32) {
        self.font.size = (self.font.size + step).clamp(6.0, 48.0);
        self.reload_font();
    }

    fn reload_font(&mut self) {
        let Some(view) = &mut self.view else { return };
        view.scale = view.window.scale_factor();
        match Font::load(&self.font, view.scale as f32) {
            Ok(font) => view.renderer.set_font(font),
            Err(e) => eprintln!("qalam: shrift: {e}"),
        }
        self.relayout();
    }

    fn key(&mut self, event: KeyEvent, mods: ModifiersState) {
        if event.state != ElementState::Pressed {
            return;
        }
        let press = Press::new(&event, mods);
        if let Some(held) = &mut self.held {
            let cancel = matches!(Edit::from(&press), Edit::Escape);
            if !cancel || held.since.elapsed() < STUCK {
                held.keys.push_back((event, mods));
                return;
            }
            self.held = None;
        }
        if let PhysicalKey::Code(code) = event.physical_key
            && let Some(shortcut) = platform::shortcut(code, mods)
        {
            return self.shortcut(shortcut);
        }
        if let Some(path) = self.recent_key(&press) {
            return self.ask(Ask::Open(path));
        }
        if self.overlay.is_some() || self.focus == Panel::Tree {
            return self.ui_key(&press, event.repeat);
        }
        self.perf.key();
        self.awaiting = Awaiting::Answer;
        match self.term(self.focus) {
            Some(terminal) => {
                let seen = terminal.key(&press);
                self.dirty |= seen;
            }
            _ => {
                if let Some(keys) = press.nvim() {
                    self.dismissed = Some(Instant::now());
                    self.nvim.input(&keys);
                    if press.gate() {
                        self.hold(false);
                    }
                }
            }
        }
    }

    /// Boshlash sahifasidagi raqam: oxirgi fayl. Fokus fayl panelida bo'lsa ham ishlaydi.
    fn recent_key(&self, press: &Press) -> Option<PathBuf> {
        let digit: usize = press.text.filter(|_| press.mods.is_empty())?.parse().ok()?;
        let free = match self.focus {
            Panel::Tree => self.tree.idle(),
            Panel::Editor => true,
            Panel::Terminal | Panel::Claude => false,
        };
        if !free || self.overlay.is_some() {
            return None;
        }
        let ui = self.nvim.ui.lock().unwrap();
        // `d3`, `:3` yoki savolga javob bo'lsa raqam nvim'niki.
        let idle = ui.mode_name == "normal" && ui.showcmd.trim().is_empty();
        if !idle || !ui.cmdline.is_empty() || !start::shown(&self.state, &ui) {
            return None;
        }
        self.state.recent.get(digit.checked_sub(1)?).map(PathBuf::from)
    }

    /// Sichqoncha boshlash sahifasining qaysi qatori ustida.
    fn start_at(&self) -> Option<start::Item> {
        let view = self.view.as_ref()?;
        if !matches!(self.hit(None), Some(Hit::Grid(Panel::Editor, ..)))
            || !start::shown(&self.state, &self.nvim.ui.lock().unwrap())
        {
            return None;
        }
        let cell = view.renderer.scene.cell();
        let size = (cell.width, cell.height);
        start::Page::new(view.layout.editor, size, self.state.recent.len())?
            .at(self.mouse.x, self.mouse.y)
    }

    fn start(&mut self, item: start::Item) {
        self.set_focus(Panel::Editor);
        match item {
            start::Item::Act(action) => self.act(action),
            start::Item::Menu => {
                let mut menu = Menu::new();
                menu.shown = true;
                self.overlay = Some(Overlay::Menu(menu));
            }
            start::Item::Recent(index) => {
                if let Some(path) = self.state.recent.get(index).map(PathBuf::from) {
                    self.ask(Ask::Open(path));
                }
            }
        }
        self.dirty = true;
    }

    /// `held` — tugma bosilgan panel: surish undan tashqariga chiqsa ham davom etadi.
    fn hit(&self, held: Option<Panel>) -> Option<Hit> {
        let view = self.view.as_ref()?;
        let (x, y, layout) = (self.mouse.x, self.mouse.y, view.layout);
        if held.is_none() {
            if layout.tabs.contains(x, y) {
                return Some(Hit::Tabs);
            }
            if layout.shells.contains(x, y) {
                return Some(Hit::Shells);
            }
            if layout.tree.is_some_and(|a| a.contains(x, y)) {
                return Some(Hit::Tree);
            }
            if layout.titlebar.contains(x, y) || layout.status.contains(x, y) {
                return None;
            }
        }
        let below = layout.terminal.is_some_and(|(area, _)| area.contains(x, y));
        let beside = layout.claude.is_some_and(|(area, _)| area.contains(x, y));
        let panel = held.unwrap_or(match (below, beside) {
            (true, _) => Panel::Terminal,
            (_, true) => Panel::Claude,
            _ => Panel::Editor,
        });
        let rect = match panel {
            Panel::Terminal => layout.terminal?.1,
            Panel::Claude => layout.claude?.1,
            _ => layout.editor,
        };
        let cell = view.renderer.scene.cell();
        let col = (x - rect.x as f64) / cell.width as f64;
        let row = (y - rect.y as f64) / cell.height as f64;
        let side = if col.rem_euclid(1.0) < 0.5 { Side::Left } else { Side::Right };
        let row = (row.max(0.0) as usize).min(rect.rows - 1);
        let col = (col.max(0.0) as usize).min(rect.cols - 1);
        Some(Hit::Grid(panel, row, col, side))
    }

    /// Qalam'ning o'z qismlariga bosish. `true` — boshqa hech kim ko'rmasin.
    fn ui_click(&mut self, button: MouseButton) -> bool {
        let Some(view) = &self.view else { return true };
        let cell = view.renderer.scene.cell();
        let (x, y) = (self.mouse.x, self.mouse.y);
        match &mut self.overlay {
            Some(Overlay::Menu(menu)) => {
                let shown = menu.shown;
                self.overlay = None;
                self.dirty = true;
                if shown {
                    return true;
                }
            }
            Some(Overlay::Picker(picker)) => {
                let screen = view.renderer.size();
                if let Some(outcome) = picker.click(x, y, screen, (cell.width, cell.height)) {
                    self.picked(outcome);
                }
                self.dirty = true;
                return true;
            }
            None => {}
        }
        match self.hit(None) {
            Some(Hit::Tabs) => {
                let tabs = chrome::tabs(&self.state, view.layout.tabs, cell.width);
                if let Some(id) = chrome::tab_at(&tabs, x) {
                    let cross = button == MouseButton::Left && chrome::close_at(&tabs, x).is_some();
                    let close = cross || button == MouseButton::Middle;
                    let name = if close { "actions.buffer_close" } else { "actions.buffer_go" };
                    self.nvim.call(name, vec![id.into()]);
                    self.set_focus(Panel::Editor);
                }
                true
            }
            Some(Hit::Shells) => {
                let titles: Vec<&str> = self.shells.iter().map(|s| s.title.as_str()).collect();
                let tabs = chrome::shell_tabs(&titles, view.layout.shells, cell.width);
                let at = |(left, w): (i32, i32)| x >= left as f64 && x < (left + w) as f64;
                let tab = tabs.iter().find(|t| at((t.0, t.1))).map(|t| t.2);
                match tab.filter(|_| button == MouseButton::Left) {
                    Some(chrome::ShellTab::New) => self.show_terminal(true),
                    Some(chrome::ShellTab::Shell(index)) => {
                        self.switch_shell(index);
                        self.set_focus(Panel::Terminal);
                    }
                    None => {}
                }
                true
            }
            Some(Hit::Tree) => {
                let top = view.layout.tree.map_or(0, |a| a.y);
                self.set_focus(Panel::Tree);
                let ask = self.tree.click(y - top as f64, cell.height);
                self.ask(ask);
                true
            }
            Some(Hit::Grid(..)) => match self.start_at().filter(|_| button == MouseButton::Left) {
                Some(item) => {
                    self.start(item);
                    true
                }
                None => false,
            },
            None => true,
        }
    }

    fn mouse_mods(&self) -> String {
        [(self.mods.shift_key(), 'S'), (self.mods.control_key(), 'C'), (self.mods.alt_key(), 'A')]
            .into_iter()
            .filter_map(|(on, c)| on.then_some(c))
            .collect()
    }

    fn mouse_button(&mut self, state: ElementState, button: MouseButton) {
        let pressed = state == ElementState::Pressed;
        if pressed && self.ui_click(button) {
            return;
        }
        let Some((name, code)) = button_name(button) else { return };
        let held = self.mouse.held.map(|(panel, _)| panel).filter(|_| !pressed);
        if !pressed && held.is_none() {
            return;
        }
        let Some(Hit::Grid(panel, row, col, side)) = self.hit(held) else { return };
        if pressed {
            self.mouse.held = Some((panel, button));
            self.set_focus(panel);
            let again = self.mouse.at == (row, col)
                && self.mouse.last_click.is_some_and(|t| t.elapsed().as_millis() < 400);
            self.mouse.clicks = if again { self.mouse.clicks % 3 + 1 } else { 1 };
            self.mouse.last_click = Some(Instant::now());
        } else {
            self.mouse.held = None;
        }
        self.mouse.at = (row, col);
        match self.term(panel) {
            Some(terminal) => {
                // Shift dasturning sichqoncha rejimini chetlab, matn belgilaydi.
                let reported =
                    !self.mods.shift_key() && terminal.mouse_report(code, pressed, row, col);
                if !reported && pressed && button == MouseButton::Left {
                    terminal.select_start(self.mouse.clicks, row, col, side);
                    self.dirty = true;
                }
            }
            _ => {
                let action = if pressed { "press" } else { "release" };
                self.nvim.mouse(name, action, &self.mouse_mods(), row, col);
            }
        }
    }

    /// Kadr faqat `×` ustiga kirganda yoki undan chiqqanda kerak.
    fn hover(&mut self) {
        let Some(view) = &self.view else { return };
        let (x, y, area) = (self.mouse.x, self.mouse.y, view.layout.tabs);
        let free = self.mouse.held.is_none() && !matches!(self.overlay, Some(Overlay::Picker(_)));
        let close = (free && area.contains(x, y))
            .then(|| {
                let tabs = chrome::tabs(&self.state, area, view.renderer.scene.cell().width);
                chrome::close_at(&tabs, x)
            })
            .flatten();
        self.dirty |= std::mem::replace(&mut self.mouse.close, close) != close;
        let start = free.then(|| self.start_at()).flatten();
        self.dirty |= std::mem::replace(&mut self.mouse.start, start) != start;
    }

    fn mouse_moved(&mut self, x: f64, y: f64) {
        (self.mouse.x, self.mouse.y) = (x, y);
        self.hover();
        let Some((panel, button)) = self.mouse.held else { return };
        let Some(Hit::Grid(_, row, col, side)) = self.hit(Some(panel)) else { return };
        let moved = std::mem::replace(&mut self.mouse.at, (row, col)) != (row, col);
        let Some((name, code)) = button_name(button) else { return };
        match self.term(panel) {
            Some(terminal) => {
                if self.mods.shift_key() || !terminal.mouse_report(code + 32, true, row, col) {
                    terminal.select_update(row, col, side);
                    self.dirty = true;
                }
            }
            _ if moved => self.nvim.mouse(name, "drag", &self.mouse_mods(), row, col),
            _ => {}
        }
    }

    fn wheel(&mut self, delta: MouseScrollDelta) {
        let Some(hit) = self.hit(None) else { return };
        let Some(view) = &self.view else { return };
        // nvim har bir g'ildirak eventida o'zi 3 qator suradi ('mousescroll').
        let to_nvim = self.overlay.is_none() && matches!(hit, Hit::Grid(Panel::Editor, ..));
        let per_step = if to_nvim { 1.0 } else { 3.0 };
        let steps = match delta {
            MouseScrollDelta::LineDelta(_, y) => y as f64 * per_step,
            MouseScrollDelta::PixelDelta(p) => {
                p.y / view.renderer.scene.cell().height as f64 * per_step / 3.0
            }
        };
        self.mouse.scroll += steps;
        let whole = self.mouse.scroll.trunc() as i32;
        self.mouse.scroll -= whole as f64;
        if whole == 0 {
            return;
        }
        self.dirty |= !to_nvim;
        if let Some(overlay) = &mut self.overlay {
            if let Overlay::Picker(picker) = overlay {
                picker.wheel(whole);
            }
            return;
        }
        let (panel, row, col) = match hit {
            Hit::Tree => return self.tree.wheel(whole),
            Hit::Tabs | Hit::Shells => return,
            Hit::Grid(panel, row, col, _) => (panel, row, col),
        };
        match self.term(panel) {
            Some(terminal) => terminal.wheel(whole, row, col),
            _ => {
                let action = if whole > 0 { "up" } else { "down" };
                for _ in 0..whole.unsigned_abs() {
                    self.nvim.mouse("wheel", action, &self.mouse_mods(), row, col);
                }
            }
        }
    }

    fn draw(&mut self) {
        let Some(view) = &mut self.view else { return };
        let began = Instant::now();
        self.dirty = false;
        let layout = view.layout;
        let screen = view.renderer.size();
        // O'qish threadi `flush`da shu qulfni kutadi: kadr ~1 ms, shuning uchun ushlab turiladi.
        let ui = self.nvim.ui.lock().unwrap();
        let (focus, state) = (self.focus, &self.state);
        let (shells, shell, claude) = (&self.shells, self.shell, &self.claude);
        let titles: Vec<&str> = shells.iter().map(|s| s.title.as_str()).collect();
        let tree = RefCell::new(&mut self.tree);
        let overlay = RefCell::new(&mut self.overlay);
        let toast_until = Cell::new(None);
        let (dismissed, hovered) = (self.dismissed, self.mouse.close);
        let cell = view.renderer.scene.cell();
        let page = start::shown(state, &ui)
            .then(|| {
                let size = (cell.width, cell.height);
                start::Page::new(layout.editor, size, state.recent.len())
            })
            .flatten();
        let row = self.mouse.start;
        let frame = view.renderer.draw(theme::BACKGROUND, theme::OPACITY, |scene| {
            let free =
                !matches!(**overlay.borrow(), Some(Overlay::Picker(_))) && ui.cmdline.is_empty();
            match &page {
                Some(page) => page.draw(scene, state, row),
                None => draw_nvim(scene, &ui, layout.editor, free && focus == Panel::Editor),
            }
            if let (Some(active), Some((area, rect))) = (shells.get(shell), layout.terminal) {
                scene.back(area.x, area.y, area.w, 1, theme::DIVIDER);
                chrome::draw_shells(scene, layout.shells, &titles, shell);
                active.terminal.draw(scene, rect, free && focus == Panel::Terminal);
            }
            if let (Some(claude), Some((area, rect))) = (claude, layout.claude) {
                scene.back(area.x, area.y, 1, area.h, theme::DIVIDER);
                claude.draw(scene, rect, free && focus == Panel::Claude);
            }
            if let Some(area) = layout.tree {
                tree.borrow_mut().draw(scene, area, free && focus == Panel::Tree);
            }
            chrome::draw_titlebar(scene, layout.titlebar);
            chrome::draw_tabs(scene, layout.tabs, state, hovered);
            let pending = overlay.borrow();
            let panel = match (&**pending, focus) {
                (Some(Overlay::Menu(menu)), _) => Some(menu.path.as_str()),
                (_, Panel::Editor) => None,
                (_, Panel::Terminal) => Some("TERMINAL"),
                (_, Panel::Claude) => Some("CLAUDE"),
                (_, Panel::Tree) => Some("FAYLLAR"),
            };
            chrome::draw_status(scene, layout.status, &ui, state, panel);
            drop(pending);

            if let Some(popup) = &ui.popup {
                overlay::draw_completion(scene, popup, layout.editor);
            }
            let (top, bottom) = (layout.tabs.bottom(), layout.status.y);
            let editor = layout.editor;
            toast_until.set(overlay::draw_messages(scene, &ui, editor, top, bottom, dismissed));
            overlay::draw_cmdline(scene, &ui, screen);
            match &mut **overlay.borrow_mut() {
                Some(Overlay::Menu(menu)) => menu.draw(scene, screen, layout.status.y),
                Some(Overlay::Picker(picker)) => picker.draw(scene, screen),
                None => {}
            }
        });
        drop(ui);
        self.toast_until = toast_until.get();
        match frame {
            Frame::Presented => {
                self.perf.frame(began);
                self.last_frame = Some(began);
                if self.awaiting == Awaiting::Frame {
                    self.awaiting = Awaiting::Nothing;
                }
            }
            Frame::Retry => self.dirty = true,
            // Oyna yopiq: yana ko'ringanda `Occluded(false)` yoki `RedrawRequested` keladi.
            Frame::Skipped => {}
        }
    }

    fn answered(&mut self) {
        self.perf.update();
        if self.awaiting == Awaiting::Answer {
            self.awaiting = Awaiting::Frame;
        }
    }

    fn update_title(&self) {
        let Some(view) = &self.view else { return };
        let ui = self.nvim.ui.lock().unwrap();
        let title = if ui.title.is_empty() { "Qalam" } else { &ui.title };
        if view.window.title() != title {
            view.window.set_title(title);
        }
    }
}

impl ApplicationHandler<Wake> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        match self.open(el) {
            Ok(view) => {
                self.view = Some(view);
                self.dirty = true;
            }
            Err(e) => {
                self.error = Some(format!("oyna ochilmadi: {e}"));
                el.exit();
            }
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) {}

    fn user_event(&mut self, el: &ActiveEventLoop, wake: Wake) {
        match wake {
            Wake::NvimRedraw => {
                self.answered();
                // Amal savol berdi yoki matn so'radi: endi klavishlar o'shanga kerak.
                if self.held.as_ref().is_some_and(|h| h.call)
                    && !self.nvim.ui.lock().unwrap().cmdline.is_empty()
                {
                    self.release();
                }
                self.update_title();
                self.dirty = true;
            }
            // Ko'rinmayotgan terminal (masalan, orqadagi server) kadr chizdirmaydi.
            Wake::TermRedraw(panel, id) => {
                let visible = match panel {
                    Panel::Claude => self.open.claude,
                    _ => {
                        self.open.terminal
                            && self.shells.get(self.shell).is_some_and(|s| s.id == id)
                    }
                };
                if visible {
                    self.answered();
                    self.dirty = true;
                }
            }
            Wake::TermBusy(id, busy) => self.shell_checked(id, busy),
            Wake::TermTitle(id, title) => {
                if let Some(shell) = self.shells.iter_mut().find(|s| s.id == id) {
                    let title = shell_title(&title);
                    self.dirty |= self.open.terminal && shell.title != title;
                    shell.title = title;
                }
            }
            Wake::Trashed(path, Ok(())) => {
                self.run("actions.deleted", vec![path.to_string_lossy().into_owned().into()]);
            }
            Wake::Trashed(path, Err(e)) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                self.warn(&format!("{name} o'chirilmadi: {e}"));
            }
            Wake::TermExit(Panel::Claude, _) => {
                self.claude = None;
                self.open.claude = false;
                self.relayout();
                if self.focus == Panel::Claude {
                    self.set_focus(Panel::Editor);
                }
            }
            Wake::TermExit(_, id) => self.shell_exited(id),
            Wake::NvimExit => el.exit(),
            Wake::Note(note) => self.note(note),
            Wake::Tree(number, rows) => {
                self.tree.loaded(number, rows);
                self.dirty |= self.open.tree;
            }
            Wake::Picker(id, reply) => {
                // Yopilgan oynaning kechikkan javobi tashlab ketiladi.
                if let Some(Overlay::Picker(picker)) = &mut self.overlay
                    && picker.id == id
                {
                    self.dirty = true;
                    match picker.reply(reply) {
                        Some(outcome) => self.picked(outcome),
                        // Hech narsa topilmadi: oyna ochiq qoladi, klavishlar unga boradi.
                        None if !picker.waiting() => self.release(),
                        None => {}
                    }
                }
            }
            Wake::Bench(keys) => {
                self.perf.key();
                self.awaiting = Awaiting::Answer;
                self.nvim.input(&keys);
            }
            Wake::Paste(text) if self.overlay.is_some() || self.focus == Panel::Tree => {
                let line = text.lines().next().unwrap_or_default().to_owned();
                if let Some(Overlay::Picker(picker)) = &mut self.overlay {
                    picker.key(Edit::Text(line));
                    self.dirty = true;
                }
            }
            Wake::Paste(text) => match self.term(self.focus) {
                Some(terminal) => terminal.paste(&text),
                _ => self.nvim.paste(&text),
            },
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.quit(),
            WindowEvent::Resized(size) => {
                if let Some(view) = &mut self.view {
                    view.renderer.resize(size.width, size.height);
                }
                self.relayout();
            }
            // Mac'da ochilishda ham keladi, masshtab esa o'zgarmagan bo'ladi.
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if self.view.as_ref().is_some_and(|v| v.scale != scale_factor) {
                    self.reload_font();
                }
            }
            WindowEvent::RedrawRequested => self.draw(),
            // Yopiq turganda o'tkazib yuborilgan kadr (Mac'da `RedrawRequested` kelmaydi).
            WindowEvent::Occluded(false) => self.dirty = true,
            WindowEvent::ModifiersChanged(mods) => self.mods = mods.state(),
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => {
                self.key(event, self.mods)
            }
            WindowEvent::CursorLeft { .. } => self.mouse_moved(-1.0, -1.0),
            WindowEvent::CursorMoved { position, .. } => self.mouse_moved(position.x, position.y),
            WindowEvent::MouseInput { state, button, .. } => self.mouse_button(state, button),
            WindowEvent::MouseWheel { delta, .. } => self.wheel(delta),
            WindowEvent::Focused(gained) => {
                if gained {
                    self.tree.refresh();
                }
                match self.term(self.focus) {
                    Some(terminal) => terminal.focus(gained),
                    _ => self.nvim.focus(gained),
                }
            }
            _ => {}
        }
    }

    /// Kadr faqat o'zgarish bo'lsa so'raladi va ekran chastotasidan oshmaydi. Klavishga
    /// birinchi javob bundan mustasno: u kutmasdan chiziladi.
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        // So'nadigan xabar uchun bitta kadr; undan keyin yana to'liq uyqu.
        if self.toast_until.is_some_and(|t| t <= Instant::now()) {
            self.toast_until = None;
            self.dirty = true;
        }
        // To'liq ekranga o'tganda oyna o'lchami o'zgarmasligi mumkin (Mac'da notch), sarlavha esa
        // yo'qoladi: `Resized` kelmaydi.
        let moved = |v: &View| {
            // Juda past oynada joylashuv sarlavhani qisqartiradi: xuddi shunday solishtiriladi.
            let room = v.layout.status.y as u32;
            platform::titlebar(&v.window).min(room) != v.layout.titlebar.h
        };
        if self.view.as_ref().is_some_and(moved) {
            self.relayout();
        }
        let (true, Some(view)) = (self.dirty, &self.view) else {
            let idle = self.toast_until.map_or(ControlFlow::Wait, ControlFlow::WaitUntil);
            return el.set_control_flow(idle);
        };
        let urgent = self.awaiting == Awaiting::Frame;
        let next = self.last_frame.map(|t| t + view.frame_time);
        match next.filter(|t| !urgent && *t > Instant::now()) {
            Some(next) => el.set_control_flow(ControlFlow::WaitUntil(next)),
            None => {
                el.set_control_flow(ControlFlow::Wait);
                view.window.request_redraw();
            }
        }
    }
}

fn button_name(button: MouseButton) -> Option<(&'static str, u8)> {
    match button {
        MouseButton::Left => Some(("left", 0)),
        MouseButton::Middle => Some(("middle", 1)),
        MouseButton::Right => Some(("right", 2)),
        _ => None,
    }
}

/// Tabdagi nom: ishlayotgan buyruq. Bo'sh turgan shell odatda `men@kompyuter:papka` yoki
/// papkani yozadi, bunda shell'ning o'z nomi qisqaroq va foydaliroq.
fn shell_title(title: &str) -> String {
    let title = title.trim();
    let prompt = title.contains('@') && title.contains(':');
    if title.is_empty() || prompt || title.starts_with(['~', '/']) {
        let shell = std::env::var("SHELL").unwrap_or_default();
        return shell.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or("shell").to_owned();
    }
    title.chars().filter(|c| !c.is_control()).collect()
}

fn draw_nvim(scene: &mut Scene, ui: &Ui, rect: Rect, focused: bool) {
    let m = scene.cell();
    let color = |c: Option<u32>, default: Color| c.map_or(default, rgb);
    let default_fg = color(ui.defaults.fg, theme::FOREGROUND);
    let default_bg = color(ui.defaults.bg, theme::BACKGROUND);
    if ui.defaults.bg.is_some() {
        let (w, h) = (rect.cols as u32 * m.width, rect.rows as u32 * m.height);
        scene.back(rect.x, rect.y, w, h, default_bg);
    }
    let resolve = |hl: u32| {
        let a = ui.attr(hl);
        let mut fg = color(a.fg, default_fg);
        let mut bg = a.bg.map(rgb);
        if a.dim {
            fg = theme::dim(fg);
        }
        if a.reverse {
            (fg, bg) = (bg.unwrap_or(default_bg), Some(fg));
        }
        Style {
            fg,
            bg,
            line: color(a.sp.or(ui.defaults.sp), fg),
            bold: a.bold,
            italic: a.italic,
            strike: a.strike,
            underline: a.underline,
        }
    };

    let mode = ui.mode();
    let cursor = match mode.shape {
        _ if !focused => Cursor::Hollow,
        Shape::Block => Cursor::Block,
        Shape::Horizontal(p) => Cursor::Underscore(p),
        Shape::Vertical(p) => Cursor::Bar(p),
    };
    // Sozlamada kursorga alohida rang berilgan bo'lsa, o'sha ishlatiladi.
    let cursor_colors =
        (mode.hl != 0).then(|| resolve(mode.hl)).and_then(|s| s.bg.map(|bg| (bg, s.fg)));

    // Oyna o'lchami o'zgarganda nvim bir muddat eski o'lchamda bo'ladi.
    for row in 0..ui.rows.min(rect.rows) {
        let cells = ui.row(row);
        for (col, cell) in cells.iter().enumerate().take(rect.cols) {
            if cell.ch == '\0' {
                continue;
            }
            let wide = cells.get(col + 1).is_some_and(|c| c.ch == '\0');
            let at = Slot {
                x: rect.x + (col as u32 * m.width) as i32,
                y: rect.y + (row as u32 * m.height) as i32,
                span: 1 + wide as u32,
            };
            let mut style = resolve(cell.hl);
            let here = !ui.busy && ui.cursor == (row, col);
            if here && cursor == Cursor::Block {
                style = paint::block_style(style, cursor_colors);
            }
            paint::cell(scene, at, cell.ch, cell.marks.as_deref().unwrap_or_default(), &style);
            if here {
                paint::cursor(scene, at, cursor, cursor_colors.map_or(theme::CURSOR, |c| c.0));
            }
        }
    }
}
