//! Meeting notes: records the microphone and what the computer plays (the other people in a call),
//! transcribes both on this machine, and saves a Markdown transcript that says who spoke.
//!
//! One worker (`voicio-engine worker --meeting`) hears a mix of the two tracks, so the speech model is
//! loaded once. "You" comes for free from which track was louder during a line; the other people are
//! told apart by the worker's speaker diarization (when the "speakers" pack is installed). No audio is
//! ever written to disk: the mix lives in the worker's memory and is dropped after each part.
//!
//! Sessions in the engine stop at 30 minutes, so a long meeting is recorded in 25-minute parts; audio
//! that arrives while a part is being finished is held and handed to the next one.

use crate::agent::Msg;
use crate::worker::Worker;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use voicio_ipc::{FromWorker, ToWorker};

pub const RATE: u32 = 16_000;
/// Energy is kept per 100 ms window for the "You" decision.
const WINDOW: usize = RATE as usize / 10;
const PART: Duration = Duration::from_secs(25 * 60);
/// Capture generations inside the meeting thread.
const MIC: u64 = 1;
const SYSTEM: u64 = 2;

/// What the tray, the app window and `voicio status` show while a meeting is recorded.
#[derive(Clone, Default, Debug)]
pub struct Live {
    pub recording: bool,
    pub started: Option<Instant>,
    /// The most recent words (partial or final).
    pub last: String,
    /// "system audio unavailable: ..." when only the microphone is heard.
    pub note: String,
    /// Where the last finished meeting was saved.
    pub saved: Option<PathBuf>,
}

pub type Shared = Arc<Mutex<Live>>;

static LIVE: std::sync::OnceLock<Shared> = std::sync::OnceLock::new();

/// The one live state, shared by the agent, the meeting thread and the app window.
pub fn shared() -> Shared {
    LIVE.get_or_init(Shared::default).clone()
}

/// A copy of the live state (for the app window).
pub fn live() -> Live {
    shared().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// How to start the model worker (worked out by the agent, which knows the tier and budget).
pub struct Spawn {
    pub binary: PathBuf,
    pub models_dir: PathBuf,
    pub asr_dir: String,
    pub budget_mb: u32,
    pub cpu_mode: String,
    pub language: String,
    pub speakers: bool,
}

pub struct Handle {
    tx: Sender<Msg>,
}

impl Handle {
    /// Ends the recording. The meeting thread finishes the last part (decode + speaker labels, which
    /// can take a while), saves the transcript and exits; the agent never waits for it.
    pub fn stop(self) {
        let _ = self.tx.send(Msg::Command(crate::agent::Cmd::Stop));
    }
}

/// Starts recording now. `mic_wav` / `system_wav` replace the devices in headless tests.
pub fn start(spawn: Spawn, mic_wav: Option<PathBuf>, system_wav: Option<PathBuf>, out_dir: PathBuf, live: Shared) -> Result<Handle, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = Worker::spawn_with(&spawn.binary, &spawn.models_dir, &spawn.asr_dir, spawn.budget_mb, &spawn.cpu_mode, &spawn.language, ("", 0), 1, tx.clone(), &meeting_args(spawn.speakers))
        .map_err(|e| e.to_string())?;
    let (mic, mic_rate) = crate::audio::open(mic_wav.as_deref(), MIC, tx.clone())?;
    let (system, note) = match crate::audio::open_system(system_wav.as_deref(), SYSTEM, tx.clone()) {
        Ok(found) => (Some(found), String::new()),
        Err(why) => (None, format!("Only your microphone is recorded: {why}")),
    };
    {
        let mut l = live.lock().unwrap_or_else(|e| e.into_inner());
        *l = Live { recording: true, started: Some(Instant::now()), note, saved: l.saved.clone(), ..Live::default() };
    }
    std::thread::Builder::new()
        .name("meeting".into())
        .spawn(move || {
            let system_rate = system.as_ref().map(|(_, r)| *r);
            let _captures = (mic, system.map(|(c, _)| c)); // dropping these ends the streams
            let mut m = Meeting::new(mic_rate, system_rate, spawn.speakers);
            m.run(worker, rx, &out_dir, &live);
        })
        .map_err(|e| e.to_string())?;
    Ok(Handle { tx })
}

fn meeting_args(speakers: bool) -> Vec<String> {
    let mut a = vec!["--meeting".to_string()];
    if !speakers {
        a.push("--no-diarize".into());
    }
    a
}

