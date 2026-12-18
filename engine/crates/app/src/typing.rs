//! Types text into the focused app through the XDG RemoteDesktop portal, for Wayland desktops
//! that have no other way (GNOME without the Voicio extension, KDE). The first use shows the
//! desktop's own "allow remote interaction" prompt; the answer is kept as a restore token, so
//! later dictations type silently. The portal session is closed after a few idle seconds (the
//! desktop shows a "remote control" indicator while one is open). Typing runs on its own thread,
//! never the UI thread, and every failure falls back to the clipboard.

use ashpd::desktop::remote_desktop::{DeviceType, KeyState, NotifyKeyboardKeysymOptions, RemoteDesktop, SelectDevicesOptions, StartOptions};
use ashpd::desktop::{CreateSessionOptions, PersistMode, Session};
use ashpd::enumflags2::BitFlags;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::OnceLock;
use std::time::Duration;

const APP_ID: &str = "io.github.voicio.Voicio";
/// How long an idle portal session stays open.
const IDLE: Duration = Duration::from_secs(8);
/// Text longer than this is pasted (Ctrl+V) rather than typed key by key.
const PASTE_OVER: usize = 200;
/// Time for the talk key's modifiers to be let go before the first synthetic key.
const MODIFIER_WAIT: Duration = Duration::from_millis(200);
/// The user's clipboard comes back this long after the paste (slow apps read it late).
const RESTORE_AFTER: Duration = Duration::from_millis(1500);

type Done = Box<dyn FnOnce(Result<(), String>) + Send>;
struct Job {
    text: String,
    done: Done,
}

struct Open {
    portal: RemoteDesktop,
    session: Session<RemoteDesktop>,
}

/// Whether Voicio can type without a prompt: the desktop was already told "allow" (the restore token
/// exists), or `wtype` is installed (tried first off GNOME, no permission needed).
pub fn allowed() -> bool {
    token_path().is_some_and(|p| p.is_file()) || (!is_gnome() && have_wtype())
}

fn have_wtype() -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("wtype").is_file()))
}

fn token_path() -> Option<std::path::PathBuf> {
    directories::ProjectDirs::from("io.github", "voicio", "voicio").map(|d| d.config_dir().join("portal-token"))
}

fn save_token(token: &str) {
    use std::os::unix::fs::PermissionsExt;
    if let Some(path) = token_path() {
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(std::path::Path::new(".")));
        if std::fs::write(&path, token).is_ok() {
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
    }
}

async fn open() -> Result<Open, String> {
    let app_id = ashpd::AppID::try_from(APP_ID).map_err(|e| e.to_string())?;
    // Ignore "already registered": hotkey.rs registers the same id.
    let _ = ashpd::register_host_app(app_id).await;
    let portal = RemoteDesktop::new().await.map_err(|e| format!("remote-desktop portal: {e}"))?;
    let session = portal.create_session(CreateSessionOptions::default()).await.map_err(|e| e.to_string())?;
    let token = token_path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    portal
        .select_devices(
            &session,
            SelectDevicesOptions::default()
                .set_devices(BitFlags::from(DeviceType::Keyboard))
                .set_persist_mode(PersistMode::ExplicitlyRevoked)
                .set_restore_token(token.as_deref()),
        )
        .await
        .map_err(|e| e.to_string())?
        .response()
        .map_err(|e| e.to_string())?;
    // The first time this blocks on the desktop's permission prompt.
    // Bounded: an ignored prompt must not freeze the typing thread, the caller falls back to the clipboard.
    let started = with_timeout(std::time::Duration::from_secs(30), async {
        portal
            .start(&session, None, StartOptions::default())
            .await
            .map_err(|e| e.to_string())?
            .response()
            .map_err(|_| "typing was not allowed (answer the desktop's prompt with Allow)".to_string())
    })
    .await
    .ok_or_else(|| "typing permission prompt timed out".to_string())??;
    if let Some(token) = started.restore_token() {
        save_token(token);
    }
    Ok(Open { portal, session })
}

/// The X11 keysym that types `c` (Latin-1 keysyms equal their code points; the rest use the
/// Unicode range).
fn keysym(c: char) -> i32 {
    match c {
        '\n' | '\r' => 0xff0d,
        '\t' => 0xff09,
        c if (' '..='~').contains(&c) || ('\u{a0}'..='\u{ff}').contains(&c) => c as i32,
        c => 0x0100_0000 + c as i32,
    }
}

/// One key press to send for a character of the text.
#[derive(Debug, PartialEq)]
enum Key {
    Sym(i32),
    /// A line break inside a multi-line text: Shift+Return, so a chat app adds a line instead of sending.
    ShiftReturn,
}

fn multiline(text: &str) -> bool {
    text.trim_end_matches(['\n', '\r']).contains('\n')
}

