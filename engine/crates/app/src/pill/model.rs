//! The pill's lifecycle and motion: what the dictation is doing, and the eased values the painter
//! draws from. Pure and Slint-free; time is passed in, never read, so tests replay exactly.
//!
//! Honeycomb v2 (Honeycomb2.dc.html): the pill's mark is 37 soft hexagons in rings of 1, 6, 12
//! and 18 around an orange core. The voice lifts the rings from the centre out: each ring follows
//! the (auto-levelled) loudness 60 ms after the one inside it and eases there in about 200 ms, all
//! stepped at a fixed 240 Hz so it looks the same at any frame rate. While the text is cleaned up
//! an amber sweep circles the outer ring, on success seven cells form a tick, and every edge case
//! (nothing heard, mic silent, too loud, warming up, busy, copied, failed) has its own calm look
//! through `Notice`. Nothing flashes or shakes.
//!
//! The lifecycle idea (a pure model, minimum visible times so a fast result still registers,
//! nothing drawn while idle) follows Hex (https://github.com/anomalyco/hex, MIT).

use super::spring::{Spec, Spring};
use std::collections::VecDeque;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Hexagons within axial radius 3 of the core: 1 + 6 + 12 + 18.
pub const CELLS: usize = 37;
pub const RINGS: usize = 4;

/// The capsule's width at rest and at most (points). Words and notices widen it between the two.
pub const BASE_WIDTH: f32 = 58.0;
pub const MAX_WIDTH: f32 = 520.0;
/// The capsule's height with one line of words, and what each further line adds (points). Past
/// `MAX_LINES` the words scroll up instead of growing.
pub const BASE_H: f32 = 40.0;
pub const LINE_H: f32 = 20.0;
pub const MAX_LINES: usize = 2;
/// Left of the words: the lattice; right of them: padding.
pub const TEXT_LEFT: f32 = 52.0;
pub const TEXT_RIGHT: f32 = 16.0;

/// The shortest "working" look: a fast result still shows the sweep before the check.
const WORKING_MIN: Duration = Duration::from_millis(320);
/// The tick holds this long, then the capsule slips away (Capsule.dc.html: "+1.2 s").
const DONE_HOLD: Duration = Duration::from_millis(1200);
const WARN_HOLD: Duration = Duration::from_millis(2000);
const ERROR_HOLD: Duration = Duration::from_millis(2600);
const INFO_HOLD: Duration = Duration::from_millis(2400);

/// The simulation advances in fixed steps, so the picture is identical at any frame rate.
const SIM_STEP: f32 = 1.0 / 240.0;
/// The capsule eases in on key-down (settled in about 200 ms, a barely visible overshoot), and eases away.
const REVEAL_IN: Spec = Spec::new(0.34, 0.1);
const REVEAL_OUT: Spec = Spec::new(0.20, 0.0);
/// The capsule's width target moves in steps of this many points, so most partials change nothing.
const WIDTH_STEP: f32 = 16.0;

/// The ripple: each ring lifts this long after the one inside it (and each cell a hair off-beat, up to
/// `CELL_JITTER`), rising in ~18 ms and falling back in ~90 ms.
const RING_DELAY: f32 = 0.035;
const CELL_JITTER: f32 = 0.020;
const LIFT_UP: f32 = 0.018;
const LIFT_DOWN: f32 = 0.09;
/// Voice history kept for the delayed rings (up to 125 ms at 240 Hz, plus a little).
const HISTORY: usize = 48;
/// The voice follows the (levelled) loudness: ~8 ms attack, ~120 ms release.
const VOICE_UP: f32 = 0.008;
const VOICE_DOWN: f32 = 0.12;

/// A cell's fixed off-beat, 0..CELL_JITTER seconds.
pub fn jitter(i: usize) -> f32 {
    ((i * 37) % 11) as f32 / 11.0 * CELL_JITTER
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoticeKind {
    /// Something to adjust (amber): too-short press, silence, too loud, busy.
    Warn,
    /// Something went wrong (coral, shakes).
    Error,
    /// Good news that needs a word (teal check): "Copied".
    Info,
}

/// Microphone loudness (raw RMS, 0..1) overall and in three bands.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Bands {
    pub level: f32,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
}

impl Bands {
    /// One level for all bands (when only the overall loudness is known).
    #[cfg(test)]
    pub fn flat(rms: f32) -> Bands {
        Bands { level: rms, low: rms, mid: rms, high: rms }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Recording begins.
    Started,
    /// Microphone loudness, as it arrives.
    Meter(Bands),
    /// Recording ended; the text is being cleaned up.
    Submitted,
    /// The text was typed.
    Completed,
    /// Dictation was cancelled.
    Cancelled,
    /// Show a message with this look.
    Notice(NoticeKind),
    /// The speech models are loading (true) or ready (false).
    Warming(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Hidden,
    Listening,
    Working,
    Done,
    Notice,
}

/// Everything the painter needs for one frame; all 0..1 unless noted.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The capsule's presence: grows in with a small settle, shrinks away.
    pub reveal: f32,
    /// The capsule's width in points: widens as live words arrive.
    pub width: f32,
    /// The capsule's height in points: one line of words, growing smoothly for a second.
    pub height: f32,
    pub opacity: f32,
    /// Each cell's light (0 dark .. 1 full), for tests and simple painters.
    pub cells: [f32; CELLS],
    /// How far each ring is lifted by the voice, core first (0 rest .. 1 full voice).
    pub rings: [f32; RINGS],
    /// How far each cell is lifted by the voice: the ripple, ring by ring from the core, each cell a
    /// hair off-beat (0 rest .. 1 full voice).
    pub lift: [f32; CELLS],
    /// A loud onset, fading in ~150 ms (0..1): a brief extra pulse on the glow.
    pub pulse: f32,
    /// Outer ripple rings leaving the border on voice onsets: (age in seconds, strength 0..1).
    pub ripples: [[f32; 2]; 3],
    /// Reduced motion: no ripples or orbiting light (set by the host).
    pub reduced_motion: bool,
    /// 0 listening .. 1 working.
    pub working: f32,
    /// The check mark drawing itself.
    pub done: f32,
    /// Coral tint.
    pub fail: f32,
    /// Amber tint (something to adjust).
    pub amber: f32,
    /// Horizontal offset in points (always 0: a problem is shown by colour alone).
    pub shake: f32,
    /// Smoothed voice level, for the glow.
    pub level: f32,
    /// How much room noise is being filtered out (0 quiet room .. 1 loud room). The painter shows
    /// it as a muted shimmer on the rim that never reaches the voice-lit core.
    pub noise: f32,
    /// Models loading: 0..1 of the lattice filled in.
    pub warming: f32,
    /// Seconds recording so far (for the timer).
    pub seconds: f32,
    /// Free-running seconds, for slow ambient motion.
    pub time: f32,
}

/// Axial (q, r) of every cell, row by row from the top.
fn axial_table() -> &'static [(i32, i32); CELLS] {
    static T: OnceLock<[(i32, i32); CELLS]> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = [(0, 0); CELLS];
        let mut n = 0;
        for r in -3..=3i32 {
            for q in -3..=3i32 {
                if q.abs().max(r.abs()).max((q + r).abs()) <= 3 {
                    t[n] = (q, r);
                    n += 1;
                }
            }
        }
        t
    })
}