/// One finished line of the transcript (times from the start of the meeting).
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub start_ms: u64,
    pub end_ms: u64,
    pub speaker: String,
    pub text: String,
}

#[derive(PartialEq, Debug)]
enum State {
    /// Waiting for the worker to load.
    Loading,
    Recording,
    /// The current part was stopped; its Done (and speaker labels) are awaited.
    Finishing,
}

/// One track's session in the current part: the microphone (index 0) or the call audio (index 1).
#[derive(Default)]
struct Track {
    session: u64,
    started: bool,
    done: bool,
    /// (segment id, start, end, text) of the finals, times within the part.
    finals: Vec<(String, u64, u64, String)>,
    speakers: Vec<(String, String)>,
}

struct Meeting {
    mic: Resampler,
    system: Option<Resampler>,
    /// The call audio track exists for this meeting (it stays, as silence, if the capture is lost).
    has_system: bool,
    levels: Mixer,
    state: State,
    /// Audio not yet given to the worker (while loading or finishing a part): (mic, call).
    held: (Vec<f32>, Vec<f32>),
    part: u64,
    part_started: Instant,
    /// Offset of the current part in the meeting, in samples.
    part_offset: usize,
    /// Samples handed to the current part (per track; both tracks are the same length).
    part_len: usize,
    tracks: [Track; 2],
    diarize: bool,
    lines: Vec<Line>,
    stopping: bool,
}

impl Meeting {
    fn new(mic_rate: u32, system_rate: Option<u32>, diarize: bool) -> Meeting {
        Meeting {
            mic: Resampler::new(mic_rate, RATE),
            system: system_rate.map(|r| Resampler::new(r, RATE)),
            has_system: system_rate.is_some(),
            levels: Mixer::default(),
            state: State::Loading,
            held: (Vec::new(), Vec::new()),
            part: 0,
            part_started: Instant::now(),
            part_offset: 0,
            part_len: 0,
            tracks: [Track::default(), Track::default()],
            diarize,
            lines: Vec::new(),
            stopping: false,
        }
    }

    fn run(&mut self, mut worker: Worker, rx: Receiver<Msg>, out_dir: &Path, live: &Shared) {
        let started = chrono_stamp();
        let mut done = false;
        while !done {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(Msg::Audio(MIC, chunk)) => {
                    let s = self.mic.process(&chunk);
                    self.levels.push_mic(&s);
                }
                Ok(Msg::Audio(SYSTEM, chunk)) => {
                    if let Some(r) = self.system.as_mut() {
                        let s = r.process(&chunk);
                        self.levels.push_system(&s);
                    }
                }
                Ok(Msg::MicLost(MIC, why)) => {
                    set_note(live, &format!("Microphone lost ({why}): saving what was heard"));
                    self.stop_meeting(&mut worker);
                }
                Ok(Msg::MicLost(SYSTEM, why)) => {
                    set_note(live, &format!("System audio stopped ({why}); still recording your microphone"));
                    self.system = None;
                }
                Ok(Msg::Command(_)) => self.stop_meeting(&mut worker),
                Ok(Msg::Worker(_, message)) => done = self.worker_message(&mut worker, message, live),
                Ok(Msg::WorkerExited(_)) => {
                    set_note(live, "The speech engine stopped; saving what was transcribed");
                    done = true;
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => done = true,
            }
            if !self.stopping {
                let audio = self.levels.take(self.system.is_some());
                if !audio.0.is_empty() {
                    self.feed(&mut worker, audio);
                }
            }
            if self.state == State::Recording && !self.stopping && self.part_started.elapsed() >= PART {
                self.state = State::Finishing; // the next part starts when this one's Done arrives
                worker.send(&ToWorker::Stop);
            }
        }
        worker.shutdown();
        self.lines.sort_by_key(|l| l.start_ms);
        let saved = save(out_dir, &started, &self.lines);
        let mut l = live.lock().unwrap_or_else(|e| e.into_inner());
        l.recording = false;
        match saved {
            Ok(path) => {
                eprintln!("voicio: meeting notes saved to {}", path.display());
                l.saved = Some(path);
            }
            Err(e) => l.note = format!("Could not save the meeting notes: {e}"),
        }
    }

    fn feed(&mut self, worker: &mut Worker, (mic, call): (Vec<f32>, Vec<f32>)) {
        if self.state != State::Recording {
            self.held.0.extend(mic);
            self.held.1.extend(call);
            return;
        }
        self.part_len += mic.len();
        worker.send(&ToWorker::Select { session: self.tracks[0].session });
        worker.audio(&mic);
        if self.has_system {
            worker.send(&ToWorker::Select { session: self.tracks[1].session });
            worker.audio(&call);
        }
    }

