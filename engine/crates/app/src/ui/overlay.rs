use super::*;
use crate::pill::model::{BASE_H, LINE_H, MAX_LINES, TEXT_LEFT, TEXT_RIGHT};

/// The pill's animation: Hex's lifecycle model, stepped by a timer only while something is visible.
pub(super) struct Pill {
    model: PillModel,
    timer: slint::Timer,
    last_step: Instant,
    buffer: Vec<u8>,
    /// What the dictation is doing as the pill last heard: "" | listening | finishing | error.
    pub(super) state: &'static str,
    /// The recognised words so far, and when they last changed (the new ones fade in).
    words: String,
    words_at: Instant,
    /// Each live word with when it appeared (and whether it replaced an earlier hypothesis).
    anim: Vec<WordAnim>,
    /// The block's eased vertical scroll (in lines, past two) and the caret's eased position, in points.
    vscroll: f32,
    caret: f32,
    caret_y: f32,
    /// The window's width and the widest the capsule may be, in points (about 70 % of the monitor).
    win_w: f32,
    max_cap: f32,
    /// A message shown instead of the words (what went wrong, what to do).
    pub(super) notice: Option<(NoticeKind, String)>,
    /// Words in the text that was just typed (for "Typed · 14 words"); None until delivered.
    pub(super) typed: Option<usize>,
    /// Frame pacing numbers, only when `VOICIO_PILL_STATS` is set.
    stats: Option<PacingStats>,
}

/// Frame interval and paint cost, to prove the animation is steady.
#[derive(Default)]
pub(super) struct PacingStats {
    intervals: Vec<f32>,
    paints: Vec<f32>,
    /// (frame number, interval in ms) of every gap over 40 ms.
    gaps: Vec<(u32, f32)>,
}

impl PacingStats {
    fn add(&mut self, dt: f64, paint_ms: f64) {
        if dt > 0.04 {
            self.gaps.push((self.intervals.len() as u32, dt as f32 * 1e3));
        }
        self.intervals.push(dt as f32 * 1e3);
        self.paints.push(paint_ms as f32);
    }

    fn report(&self) -> String {
        fn pct(v: &[f32], p: f32) -> f32 {
            let mut v = v.to_vec();
            v.sort_by(|a, b| a.total_cmp(b));
            v.get(((v.len() as f32 - 1.0) * p) as usize).copied().unwrap_or(0.0)
        }
        format!(
            "pill pacing: {} frames; interval median {:.2} ms, p95 {:.2} ms, p99 {:.2} ms; {} gaps over 40 ms {:?}; paint median {:.2} ms, p99 {:.2} ms",
            self.intervals.len(), pct(&self.intervals, 0.5), pct(&self.intervals, 0.95), pct(&self.intervals, 0.99), self.gaps.len(), self.gaps, pct(&self.paints, 0.5), pct(&self.paints, 0.99)
        )
    }
}


/// The window in points: as tall as a two-line capsule plus the room its glow and shadow need (never clipped);
/// as wide as the widest capsule (about 70 % of the monitor) plus the same room. The bitmap covers only the
/// capsule's current width, centred, so a short pill costs little to paint.
pub(super) const OVERLAY_TOP: f32 = paint::RING_ROOM + (MAX_LINES - 1) as f32 * LINE_H;
pub(super) const WIN_H: f32 = OVERLAY_TOP + paint::CAPSULE_H + paint::SHADOW_ROOM;
const DEFAULT_WIN_W: f32 = 520.0 + 2.0 * paint::RING_ROOM;

thread_local! {
    /// Each word's measured width in points, reported by the overlay's `measured` callback.
    static WIDTHS: RefCell<std::collections::HashMap<String, f32>> = RefCell::new(std::collections::HashMap::new());
}

/// Reduced motion as the desktop reports it: GNOME's animations switch, Windows' client-area animations,
/// macOS' accessibility option. `VOICIO_REDUCED_MOTION=1` forces it (tests, screenshots).
pub(super) fn reduced_motion() -> bool {
    if let Some(v) = std::env::var_os("VOICIO_REDUCED_MOTION") {
        return v != "0";
    }
    #[cfg(target_os = "linux")]
    {
        // `gsettings` is a few milliseconds; asked at most once in a while (the pill reads it at each start)
        thread_local! { static ASKED: Cell<Option<(Instant, bool)>> = const { Cell::new(None) }; }
        if let Some((at, v)) = ASKED.with(|a| a.get()) {
            if at.elapsed() < Duration::from_secs(20) {
                return v;
            }
        }
        let off = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "false")
            .unwrap_or(false);
        ASKED.with(|a| a.set(Some((Instant::now(), off))));
        off
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW;
        let mut on: i32 = 1;
        // SAFETY: SPI_GETCLIENTAREAANIMATION (0x1042) writes one BOOL through the pointer.
        let ok = unsafe { SystemParametersInfoW(0x1042, 0, &mut on as *mut i32 as *mut core::ffi::c_void, 0) };
        ok != 0 && on == 0
    }
    #[cfg(target_os = "macos")]
    {
        use objc2::{msg_send, runtime::{AnyObject, Bool}};
        // SAFETY: NSWorkspace.sharedWorkspace and its BOOL property, on the main thread.
        unsafe {
            let ws: *mut AnyObject = msg_send![objc2::class!(NSWorkspace), sharedWorkspace];
            if ws.is_null() {
                return false;
            }
            let reduce: Bool = msg_send![ws, accessibilityDisplayShouldReduceMotion];
            reduce.as_bool()
        }
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    false
}

