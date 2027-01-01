//! How the glass looks, and whether it starts with Windows. Set in Steam, kept
//! in a small file next to the program.

use std::sync::Mutex;
use windows::core::{w, HSTRING};
use windows::Win32::System::Registry::*;

/// In percent: bend, blur, darkness and the light on the edge.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub bend: u8,
    pub blur: u8,
    pub dark: u8,
    pub rim: u8,
    /// Wait for Steam from when Windows starts.
    pub start: bool,
    /// Hold the picture, so that Steam can be seen in screenshots.
    pub shots: bool,
}

const USUAL: Look = Look { bend: 100, blur: 35, dark: 38, rim: 90, start: true, shots: false };
static NOW: Mutex<Look> = Mutex::new(USUAL);

impl Look {
    pub fn read(text: &str) -> Option<Self> {
        let n: Vec<u8> = text.split_whitespace().map(|v| v.parse().ok().filter(|v| *v <= 100)).collect::<Option<_>>()?;
        let [bend, blur, dark, rim, start, shots] = n[..] else { return None };
        Some(Self { bend, blur, dark, rim, start: start > 0, shots: shots > 0 })
    }

    fn write(&self) -> String {
        format!("{} {} {} {} {} 0", self.bend, self.blur, self.dark, self.rim, self.start as u8)
    }
}

pub fn get() -> Look {
    NOW.lock().map_or(USUAL, |l| *l)
}

fn file() -> Option<std::path::PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name("settings.txt"))
}

pub fn load() {
    let saved = file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| Look::read(&t));
    if let (Some(l), Ok(mut now)) = (saved, NOW.lock()) {
        *now = l;
    }
}

pub fn set(new: Look) {
    let Ok(mut now) = NOW.lock() else { return };
    let old = std::mem::replace(&mut *now, new);
    drop(now);
    if old.write() != new.write() {
        if let Some(f) = file() {
            let _ = std::fs::write(f, new.write());
        }
    }
    if old.start != new.start {
        start(new.start);
    }
}

fn start(on: bool) {
    let (key, name) = (w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), w!("Steam Glass"));
    unsafe {
        if !on {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, key, name);
        } else if let Ok(exe) = std::env::current_exe() {
            let line = HSTRING::from(format!("\"{}\" --stay", exe.display()));
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_SZ.0, Some(line.as_ptr() as _), (line.len() as u32 + 1) * 2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_is_whole_or_nothing() {
        let l = Look::read("50 0 100 7 0 1").unwrap();
        assert_eq!(l, Look { bend: 50, blur: 0, dark: 100, rim: 7, start: false, shots: true });
        // Steam is hidden from screenshots again after a restart.
        assert_eq!(Look::read(&l.write()), Some(Look { shots: false, ..l }));
        assert!(Look::read("1 2 3").is_none() && Look::read("101 0 0 0 0 0").is_none() && Look::read("a 0 0 0 0 0").is_none());
    }
}
