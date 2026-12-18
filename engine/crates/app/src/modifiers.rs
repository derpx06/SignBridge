//! Waits until the talk key's modifiers (Ctrl, Shift, Alt, Super) are physically up, so a synthetic key
//! never turns into Ctrl+Shift+... in the target app. Linux reads the kernel's key state (EVIOCGKEY, passive,
//! consumes no events); it needs read access to /dev/input (group `input`) and otherwise reports Unknown,
//! where callers fall back to a fixed wait. Other systems are always Unknown.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Released,
    Held,
    Unknown,
}

/// Longest time to wait for the keys to come up.
const CAP: Duration = Duration::from_millis(1500);
const POLL: Duration = Duration::from_millis(15);
/// After release, the compositor needs a moment to see it.
const SETTLE: Duration = Duration::from_millis(30);

/// Waits for the modifiers to come up. Unknown: sleeps `fallback` (the old fixed wait).
pub fn settle(fallback: Duration) -> State {
    let start = Instant::now();
    loop {
        match probe() {
            State::Unknown => {
                std::thread::sleep(fallback);
                return State::Unknown;
            }
            State::Released => {
                std::thread::sleep(SETTLE);
                return State::Released;
            }
            State::Held if start.elapsed() >= CAP => return State::Held,
            State::Held => std::thread::sleep(POLL),
        }
    }
}

/// Linux key codes of the modifier keys: ctrl, shift, alt, meta (left and right).
const MODIFIER_CODES: [usize; 8] = [29, 97, 42, 54, 56, 100, 125, 126];

/// True when any modifier bit is set in an EVIOCGKEY bitmap.
fn any_held(bitmap: &[u8]) -> bool {
    MODIFIER_CODES.iter().any(|&code| bitmap.get(code / 8).is_some_and(|b| b & (1 << (code % 8)) != 0))
}

/// Whether the whole shortcut (e.g. "Super+Alt+Space") is physically down, from the kernel key state.
/// None when it cannot be known (no read access to /dev/input, unmappable key, non-Linux): callers rely
/// on events alone then. A chord counts as down only while every part is down.
pub fn chord_down(shortcut: &str) -> Option<bool> {
    let codes = chord_codes(shortcut)?;
    let bitmap = key_bitmap()?;
    let bit = |c: usize| bitmap.get(c / 8).is_some_and(|b| b & (1 << (c % 8)) != 0);
    Some(codes.iter().all(|group| group.iter().any(|&c| bit(c))))
}

/// Each shortcut part as the alternative key codes that satisfy it (left or right modifier).
fn chord_codes(shortcut: &str) -> Option<Vec<Vec<usize>>> {
    shortcut
        .split('+')
        .map(|part| {
            let p = part.trim().to_ascii_lowercase();
            Some(match p.as_str() {
                "ctrl" | "control" => vec![29, 97],
                "shift" => vec![42, 54],
                "alt" | "option" => vec![56, 100],
                "super" | "meta" | "win" | "cmd" => vec![125, 126],
                "space" => vec![57],
                "return" | "enter" => vec![28],
                "tab" => vec![15],
                k if k.len() > 1 && k.starts_with('f') && k[1..].parse::<usize>().is_ok_and(|n| (1..=12).contains(&n)) => {
                    let n: usize = k[1..].parse().ok()?;
                    vec![if n <= 10 { 58 + n } else { 76 + n }]
                }
                // letters and digits depend on the keyboard layout: not trusted, so no polling
                _ => return None,
            })
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn key_bitmap() -> Option<[u8; 96]> {
    let mut all = [0u8; 96];
    match read_keys(&mut all) {
        true => Some(all),
        false => None,
    }
}

#[cfg(not(target_os = "linux"))]
fn key_bitmap() -> Option<[u8; 96]> {
    None
}

#[cfg(target_os = "linux")]
fn probe() -> State {
    let mut all = [0u8; 96];
    if !read_keys(&mut all) {
        State::Unknown
    } else if any_held(&all) {
        State::Held
    } else {
        State::Released
    }
}

/// ORs every readable keyboard's pressed-key bitmap into `all`; false when none could be read.
#[cfg(target_os = "linux")]
fn read_keys(all: &mut [u8; 96]) -> bool {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    const KEY_BYTES: usize = 96; // KEY_MAX 0x2ff -> 768 bits
    // _IOC(read, 'E', 0x18, KEY_BYTES)
    const EVIOCGKEY: libc::c_ulong = (2 << 30) | ((KEY_BYTES as libc::c_ulong) << 16) | (0x45 << 8) | 0x18;
    let Ok(dir) = std::fs::read_dir("/dev/input") else { return false };
    let mut opened = 0;
    for entry in dir.flatten() {
        if !entry.file_name().to_string_lossy().starts_with("event") {
            continue;
        }
        let Ok(file) = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(entry.path()) else { continue };
        let mut bitmap = [0u8; KEY_BYTES];
        // SAFETY: the fd is open and the buffer is KEY_BYTES long, as the request size says.
        let ok = unsafe { libc::ioctl(file.as_raw_fd(), EVIOCGKEY, bitmap.as_mut_ptr()) } >= 0;
        if !ok {
            continue;
        }
        opened += 1;
        for (a, b) in all.iter_mut().zip(bitmap) {
            *a |= b;
        }
    }
    opened > 0
}

#[cfg(not(target_os = "linux"))]
fn probe() -> State {
    State::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chords_map_to_key_codes() {
        let c = chord_codes("Super+Alt+Space").unwrap();
        assert_eq!(c, vec![vec![125, 126], vec![56, 100], vec![57]]);
        assert_eq!(chord_codes("F9").unwrap(), vec![vec![67]]);
        assert_eq!(chord_codes("F12").unwrap(), vec![vec![88]]);
        assert!(chord_codes("Ctrl+D").is_none(), "layout-dependent keys are not polled");
    }

    #[test]
    fn only_modifier_bits_count() {
        let mut map = [0u8; 96];
        map[30 / 8] |= 1 << (30 % 8); // the "A" key
        assert!(!any_held(&map));
        map[42 / 8] |= 1 << (42 % 8); // left shift
        assert!(any_held(&map));
        let mut meta = [0u8; 96];
        meta[126 / 8] |= 1 << (126 % 8); // right super
        assert!(any_held(&meta));
        assert!(!any_held(&[]));
    }
}