    fn start_part(&mut self, worker: &mut Worker) {
        self.part += 1;
        self.part_offset += self.part_len;
        self.part_len = 0;
        self.part_started = Instant::now();
        for (i, track) in self.tracks.iter_mut().enumerate() {
            *track = Track { session: self.part * 2 + i as u64, started: i == 0 || self.has_system, ..Track::default() };
            if !track.started {
                continue;
            }
            worker.send(&ToWorker::Start {
                cleanup: false,
                sample_rate: RATE,
                session: track.session,
                denoise: true,
                style: String::new(),
                partials: true,
                instructions: String::new(),
            });
        }
        self.state = State::Recording;
        let held = std::mem::take(&mut self.held);
        if !held.0.is_empty() {
            self.feed(worker, held);
        }
    }

    fn stop_meeting(&mut self, worker: &mut Worker) {
        if self.stopping {
            return;
        }
        self.stopping = true;
        let rest = self.levels.take(self.system.is_some());
        match self.state {
            State::Recording => {
                self.feed(worker, rest);
                self.state = State::Finishing;
                worker.send(&ToWorker::Stop);
            }
            // A part is being finished: what was held is lost only if no part follows, so flush it into one more.
            State::Finishing => {
                self.held.0.extend(rest.0);
                self.held.1.extend(rest.1);
            }
            State::Loading => {}
        }
    }

    fn track(&mut self, session: u64) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|t| t.started && t.session == session)
    }

    /// Returns true when the meeting is over (the last part is done, or nothing can continue).
    fn worker_message(&mut self, worker: &mut Worker, message: FromWorker, live: &Shared) -> bool {
        match message {
            FromWorker::Ready { .. } => {
                if self.stopping {
                    return true; // stopped before the model loaded: nothing was heard
                }
                self.start_part(worker);
            }
            FromWorker::Segment { id, text, start_ms, end_ms, is_final, session } => {
                let text = text.trim().to_string();
                if let Some(track) = self.track(session) {
                    if is_final && !text.is_empty() {
                        track.finals.retain(|(i, ..)| *i != id);
                        track.finals.push((id, start_ms, end_ms, text.clone()));
                    }
                    if !text.is_empty() {
                        live.lock().unwrap_or_else(|e| e.into_inner()).last = text;
                    }
                }
            }
            FromWorker::Speakers { speakers, session } => {
                if let Some(track) = self.track(session) {
                    track.speakers = speakers;
                }
            }
            FromWorker::Done { session, .. } => {
                let Some(track) = self.track(session) else { return false };
                track.done = true;
                if self.tracks.iter().any(|t| t.started && !t.done) {
                    return false;
                }
                let offset_ms = (self.part_offset as u64) * 1000 / RATE as u64;
                let lines = label(&self.tracks[0], self.has_system.then_some(&self.tracks[1]), &self.levels, offset_ms, self.diarize, self.part);
                self.lines.extend(lines);
                if self.stopping && self.held.0.is_empty() {
                    return true;
                }
                self.start_part(worker);
                if self.stopping {
                    self.state = State::Finishing;
                    worker.send(&ToWorker::Stop); // the audio held while finishing was the end of the meeting
                }
            }
            FromWorker::Error { message } => {
                eprintln!("voicio: meeting: {message}");
                if message.starts_with("session length limit") && self.state == State::Recording && !self.stopping {
                    self.state = State::Finishing;
                    worker.send(&ToWorker::Stop);
                }
            }
            _ => {}
        }
        false
    }
}

fn set_note(live: &Shared, note: &str) {
    live.lock().unwrap_or_else(|e| e.into_inner()).note = note.to_string();
}

