//! Klavishni nvim yozuviga (`<C-S-x>`) yoki terminal baytlariga aylantirish.

use alacritty_terminal::term::TermMode;
use winit::event::KeyEvent;
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;

/// `KeyEvent`ning bizga kerak qismi (o'zini testda yaratib bo'lmaydi).
pub struct Press<'a> {
    /// Shift va AltGr hisobga olingan belgi.
    pub key: Key,
    /// Modifikatorsiz belgi.
    pub base: Key,
    pub text: Option<&'a str>,
    /// Klaviaturadagi joyi bo'yicha lotin harfi: kirill yoqilganda ham `Ctrl+C` ishlasin.
    pub latin: Option<char>,
    pub mods: ModifiersState,
}

impl<'a> Press<'a> {
    pub fn new(event: &'a KeyEvent, mods: ModifiersState) -> Press<'a> {
        let latin = match event.physical_key {
            PhysicalKey::Code(code) => latin(code),
            PhysicalKey::Unidentified(_) => None,
        };
        Press {
            key: event.logical_key.clone(),
            base: event.key_without_modifiers(),
            text: event.text.as_deref(),
            latin,
            mods,
        }
    }

    /// Buyruq harfi: kirill klaviaturada ham lotincha joyi bo'yicha olinadi.
    pub fn command(&self) -> Option<String> {
        let Key::Character(s) = &self.key else { return None };
        self.chord_char(&self.key).filter(|_| !s.is_ascii()).map(String::from)
    }

    /// nvim javobigacha keyingi klavishlar kutib turishi kerak bo'lganlar
    /// (`nvim/lua/qalam/keys.lua`dagi `gates` bilan bir xil).
    pub fn gate(&self) -> bool {
        if self.key == Key::Named(NamedKey::Space) {
            return self.mods.is_empty();
        }
        self.mods == ModifiersState::CONTROL && self.chord_char(&self.base) == Some('p')
    }

    fn ctrl(&self) -> bool {
        self.mods.control_key()
    }

    fn shift(&self) -> bool {
        self.mods.shift_key()
    }

    /// Ctrl yoki Alt bilan birikma uchun belgi: ASCII bo'lmasa, lotin harfi olinadi.
    fn chord_char(&self, key: &Key) -> Option<char> {
        let Key::Character(s) = key else { return None };
        let ch = s.chars().next()?;
        if ch.is_ascii() {
            return Some(ch);
        }
        Some(match self.latin {
            Some(l) if self.shift() => l.to_ascii_uppercase(),
            Some(l) => l,
            None => ch,
        })
    }

    /// `Cmd` (`Super`) bilan birikma nvim'ga bormaydi: u tanimagan `<D-x>`ni oddiy `x` deb
    /// bajaradi, ya'ni `Cmd+X` harf o'chirardi.
    pub fn nvim(&self) -> Option<String> {
        if self.mods.super_key() {
            return None;
        }
        let mut mods = String::new();
        for (on, prefix) in [(self.ctrl(), "C-"), (self.mods.alt_key(), "A-")] {
            if on {
                mods.push_str(prefix);
            }
        }
        if let Key::Named(named) = &self.key {
            let shift = if self.shift() { "S-" } else { "" };
            if *named == NamedKey::Space && mods.is_empty() && !self.shift() {
                return Some(" ".into());
            }
            return Some(format!("<{shift}{mods}{}>", nvim_name(named)?));
        }
        if mods.is_empty() {
            return self.text.filter(|t| !t.is_empty()).map(|t| t.replace('<', "<lt>"));
        }
        let ch = self.chord_char(&self.key)?;
        // Harfda Shift alohida yoziladi, belgilarda (`}`, `?`) u allaqachon hisobga olingan.
        let shift = if self.shift() && ch.is_alphabetic() { "S-" } else { "" };
        match ch {
            '<' => Some(format!("<{mods}lt>")),
            _ => Some(format!("<{shift}{mods}{}>", ch.to_lowercase())),
        }
    }

    /// Kitty protokolidan `disambiguate` va `report all keys` bosqichlari bor;
    /// tugma qo'yib yuborilishi xabar qilinmaydi.
    pub fn terminal(&self, mode: TermMode) -> Option<Vec<u8>> {
        let all = mode.contains(TermMode::REPORT_ALL_KEYS_AS_ESC);
        let kitty = all || mode.contains(TermMode::DISAMBIGUATE_ESC_CODES);
        let mods = 1
            + self.shift() as u8
            + 2 * self.mods.alt_key() as u8
            + 4 * self.ctrl() as u8
            + 8 * self.mods.super_key() as u8;
        let csi_u = |code: u32| match mods {
            1 => format!("\x1b[{code}u").into_bytes(),
            _ => format!("\x1b[{code};{mods}u").into_bytes(),
        };
        let alt = |bytes: &[u8]| {
            let mut out = Vec::with_capacity(bytes.len() + 1);
            if self.mods.alt_key() {
                out.push(0x1b);
            }
            out.extend_from_slice(bytes);
            out
        };

        let named = match &self.key {
            Key::Named(named) => named,
            _ => {
                let chord = self.ctrl() || self.mods.alt_key() || self.mods.super_key();
                if all || (kitty && chord) {
                    let base = self.chord_char(&self.base)?;
                    return Some(csi_u(base.to_ascii_lowercase() as u32));
                }
                // Dastur bu birikmani so'ramagan: `/` yoki `x` bo'lib yozilib qolmasin.
                if self.mods.super_key() {
                    return None;
                }
                if self.ctrl()
                    && let Some(byte) = self.chord_char(&self.key).and_then(control_byte)
                {
                    return Some(alt(&[byte]));
                }
                if self.mods.alt_key() {
                    let ch = self.chord_char(&self.key)?;
                    return Some(alt(ch.encode_utf8(&mut [0; 4]).as_bytes()));
                }
                return self.text.filter(|t| !t.is_empty()).map(|t| t.as_bytes().to_vec());
            }
        };

        let simple = |code: u32, legacy: &[u8]| {
            Some(if all || (kitty && (mods > 1 || code == 27)) { csi_u(code) } else { alt(legacy) })
        };
        let letter = |c: char| {
            Some(match mods {
                1 if mode.contains(TermMode::APP_CURSOR) => format!("\x1bO{c}").into_bytes(),
                1 => format!("\x1b[{c}").into_bytes(),
                _ => format!("\x1b[1;{mods}{c}").into_bytes(),
            })
        };
        let tilde = |n: u8| {
            Some(match mods {
                1 => format!("\x1b[{n}~").into_bytes(),
                _ => format!("\x1b[{n};{mods}~").into_bytes(),
            })
        };
        let function = |c: char| match mods {
            1 => Some(format!("\x1bO{c}").into_bytes()),
            _ => letter(c),
        };
        match named {
            NamedKey::Enter => simple(13, b"\r"),
            NamedKey::Tab if self.shift() && !kitty => Some(b"\x1b[Z".to_vec()),
            NamedKey::Tab => simple(9, b"\t"),
            NamedKey::Backspace if self.ctrl() => simple(127, b"\x08"),
            NamedKey::Backspace => simple(127, b"\x7f"),
            NamedKey::Escape => simple(27, b"\x1b"),
            // Shift+Space oddiy bo'shliq bo'lib qoladi: tez yozganda ko'p uchraydi.
            NamedKey::Space if !all && mods <= 2 => Some(b" ".to_vec()),
            NamedKey::Space => simple(32, if self.ctrl() { b"\0" } else { b" " }),
            NamedKey::ArrowUp => letter('A'),
            NamedKey::ArrowDown => letter('B'),
            NamedKey::ArrowRight => letter('C'),
            NamedKey::ArrowLeft => letter('D'),
            NamedKey::End => letter('F'),
            NamedKey::Home => letter('H'),
            NamedKey::Insert => tilde(2),
            NamedKey::Delete => tilde(3),
            NamedKey::PageUp => tilde(5),
            NamedKey::PageDown => tilde(6),
            NamedKey::F1 => function('P'),
            NamedKey::F2 => function('Q'),
            NamedKey::F3 if kitty => tilde(13),
            NamedKey::F3 => function('R'),
            NamedKey::F4 => function('S'),
            NamedKey::F5 => tilde(15),
            NamedKey::F6 => tilde(17),
            NamedKey::F7 => tilde(18),
            NamedKey::F8 => tilde(19),
            NamedKey::F9 => tilde(20),
            NamedKey::F10 => tilde(21),
            NamedKey::F11 => tilde(23),
            NamedKey::F12 => tilde(24),
            _ => None,
        }
    }
}

fn control_byte(ch: char) -> Option<u8> {
    Some(match ch.to_ascii_lowercase() {
        c @ 'a'..='z' => c as u8 & 0x1f,
        '@' | '2' => 0,
        '[' | '3' => 0x1b,
        '\\' | '4' => 0x1c,
        ']' | '5' => 0x1d,
        '^' | '6' => 0x1e,
        '_' | '/' | '7' => 0x1f,
        '?' | '8' => 0x7f,
        _ => return None,
    })
}

fn nvim_name(key: &NamedKey) -> Option<&'static str> {
    Some(match key {
        NamedKey::Enter => "CR",
        NamedKey::Tab => "Tab",
        NamedKey::Space => "Space",
        NamedKey::Backspace => "BS",
        NamedKey::Escape => "Esc",
        NamedKey::Delete => "Del",
        NamedKey::Insert => "Insert",
        NamedKey::ArrowUp => "Up",
        NamedKey::ArrowDown => "Down",
        NamedKey::ArrowLeft => "Left",
        NamedKey::ArrowRight => "Right",
        NamedKey::Home => "Home",
        NamedKey::End => "End",
        NamedKey::PageUp => "PageUp",
        NamedKey::PageDown => "PageDown",
        NamedKey::F1 => "F1",
        NamedKey::F2 => "F2",
        NamedKey::F3 => "F3",
        NamedKey::F4 => "F4",
        NamedKey::F5 => "F5",
        NamedKey::F6 => "F6",
        NamedKey::F7 => "F7",
        NamedKey::F8 => "F8",
        NamedKey::F9 => "F9",
        NamedKey::F10 => "F10",
        NamedKey::F11 => "F11",
        NamedKey::F12 => "F12",
        _ => return None,
    })
}