/// One word or piece of a word, with whether a space follows it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Token {
    pub text: String,
    pub space: bool,
}

/// Characters of scripts written without spaces (CJK, Hangul, Thai...): each can end a line.
fn breaks_anywhere(c: char) -> bool {
    matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x0E01..=0x0E7F | 0x20000..=0x2FFFF)
}

/// A mark that must stay with the letter before it (Thai vowels, kana voicing, accents).
fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x3099..=0x309C | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E | 0xFE00..=0xFE0F)
}

/// The words of a dictation: split at spaces, and also between characters of scripts that have none,
/// so a line of Japanese can wrap where a Latin one would at a space; absurdly long runs are cut too.
pub(super) fn split_tokens(text: &str) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    for chunk in text.split_whitespace() {
        let mut run = String::new();
        let flush = |run: &mut String, out: &mut Vec<Token>| {
            if !run.is_empty() {
                out.push(Token { text: std::mem::take(run), space: false });
            }
        };
        for c in chunk.chars() {
            if is_mark(c) && run.is_empty() && out.last().is_some_and(|t| !t.space) {
                out.last_mut().unwrap().text.push(c);
            } else if breaks_anywhere(c) {
                flush(&mut run, &mut out);
                out.push(Token { text: c.to_string(), space: false });
            } else {
                run.push(c);
                if run.chars().count() >= 28 {
                    flush(&mut run, &mut out);
                }
            }
        }
        flush(&mut run, &mut out);
        if let Some(t) = out.last_mut() {
            t.space = true;
        }
    }
    out
}

/// Whether the text reads right to left (its first strong letter is Hebrew, Arabic, Syriac...).
pub(super) fn is_rtl(text: &str) -> bool {
    text.chars().find(|c| c.is_alphabetic()).is_some_and(|c| matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF))
}

/// The width of a space between words, in points at 14 pt.
const SPACE_W: f32 = 4.0;

/// Where each token goes: (x in points, line), the number of lines and the widest line. Words fill a line
/// up to `max_w`, then the next one starts (nothing is ever cut: a token wider than a whole line gets a
/// line of its own). Right-to-left text keeps its words in reading order, right to left, in each line.
pub(super) fn layout(widths: &[f32], spaces: &[bool], max_w: f32, rtl: bool) -> (Vec<(f32, usize)>, usize, f32) {
    let mut at: Vec<(f32, usize)> = Vec::with_capacity(widths.len());
    let (mut x, mut line, mut widest) = (0.0f32, 0usize, 0.0f32);
    let mut line_start = 0;
    let mut line_ends: Vec<(usize, usize, f32)> = Vec::new();
    for (i, (w, sp)) in widths.iter().zip(spaces).enumerate() {
        if x > 0.0 && x + w > max_w + 0.01 {
            line_ends.push((line_start, i, x));
            line_start = i;
            line += 1;
            x = 0.0;
        }
        at.push((x, line));
        x += w + if *sp { SPACE_W } else { 0.0 };
        widest = widest.max(x - if *sp { SPACE_W } else { 0.0 });
    }
    line_ends.push((line_start, widths.len(), x));
    if rtl {
        for (from, to, _) in line_ends {
            for i in from..to {
                at[i].0 = widest - (at[i].0 + widths[i]);
            }
        }
    }
    (at, if widths.is_empty() { 0 } else { line + 1 }, widest)
}

/// Shows (creating if needed) or updates the overlay pill.
pub fn overlay(state: &'static str, text: Option<String>) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Err(e) = update_overlay(state, text) {
            eprintln!("voicio: overlay: {e}");
        }
    });
}

/// Sets the live words shown inside the pill without touching its state (partials can arrive late).
pub fn overlay_text(text: String) {
    let _ = slint::invoke_from_event_loop(move || {
        if with_pill(|p| p.state) == "listening" {
            set_words(text);
        }
    });
}

pub(super) fn set_words(text: String) {
    let words = tail_words(text.trim(), 160);
    with_pill(|p| {
        if p.words != words {
            // a revised word keeps its look; only a word added at the end fades in
            if words.len() > p.words.len() && words.starts_with(p.words.as_str()) {
                p.words_at = Instant::now();
            }
            p.words = words;
            let now = Instant::now();
            let list = split_tokens(&p.words);
            p.anim.truncate(list.len());
            // diff by word index: only a new or changed word animates, a revised one cross-fades
            for (i, w) in list.iter().enumerate() {
                match p.anim.get_mut(i) {
                    Some(a) if a.text == w.text => a.space = w.space,
                    Some(a) => *a = WordAnim { text: w.text.clone(), born: now, revised: true, space: w.space },
                    None => p.anim.push(WordAnim { text: w.text.clone(), born: now, revised: false, space: w.space }),
                }
            }
        }
    });
}