/// Axial coordinates (q, r) of cell `i` (pointy-top hexagons).
pub fn axial(i: usize) -> (i32, i32) {
    axial_table()[i]
}

/// Which ring cell `i` is in: 0 the core, 3 the rim.
pub fn ring(i: usize) -> usize {
    let (q, r) = axial(i);
    q.abs().max(r.abs()).max((q + r).abs()) as usize
}

/// Centre of cell `i` in units of the design's spacing `s` (x = s·√3·(q + r/2), y = s·1.5·r).
pub fn cell_pos(i: usize) -> (f32, f32) {
    let (q, r) = axial(i);
    (3f32.sqrt() * (q as f32 + r as f32 / 2.0), 1.5 * r as f32)
}

/// The seven cells that form the "typed" tick.
pub fn tick(i: usize) -> bool {
    matches!(axial(i), (-1, -1) | (-1, 0) | (-1, 1) | (0, 0) | (1, -1) | (2, -2) | (3, -3))
}

/// Soft-saturating drive from the levelled loudness: quiet speech already moves it, loud speech
/// approaches 1 without pinning it flat. Mirrored in extension.js.
fn drive_of(x: f32) -> f32 {
    (1.15 * (1.0 - (-1.5 * x).exp())).clamp(0.0, 1.0)
}

/// The capsule width that holds `text` points of text whole (padding included, in steps so most partials
/// change nothing), never narrower than the resting pill and never wider than `max`; past `max` the
/// overlay slides the line and fades its left edge instead of cutting a glyph.
pub fn width_for(text: f32, max: f32) -> f32 {
    let need = ((TEXT_LEFT + text + TEXT_RIGHT) / WIDTH_STEP).ceil() * WIDTH_STEP;
    need.clamp(BASE_WIDTH, max.max(BASE_WIDTH))
}

fn approach(x: &mut f32, target: f32, rate: f32, dt: f32) {
    *x += (target - *x) * (1.0 - (-rate * dt).exp());
}

/// Maps microphone loudness to 0..1 so a quiet microphone and a loud one move the lattice alike: a
/// fast-rising, slow-falling peak and a slowly rising room floor, both in dBFS.
#[derive(Clone, Copy)]
struct Level {
    peak: f32,
    room: f32,
    started: bool,
}

impl Level {
    const FLOOR: f32 = -62.0;
    /// The loudest "speech" is never taken to be quieter than this above the room, nor quieter
    /// than this in absolute terms, so a quiet room is not stretched into a loud one.
    const MIN_SPAN: f32 = 14.0;
    const PEAK_MIN: f32 = -46.0;
    /// How far above the room's quiet dips a sound must be before it lights anything: ordinary
    /// noise wobbles by a few dB around its floor, speech by far more.
    const MARGIN: f32 = 4.5;

    fn new() -> Self {
        Self { peak: Self::PEAK_MIN, room: Self::FLOOR, started: false }
    }

    fn feed(&mut self, rms: f32, dt: f32) -> f32 {
        let db = 20.0 * (rms.max(0.0) + 1e-6).log10();
        if !self.started && rms <= 1e-5 {
            return 0.0; // no audio has arrived yet
        }
        if !self.started {
            // the first moment is taken to be the room (it only drops from here if speech began at once)
            self.started = true;
            self.room = db.max(Self::FLOOR);
        }
        // the peak jumps up at once and falls back over ~3 s
        self.peak = if db > self.peak { db } else { self.peak - (self.peak - db).max(0.0) * (1.0 - (-dt / 2.5).exp()) };
        // the room drops to any quieter moment quickly and creeps up over ~6 s, so speech never becomes the room
        self.room = if db < self.room { self.room + (db - self.room) * (1.0 - (-dt / 0.3).exp()) } else { self.room + (db - self.room) * (1.0 - (-dt / 6.0).exp()) * 0.2 };
        self.room = self.room.max(Self::FLOOR);
        self.peak = self.peak.max(self.room + Self::MIN_SPAN).max(Self::PEAK_MIN);
        (((db - self.room - Self::MARGIN) / (self.peak - self.room - Self::MARGIN)).clamp(0.0, 1.0)).powf(0.8)
    }
}

