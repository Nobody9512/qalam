//! Fayl turi belgilari (Nerd Font).

use crate::render::{Color, rgb};
use crate::theme;

pub const FOLDER: char = '\u{f07b}';
pub const FOLDER_OPEN: char = '\u{f07c}';
pub const BRANCH: char = '\u{e725}';
pub const ERROR: char = '\u{f057}';
pub const WARNING: char = '\u{f071}';
pub const CLOSE: char = '\u{f00d}';

pub fn file(name: &str) -> (char, Color) {
    let lower = name.to_lowercase();
    match lower.as_str() {
        "dockerfile" | "docker-compose.yml" | "compose.yml" => return ('\u{f308}', theme::BLUE),
        ".gitignore" | ".gitattributes" | ".gitmodules" => return ('\u{e702}', rgb(0xf0704e)),
        "makefile" => return ('\u{e673}', theme::MUTED),
        "license" => return ('\u{f0219}', theme::GOLD),
        _ => {}
    }
    match lower.rsplit_once('.').map_or("", |(_, ext)| ext) {
        "py" | "pyi" => ('\u{e73c}', rgb(0xf5cb7e)),
        "php" => ('\u{e73d}', rgb(0xa48bd9)),
        "ts" | "mts" | "cts" => ('\u{e628}', theme::BLUE),
        "js" | "mjs" | "cjs" => ('\u{e60c}', rgb(0xf5cb7e)),
        "tsx" | "jsx" => ('\u{e7ba}', theme::TEAL),
        "json" | "jsonc" => ('\u{e60b}', theme::GOLD),
        "html" | "blade" | "twig" => ('\u{e736}', rgb(0xf0704e)),
        "css" | "scss" => ('\u{e749}', theme::BLUE),
        "go" => ('\u{e627}', theme::TEAL),
        "rs" => ('\u{e7a8}', rgb(0xf08a6e)),
        "lua" => ('\u{e620}', theme::BLUE),
        "md" | "mdx" => ('\u{f48a}', theme::SOFT),
        "yml" | "yaml" | "toml" | "ini" | "conf" | "env" => ('\u{f013}', theme::MUTED),
        "sh" | "zsh" | "bash" => ('\u{f489}', theme::GREEN),
        "sql" | "sqlite" | "db" => ('\u{f1c0}', theme::VIOLET),
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "ico" => ('\u{f1c5}', theme::VIOLET),
        "lock" => ('\u{f023}', theme::MUTED),
        "pdf" => ('\u{f1c1}', theme::RED),
        "zip" | "gz" | "tar" | "xz" => ('\u{f1c6}', theme::GOLD),
        _ => ('\u{f15b}', theme::MUTED),
    }
}