/// One live word's animation.
pub(super) struct WordAnim {
    text: String,
    born: Instant,
    revised: bool,
    space: bool,
}

/// What the overlay shows for a word `age` seconds after it appeared: (opacity, rise in points,
/// dim 0 .. bright 1). New words ease in over 340 ms (ease-out cubic, 4 pt rise) and settle from dim
/// cream to bright over 1.1 s; a revised word only cross-fades.
pub(super) fn word_look(age: f32, revised: bool) -> (f32, f32, f32) {
    let t = (age / 0.34).clamp(0.0, 1.0);
    let e = 1.0 - (1.0 - t).powi(3);
    let bright = (age / 1.1).clamp(0.0, 1.0);
    if revised { (0.4 + 0.6 * e, 0.0, bright) } else { (e, 4.0 * (1.0 - e), bright) }
}

/// Raw microphone loudness, overall and in three bands, for the pill (it levels itself).
pub fn meter(bands: Bands) {
    let _ = slint::invoke_from_event_loop(move || {
        pill_handle(PillEvent::Meter(bands));
    });
}

/// The speech models are loading (true) or ready (false).
pub fn warming(on: bool) {
    let _ = slint::invoke_from_event_loop(move || pill_handle(PillEvent::Warming(on)));
}

/// Shows a message in the pill with its own look: amber (adjust something), coral (went wrong) or
/// teal (good news). It leaves by itself; a second message replaces the first and restarts its time.
pub fn notice(kind: NoticeKind, text: String) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Err(e) = ensure_overlay() {
            eprintln!("voicio: overlay: {e}");
            return;
        }
        with_pill(|p| {
            p.notice = Some((kind, text));
            p.state = "notice";
        });
        pill_handle(PillEvent::Notice(kind));
    });
}

pub(super) fn ensure_overlay() -> Result<Overlay, slint::PlatformError> {
    use slint::ComponentHandle;
    let existing = UI.with(|ui| ui.borrow().overlay.as_ref().map(|o| o.as_weak()));
    let overlay = match existing.and_then(|w| w.upgrade()) {
        Some(overlay) => overlay,
        None => {
            // Slint creates the native window here, not at show(): the attribute hook that makes it
            // non-activating, always-on-top and override-redirect must run for exactly this one.
            CREATING_OVERLAY.with(|c| c.set(true));
            let created = Overlay::new();
            CREATING_OVERLAY.with(|c| c.set(false));
            let overlay = created?;
            overlay.on_measured(|text, width| WIDTHS.with(|m| {
                m.borrow_mut().insert(text.to_string(), width.max(0.0));
            }));
            UI.with(|ui| ui.borrow_mut().overlay = Some(overlay.clone_strong()));
            overlay
        }
    };
    if !UI.with(|ui| ui.borrow().overlay_visible) {
        overlay.show()?;
        place_when_ready(0);
        UI.with(|ui| ui.borrow_mut().overlay_visible = true);
    }
    Ok(overlay)
}

pub(super) fn update_overlay(state: &'static str, text: Option<String>) -> Result<(), slint::PlatformError> {
    ensure_overlay()?;
    match text {
        Some(text) => set_words(text),
        None if state == "listening" => set_words(String::new()), // a fresh dictation drops old words
        None => {}
    }
    let previous = with_pill(|p| p.state);
    if previous != state {
        let event = match state {
            "listening" => Some(PillEvent::Started),
            "finishing" => Some(PillEvent::Submitted),
            _ => None,
        };
        pill_set_state(state);
        if state == "listening" {
            raise_overlay();
            with_pill(|p| {
                p.notice = None;
                p.typed = None;
            });
        }
        if let Some(event) = event {
            pill_handle(event);
        }
    }
    Ok(())
}

/// Runs `f` on the pill, creating it on first use.
pub(super) fn with_pill<R>(f: impl FnOnce(&mut Pill) -> R) -> R {
    UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        let pill = ui.pill.get_or_insert_with(|| Pill {
            model: PillModel::new(Instant::now()),
            timer: slint::Timer::default(),
            last_step: Instant::now(),
            buffer: Vec::new(),
            state: "",
            words: String::new(),
            words_at: Instant::now(),
            anim: Vec::new(),
            vscroll: 0.0,
            caret: 0.0,
            caret_y: 0.0,
            win_w: DEFAULT_WIN_W,
            max_cap: crate::pill::model::MAX_WIDTH,
            notice: None,
            typed: None,
            stats: std::env::var_os("VOICIO_PILL_STATS").map(|_| PacingStats::default()),
        });
        f(pill)
    })
}

