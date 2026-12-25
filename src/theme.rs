//! "Samarqand" ranglari (foydalanuvchining Ghostty temasidan).

use crate::render::{Color, rgb};

pub const BACKGROUND: Color = rgb(0x10131f);
pub const FOREGROUND: Color = rgb(0xd6dbee);
pub const CURSOR: Color = rgb(0xe8b55a);
pub const CURSOR_TEXT: Color = rgb(0x10131f);
pub const SELECTION: Color = rgb(0x2a3558);
pub const SELECTION_TEXT: Color = rgb(0xeef1fb);
pub const DIVIDER: Color = rgb(0x2f3a5f);
pub const BRIGHT: Color = rgb(0xeef1fb);
pub const SOFT: Color = rgb(0xb9c0d9);
pub const MUTED: Color = rgb(0x6b7499);
pub const GOLD: Color = rgb(0xe8b55a);
pub const RED: Color = rgb(0xee6d85);
pub const GREEN: Color = rgb(0x8ed69a);
pub const BLUE: Color = rgb(0x6ea8fe);
pub const VIOLET: Color = rgb(0xb892f5);
pub const TEAL: Color = rgb(0x4fd6c8);
/// Yon panel, tablar va holat qatori: oyna fonidan biroz to'qroq.
pub const CHROME: Color = [0x08, 0x0a, 0x12, 0x99];
/// macOS sarlavha qatori: shaffof emas, oynaning ushlanadigan joyi ajralib turadi.
pub const TITLEBAR: Color = rgb(0x171b2b);
/// Suzuvchi oynalar.
pub const RAISED: Color = rgb(0x171b2b);
pub const SHADOW: Color = [0, 0, 0, 0x38];
pub const OPACITY: f32 = 0.88;

const ANSI: [u32; 16] = [
    0x1b2033, 0xee6d85, 0x8ed69a, 0xe8b55a, 0x6ea8fe, 0xb892f5, 0x4fd6c8, 0xb9c0d9, //
    0x6b7499, 0xff8a9d, 0xa8e6b0, 0xf5cb7e, 0x8fbdff, 0xcdaeff, 0x78e6da, 0xeef1fb,
];

/// 256 rangli palitra: 16 ta tema rangi, 6x6x6 kub, kulranglar.
pub fn indexed(i: u8) -> Color {
    match i {
        0..=15 => rgb(ANSI[i as usize]),
        16..=231 => {
            let level = |n: u8| if n == 0 { 0 } else { 55 + n * 40 };
            let i = i - 16;
            [level(i / 36), level(i / 6 % 6), level(i % 6), 255]
        }
        _ => {
            let v = 8 + (i - 232) * 10;
            [v, v, v, 255]
        }
    }
}

pub fn dim([r, g, b, a]: Color) -> Color {
    let f = |c: u8| (c as u16 * 2 / 3) as u8;
    [f(r), f(g), f(b), a]
}