pub struct Model {
    phase: Phase,
    kind: NoticeKind,
    since: Instant,
    started: Instant,
    completion_pending: bool,
    levels: [Level; 4],
    bands: Bands,
    /// Smoothed 0..1 loudness: overall, low, mid, high.
    voice: [f32; 4],
    /// Recent voice (newest first), for the rings that follow it later.
    history: VecDeque<[f32; RINGS]>,
    rings: [f32; RINGS],
    lift: [f32; CELLS],
    /// Slow average of the voice; a quick rise above it is an onset.
    slow: f32,
    kick: f32,
    kick_prev: f32,
    ripples: [[f32; 2]; 3],
    reduced_motion: bool,
    reveal: Spring,
    /// The widest the capsule has needed during this dictation (it only grows until it ends).
    grown: f32,
    /// Likewise the most lines the words have needed (1..=MAX_LINES), and the widest the capsule may be.
    grown_lines: f32,
    max_width: f32,
    acc: f32,
    width: f32,
    height: f32,
    opacity: f32,
    working: f32,
    done: f32,
    fail: f32,
    amber: f32,
    warming_flag: bool,
    warming: f32,
    glow: f32,
    noise: f32,
    clock: f32,
    active: bool,
}

impl Model {
    pub fn new(now: Instant) -> Self {
        Self {
            phase: Phase::Hidden,
            kind: NoticeKind::Warn,
            since: now,
            started: now,
            completion_pending: false,
            levels: [Level::new(); 4],
            bands: Bands::default(),
            voice: [0.0; 4],
            history: VecDeque::from(vec![[0.0; RINGS]; HISTORY]),
            rings: [0.0; RINGS],
            lift: [0.0; CELLS],
            slow: 0.0,
            kick: 0.0,
            kick_prev: 0.0,
            ripples: [[9.0, 0.0]; 3],
            reduced_motion: false,
            reveal: Spring::at(0.0),
            grown: BASE_WIDTH,
            grown_lines: 1.0,
            max_width: MAX_WIDTH,
            acc: 0.0,
            width: BASE_WIDTH,
            height: BASE_H,
            opacity: 0.0,
            working: 0.0,
            done: 0.0,
            fail: 0.0,
            amber: 0.0,
            warming_flag: false,
            warming: 0.0,
            glow: 0.0,
            noise: 0.0,
            clock: 0.0,
            active: false,
        }
    }

    /// The measured width of the text now shown (points), or `None` when there is none.
    pub fn set_text_width(&mut self, width: Option<f32>) {
        if let Some(text) = width {
            self.grown = self.grown.max(width_for(text, self.max_width));
        }
    }

    /// The widest the capsule may be (the overlay passes ~70 % of the monitor); text beyond it wraps.
    pub fn set_max_width(&mut self, max: f32) {
        self.max_width = max.clamp(BASE_WIDTH, 4000.0);
    }

    /// How many lines the words now fill (the capsule grows to hold them, and only grows while it listens).
    pub fn set_lines(&mut self, lines: usize) {
        self.grown_lines = self.grown_lines.max(lines.clamp(1, MAX_LINES) as f32);
    }

    /// No ripples or orbiting light (the desktop asked for reduced motion).
    pub fn set_reduced_motion(&mut self, on: bool) {
        self.reduced_motion = on;
    }

    /// Whether frames are wanted: from an event until everything has settled out of sight.
    pub fn active(&self) -> bool {
        self.active
    }

    pub fn handle(&mut self, event: Event, now: Instant) {
        self.active = true;
        match event {
            Event::Started => {
                self.phase = Phase::Listening;
                self.since = now;
                self.started = now;
                self.completion_pending = false;
                self.grown = BASE_WIDTH; self.grown_lines = 1.0;
                self.levels = [Level::new(); 4];
                self.bands = Bands::default();
                self.done = 0.0;
                self.fail = 0.0;
                self.amber = 0.0;
            }
            Event::Meter(b) => {
                // a garbled reading must never poison the levelling
                let ok = |v: f32| if v.is_finite() { v.clamp(0.0, 4.0) } else { 0.0 };
                self.bands = Bands { level: ok(b.level), low: ok(b.low), mid: ok(b.mid), high: ok(b.high) };
            }
            Event::Submitted => {
                if self.phase == Phase::Listening {
                    self.phase = Phase::Working;
                    self.since = now;
                    self.grown = BASE_WIDTH; self.grown_lines = 1.0; // "Tidying…" sizes the capsule to itself
                }
            }
            Event::Completed => match self.phase {
                Phase::Listening | Phase::Working => {
                    if self.phase == Phase::Listening {
                        self.phase = Phase::Working;
                        self.since = now;
                    }
                    self.completion_pending = true; // the check waits out the minimum working look
                }
                _ => {}
            },
            Event::Cancelled => {
                if matches!(self.phase, Phase::Listening | Phase::Working) {
                    self.phase = Phase::Hidden;
                    self.since = now;
                    self.completion_pending = false;
                }
            }
            Event::Notice(kind) => {
                if self.phase != Phase::Notice {
                    self.grown = BASE_WIDTH; self.grown_lines = 1.0; // each message sizes the capsule to its own text
                }
                self.phase = Phase::Notice;
                self.kind = kind;
                self.since = now;
                self.completion_pending = false;
            }
            Event::Warming(on) => self.warming_flag = on,
        }
    }

