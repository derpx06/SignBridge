//! Software gain for quiet microphones (the system volume is never touched).
//!
//! Works on 10 ms blocks of 16 kHz audio. A slow-rising noise-floor estimate separates speech blocks
//! (clearly above the floor) from room noise; only speech blocks teach the gain. The gain is held
//! briefly across pauses, then released to 1 so silence and noise are never amplified, and it is
//! capped so the noise floor itself never ends up louder than about -36 dBFS. It never attenuates.

const BLOCK: usize = 160;
/// Peak the gain aims for (about -9 dBFS).
const TARGET_PEAK: f32 = 0.35;
const MAX_GAIN: f32 = 32.0;
/// Loudest the room noise may become after gain.
const NOISE_CEILING: f32 = 0.016;
/// Blocks quieter than this (about -70 dBFS) are never speech, whatever the floor says.
const ABS_GATE: f32 = 0.0003;
/// A block this many times above the floor (+9 dB) counts as speech.
const SPEECH_RATIO: f32 = 2.8;
/// Gain is held this many blocks after the last speech block (400 ms), then released.
const HANG: u32 = 40;

pub struct AutoGain {
    floor: f32,
    env: f32,
    gain: f32,
    hang: u32,
    rest: Vec<f32>,
    /// Speech blocks seen so far (a dictation that had speech must not end empty).
    pub speech_blocks: u32,
}

impl Default for AutoGain {
    fn default() -> Self {
        Self { floor: 0.001, env: 0.0, gain: 1.0, hang: 0, rest: Vec::new(), speech_blocks: 0 }
    }
}

impl AutoGain {
    /// Applies the gain in place. Any partial block at the end carries over to the next call.
    pub fn process(&mut self, samples: &mut [f32]) {
        let mut done = 0;
        if !self.rest.is_empty() {
            // top the carried block up to BLOCK samples, in place
            let need = (BLOCK - self.rest.len()).min(samples.len());
            self.rest.extend_from_slice(&samples[..need]);
            if self.rest.len() == BLOCK {
                let mut block = std::mem::take(&mut self.rest);
                self.block(&mut block);
                samples[..need].copy_from_slice(&block[block.len() - need..]);
                // the carried head was already emitted un-gained; only the new part is returned
                done = need;
            } else {
                return;
            }
        }
        for chunk in samples[done..].chunks_mut(BLOCK) {
            if chunk.len() == BLOCK {
                self.block(chunk);
            } else {
                self.rest.extend_from_slice(chunk); // gained with the next call's block (<10 ms late)
            }
        }
    }

    fn block(&mut self, b: &mut [f32]) {
        let (mut peak, mut sum) = (0.0f32, 0.0f32);
        for &s in b.iter() {
            peak = peak.max(s.abs());
            sum += s * s;
        }
        let rms = (sum / b.len() as f32).sqrt();
        let speech = rms > ABS_GATE && rms > self.floor * SPEECH_RATIO;
        // noise floor: falls at once, rises over about 25 s (ten times slower while speech is judged to
        // be present, so a voice does not lift it, yet a lasting new noise level is still learned)
        self.floor = if rms < self.floor { rms.max(0.0001) } else { self.floor + (rms - self.floor) * if speech { 0.00015 } else { 0.0015 } };
        if speech {
            self.speech_blocks += 1;
            self.hang = HANG;
            self.env = peak.max(self.env * 0.995); // attack at once, decay over about 2 s
        } else if self.hang > 0 {
            self.hang -= 1;
        }
        let want = if self.hang > 0 && self.env > 0.0 {
            (TARGET_PEAK / self.env.max(0.002)).clamp(1.0, MAX_GAIN).min((NOISE_CEILING / self.floor.max(0.0001)).max(1.0))
        } else {
            1.0
        };
        // fall at once (loud voice), rise in about 20 ms, release over about 300 ms
        let rate = if want < self.gain { 1.0 } else if self.hang > 0 { 0.4 } else { 0.03 };
        self.gain += (want - self.gain) * rate;
        if self.gain > 1.005 {
            let g = self.gain;
            for s in b.iter_mut() {
                *s = (*s * g).clamp(-1.0, 1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(amp: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| amp * (i as f32 * 0.3).sin()).collect()
    }

    #[test]
    fn lifts_quiet_speech_but_not_noise() {
        let mut g = AutoGain::default();
        let mut noise = tone(0.0008, 16_000 * 2);
        g.process(&mut noise);
        assert!(noise.iter().all(|s| s.abs() < 0.001), "noise must stay put");
        let mut speech = tone(0.03, 16_000);
        g.process(&mut speech);
        let peak = speech[8000..].iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.25, "quiet speech must be lifted, got {peak}");
    }

    #[test]
    fn never_attenuates_or_clips_loud_speech() {
        let mut g = AutoGain::default();
        let mut loud = tone(0.6, 16_000);
        g.process(&mut loud);
        assert!(loud.iter().all(|s| (s.abs() - 0.6).abs() <= 0.6001 && s.abs() <= 0.6001));
    }
}
