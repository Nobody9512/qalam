//! Neovim jarayoni va u bilan MessagePack-RPC aloqasi.
//!
//! O'qish va yozish alohida threadlarda: UI thread pipe'ni hech qachon kutmaydi.

pub mod note;
mod runtime;
pub mod ui;

use std::io::{BufReader, BufWriter, Read, Write};
use std::os::unix::net::UnixStream;
use std::process::Stdio;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use rmpv::Value;
use winit::event_loop::EventLoopProxy;

use crate::app::Wake;
use crate::platform;
use note::Note;
use ui::Ui;

enum Out {
    Message(Value),
    /// `:restart`dan keyin yozish yangi serverga o'tadi.
    Reconnect(Box<dyn Write + Send>),
}

pub struct Nvim {
    out: Sender<Out>,
    /// Oxirgi `flush` holati.
    pub ui: Arc<Mutex<Ui>>,
    size: Arc<Mutex<(usize, usize)>>,
}

impl Nvim {
    /// Jarayon darhol boshlanadi, lekin `attach`gacha sozlamalarni o'qimay kutadi.
    pub fn spawn(args: &[String], wake: EventLoopProxy<Wake>) -> std::io::Result<Nvim> {
        runtime::install()?;
        let mut child = platform::nvim_command()
            // Foydalanuvchining `~/.config/nvim` sozlamasi o'qilmaydi, holati ham alohida.
            .env("NVIM_APPNAME", runtime::APPNAME)
            .args(["--embed", "-u", "NORC"])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let stdin = child.stdin.take().expect("stdin piped");
        let stdout = child.stdout.take().expect("stdout piped");

        let (out, rx) = mpsc::channel();
        let ui = Arc::new(Mutex::new(Ui::default()));
        let size = Arc::new(Mutex::new((0, 0)));
        thread::Builder::new()
            .name("nvim-write".into())
            .spawn(move || write_loop(Box::new(stdin), rx))?;
        let reader = Reader { out: out.clone(), ui: ui.clone(), size: size.clone(), wake };
        thread::Builder::new().name("nvim-read".into()).spawn(move || {
            reader.run(Box::new(stdout));
            let _ = child.wait();
        })?;
        Ok(Nvim { out, ui, size })
    }

    pub fn attach(&self, cols: usize, rows: usize) {
        *self.size.lock().unwrap() = (cols, rows);
        let _ = self.out.send(Out::Message(attach_request(cols, rows)));
    }

    pub fn resize(&self, cols: usize, rows: usize) {
        *self.size.lock().unwrap() = (cols, rows);
        self.notify("nvim_ui_try_resize", vec![cols.into(), rows.into()]);
    }

    pub fn input(&self, keys: &str) {
        self.notify("nvim_input", vec![keys.into()]);
    }

    pub fn paste(&self, text: &str) {
        self.notify("nvim_paste", vec![text.into(), true.into(), (-1).into()]);
    }

    pub fn command(&self, command: &str) {
        self.notify("nvim_command", vec![command.into()]);
    }

    /// `require("qalam.<modul>").<funksiya>(...)`
    pub fn call(&self, function: &str, args: Vec<Value>) {
        let (module, name) = function.rsplit_once('.').expect("modul.funksiya");
        let code = format!("require('qalam.{module}').{name}(...)");
        self.notify("nvim_exec_lua", vec![code.into(), Value::Array(args)]);
    }

    pub fn focus(&self, gained: bool) {
        self.notify("nvim_ui_set_focus", vec![gained.into()]);
    }

    pub fn mouse(&self, button: &str, action: &str, mods: &str, row: usize, col: usize) {
        let args =
            vec![button.into(), action.into(), mods.into(), 0.into(), row.into(), col.into()];
        self.notify("nvim_input_mouse", args);
    }

    fn notify(&self, method: &str, args: Vec<Value>) {
        let message = Value::Array(vec![2.into(), method.into(), Value::Array(args)]);
        let _ = self.out.send(Out::Message(message));
    }
}

fn request(method: &str, args: Vec<Value>) -> Value {
    // Javoblar faqat xatoni ko'rsatish uchun o'qiladi, shuning uchun id bir xil.
    Value::Array(vec![0.into(), 0.into(), method.into(), Value::Array(args)])
}

