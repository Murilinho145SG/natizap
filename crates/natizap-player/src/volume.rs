//! How loud videos play: one choice for every player, kept across runs.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{AppContext as _, Context, Task};
use natizap_ui::Icon;

/// How far one step of the wheel or the arrows goes.
const STEP: f32 = 0.05;
/// What unmuting gives back when the volume had been taken all the way
/// down.
const AUDIBLE: f32 = 0.5;
/// How long a change rests before it is kept: a drag makes many.
const SETTLED: Duration = Duration::from_millis(400);

/// How loud videos play, for every player, kept in the file it was read
/// from. Players observe it.
#[derive(Debug)]
pub struct Volume {
    /// Where the slider is, 0 to 1.
    level: f32,
    muted: bool,
    path: PathBuf,
    keeping: Task<()>,
}

impl Volume {
    /// The volume kept in the file at `path`, or all of it.
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!(%error, "could not read the player's settings");
                }
                String::new()
            }
        };
        let (level, muted) = parse(&text);
        Self {
            level,
            muted,
            path,
            keeping: Task::ready(()),
        }
    }

    /// Where the slider sits: at the start while muted.
    pub(crate) fn shown(&self) -> f32 {
        if self.muted { 0.0 } else { self.level }
    }

    pub(crate) fn is_silent(&self) -> bool {
        self.shown() <= 0.0
    }

    /// What the sound is multiplied by. Loudness is not heard evenly:
    /// squared, half the slider sounds about half as loud.
    pub(crate) fn gain(&self) -> f32 {
        self.shown().powi(2)
    }

    pub(crate) fn icon(&self) -> Icon {
        match self.shown() {
            level if level <= 0.0 => Icon::Muted,
            level if level < 0.5 => Icon::VolumeLow,
            _ => Icon::Volume,
        }
    }

    /// Plays at `level`, 0 to 1; asking for a volume ends the mute.
    pub(crate) fn set(&mut self, level: f32, cx: &mut Context<Self>) {
        self.level = level.clamp(0.0, 1.0);
        self.muted = false;
        self.keep(cx);
    }

    /// Louder by `steps`, or quieter by as many below none.
    pub(crate) fn step(&mut self, steps: f32, cx: &mut Context<Self>) {
        self.set(steps.mul_add(STEP, self.shown()), cx);
    }

    pub(crate) fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        if self.is_silent() {
            self.muted = false;
            if self.level <= 0.0 {
                self.level = AUDIBLE;
            }
        } else {
            self.muted = true;
        }
        self.keep(cx);
    }

    fn keep(&mut self, cx: &mut Context<Self>) {
        let (path, text) = (self.path.clone(), format(self.level, self.muted));
        let executor = cx.background_executor().clone();
        // Replacing the task drops the one still waiting.
        self.keeping = cx.background_spawn(async move {
            executor.timer(SETTLED).await;
            if let Err(error) = std::fs::write(&path, text) {
                tracing::warn!(%error, "could not keep the player's settings");
            }
        });
        cx.notify();
    }
}

fn format(level: f32, muted: bool) -> String {
    format!("volume={level:.2}\nmuted={muted}\n")
}

/// The volume and whether it is muted, as `text` keeps them. Lines it does
/// not know, such as a newer version's, are skipped.
fn parse(text: &str) -> (f32, bool) {
    let value = |wanted: &str| {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .find(|(key, _)| key.trim() == wanted)
            .map(|(_, value)| value.trim())
    };
    let level = value("volume")
        .and_then(|level| level.parse::<f32>().ok())
        .filter(|level| (0.0..=1.0).contains(level))
        .unwrap_or(1.0);
    (level, value("muted") == Some("true"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(level: f32) -> Volume {
        Volume {
            level,
            muted: false,
            path: PathBuf::new(),
            keeping: Task::ready(()),
        }
    }

    #[test]
    fn reads_back_what_it_keeps_and_ignores_nonsense() {
        assert_eq!(parse(&format(0.35, true)), (0.35, true));
        assert_eq!(parse("volume=9\nmuted=perhaps\nnew=1"), (1.0, false));
        assert_eq!(parse(""), (1.0, false));
    }

    #[test]
    fn muting_is_silent_and_shows_so_without_losing_the_volume() {
        let mut volume = at(0.8);
        volume.muted = true;
        assert!(volume.is_silent() && volume.gain() <= 0.0);
        assert_eq!(volume.icon(), Icon::Muted);
        volume.muted = false;
        assert!((volume.shown() - 0.8).abs() < f32::EPSILON);
    }
}