    pub fn step(&mut self, now: Instant, dt: f32) -> Frame {
        // Phase changes depend on wall-clock time; everything smooth advances in fixed steps.
        if self.completion_pending && now.duration_since(self.since) >= WORKING_MIN {
            self.phase = Phase::Done;
            self.since = now;
            self.completion_pending = false;
            self.grown = BASE_WIDTH; self.grown_lines = 1.0; // "Typed" is shorter than the words were

        }
        let in_phase = now.duration_since(self.since);
        let hold = match self.phase {
            Phase::Done => Some(DONE_HOLD),
            Phase::Notice => Some(match self.kind {
                NoticeKind::Warn => WARN_HOLD,
                NoticeKind::Error => ERROR_HOLD,
                NoticeKind::Info => INFO_HOLD,
            }),
            _ => None,
        };
        if hold.is_some_and(|h| in_phase >= h) {
            self.phase = Phase::Hidden;
            self.since = now;
        }
        self.acc += dt.clamp(0.0, 0.25);
        while self.acc >= SIM_STEP {
            self.acc -= SIM_STEP;
            self.simulate(SIM_STEP);
        }
        let shown = self.phase != Phase::Hidden;
        self.active = shown || self.opacity > 0.004 || self.reveal.x > 0.004 || self.rings.iter().any(|r| *r > 0.01) || self.lift.iter().any(|r| *r > 0.01);

        // A problem is shown by its coral tint alone: nothing shakes or flashes.
        let shake = 0.0;
        Frame {
            reveal: self.reveal.x.max(0.0),
            width: self.width,
            height: self.height,
            opacity: self.opacity,
            cells: self.cells(in_phase.as_secs_f32()),
            rings: self.rings,
            lift: self.lift,
            pulse: self.kick,
            ripples: self.ripples,
            reduced_motion: self.reduced_motion,
            working: self.working,
            done: self.done,
            fail: self.fail,
            amber: self.amber,
            shake,
            level: self.glow,
            noise: self.noise,
            warming: self.warming,
            seconds: if shown { now.duration_since(self.started).as_secs_f32() } else { 0.0 },
            time: self.clock,
        }
    }

    /// The light of every cell for the current look.
    fn cells(&self, in_phase: f32) -> [f32; CELLS] {
        let t = self.clock;
        let notice = self.phase == Phase::Notice;
        let mut out = [0.0; CELLS];
        for (i, cell) in out.iter_mut().enumerate() {
            let g = ring(i);
            let (x, y) = cell_pos(i);
            // listening: rest opacities, lifted ring by ring with the voice
            const REST: [f32; RINGS] = [0.8, 0.32, 0.32, 0.2];
            const VOICE: [f32; RINGS] = [1.0, 1.0, 0.75, 0.35];
            let listening = REST[g] + (VOICE[g] - REST[g]) * self.lift[i];
            // working: an amber sweep circles the rim, the inside stays low
            let w = ((y.atan2(x) + 0.9 - t * 4.0).cos() + 1.0) / 2.0;
            let working = if g == 3 { 0.15 + 0.85 * w } else if g == 0 { 0.9 } else { 0.3 };
            // done: seven cells form a tick, the rest fade back
            let check = if tick(i) { 1.0 } else { 0.14 };
            let mut v = listening + (working - listening) * self.working;
            v += (check - v) * self.done;
            // warming: the comb fills in from the middle
            if self.warming > 0.001 {
                let lit = ((self.warming * 1.3 - g as f32 / 3.0 * 0.45) * 3.0).clamp(0.0, 1.0);
                v = v.min(0.1 + 0.55 * lit);
            }
            // notices: amber and coral hold still; info is the tick
            if notice {
                let fade_in = (in_phase / 0.2).min(1.0);
                let target = match self.kind {
                    NoticeKind::Warn => 0.6,
                    NoticeKind::Error => if g >= 2 { 0.45 } else { 0.9 },
                    NoticeKind::Info => check,
                };
                v += (target - v) * fade_in;
            }
            *cell = v.clamp(0.0, 1.0);
        }
        out
    }