fn keys(text: &str) -> Vec<Key> {
    let multi = multiline(text);
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t')) // no key types other controls
        .map(|c| if multi && c == '\n' { Key::ShiftReturn } else { Key::Sym(keysym(c)) })
        .collect()
}

async fn press(open: &Open, sym: i32, state: KeyState) -> Result<(), String> {
    open.portal
        .notify_keyboard_keysym(&open.session, sym, state, NotifyKeyboardKeysymOptions::default())
        .await
        .map_err(|e| e.to_string())
}

async fn tap(open: &Open, sym: i32) -> Result<(), String> {
    press(open, sym, KeyState::Pressed).await?;
    press(open, sym, KeyState::Released).await
}

async fn type_with(open: &Open, text: &str) -> Result<(), String> {
    for key in keys(text) {
        match key {
            Key::Sym(sym) => tap(open, sym).await?,
            Key::ShiftReturn => {
                press(open, SHIFT_L, KeyState::Pressed).await?;
                let result = tap(open, 0xff0d).await;
                press(open, SHIFT_L, KeyState::Released).await?;
                result?;
            }
        }
    }
    Ok(())
}

const SHIFT_L: i32 = 0xffe1;
const CONTROL_L: i32 = 0xffe3;

async fn ctrl_v(open: &Open) -> Result<(), String> {
    press(open, CONTROL_L, KeyState::Pressed).await?;
    let result = tap(open, 'v' as i32).await;
    press(open, CONTROL_L, KeyState::Released).await?;
    result
}

fn worker(rx: mpsc::Receiver<Job>) {
    let mut open_session: Option<Open> = None;
    let mut clipboard: Option<arboard::Clipboard> = None;
    loop {
        let job = if open_session.is_some() {
            match rx.recv_timeout(IDLE) {
                Ok(job) => job,
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(old) = open_session.take() {
                        let _ = zbus::block_on(old.session.close());
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        } else {
            match rx.recv() {
                Ok(job) => job,
                Err(_) => return,
            }
        };
        // The talk key's modifiers must be up before the first key, or the text becomes shortcuts.
        if !job.text.is_empty() && crate::modifiers::settle(MODIFIER_WAIT) == crate::modifiers::State::Held {
            (job.done)(Err("modifier keys still held".into())); // the caller keeps the text on the clipboard
            continue;
        }
        let long = job.text.chars().count() > PASTE_OVER;
        let mut saved = None; // the user's clipboard text, restored after a paste
        let mut pasted = false;
        if long {
            if let Some(previous) = copy_for_paste(&mut clipboard, &job.text) {
                saved = previous;
                let result = if is_gnome() { Err(String::new()) } else { wtype_run(&["-M", "ctrl", "-k", "v", "-m", "ctrl"], "").map_err(|e| e.0) };
                let result = match result {
                    Ok(()) => Ok(()),
                    Err(_) => zbus::block_on(async {
                        if open_session.is_none() {
                            open_session = Some(open().await?);
                        }
                        let result = ctrl_v(open_session.as_ref().expect("opened above")).await;
                        if result.is_err() {
                            open_session = None;
                        }
                        result
                    }),
                };
                match result {
                    Ok(()) => pasted = true,
                    // the full text stays on the clipboard: the caller says so
                    Err(e) => {
                        (job.done)(Err(format!("paste failed: {e}")));
                        continue;
                    }
                }
            }
        }
        if pasted {
            (job.done)(Ok(()));
            if let (Some(saved), Some(c)) = (saved, clipboard.as_mut()) {
                std::thread::sleep(RESTORE_AFTER);
                if c.get_text().ok().as_deref() == Some(job.text.as_str()) {
                    let _ = c.set_text(saved);
                }
            }
            continue;
        }
        if !is_gnome() {
            match wtype(&job.text) {
                Ok(()) => {
                    (job.done)(Ok(()));
                    continue;
                }
                // wtype may have typed part of the text: retyping through the portal would repeat it,
                // so the caller falls back to the clipboard instead
                Err((e, true)) => {
                    (job.done)(Err(e));
                    continue;
                }
                Err((_, false)) => {} // refused at once (no virtual-keyboard support): try the portal
            }
        }
        let result = zbus::block_on(async {
            if open_session.is_none() {
                open_session = Some(open().await?);
            }
            let result = type_with(open_session.as_ref().expect("opened above"), &job.text).await;
            if result.is_err() {
                open_session = None; // a dead session: the next dictation opens a new one
            }
            result
        });
        (job.done)(result);
    }
}

/// Puts `text` on the clipboard. `Some(previous)` when that worked (previous = the old clipboard text,
/// None if it was not text: then it is not restored); `None` when the clipboard is unusable (type instead).
/// The handle is kept: Linux clipboards only serve data while their owner lives.
fn copy_for_paste(clipboard: &mut Option<arboard::Clipboard>, text: &str) -> Option<Option<String>> {
    if clipboard.is_none() {
        *clipboard = arboard::Clipboard::new().ok();
    }
    let c = clipboard.as_mut()?;
    let previous = c.get_text().ok();
    c.set_text(text.to_owned()).ok()?;
    Some(previous)
}

/// `wtype` (the Wayland virtual-keyboard protocol) types without any permission prompt, on
/// compositors that offer it (Sway, Hyprland, river, niri); GNOME and KDE do not (KWin lacks the virtual-keyboard protocol, so the call fails fast and the portal takes over), so it goes
/// straight to the portal there. The text is passed on stdin, never as an argument, so it cannot
/// be read from the process list.
fn wtype(text: &str) -> Result<(), (String, bool)> {
    if !multiline(text) {
        return wtype_run(&["-"], text);
    }
    // Shift+Return between the lines, so a chat app does not send the message at the first break.
    let mut typed = false;
    for (i, line) in text.split('\n').enumerate() {
        let steps: [(&[&str], &str); 2] = [(&["-M", "shift", "-k", "Return", "-m", "shift"], ""), (&["-"], line)];
        for (n, (args, part)) in steps.into_iter().enumerate() {
            if (n == 0 && i == 0) || (n == 1 && line.is_empty()) {
                continue;
            }
            wtype_run(args, part).map_err(|(e, maybe)| (e, maybe || typed))?;
            typed = true;
        }
    }
    Ok(())
}

/// One `wtype` call: `args` (never the text) and, for `-`, the text on stdin.
fn wtype_run(args: &[&str], text: &str) -> Result<(), (String, bool)> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let started = Instant::now();
    let mut child = Command::new("wtype")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| (format!("wtype: {e}"), false))?;
    // a wtype that ignores stdin may exit before we write: not an error
    let _ = child.stdin.take().ok_or(("wtype: no stdin".to_string(), false))?.write_all(text.as_bytes());
    // a stalled compositor must not block every later dictation: 5 s plus 1 s per 300 characters
    let deadline = started + Duration::from_secs(5 + text.chars().count() as u64 / 300);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => {
                let mut err = String::new();
                if let Some(mut e) = child.stderr.take() {
                    let _ = std::io::Read::read_to_string(&mut e, &mut err);
                }
                return Err((format!("wtype: {}", err.trim()), started.elapsed() > Duration::from_secs(1)));
            }
            Ok(None) if Instant::now() > deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(("wtype timed out".into(), true));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => return Err((e.to_string(), true)),
        }
    }
}

