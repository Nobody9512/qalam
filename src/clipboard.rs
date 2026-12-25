//! Clipboard alohida threadda: X11'da o'qish boshqa dasturning javobini kutadi.

use std::sync::mpsc::{self, Sender};
use std::thread;

use winit::event_loop::EventLoopProxy;

use crate::app::Wake;

pub enum Request {
    Copy(String),
    /// Javob `Wake::Paste` bo'lib keladi.
    Paste,
}

pub fn spawn(wake: EventLoopProxy<Wake>) -> Sender<Request> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        // X11'da nusxalangan matnni shu obyekt beradi, shuning uchun u yashab turishi kerak.
        let mut clipboard = None;
        for request in rx {
            if clipboard.is_none() {
                clipboard = arboard::Clipboard::new()
                    .inspect_err(|e| eprintln!("qalam: clipboard: {e}"))
                    .ok();
            }
            let Some(clipboard) = &mut clipboard else { continue };
            match request {
                Request::Copy(text) => {
                    if let Err(e) = clipboard.set_text(text) {
                        eprintln!("qalam: clipboard: {e}");
                    }
                }
                // Bo'sh yoki matn bo'lmagan clipboard — xato emas.
                Request::Paste => {
                    if let Ok(text) = clipboard.get_text() {
                        let _ = wake.send_event(Wake::Paste(text));
                    }
                }
            }
        }
    });
    tx
}
