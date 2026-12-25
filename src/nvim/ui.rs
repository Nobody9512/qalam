//! Neovim ekrani holati: `redraw` eventlari shu yerda qo'llanadi (`:help ui-linegrid`).

use std::sync::Arc;
use std::time::Instant;

use rmpv::Value;

use crate::paint::Underline;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cell {
    /// `'\0'` — ikki katakli belgining o'ng yarmi.
    pub ch: char,
    pub hl: u32,
    /// Asosiy belgi ustiga tushadigan birikuvchi belgilar.
    pub marks: Option<Box<[char]>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Attr {
    pub fg: Option<u32>,
    pub bg: Option<u32>,
    pub sp: Option<u32>,
    pub reverse: bool,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub dim: bool,
    pub underline: Underline,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Shape {
    #[default]
    Block,
    /// Balandlikning foizi.
    Horizontal(u32),
    /// Kenglikning foizi.
    Vertical(u32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mode {
    pub shape: Shape,
    pub hl: u32,
}

/// Buyruq qatori, qidiruv yoki savol.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cmdline {
    pub text: String,
    /// Kursor o'rni, baytlarda.
    pub pos: usize,
    /// `:`, `/`, `?` yoki savolda bo'sh.
    pub first: String,
    pub prompt: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PopupItem {
    pub word: String,
    pub kind: String,
    pub menu: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Popup {
    pub items: Arc<Vec<PopupItem>>,
    pub selected: Option<usize>,
    /// (qator, ustun); buyruq qatori uchun `None`.
    pub anchor: Option<(usize, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MessageKind {
    Info,
    Warning,
    Error,
    /// Buyruq natijasi: keyingi klavishgacha turadi.
    Output,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    id: Value,
    pub kind: MessageKind,
    pub text: String,
    pub at: Instant,
}

const KEEP_MESSAGES: usize = 200;

#[derive(Default)]
pub struct Ui {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Cell>,
    attrs: Vec<Attr>,
    /// `hl_id` 0: nvim'ning standart ranglari.
    pub defaults: Attr,
    modes: Vec<Mode>,
    mode: usize,
    /// (qator, ustun)
    pub cursor: (usize, usize),
    pub busy: bool,
    pub title: String,
    pub mode_name: String,
    pub cmdline: Vec<Cmdline>,
    /// Savoldan oldin keladigan matn (`confirm`).
    pub question: String,
    /// Savol qatori yopildi. Noto'g'ri klavishda nvim uni shu zahoti qayta ochadi, shuning
    /// uchun matn faqat keyingi `flush`da o'chiriladi.
    answered: bool,
    pub popup: Option<Popup>,
    pub messages: Vec<Message>,
    pub showcmd: String,
    pub recording: String,
    pub ruler: String,
}

/// Bitta `redraw` xabaridan keyin chaqiruvchi bilishi kerak bo'lgan narsa.
#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    pub flush: bool,
    pub restart: Option<(String, Value)>,
}

impl Ui {
    pub fn row(&self, row: usize) -> &[Cell] {
        &self.cells[row * self.cols..(row + 1) * self.cols]
    }

    pub fn attr(&self, hl: u32) -> Attr {
        self.attrs.get(hl as usize).copied().unwrap_or_default()
    }

    pub fn mode(&self) -> Mode {
        self.modes.get(self.mode).copied().unwrap_or_default()
    }

    /// Xotirani qayta ajratmasdan nusxa oladi.
    pub fn copy_from(&mut self, other: &Ui) {
        self.cols = other.cols;
        self.rows = other.rows;
        self.cells.clone_from(&other.cells);
        self.attrs.clone_from(&other.attrs);
        self.defaults = other.defaults;
        self.modes.clone_from(&other.modes);
        self.mode = other.mode;
        self.cursor = other.cursor;
        self.busy = other.busy;
        self.title.clone_from(&other.title);
        self.mode_name.clone_from(&other.mode_name);
        self.cmdline.clone_from(&other.cmdline);
        self.question.clone_from(&other.question);
        self.popup.clone_from(&other.popup);
        self.messages.clone_from(&other.messages);
        self.showcmd.clone_from(&other.showcmd);
        self.recording.clone_from(&other.recording);
        self.ruler.clone_from(&other.ruler);
    }

    /// `batch` — `["event", args, args, ...]` ro'yxati. Notanish eventlar tashlab ketiladi.
    pub fn apply(&mut self, batch: &[Value]) -> Outcome {
        let mut out = Outcome::default();
        for event in batch {
            let Some((Value::String(name), calls)) = event.as_array().and_then(|e| e.split_first())
            else {
                continue;
            };
            let name = name.as_str().unwrap_or_default();
            for args in calls.iter().filter_map(|c| c.as_array()) {
                match name {
                    "flush" => {
                        out.flush = true;
                        if std::mem::take(&mut self.answered) && self.cmdline.is_empty() {
                            self.question.clear();
                        }
                    }
                    "restart" => {
                        if let Some(addr) = args.first().and_then(Value::as_str) {
                            let config = args.get(1).cloned().unwrap_or(Value::Map(vec![]));
                            out.restart = Some((addr.into(), config));
                        }
                    }
                    // Noto'g'ri tuzilgan event ekranni buzmasligi kerak, shuning uchun
                    // argumentlar yetishmasa shunchaki o'tkazib yuboriladi.
                    _ => drop(self.event(name, args)),
                }
            }
        }
        out
    }

    fn event(&mut self, name: &str, args: &[Value]) -> Option<()> {
        let int = |i: usize| args.get(i).and_then(Value::as_i64);
        let index = |i: usize| int(i).and_then(|v| usize::try_from(v).ok());
        match name {
            "grid_line" => self.line(index(1)?, index(2)?, args.get(3)?.as_array()?),
            "grid_cursor_goto" => self.cursor = (index(1)?, index(2)?),
            "grid_scroll" => {
                self.scroll(index(1)?, index(2)?, index(3)?, index(4)?, int(5)?);
            }
            "grid_clear" => self.cells.fill(blank()),
            "grid_resize" => self.resize(index(1)?, index(2)?),
            "default_colors_set" => {
                let color = |i| int(i).and_then(|v| u32::try_from(v).ok());
                self.defaults =
                    Attr { fg: color(0), bg: color(1), sp: color(2), ..Attr::default() };
            }
            "hl_attr_define" => {
                let id = index(0)?;
                if self.attrs.len() <= id {
                    self.attrs.resize(id + 1, Attr::default());
                }
                self.attrs[id] = parse_attr(args.get(1)?.as_map()?);
            }
            "mode_info_set" => {
                let styled = args.first()?.as_bool()?;
                self.modes = args
                    .get(1)?
                    .as_array()?
                    .iter()
                    .map(|m| {
                        m.as_map().filter(|_| styled).map(|m| parse_mode(m)).unwrap_or_default()
                    })
                    .collect();
            }
            "mode_change" => {
                self.mode = index(1)?;
                self.mode_name = args.first()?.as_str()?.to_owned();
            }
            "cmdline_show" => {
                let level = index(5)?.max(1);
                self.cmdline.resize(level, Cmdline::default());
                self.cmdline[level - 1] = Cmdline {
                    text: chunks(args.first()?),
                    pos: index(1)?,
                    first: args.get(2)?.as_str()?.to_owned(),
                    prompt: args.get(3)?.as_str().unwrap_or_default().to_owned(),
                };
            }
            "cmdline_pos" => self.cmdline.get_mut(index(1)?.checked_sub(1)?)?.pos = index(0)?,
            "cmdline_hide" => {
                self.cmdline.truncate(index(0)?.saturating_sub(1));
                self.answered = true;
            }
            "popupmenu_show" => {
                let field = |item: &Value, i: usize| {
                    let text = item.as_array().and_then(|a| a.get(i)).and_then(Value::as_str);
                    text.unwrap_or_default().to_owned()
                };
                let items = args.first()?.as_array()?.iter().map(|item| PopupItem {
                    word: field(item, 0),
                    kind: field(item, 1),
                    menu: field(item, 2),
                });
                let on_grid = int(4)? >= 0;
                self.popup = Some(Popup {
                    items: Arc::new(items.collect()),
                    selected: index(1),
                    anchor: on_grid.then_some((index(2)?, index(3)?)),
                });
            }
            "popupmenu_select" => self.popup.as_mut()?.selected = index(0),
            "popupmenu_hide" => self.popup = None,
            "msg_show" => self.message(args)?,
            "msg_showcmd" => self.showcmd = chunks(args.first()?),
            "msg_showmode" => self.recording = chunks(args.first()?),
            "msg_ruler" => self.ruler = chunks(args.first()?),
            "msg_history_show" => {
                let entries = args.first()?.as_array()?.iter().filter_map(|e| e.as_array());
                let lines: Vec<_> = entries.filter_map(|e| e.get(1)).map(chunks).collect();
                self.push_message(Value::Nil, MessageKind::Output, lines.join("\n"));
            }
            "busy_start" => self.busy = true,
            "busy_stop" => self.busy = false,
            "set_title" => self.title = args.first()?.as_str()?.to_owned(),
            _ => {}
        }
        Some(())
    }

    fn message(&mut self, args: &[Value]) -> Option<()> {
        let text = chunks(args.get(1)?);
        let flag = |i: usize| args.get(i).and_then(Value::as_bool).unwrap_or(false);
        let (replace, append) = (flag(2), flag(4));
        let id = args.get(5).cloned().unwrap_or(Value::Nil);
        let kind = match args.first()?.as_str()? {
            // Holat qatorida yoki tugatish oynasida o'zi ko'rinib turadi.
            "empty" | "completion" | "undo" | "search_cmd" | "search_count" | "wildlist" => {
                return None;
            }
            "confirm" => {
                self.question = text;
                self.answered = false;
                return None;
            }
            "emsg" | "echoerr" | "lua_error" | "rpc_error" => MessageKind::Error,
            "wmsg" => MessageKind::Warning,
            "list_cmd" | "shell_out" | "shell_err" | "shell_cmd" | "shell_ret" | "verbose" => {
                MessageKind::Output
            }
            _ if text.lines().count() > 3 => MessageKind::Output,
            _ => MessageKind::Info,
        };
        if text.trim().is_empty() {
            return None;
        }
        let last = self.messages.last_mut();
        if let Some(last) = last.filter(|_| append) {
            last.text.push_str(&text);
            return None;
        }
        if replace {
            self.messages.pop();
        }
        self.push_message(id, kind, text);
        Some(())
    }

    fn push_message(&mut self, id: Value, kind: MessageKind, text: String) {
        if !id.is_nil() {
            self.messages.retain(|m| m.id != id);
        }
        let excess = (self.messages.len() + 1).saturating_sub(KEEP_MESSAGES);
        self.messages.drain(..excess);
        self.messages.push(Message { id, kind, text, at: Instant::now() });
    }

    fn resize(&mut self, cols: usize, rows: usize) {
        let mut cells = vec![blank(); cols * rows];
        for row in 0..rows.min(self.rows) {
            let n = cols.min(self.cols);
            cells[row * cols..row * cols + n].clone_from_slice(&self.row(row)[..n]);
        }
        (self.cols, self.rows, self.cells) = (cols, rows, cells);
    }

    fn line(&mut self, row: usize, start: usize, cells: &[Value]) {
        if row >= self.rows {
            return;
        }
        let line = &mut self.cells[row * self.cols..(row + 1) * self.cols];
        let mut col = start;
        let mut hl = 0;
        for cell in cells.iter().filter_map(|c| c.as_array()) {
            let text = cell.first().and_then(Value::as_str).unwrap_or_default();
            if let Some(id) = cell.get(1).and_then(Value::as_u64) {
                hl = id as u32;
            }
            let repeat = cell.get(2).and_then(Value::as_u64).unwrap_or(1) as usize;
            let mut chars = text.chars();
            let ch = chars.next().unwrap_or('\0');
            let marks: Vec<char> = chars.collect();
            let marks = (!marks.is_empty()).then(|| marks.into_boxed_slice());
            let end = (col + repeat).min(line.len());
            if col < end {
                line[col..end].fill(Cell { ch, hl, marks });
            }
            col += repeat;
        }
    }

    fn scroll(&mut self, top: usize, bot: usize, left: usize, right: usize, by: i64) {
        let (bot, right) = (bot.min(self.rows), right.min(self.cols));
        let distance = by.unsigned_abs() as usize;
        if left >= right || top + distance >= bot {
            return;
        }
        let mut copy = |from: usize, to: usize| {
            for col in left..right {
                self.cells.swap(from * self.cols + col, to * self.cols + col);
            }
        };
        if by > 0 {
            (top + distance..bot).for_each(|row| copy(row, row - distance));
        } else {
            (top..bot - distance).rev().for_each(|row| copy(row, row + distance));
        }
    }
}

/// `[[attr_id, matn, hl_id], ...]` bo'laklarini bitta matnga qo'shadi.
fn chunks(content: &Value) -> String {
    let parts = content.as_array().into_iter().flatten();
    parts.filter_map(|c| c.as_array()?.get(1)?.as_str()).collect()
}

fn blank() -> Cell {
    Cell { ch: ' ', hl: 0, marks: None }
}

fn parse_attr(map: &[(Value, Value)]) -> Attr {
    let mut a = Attr::default();
    for (key, value) in map {
        let color = value.as_u64().map(|v| v as u32);
        let on = value.as_bool().unwrap_or(false);
        match key.as_str().unwrap_or_default() {
            "foreground" => a.fg = color,
            "background" => a.bg = color,
            "special" => a.sp = color,
            "reverse" => a.reverse = on,
            "bold" => a.bold = on,
            "italic" => a.italic = on,
            "strikethrough" => a.strike = on,
            "dim" => a.dim = on,
            "underline" if on => a.underline = Underline::Line,
            "underdouble" if on => a.underline = Underline::Double,
            "undercurl" if on => a.underline = Underline::Curl,
            "underdotted" if on => a.underline = Underline::Dotted,
            "underdashed" if on => a.underline = Underline::Dashed,
            _ => {}
        }
    }
    a
}

fn parse_mode(map: &[(Value, Value)]) -> Mode {
    let get = |name: &str| map.iter().find(|(k, _)| k.as_str() == Some(name)).map(|(_, v)| v);
    let percent = get("cell_percentage").and_then(Value::as_u64).filter(|p| *p > 0);
    let percent = percent.unwrap_or(25) as u32;
    Mode {
        shape: match get("cursor_shape").and_then(Value::as_str) {
            Some("horizontal") => Shape::Horizontal(percent),
            Some("vertical") => Shape::Vertical(percent),
            _ => Shape::Block,
        },
        hl: get("attr_id").and_then(Value::as_u64).unwrap_or(0) as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arr(items: Vec<Value>) -> Value {
        Value::Array(items)
    }

    fn ev(name: &str, args: Vec<Value>) -> Value {
        arr(vec![name.into(), arr(args)])
    }

    fn line(row: i64, col: i64, cells: Vec<Vec<Value>>) -> Value {
        let cells = arr(cells.into_iter().map(arr).collect());
        ev("grid_line", vec![1.into(), row.into(), col.into(), cells, false.into()])
    }

    fn screen(cols: i64, rows: &[&str]) -> Ui {
        let mut ui = Ui::default();
        ui.apply(&[ev("grid_resize", vec![1.into(), cols.into(), (rows.len() as i64).into()])]);
        for (i, text) in rows.iter().enumerate() {
            let cells = text.chars().map(|c| vec![c.to_string().into(), 0.into()]).collect();
            ui.apply(&[line(i as i64, 0, cells)]);
        }
        ui
    }

    fn text(ui: &Ui) -> Vec<String> {
        (0..ui.rows).map(|r| ui.row(r).iter().map(|c| c.ch).collect()).collect()
    }

    fn scroll(top: i64, bot: i64, left: i64, right: i64, by: i64) -> Value {
        let args = [1, top, bot, left, right, by, 0];
        ev("grid_scroll", args.into_iter().map(Value::from).collect())
    }

    #[test]
    fn line_repeats_and_inherits_highlight() {
        let mut ui = screen(6, &["......"]);
        let cells = vec![
            vec!["a".into(), 7.into()],
            vec!["b".into()],
            vec!["-".into(), 3.into(), 9.into()],
        ];
        ui.apply(&[line(0, 1, cells)]);
        assert_eq!(text(&ui), [".ab---"]);
        let hl: Vec<u32> = ui.row(0).iter().map(|c| c.hl).collect();
        assert_eq!(hl, [0, 7, 7, 3, 3, 3]);
    }

    #[test]
    fn wide_and_combining_characters() {
        let mut ui = screen(4, &["...."]);
        ui.apply(&[line(
            0,
            0,
            vec![vec!["漢".into(), 0.into()], vec!["".into()], vec!["e\u{301}".into()]],
        )]);
        assert_eq!(text(&ui), ["漢\0e."]);
        assert_eq!(ui.row(0)[2].marks.as_deref(), Some(&['\u{301}'][..]));
    }

    #[test]
    fn scrolls_both_ways_inside_region() {
        let mut ui = screen(3, &["aaa", "bbb", "ccc", "ddd"]);
        ui.apply(&[scroll(0, 3, 1, 3, 1)]);
        assert_eq!(text(&ui)[0], "abb");
        assert_eq!(text(&ui)[1], "bcc");
        assert_eq!(text(&ui)[3], "ddd");

        let mut ui = screen(1, &["a", "b", "c", "d"]);
        ui.apply(&[scroll(0, 4, 0, 1, -2)]);
        assert_eq!(text(&ui)[2..], ["a", "b"]);
    }

    #[test]
    fn bad_events_do_not_panic() {
        let mut ui = screen(2, &["ab", "cd"]);
        ui.apply(&[
            Value::Nil,
            ev("grid_line", vec![1.into()]),
            line(9, 0, vec![vec!["x".into()]]),
            line(0, 5, vec![vec!["x".into(), 0.into(), 99.into()]]),
            scroll(0, 99, 0, 99, 50),
            scroll(5, 2, 0, 2, 1),
            ev("yangi_event", vec![1.into(), 2.into()]),
        ]);
        assert_eq!(text(&ui), ["ab", "cd"]);
    }

    #[test]
    fn unset_default_colors_stay_unset() {
        let mut ui = Ui::default();
        ui.apply(&[ev("default_colors_set", vec![0xffffff.into(), (-1).into(), (-1).into()])]);
        assert_eq!((ui.defaults.fg, ui.defaults.bg), (Some(0xffffff), None));
    }

    #[test]
    fn reports_flush_and_restart() {
        let mut ui = Ui::default();
        let out = ui.apply(&[
            ev("restart", vec!["/tmp/s".into(), Value::Map(vec![])]),
            ev("flush", vec![]),
        ]);
        assert!(out.flush);
        assert_eq!(out.restart, Some(("/tmp/s".into(), Value::Map(vec![]))));
    }

    fn text_chunks(text: &str) -> Value {
        arr(vec![arr(vec![0.into(), text.into(), 0.into()])])
    }

    #[test]
    fn nested_cmdline_and_question() {
        let show = |text: &str, level: i64| {
            let args =
                vec![text_chunks(text), 1.into(), ":".into(), "".into(), 0.into(), level.into()];
            ev("cmdline_show", args)
        };
        let mut ui = Ui::default();
        ui.apply(&[show("echo", 1), show("ichki", 2)]);
        assert_eq!(ui.cmdline.len(), 2);
        ui.apply(&[ev("cmdline_hide", vec![2.into(), false.into()])]);
        assert_eq!(ui.cmdline.last().unwrap().text, "echo");
        ui.apply(&[ev("cmdline_hide", vec![1.into(), false.into()])]);
        assert!(ui.cmdline.is_empty());

        // Noto'g'ri klavish: qator yopilib qayta ochiladi, savol qoladi.
        ui.question = "Saqlansinmi?".into();
        let hide = || ev("cmdline_hide", vec![1.into(), false.into()]);
        ui.apply(&[show("", 1), hide(), show("", 1), ev("flush", vec![])]);
        assert_eq!(ui.question, "Saqlansinmi?");
        ui.apply(&[hide(), ev("flush", vec![])]);
        assert_eq!(ui.question, "");
    }

    #[test]
    fn messages_replace_append_and_filter() {
        let msg = |kind: &str, text: &str, replace: bool, append: bool| {
            let args = vec![
                kind.into(),
                text_chunks(text),
                replace.into(),
                true.into(),
                append.into(),
                Value::Nil,
            ];
            ev("msg_show", args)
        };
        let mut ui = Ui::default();
        ui.apply(&[
            msg("emsg", "E1", false, false),
            msg("echo", "a", false, false),
            msg("echo", "b", false, true),
            msg("search_count", "[1/2]", false, false),
        ]);
        let texts: Vec<_> = ui.messages.iter().map(|m| (m.kind, m.text.as_str())).collect();
        assert_eq!(texts, [(MessageKind::Error, "E1"), (MessageKind::Info, "ab")]);
        ui.apply(&[msg("echo", "c", true, false), msg("confirm", "Saqlansinmi?", false, false)]);
        assert_eq!(ui.messages.last().unwrap().text, "c");
        assert_eq!(ui.question, "Saqlansinmi?");
    }

    #[test]
    fn popup_for_grid_and_cmdline() {
        let item = arr(vec!["qosh".into(), "Method".into(), "".into(), "".into()]);
        let show = |selected: i64, grid: i64| {
            let args =
                vec![arr(vec![item.clone()]), selected.into(), 4.into(), 7.into(), grid.into()];
            ev("popupmenu_show", args)
        };
        let mut ui = Ui::default();
        ui.apply(&[show(-1, 1)]);
        let popup = ui.popup.clone().unwrap();
        assert_eq!((popup.selected, popup.anchor), (None, Some((4, 7))));
        ui.apply(&[show(0, -1), ev("popupmenu_select", vec![0.into()])]);
        assert_eq!(ui.popup.as_ref().unwrap().anchor, None);
        ui.apply(&[ev("popupmenu_hide", vec![])]);
        assert!(ui.popup.is_none());
    }
}