/// Labels a finished part. Microphone lines are "You" (with several people around one microphone, the one
/// who talked most is "You" and the others get numbers); a microphone line during which the call audio
/// was louder is the loudspeaker's echo and is dropped. Call lines get the diarized speaker number, or
/// "Others" without the speakers pack.
fn label(mic: &Track, call: Option<&Track>, levels: &Mixer, offset_ms: u64, diarize: bool, part: u64) -> Vec<Line> {
    let who = |t: &Track, id: &str| t.speakers.iter().find(|(i, _)| i == id).map(|(_, w)| w.clone());
    // The loudspeaker's echo of the call is not the user: drop it before anything else.
    let heard: Vec<&(String, u64, u64, String)> =
        mic.finals.iter().filter(|(_, s, e, _)| call.is_none() || levels.mic_dominates(s + offset_ms, e + offset_ms)).collect();
    // The microphone cluster that talked longest is the user.
    let mut talk: Vec<(String, u64)> = Vec::new();
    for (id, s, e, _) in heard.iter().copied() {
        if let Some(w) = who(mic, id) {
            match talk.iter_mut().find(|(x, _)| *x == w) {
                Some((_, d)) => *d += e - s,
                None => talk.push((w, e - s)),
            }
        }
    }
    let you = talk.iter().max_by_key(|(_, d)| *d).map(|(w, _)| w.clone());
    let mut names: Vec<(usize, String)> = Vec::new();
    let mut number = |track: usize, cluster: String| {
        if !names.contains(&(track, cluster.clone())) {
            names.push((track, cluster.clone()));
        }
        let n = names.iter().position(|x| *x == (track, cluster.clone())).unwrap_or(0) + 1;
        // ponytail: speaker numbers restart in each 25-minute part; cross-part matching needs kept embeddings
        if part > 1 { format!("Speaker {n} (part {part})") } else { format!("Speaker {n}") }
    };
    let mut out = Vec::new();
    for (id, start, end, text) in heard {
        let (s, e) = (start + offset_ms, end + offset_ms);
        // With call audio the microphone is the user's own (a headset or laptop mic): one person, always "You".
        // Without it (people around one laptop), the room is told apart.
        let speaker = match who(mic, id) {
            Some(w) if diarize && call.is_none() && Some(&w) != you.as_ref() => number(0, w),
            _ => "You".to_string(),
        };
        out.push(Line { start_ms: s, end_ms: e, speaker, text: text.clone() });
    }
    if let Some(t) = call {
        for (id, start, end, text) in &t.finals {
            let speaker = match who(t, id) {
                Some(w) if diarize => number(1, w),
                _ => "Others".to_string(),
            };
            out.push(Line { start_ms: start + offset_ms, end_ms: end + offset_ms, speaker, text: text.clone() });
        }
    }
    out.sort_by_key(|l| l.start_ms);
    out
}

/// Lines the two 16 kHz tracks up, paced by the microphone, and remembers each track's energy per 100 ms.
#[derive(Default)]
struct Mixer {
    mic: Vec<f32>,
    system: Vec<f32>,
    /// (mic, system) mean square per window, from the start of the meeting.
    energy: Vec<(f32, f32)>,
    /// Partial window being summed: (mic sum of squares, system sum, samples).
    acc: (f32, f32, usize),
}

impl Mixer {
    fn push_mic(&mut self, s: &[f32]) {
        self.mic.extend_from_slice(s);
    }

    fn push_system(&mut self, s: &[f32]) {
        self.system.extend_from_slice(s);
        // ponytail: system audio more than 2 s ahead of the mic (clock drift, a stalled mic) is dropped; resample-to-match if it matters
        let limit = self.mic.len() + 2 * RATE as usize;
        if self.system.len() > limit {
            let extra = self.system.len() - limit;
            self.system.drain(..extra);
        }
    }

    /// Everything the microphone has delivered, with the call audio of the same time (equal lengths).
    /// Loopback delivers nothing while the computer is silent (WASAPI), so missing call audio is silence.
    fn take(&mut self, have_system: bool) -> (Vec<f32>, Vec<f32>) {
        let n = self.mic.len();
        let sys_n = if have_system { self.system.len().min(n) } else { 0 };
        let mut call = Vec::with_capacity(n);
        for i in 0..n {
            let m = self.mic[i];
            let s = if i < sys_n { self.system[i] } else { 0.0 };
            call.push(s);
            self.acc.0 += m * m;
            self.acc.1 += s * s;
            self.acc.2 += 1;
            if self.acc.2 == WINDOW {
                self.energy.push((self.acc.0 / WINDOW as f32, self.acc.1 / WINDOW as f32));
                self.acc = (0.0, 0.0, 0);
            }
        }
        self.system.drain(..sys_n);
        (std::mem::take(&mut self.mic), call)
    }

    /// True when the microphone carried more energy than the system audio between the two times.
    /// Remote voices reach the mic too when no headset is used, but quieter than the loopback copy.
    fn mic_dominates(&self, start_ms: u64, end_ms: u64) -> bool {
        let (a, b) = ((start_ms / 100) as usize, ((end_ms / 100) as usize + 1).min(self.energy.len()));
        if a >= b {
            return true;
        }
        let (m, s) = self.energy[a..b].iter().fold((0.0, 0.0), |(m, s), (x, y)| (m + x, s + y));
        m > s
    }
}