pub(super) fn pill_set_state(state: &'static str) {
    with_pill(|p| p.state = state);
}

/// Feeds one event to the model and makes sure the timer is drawing it.
pub(super) fn pill_handle(event: PillEvent) {
    with_pill(|pill| {
        if matches!(event, PillEvent::Started | PillEvent::Notice(_)) {
            pill.model.set_reduced_motion(reduced_motion());
        }
        pill.model.handle(event, Instant::now());
        if !pill.timer.running() {
            pill.last_step = Instant::now();
            pill.timer.start(slint::TimerMode::Repeated, Duration::from_millis(16), pill_tick);
        }
    });
}

/// One animation frame: step Hex's model, paint it, and stop drawing once it settles out of sight.
pub(super) fn pill_tick() {
    use slint::ComponentHandle;
    let drawn = UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        let overlay = ui.overlay.as_ref()?.clone_strong();
        let pill = ui.pill.as_mut()?;
        let now = Instant::now();
        let dt = now.duration_since(pill.last_step).as_secs_f32();
        pill.last_step = now;
        let frame = pill.model.step(now, dt);
        let painted_at = Instant::now();
        // The bitmap covers the capsule and its glow only, centred in the window, and is exactly as many
        // device pixels as it is shown at (same scale, whole-pixel size and position, same parity as the
        // window), so it is never resampled and the capsule's edge stays one crisp anti-aliased pixel.
        let scale = overlay.window().scale_factor().clamp(1.0, 4.0);
        let win_px = (pill.win_w * scale).round();
        let mut fw_px = ((frame.width + 2.0 * paint::RING_ROOM) * scale).ceil().min(win_px);
        if (win_px - fw_px) % 2.0 != 0.0 {
            fw_px = (fw_px + 1.0).min(win_px);
        }
        let rows_px = (WIN_H * scale).round();
        let target = Target { width: fw_px / scale, height: rows_px / scale, scale, top: OVERLAY_TOP, dark: overlay.get_dark() };
        let pal = crate::pill::theme::active(target.dark);
        let col = |c: crate::pill::theme::Rgb| {
            let (r, g, b) = crate::pill::theme::rgb8(c);
            slint::Color::from_rgb_u8(r, g, b)
        };
        let (c_text, c_amber, c_lime, c_coral) = (col(pal.text), col(pal.amber_text), col(pal.lime_text), col(pal.coral_text));
        overlay.set_text_color(c_text);
        overlay.set_hint_color(col(pal.hint));
        overlay.set_ink_color(col(pal.ink));
        overlay.set_word_bright(col(pal.text));
        overlay.set_word_dim(col(pal.text_dim()));
        overlay.set_caret_color(col(pal.glow));
        paint::paint_with(&frame, &target, &pal, &mut pill.buffer);
        let (w, h) = target.pixels();
        let image = slint::Image::from_rgba8_premultiplied(slint::SharedPixelBuffer::clone_from_slice(&pill.buffer, w as u32, h as u32));
        overlay.set_frame(image);
        let img_x = (win_px - fw_px) / 2.0 / scale;
        overlay.set_win_w(pill.win_w);
        overlay.set_win_h(WIN_H);
        overlay.set_img_x(img_x);
        overlay.set_img_w(fw_px / scale);
        overlay.set_img_h(rows_px / scale);
        // the text block: 52 pt in from the capsule's left edge, two lines tall, centred on the capsule
        let snap = |v: f32| (v * scale).round() / scale;
        let cap_left = img_x + (fw_px / scale - frame.width) / 2.0;
        let region_w = ((frame.width - TEXT_LEFT - TEXT_RIGHT).max(0.0) * scale).floor() / scale;
        overlay.set_region_x(snap(cap_left + TEXT_LEFT));
        overlay.set_region_y(snap(OVERLAY_TOP + paint::CAPSULE_H - frame.height / 2.0 - LINE_H));
        overlay.set_region_w(region_w);
        let notice = pill.notice.clone().filter(|_| pill.state == "notice");
        // Capsule.dc.html: no text in a quiet room; "Tidying…" in amber while working; "Typed" in lime
        // with a quiet undo hint once the text is in. The pill never takes focus, so actions are hints.
        let (caption, colour, hint) = if notice.is_some() {
            (String::new(), c_text, if matches!(notice, Some((NoticeKind::Error, _))) { "Open Voicio to fix" } else { "" })
        } else if frame.done > 0.3 {
            match pill.typed {
                Some(n) if n > 0 => (format!("Typed · {n} {}", if n == 1 { "word" } else { "words" }), c_lime, "Ctrl+Z to undo"),
                _ => ("Typed".to_string(), c_lime, ""),
            }
        } else if frame.working > 0.5 {
            ("Tidying…".to_string(), c_amber, "")
        } else if frame.warming > 0.2 {
            ("Warming up".to_string(), c_text, "")
        } else {
            (String::new(), c_text, "")
        };
        overlay.set_caption(caption.as_str().into());
        overlay.set_caption_color(colour);
        overlay.set_hint(hint.into());
        if let Some(stats) = pill.stats.as_mut() {
            if pill.model.active() {
                stats.add(dt as f64, painted_at.elapsed().as_secs_f64() * 1e3);
            }
        }
        // Words inside the capsule: settled ones bright, the last few dim and fading in, a caret while
        // listening. The words are laid out here (their widths come from the overlay's `measured` callback):
        // they fill a line up to ~70 % of the monitor, then wrap to a second line and the capsule grows to
        // hold it; past two lines the block scrolls up. Nothing is ever cut.
        let showing = notice.is_none() && !pill.words.is_empty() && frame.working < 0.5 && frame.done < 0.1 && frame.warming < 0.2;
        let max_text = (pill.max_cap - TEXT_LEFT - TEXT_RIGHT).max(40.0);
        let widths: Vec<f32> = WIDTHS.with(|m| {
            let m = m.borrow();
            pill.anim.iter().map(|a| m.get(&a.text).copied().unwrap_or_else(|| a.text.chars().map(|c| if breaks_anywhere(c) { 14.0 } else { 7.5 }).sum())).collect()
        });
        let spaces: Vec<bool> = pill.anim.iter().map(|a| a.space).collect();
        let rtl = pill.anim.first().is_some_and(|a| is_rtl(&a.text));
        let (at, lines, widest) = layout(&widths, &spaces, max_text, rtl);
        let frames = (dt * 60.0).clamp(0.0, 6.0);
        let first = lines.saturating_sub(MAX_LINES) as f32;
        pill.vscroll += (first - pill.vscroll) * (1.0 - 0.82f32.powf(frames));
        let held = ((frame.height - BASE_H) / LINE_H + 1.0).clamp(1.0, MAX_LINES as f32);
        let line_y = |line: usize| (line as f32 - pill.vscroll) * LINE_H + (MAX_LINES as f32 - held) * LINE_H / 2.0;
        let items: Vec<WordItem> = pill
            .anim
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let (alpha, dy, bright) = word_look(now.duration_since(a.born).as_secs_f32(), a.revised);
                // a line scrolling out at the top dissolves
                let gone = (1.0 + line_y(at[i].1) / LINE_H).clamp(0.0, 1.0);
                WordItem { text: a.text.as_str().into(), alpha: alpha * gone, dy, bright, x: snap(at[i].0), y: snap(line_y(at[i].1)) }
            })
            .collect();
        overlay.set_word_items(slint::ModelRc::new(slint::VecModel::from(items)));
        // the caret glides to just after the last word (before it, for right-to-left text) and blinks softly
        if let (Some(&(x, line)), Some(&w)) = (at.last(), widths.last()) {
            let end = if rtl { x - 2.5 } else { x + w + 1.5 };
            let k = 1.0 - 0.65f32.powf(frames);
            pill.caret += (end - pill.caret) * k;
            pill.caret_y += (line_y(line) - pill.caret_y) * k;
        }
        overlay.set_caret_x(snap(pill.caret));
        overlay.set_caret_y(snap(pill.caret_y));
        overlay.set_show_words(showing);
        overlay.set_show_caret(showing && pill.state == "listening");
        overlay.set_caret_phase(0.25 + 0.75 * (0.5 + 0.5 * (frame.time * 3.5).sin()));
        match notice {
            Some((kind, text)) => {
                overlay.set_notice_text(text.as_str().into());
                overlay.set_notice_color(match kind {
                    NoticeKind::Warn => c_amber,
                    NoticeKind::Error => c_coral,
                    NoticeKind::Info => c_lime,
                });
                // a long message takes the whole width and wraps to a second line (elided only beyond that)
                let need = overlay.get_notice_width();
                pill.model.set_lines(if need > max_text { 2 } else { 1 });
                pill.model.set_text_width(Some(need.min(max_text)));
            }
            None => {
                overlay.set_notice_text("".into());
                let width = if showing { Some(widest + 6.0) } else if !caption.is_empty() { Some(overlay.get_caption_width()) } else { None };
                if showing {
                    pill.model.set_lines(lines);
                }
                pill.model.set_text_width(width);
            }
        }
        Some((pill.model.active(), pill.state))
    });
    match drawn {
        Some((true, _)) => {}
        Some((false, _state)) => {
            UI.with(|ui| {
                if let Some(p) = ui.borrow().pill.as_ref() {
                    p.timer.stop();
                }
            });
            if let Some(stats) = with_pill(|p| p.stats.take()) {
                if !stats.intervals.is_empty() {
                    eprintln!("voicio: {}", stats.report());
                }
            }
            pill_set_state("");
            hide_now(); // the model has settled out of sight
        }
        None => {}
    }
}

