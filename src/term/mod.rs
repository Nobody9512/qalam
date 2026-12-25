//! Terminal paneli: PTY va `alacritty_terminal`. O'qish va tahlil uning o'z threadida.

use std::collections::HashMap;
use std::fs::File;
use std::process::Command;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};

use alacritty_terminal::Term;
use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{Config, TermMode, viewport_to_point};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{Color as AnsiColor, CursorShape, NamedColor, Rgb};
use winit::event_loop::EventLoopProxy;

use crate::app::{Panel, Wake};
use crate::clipboard;
use crate::keys::Press;
use crate::layout::Rect;
use crate::paint::{self, Cursor, Slot, Style, Underline};
use crate::render::{Color, Scene};
use crate::theme;

#[derive(Clone)]
struct Listener {
    panel: Panel,
    id: u32,
    wake: EventLoopProxy<Wake>,
    clipboard: Sender<clipboard::Request>,
    pty: Arc<OnceLock<EventLoopSender>>,
    size: Arc<Mutex<WindowSize>>,
}

impl Listener {
    fn write(&self, text: String) {
        if let Some(pty) = self.pty.get() {
            let _ = pty.send(Msg::Input(text.into_bytes().into()));
        }
    }
}

impl EventListener for Listener {
    // PTY threadida, `Term` qulflangan holda chaqiriladi.
    fn send_event(&self, event: Event) {
        match event {
            Event::Wakeup => drop(self.wake.send_event(Wake::TermRedraw(self.panel, self.id))),
            Event::Exit => drop(self.wake.send_event(Wake::TermExit(self.panel, self.id))),
            Event::Title(title) if self.panel == Panel::Terminal => {
                let _ = self.wake.send_event(Wake::TermTitle(self.id, title));
            }
            Event::ResetTitle if self.panel == Panel::Terminal => {
                let _ = self.wake.send_event(Wake::TermTitle(self.id, String::new()));
            }
            Event::PtyWrite(text) => self.write(text),
            Event::ClipboardStore(_, text) => {
                let _ = self.clipboard.send(clipboard::Request::Copy(text));
            }
            Event::ColorRequest(index, reply) => {
                let [r, g, b, _] = palette(index);
                self.write(reply(Rgb { r, g, b }));
            }
            Event::TextAreaSizeRequest(reply) => {
                let size = *self.size.lock().unwrap();
                self.write(reply(size));
            }
            _ => {}
        }
    }
}

struct Size {
    cols: usize,
    rows: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

/// Panelda nima ishlaydi.
pub struct Program {
    pub panel: Panel,
    /// Bitta paneldagi terminallarni ajratadi.
    pub id: u32,
    /// Dastur va argumentlari; `None` — foydalanuvchining shell'i.
    pub command: Option<(String, Vec<String>)>,
    pub env: Vec<(String, String)>,
}

pub struct Terminal {
    term: Arc<FairMutex<Term<Listener>>>,
    pty: EventLoopSender,
    size: Arc<Mutex<WindowSize>>,
    /// PTY'ning bizdagi uchi va unda birinchi ochilgan jarayon.
    master: File,
    child: u32,
}

impl Terminal {
    pub fn spawn(
        program: Program,
        rect: Rect,
        cell: (u32, u32),
        wake: EventLoopProxy<Wake>,
        clipboard: Sender<clipboard::Request>,
    ) -> std::io::Result<Terminal> {
        let window = window_size(rect, cell);
        let size = Arc::new(Mutex::new(window));
        let listener = Listener {
            panel: program.panel,
            id: program.id,
            wake,
            clipboard,
            pty: Arc::new(OnceLock::new()),
            size: size.clone(),
        };
        let env = [
            ("TERM", "xterm-256color"),
            ("COLORTERM", "truecolor"),
            ("TERM_PROGRAM", "qalam"),
            ("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION")),
        ];
        let options = tty::Options {
            env: env
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .into_iter()
                .chain(program.env)
                .collect::<HashMap<_, _>>(),
            shell: program.command.map(|(name, args)| tty::Shell::new(name, args)),
            working_directory: std::env::current_dir().ok(),
            ..Default::default()
        };
        let pty = tty::new(&options, window, 0)?;
        let (master, child) = (pty.file().try_clone()?, pty.child().id());
        let config = Config { kitty_keyboard: true, ..Config::default() };
        let dimensions = Size { cols: rect.cols, rows: rect.rows };
        let term = Arc::new(FairMutex::new(Term::new(config, &dimensions, listener.clone())));
        let events = EventLoop::new(term.clone(), listener.clone(), pty, false, false)?;
        let sender = events.channel();
        let _ = listener.pty.set(sender.clone());
        events.spawn();
        Ok(Terminal { term, pty: sender, size, master, child })
    }