    /// One fixed simulation step of `h` seconds.
    fn simulate(&mut self, h: f32) {
        self.clock += h;
        let shown = self.phase != Phase::Hidden;
        let listening = self.phase == Phase::Listening;
        let working = matches!(self.phase, Phase::Working | Phase::Done);
        let notice = self.phase == Phase::Notice;

        // The voice: normalised loudness per band, smoothed fast up and slower down.
        let raw = [self.bands.level, self.bands.low, self.bands.mid, self.bands.high];
        for k in 0..4 {
            let level = if listening { self.levels[k].feed(raw[k], h) } else { 0.0 };
            let tau = if level > self.voice[k] { VOICE_UP } else { VOICE_DOWN };
            self.voice[k] += (level - self.voice[k]) * (1.0 - (-h / tau).exp());
        }

        approach(&mut self.working, if working { 1.0 } else { 0.0 }, 9.0, h);
        approach(&mut self.done, if self.phase == Phase::Done || (notice && self.kind == NoticeKind::Info) { 1.0 } else { 0.0 }, 11.0, h);
        approach(&mut self.fail, if notice && self.kind == NoticeKind::Error { 1.0 } else { 0.0 }, 14.0, h);
        approach(&mut self.amber, if notice && self.kind == NoticeKind::Warn { 1.0 } else { 0.0 }, 14.0, h);
        approach(&mut self.warming, if self.warming_flag && listening { 1.0 } else { 0.0 }, 3.0, h);
        approach(&mut self.glow, if listening { self.voice[0] } else { 0.0 }, 10.0, h);
        // the room's loudness (-60 dBFS = silent .. -34 dBFS = loud), as the noise being filtered out
        let room = if listening && self.levels[0].started { ((self.levels[0].room + 60.0) / 26.0).clamp(0.0, 1.0) } else { 0.0 };
        approach(&mut self.noise, room, 3.0, h);
        approach(&mut self.opacity, if shown { 1.0 } else { 0.0 }, if shown { 22.0 } else { 14.0 }, h);
        // the capsule widens for words and messages (it only grows during one), then eases back
        let wanted = if shown { self.grown } else { BASE_WIDTH };
        approach(&mut self.width, wanted, 13.0, h);
        // a second line eases the height up (a fade-out keeps whatever height it had)
        let tall = if shown { BASE_H + (self.grown_lines - 1.0) * LINE_H } else { self.height };
        approach(&mut self.height, tall, 12.0, h);
        self.reveal.step_to(if shown { 1.0 } else { 0.0 }, if shown { REVEAL_IN } else { REVEAL_OUT }, h);

        // A quick rise over the slow average is an onset: it kicks the ripple and the glow.
        self.slow += (self.voice[0] - self.slow) * (1.0 - (-h / 0.12).exp());
        self.kick = (self.kick * (-h / 0.15).exp()).max(((self.voice[0] - self.slow) * 3.0).clamp(0.0, 1.0));
        // Each voice onset sends one thin ring out from the border (the oldest slot is reused).
        for r in self.ripples.iter_mut() {
            r[0] += h;
        }
        if listening && self.kick > 0.3 && self.kick_prev <= 0.3 {
            let oldest = (0..3).max_by(|a, b| self.ripples[*a][0].total_cmp(&self.ripples[*b][0])).unwrap_or(0);
            self.ripples[oldest] = [0.0, self.kick.min(1.0)];
        }
        self.kick_prev = self.kick;
        // The ripple: ring k follows the drive k x 35 ms later (each cell a hair off-beat). The drive of a
        // ring is the overall loudness blended with its own band (bass in the core, treble at the rim),
        // boosted a little by onsets; ordinary speech should lift the rings fully.
        let band = [self.voice[1], (self.voice[1] + self.voice[2]) / 2.0, self.voice[2], self.voice[3]];
        let mut drive = [0.0; RINGS];
        if listening {
            for k in 0..RINGS {
                drive[k] = drive_of((0.55 * self.voice[0] + 0.45 * band[k]) + 0.35 * self.kick);
            }
        }
        self.history.pop_back();
        self.history.push_front(drive);
        let ease = |x: &mut f32, target: f32| {
            let tau = if target > *x { LIFT_UP } else { LIFT_DOWN };
            *x += (target - *x) * (1.0 - (-h / tau).exp());
        };
        for k in 0..RINGS {
            let at = ((k as f32 * RING_DELAY) / h).round() as usize;
            let target = self.history.get(at).map_or(0.0, |d| d[k]);
            ease(&mut self.rings[k], target);
        }
        for i in 0..CELLS {
            let g = ring(i);
            let at = ((g as f32 * RING_DELAY + jitter(i)) / h).round() as usize;
            let target = self.history.get(at).map_or(0.0, |d| d[g]);
            ease(&mut self.lift[i], target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(model: &mut Model, now: &mut Instant, seconds: f32) -> Frame {
        let mut frame = model.step(*now, 1.0 / 60.0);
        for _ in 0..(seconds * 60.0) as usize {
            *now += Duration::from_micros(16_667);
            frame = model.step(*now, 1.0 / 60.0);
        }
        frame
    }

    fn mean(cells: &[f32; CELLS]) -> f32 {
        cells.iter().sum::<f32>() / CELLS as f32
    }

    #[test]
    fn the_comb_is_a_hexagon_of_37_cells_in_four_rings() {
        let counts = (0..RINGS).map(|g| (0..CELLS).filter(|i| ring(*i) == g).count()).collect::<Vec<_>>();
        assert_eq!(counts, [1, 6, 12, 18]);
        for i in 0..CELLS {
            for j in i + 1..CELLS {
                let ((a, b), (c, d)) = (cell_pos(i), cell_pos(j));
                assert!(((a - c).powi(2) + (b - d).powi(2)).sqrt() > 1.7, "cells {i} and {j} overlap");
            }
        }
        assert_eq!((0..CELLS).filter(|i| tick(*i)).count(), 7);
    }

    #[test]
    fn a_dictation_listens_works_finishes_and_settles_out_of_sight() {
        let mut now = Instant::now();
        let mut model = Model::new(now);
        assert!(!model.active());
        model.handle(Event::Started, now);
        let listening = run(&mut model, &mut now, 0.6);
        assert!(listening.opacity > 0.95 && listening.reveal > 0.9);
        model.handle(Event::Submitted, now);
        let working = run(&mut model, &mut now, 0.6);
        assert!(working.working > 0.9, "the lattice settles into the working sweep");
        model.handle(Event::Completed, now);
        let done = run(&mut model, &mut now, 0.35);
        assert!(done.done > 0.5, "the check draws itself");
        run(&mut model, &mut now, 2.0);
        assert!(!model.active(), "everything has settled; no more frames are wanted");
    }

    #[test]
    fn a_fast_result_still_shows_the_working_look_before_the_check() {
        let mut now = Instant::now();
        let mut model = Model::new(now);
        model.handle(Event::Started, now);
        run(&mut model, &mut now, 0.3);
        model.handle(Event::Submitted, now);
        model.handle(Event::Completed, now);
        let early = run(&mut model, &mut now, 0.1);
        assert!(early.done < 0.2, "done waits for the minimum working time");
        let later = run(&mut model, &mut now, 0.5);
        assert!(later.done > 0.5);
    }

    #[test]
    fn a_cancel_just_fades() {
        let mut now = Instant::now();
        let mut model = Model::new(now);
        model.handle(Event::Started, now);
        run(&mut model, &mut now, 0.4);
        model.handle(Event::Cancelled, now);
        run(&mut model, &mut now, 1.5);
        assert!(!model.active());
    }

    #[test]
    fn every_notice_has_its_own_look_and_leaves_by_itself() {
        for (kind, check) in [
            (NoticeKind::Warn, (|f: &Frame| f.amber > 0.5 && f.fail < 0.2) as fn(&Frame) -> bool),
            (NoticeKind::Error, |f: &Frame| f.fail > 0.5 && f.amber < 0.2),
            (NoticeKind::Info, |f: &Frame| f.done > 0.5 && f.fail < 0.2 && f.amber < 0.2),
        ] {
            let mut now = Instant::now();
            let mut model = Model::new(now);
            model.handle(Event::Notice(kind), now); // a notice can appear with nothing recording
            let frame = run(&mut model, &mut now, 0.6);
            assert!(check(&frame), "{kind:?}: amber {} fail {} done {}", frame.amber, frame.fail, frame.done);
            assert!(frame.opacity > 0.9, "the capsule is shown for a notice");
            run(&mut model, &mut now, 3.5);
            assert!(!model.active(), "{kind:?} leaves by itself");
        }
    }

    #[test]
    fn nothing_shakes_not_even_an_error() {
        let shakes = |kind| {
            let mut now = Instant::now();
            let mut model = Model::new(now);
            model.handle(Event::Notice(kind), now);
            let mut worst: f32 = 0.0;
            for _ in 0..30 {
                now += Duration::from_micros(16_667);
                worst = worst.max(model.step(now, 1.0 / 60.0).shake.abs());
            }
            worst
        };
        assert_eq!(shakes(NoticeKind::Error), 0.0);
        assert_eq!(shakes(NoticeKind::Warn), 0.0);
    }

    #[test]
    fn warming_fills_the_lattice_in_and_then_clears() {
        let mut now = Instant::now();
        let mut model = Model::new(now);
        model.handle(Event::Started, now);
        model.handle(Event::Warming(true), now);
        let early = run(&mut model, &mut now, 0.15);
        let late = run(&mut model, &mut now, 1.5);
        assert!(late.warming > early.warming && late.warming > 0.8);
        model.handle(Event::Warming(false), now);
        assert!(run(&mut model, &mut now, 2.0).warming < 0.1);
    }

    #[test]
    fn the_picture_does_not_depend_on_the_frame_rate() {
        // The same dictation at 30, 60 and 144 frames per second. The ripples oscillate, so compare
        // each cell's average light over the last 1.5 s (phase-free), not one instant.
        let at = |fps: u32| {
            let mut now = Instant::now();
            let mut model = Model::new(now);
            let dt = 1.0 / fps as f32;
            model.handle(Event::Started, now);
            model.handle(Event::Meter(Bands { level: 0.1, low: 0.12, mid: 0.08, high: 0.04 }), now);
            let (mut sum, mut n) = ([0.0f32; CELLS], 0);
            let mut width = 0.0;
            for k in 0..(fps * 3) {
                now += Duration::from_secs_f32(dt);
                let frame = model.step(now, dt);
                if k >= fps * 3 / 2 {
                    for i in 0..CELLS {
                        sum[i] += frame.cells[i];
                    }
                    n += 1;
                }
                width = frame.width;
            }
            (sum.map(|s| s / n as f32), width)
        };
        let ((a, wa), (b, wb), (c, wc)) = (at(30), at(60), at(144));
        for i in 0..CELLS {
            assert!((a[i] - c[i]).abs() < 0.08, "cell {i}: {} vs {}", a[i], c[i]);
            assert!((b[i] - c[i]).abs() < 0.08, "cell {i}: {} vs {}", b[i], c[i]);
        }
        assert!((wa - wc).abs() < 0.5 && (wb - wc).abs() < 0.5);
    }

    #[test]
    fn the_rings_lift_from_the_centre_out_and_settle_in_silence() {
        let mut now = Instant::now();
        let mut model = Model::new(now);
        model.handle(Event::Started, now);
        model.handle(Event::Meter(Bands::flat(0.002)), now); // the room
        run(&mut model, &mut now, 0.5);
        model.handle(Event::Meter(Bands::flat(0.3)), now); // then speech
        let early = run(&mut model, &mut now, 0.1);
        assert!(early.rings[0] > early.rings[3] + 0.1, "the core lifts before the rim: {:?}", early.rings);
        let later = run(&mut model, &mut now, 0.5);
        assert!(later.rings.iter().all(|r| (0.0..=1.0).contains(r) && *r > 0.3), "{:?}", later.rings);
        model.handle(Event::Meter(Bands::default()), now);
        let quiet = run(&mut model, &mut now, 3.0);
        assert!(quiet.rings.iter().all(|r| *r < 0.05), "the rings settle in silence: {:?}", quiet.rings);
    }

    #[test]
    fn a_louder_voice_lights_the_lattice_more_whatever_the_microphone_gain() {
        let lit = |rms: f32| {
            let mut now = Instant::now();
            let mut model = Model::new(now);
            model.handle(Event::Started, now);
            run(&mut model, &mut now, 0.2);
            let mut best: f32 = 0.0;
            for k in 0..180 {
                // speech-like: loudness comes and goes, so the auto-level has something to scale
                let wobble = 0.35 + 0.65 * (((k as f32) * 0.31).sin().abs());
                model.handle(Event::Meter(Bands::flat(rms * wobble)), now);
                now += Duration::from_micros(16_667);
                best = best.max(mean(&model.step(now, 1.0 / 60.0).cells));
            }
            best
        };
        assert!(lit(0.3) > lit(0.0) + 0.05, "a hot microphone moves the lattice");
        assert!(lit(0.01) > lit(0.0) + 0.05, "a quiet microphone moves it too");
    }

    #[test]
    fn steady_room_noise_barely_moves_the_lattice() {
        let lit = |noise_db: f32, wobble_db: f32| {
            let mut now = Instant::now();
            let mut model = Model::new(now);
            model.handle(Event::Started, now);
            run(&mut model, &mut now, 0.2);
            let mut worst: f32 = 0.0;
            for k in 0..420 {
                // noise: a steady floor that wobbles a few dB
                let db = noise_db + wobble_db * ((k as f32 * 1.7).sin() * 0.6 + (k as f32 * 0.37).sin() * 0.4);
                model.handle(Event::Meter(Bands::flat(10f32.powf(db / 20.0))), now);
                now += Duration::from_micros(16_667);
                let frame = model.step(now, 1.0 / 60.0);
                if k > 180 {
                    worst = worst.max(mean(&frame.cells));
                }
            }
            worst
        };
        let silence = lit(-90.0, 0.0);
        for noise in [-58.0, -50.0, -44.0] {
            assert!(lit(noise, 4.0) < silence + 0.17, "{noise} dBFS of noise lit the lattice: {} vs {silence}", lit(noise, 4.0));
        }
    }

    #[test]
    fn the_capsule_only_grows_while_it_listens_and_in_steps() {
        let mut now = Instant::now();
        let mut model = Model::new(now);
        model.handle(Event::Started, now);
        model.set_text_width(Some(130.0));
        let wide = run(&mut model, &mut now, 1.0).width;
        model.set_text_width(Some(60.0)); // a revised, shorter partial must not shrink it
        let still = run(&mut model, &mut now, 1.0).width;
        assert!(wide > BASE_WIDTH + 40.0, "it widened for the words: {wide}");
        assert!((still - wide).abs() < 1.0, "and did not shrink on a shorter partial");
        model.set_text_width(Some(130.5)); // under one step of difference changes nothing
        assert!((run(&mut model, &mut now, 0.5).width - wide).abs() < 1.0);
    }

    #[test]
    fn a_second_line_grows_the_capsule_smoothly_and_only_while_it_listens() {
        let mut now = Instant::now();
        let mut model = Model::new(now);
        model.handle(Event::Started, now);
        model.set_text_width(Some(300.0));
        model.set_lines(1);
        assert_eq!(run(&mut model, &mut now, 0.6).height, BASE_H);
        model.set_lines(2);
        let mid = run(&mut model, &mut now, 0.08).height;
        assert!(mid > BASE_H && mid < BASE_H + LINE_H, "it eases up, no jump: {mid}");
        assert!((run(&mut model, &mut now, 0.8).height - (BASE_H + LINE_H)).abs() < 0.5);
        model.set_lines(1); // a shorter partial must not shrink it
        assert!(run(&mut model, &mut now, 0.5).height > BASE_H + LINE_H - 0.5);
        model.set_lines(9); // never beyond the maximum: the words scroll instead
        assert!(run(&mut model, &mut now, 0.8).height < BASE_H + LINE_H + 0.5);
        let mut narrow = Model::new(now);
        narrow.handle(Event::Started, now);
        narrow.set_max_width(300.0);
        narrow.set_text_width(Some(900.0));
        assert!(run(&mut narrow, &mut now, 1.0).width <= 300.5, "the capsule stops at the monitor's share");
    }

    #[test]
    fn a_late_event_after_hiding_does_not_leave_the_pill_stuck() {
        let mut now = Instant::now();
        let mut model = Model::new(now);
        model.handle(Event::Completed, now); // nothing was recording
        model.handle(Event::Meter(Bands::flat(0.2)), now);
        run(&mut model, &mut now, 1.0);
        assert!(!model.active());
    }

    /// Response report (`cargo test --release -p voicio response_report -- --ignored --nocapture`).
    /// "Light" is the mean cell light; the meter holds each value for 25 ms like the agent's sender.
    #[test]
    #[ignore = "prints numbers only"]
    fn response_report() {
        let sim = |f: &dyn Fn(f32) -> f32, secs: f32| -> Vec<f32> {
            let mut now = Instant::now();
            let mut model = Model::new(now);
            model.handle(Event::Started, now);
            let mut out = Vec::new();
            let n = (secs * 240.0) as usize;
            for k in 0..n {
                let t = k as f32 / 240.0;
                if k % 6 == 0 {
                    model.handle(Event::Meter(Bands::flat(f(t))), now);
                }
                now += Duration::from_secs_f32(1.0 / 240.0);
                out.push(mean(&model.step(now, 1.0 / 240.0).cells));
            }
            out
        };
        let room = 0.002;
        // a held loud sound after a quiet room: rise and decay
        let step = sim(&|t| if (1.5..3.0).contains(&t) { 0.1 } else { room }, 5.0);
        let base = step[300];
        let peak = step[360..720].iter().cloned().fold(0.0, f32::max);
        let t90 = step[360..].iter().position(|v| *v >= base + 0.9 * (peak - base)).unwrap_or(0) as f32 / 0.24;
        let end = step[719];
        let tdec = step[720..].iter().position(|v| *v <= end - 0.9 * (end - base)).unwrap_or(0) as f32 / 0.24;
        println!("rise to 90%: {t90:.0} ms   decay to 10%: {tdec:.0} ms   rest {base:.3} peak {peak:.3}");
        // dynamic range: swing of the light during syllabic speech at different loudness, in a quiet and a loud room
        for (name, floor, speech) in [("quiet speech, quiet room", 0.002, 0.01), ("normal speech, quiet room", 0.002, 0.06), ("loud speech, quiet room", 0.002, 0.3), ("speech in loud room", 0.03, 0.12), ("loud noise burst", 0.002, 0.5)] {
            let v = sim(&|t| if t > 1.0 { floor + (speech - floor) * (0.5 + 0.5 * (t * 14.0).sin()).powi(2) * (0.4 + 0.6 * (t * 2.3).sin().abs()) } else { floor }, 5.0);
            let w = &v[480..];
            let (lo, hi) = (w.iter().cloned().fold(1.0, f32::min), w.iter().cloned().fold(0.0, f32::max));
            println!("{name}: light {lo:.3}..{hi:.3} (swing {:.3}, rest {:.3})", hi - lo, v[200]);
        }
    }

    /// Milliseconds until `pick` of the frame first reaches `frac` of `to`, after a step from the room to speech.
    fn reach_ms(rms: f32, frac: f32, pick: &dyn Fn(&Frame) -> f32) -> f32 {
        let mut now = Instant::now();
        let mut model = Model::new(now);
        model.handle(Event::Started, now);
        model.handle(Event::Meter(Bands::flat(0.002)), now);
        run(&mut model, &mut now, 0.6);
        model.handle(Event::Meter(Bands::flat(rms)), now);
        let mut first = None;
        let mut fin = 0.0;
        for k in 0..480 {
            now += Duration::from_secs_f32(1.0 / 240.0);
            let v = pick(&model.step(now, 1.0 / 240.0));
            fin = v;
            if first.is_none() && v >= frac * 0.9 {
                first = Some(k as f32 / 0.24);
            }
        }
        let _ = fin;
        first.unwrap_or(f32::INFINITY)
    }

    #[test]
    fn the_core_attacks_within_40_ms_and_the_ripple_reaches_each_ring_later() {
        let core = reach_ms(0.1, 0.5, &|f| f.rings[0]);
        assert!(core <= 40.0, "core takes {core} ms to reach half-lift");
        let t: Vec<f32> = (0..RINGS).map(|g| reach_ms(0.1, 0.5, &move |f| f.rings[g])).collect();
        assert!(t.windows(2).all(|w| w[0] < w[1]), "the ripple moves outward: {t:?}");
        assert!(t[3] - t[0] >= 60.0 && t[3] <= 200.0, "rim lags the core by a visible but short time: {t:?}");
    }

    #[test]
    fn the_lattice_falls_back_in_well_under_a_second() {
        let mut now = Instant::now();
        let mut model = Model::new(now);
        model.handle(Event::Started, now);
        model.handle(Event::Meter(Bands::flat(0.002)), now);
        run(&mut model, &mut now, 0.5);
        model.handle(Event::Meter(Bands::flat(0.2)), now);
        let up = run(&mut model, &mut now, 0.5);
        assert!(up.lift.iter().all(|l| *l > 0.5), "every cell is lifted by loud speech");
        model.handle(Event::Meter(Bands::flat(0.002)), now);
        let down = run(&mut model, &mut now, 0.6);
        assert!(down.lift.iter().all(|l| *l < 0.1), "and falls back: {:?}", down.lift);
    }

    #[test]
    fn quiet_speech_moves_it_visibly_and_loud_noise_does_not_pin_it_flat() {
        let swing = |floor: f32, speech: f32| {
            let mut now = Instant::now();
            let mut model = Model::new(now);
            model.handle(Event::Started, now);
            let (mut lo, mut hi) = (1.0f32, 0.0f32);
            for k in 0..600 {
                let t = k as f32 / 120.0;
                let syll = (0.5 + 0.5 * (t * 14.0).sin()).powi(2);
                let rms = if t < 1.0 { floor } else { floor + (speech - floor) * syll };
                if k % 3 == 0 {
                    model.handle(Event::Meter(Bands::flat(rms)), now);
                }
                now += Duration::from_secs_f32(1.0 / 120.0);
                let f = model.step(now, 1.0 / 120.0);
                if t > 2.0 {
                    lo = lo.min(f.rings[1]);
                    hi = hi.max(f.rings[1]);
                }
            }
            hi - lo
        };
        assert!(swing(0.002, 0.01) > 0.3, "quiet speech (-40 dBFS) swings the lattice: {}", swing(0.002, 0.01));
        assert!(swing(0.002, 0.3) > 0.3, "loud speech still swings it: {}", swing(0.002, 0.3));
        assert!(swing(0.03, 0.15) > 0.3, "speech over a loud room (-30 dBFS) still moves it: {}", swing(0.03, 0.15));
    }

    #[test]
    fn nonsense_levels_stay_bounded_and_never_poison_the_model() {
        let mut now = Instant::now();
        let mut model = Model::new(now);
        model.handle(Event::Started, now);
        for (k, v) in [f32::NAN, f32::INFINITY, -1.0, 0.0, 1.0, 50.0, 1e-30, 0.3].into_iter().cycle().take(400).enumerate() {
            model.handle(Event::Meter(Bands { level: v, low: v, mid: v, high: v }), now);
            now += Duration::from_micros(16_667);
            let f = model.step(now, 1.0 / 60.0);
            let extra = [f.level, f.pulse, f.noise];
            let all = f.lift.iter().chain(f.rings.iter()).chain(f.cells.iter()).chain(extra.iter());
            for x in all {
                assert!(x.is_finite() && (-0.001..=1.001).contains(x), "step {k}: {x}");
            }
        }
        model.handle(Event::Meter(Bands::flat(0.2)), now);
        assert!(run(&mut model, &mut now, 0.5).lift[0] > 0.5, "and it still responds afterwards");
    }

    #[test]
    fn the_capsule_always_holds_its_text_whole_until_the_maximum() {
        for text in [0.0f32, 10.0, 95.0, 200.0, 300.0, 451.0] {
            let w = width_for(text, MAX_WIDTH);
            assert!(w >= BASE_WIDTH && w <= MAX_WIDTH);
            assert!(w >= TEXT_LEFT + text + TEXT_RIGHT || w == MAX_WIDTH, "{text} pt of text in a {w} pt capsule");
        }
        assert_eq!(width_for(1000.0, MAX_WIDTH), MAX_WIDTH, "past the maximum it stops growing");
        assert_eq!(width_for(1000.0, 10.0), BASE_WIDTH, "a tiny screen never shrinks it below the comb");
        assert!(width_for(95.0, MAX_WIDTH) % WIDTH_STEP == 0.0, "widths move in steps");
    }
}
