//! O'lchov rejimi: natija dastur yopilganda stderr'ga chiqadi.
//!
//! `QALAM_PERF=1` — oddiy ishlatish paytida o'lchaydi.
//! `QALAM_PERF=bench` — o'zi yozadi, suradi va saqlamasdan yopiladi.

use std::thread;
use std::time::{Duration, Instant};

use winit::event_loop::EventLoopProxy;

use crate::app::Wake;

/// Oyna fokusi kerak emas: klavishlar UI threadga ichkaridan yuboriladi.
pub fn bench(wake: EventLoopProxy<Wake>) {
    if std::env::var("QALAM_PERF").as_deref() != Ok("bench") {
        return;
    }
    thread::spawn(move || {
        let send = |keys: &str, pause: u64| {
            let _ = wake.send_event(Wake::Bench(keys.into()));
            thread::sleep(Duration::from_millis(pause));
        };
        // LSP va pluginlar yuklanib bo'lsin.
        thread::sleep(Duration::from_secs(3));
        send("Go", 300);
        // Sekundiga ~27 belgi: tez yozuvchidan ham tez.
        "qiymat = hisobla(summa, foiz) + 42 ".chars().cycle().take(200).for_each(|c| {
            send(&c.to_string(), 37);
        });
        send("<Esc>", 300);
        // Klavish bosib turilgandagi takrorlanish tezligi.
        (0..100).for_each(|i| send(if i / 15 % 2 == 0 { "k" } else { "j" }, 33));
        send(":qa!<CR>", 0);
    });
}

pub struct Perf {
    enabled: bool,
    start: Instant,
    first_frame: Option<Duration>,
    first_content: Option<Duration>,
    frames: u64,
    /// Javobi hali ekranga chiqmagan eng eski klavish.
    key: Option<Instant>,
    /// O'sha klavishdan keyin nvim yoki terminaldan birinchi yangilanish kelgan payt.
    answered: Option<Instant>,
    /// Klavishdan javobgacha: bu qismi nvim'niki, qolgani bizniki.
    answer: Vec<Duration>,
    latency: Vec<Duration>,
    draw: Vec<Duration>,
}

impl Perf {
    pub fn new(start: Instant) -> Perf {
        Perf {
            enabled: std::env::var_os("QALAM_PERF").is_some(),
            start,
            first_frame: None,
            first_content: None,
            frames: 0,
            key: None,
            answered: None,
            answer: Vec::new(),
            latency: Vec::new(),
            draw: Vec::new(),
        }
    }

    pub fn key(&mut self) {
        if self.enabled && self.key.is_none() {
            self.key = Some(Instant::now());
            self.answered = None;
        }
    }

    pub fn update(&mut self) {
        self.answered.get_or_insert_with(Instant::now);
        if self.first_content.is_none() {
            self.first_content = Some(self.start.elapsed());
        }
    }

    pub fn frame(&mut self, began: Instant) {
        self.frames += 1;
        if !self.enabled {
            return;
        }
        self.first_frame.get_or_insert_with(|| self.start.elapsed());
        self.draw.push(began.elapsed());
        if let (Some(answered), Some(key)) = (self.answered, self.key) {
            self.answer.push(answered - key);
            self.latency.push(key.elapsed());
            self.key = None;
        }
    }

    pub fn report(&mut self) {
        if !self.enabled {
            return;
        }
        eprintln!("birinchi kadr:       {:.1?}", self.first_frame.unwrap_or_default());
        eprintln!("birinchi nvim ekrani: {:.1?}", self.first_content.unwrap_or_default());
        eprintln!("kadrlar:             {}", self.frames);
        for (name, samples) in [
            ("tugma -> javob", &mut self.answer),
            ("tugma -> kadr", &mut self.latency),
            ("kadr chizish", &mut self.draw),
        ] {
            samples.sort();
            let at = |p: usize| {
                samples.get((samples.len() * p / 100).min(samples.len().saturating_sub(1)))
            };
            if let (Some(p50), Some(p95), Some(max)) = (at(50), at(95), samples.last()) {
                eprintln!("{name}: n={} p50={p50:.2?} p95={p95:.2?} max={max:.2?}", samples.len());
            }
        }
    }
}
