//! `nvim/` papkasini binarga joylaydi: `FILES` ro'yxati va versiya belgisi.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("nvim");
    println!("cargo::rerun-if-changed=nvim");
    let mut files = Vec::new();
    walk(&root, &mut files);
    files.sort();

    // FNV-1a: faqat o'zgarganini bilish uchun.
    let mut hash = 0xcbf29ce484222325u64;
    let mut code = String::from("pub const FILES: &[(&str, &str)] = &[\n");
    for path in &files {
        let name = path.strip_prefix(&root).unwrap().to_str().unwrap();
        for byte in name.bytes().chain(fs::read(path).unwrap()) {
            hash = (hash ^ byte as u64).wrapping_mul(0x100000001b3);
        }
        writeln!(code, "    ({name:?}, include_str!({path:?})),").unwrap();
    }
    writeln!(code, "];\npub const VERSION: &str = \"{hash:016x}\";").unwrap();
    fs::write(PathBuf::from(env::var("OUT_DIR").unwrap()).join("runtime.rs"), code).unwrap();
}
