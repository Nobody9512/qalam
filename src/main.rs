mod app;
mod clipboard;
mod font;
mod keys;
mod layout;
mod nvim;
mod paint;
mod perf;
mod platform;
mod render;
mod term;
mod theme;
mod ui;

use std::process::ExitCode;
use std::time::Instant;

use winit::event_loop::EventLoop;

fn run(start: Instant) -> Result<(), String> {
    let events = EventLoop::with_user_event().build().map_err(|e| e.to_string())?;
    let proxy = events.create_proxy();
    // nvim oynadan oldin boshlanadi: ikkalasi parallel tayyorlanadi.
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // `qalam .` — papka: u ish papkasi bo'ladi. Fayl berilmasa fayl paneli ochiq turadi.
    if let [dir] = args.as_slice()
        && std::path::Path::new(dir).is_dir()
    {
        std::env::set_current_dir(dir).map_err(|e| format!("{dir}: {e}"))?;
        args.clear();
    }
    let nvim =
        nvim::Nvim::spawn(&args, proxy.clone()).map_err(|e| format!("nvim ishga tushmadi: {e}"))?;
    let mut app = app::App::new(proxy, nvim, args.is_empty(), start);
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    app.finish()
}

fn main() -> ExitCode {
    match run(Instant::now()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("qalam: {e}");
            ExitCode::FAILURE
        }
    }
}