fn attach_request(cols: usize, rows: usize) -> Value {
    let options =
        ["rgb", "ext_linegrid", "ext_termcolors", "ext_popupmenu", "ext_cmdline", "ext_messages"]
            .map(|name| (Value::from(name), Value::from(true)))
            .to_vec();
    request("nvim_ui_attach", vec![cols.into(), rows.into(), Value::Map(options)])
}

fn write_loop(mut to: Box<dyn Write + Send>, rx: Receiver<Out>) {
    let mut buf = Vec::new();
    while let Ok(message) = rx.recv() {
        match message {
            Out::Reconnect(new) => to = new,
            Out::Message(value) => {
                buf.clear();
                // Xato bo'lsa nvim yopilgan; buni o'qish threadi xabar qiladi.
                let _ = rmpv::encode::write_value(&mut buf, &value);
                let _ = to.write_all(&buf).and_then(|()| to.flush());
            }
        }
    }
}

struct Reader {
    out: Sender<Out>,
    ui: Arc<Mutex<Ui>>,
    size: Arc<Mutex<(usize, usize)>>,
    wake: EventLoopProxy<Wake>,
}

impl Reader {
    fn run(&self, mut from: Box<dyn Read + Send>) {
        while let Some((addr, config)) = self.session(from) {
            match UnixStream::connect(&addr).and_then(|s| Ok((s.try_clone()?, s))) {
                Ok((read, write)) => {
                    let (cols, rows) = *self.size.lock().unwrap();
                    let _ = self.out.send(Out::Reconnect(Box::new(BufWriter::new(write))));
                    let restore = request("nvim_chan_set", vec![0.into(), config]);
                    let _ = self.out.send(Out::Message(restore));
                    let _ = self.out.send(Out::Message(attach_request(cols, rows)));
                    // Eski server javob bermay ketgan bo'lishi mumkin.
                    let _ = self.wake.send_event(Wake::Note(Note::Action("ready".into())));
                    from = Box::new(read);
                }
                // `:restart` bekor qilingan, keyin nvim odatdagidek yopilgan.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                Err(e) => {
                    eprintln!("qalam: nvim qayta ulanmadi ({addr}): {e}");
                    break;
                }
            }
        }
        let _ = self.wake.send_event(Wake::NvimExit);
    }

    /// Kanal yopilguncha o'qiydi. `:restart` bo'lgan bo'lsa yangi manzilni qaytaradi.
    fn session(&self, from: Box<dyn Read + Send>) -> Option<(String, Value)> {
        let mut from = BufReader::with_capacity(64 * 1024, from);
        let mut state = Ui::default();
        let mut restart = None;
        while let Ok(message) = rmpv::decode::read_value(&mut from) {
            let Some(parts) = message.as_array().map(Vec::as_slice) else { continue };
            match (parts.first().and_then(Value::as_u64), parts) {
                (Some(2), [_, method, params]) if method.as_str() == Some("redraw") => {
                    let out = state.apply(params.as_array().map_or(&[], |p| p.as_slice()));
                    restart = out.restart.or(restart);
                    if out.flush {
                        self.ui.lock().unwrap().copy_from(&state);
                        let _ = self.wake.send_event(Wake::NvimRedraw);
                    }
                }
                (Some(2), [_, method, params]) => match method.as_str() {
                    Some("qalam") => {
                        if let Some(note) = Note::parse(params) {
                            let _ = self.wake.send_event(Wake::Note(note));
                        }
                    }
                    Some("nvim_error_event") => eprintln!("qalam: nvim xatosi: {params}"),
                    _ => {}
                },
                (Some(1), [_, _, error, _]) if !error.is_nil() => {
                    eprintln!("qalam: nvim xatosi: {error}");
                }
                // Javobsiz qolgan so'rov nvim'ni to'xtatib qo'yadi.
                (Some(0), [_, id, method, _]) => {
                    let error = format!("noma'lum metod: {method}");
                    let reply = vec![1.into(), id.clone(), error.into(), Value::Nil];
                    let _ = self.out.send(Out::Message(Value::Array(reply)));
                }
                _ => {}
            }
        }
        restart
    }
}
