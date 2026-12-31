//! How loud sound plays, set from the UI and heard by the sound card's
//! callback.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// How loud something plays: 1 as it was recorded, 0 silent, up to 2.
#[derive(Debug)]
pub(crate) struct Volume(AtomicU32);

impl Default for Volume {
    fn default() -> Self {
        Self(AtomicU32::new(1.0_f32.to_bits()))
    }
}

impl Volume {
    /// The loudest anything plays: twice as loud as recorded.
    pub(crate) const MOST: f32 = 2.0;

    pub(crate) fn set(&self, gain: f32) {
        self.0
            .store(gain.clamp(0.0, Self::MOST).to_bits(), Ordering::Relaxed);
    }

    pub(crate) fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// Applies a [`Volume`] to the sound going out, gliding to each new one: a
/// jump is heard as a click.
#[derive(Debug)]
pub(crate) struct Fader {
    volume: Arc<Volume>,
    gain: f32,
}

impl Fader {
    pub(crate) fn new(volume: Arc<Volume>) -> Self {
        let gain = volume.get();
        Self { volume, gain }
    }

    /// Makes `samples` as loud as asked by their end.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a sound card's period is thousands of samples at most"
    )]
    pub(crate) fn apply(&mut self, samples: &mut [f32]) {
        let (from, to) = (self.gain, self.volume.get());
        let step = (to - from) / samples.len().max(1) as f32;
        for (at, sample) in samples.iter_mut().enumerate() {
            *sample *= step.mul_add((at + 1) as f32, from);
        }
        self.gain = to;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glides_to_a_new_volume_and_stays_there() {
        let volume = Arc::new(Volume::default());
        let mut fader = Fader::new(Arc::clone(&volume));
        volume.set(0.0);
        let mut turning_down = [1.0; 100];
        fader.apply(&mut turning_down);
        assert!(turning_down.is_sorted_by(|a, b| a > b));
        assert!(turning_down[0] > 0.9 && turning_down[99].abs() < 1e-3);
        let mut silent = [1.0; 100];
        fader.apply(&mut silent);
        assert!(silent.iter().all(|sample| sample.abs() < 1e-3));
    }
}
