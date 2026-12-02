//! The other end's sound cut into phrases for the speech model: a phrase
//! starts when they speak and ends at a pause, or once long enough to show
//! as a line; while it goes on, what is said so far is sketched every
//! second. Silence never reaches the model, which makes words up in it.

use natizap_speech::SAMPLE_RATE;

/// Samples in a second, at the model's rate.
const SECOND: usize = SAMPLE_RATE as usize;
/// New sound between two sketches of the phrase.
const SKETCH_EVERY: usize = SECOND;
/// The longest a phrase gets before it is shown as a line.
const LONGEST: usize = 6 * SECOND;
/// Quiet that ends a phrase; silence before one is kept this long, so its
/// first word is heard whole.
const PAUSE: usize = SECOND * 6 / 10;
/// Sound is judged loud enough to be a voice in blocks this long.
const BLOCK: usize = SECOND / 20;
/// A block's loudness (root mean square) above which it holds a voice.
const VOICE: f32 = 0.01;

/// What to do with the phrase after some sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    /// Nothing yet.
    Wait,
    /// Sketch what is said so far.
    Sketch,
    /// The phrase is over: write it down as a line.
    Finish,
}

/// The phrase being said.
#[derive(Debug, Default)]
pub(super) struct Phrase {
    samples: Vec<f32>,
    /// How much of it the last sketch heard.
    sketched: usize,
    /// Whether a voice was heard in it yet.
    voiced: bool,
}

impl Phrase {
    /// Adds `sound`, mono at the model's rate, and tells what to do now.
    pub(super) fn push(&mut self, sound: &[f32]) -> Step {
        self.voiced |= has_voice(sound);
        self.samples.extend_from_slice(sound);
        if !self.voiced {
            let silence = self.samples.len().saturating_sub(PAUSE);
            self.samples.drain(..silence);
            return Step::Wait;
        }
        let len = self.samples.len();
        let paused = len >= PAUSE && !has_voice(&self.samples[len - PAUSE..]);
        if len >= LONGEST || paused {
            Step::Finish
        } else if len - self.sketched >= SKETCH_EVERY {
            self.sketched = len;
            Step::Sketch
        } else {
            Step::Wait
        }
    }

    /// The phrase so far.
    pub(super) fn sound(&self) -> &[f32] {
        &self.samples
    }

    /// The phrase, over: the next one starts empty.
    pub(super) fn take(&mut self) -> Vec<f32> {
        self.sketched = 0;
        self.voiced = false;
        std::mem::take(&mut self.samples)
    }

    /// Drops the phrase, when the listener fell behind the call.
    pub(super) fn drop_behind(&mut self) {
        self.take();
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a block holds a few hundred samples"
)]
fn has_voice(sound: &[f32]) -> bool {
    sound.chunks(BLOCK).any(|block| {
        let power = block.iter().map(|sample| sample * sample).sum::<f32>() / block.len() as f32;
        power.sqrt() > VOICE
    })
}

/// Adds `frame`, samples at `rate`, to `out` as the model hears sound:
/// floating point at its rate. Each frame is converted alone, joining
/// the next with a step too small for the model to notice.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "positions within a frame of a few thousand samples"
)]
pub(super) fn to_speech_rate(frame: &[i16], rate: u32, out: &mut Vec<f32>) {
    let sample = |index: usize| f32::from(frame[index]) / f32::from(i16::MAX);
    if rate == SAMPLE_RATE || frame.is_empty() {
        out.extend((0..frame.len()).map(sample));
        return;
    }
    let step = f64::from(rate) / f64::from(SAMPLE_RATE);
    let count = (frame.len() as f64 / step).floor() as usize;
    out.extend((0..count).map(|index| {
        let position = index as f64 * step;
        let before = position.floor() as usize;
        let after = (before + 1).min(frame.len() - 1);
        let weight = (position - before as f64) as f32;
        sample(before) * (1.0 - weight) + sample(after) * weight
    }));
}

#[cfg(test)]
mod tests {
    use super::{LONGEST, PAUSE, Phrase, SECOND, Step, to_speech_rate};

    /// `seconds` of a voice or of silence, in the 60 ms frames calls carry.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "a few seconds of samples"
    )]
    fn frames(seconds: f32, loud: bool) -> Vec<Vec<f32>> {
        let frame = SECOND * 6 / 100;
        let count = (seconds * 1000.0 / 60.0).round() as usize;
        let sample = |index: usize| {
            if loud {
                0.3 * (index as f32 * 0.07).sin()
            } else {
                0.0005
            }
        };
        (0..count)
            .map(|_| (0..frame).map(sample).collect())
            .collect()
    }

    fn steps(phrase: &mut Phrase, sound: &[Vec<f32>]) -> Vec<Step> {
        sound.iter().map(|frame| phrase.push(frame)).collect()
    }

    #[test]
    fn silence_never_reaches_the_model_nor_piles_up() {
        let mut phrase = Phrase::default();
        let steps = steps(&mut phrase, &frames(10.0, false));
        assert!(steps.iter().all(|step| *step == Step::Wait));
        assert!(phrase.sound().len() <= PAUSE);
    }

    #[test]
    fn speech_is_sketched_each_second_and_ends_at_a_pause() {
        let mut phrase = Phrase::default();
        let mut said = steps(&mut phrase, &frames(2.2, true));
        said.extend(steps(&mut phrase, &frames(1.0, false)));
        let finished = said.iter().position(|step| *step == Step::Finish);
        assert!(finished.is_some(), "the pause ends the phrase");
        let sketches = said[..finished.unwrap_or(0)]
            .iter()
            .filter(|step| **step == Step::Sketch)
            .count();
        assert_eq!(sketches, 2);
        let sound = phrase.take();
        assert!(sound.len() >= SECOND * 2);
        assert_eq!(phrase.sound(), [0.0_f32; 0]);
    }

    #[test]
    fn a_long_phrase_ends_without_waiting_for_a_pause() {
        let mut phrase = Phrase::default();
        let said = steps(&mut phrase, &frames(7.0, true));
        let finished = said
            .iter()
            .position(|step| *step == Step::Finish)
            .unwrap_or(usize::MAX);
        assert!(finished.saturating_mul(SECOND * 6 / 100) <= LONGEST);
    }

    #[test]
    fn converts_the_calls_sound_to_the_models_rate() {
        let mut out = Vec::new();
        to_speech_rate(&[i16::MAX; 960], 16_000, &mut out);
        assert_eq!(out.len(), 960);
        assert!((out[0] - 1.0).abs() < f32::EPSILON);
        out.clear();
        to_speech_rate(&[i16::MAX / 2; 960], 48_000, &mut out);
        assert_eq!(out.len(), 320);
        assert!(out.iter().all(|sample| (sample - 0.5).abs() < 0.001));
    }
}
