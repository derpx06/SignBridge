//! The dictation shortcut as a pure state machine, so the timing rules are unit-tested.
//!
//! Three behaviours, chosen in Settings (`Mode`):
//! - **Hold** (default): recording lasts exactly as long as the key is held. A press shorter than
//!   `MIN_HOLD` is an accident and is discarded with a hint; it never latches.
//! - **Toggle**: a press starts, the next press stops.
//! - **Hold or tap**: holding is push-to-talk, a quick tap latches until the next tap.
//!
//! Three real-world quirks are handled here:
//! - X11 sends repeated "press" events while a key is held: ignored, never mistaken for a second tap.
//! - X11 also sends a release immediately followed by a press for each repeat: a release is only
//!   acted on after `RELEASE_GRACE`, and a press inside that window cancels it.
//! - Double-bounce from a worn key: presses within `DEBOUNCE` of each other count once.

use std::time::{Duration, Instant};

pub const HOLD_TO_TALK: Duration = Duration::from_millis(300);
/// In `Hold` mode a shorter press is a slip of the finger, not a dictation.
pub const MIN_HOLD: Duration = Duration::from_millis(250);
const RELEASE_GRACE: Duration = Duration::from_millis(50);
/// After letting go of a held key the mic stays open this long, so the last word is not clipped
/// (Hex measured the final word surviving on 10 of 10 clips with a tail, 4 of 10 without).
const RELEASE_TAIL: Duration = Duration::from_millis(150);
const DEBOUNCE: Duration = Duration::from_millis(30);
/// A key that is "held" but has produced no event (not even auto-repeat, ~150 ms apart) for this long
/// had its release lost: a press now is a new press.
const STALE_HELD: Duration = Duration::from_millis(1500);
/// The physical-key poll ignores the first moments after a press (event and kernel state may disagree).
const POLL_GRACE: Duration = Duration::from_millis(300);
/// Consecutive "key is up" polls needed before a release is synthesized.
const POLLS_TO_RELEASE: u8 = 2;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mode {
    #[default]
    Hold,
    Toggle,
    HoldOrTap,
}