/// Shows an error in the pill, so failures are never silent on any desktop.
pub fn overlay_message(message: String) {
    notice(NoticeKind::Error, message);
}

/// Index of the rectangle (x, y, w, h) holding the point, if any.
fn pick_rect(point: (f64, f64), rects: &[(f64, f64, f64, f64)]) -> Option<usize> {
    rects.iter().position(|&(x, y, w, h)| point.0 >= x && point.0 < x + w && point.1 >= y && point.1 < y + h)
}

/// The monitor the mouse pointer is on (winit has no global pointer query, so ask the OS).
#[cfg(windows)]
fn monitor_under_cursor(window: &slint::winit_030::winit::window::Window) -> Option<slint::winit_030::winit::monitor::MonitorHandle> {
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: `p` is a valid out pointer.
    if unsafe { GetCursorPos(&mut p) } == 0 {
        return None;
    }
    // physical pixels on both sides: winit makes the process per-monitor DPI aware
    let monitors: Vec<_> = window.available_monitors().collect();
    let rects: Vec<_> = monitors.iter().map(|m| (m.position().x as f64, m.position().y as f64, m.size().width as f64, m.size().height as f64)).collect();
    pick_rect((p.x as f64, p.y as f64), &rects).map(|i| monitors[i].clone())
}

