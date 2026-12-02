//! Live captions: what the other end of a call says, written under the
//! call as they say it, on this computer, with the speech model voice notes
//! are transcribed with, and translated into the interface's language if
//! the user asks.
//!
//! Only the other end is written down, never the user's microphone. Their
//! sound is overheard on its way to the speaker (`CallAudio::overhear`)
//! and written down on a thread of its own (`listening`), which loads the
//! models only while captions are on and lets them go when they are
//! turned off or the call ends.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use gpui::SharedString;

mod listening;
mod phrase;
mod view;

pub(crate) use listening::{Ears, Heard, Listening};
pub(crate) use view::{captions_button, captions_dialog, captions_strip, translate_button};

/// Lines finished, at most: the strip shows two lines in all.
const LINES: usize = 2;
/// How long a finished line stays before it starts to fade.
const STAYS: Duration = Duration::from_secs(6);
/// How long it takes to fade away.
const FADES: Duration = Duration::from_secs(2);
/// How faint the older of two lines shows, beside the newer.
const OLDER: f32 = 0.6;

/// A line of the strip as drawn.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CaptionLine {
    pub(crate) text: SharedString,
    /// How opaque it draws, from 0 to 1.
    pub(crate) opacity: f32,
    /// Still being said: it may change.
    pub(crate) said: bool,
}

/// What the other end said lately: finished lines and the one being said.
#[derive(Debug, Default)]
pub(crate) struct CaptionStrip {
    lines: VecDeque<(SharedString, Instant)>,
    saying: Option<SharedString>,
}

impl CaptionStrip {
    /// What is being said so far, written down again as more is heard.
    pub(crate) fn saying(&mut self, text: &str) {
        self.saying =
            Some(text.trim().to_owned().into()).filter(|text: &SharedString| !text.is_empty());
    }

    /// A line finished at `now`: it takes the place of what was being said.
    pub(crate) fn said(&mut self, text: &str, now: Instant) {
        self.saying = None;
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        self.lines.push_back((text.to_owned().into(), now));
        while self.lines.len() > LINES {
            self.lines.pop_front();
        }
    }

    /// Whether anything shows, or will fade, at `now`.
    pub(crate) fn is_showing(&self, now: Instant) -> bool {
        !self.lines(now).is_empty()
    }

    /// The lines to draw at `now`, oldest first: two at most, the newest
    /// whole and the older faint, each fading away once it has stayed
    /// long enough.
    pub(crate) fn lines(&self, now: Instant) -> Vec<CaptionLine> {
        let mut shown: Vec<CaptionLine> = self
            .lines
            .iter()
            .filter_map(|(text, at)| {
                let past = now.saturating_duration_since(*at).checked_sub(STAYS);
                let left = past.map_or(1.0, |past| 1.0 - past.as_secs_f32() / FADES.as_secs_f32());
                (left > 0.0).then(|| CaptionLine {
                    text: text.clone(),
                    opacity: left,
                    said: false,
                })
            })
            .collect();
        shown.extend(self.saying.clone().map(|text| CaptionLine {
            text,
            opacity: 1.0,
            said: true,
        }));
        let older = shown.len().saturating_sub(LINES);
        shown.drain(..older);
        if let [first, _] = shown.as_mut_slice() {
            first.opacity *= OLDER;
        }
        shown
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{CaptionStrip, OLDER};

    fn texts(strip: &CaptionStrip, now: Instant) -> Vec<String> {
        strip
            .lines(now)
            .into_iter()
            .map(|line| line.text.to_string())
            .collect()
    }

    #[test]
    fn shows_the_last_two_lines_the_older_one_faint() {
        let now = Instant::now();
        let mut strip = CaptionStrip::default();
        for text in ["one", "two", "three"] {
            strip.said(text, now);
        }
        assert_eq!(texts(&strip, now), ["two", "three"]);
        let lines = strip.lines(now);
        assert!((lines[0].opacity - OLDER).abs() < f32::EPSILON);
        assert!((lines[1].opacity - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn what_is_being_said_follows_the_last_line_and_gives_way_to_it() {
        let now = Instant::now();
        let mut strip = CaptionStrip::default();
        strip.said("hello", now);
        strip.saying("how are");
        strip.saying("how are you");
        assert_eq!(texts(&strip, now), ["hello", "how are you"]);
        assert!(strip.lines(now)[1].said);
        strip.said("how are you doing", now);
        assert_eq!(texts(&strip, now), ["hello", "how are you doing"]);
        assert!(!strip.lines(now)[1].said);
    }

    #[test]
    fn lines_fade_away_after_a_while() {
        let now = Instant::now();
        let mut strip = CaptionStrip::default();
        strip.said("hello", now);
        strip.saying("  ");
        assert!(strip.is_showing(now + Duration::from_secs(5)));
        let fading = strip.lines(now + Duration::from_secs(7));
        assert!(fading[0].opacity > 0.0 && fading[0].opacity < 1.0);
        assert!(!strip.is_showing(now + Duration::from_secs(9)));
    }
}