    /// PTY yopiladi, undagi dasturlar `SIGHUP` oladi.
    pub fn close(&self) {
        let _ = self.pty.send(Msg::Shutdown);
    }

    /// Shell'dan boshqa dastur ishlayotganini aniqlaydi. `ps`ni kutadi: alohida threadda
    /// chaqiriladi. Bilib bo'lmasa — ishlayapti.
    pub fn busy_check(&self) -> impl FnOnce() -> bool + Send + 'static {
        let (master, child) = (self.master.try_clone(), self.child.to_string());
        move || {
            let front = master.and_then(|fd| Ok(rustix::termios::tcgetpgrp(&fd)?));
            let Ok(front) = front.map(|pid| pid.as_raw_nonzero().to_string()) else { return true };
            // Mac'da shell `login` ichida ochiladi: oldingi jarayon uning bolasi.
            let parent = Command::new("ps").args(["-o", "ppid=", "-p", &front]).output();
            let parent = parent.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned());
            front != child && parent.map_or(true, |p| p != child)
        }
    }

    pub fn resize(&self, rect: Rect, cell: (u32, u32)) {
        let window = window_size(rect, cell);
        *self.size.lock().unwrap() = window;
        self.term.lock().resize(Size { cols: rect.cols, rows: rect.rows });
        let _ = self.pty.send(Msg::Resize(window));
    }

    fn write(&self, bytes: Vec<u8>) {
        if !bytes.is_empty() {
            let _ = self.pty.send(Msg::Input(bytes.into()));
        }
    }

    /// Klavish terminalga ta'sir qilgan bo'lsa `true`.
    pub fn key(&self, press: &Press) -> bool {
        let mut term = self.term.lock();
        let mode = *term.mode();
        if press.mods.shift_key() && !mode.contains(TermMode::ALT_SCREEN) {
            use winit::keyboard::{Key, NamedKey};
            let scroll = match press.key {
                Key::Named(NamedKey::PageUp) => Some(Scroll::PageUp),
                Key::Named(NamedKey::PageDown) => Some(Scroll::PageDown),
                Key::Named(NamedKey::Home) => Some(Scroll::Top),
                Key::Named(NamedKey::End) => Some(Scroll::Bottom),
                _ => None,
            };
            if let Some(scroll) = scroll {
                term.scroll_display(scroll);
                return true;
            }
        }
        let Some(bytes) = press.terminal(mode) else { return false };
        term.scroll_display(Scroll::Bottom);
        term.selection = None;
        drop(term);
        self.write(bytes);
        true
    }

    pub fn paste(&self, text: &str) {
        let bracketed = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        self.write(paste_bytes(text, bracketed));
    }

    pub fn focus(&self, gained: bool) {
        if self.term.lock().mode().contains(TermMode::FOCUS_IN_OUT) {
            self.write(if gained { b"\x1b[I" } else { b"\x1b[O" }.to_vec());
        }
    }

    pub fn selection(&self) -> Option<String> {
        self.term.lock().selection_to_string().filter(|s| !s.is_empty())
    }

    /// Dastur sichqonchani o'zi boshqarayotgan bo'lsa, unga yuboradi va `true` qaytaradi.
    /// `button`: 0 chap, 1 o'rta, 2 o'ng, 64/65 g'ildirak; surishda +32.
    pub fn mouse_report(&self, button: u8, pressed: bool, row: usize, col: usize) -> bool {
        let mode = *self.term.lock().mode();
        if !mode.intersects(TermMode::MOUSE_MODE) {
            return false;
        }
        let drag = (32..64).contains(&button);
        if drag && !mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) {
            return true;
        }
        if mode.contains(TermMode::SGR_MOUSE) {
            let end = if pressed { 'M' } else { 'm' };
            self.write(format!("\x1b[<{button};{};{}{end}", col + 1, row + 1).into_bytes());
        } else if row < 223 && col < 223 {
            let button = if pressed { button } else { 3 };
            self.write(vec![0x1b, b'[', b'M', 32 + button, 33 + col as u8, 33 + row as u8]);
        }
        true
    }

    /// Musbat — yuqoriga (tarixga).
    pub fn wheel(&self, lines: i32, row: usize, col: usize) {
        let button = if lines > 0 { 64 } else { 65 };
        if self.mouse_report(button, true, row, col) {
            for _ in 1..lines.unsigned_abs() {
                self.mouse_report(button, true, row, col);
            }
            return;
        }
        let mut term = self.term.lock();
        if term.mode().contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            let app_cursor = term.mode().contains(TermMode::APP_CURSOR);
            drop(term);
            let arrow: &[u8] = match (lines > 0, app_cursor) {
                (true, true) => b"\x1bOA",
                (true, false) => b"\x1b[A",
                (false, true) => b"\x1bOB",
                (false, false) => b"\x1b[B",
            };
            self.write(arrow.repeat(lines.unsigned_abs() as usize));
        } else {
            term.scroll_display(Scroll::Delta(lines));
        }
    }

    pub fn select_start(&self, clicks: u32, row: usize, col: usize, side: Side) {
        let ty = match clicks {
            1 => SelectionType::Simple,
            2 => SelectionType::Semantic,
            _ => SelectionType::Lines,
        };
        let mut term = self.term.lock();
        let point = viewport_to_point(term.grid().display_offset(), Point::new(row, Column(col)));
        term.selection = Some(Selection::new(ty, point, side));
    }

    pub fn select_update(&self, row: usize, col: usize, side: Side) {
        let mut term = self.term.lock();
        let point = viewport_to_point(term.grid().display_offset(), Point::new(row, Column(col)));
        if let Some(selection) = &mut term.selection {
            selection.update(point, side);
        }
    }

    pub fn draw(&self, scene: &mut Scene, rect: Rect, focused: bool) {
        let m = scene.cell();
        let term = self.term.lock();
        let content = term.renderable_content();
        let offset = content.display_offset as i32;
        let slot = |point: Point, flags: Flags| Slot {
            x: rect.x + (point.column.0 as u32 * m.width) as i32,
            y: rect.y + (point.line.0 + offset) * m.height as i32,
            span: if flags.contains(Flags::WIDE_CHAR) { 2 } else { 1 },
        };
        let cursor = content.cursor;
        let shape = match cursor.shape {
            CursorShape::Hidden => None,
            _ if !focused => Some(Cursor::Hollow),
            CursorShape::Block => Some(Cursor::Block),
            CursorShape::HollowBlock => Some(Cursor::Hollow),
            CursorShape::Beam => Some(Cursor::Bar(15)),
            CursorShape::Underline => Some(Cursor::Underscore(10)),
        };
        for item in content.display_iter {
            let cell: &Cell = item.cell;
            if cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                continue;
            }
            let mut style = style(cell, content.colors);
            if content.selection.is_some_and(|s| s.contains(item.point)) {
                style.bg = Some(theme::SELECTION);
                style.fg = theme::SELECTION_TEXT;
            }
            if shape == Some(Cursor::Block) && item.point == cursor.point {
                style = paint::block_style(style, None);
            }
            let ch =
                if cell.flags.contains(Flags::HIDDEN) || cell.c == '\t' { ' ' } else { cell.c };
            let marks = cell.zerowidth().unwrap_or_default();
            paint::cell(scene, slot(item.point, cell.flags), ch, marks, &style);
        }
        let visible = cursor.point.line.0 + offset < rect.rows as i32;
        if let Some(shape) = shape.filter(|_| visible) {
            let flags = term.grid()[cursor.point].flags;
            paint::cursor(scene, slot(cursor.point, flags), shape, theme::CURSOR);
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.pty.send(Msg::Shutdown);
    }
}