impl Mode {
    pub fn parse(text: &str) -> Mode {
        match text {
            "toggle" => Mode::Toggle,
            "hold-or-tap" => Mode::HoldOrTap,
            _ => Mode::Hold,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dictation {
    Idle,
    Listening,
    Busy, // finishing: a press cannot start anything yet
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    None,
    Start,
    Stop,
    /// The key was let go too soon (Hold mode): throw the recording away and say why.
    Discard,
    /// The key was pressed while the last dictation is still being finished.
    Busy,
}

#[derive(Default)]
pub struct Trigger {
    mode: Mode,
    held: bool,
    /// When the dictation this press started began; `None` once the press was a "stop" tap.
    started_at: Option<Instant>,
    last_press: Option<Instant>,
    /// A release waiting out the grace period: (when it happened, when it takes effect).
    release: Option<(Instant, Instant)>,
    /// Hold mode: the key went down while the last dictation was still finishing. If it is still
    /// down when that ends, listening begins then, instead of the press being lost.
    queued: bool,
    /// The mode the current dictation started under: a mode switch mid-dictation does not change how it ends.
    active: Mode,
    /// Last press/release/repeat seen, to tell a lost release from a long hold.
    last_event: Option<Instant>,
    up_polls: u8,
}

impl Trigger {
    pub fn new(mode: Mode) -> Trigger {
        Trigger { mode, ..Trigger::default() }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    /// A press made while finishing is waiting for the key to still be down.
    pub fn has_queued(&self) -> bool {
        self.queued
    }

    /// The last dictation just finished: true if the key pressed meanwhile is still down, which
    /// then counts as the start of a new hold.
    pub fn take_queued(&mut self, now: Instant) -> bool {
        let go = std::mem::take(&mut self.queued) && self.held;
        if go {
            self.started_at = Some(now);
            self.active = self.mode;
        }
        go
    }

    /// The key that started the current dictation is still down.
    pub fn holding(&self) -> bool {
        self.held && self.started_at.is_some()
    }

    /// The key is believed to be down (used to keep key-repeat out of the logs).
    pub fn is_down(&self) -> bool {
        self.held
    }

    pub fn press(&mut self, now: Instant, dictation: Dictation) -> Action {
        if let Some((released, _)) = self.release {
            if now.saturating_duration_since(released) < RELEASE_GRACE {
                self.release = None;
                self.held = true; // key repeat: the "release" was not real, the key is still down
                self.last_event = Some(now);
                return Action::None;
            }
            // A genuine new press while the last release is still waiting out its tail: settle that
            // release first, then treat this press as new (it starts when the stop has finished).
            let settled = self.settle();
            self.held = false;
            if matches!(settled, Action::Stop | Action::Discard) {
                self.held = true;
                self.last_press = Some(now);
                self.last_event = Some(now);
                self.queued = true;
                return settled;
            }
        }
        if self.held {
            if self.last_event.is_some_and(|t| now.saturating_duration_since(t) > STALE_HELD) {
                self.held = false; // the release never arrived; this is a new press
                self.started_at = None;
            } else {
                self.last_event = Some(now);
                return Action::None; // auto-repeat
            }
        }
        if self.last_press.is_some_and(|t| now.saturating_duration_since(t) < DEBOUNCE) {
            return Action::None;
        }
        self.held = true;
        self.up_polls = 0;
        self.last_press = Some(now);
        self.last_event = Some(now);
        match dictation {
            Dictation::Idle => {
                self.started_at = Some(now);
                self.active = self.mode;
                Action::Start
            }
            Dictation::Listening => {
                self.started_at = None;
                Action::Stop
            }
            Dictation::Busy => {
                self.started_at = None;
                self.queued = self.mode != Mode::Toggle;
                Action::Busy
            }
        }
    }

    pub fn release(&mut self, now: Instant) {
        if !self.held {
            return;
        }
        self.held = false;
        self.queued = false;
        self.last_event = Some(now);
        if let Some(started) = self.started_at {
            let held_to_talk = self.active != Mode::Toggle && now.saturating_duration_since(started) >= MIN_HOLD.min(HOLD_TO_TALK);
            self.release = Some((now, now + if held_to_talk { RELEASE_TAIL } else { RELEASE_GRACE }));
        }
    }

    /// Physical key state from the OS (when readable): after a few consecutive "up" readings while the
    /// key is believed down, its release event was lost, so synthesize it.
    pub fn poll(&mut self, now: Instant, down: bool) {
        let fresh = self.last_press.is_some_and(|t| now.saturating_duration_since(t) < POLL_GRACE);
        if !self.held || down || fresh {
            self.up_polls = 0;
            return;
        }
        self.up_polls += 1;
        if self.up_polls >= POLLS_TO_RELEASE {
            self.up_polls = 0;
            self.release(now);
        }
    }

    /// Call when time passes: acts on a release whose grace period has ended.
    pub fn due(&mut self, now: Instant) -> Action {
        match self.release {
            Some((_, effective)) if now >= effective => self.settle(),
            _ => Action::None,
        }
    }

    fn settle(&mut self) -> Action {
        let Some((released, _)) = self.release.take() else { return Action::None };
        let Some(started) = self.started_at.take() else { return Action::None };
        let held_for = released.saturating_duration_since(started);
        match self.active {
            Mode::Hold if held_for >= MIN_HOLD => Action::Stop,
            Mode::Hold => Action::Discard,
            Mode::HoldOrTap if held_for >= HOLD_TO_TALK => Action::Stop,
            // a tap: keep listening until the next press
            Mode::HoldOrTap | Mode::Toggle => Action::None,
        }
    }

    /// The next moment `due` has something to do, so the caller can wake up in time.
    pub fn deadline(&self) -> Option<Instant> {
        self.release.map(|(_, effective)| effective)
    }

    /// The dictation ended some other way (cancel, error, silence): forget the key state.
    /// The key may still be down (a cancel while holding), so `held` survives: a repeat event
    /// must not start a new dictation.
    /// The key-up was lost (focus change, screen lock): stop waiting for it.
    pub fn forget_hold(&mut self) {
        self.held = false;
    }

    pub fn reset(&mut self) {
        *self = Trigger { mode: self.mode, held: self.held, queued: self.queued, last_event: self.last_event, active: self.active, ..Trigger::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(base: Instant, ms: u64) -> Instant {
        base + Duration::from_millis(ms)
    }

    fn new(mode: Mode) -> (Trigger, Instant) {
        (Trigger::new(mode), Instant::now())
    }

    // ---- Hold (the default): listen exactly while the key is down ----

    #[test]
    fn hold_records_while_held_and_stops_after_the_tail() {
        let (mut t, b) = new(Mode::Hold);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        assert!(t.holding());
        t.release(at(b, 2000));
        assert_eq!(t.due(at(b, 2100)), Action::None, "the mic stays open for the tail");
        assert_eq!(t.due(at(b, 2160)), Action::Stop);
    }

    #[test]
    fn a_quick_tap_never_latches_in_hold_mode() {
        let (mut t, b) = new(Mode::Hold);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        t.release(at(b, 120));
        assert_eq!(t.due(at(b, 200)), Action::Discard, "too short: thrown away, not left recording");
    }

    #[test]
    fn after_a_discarded_tap_the_next_press_starts_again() {
        let (mut t, b) = new(Mode::Hold);
        t.press(at(b, 0), Dictation::Idle);
        t.release(at(b, 100));
        assert_eq!(t.due(at(b, 200)), Action::Discard);
        assert!(!t.holding());
        assert_eq!(t.press(at(b, 1000), Dictation::Idle), Action::Start, "nothing is left stuck");
    }

    #[test]
    fn a_press_while_finishing_says_busy_instead_of_doing_nothing() {
        let (mut t, b) = new(Mode::Hold);
        assert_eq!(t.press(at(b, 0), Dictation::Busy), Action::Busy);
        t.release(at(b, 800));
        assert_eq!(t.due(at(b, 900)), Action::None);
    }

    #[test]
    fn a_hold_begun_while_finishing_starts_when_it_ends() {
        let (mut t, b) = new(Mode::Hold);
        assert_eq!(t.press(at(b, 0), Dictation::Busy), Action::Busy);
        assert!(t.take_queued(at(b, 400)), "still held: listen now");
        assert!(t.holding());
        t.release(at(b, 2000));
        assert_eq!(t.due(at(b, 2200)), Action::Stop);
    }

    #[test]
    fn a_tap_during_finishing_is_not_started_later() {
        let (mut t, b) = new(Mode::Hold);
        t.press(at(b, 0), Dictation::Busy);
        t.release(at(b, 100));
        assert!(!t.take_queued(at(b, 400)));
    }

    #[test]
    fn a_cancel_while_the_key_is_down_does_not_restart_on_key_repeat() {
        let (mut t, b) = new(Mode::Hold);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        t.reset(); // the dictation was cancelled, the key is still down
        assert_eq!(t.press(at(b, 500), Dictation::Idle), Action::None, "key repeat is not a new press");
        t.release(at(b, 900));
        assert_eq!(t.due(at(b, 1100)), Action::None);
        assert_eq!(t.press(at(b, 2000), Dictation::Idle), Action::Start, "a real new press works again");
    }

    #[test]
    fn key_repeat_never_acts_as_a_second_press() {
        let (mut t, b) = new(Mode::Hold);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        assert_eq!(t.press(at(b, 500), Dictation::Listening), Action::None);
        assert_eq!(t.press(at(b, 540), Dictation::Listening), Action::None);
    }

    #[test]
    fn x11_release_then_press_repeat_is_ignored() {
        let (mut t, b) = new(Mode::Hold);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        t.release(at(b, 600));
        assert_eq!(t.press(at(b, 610), Dictation::Listening), Action::None); // cancels the release
        t.release(at(b, 1500));
        assert_eq!(t.due(at(b, 1660)), Action::Stop); // the real release ends it
    }

    #[test]
    fn a_second_press_within_debounce_counts_once() {
        let (mut t, b) = new(Mode::Hold);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        t.release(at(b, 5));
        assert_eq!(t.due(at(b, 60)), Action::Discard);
        assert_eq!(t.press(at(b, 25), Dictation::Idle), Action::None); // bounce: too soon after the first
    }

    // ---- Toggle and hold-or-tap, for people who prefer them ----

    #[test]
    fn toggle_starts_on_one_press_and_stops_on_the_next() {
        let (mut t, b) = new(Mode::Toggle);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        t.release(at(b, 2000)); // even a long hold does not stop it
        assert_eq!(t.due(at(b, 2200)), Action::None);
        assert_eq!(t.press(at(b, 5000), Dictation::Listening), Action::Stop);
    }

    #[test]
    fn hold_or_tap_latches_on_a_tap_and_stops_on_release_after_a_hold() {
        let (mut t, b) = new(Mode::HoldOrTap);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        t.release(at(b, 100));
        assert_eq!(t.due(at(b, 200)), Action::None, "a tap keeps listening");
        assert_eq!(t.press(at(b, 3000), Dictation::Listening), Action::Stop);
        t.release(at(b, 3100));
        assert_eq!(t.due(at(b, 3300)), Action::None);

        let (mut t, b) = new(Mode::HoldOrTap);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        t.release(at(b, 2000));
        assert_eq!(t.due(at(b, 2160)), Action::Stop);
    }

    // ---- Lost releases, early re-presses, mode switches ----

    #[test]
    fn a_real_press_inside_the_release_tail_is_not_swallowed() {
        let (mut t, b) = new(Mode::Hold);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        t.release(at(b, 2000));
        // 100 ms later (past the X11 repeat window, inside the 150 ms tail): a genuinely new press
        assert_eq!(t.press(at(b, 2100), Dictation::Listening), Action::Stop, "the first dictation still ends");
        assert!(t.has_queued());
        assert!(t.take_queued(at(b, 2400)), "and the second press starts once it is over");
        t.release(at(b, 4000));
        assert_eq!(t.due(at(b, 4200)), Action::Stop);
    }

    #[test]
    fn toggle_double_tap_fast_still_starts_then_stops() {
        let (mut t, b) = new(Mode::Toggle);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        t.release(at(b, 60));
        assert_eq!(t.press(at(b, 200), Dictation::Listening), Action::Stop);
    }

    #[test]
    fn toggle_ignores_the_release_of_the_first_press_and_repeats() {
        let (mut t, b) = new(Mode::Toggle);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        for ms in [500, 650, 800, 950] {
            assert_eq!(t.press(at(b, ms), Dictation::Listening), Action::None);
        }
        t.release(at(b, 1100));
        assert_eq!(t.due(at(b, 1400)), Action::None);
        assert_eq!(t.press(at(b, 3000), Dictation::Listening), Action::Stop);
    }

    #[test]
    fn a_lost_release_does_not_swallow_the_next_press() {
        for mode in [Mode::Toggle, Mode::HoldOrTap, Mode::Hold] {
            let (mut t, b) = new(mode);
            assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
            // the release never arrives; seconds later the user presses again
            assert_eq!(t.press(at(b, 5000), Dictation::Listening), Action::Stop, "{mode:?}");
        }
    }

    #[test]
    fn polling_the_key_state_synthesizes_a_lost_release() {
        let (mut t, b) = new(Mode::Hold);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        t.poll(at(b, 100), false); // too soon after the press to trust
        t.poll(at(b, 400), true);
        assert!(t.holding());
        t.poll(at(b, 650), false);
        assert!(t.holding(), "one reading is not enough");
        t.poll(at(b, 900), false);
        assert!(!t.holding());
        assert_eq!(t.due(at(b, 1100)), Action::Stop);
    }

    #[test]
    fn polling_clears_a_queued_press_whose_release_was_lost() {
        let (mut t, b) = new(Mode::Hold);
        t.press(at(b, 0), Dictation::Busy);
        t.poll(at(b, 500), false);
        t.poll(at(b, 800), false);
        assert!(!t.take_queued(at(b, 1000)), "must not start listening for a key that is up");
    }

    #[test]
    fn a_mode_switch_mid_dictation_keeps_the_rules_it_started_with() {
        let (mut t, b) = new(Mode::Hold);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        t.set_mode(Mode::Toggle);
        t.release(at(b, 2000));
        assert_eq!(t.due(at(b, 2200)), Action::Stop, "started as push-to-talk, ends as push-to-talk");

        let (mut t, b) = new(Mode::Toggle);
        assert_eq!(t.press(at(b, 0), Dictation::Idle), Action::Start);
        t.set_mode(Mode::Hold);
        t.release(at(b, 2000));
        assert_eq!(t.due(at(b, 2200)), Action::None, "started as a toggle: it stays on");
        assert_eq!(t.press(at(b, 4000), Dictation::Listening), Action::Stop);
    }

    #[test]
    fn hold_or_tap_thresholds() {
        let (mut t, b) = new(Mode::HoldOrTap);
        t.press(at(b, 0), Dictation::Idle);
        t.release(at(b, 299));
        assert_eq!(t.due(at(b, 600)), Action::None, "299 ms is a tap");
        let (mut t, b) = new(Mode::HoldOrTap);
        t.press(at(b, 0), Dictation::Idle);
        t.release(at(b, 300));
        assert_eq!(t.due(at(b, 600)), Action::Stop, "300 ms is a hold");
    }

    #[test]
    fn hold_or_tap_tap_during_finishing_is_queued_only_while_down() {
        let (mut t, b) = new(Mode::HoldOrTap);
        assert_eq!(t.press(at(b, 0), Dictation::Busy), Action::Busy);
        assert!(t.has_queued());
        assert!(t.take_queued(at(b, 300)));
    }

    // ---- Randomized replay against a tiny model of the agent ----

    struct Sim {
        t: Trigger,
        b: Instant,
        ms: u64,
        phase: Dictation,
        busy_until: u64,
        phys: bool,
        mode: Mode,
    }

    impl Sim {
        fn apply(&mut self, a: Action) {
            match a {
                Action::Start if self.phase == Dictation::Idle => self.phase = Dictation::Listening,
                Action::Stop if self.phase == Dictation::Listening => {
                    self.phase = Dictation::Busy;
                    self.busy_until = self.ms + 300;
                }
                Action::Discard if self.phase == Dictation::Listening => self.idle(),
                _ => {}
            }
        }
        fn idle(&mut self) {
            self.phase = Dictation::Idle;
            if self.t.take_queued(at(self.b, self.ms)) {
                self.apply(Action::Start);
            }
        }
        fn advance(&mut self, ms: u64) {
            for _ in 0..ms / 10 {
                self.ms += 10;
                if self.phase == Dictation::Busy && self.ms >= self.busy_until {
                    self.idle();
                }
                let now = at(self.b, self.ms);
                let a = self.t.due(now);
                self.apply(a);
                if self.ms % 250 == 0 {
                    self.t.poll(now, self.phys);
                }
            }
        }
        fn press(&mut self) {
            let a = self.t.press(at(self.b, self.ms), self.phase);
            self.apply(a);
        }
    }

    fn lcg(seed: &mut u64) -> u64 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *seed >> 33
    }

    #[test]
    fn random_press_release_repeat_sequences_never_get_stuck() {
        for mode in [Mode::Hold, Mode::Toggle, Mode::HoldOrTap] {
            for seed in 0..3000u64 {
                let mut r = seed * 7919 + 13;
                let mut s = Sim { t: Trigger::new(mode), b: Instant::now(), ms: 1000, phase: Dictation::Idle, busy_until: 0, phys: false, mode };
                for _ in 0..30 {
                    let gap = [5, 20, 60, 120, 400, 900, 2500][lcg(&mut r) as usize % 7];
                    s.advance(gap);
                    match lcg(&mut r) % 5 {
                        0 | 1 if !s.phys => {
                            s.phys = true;
                            s.press();
                        }
                        2 | 3 if s.phys => {
                            s.phys = false;
                            if lcg(&mut r) % 10 != 0 {
                                s.t.release(at(s.b, s.ms)); // else: lost release
                            }
                        }
                        _ if s.phys => s.press(), // auto-repeat
                        _ => {}
                    }
                }
                if s.phys {
                    s.phys = false;
                    if seed % 2 == 0 {
                        s.t.release(at(s.b, s.ms));
                    }
                }
                s.advance(3000);
                let ctx = format!("{mode:?} seed {seed}");
                assert!(!s.t.is_down(), "{ctx}: key still believed down");
                assert_ne!(s.phase, Dictation::Busy, "{ctx}");
                if mode == Mode::Hold {
                    assert_eq!(s.phase, Dictation::Idle, "{ctx}: hold mode left listening with the key up");
                }
                // whatever happened, one clean tap-then-tap or hold-then-release must work
                let _ = s.mode;
                s.phys = true;
                s.press();
                if s.phase == Dictation::Listening && mode != Mode::Hold {
                    // that press only started if it was idle; a latched one stops
                    s.advance(600);
                    s.phys = false;
                    s.t.release(at(s.b, s.ms));
                    s.advance(1000);
                    if s.phase == Dictation::Listening {
                        s.phys = true;
                        s.press();
                        s.phys = false;
                        s.t.release(at(s.b, s.ms));
                        s.advance(1000);
                    }
                    assert_eq!(s.phase, Dictation::Idle, "{ctx}: cannot be stopped");
                    continue;
                }
                s.advance(600);
                s.phys = false;
                s.t.release(at(s.b, s.ms));
                s.advance(1000);
                if mode == Mode::Hold {
                    assert_eq!(s.phase, Dictation::Idle, "{ctx}: clean hold did not stop");
                }
            }
        }
    }

    #[test]
    fn modes_parse_from_the_settings_text() {
        assert_eq!(Mode::parse("hold"), Mode::Hold);
        assert_eq!(Mode::parse("toggle"), Mode::Toggle);
        assert_eq!(Mode::parse("hold-or-tap"), Mode::HoldOrTap);
        assert_eq!(Mode::parse("nonsense"), Mode::Hold, "unknown text falls back to the safe default");
    }
}