fn latin(code: KeyCode) -> Option<char> {
    use KeyCode::*;
    const LETTERS: [KeyCode; 26] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
        KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    let index = LETTERS.iter().position(|c| *c == code);
    index.map(|i| (b'a' + i as u8) as char).or(match code {
        BracketLeft => Some('['),
        BracketRight => Some(']'),
        Semicolon => Some(';'),
        Quote => Some('\''),
        Comma => Some(','),
        Period => Some('.'),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: ModifiersState = ModifiersState::CONTROL;
    const S: ModifiersState = ModifiersState::SHIFT;
    const A: ModifiersState = ModifiersState::ALT;

    fn ch(key: &str, mods: ModifiersState) -> Press<'_> {
        let character = |s: &str| Key::Character(s.into());
        Press {
            key: character(key),
            base: character(&key.to_lowercase()),
            text: Some(key),
            latin: None,
            mods,
        }
    }

    fn named(key: NamedKey, mods: ModifiersState) -> Press<'static> {
        Press { key: Key::Named(key), base: Key::Named(key), text: None, latin: None, mods }
    }

    #[test]
    fn nvim_notation() {
        let cases = [
            (ch("a", ModifiersState::empty()), "a"),
            (ch("A", S), "A"),
            (ch("<", S), "<lt>"),
            (ch("ş", ModifiersState::empty()), "ş"),
            (ch("k", C), "<C-k>"),
            (ch("K", C | S), "<S-C-k>"),
            (ch("}", C | S), "<C-}>"),
            (ch("j", A), "<A-j>"),
            (named(NamedKey::Space, ModifiersState::empty()), " "),
            (named(NamedKey::Space, C), "<C-Space>"),
            (named(NamedKey::Tab, S), "<S-Tab>"),
            (named(NamedKey::Enter, ModifiersState::empty()), "<CR>"),
        ];
        for (press, expected) in cases {
            assert_eq!(press.nvim().as_deref(), Some(expected));
        }
        assert_eq!(named(NamedKey::Shift, S).nvim(), None);
    }

    #[test]
    fn unknown_super_chords_type_nothing() {
        for key in ["x", "s", "/"] {
            let press = ch(key, ModifiersState::SUPER);
            assert_eq!(press.nvim(), None);
            assert_eq!(press.terminal(TermMode::NONE), None);
            // Kitty protokolini so'ragan dastur birikmani to'liq oladi.
            assert!(press.terminal(TermMode::DISAMBIGUATE_ESC_CODES).is_some());
        }
    }

    #[test]
    fn cyrillic_layout_keeps_shortcuts() {
        let press = Press { latin: Some('c'), ..ch("с", C) };
        assert_eq!(press.nvim().as_deref(), Some("<C-c>"));
        assert_eq!(press.terminal(TermMode::NONE), Some(vec![3]));
    }

    #[test]
    fn gates_and_commands() {
        let none = ModifiersState::empty();
        assert!(named(NamedKey::Space, none).gate());
        assert!(!named(NamedKey::Space, C).gate());
        assert!(ch("p", C).gate());
        assert!(!ch("p", none).gate() && !ch("P", C | S).gate() && !ch("h", C).gate());
        // Kirill klaviaturada `у` — `e` tugmasi, `О` — `J`.
        assert_eq!(Press { latin: Some('e'), ..ch("у", none) }.command().as_deref(), Some("e"));
        assert_eq!(Press { latin: Some('j'), ..ch("О", S) }.command().as_deref(), Some("J"));
        assert_eq!(ch("e", none).command(), None);
    }

    #[test]
    fn terminal_legacy() {
        let none = ModifiersState::empty();
        let cases: [(Press, &[u8]); 9] = [
            (ch("c", C), b"\x03"),
            (ch("b", A), b"\x1bb"),
            (ch("ğ", none), "ğ".as_bytes()),
            (named(NamedKey::Enter, S), b"\r"),
            (named(NamedKey::Tab, S), b"\x1b[Z"),
            (named(NamedKey::Backspace, A), b"\x1b\x7f"),
            (named(NamedKey::ArrowUp, none), b"\x1b[A"),
            (named(NamedKey::ArrowLeft, C), b"\x1b[1;5D"),
            (named(NamedKey::F5, none), b"\x1b[15~"),
        ];
        for (press, expected) in cases {
            assert_eq!(press.terminal(TermMode::NONE).as_deref(), Some(expected));
        }
        let up = named(NamedKey::ArrowUp, none);
        assert_eq!(up.terminal(TermMode::APP_CURSOR).as_deref(), Some(&b"\x1bOA"[..]));
    }

    #[test]
    fn terminal_kitty() {
        let none = ModifiersState::empty();
        let cases: [(Press, &[u8]); 7] = [
            (named(NamedKey::Enter, S), b"\x1b[13;2u"),
            (named(NamedKey::Enter, C), b"\x1b[13;5u"),
            (named(NamedKey::Enter, none), b"\r"),
            (named(NamedKey::Escape, none), b"\x1b[27u"),
            (ch("K", C | S), b"\x1b[107;6u"),
            (ch("A", S), b"A"),
            (named(NamedKey::Space, S), b" "),
        ];
        for (press, expected) in cases {
            let got = press.terminal(TermMode::DISAMBIGUATE_ESC_CODES);
            assert_eq!(got.as_deref(), Some(expected));
        }
    }
}
