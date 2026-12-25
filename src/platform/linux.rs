use std::fmt::Write as _;
use std::io::Write as _;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, io};

use winit::keyboard::{KeyCode, ModifiersState};
use winit::window::{Window, WindowAttributes};

use super::Shortcut;

pub const EMOJI_FONT: &str = "emoji";

/// Snap o'rovchisi (`/snap/bin/nvim`) ~70 ms qo'shadi, shuning uchun aylanib o'tiladi.
pub fn nvim_command() -> Option<Command> {
    let usr = Path::new("/snap/nvim/current/usr");
    let bin = usr.join("bin/nvim");
    bin.exists().then(|| {
        let mut command = Command::new(bin);
        command.env("VIMRUNTIME", usr.join("share/nvim/runtime"));
        command
    })
}

/// Aniq uslub nomi kerak emas: fontconfig o'zi topadi.
pub fn font_style(_bold: bool, _italic: bool) -> Option<&'static str> {
    None
}

pub fn window_attributes(attrs: WindowAttributes) -> WindowAttributes {
    attrs
}

/// Sarlavhani oyna menejeri chizadi.
pub fn titlebar(_: &Window) -> u32 {
    0
}

pub fn shortcut(key: KeyCode, mods: ModifiersState) -> Option<Shortcut> {
    const CTRL_SHIFT: ModifiersState = ModifiersState::CONTROL.union(ModifiersState::SHIFT);
    Some(match (mods, key) {
        (ModifiersState::ALT, KeyCode::Digit1) => Shortcut::FocusEditor,
        (ModifiersState::ALT, KeyCode::Digit2) => Shortcut::ToggleTerminal,
        (ModifiersState::ALT, KeyCode::Digit3) => Shortcut::ToggleClaude,
        (ModifiersState::CONTROL, KeyCode::Backquote | KeyCode::Slash) => Shortcut::ToggleTerminal,
        (CTRL_SHIFT, KeyCode::KeyT) => Shortcut::NewTerminal,
        (CTRL_SHIFT, KeyCode::KeyW) => Shortcut::Close,
        (CTRL_SHIFT, KeyCode::BracketRight) => Shortcut::NextTab,
        (CTRL_SHIFT, KeyCode::BracketLeft) => Shortcut::PreviousTab,
        (CTRL_SHIFT, KeyCode::KeyC) => Shortcut::Copy,
        (CTRL_SHIFT, KeyCode::KeyV) => Shortcut::Paste,
        (ModifiersState::CONTROL, KeyCode::Equal) => Shortcut::FontBigger,
        (ModifiersState::CONTROL, KeyCode::Minus) => Shortcut::FontSmaller,
        (ModifiersState::CONTROL, KeyCode::KeyQ) => Shortcut::Quit,
        _ => return None,
    })
}

/// Freedesktop savati (`~/.local/share/Trash`): fayl menejeridan qaytarib olinadi. Boshqa
/// diskdagi fayl ko'chirilmaydi, xato qaytadi.
pub fn trash(path: &Path) -> io::Result<()> {
    let data = env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let data = data.or_else(|| env::home_dir().map(|h| h.join(".local/share")));
    let root = data.ok_or(io::ErrorKind::NotFound)?.join("Trash");
    let date = Command::new("date").arg("+%Y-%m-%dT%H:%M:%S").output()?.stdout;
    trash_into(&root, path, String::from_utf8_lossy(&date).trim())
}

fn trash_into(root: &Path, path: &Path, date: &str) -> io::Result<()> {
    let (files, info) = (root.join("files"), root.join("info"));
    fs::create_dir_all(&files)?;
    fs::create_dir_all(&info)?;
    let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let mut encoded = String::new();
    for byte in path.as_os_str().as_bytes() {
        match byte {
            b'/' | b'.' | b'-' | b'_' | b'~' => encoded.push(*byte as char),
            b if b.is_ascii_alphanumeric() => encoded.push(*b as char),
            b => write!(encoded, "%{b:02X}").unwrap(),
        }
    }
    for number in 1.. {
        let mut target = name.to_owned();
        if number > 1 {
            target.push(format!(".{number}"));
        }
        let mut card = target.clone();
        card.push(".trashinfo");
        let card = info.join(card);
        // Nomni shu fayl band qiladi: mavjudining ustiga hech qachon yozilmaydi.
        let mut file = match fs::File::create_new(&card) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            file => file?,
        };
        let target = files.join(target);
        if target.symlink_metadata().is_ok() {
            fs::remove_file(&card)?;
            continue;
        }
        let moved = write!(file, "[Trash Info]\nPath={encoded}\nDeletionDate={date}\n")
            .and_then(|()| fs::rename(path, target));
        if moved.is_err() {
            let _ = fs::remove_file(&card);
        }
        return moved;
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trash_keeps_everything() {
        let dir = env::temp_dir().join(format!("qalam-trash-{}", std::process::id()));
        let (root, file) = (dir.join("Trash"), dir.join("yangi fayl%.txt"));
        fs::create_dir_all(&dir).unwrap();
        for text in ["bir", "ikki"] {
            fs::write(&file, text).unwrap();
            trash_into(&root, &file, "2026-12-25T10:00:00").unwrap();
            assert!(!file.exists());
        }
        let read = |p: &str| fs::read_to_string(root.join(p)).unwrap();
        assert_eq!(read("files/yangi fayl%.txt"), "bir");
        assert_eq!(read("files/yangi fayl%.txt.2"), "ikki");
        assert!(
            read("info/yangi fayl%.txt.trashinfo")
                .contains("/yangi%20fayl%25.txt\nDeletionDate=2026")
        );
        // Yo'q fayl: xato qaytadi, ortiqcha yozuv qolmaydi.
        assert!(trash_into(&root, &file, "").is_err());
        assert_eq!(fs::read_dir(root.join("info")).unwrap().count(), 2);
        fs::remove_dir_all(&dir).unwrap();
    }
}