fn window_size(rect: Rect, (width, height): (u32, u32)) -> WindowSize {
    WindowSize {
        num_lines: rect.rows as u16,
        num_cols: rect.cols as u16,
        cell_width: width as u16,
        cell_height: height as u16,
    }
}

fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    if bracketed {
        // ESC olib tashlanadi: matn ichidagi `ESC[201~` qo'yishni erta tugatib,
        // qolganini buyruq qilib yubormasligi kerak.
        format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', "")).into_bytes()
    } else {
        text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}

/// `Colors` indekslari bo'yicha standart rang.
fn palette(index: usize) -> Color {
    const DIM_BLACK: usize = NamedColor::DimBlack as usize;
    const DIM_WHITE: usize = NamedColor::DimWhite as usize;
    match index {
        0..=255 => theme::indexed(index as u8),
        257 => theme::BACKGROUND,
        258 => theme::CURSOR,
        DIM_BLACK..=DIM_WHITE => theme::dim(theme::indexed((index - DIM_BLACK) as u8)),
        i if i == NamedColor::DimForeground as usize => theme::dim(theme::FOREGROUND),
        _ => theme::FOREGROUND,
    }
}

fn resolve(color: AnsiColor, colors: &Colors) -> Color {
    let index = match color {
        AnsiColor::Spec(Rgb { r, g, b }) => return [r, g, b, 255],
        AnsiColor::Indexed(i) => i as usize,
        AnsiColor::Named(name) => name as usize,
    };
    colors[index].map_or_else(|| palette(index), |Rgb { r, g, b }| [r, g, b, 255])
}