/// Linear resampler that keeps its position across chunks (any rate to 16 kHz).
struct Resampler {
    step: f64,
    pos: f64,
    last: f32,
    passthrough: bool,
}

impl Resampler {
    fn new(from: u32, to: u32) -> Resampler {
        Resampler { step: from as f64 / to as f64, pos: 0.0, last: 0.0, passthrough: from == to }
    }

    fn process(&mut self, input: &[f32]) -> Vec<f32> {
        if self.passthrough {
            return input.to_vec();
        }
        // Sample i of `input` is at index i + 1 of [last, input...]; `pos` is measured in that frame.
        let mut out = Vec::with_capacity((input.len() as f64 / self.step) as usize + 1);
        let at = |i: usize| if i == 0 { self.last } else { input[i - 1] };
        while self.pos + 1.0 <= input.len() as f64 {
            let i = self.pos.floor() as usize;
            let frac = (self.pos - i as f64) as f32;
            out.push(at(i) * (1.0 - frac) + at(i + 1) * frac);
            self.pos += self.step;
        }
        self.pos -= input.len() as f64;
        if let Some(&l) = input.last() {
            self.last = l;
        }
        out
    }
}

/// "2026-12-18 14:05" (local time) for the title and file name.
fn chrono_stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
}

fn clock(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The transcript as Markdown: consecutive lines of one speaker become one paragraph.
pub fn markdown(title_stamp: &str, lines: &[Line]) -> String {
    let duration = lines.last().map_or(0, |l| l.end_ms);
    let mut people: Vec<&str> = Vec::new();
    for l in lines {
        if !people.contains(&l.speaker.as_str()) {
            people.push(&l.speaker);
        }
    }
    let mut md = format!("# Meeting notes, {title_stamp}\n\n");
    md.push_str(&format!("Length {} · {}", clock(duration), if people.is_empty() { "nothing was heard".into() } else { people.join(", ") }));
    let mut current: Option<&str> = None;
    for l in lines {
        if current != Some(l.speaker.as_str()) {
            md.push_str(&format!("\n\n**{}** ({}): ", l.speaker, clock(l.start_ms))); // a paragraph per turn
            current = Some(&l.speaker);
        } else {
            md.push(' ');
        }
        md.push_str(&l.text);
    }
    md.push('\n');
    md
}

/// Where meeting notes are kept (owner-only, next to the dictation history).
pub fn default_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("VOICIO_MEETINGS_DIR") {
        return Some(dir.into()); // tests and snapshots: never the user's own notes
    }
    directories::ProjectDirs::from("io.github", "voicio", "voicio").map(|d| d.data_dir().join("meetings"))
}

fn save(dir: &Path, stamp: &str, lines: &[Line]) -> std::io::Result<PathBuf> {
    let name = format!("{}.md", stamp.replace([' ', ':'], "-"));
    let mut path = dir.join(&name);
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{}-{n}.md", stamp.replace([' ', ':'], "-")));
        n += 1;
    }
    crate::durable::write(&path, markdown(stamp, lines).as_bytes())?;
    Ok(path)
}