fn is_gnome() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.split(':').any(|p| p.eq_ignore_ascii_case("GNOME")))
}

/// Types `text` on the typing thread and reports the outcome there (not on the caller's thread).
pub fn type_async(text: String, done: impl FnOnce(Result<(), String>) + Send + 'static) {
    static WORKER: OnceLock<Sender<Job>> = OnceLock::new();
    let tx = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("portal-typing".into()).spawn(move || worker(rx));
        tx
    });
    if let Err(e) = tx.send(Job { text, done: Box::new(done) }) {
        (e.0.done)(Err("the typing thread is gone".into()));
    }
}

#[cfg(test)]
mod tests {
    use super::{keys, keysym, Key};

    #[test]
    fn multi_line_text_uses_shift_return_single_line_keeps_return() {
        assert_eq!(keys("a\nb"), vec![Key::Sym(0x61), Key::ShiftReturn, Key::Sym(0x62)]);
        assert_eq!(keys("a\n"), vec![Key::Sym(0x61), Key::Sym(0xff0d)]);
        assert_eq!(keys("a\u{7}b"), vec![Key::Sym(0x61), Key::Sym(0x62)]);
    }

    #[test]
    fn keysyms_cover_ascii_latin1_unicode_and_controls() {
        assert_eq!(keysym('a'), 0x61);
        assert_eq!(keysym('A'), 0x41);
        assert_eq!(keysym(' '), 0x20);
        assert_eq!(keysym('é'), 0xe9);
        assert_eq!(keysym('\n'), 0xff0d);
        assert_eq!(keysym('€'), 0x0100_20ac);
        assert_eq!(keysym("नमस्ते".chars().next().unwrap()), 0x0100_0000 + 0x928);
    }
}

/// Runs `fut`, giving up after `d` (None). Uses the async-io timer the portal stack already runs on.
async fn with_timeout<T>(d: Duration, fut: impl std::future::Future<Output = T>) -> Option<T> {
    use futures_util::future::{select, Either};
    futures_util::pin_mut!(fut);
    let timer = async_io::Timer::after(d);
    futures_util::pin_mut!(timer);
    match select(fut, timer).await {
        Either::Left((v, _)) => Some(v),
        Either::Right(_) => None,
    }
}
