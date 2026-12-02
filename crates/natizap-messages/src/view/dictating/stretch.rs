//! Live dictation writes speech down in stretches: the stretch being said
//! is sketched again as it grows and written down carefully once it ends.
//! A stretch ends only when the model could not hear it whole any more:
//! cut sooner, at what seemed a pause, it lost words.

use natizap_speech::SAMPLE_RATE;

const RATE: usize = SAMPLE_RATE as usize;
/// A stretch ends by this length: the model hears 30 seconds at most.
const LONGEST: usize = 24 * RATE;
/// How finely loudness is measured: a tenth of a second.
const FRAME: usize = RATE / 10;
/// The newest sound is left out of the moment sought: a word may be
/// starting there.
const NEWEST: usize = 3 * FRAME;
/// Quieter than this, a tenth of a second holds no voice.
const SILENCE: f32 = 0.01;

/// Whether anyone speaks in `samples`: the model makes words up out of
/// silence ("Obrigado.") rather than writing nothing.
pub(super) fn has_speech(samples: &[f32]) -> bool {
    samples.chunks(FRAME).any(|frame| loudness(frame) > SILENCE)
}

/// Where the stretch `samples` ends once it is too long for the model, at
/// the quietest moment of its later half, so as few words as possible are
/// cut; `None` while it goes on.
pub(super) fn end(samples: &[f32]) -> Option<usize> {
    if samples.len() < LONGEST {
        return None;
    }
    let search = samples.len() / 2..samples.len() - NEWEST;
    search
        .step_by(FRAME)
        .map(|at| (at, loudness(&samples[at..(at + FRAME).min(samples.len())])))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(at, _)| at + FRAME / 2)
}

/// What the model wrote, without the notes it puts in brackets for what
/// is not speech (`[BLANK_AUDIO]`, `(música)`).
pub(super) fn words(written: &str) -> &str {
    if written.starts_with(['[', '(', '*']) {
        ""
    } else {
        written
    }
}

/// The root mean square of `samples`.
#[expect(
    clippy::cast_precision_loss,
    reason = "a stretch is far shorter than f32's exact range"
)]
fn loudness(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A voice-like tone for `tenths` of a second.
    #[expect(clippy::cast_precision_loss, reason = "test indices are small")]
    fn voice(tenths: usize) -> Vec<f32> {
        (0..tenths * FRAME)
            .map(|index| (index as f32 * 0.07).sin() * 0.3)
            .collect()
    }

    fn silence(tenths: usize) -> Vec<f32> {
        vec![0.0; tenths * FRAME]
    }

    #[test]
    fn hears_speech_but_not_silence() {
        assert!(has_speech(&voice(5)));
        assert!(!has_speech(&silence(20)));
    }

    #[test]
    fn a_stretch_goes_on_through_its_pauses() {
        let mut said = voice(70);
        said.extend(silence(10));
        said.extend(voice(70));
        assert_eq!(end(&said), None);
    }

    #[test]
    fn a_stretch_too_long_ends_at_its_quietest_moment() {
        let mut said = voice(180);
        said.extend(silence(4));
        said.extend(voice(70));
        let at = end(&said).unwrap_or_default();
        assert!((18 * RATE..18 * RATE + 4 * FRAME).contains(&at), "{at}");
    }

    #[test]
    fn notes_about_sound_are_not_words() {
        assert_eq!(words("[BLANK_AUDIO]"), "");
        assert_eq!(words("(música)"), "");
        assert_eq!(words("Oi, tudo bem?"), "Oi, tudo bem?");
    }
}