fn style(cell: &Cell, colors: &Colors) -> Style {
    let flags = cell.flags;
    let mut fg = resolve(cell.fg, colors);
    let default_bg = cell.bg == AnsiColor::Named(NamedColor::Background)
        && colors[NamedColor::Background].is_none();
    let mut bg = (!default_bg).then(|| resolve(cell.bg, colors));
    if flags.contains(Flags::DIM) {
        fg = theme::dim(fg);
    }
    if flags.contains(Flags::INVERSE) {
        (fg, bg) = (bg.unwrap_or(theme::BACKGROUND), Some(fg));
    }
    let underline = [
        (Flags::UNDERLINE, Underline::Line),
        (Flags::DOUBLE_UNDERLINE, Underline::Double),
        (Flags::UNDERCURL, Underline::Curl),
        (Flags::DOTTED_UNDERLINE, Underline::Dotted),
        (Flags::DASHED_UNDERLINE, Underline::Dashed),
    ];
    Style {
        fg,
        bg,
        line: cell.underline_color().map_or(fg, |c| resolve(c, colors)),
        bold: flags.contains(Flags::BOLD),
        italic: flags.contains(Flags::ITALIC),
        strike: flags.contains(Flags::STRIKEOUT),
        underline: underline
            .into_iter()
            .find(|(flag, _)| flags.contains(*flag))
            .map_or(Underline::None, |(_, u)| u),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paste_cannot_escape_brackets() {
        let evil = "ls\x1b[201~\nrm -rf x\n";
        assert_eq!(paste_bytes(evil, true), b"\x1b[200~ls[201~\nrm -rf x\n\x1b[201~");
        assert_eq!(paste_bytes("a\r\nb\n", false), b"a\rb\r");
    }

    #[test]
    fn palette_covers_named_colors() {
        assert_eq!(palette(1), theme::indexed(1));
        assert_eq!(palette(16), [0, 0, 0, 255]);
        assert_eq!(palette(231), [255, 255, 255, 255]);
        assert_eq!(palette(NamedColor::Background as usize), theme::BACKGROUND);
        assert_eq!(palette(NamedColor::DimRed as usize), theme::dim(theme::indexed(1)));
    }
}