#[cfg(target_os = "macos")]
fn monitor_under_cursor(window: &slint::winit_030::winit::window::Window) -> Option<slint::winit_030::winit::monitor::MonitorHandle> {
    use objc2::encode::{Encode, Encoding};
    #[repr(C)]
    struct Pt {
        x: f64,
        y: f64,
    }
    // SAFETY: matches CGPoint.
    unsafe impl Encode for Pt {
        const ENCODING: Encoding = Encoding::Struct("CGPoint", &[Encoding::Double, Encoding::Double]);
    }
    // SAFETY: a class method with no arguments, returning a CGPoint.
    let at: Pt = unsafe { objc2::msg_send![objc2::class!(NSEvent), mouseLocation] };
    let primary = window.primary_monitor()?;
    // Cocoa: points, origin at the primary screen's bottom-left. winit: pixels, origin at its top-left.
    let cursor = (at.x, primary.size().height as f64 / primary.scale_factor() - at.y);
    let monitors: Vec<_> = window.available_monitors().collect();
    let rects: Vec<_> = monitors
        .iter()
        .map(|m| {
            let s = m.scale_factor();
            (m.position().x as f64 / s, m.position().y as f64 / s, m.size().width as f64 / s, m.size().height as f64 / s)
        })
        .collect();
    pick_rect(cursor, &rects).map(|i| monitors[i].clone())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn monitor_under_cursor(_: &slint::winit_030::winit::window::Window) -> Option<slint::winit_030::winit::monitor::MonitorHandle> {
    None
}

/// Windows: pin the pill above everything (including other topmost windows, the taskbar and
/// full-screen apps' overlays) without activating it. Not called per frame: that would make it jump.
#[cfg(windows)]
fn raise(window: &slint::winit_030::winit::window::Window) {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let hwnd = h.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    let want = (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST) as i32;
    // SAFETY: `hwnd` is the live window winit just gave us, and we are on its thread.
    unsafe {
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let mut flags = SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE;
        if style & want != want {
            SetWindowLongW(hwnd, GWL_EXSTYLE, style | want);
            flags |= SWP_FRAMECHANGED;
        }
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
    }
}

/// macOS: status-bar window level on every Space and over full-screen apps, never key, click-through.
#[cfg(target_os = "macos")]
fn raise(window: &slint::winit_030::winit::window::Window) {
    use objc2::{msg_send, runtime::{AnyObject, Bool}};
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::AppKit(h) = handle.as_raw() else { return };
    let view = h.ns_view.as_ptr() as *mut AnyObject;
    // NSStatusWindowLevel; canJoinAllSpaces | stationary | ignoresCycle | fullScreenAuxiliary
    const LEVEL: isize = 25;
    const BEHAVIOUR: usize = 1 | 1 << 4 | 1 << 6 | 1 << 8;
    // SAFETY: `view` is winit's live NSView on the main thread; each selector is sent with its documented argument type.
    unsafe {
        let ns_window: *mut AnyObject = msg_send![view, window];
        if ns_window.is_null() {
            return;
        }
        let _: () = msg_send![ns_window, setLevel: LEVEL];
        let _: () = msg_send![ns_window, setCollectionBehavior: BEHAVIOUR];
        let _: () = msg_send![ns_window, setHidesOnDeactivate: Bool::NO];
        let _: () = msg_send![ns_window, setIgnoresMouseEvents: Bool::YES];
        let _: () = msg_send![ns_window, orderFrontRegardless];
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn raise(_: &slint::winit_030::winit::window::Window) {}

/// Re-asserts the pill's z-order; call when it is shown and when a new dictation starts.
pub(super) fn raise_overlay() {
    use slint::winit_030::WinitWindowAccessor;
    use slint::ComponentHandle;
    if let Some(overlay) = UI.with(|ui| ui.borrow().overlay.as_ref().map(|o| o.clone_strong())) {
        overlay.window().with_winit_window(raise);
    }
}

/// Bottom-centre of the monitor under the pointer (else the window's, else the primary); clicks pass
/// through so it can never take focus. The window is as wide as the widest capsule (about 70 % of the
/// monitor) plus the room its glow needs. Returns false while Slint has not created the native window
/// yet (it does so on a later turn of the event loop, after `show()`).
pub(super) fn place_overlay(overlay: &Overlay) -> bool {
    use slint::winit_030::{winit::dpi::PhysicalPosition, WinitWindowAccessor};
    use slint::ComponentHandle;
    // (monitor origin, size in pixels, scale factor)
    let monitor = overlay.window().with_winit_window(|window| {
        let _ = window.set_cursor_hittest(false);
        let m = monitor_under_cursor(window).or_else(|| window.current_monitor()).or_else(|| window.primary_monitor());
        raise(window);
        m.map(|m| ((m.position().x, m.position().y), (m.size().width as i32, m.size().height as i32), m.scale_factor()))
    });
    let Some(monitor) = monitor else { return false };
    {
        // no monitor known (a bare X server): size the window as for a 1280 pt screen and leave it where it is
        let ((ox, oy), (sw, sh), mscale) = monitor.unwrap_or(((0, 0), (0, 0), 1.0));
        let snap_w = std::env::var("VOICIO_SNAP_SCREEN_W").ok().and_then(|v| v.parse::<f32>().ok()); // screenshots: pretend a narrower screen
        let logical_w = snap_w.unwrap_or(if sw > 0 { sw as f32 / mscale as f32 } else { 1280.0 });
        let max_cap = (logical_w * 0.7).clamp(320.0, 1800.0).floor();
        let win_w = ((max_cap + 2.0 * paint::RING_ROOM) / 2.0).ceil() * 2.0;
        with_pill(|p| {
            p.win_w = win_w;
            p.max_cap = max_cap;
            p.model.set_max_width(max_cap);
        });
        overlay.set_win_w(win_w);
        overlay.set_win_h(WIN_H);
        // whole device pixels, whatever the scale (a fractional one would blur the bitmap's edge)
        let scale = overlay.window().scale_factor() as f64;
        overlay.window().set_size(slint::PhysicalSize::new((win_w as f64 * scale).round() as u32, (WIN_H as f64 * scale).round() as u32));
        let (wpx, hpx) = ((win_w as f64 * scale).round() as i32, (WIN_H as f64 * scale).round() as i32);
        // the capsule's bottom edge sits where it always did: 8 % of the screen up, less its 14 pt of shadow room
        let x = ox + (sw - wpx) / 2;
        let y = oy + sh - hpx - (sh as f64 * 0.08) as i32 + ((paint::SHADOW_ROOM - 14.0) as f64 * scale) as i32;
        if sw > 0 {
            overlay.window().with_winit_window(|window| window.set_outer_position(PhysicalPosition::new(x, y)));
        }
    }
    true
}

/// Places the pill as soon as its native window exists (a few milliseconds after `show()`).
pub(super) fn place_when_ready(attempt: u32) {
    let Some(overlay) = UI.with(|ui| ui.borrow().overlay.as_ref().map(|o| o.clone_strong())) else { return };
    if place_overlay(&overlay) || attempt >= 50 {
        // DPI and monitor changes land after the window appears: place again once they have settled.
        // Only while still shown, or the z-order call would show a hidden pill.
        slint::Timer::single_shot(Duration::from_millis(250), || {
            if let Some(o) = UI.with(|ui| { let ui = ui.borrow(); ui.overlay.as_ref().filter(|_| ui.overlay_visible).map(|o| o.clone_strong()) }) {
                place_overlay(&o);
            }
        });
        if let Some(done) = UI.with(|ui| ui.borrow_mut().after_placed.take()) {
            done();
        }
        return;
    }
    slint::Timer::single_shot(Duration::from_millis(10), move || place_when_ready(attempt + 1));
}

/// Creates, places and hides the pill once at startup, so dictations reuse an already placed
/// window and never flash at the screen corner. The pill is empty (transparent) meanwhile.
pub fn prewarm_overlay() {
    let _ = slint::invoke_from_event_loop(|| {
        if ensure_overlay().is_ok() {
            UI.with(|ui| ui.borrow_mut().after_placed = Some(Box::new(hide_now)));
        }
    });
}

/// Hides the pill unless it is showing an error (that one hides itself after a few seconds).
pub fn hide_overlay() {
    let _ = slint::invoke_from_event_loop(|| {
        // The model plays the ending (done wipes out, a cancel just fades) and the timer hides the
        // window when it has settled. An error card keeps its own few seconds.
        let event = match with_pill(|p| p.state) {
            "listening" => PillEvent::Cancelled,
            "finishing" => PillEvent::Completed,
            _ => return, // a notice leaves by itself
        };
        pill_set_state("");
        pill_handle(event);
    });
}

pub(super) fn hide_now() {
    UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        if let Some(overlay) = &ui.overlay {
            let _ = overlay.hide();
        }
        ui.overlay_visible = false;
    });
}

/// The last `max` characters, cut at a word boundary, so the newest words stay in the pill.
pub(super) fn tail_words(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_string();
    }
    let rest: String = text.chars().skip(count - max).collect();
    match rest.find(' ') {
        Some(i) => rest[i + 1..].to_string(),
        None => rest,
    }
}