/// Saved meetings, newest first: (file, first line after the title).
pub fn list(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "md")).collect())
        .unwrap_or_default();
    files.sort();
    files.reverse();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampler_keeps_length_and_shape_across_chunks() {
        let mut r = Resampler::new(48_000, 16_000);
        let input: Vec<f32> = (0..48_000).map(|i| (i as f32 / 48.0).sin()).collect();
        let out: Vec<f32> = input.chunks(441).flat_map(|c| r.process(c)).collect();
        assert!((out.len() as i64 - 16_000).abs() <= 1, "{}", out.len());
        // every output sample is a point of the input curve (step 3)
        for (k, v) in out.iter().enumerate().skip(1).take(1000) {
            let want = ((k * 3) as f32 - 1.0) / 48.0;
            assert!((v - want.sin()).abs() < 0.03, "{k}: {v} vs {}", want.sin());
        }
        let mut same = Resampler::new(16_000, 16_000);
        assert_eq!(same.process(&[0.5, 0.25]), vec![0.5, 0.25]);
    }

    #[test]
    fn tracks_are_paced_by_the_mic_and_levels_tell_who_spoke() {
        let mut m = Mixer::default();
        // 1 s of you talking (mic loud, call quiet), then 1 s of them (call loud, faint echo in the mic)
        m.push_mic(&vec![0.5; RATE as usize]);
        m.push_system(&vec![0.01; RATE as usize]);
        let (a, b) = m.take(true);
        assert_eq!((a.len(), b.len(), a[0], b[0]), (RATE as usize, RATE as usize, 0.5, 0.01));
        m.push_mic(&vec![0.05; RATE as usize]);
        m.push_system(&vec![0.4; RATE as usize]);
        m.take(true);
        assert!(m.mic_dominates(0, 900));
        assert!(!m.mic_dominates(1000, 1900));
        // loopback silent (nothing playing): the call track is silence of the same length
        m.push_mic(&[0.2; 10]);
        assert_eq!(m.take(true), (vec![0.2; 10], vec![0.0; 10]));
        // the call track never runs more than 2 s ahead
        m.push_system(&vec![0.1; 5 * RATE as usize]);
        assert!(m.system.len() <= 2 * RATE as usize);
    }

    fn track(finals: &[(&str, u64, u64, &str)], speakers: &[(&str, &str)]) -> Track {
        Track {
            started: true,
            finals: finals.iter().map(|(i, s, e, t)| (i.to_string(), *s, *e, t.to_string())).collect(),
            speakers: speakers.iter().map(|(i, w)| (i.to_string(), w.to_string())).collect(),
            ..Track::default()
        }
    }

    #[test]
    fn labels_you_others_and_room_speakers_and_drop_echo() {
        let mut m = Mixer::default();
        m.push_mic(&vec![0.5; RATE as usize]); // 0-1 s you
        m.push_system(&vec![0.0; RATE as usize]);
        m.take(true);
        m.push_mic(&vec![0.03; 2 * RATE as usize]); // 1-3 s the call, echoed faintly into the mic
        m.push_system(&vec![0.5; 2 * RATE as usize]);
        m.take(true);
        let mic = track(&[("a", 0, 900, "Hi all."), ("echo", 1000, 1900, "Hello.")], &[("a", "s0"), ("echo", "s1")]);
        let call = track(&[("b", 1000, 1400, "Hello."), ("c", 1500, 1900, "Good morning."), ("d", 2000, 2900, "Hey there.")], &[("b", "s3"), ("c", "s3"), ("d", "s1")]);
        let lines = label(&mic, Some(&call), &m, 0, true, 1);
        let who: Vec<&str> = lines.iter().map(|l| l.speaker.as_str()).collect();
        assert_eq!(who, ["You", "Speaker 1", "Speaker 1", "Speaker 2"], "the echoed line is dropped");
        let plain = label(&mic, Some(&call), &m, 0, false, 1);
        assert_eq!(plain[1].speaker, "Others");
        // no call audio (an in-room meeting): the person who talked most on the mic is you
        let room = track(&[("a", 0, 5000, "Long."), ("b", 6000, 7000, "Short."), ("c", 8000, 9000, "Again.")], &[("a", "x"), ("b", "y"), ("c", "x")]);
        let who: Vec<String> = label(&room, None, &Mixer::default(), 0, true, 1).into_iter().map(|l| l.speaker).collect();
        assert_eq!(who, ["You", "Speaker 1", "You"]);
        let md = markdown("2026-12-18 14:05", &lines);
        assert!(md.starts_with("# Meeting notes, 2026-12-18 14:05\n\nLength 00:00:02 · You, Speaker 1, Speaker 2\n"), "{md}");
        assert!(md.contains("**Speaker 1** (00:00:01): Hello. Good morning.\n"), "{md}");
        assert!(md.contains("**You** (00:00:00): Hi all.\n\n**Speaker 1**"), "{md}");
    }

    #[test]
    fn saving_never_overwrites_and_lists_newest_first() {
        let dir = std::env::temp_dir().join(format!("voicio-meet-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let line = Line { start_ms: 0, end_ms: 1000, speaker: "You".into(), text: "Hi.".into() };
        let a = save(&dir, "2026-12-18 14:05", std::slice::from_ref(&line)).unwrap();
        let b = save(&dir, "2026-12-18 14:05", &[line]).unwrap();
        assert_ne!(a, b);
        save(&dir, "2026-12-19 09:00", &[]).unwrap();
        let files = list(&dir);
        assert_eq!(files.len(), 3);
        assert!(files[0].to_string_lossy().contains("2026-12-19"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&a).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
