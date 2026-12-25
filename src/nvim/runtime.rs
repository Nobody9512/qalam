//! Ichki nvim sozlamasi (`nvim/` papkasi) binarda keladi va qalam'ning o'z ma'lumot
//! papkasiga yoziladi. `NVIM_APPNAME=qalam` bo'lgani uchun nvim uni o'zi topadi.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

include!(concat!(env!("OUT_DIR"), "/runtime.rs"));

pub const APPNAME: &str = "qalam";

pub fn install() -> io::Result<()> {
    let data = env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let data = data
        .or_else(|| env::home_dir().map(|h| h.join(".local/share")))
        .ok_or_else(|| io::Error::other("uy papkasi topilmadi"))?;
    write_to(&data.join(APPNAME).join("site"))
}

fn write_to(site: &Path) -> io::Result<()> {
    let stamp = site.join(".version");
    if fs::read_to_string(&stamp).is_ok_and(|v| v == VERSION) {
        return Ok(());
    }
    for (name, text) in FILES {
        let path = site.join(name);
        fs::create_dir_all(path.parent().expect("site ichida"))?;
        fs::write(path, text)?;
    }
    fs::write(stamp, VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_once_and_updates_when_changed() {
        let dir = env::temp_dir().join(format!("qalam-test-{}", std::process::id()));
        write_to(&dir).unwrap();
        let plugin = dir.join("plugin/qalam.lua");
        assert!(plugin.exists() && dir.join("queries/python/highlights.scm").exists());
        fs::write(&plugin, "eski").unwrap();
        write_to(&dir).unwrap();
        assert_eq!(fs::read_to_string(&plugin).unwrap(), "eski");
        fs::write(dir.join(".version"), "boshqa").unwrap();
        write_to(&dir).unwrap();
        assert_ne!(fs::read_to_string(&plugin).unwrap(), "eski");
        fs::remove_dir_all(dir).unwrap();
    }
}