/// Splits live words into those that are settled and the last three, which may still change.
pub(super) fn split_words(text: &str) -> (String, String) {
    let words: Vec<&str> = text.split_whitespace().collect();
    let keep = words.len().saturating_sub(3);
    let settled = words[..keep].join(" ");
    let fresh = words[keep..].join(" ");
    if settled.is_empty() {
        (String::new(), fresh)
    } else {
        (format!("{settled} "), fresh)
    }
}

#[cfg(test)]
mod pill_text_tests {
    use super::{is_rtl, layout, pick_rect, split_tokens, split_words, tail_words, word_look};

    #[test]
    fn words_wrap_to_a_second_line_and_nothing_is_cut() {
        let (at, lines, widest) = layout(&[40.0, 40.0, 40.0, 40.0], &[true; 4], 100.0, false);
        assert_eq!(lines, 2);
        assert_eq!(at.iter().map(|a| a.1).collect::<Vec<_>>(), [0, 0, 1, 1]);
        assert!(widest <= 100.0, "{widest}");
        // a token wider than the line still gets a line of its own at x = 0
        let (at, lines, _) = layout(&[20.0, 300.0], &[true, false], 100.0, false);
        assert_eq!((at[1], lines), ((0.0, 1), 2));
        // right-to-left: the first word ends up at the right of its line
        let (at, _, widest) = layout(&[30.0, 50.0], &[true, false], 200.0, true);
        assert!(at[0].0 > at[1].0 && at[0].0 + 30.0 <= widest + 0.01);
        assert_eq!(layout(&[], &[], 100.0, false).1, 0);
    }

    #[test]
    fn scripts_without_spaces_can_wrap_between_characters() {
        let t: Vec<String> = split_tokens("今日は晴れ です").into_iter().map(|t| t.text).collect();
        assert_eq!(t, ["今", "日", "は", "晴", "れ", "で", "す"]);
        let kana = split_tokens("か\u{3099}");
        assert_eq!(kana.len(), 1, "a voicing mark stays with its letter");
        assert!(split_tokens("hello world").iter().map(|t| t.space).eq([true, true]));
        assert!(split_tokens(&"x".repeat(60)).len() >= 2, "an absurdly long run is cut");
        assert!(is_rtl("مرحبا") && is_rtl("שלום") && !is_rtl("hello") && !is_rtl("123 مرحبا") == false);
    }

    #[test]
    fn a_new_word_eases_in_and_a_revised_one_only_cross_fades() {
        let (a0, dy0, b0) = word_look(0.0, false);
        let (a1, dy1, b1) = word_look(0.34, false);
        assert!(a0 == 0.0 && (dy0 - 4.0).abs() < 1e-4 && b0 == 0.0);
        assert!(a1 == 1.0 && dy1.abs() < 1e-4 && b1 < 0.35, "in by 340 ms, still dim");
        assert_eq!(word_look(1.2, false).2, 1.0, "settled to bright after 1.1 s");
        let (ra, rdy, _) = word_look(0.0, true);
        assert!(ra >= 0.4 && rdy == 0.0, "a revised word never pops from nothing and never moves");
    }

    #[test]
    fn the_pointer_picks_its_own_monitor() {
        let rects = [(0.0, 0.0, 1920.0, 1080.0), (1920.0, -200.0, 2560.0, 1440.0)];
        assert_eq!(pick_rect((10.0, 10.0), &rects), Some(0));
        assert_eq!(pick_rect((2000.0, -100.0), &rects), Some(1));
        assert_eq!(pick_rect((1920.0, 5.0), &rects), Some(1), "edges belong to the right-hand monitor");
        assert_eq!(pick_rect((-5.0, 5.0), &rects), None);
    }

    #[test]
    fn the_last_three_words_are_unsettled() {
        assert_eq!(split_words("hello"), (String::new(), "hello".to_string()));
        assert_eq!(split_words("one two three"), (String::new(), "one two three".to_string()));
        assert_eq!(split_words("one two three four five"), ("one two ".to_string(), "three four five".to_string()));
        assert_eq!(split_words(""), (String::new(), String::new()));
    }

    #[test]
    fn long_text_keeps_the_newest_words_from_a_word_boundary() {
        let text = "alpha beta gamma delta epsilon";
        assert_eq!(tail_words(text, 100), text);
        assert_eq!(tail_words(text, 14), "delta epsilon");
    }
}
